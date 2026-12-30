//! Utility AI: each villager scores the actions available to it, picks the
//! best, and runs it as a small state machine (path, walk, work, done).
//!
//! Integer-only and processed in villager-id order, so it is deterministic.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::camp::{self, Building, BuildingKind, Camp};
use crate::config::{SimConfig, lookup_pct};
use crate::finds::Finds;
use crate::gather::{self, Gatherings, Kind};
use crate::land::{self, Job, Land};
use crate::neighbors::{Neighbors, hearts};
use crate::notes::{self, Notes};
use crate::overseer::DayTally;
use crate::passage::Object;
use crate::path::{Pathfinder, beside, passable, step_cost};
use crate::rng::SplitMix64;
use crate::spatial::SpatialHash;
use crate::terrain::{Resource, Terrain};
use crate::time::{Calendar, Season};
use crate::trade::{self, Trade};
use crate::troubles::Troubles;
use crate::villager::{Good, NEED_MAX, NeedKind, STEP, Villager};
use crate::water::Digs;
use crate::world::{Look, ResKind, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Action {
    Idle,
    Eat,
    Forage,
    Chop,
    Quarry,
    Deliver,
    Sleep,
    Socialize,
    Build,
    Wander,
    // P2 of explore and fog. Appended so older saves still decode. Never
    // scored: `explore` sends villagers out.
    Explore,
    // Earning rework E1. Never scored: whoever would only wander does these.
    Fetch,
    Dig,
    // Sprigs S4. Never scored: `gather` asks for company.
    Gather,
    // Earning E2. Never scored: whoever would only wander fills the crate the
    // player picked, from the land or from the store.
    Haul,
    Pack,
    // Sprigs S5. Never scored: whoever would only wander mends the roof that
    // leaks, or sits down by a house for want of a bed.
    Mend,
    Sit,
    // Field notes. Never scored: whoever would only wander draws what they
    // come across, and whoever is free goes to look for what is circled.
    Sketch,
    // Shaping the land. Never scored: whoever would only wander sees to what
    // the player marked.
    Fell,
    Clear,
    Plant,
    DigOut,
    FillIn,
    Level,
    CartOff,
    Uproot,
}

pub const ACTIONS: [Action; 9] = [
    Action::Eat,
    Action::Forage,
    Action::Chop,
    Action::Quarry,
    Action::Deliver,
    Action::Sleep,
    Action::Socialize,
    Action::Build,
    Action::Wander,
];

impl Action {
    pub fn name(self) -> &'static str {
        match self {
            Action::Idle => "Idle",
            Action::Eat => "Eating",
            Action::Forage => "Foraging",
            Action::Chop => "Chopping wood",
            Action::Quarry => "Quarrying",
            Action::Deliver => "Delivering",
            Action::Sleep => "Sleeping",
            Action::Socialize => "Chatting",
            Action::Build => "Building",
            Action::Wander => "Wandering",
            Action::Explore => "Exploring",
            Action::Fetch => "Fetching",
            Action::Dig => "Digging",
            Action::Gather => "With friends",
            Action::Haul | Action::Pack => "Loading the cart",
            Action::Mend => "Mending a roof",
            Action::Sit => "Resting",
            Action::Sketch => "Drawing",
            Action::Fell => "Felling a tree",
            Action::Clear => "Clearing a rock",
            Action::Plant => "Planting a tree",
            Action::DigOut => "Digging",
            Action::FillIn => "Filling in",
            Action::Level => "Leveling ground",
            Action::CartOff => "Clearing earth",
            Action::Uproot => "Moving a bush",
        }
    }

    fn gathers(self) -> Option<Good> {
        match self {
            Action::Forage => Some(Good::Food),
            Action::Chop => Some(Good::Wood),
            Action::Quarry => Some(Good::Stone),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Leg {
    Target,
    Camp,
    /// To the trader's cart, from v18.
    Cart,
    /// As near as one gets to something marked that is up or down a ledge, to
    /// work on it from there. From v26.
    Side,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Idle,
    AwaitPath(Leg),
    Walk(Leg),
    Work,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub action: Action,
    pub stage: Stage,
    pub target: Option<u32>,
    pub partner: Option<u32>,
    pub timer: u32,
    pub score: u32,
    /// Bumped per new task so stale path results are ignored.
    pub serial: u32,
}

impl Task {
    pub fn idle() -> Self {
        Self {
            action: Action::Idle,
            stage: Stage::Idle,
            target: None,
            partner: None,
            timer: 0,
            score: 0,
            serial: 0,
        }
    }

    pub fn is_idle(&self) -> bool {
        self.stage == Stage::Idle
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathRequest {
    pub villager: u32,
    pub serial: u32,
    pub from: u32,
    pub to: u32,
}

/// Read-only snapshot of a villager's position this tick.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub id: u32,
    pub tile: u32,
    pub sleeping: bool,
}

pub struct Ctx<'a> {
    pub world: &'a mut World,
    pub camp: &'a mut Camp,
    pub buildings: &'a mut [Building],
    pub rng: &'a mut SplitMix64,
    pub claims: &'a mut [u32],
    pub path_queue: &'a mut VecDeque<PathRequest>,
    pub(crate) pf: &'a mut Pathfinder,
    pub cfg: &'a SimConfig,
    pub tick: u64,
    pub cal: Calendar,
    pub night: bool,
    pub population: u32,
    /// (wood, stone) wanted for the next building, on top of reserves.
    pub build_need: (u32, u32),
    pub seen: &'a [Seen],
    pub spatial: &'a SpatialHash,
    pub scratch: &'a mut Vec<(u32, u32)>,
    /// What the village does today, to be paid when the day turns.
    pub(crate) tally: &'a mut DayTally,
    pub(crate) finds: &'a mut Finds,
    /// The buildings the player chose, sorted.
    pub(crate) bought: &'a [u32],
    pub(crate) friends: &'a Neighbors,
    pub(crate) gather: &'a mut Gatherings,
    pub(crate) trade: &'a mut Trade,
    pub(crate) troubles: &'a mut Troubles,
    pub(crate) notes: &'a mut Notes,
    pub(crate) land: &'a mut Land,
    pub(crate) digs: &'a mut Digs,
    /// How many are seeing to it now.
    pub(crate) hands: u32,
    /// There is a book for the notes to go into.
    pub(crate) book: bool,
    /// What those already at it will bring to the cart.
    pub(crate) coming: u32,
    pub(crate) far: FarStone,
}

/// What is known of stone while a building waits for it.
#[derive(Debug, Default)]
pub(crate) struct FarStone {
    /// What those already at it will bring.
    coming: u32,
    /// Places far off that somebody found no way to today, sorted.
    failed: Vec<u32>,
}

impl FarStone {
    pub(crate) fn new(villagers: &[Villager], world: &World, fire: u32, cfg: &SimConfig) -> Self {
        let failed = villagers.iter().flat_map(|v| &v.failed_targets).copied();
        let mut failed: Vec<u32> = failed.filter(|&t| is_far(world, fire, t, cfg)).collect();
        failed.sort_unstable();
        Self {
            coming: villagers.iter().map(|v| brings_stone(v, cfg)).sum(),
            failed,
        }
    }
}

/// Farther from the fire than anybody looks for the usual things.
fn is_far(world: &World, fire: u32, tile: u32, cfg: &SimConfig) -> bool {
    chebyshev(world.width(), tile, fire) > cfg.villagers.search_radius
}

/// How much stone `v` will bring to the store.
fn brings_stone(v: &Villager, cfg: &SimConfig) -> u32 {
    match v.carrying {
        _ if v.task.action == Action::Quarry => cfg.villagers.carry_capacity.into(),
        Some((Good::Stone, n)) => n.into(),
        _ => 0,
    }
}

/// Utility at which an active task is interrupted by a better option.
const SWITCH_MARGIN: u32 = 300;
const EAT_TICKS: u32 = 10;
/// How much being at a gathering is worth: only something pressing calls
/// anybody away from one that was paid for.
const AMONG_FRIENDS: u32 = 400;
const PAID_FOR: u32 = 900;
/// What a slow tick at a feast fills up.
const FEAST_FOOD: u32 = 4_000;
/// How much taking a load over to the cart is worth, once it is in hand.
const LADEN: u32 = 600;
const SOCIAL_RADIUS: u32 = 24;
const WANDER_RADIUS: u32 = 8;
/// Whoever is busy looks for something better to gather only every so many
/// times they think about what to do.
const LOOK_EVERY: u64 = 6;
/// How often somebody without a bed sits down before they do the next thing,
/// for how many slow ticks, and what it takes to call them away.
const SITS_PCT: u32 = 15;
const SIT_TICKS: u32 = 90;
const SITTING: u32 = 400;
/// What it takes to call somebody away from drawing, and how well fed and
/// rested whoever goes has to be.
const DRAWING: u32 = 600;
const FIT_TO_DRAW: u32 = NEED_MAX / 5 * 2;
/// And whoever goes to work on the land.
const FIT_TO_WORK: u32 = NEED_MAX / 5 * 2;
/// Wandering keeps within this many tiles of camp (Chebyshev).
pub const WANDER_LEASH: u32 = 32;
const MAX_FAILED: usize = 8;

fn sq(x: u32) -> u32 {
    x * x / 1000
}

/// 0..=1000: how far `stock` is below `target`.
fn pressure(stock: u32, target: u32) -> u32 {
    if target == 0 || stock >= target {
        0
    } else {
        (target - stock) * 1000 / target
    }
}

fn add_need(v: &mut Villager, n: NeedKind, amount: u32) {
    let x = &mut v.needs[n as usize];
    *x = (*x + amount).min(NEED_MAX);
}

fn sub_need(v: &mut Villager, n: NeedKind, amount: u32) {
    let x = &mut v.needs[n as usize];
    *x = x.saturating_sub(amount);
}

fn trait_action_pct(v: &Villager, cfg: &SimConfig, a: Action) -> u32 {
    v.traits.iter().fold(100, |acc, &t| {
        let pct = cfg
            .villagers
            .trait_def(t)
            .map_or(100, |d| lookup_pct(&d.action_pct, a));
        acc * pct / 100
    })
}

fn trait_decay_pct(v: &Villager, cfg: &SimConfig, n: NeedKind) -> u32 {
    v.traits.iter().fold(100, |acc, &t| {
        let pct = cfg
            .villagers
            .trait_def(t)
            .map_or(100, |d| lookup_pct(&d.decay_pct, n));
        acc * pct / 100
    })
}

fn home_building<'b>(v: &Villager, buildings: &'b [Building]) -> Option<&'b Building> {
    let id = v.home?;
    buildings.iter().find(|b| b.id == id && b.complete())
}

fn chebyshev(w: u32, a: u32, b: u32) -> u32 {
    camp::chebyshev(w, a, b)
}

/// Whoever sleeps wakes up now.
fn slept_enough(v: &Villager, ctx: &Ctx) -> bool {
    let rest = v.need(NeedKind::Rest);
    rest >= 950_000 || (!ctx.night && rest >= 700_000) || kept_awake(v, ctx)
}

/// Too hungry to sleep while there is something to eat.
fn kept_awake(v: &Villager, ctx: &Ctx) -> bool {
    let food = ctx.camp.food > 0 || matches!(v.carrying, Some((Good::Food, _)));
    food && v.deficit(NeedKind::Food) > 850
}

/// Where `v` takes goods, and food: the nearest store or the fire, and the
/// fire when they found no way to that store today.
fn drop_point(v: &Villager, ctx: &Ctx) -> u32 {
    let fire = ctx.camp.tile;
    let near = camp::drop_point(ctx.world.width(), fire, ctx.buildings, v.tile);
    if v.failed_targets.contains(&near) {
        fire
    } else {
        near
    }
}

// ---------------------------------------------------------------- needs

pub fn update_needs(v: &mut Villager, ctx: &Ctx, nearby_others: bool) {
    let cfg = ctx.cfg;
    let vc = &cfg.villagers;
    let winter = ctx.cal.season == Season::Winter;

    let mut food = vc.decay.food * trait_decay_pct(v, ctx.cfg, NeedKind::Food) / 100;
    if winter {
        food = food * vc.winter_food_decay_pct / 100;
    }
    if v.is_child(ctx.tick, cfg) {
        food = food * cfg.life.child_food_decay_pct / 100;
    }
    sub_need(v, NeedKind::Food, food);
    v.hungry_ticks = if v.need(NeedKind::Food) == 0 {
        v.hungry_ticks.saturating_add(1)
    } else {
        0
    };

    // Sleepers lie beside their hut (its own tile blocks), which is home.
    let in_hut = home_building(v, ctx.buildings)
        .is_some_and(|b| b.tile == v.tile || beside(ctx.world, v.tile, b.tile));
    if v.sleeping {
        let r = if in_hut {
            vc.sleep_restore_hut
        } else {
            vc.sleep_restore_ground
        };
        add_need(v, NeedKind::Rest, r);
    } else {
        sub_need(
            v,
            NeedKind::Rest,
            vc.decay.rest * trait_decay_pct(v, ctx.cfg, NeedKind::Rest) / 100,
        );
    }

    if v.sleeping && in_hut {
        add_need(v, NeedKind::Shelter, vc.sleeping_shelter_restore);
    } else {
        let mut d = vc.decay.shelter * trait_decay_pct(v, ctx.cfg, NeedKind::Shelter) / 100;
        if winter {
            d = d * vc.winter_shelter_decay_pct / 100;
        }
        if v.home.is_some() {
            d /= 4;
        }
        sub_need(v, NeedKind::Shelter, d);
    }

    sub_need(
        v,
        NeedKind::Social,
        vc.decay.social * trait_decay_pct(v, ctx.cfg, NeedKind::Social) / 100,
    );
    if nearby_others {
        add_need(v, NeedKind::Social, vc.nearby_social_restore);
    }
}

// ---------------------------------------------------------------- scoring

fn score(a: Action, v: &Villager, ctx: &Ctx) -> Option<u32> {
    let cfg = ctx.cfg;
    let vc = &cfg.villagers;
    let food_def = v.deficit(NeedKind::Food);
    let carrying_food = matches!(v.carrying, Some((Good::Food, n)) if n > 0);
    let carrying_other = matches!(v.carrying, Some((g, _)) if g != Good::Food);
    if matches!(
        a,
        Action::Forage | Action::Chop | Action::Quarry | Action::Deliver | Action::Build
    ) && v.is_child(ctx.tick, cfg)
    {
        return None;
    }
    let base = match a {
        Action::Idle => return None,
        Action::Eat => {
            if food_def < 150 || !(carrying_food || ctx.camp.food > 0) {
                return None;
            }
            sq(food_def) + if food_def > 500 { 150 } else { 0 }
        }
        Action::Forage => {
            if carrying_other {
                return None;
            }
            let target = camp::food_target(ctx.population, ctx.buildings, ctx.cfg);
            let stock = pressure(ctx.camp.food, target) * 6 / 10;
            let starving = if ctx.camp.food == 0 && !carrying_food {
                sq(food_def)
            } else {
                0
            };
            stock.max(starving)
        }
        Action::Chop => {
            if v.carrying.is_some_and(|(g, _)| g != Good::Wood) {
                return None;
            }
            pressure(ctx.camp.wood, vc.stock.wood_reserve + ctx.build_need.0) * 6 / 10
        }
        Action::Quarry => {
            if v.carrying.is_some_and(|(g, _)| g != Good::Stone) {
                return None;
            }
            pressure(ctx.camp.stone, vc.stock.stone_reserve + ctx.build_need.1) * 5 / 10
        }
        // What they carry is for the cart.
        Action::Deliver if matches!(v.task.action, Action::Haul | Action::Pack) => return None,
        Action::Deliver => match v.carrying {
            None => return None,
            Some((_, n)) if n >= vc.carry_capacity => 900,
            Some(_) => 350,
        },
        Action::Sleep => {
            let d = v.deficit(NeedKind::Rest);
            // By day nobody naps the moment they are a little less than rested,
            // or they would be up and down all day.
            if d < 100 || slept_enough(v, ctx) || (!ctx.night && d < 330) {
                return None;
            }
            sq(d) + if ctx.night { 450 } else { 0 }
        }
        Action::Socialize => {
            let d = v.deficit(NeedKind::Social);
            if d < 200 || ctx.population < 2 {
                return None;
            }
            sq(d) * 9 / 10 + 50
        }
        Action::Build => {
            if !ctx.buildings.iter().any(|b| !b.complete()) {
                return None;
            }
            let homeless_bonus = if v.home.is_none() {
                v.deficit(NeedKind::Shelter) / 3
            } else {
                0
            };
            420 + homeless_bonus
        }
        Action::Wander => 40,
        Action::Explore
        | Action::Fetch
        | Action::Dig
        | Action::Gather
        | Action::Haul
        | Action::Pack
        | Action::Mend
        | Action::Sit
        | Action::Sketch
        | Action::Fell
        | Action::Clear
        | Action::Plant
        | Action::DigOut
        | Action::FillIn
        | Action::Level
        | Action::CartOff
        | Action::Uproot => return None,
    };
    if base == 0 {
        return None;
    }
    let scaled = base * vc.action_pct(a) / 100 * trait_action_pct(v, ctx.cfg, a) / 100;
    Some(scaled)
}

// ---------------------------------------------------------------- decisions

/// Go to the gathering `v` is asked to, unless something keeps them.
fn join(v: &mut Villager, ctx: &mut Ctx) -> bool {
    let Some(g) = ctx.gather.now() else {
        return false;
    };
    let d = ctx.cfg.gatherings.def(g.kind);
    let Some(spot) = g.guest(v.id).map(|x| x.tile) else {
        return false;
    };
    if !gather::may_come(v, d) || v.failed_targets.contains(&spot) {
        return false;
    }
    let score = if d.price > 0 { PAID_FOR } else { AMONG_FRIENDS };
    end_task(v, ctx.claims);
    begin(v, Action::Gather, score, Some(spot));
    request_path(v, spot, Leg::Target, ctx);
    true
}

/// Re-plan: start the best action if idle, or switch if something is much
/// better than the current task.
pub fn decide(v: &mut Villager, ctx: &mut Ctx) {
    // By night everybody free would be off to bed.
    if join(v, ctx) || sit_down(v, ctx) || sketch(v, !ctx.night, ctx) {
        return;
    }
    let mut options: [(u32, Action); ACTIONS.len()] = [(0, Action::Idle); ACTIONS.len()];
    let mut n = 0;
    for &a in &ACTIONS {
        if let Some(s) = score(a, v, ctx) {
            // Small deterministic jitter so the band does not act in lockstep.
            options[n] = (s + ctx.rng.below(30), a);
            n += 1;
        }
    }
    let options = &mut options[..n];
    options.sort_by(|x, y| y.0.cmp(&x.0).then(x.1.cmp(&y.1)));

    let mut from = 0;
    if !v.task.is_idle() {
        // Nobody drops what they do for something there is none of.
        loop {
            match options.get(from) {
                Some(&(best, a)) if a != v.task.action && best > v.task.score + SWITCH_MARGIN => {
                    // Looking all around takes long, so not every time.
                    if a.gathers().is_some() && !looks_around(v, ctx) {
                        return;
                    }
                    if has_a_place(v, a, ctx) {
                        break;
                    }
                }
                _ => return,
            }
            from += 1;
        }
        end_task(v, ctx.claims);
    }
    for &(s, a) in &options[from..] {
        if try_start(v, a, s, ctx) {
            return;
        }
    }
}

pub(crate) fn begin(v: &mut Villager, action: Action, score: u32, target: Option<u32>) {
    v.task = Task {
        action,
        stage: Stage::Idle,
        target,
        partner: None,
        timer: 0,
        score,
        serial: v.task.serial.wrapping_add(1),
    };
    v.path.clear();
}

/// Some tile beside `t` is open to stand on: a tree deep in the woods
/// has none until its neighbors are felled.
pub(crate) fn open_side(world: &World, t: u32) -> bool {
    let (x, y) = world.xy(t as usize);
    let (w, h) = (world.width() as i32, world.height() as i32);
    (-1i32..=1).any(|dy| {
        (-1i32..=1).any(|dx| {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            (dx, dy) != (0, 0)
                && nx >= 0
                && ny >= 0
                && nx < w
                && ny < h
                && beside(world, world.idx(nx as u32, ny as u32) as u32, t)
        })
    })
}

/// A wander from `from` may end at `to`: within the leash of camp, or at
/// least no farther from camp than the villager stands now, so a villager
/// already out past the leash only ever drifts back.
pub fn wander_target_ok(w: u32, camp: u32, from: u32, to: u32) -> bool {
    let d = chebyshev(w, to, camp);
    d <= WANDER_LEASH || d <= chebyshev(w, from, camp)
}

/// The trip goes somewhere that will not change if it fails (the camp or a
/// store, a home, a building site), so it is searched to the end rather
/// than to `path_max_nodes`: giving up would only bring the same request
/// back a few ticks later. Gathering, wandering, and chatting keep the
/// budget, since a failure there picks another target.
pub fn searched_to_the_end(action: Action, leg: Leg) -> bool {
    leg != Leg::Target
        || matches!(
            action,
            Action::Eat
                | Action::Deliver
                | Action::Sleep
                | Action::Build
                | Action::Pack
                | Action::Mend
                | Action::Sketch
        )
        || shapes_with(action)
}

/// The walk ends beside the target rather than on it: trees, rocks,
/// bushes, building sites, homes, and stores are worked from next door.
/// Only wandering, picking a thing up, and walking up to a friend end on
/// the tile itself.
pub fn approaches(action: Action, leg: Leg) -> bool {
    if matches!(leg, Leg::Cart | Leg::Side) {
        return false;
    }
    leg == Leg::Camp
        || matches!(
            action,
            Action::Eat
                | Action::Forage
                | Action::Chop
                | Action::Quarry
                | Action::Deliver
                | Action::Build
                | Action::Sleep
                | Action::Dig
                | Action::Haul
                | Action::Pack
                | Action::Mend
        )
        || shapes_with(action)
}

fn request_path(v: &mut Villager, to: u32, leg: Leg, ctx: &mut Ctx) {
    let from = v.path_origin();
    let arrived = if approaches(v.task.action, leg) {
        beside(ctx.world, from, to)
    } else {
        from == to
    };
    if arrived {
        v.task.stage = Stage::Walk(leg);
        return;
    }
    v.task.stage = Stage::AwaitPath(leg);
    ctx.path_queue.push_back(PathRequest {
        villager: v.id,
        serial: v.task.serial,
        from,
        to,
    });
}

fn claim(ctx: &mut Ctx, tile: u32, id: u32) {
    ctx.claims[tile as usize] = id + 1;
}

/// What `v` is on the way to the cart with, or will be.
pub(crate) fn brings(v: &Villager, cfg: &SimConfig) -> u32 {
    match (v.task.action, v.task.stage) {
        (Action::Haul | Action::Pack, Stage::Walk(Leg::Cart) | Stage::AwaitPath(Leg::Cart)) => {
            v.carrying.map_or(0, |(_, n)| u32::from(n))
        }
        (Action::Haul | Action::Pack, Stage::Walk(Leg::Camp) | Stage::AwaitPath(Leg::Camp)) => 0,
        (Action::Haul | Action::Pack, _) => cfg.villagers.carry_capacity.into(),
        _ => 0,
    }
}

/// How much `good` there is for the cart in the store: never the last of it.
fn to_spare(ctx: &Ctx) -> u32 {
    let keeps = ctx.cfg.trade.store_keeps * ctx.population;
    ctx.camp.food.saturating_sub(keeps)
}

/// Somebody with nothing better to do gets something for the crate the player
/// picked: by day only, and children never.
fn load_cart(v: &mut Villager, s: u32, ctx: &mut Ctx) -> bool {
    let wants = ctx.trade.wants(ctx.tick);
    let Some((good, _)) = wants.filter(|w| w.1 > ctx.coming) else {
        return false;
    };
    let fed = v.need(NeedKind::Food).min(v.need(NeedKind::Rest)) >= NEED_MAX / 4;
    if ctx.night || !fed || v.carrying.is_some() || v.is_child(ctx.tick, ctx.cfg) {
        return false;
    }
    if good == Good::Food {
        if to_spare(ctx) == 0 {
            return false;
        }
        let store = drop_point(v, ctx);
        begin(v, Action::Pack, s, Some(store));
        ctx.coming += brings(v, ctx.cfg);
        request_path(v, store, Leg::Target, ctx);
        return true;
    }
    let Some(from) = ctx.trade.visit().map(|c| c.stop) else {
        return false;
    };
    let (kind, far) = (trade::kind_of(good), ctx.cfg.trade.farthest);
    let free = to_be_had(v, ctx.world, ctx.camp.tile, ctx.claims, ctx.pf, kind);
    let Some(t) = ctx.world.nearest_offering_in(kind, from, far, free) else {
        return false;
    };
    begin(v, Action::Haul, s, Some(t));
    ctx.coming += brings(v, ctx.cfg);
    claim(ctx, t, v.id);
    request_path(v, t, Leg::Target, ctx);
    true
}

/// What `v` could go and get: nobody else is at it, and they can walk there.
/// Whoever is shut in goes for anything: failing at it gets them out.
fn to_be_had<'a>(
    v: &'a Villager,
    world: &'a World,
    fire: u32,
    claims: &'a [u32],
    pf: &'a mut Pathfinder,
    kind: ResKind,
) -> impl FnMut(Look) -> bool + 'a {
    let from = v.path_origin();
    let shut_in = !pf.reaches(world, from, fire);
    move |look| {
        let t = match look {
            Look::Chunk(c) => return shut_in || pf.gets_any(world, from, kind, c),
            Look::Tile(t) => t,
        };
        claims[t as usize] == 0
            && !v.failed_targets.contains(&t)
            && open_side(world, t)
            && (shut_in || pf.reaches(world, from, t))
    }
}

/// Somebody with nothing better to do mends the roof that has leaked long
/// enough.
fn see_to(v: &mut Villager, s: u32, ctx: &mut Ctx) -> bool {
    let tile_of = |id: u32| ctx.buildings.iter().find(|b| b.id == id).map(|b| b.tile);
    let roof = ctx.troubles.to_mend(ctx.tick, ctx.cfg).and_then(tile_of);
    if let Some(t) = roof
        && !ctx.night
        && v.carrying.is_none()
        && !v.is_child(ctx.tick, ctx.cfg)
        && ctx.claims[t as usize] == 0
        && !v.failed_targets.contains(&t)
    {
        begin(v, Action::Mend, s, Some(t));
        claim(ctx, t, v.id);
        request_path(v, t, Leg::Target, ctx);
        return true;
    }
    false
}

fn shapes_with(action: Action) -> bool {
    Job::of(action).is_some()
}

/// `v` is seeing to something the player marked.
pub(crate) fn shapes(v: &Villager) -> bool {
    shapes_with(v.task.action)
}

/// Somebody with nothing better to do sees to the nearest thing the player
/// marked: by day only, children never, and nobody while food is short.
fn shape(v: &mut Villager, s: u32, ctx: &mut Ctx) -> bool {
    let c = &ctx.cfg.land;
    if ctx.land.marks().is_empty() || ctx.night || ctx.hands >= c.hands(ctx.population) {
        return false;
    }
    let fit = v.need(NeedKind::Food).min(v.need(NeedKind::Rest)) >= FIT_TO_WORK;
    let free = fit && v.carrying.is_none() && ctx.finds.held_by(v.id).is_none();
    if !free
        || v.is_child(ctx.tick, ctx.cfg)
        || land::food_is_short(ctx.camp.food, ctx.population, ctx.buildings, ctx.cfg)
    {
        return false;
    }
    let w = ctx.world.width();
    let mut near: Vec<(u32, u32, Job)> = {
        let left = ctx.land.marks().iter().filter(|m| m.left > 0);
        left.map(|m| (chebyshev(w, v.tile, m.tile), m.tile, m.job))
            .collect()
    };
    near.sort_unstable();
    // The kind is only for whole chunks, and none is asked about here.
    let kind = ResKind::Stone;
    let mut can = to_be_had(v, ctx.world, ctx.camp.tile, ctx.claims, ctx.pf, kind);
    let next = near.iter().find(|&&(_, t, _)| can(Look::Tile(t)));
    let next = next.map(|&(_, t, job)| (t, job, None));
    drop(can);
    // Else from below or above, whatever is nearest.
    let next = next.or_else(|| {
        let from = v.path_origin();
        let free = |t: u32| ctx.claims[t as usize] == 0 && !v.failed_targets.contains(&t);
        near.iter()
            .filter(|&&(_, t, _)| free(t))
            .find_map(|&(_, t, job)| Some((t, job, Some(ctx.pf.side_of(ctx.world, from, t)?))))
    });
    let Some((t, job, side)) = next else {
        return false;
    };
    let action = match job {
        Job::Clear if ctx.digs.earth_at(t) > 0 => Action::CartOff,
        Job::Clear if ctx.world.object_at(t as usize) == Some(Object::Bush) => Action::Uproot,
        _ => job.action(),
    };
    begin(v, action, s, Some(t));
    ctx.hands += 1;
    claim(ctx, t, v.id);
    match side {
        Some(side) => request_path(v, side, Leg::Side, ctx),
        None => request_path(v, t, Leg::Target, ctx),
    }
    true
}

/// Slow ticks for one round of `job`.
fn round_ticks(v: &Villager, job: Job, ctx: &Ctx) -> u32 {
    (job.round_ticks(ctx.cfg) * 100 / work_pct(v, ctx)).max(1)
}

/// One slow tick of seeing to `job`.
fn shape_on(v: &mut Villager, job: Job, ctx: &mut Ctx) {
    let Some(t) = v.task.target else {
        end_task(v, ctx.claims);
        return;
    };
    let i = t as usize;
    // The player may have thought better of it.
    let mut more = ctx.land.mark_at(t) == Some(job);
    if more {
        v.task.timer = v.task.timer.saturating_sub(1);
        if v.task.timer > 0 {
            return;
        }
        let good = match job {
            Job::Fell => {
                let got = ctx.world.chop(i);
                more = got && ctx.world.tree_at(i);
                got.then_some(Good::Wood)
            }
            Job::Clear if v.task.action == Action::CartOff => {
                more = ctx.land.worked(t) > 0;
                ctx.digs.cart_off(t, if more { 1 } else { u32::MAX });
                more &= ctx.digs.earth_at(t) > 0;
                None
            }
            // It comes up somewhere else once this is done (`settle_marks`).
            Job::Clear if v.task.action == Action::Uproot => {
                more = ctx.land.worked(t) > 0;
                None
            }
            Job::Clear => {
                let got = ctx.world.take_resource(i).is_some();
                if ctx.land.worked(t) == 0 {
                    ctx.world.clear_resource(i);
                }
                more = got && ctx.world.amount_at(i) > 0;
                got.then_some(Good::Stone)
            }
            Job::Plant | Job::Dig | Job::Fill | Job::Level => {
                more = ctx.land.worked(t) > 0;
                None
            }
        };
        if let Some(good) = good {
            let n = v.carrying.map_or(0, |(_, n)| n);
            v.carrying = Some((good, n + 1));
        }
        let full = |(_, n): (Good, u8)| n >= ctx.cfg.villagers.carry_capacity;
        if more && !v.carrying.is_some_and(full) {
            v.task.timer = round_ticks(v, job, ctx);
            return;
        }
    }
    if v.carrying.is_none() {
        end_task(v, ctx.claims);
        return;
    }
    if ctx.claims[i] == v.id + 1 {
        ctx.claims[i] = 0;
    }
    let store = drop_point(v, ctx);
    request_path(v, store, Leg::Camp, ctx);
}

/// Somebody without a bed sits down by a house now and then.
fn sit_down(v: &mut Villager, ctx: &mut Ctx) -> bool {
    let fed = v.need(NeedKind::Food).min(v.need(NeedKind::Rest)) >= NEED_MAX / 4;
    let free = v.task.is_idle() && v.carrying.is_none() && fed && !ctx.night;
    if !free || !ctx.troubles.has_no_bed(v.id) || ctx.rng.below(100) >= SITS_PCT {
        return false;
    }
    let w = ctx.world.width();
    let homes = ctx.buildings.iter().filter(|b| b.complete());
    let homes = homes.filter(|b| b.kind == BuildingKind::Hut);
    let Some(home) = homes.min_by_key(|b| (chebyshev(w, b.tile, v.tile), b.id)) else {
        return false;
    };
    let mut wall = camp::around(ctx.world, home.kind, home.tile);
    wall.retain(|&t| {
        let free = ctx.claims[t as usize] == 0 && !v.failed_targets.contains(&t);
        free && passable(ctx.world, t) && ctx.world.is_known(t as usize)
    });
    let Some(t) = wall
        .into_iter()
        .min_by_key(|&t| (chebyshev(w, t, v.tile), t))
    else {
        return false;
    };
    begin(v, Action::Sit, SITTING, Some(t));
    claim(ctx, t, v.id);
    request_path(v, t, Leg::Target, ctx);
    true
}

/// Somebody free goes to draw what the player circled, if it is about, or
/// (unless `asked_only`) something they notice that is not in the book yet.
fn sketch(v: &mut Villager, asked_only: bool, ctx: &mut Ctx) -> bool {
    let fit = v.need(NeedKind::Food).min(v.need(NeedKind::Rest)) >= FIT_TO_DRAW;
    let free = ctx.book && v.task.is_idle() && fit && v.carrying.is_none();
    if !free || ctx.finds.held_by(v.id).is_some() || v.is_child(ctx.tick, ctx.cfg) {
        return false;
    }
    let c = &ctx.cfg.notes;
    let w = ctx.world.width();
    let found = ctx.notes.to_draw(v.tile, w, ctx.cal.day, asked_only, c);
    let Some((what, far)) = found else {
        return false;
    };
    let asked = ctx.notes.wanted() == Some(what.species);
    if !asked && far > c.notice && ctx.rng.below(100) >= c.outing_pct {
        return false;
    }
    let land = c.def(what.species).land;
    let free = |t| ctx.claims[t as usize] == 0 && !v.failed_targets.contains(&t);
    let from = v.path_origin();
    let place = notes::place_to_draw(ctx.world, ctx.pf, land, what.tile, from, free);
    let Some(t) = place else {
        return false;
    };
    begin(v, Action::Sketch, DRAWING, Some(t));
    ctx.notes.begin(v.id, what.species);
    claim(ctx, t, v.id);
    request_path(v, t, Leg::Target, ctx);
    true
}

/// Take what is in hand to the cart, or home if it is off.
fn to_the_cart(v: &mut Villager, ctx: &mut Ctx) {
    if v.carrying.is_none() {
        end_task(v, ctx.claims);
        return;
    }
    let here = ctx.trade.visit().filter(|c| c.parked(ctx.tick));
    match here.map(|c| c.side(v.id)) {
        Some(side) => {
            v.task.score = v.task.score.max(LADEN);
            request_path(v, side, Leg::Cart, ctx);
        }
        None => {
            let store = drop_point(v, ctx);
            request_path(v, store, Leg::Camp, ctx);
        }
    }
}

/// One slow tick of packing food for the cart at the store.
fn pack(v: &mut Villager, ctx: &mut Ctx) {
    v.task.timer = v.task.timer.saturating_sub(1);
    if v.task.timer > 0 {
        return;
    }
    let mut n = u32::from(v.carrying.map_or(0, |(_, n)| n));
    let left = match ctx.trade.wants(ctx.tick) {
        Some((Good::Food, left)) => left.saturating_sub(n).min(to_spare(ctx)),
        _ => 0,
    };
    if left > 0 && ctx.camp.take(Good::Food, 1) {
        n += 1;
        v.carrying = Some((Good::Food, n as u8));
        if left > 1 && n < u32::from(ctx.cfg.villagers.carry_capacity) {
            v.task.timer = unit_ticks(v, ctx);
            return;
        }
    }
    to_the_cart(v, ctx);
}

/// One slow tick of getting `good` for the cart from `t`.
fn haul(v: &mut Villager, t: u32, ctx: &mut Ctx) {
    v.task.timer = v.task.timer.saturating_sub(1);
    if v.task.timer > 0 {
        return;
    }
    let i = t as usize;
    let wants = ctx.trade.wants(ctx.tick);
    let got = wants.is_some_and(|(good, _)| match good {
        Good::Wood => ctx.world.chop(i),
        _ => ctx.world.take_resource(i) == Some(Resource::Stone),
    });
    let mut n = u32::from(v.carrying.map_or(0, |(_, n)| n));
    if let Some((good, _)) = wants.filter(|_| got) {
        n += 1;
        v.carrying = Some((good, n as u8));
    }
    let more = match wants {
        Some((good, left)) => {
            let kind = trade::kind_of(good);
            got && n < left && ctx.world.offers(i, kind)
        }
        None => false,
    };
    if more && n < u32::from(ctx.cfg.villagers.carry_capacity) {
        v.task.timer = unit_ticks(v, ctx);
        return;
    }
    if ctx.claims[i] == v.id + 1 {
        ctx.claims[i] = 0;
    }
    to_the_cart(v, ctx);
}

/// Somebody with nothing better to do takes home what they have found, goes
/// for something they notice, or now and then sets out for something farther
/// off. By day only, and children never go far. False: a wander it is.
fn fetch(v: &mut Villager, s: u32, ctx: &mut Ctx) -> bool {
    if ctx.finds.held_by(v.id).is_some() {
        let store = drop_point(v, ctx);
        begin(v, Action::Fetch, s, Some(store));
        request_path(v, store, Leg::Camp, ctx);
        return true;
    }
    if ctx.night || v.carrying.is_some() {
        return false;
    }
    let c = &ctx.cfg.finds;
    let child = v.is_child(ctx.tick, ctx.cfg);
    let fed = v.need(NeedKind::Food).min(v.need(NeedKind::Rest)) >= NEED_MAX / 4;
    if !fed {
        return false;
    }
    let buried = ctx.finds.treasure().filter(|_| !child).map(|t| t.tile);
    let lying = ctx.finds.items().iter().map(|f| f.tile);
    let w = ctx.world.width();
    let nearest = lying
        .chain(buried)
        .filter(|&t| ctx.claims[t as usize] == 0 && !v.failed_targets.contains(&t))
        .map(|t| (chebyshev(w, v.tile, t), t))
        .min();
    let Some((far, t)) = nearest else {
        return false;
    };
    let notice = if child { c.child_notice } else { c.notice };
    if far > notice && (child || ctx.rng.below(100) >= c.outing_pct) {
        return false;
    }
    let a = if Some(t) == buried {
        Action::Dig
    } else {
        Action::Fetch
    };
    begin(v, a, s, Some(t));
    claim(ctx, t, v.id);
    request_path(v, t, Leg::Target, ctx);
    true
}

/// How far somebody goes for stone when a building waits for it.
const FAR: u32 = 160;

/// The next building waits for more stone than is on its way, and `v` may go
/// `FAR` for it: by day, fed and rested, and children never. A way that long
/// takes much looking for, so whoever found none stays near until tomorrow.
fn goes_far_for_stone(v: &Villager, ctx: &Ctx) -> bool {
    let far = |&t: &u32| is_far(ctx.world, ctx.camp.tile, t, ctx.cfg);
    ctx.camp.stone + ctx.far.coming < ctx.build_need.1
        && !ctx.night
        && v.need(NeedKind::Food).min(v.need(NeedKind::Rest)) >= FIT_TO_WORK
        && !v.is_child(ctx.tick, ctx.cfg)
        && !v.failed_targets.iter().any(far)
}

/// Where `v` would forage, chop, or quarry now.
fn nearest_to_gather(v: &Villager, a: Action, ctx: &mut Ctx) -> Option<u32> {
    let kind = match a {
        Action::Forage => ResKind::Food,
        Action::Chop => ResKind::Wood,
        _ => ResKind::Stone,
    };
    let far = a == Action::Quarry && goes_far_for_stone(v, ctx);
    let mut free = to_be_had(v, ctx.world, ctx.camp.tile, ctx.claims, ctx.pf, kind);
    let radius = ctx.cfg.villagers.search_radius;
    let near = ctx
        .world
        .nearest_offering_in(kind, v.tile, radius, &mut free);
    let failed = &ctx.far.failed;
    let untried = |look| {
        let known = matches!(look, Look::Tile(t) if failed.binary_search(&t).is_ok());
        !known && free(look)
    };
    near.or_else(|| far.then(|| ctx.world.nearest_offering_in(kind, v.tile, FAR, untried))?)
}

fn looks_around(v: &Villager, ctx: &Ctx) -> bool {
    let thinks = u64::from(ctx.cfg.villagers.decide_every_ticks.max(1));
    ((ctx.tick + u64::from(v.id)) / thinks).is_multiple_of(LOOK_EVERY)
}

/// There is somewhere for `v` to do `a`, as far as that takes looking for.
fn has_a_place(v: &Villager, a: Action, ctx: &mut Ctx) -> bool {
    match a {
        Action::Forage | Action::Chop | Action::Quarry => nearest_to_gather(v, a, ctx).is_some(),
        _ => true,
    }
}

fn try_start(v: &mut Villager, a: Action, s: u32, ctx: &mut Ctx) -> bool {
    let cfg = ctx.cfg;
    let vc = &cfg.villagers;
    match a {
        Action::Idle
        | Action::Explore
        | Action::Fetch
        | Action::Dig
        | Action::Gather
        | Action::Haul
        | Action::Pack
        | Action::Mend
        | Action::Sit
        | Action::Sketch
        | Action::Fell
        | Action::Clear
        | Action::Plant
        | Action::DigOut
        | Action::FillIn
        | Action::Level
        | Action::CartOff
        | Action::Uproot => false,
        Action::Eat => {
            if matches!(v.carrying, Some((Good::Food, n)) if n > 0) {
                begin(v, a, s, None);
                v.task.stage = Stage::Work;
                v.task.timer = EAT_TICKS;
                true
            } else if ctx.camp.food > 0 {
                let store = drop_point(v, ctx);
                begin(v, a, s, Some(store));
                request_path(v, store, Leg::Target, ctx);
                true
            } else {
                false
            }
        }
        Action::Forage | Action::Chop | Action::Quarry => {
            let Some(t) = nearest_to_gather(v, a, ctx) else {
                return false;
            };
            if a == Action::Quarry {
                ctx.far.coming += u32::from(vc.carry_capacity);
            }
            begin(v, a, s, Some(t));
            claim(ctx, t, v.id);
            request_path(v, t, Leg::Target, ctx);
            true
        }
        Action::Deliver => {
            if v.carrying.is_none() {
                return false;
            }
            let store = drop_point(v, ctx);
            begin(v, a, s, Some(store));
            request_path(v, store, Leg::Camp, ctx);
            true
        }
        Action::Sleep => {
            // With no way home today they sleep where they are.
            let hut = home_building(v, ctx.buildings).map(|b| b.tile);
            let hut = hut.filter(|t| !v.failed_targets.contains(t));
            begin(v, a, s, hut);
            match hut {
                Some(t) => request_path(v, t, Leg::Target, ctx),
                None => {
                    v.sleeping = true;
                    v.task.stage = Stage::Work;
                }
            }
            true
        }
        Action::Socialize => {
            ctx.scratch.clear();
            ctx.spatial.query(v.tile, SOCIAL_RADIUS, ctx.scratch);
            let w = ctx.world.width();
            let partner = ctx
                .scratch
                .iter()
                .map(|&(i, t)| (ctx.seen[i as usize], t))
                .filter(|(s, _)| s.id != v.id && !s.sleeping)
                .min_by_key(|(s, t)| (chebyshev(w, v.tile, *t), s.id));
            let Some((p, t)) = partner else { return false };
            begin(v, a, s, Some(t));
            v.task.partner = Some(p.id);
            request_path(v, t, Leg::Target, ctx);
            true
        }
        Action::Build => {
            let Some(site) = ctx.buildings.iter().find(|b| !b.complete()).map(|b| b.tile) else {
                return false;
            };
            begin(v, a, s, Some(site));
            request_path(v, site, Leg::Target, ctx);
            true
        }
        Action::Wander if ctx.finds.held_by(v.id).is_none() && see_to(v, s, ctx) => true,
        Action::Wander if shape(v, s, ctx) => true,
        Action::Wander if sketch(v, false, ctx) => true,
        Action::Wander
            if ctx.finds.held_by(v.id).is_none() && load_cart(v, s, ctx) || fetch(v, s, ctx) =>
        {
            true
        }
        Action::Wander => {
            let (w, h) = (ctx.world.width() as i64, ctx.world.height() as i64);
            let (x, y) = ((v.tile as i64) % w, (v.tile as i64) / w);
            // Failing at it gets whoever is shut in out (`process_paths`).
            let from = v.path_origin();
            let shut_in = !ctx.pf.reaches(ctx.world, from, ctx.camp.tile);
            for _ in 0..8 {
                let dx = i64::from(ctx.rng.below(2 * WANDER_RADIUS + 1)) - i64::from(WANDER_RADIUS);
                let dy = i64::from(ctx.rng.below(2 * WANDER_RADIUS + 1)) - i64::from(WANDER_RADIUS);
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= w || ny >= h {
                    continue;
                }
                let t = (ny * w + nx) as u32;
                if passable(ctx.world, t)
                    && ctx.world.is_known(t as usize)
                    && wander_target_ok(w as u32, ctx.camp.tile, v.tile, t)
                    && (shut_in || ctx.pf.gets_to(ctx.world, from, t))
                {
                    begin(v, a, s, Some(t));
                    request_path(v, t, Leg::Target, ctx);
                    return true;
                }
            }
            false
        }
    }
}

/// The tile `v` holds a claim on, if any. A claim is taken when a task of
/// gathering, fetching, or digging starts and released once gathering stops (before the walk
/// back to camp), so it is fully determined by the task stage. That lets the
/// claims layer be rebuilt exactly after a load.
pub fn claimed_tile(v: &Villager) -> Option<u32> {
    let takes = v.task.action.gathers().is_some()
        || matches!(
            v.task.action,
            Action::Fetch
                | Action::Dig
                | Action::Haul
                | Action::Mend
                | Action::Sit
                | Action::Sketch
        )
        || shapes_with(v.task.action);
    let holding = takes
        && matches!(
            v.task.stage,
            Stage::AwaitPath(Leg::Target | Leg::Side)
                | Stage::Walk(Leg::Target | Leg::Side)
                | Stage::Work
        );
    if holding { v.task.target } else { None }
}

/// Finish or abandon the current task, releasing any claim.
pub fn end_task(v: &mut Villager, claims: &mut [u32]) {
    if let Some(t) = claimed_tile(v)
        && claims[t as usize] == v.id + 1
    {
        claims[t as usize] = 0;
    }
    v.sleeping = false;
    v.task.stage = Stage::Idle;
    v.task.action = Action::Idle;
    v.task.target = None;
    v.task.partner = None;
    v.task.score = 0;
}

// ---------------------------------------------------------------- execution

fn eat_one(v: &mut Villager, ctx: &Ctx) {
    add_need(v, NeedKind::Food, ctx.cfg.villagers.food_per_item);
}

fn take_carried(v: &mut Villager, g: Good) -> bool {
    match &mut v.carrying {
        Some((cg, n)) if *cg == g && *n > 0 => {
            *n -= 1;
            if *n == 0 {
                v.carrying = None;
            }
            true
        }
        _ => false,
    }
}

fn deposit(v: &mut Villager, camp: &mut Camp, tally: &mut DayTally) {
    if let Some((g, n)) = v.carrying.take() {
        camp.add(g, u32::from(n));
        if g != Good::Food {
            tally.goods += u32::from(n);
        }
    }
}

/// The tile to go by from `a` to `b` when they touch only at a corner: an
/// open one of the two beside both. None for a straight step.
fn corner(world: &World, a: u32, b: u32) -> Option<u32> {
    let w = world.width();
    if a % w == b % w || a / w == b / w {
        return None;
    }
    let sides = [a / w * w + b % w, b / w * w + a % w];
    let open = sides.into_iter().find(|&c| passable(world, c));
    Some(open.unwrap_or(sides[0]))
}

/// Per-tick movement plus the current task's stage logic.
pub fn act(v: &mut Villager, ctx: &mut Ctx) {
    let cfg = ctx.cfg;
    let vc = &cfg.villagers;
    if v.next.is_none()
        && let Some(n) = v.path.pop()
    {
        // A diagonal step, from a save made before villagers walked in 4
        // directions: go by its corner first.
        let n = match corner(ctx.world, v.tile, n) {
            Some(c) => {
                v.path.push(n);
                c
            }
            None => n,
        };
        if passable(ctx.world, n) {
            v.next = Some(n);
        } else {
            // The land changed under the path (terraforming): give up and
            // re-plan rather than walk into water.
            v.path.clear();
            end_task(v, ctx.claims);
        }
    }
    if v.next.is_some_and(|n| !passable(ctx.world, n)) {
        // A building site went up on the tile ahead mid-step: stay put and
        // re-plan rather than walk into its walls.
        v.next = None;
        v.progress = 0;
        v.path.clear();
        end_task(v, ctx.claims);
    }
    if let Some(n) = v.next {
        let cost = step_cost(ctx.world, v.tile, n).unwrap_or(10).max(1);
        let mut speed = vc.walk_speed * 10 / cost;
        if v.need(NeedKind::Food) == 0 {
            speed = speed * vc.weak_speed_pct / 100;
        }
        v.progress += speed.max(1);
        if v.progress >= STEP {
            v.tile = n;
            v.next = None;
            v.progress = if v.path.is_empty() {
                0
            } else {
                v.progress - STEP
            };
        }
    }

    match v.task.stage {
        Stage::Walk(leg) if v.next.is_none() && v.path.is_empty() => arrive(v, leg, ctx),
        // Walking runs every tick; work only on the villager's slow ticks.
        Stage::Work if cfg.time.is_slow_tick(ctx.tick, v.id) => work(v, ctx),
        _ => {}
    }
}

fn arrive(v: &mut Villager, leg: Leg, ctx: &mut Ctx) {
    let cfg = ctx.cfg;
    let vc = &cfg.villagers;
    if leg == Leg::Cart {
        if let Some((good, n)) = v.carrying {
            // What there is no room for goes home.
            let left = u32::from(n) - ctx.trade.load(good, u32::from(n), ctx.tick);
            v.carrying = (left > 0).then_some((good, left as u8));
        }
        end_task(v, ctx.claims);
        return;
    }
    if leg == Leg::Camp {
        deposit(v, ctx.camp, ctx.tally);
        end_task(v, ctx.claims);
        return;
    }
    match v.task.action {
        Action::Eat => {
            v.task.stage = Stage::Work;
            v.task.timer = EAT_TICKS;
        }
        Action::Forage | Action::Chop | Action::Quarry => {
            v.task.stage = Stage::Work;
            v.task.timer = unit_ticks(v, ctx);
        }
        Action::Haul => {
            v.task.stage = Stage::Work;
            v.task.timer = unit_ticks(v, ctx);
        }
        Action::Pack => {
            v.task.stage = Stage::Work;
            v.task.timer = unit_ticks(v, ctx);
        }
        Action::Fetch | Action::Dig => {
            v.task.stage = Stage::Work;
            v.task.timer = dig_ticks(v.task.action, unit_ticks(v, ctx));
        }
        Action::Gather => {
            v.task.stage = Stage::Work;
            ctx.gather.arrived(v.id);
            let picnic = ctx.gather.now().is_some_and(|g| g.kind == Kind::Picnic);
            if picnic && ctx.camp.take(Good::Food, 1) {
                eat_one(v, ctx);
            }
        }
        Action::Sleep => {
            v.sleeping = true;
            v.task.stage = Stage::Work;
        }
        Action::Socialize => {
            let w = ctx.world.width();
            let near = v.task.partner.and_then(|p| {
                ctx.seen
                    .binary_search_by_key(&p, |s| s.id)
                    .ok()
                    .map(|i| ctx.seen[i])
            });
            match near {
                Some(s) if chebyshev(w, s.tile, v.tile) <= 2 && !s.sleeping => {
                    v.task.stage = Stage::Work;
                    v.task.timer = vc.chat_ticks;
                }
                _ => end_task(v, ctx.claims),
            }
        }
        Action::Build => v.task.stage = Stage::Work,
        Action::Mend => {
            v.task.stage = Stage::Work;
            v.task.timer = cfg.troubles.mend_ticks;
        }
        Action::Sit => {
            v.task.stage = Stage::Work;
            v.task.timer = SIT_TICKS;
        }
        Action::Sketch => {
            v.task.stage = Stage::Work;
            v.task.timer = cfg.notes.draw_ticks;
        }
        Action::Fell
        | Action::Clear
        | Action::Plant
        | Action::DigOut
        | Action::FillIn
        | Action::Level
        | Action::CartOff
        | Action::Uproot => {
            v.task.stage = Stage::Work;
            if let Some(job) = Job::of(v.task.action) {
                v.task.timer = round_ticks(v, job, ctx);
            }
        }
        Action::Deliver => {
            deposit(v, ctx.camp, ctx.tally);
            end_task(v, ctx.claims);
        }
        // At an edge of the known land: `explore` looks and goes on.
        Action::Explore => v.task.stage = Stage::Work,
        Action::Wander | Action::Idle => end_task(v, ctx.claims),
    }
}

/// Slow ticks to pick a thing up, or for one dig.
fn dig_ticks(a: Action, per_dig: u32) -> u32 {
    if a == Action::Dig { per_dig } else { 1 }
}

fn work(v: &mut Villager, ctx: &mut Ctx) {
    let cfg = ctx.cfg;
    let vc = &cfg.villagers;
    match v.task.action {
        Action::Eat => {
            v.task.timer = v.task.timer.saturating_sub(1);
            if v.task.timer == 0 {
                if take_carried(v, Good::Food) || ctx.camp.take(Good::Food, 1) {
                    eat_one(v, ctx);
                }
                end_task(v, ctx.claims);
            }
        }
        Action::Forage | Action::Chop | Action::Quarry => {
            v.task.timer = v.task.timer.saturating_sub(1);
            if v.task.timer > 0 {
                return;
            }
            let Some(t) = v.task.target else {
                end_task(v, ctx.claims);
                return;
            };
            let i = t as usize;
            let good = v.task.action.gathers().expect("gather action");
            let got = match v.task.action {
                Action::Forage => match ctx.world.take_resource(i) {
                    Some(Resource::Crop) => {
                        ctx.tally.crops += 1;
                        true
                    }
                    r => r == Some(Resource::Berries),
                },
                Action::Chop => ctx.world.chop(i),
                _ => ctx.world.take_resource(i) == Some(Resource::Stone),
            };
            if got {
                let n = v.carrying.map_or(0, |(_, n)| n);
                v.carrying = Some((good, n + 1));
            }
            let full = v.carrying.is_some_and(|(_, n)| n >= vc.carry_capacity);
            let exhausted = !got
                || match v.task.action {
                    Action::Chop => ctx.world.terrain_at(i) != Terrain::Forest,
                    _ => ctx.world.amount_at(i) == 0,
                };
            if full || exhausted {
                if v.task.action == Action::Forage
                    && v.deficit(NeedKind::Food) > 500
                    && take_carried(v, Good::Food)
                {
                    eat_one(v, ctx);
                }
                if ctx.claims[i] == v.id + 1 {
                    ctx.claims[i] = 0;
                }
                if v.carrying.is_some() {
                    let store = drop_point(v, ctx);
                    request_path(v, store, Leg::Camp, ctx);
                } else {
                    end_task(v, ctx.claims);
                }
            } else {
                v.task.timer = unit_ticks(v, ctx);
            }
        }
        Action::Fetch | Action::Dig => {
            v.task.timer = v.task.timer.saturating_sub(1);
            let Some(t) = v.task.target.filter(|_| v.task.timer == 0) else {
                return;
            };
            let got = if v.task.action == Action::Fetch {
                ctx.finds.pick(t, v.id).then_some(true)
            } else {
                ctx.finds.dig(t, v.id, cfg.finds.treasure.digs)
            };
            match got {
                Some(true) => {
                    if ctx.claims[t as usize] == v.id + 1 {
                        ctx.claims[t as usize] = 0;
                    }
                    let store = drop_point(v, ctx);
                    request_path(v, store, Leg::Camp, ctx);
                }
                Some(false) => v.task.timer = unit_ticks(v, ctx),
                // It moved, or it was gone with the day.
                None => end_task(v, ctx.claims),
            }
        }
        Action::Sleep => {
            if slept_enough(v, ctx) {
                end_task(v, ctx.claims);
            }
        }
        Action::Socialize => {
            add_need(v, NeedKind::Social, vc.chat_restore);
            v.task.timer = v.task.timer.saturating_sub(1);
            if v.task.timer == 0 {
                if let Some(p) = v.task.partner {
                    v.bump_affinity(p, cfg.life.affinity_slots);
                }
                end_task(v, ctx.claims);
            }
        }
        Action::Build => {
            let site = v.task.target;
            let open = |b: &Building| Some(b.tile) == site && !b.complete();
            match ctx.buildings.iter().position(open) {
                Some(i) => {
                    let work = build_work(v, ctx.buildings[i].id, ctx);
                    let b = &mut ctx.buildings[i];
                    b.progress = (b.progress + work).min(b.required);
                    if b.complete() {
                        end_task(v, ctx.claims);
                    }
                }
                None => end_task(v, ctx.claims),
            }
        }
        Action::Gather => match ctx.gather.now().map(|g| g.kind) {
            Some(k) if gather::fit(v, k) => {
                add_need(v, NeedKind::Social, vc.chat_restore);
                if k == Kind::Feast {
                    add_need(v, NeedKind::Food, FEAST_FOOD);
                }
            }
            _ => end_task(v, ctx.claims),
        },
        Action::Haul => match v.task.target {
            Some(t) => haul(v, t, ctx),
            None => end_task(v, ctx.claims),
        },
        Action::Pack => pack(v, ctx),
        Action::Mend => {
            v.task.timer = v.task.timer.saturating_sub(1);
            let leaks = ctx.troubles.to_mend(ctx.tick, cfg).is_some();
            if leaks && v.task.timer > 0 {
                return;
            }
            if leaks {
                ctx.troubles.over(ctx.cal.day);
            }
            end_task(v, ctx.claims);
        }
        Action::Sit => {
            v.task.timer = v.task.timer.saturating_sub(1);
            if v.task.timer == 0 || !ctx.troubles.has_no_bed(v.id) {
                end_task(v, ctx.claims);
            }
        }
        Action::Sketch => {
            v.task.timer = v.task.timer.saturating_sub(1);
            let there = ctx.notes.drawn_by(v.id).is_some();
            if there && v.task.timer == 0 {
                ctx.notes.finish(v.id);
            }
            if !there || v.task.timer == 0 {
                end_task(v, ctx.claims);
            }
        }
        Action::Fell => shape_on(v, Job::Fell, ctx),
        Action::Clear | Action::CartOff | Action::Uproot => shape_on(v, Job::Clear, ctx),
        Action::Plant => shape_on(v, Job::Plant, ctx),
        Action::DigOut => shape_on(v, Job::Dig, ctx),
        Action::FillIn => shape_on(v, Job::Fill, ctx),
        Action::Level => shape_on(v, Job::Level, ctx),
        Action::Explore => {}
        Action::Deliver | Action::Wander | Action::Idle => end_task(v, ctx.claims),
    }
}

/// How fast `v` works, in percent: good spirits make them quicker, and what
/// they lack slower, except at gathering food.
fn work_pct(v: &Villager, ctx: &Ctx) -> u32 {
    let pct = if ctx.gather.cheerful(v.id, ctx.tick) {
        ctx.cfg.gatherings.work_pct
    } else {
        100
    };
    if v.task.action == Action::Forage {
        return pct;
    }
    pct * ctx.troubles.work_pct(v.id, ctx.gather, ctx.cfg) / 100
}

/// Slow ticks to gather one thing.
fn unit_ticks(v: &Villager, ctx: &Ctx) -> u32 {
    let ticks = ctx.cfg.villagers.work_ticks_per_unit;
    (ticks * 100 / work_pct(v, ctx)).max(1)
}

/// What `v` gets done on building `site` this slow tick: good friends of the
/// player are quicker at what they asked for, and so is anybody in good
/// spirits.
fn build_work(v: &Villager, site: u32, ctx: &Ctx) -> u32 {
    let (cfg, p) = (ctx.cfg, &ctx.cfg.people);
    let work = cfg.villagers.build_work_per_tick;
    let points = ctx.friends.friendship(v.id).points;
    let quick =
        ctx.bought.binary_search(&site).is_ok() && hearts(points, &cfg.neighbors) >= p.quick_hearts;
    let pct = work_pct(v, ctx) * if quick { p.quick_pct } else { 100 } / 100;
    if pct == 100 {
        return work;
    }
    // Whole numbers, spread evenly over the slow ticks.
    let n = ctx.tick / u64::from(cfg.time.pace.max(1));
    let by = |n: u64| n * u64::from(work * pct) / 100;
    (by(n + 1) - by(n)) as u32
}

/// Resolve queued path requests, at most `path_requests_per_tick`. Stale
/// requests (the villager has moved on to another task) are skipped without
/// using budget.
pub fn process_paths(
    villagers: &mut [Villager],
    queue: &mut VecDeque<PathRequest>,
    pf: &mut Pathfinder,
    world: &mut World,
    fire: u32,
    claims: &mut [u32],
    cfg: &SimConfig,
) {
    let vc = &cfg.villagers;
    let mut done = 0;
    while done < vc.path_requests_per_tick {
        let Some(req) = queue.pop_front() else { break };
        let Ok(i) = villagers.binary_search_by_key(&req.villager, |v| v.id) else {
            continue;
        };
        let v = &mut villagers[i];
        let Stage::AwaitPath(leg) = v.task.stage else {
            continue;
        };
        if v.task.serial != req.serial {
            continue;
        }
        done += 1;
        // Searches across walk components fail before searching, so "to
        // the end" is at most the villager's own component.
        let budget = if searched_to_the_end(v.task.action, leg) {
            u32::try_from(world.len()).unwrap_or(u32::MAX)
        } else {
            vc.path_max_nodes
        };
        let found = if approaches(v.task.action, leg) {
            pf.find_beside(world, req.from, req.to, budget)
        } else {
            pf.find(world, req.from, req.to, budget)
        };
        match found {
            Some(p) => {
                v.path = p;
                v.task.stage = Stage::Walk(leg);
            }
            None => {
                // The whole way was searched, so something stands in it. If
                // it is only trees (woods grown shut around the villager),
                // they clear the fewest and set out again.
                if searched_to_the_end(v.task.action, leg)
                    && let Some(trees) = pf.trees_in_the_way(world, req.from, req.to)
                    && !trees.is_empty()
                {
                    world.cut_through(&trees);
                    end_task(v, claims);
                    continue;
                }
                // Born in a house, standing where one went up, or shut in by
                // bushes, walls, and ledges.
                if v.next.is_none()
                    && let Some(t) = pf.way_out(world, v.tile, fire)
                {
                    v.tile = t;
                    v.progress = 0;
                    v.failed_targets.clear();
                    end_task(v, claims);
                    continue;
                }
                if v.failed_targets.len() >= MAX_FAILED {
                    v.failed_targets.remove(0);
                }
                v.failed_targets.push(req.to);
                end_task(v, claims);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::path::passable;
    use crate::{SimConfig, SimState};

    fn flat_town(size: u32, budget: u32) -> (SimConfig, SimState) {
        let mut cfg = SimConfig::embedded().unwrap().with_fast_clock();
        cfg.villagers.path_max_nodes = budget;
        let world = crate::world::tests::flat(size, size);
        let s = SimState::with_band(1, 0, world, SplitMix64::new(1), &cfg);
        (cfg, s)
    }

    #[test]
    fn a_wander_stays_on_the_leash_or_heads_back() {
        let w = 200;
        let at = |x: u32, y: u32| y * w + x;
        let camp = at(100, 100);
        // Near camp: anywhere within the leash.
        assert!(wander_target_ok(w, camp, at(100, 100), at(108, 92)));
        assert!(wander_target_ok(w, camp, at(125, 100), at(132, 100)));
        assert!(!wander_target_ok(w, camp, at(125, 100), at(133, 100)));
        // Out past the leash: only back toward camp, never farther out.
        assert!(wander_target_ok(w, camp, at(150, 100), at(145, 104)));
        assert!(wander_target_ok(w, camp, at(150, 100), at(150, 140)));
        assert!(!wander_target_ok(w, camp, at(150, 100), at(151, 100)));
    }

    #[test]
    fn trips_to_places_that_do_not_change_are_searched_to_the_end() {
        for a in [Action::Eat, Action::Deliver, Action::Sleep, Action::Build] {
            assert!(searched_to_the_end(a, Leg::Target), "{a:?}");
        }
        for a in [Action::Forage, Action::Chop, Action::Quarry] {
            assert!(!searched_to_the_end(a, Leg::Target), "{a:?}");
            assert!(searched_to_the_end(a, Leg::Camp), "{a:?} home");
        }
        for a in [Action::Wander, Action::Socialize, Action::Idle] {
            assert!(!searched_to_the_end(a, Leg::Target), "{a:?}");
        }
    }

    #[test]
    fn wanderers_stay_near_camp() {
        let (cfg, mut s) = flat_town(192, 20_000);
        let w = s.world.width();
        let mut farthest = 0;
        for _ in 0..30_000 {
            s.step(&cfg);
            for v in &s.villagers {
                farthest = farthest.max(chebyshev(w, v.tile, s.camp.tile));
            }
        }
        assert!(
            farthest <= WANDER_LEASH + 1,
            "a villager strayed {farthest} tiles from camp"
        );
    }

    #[test]
    fn a_villager_far_from_camp_with_goods_gets_home_past_a_long_wall() {
        // A pond wall across the map between the villager and camp, open
        // only at its east end: far more searching than the budget allows.
        let (cfg, mut s) = flat_town(128, 400);
        let w = s.world.width();
        let (cx, cy) = s.world.xy(s.camp.tile as usize);
        let (wall_y, start_y) = if cy < 64 {
            (cy + 12, cy + 40)
        } else {
            (cy - 12, cy - 40)
        };
        for x in 0..w - 4 {
            let i = s.world.idx(x, wall_y);
            s.world.set_terrain(i, Terrain::ShallowWater);
        }
        s.world.refresh_passage();
        let start = s.world.idx(cx, start_y) as u32;
        assert!(passable(&s.world, start));
        let v = &mut s.villagers[0];
        let id = v.id;
        v.tile = start;
        v.next = None;
        v.path.clear();
        v.progress = 0;
        v.task = Task::idle();
        v.needs = [NEED_MAX; 4];
        v.carrying = Some((Good::Wood, 4));
        v.failed_targets.clear();
        let mut home = None;
        for _ in 0..6_000 {
            s.step(&cfg);
            let v = s.villager(id).unwrap();
            if v.carrying.is_none() {
                home = Some(v.tile);
                break;
            }
        }
        let tile = home.expect("the wood was never delivered");
        assert!(
            chebyshev(w, tile, s.camp.tile) <= 1,
            "delivered at {:?}, camp at {:?}",
            s.world.xy(tile as usize),
            (cx, cy)
        );
        // Others may fail to wander across the wall; the traveler never
        // fails a search on the way home.
        let failed = &s.villager(id).unwrap().failed_targets;
        assert!(failed.is_empty(), "failed searches home: {failed:?}");
    }

    /// Everywhere a villager could walk from `from`.
    fn walk_from(w: &World, from: u32) -> Vec<bool> {
        let mut seen = vec![false; w.len()];
        seen[from as usize] = true;
        let mut stack = vec![from];
        while let Some(i) = stack.pop() {
            let (x, y) = w.xy(i as usize);
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let (a, b) = (x as i32 + dx, y as i32 + dy);
                    if a < 0 || b < 0 || a >= w.width() as i32 || b >= w.height() as i32 {
                        continue;
                    }
                    let j = w.idx(a as u32, b as u32);
                    if !seen[j] && crate::path::step_cost(w, i, j as u32).is_some() {
                        seen[j] = true;
                        stack.push(j as u32);
                    }
                }
            }
        }
        seen
    }

    /// A town with a thick wood grown over a corner of the map, and an open
    /// tile deep inside it that no way leads out of.
    fn town_with_a_sealed_gap() -> (SimConfig, SimState, u32) {
        let (cfg, mut s) = flat_town(128, 20_000);
        let (cx, cy) = s.world.xy(s.camp.tile as usize);
        let (x0, y0) = (if cx < 64 { 84 } else { 4 }, if cy < 64 { 84 } else { 4 });
        for y in y0..y0 + 40 {
            for x in x0..x0 + 40 {
                let i = s.world.idx(x, y);
                s.world.plant_forest(i, 5);
            }
        }
        s.world.refresh_passage();
        let beside_camp = (0..s.world.len() as u32)
            .find(|&t| beside(&s.world, t, s.camp.tile))
            .unwrap();
        let open = walk_from(&s.world, beside_camp);
        let gap = (y0 + 10..y0 + 30)
            .flat_map(|y| (x0 + 10..x0 + 30).map(move |x| (x, y)))
            .map(|(x, y)| s.world.idx(x, y) as u32)
            .find(|&t| passable(&s.world, t) && !open[t as usize])
            .expect("a gap in the woods with no way out");
        (cfg, s, gap)
    }

    fn strand(s: &mut SimState, tile: u32) -> u32 {
        s.camp.food = 200;
        let v = &mut s.villagers[0];
        v.tile = tile;
        v.next = None;
        v.path.clear();
        v.progress = 0;
        v.task = Task::idle();
        v.needs = [NEED_MAX; 4];
        v.needs[NeedKind::Food as usize] = 0;
        v.carrying = None;
        v.failed_targets.clear();
        v.id
    }

    #[test]
    fn a_villager_the_woods_closed_around_clears_a_way_home_to_eat() {
        let (cfg, mut s, gap) = town_with_a_sealed_gap();
        let id = strand(&mut s, gap);
        let trees = |w: &World| (0..w.len()).filter(|&i| w.tree_at(i)).count();
        let before = trees(&s.world);
        let ate = (0..6_000).any(|_| {
            s.step(&cfg);
            s.villager(id)
                .is_some_and(|v| v.need(NeedKind::Food) > NEED_MAX / 4)
        });
        let v = s.villager(id).unwrap();
        assert!(ate, "still stuck at {:?}", s.world.xy(v.tile as usize));
        // A way out, not a clearing: the wood stands.
        let cut = before - trees(&s.world).min(before);
        assert!(cut <= 60, "{cut} of {before} trees gone");
    }

    #[test]
    fn a_villager_a_tree_grew_on_top_of_gets_home_too() {
        let (cfg, mut s, gap) = town_with_a_sealed_gap();
        let (x, y) = s.world.xy(gap as usize);
        let tree = (0..8u32)
            .flat_map(|d| [s.world.idx(x + d, y), s.world.idx(x, y + d)])
            .find(|&i| s.world.tree_at(i))
            .unwrap() as u32;
        let id = strand(&mut s, tree);
        let ate = (0..6_000).any(|_| {
            s.step(&cfg);
            s.villager(id)
                .is_some_and(|v| v.need(NeedKind::Food) > NEED_MAX / 4)
        });
        assert!(ate, "still stuck under the tree");
    }

    #[test]
    fn a_fire_the_woods_grew_shut_around_is_opened_again() {
        let (cfg, mut s) = flat_town(128, 20_000);
        s.camp.tile = s.world.idx(64, 64) as u32;
        let around = crate::camp::neighbors8(&s.world, s.camp.tile);
        for &t in &around {
            s.world.plant_forest(t as usize, 5);
            if !s.world.tree_at(t as usize) {
                let bush = Resource::Berries;
                s.world.set_resource_for_test(t as usize, bush, 0);
            }
        }
        s.world.refresh_passage();
        let shut = !around.iter().any(|&t| passable(&s.world, t));
        assert!(shut, "a side of the fire is open");
        // Nobody needs to fell one for its wood.
        s.camp.wood = 1_000;
        for v in &mut s.villagers {
            v.tile = s.camp.tile + 6 * s.world.width();
        }
        let far = s.camp.tile + 8 * s.world.width();
        let id = strand(&mut s, far);
        let ate = (0..6_000).any(|_| {
            s.step(&cfg);
            let v = s.villager(id).unwrap();
            v.need(NeedKind::Food) > NEED_MAX / 4
        });
        assert!(ate, "nobody can get to the fire");
    }

    /// A town with nothing on its land but one rock, farther off than
    /// anybody looks for stone.
    fn one_rock_far_off(wood: u32, stone: u32) -> (SimConfig, SimState) {
        let (cfg, mut s) = flat_town(256, 20_000);
        let far = cfg.villagers.search_radius + WANDER_LEASH + 10;
        let (cx, cy) = s.world.xy(s.camp.tile as usize);
        let x = if cx < 128 { cx + far } else { cx - far };
        let rock = s.world.idx(x, cy);
        s.world.set_resource_for_test(rock, Resource::Stone, 12);
        s.world.refresh_passage();
        s.camp.food = 1_000;
        (s.camp.wood, s.camp.stone) = (wood, stone);
        (cfg, s)
    }

    #[test]
    fn stone_a_house_waits_for_is_fetched_from_far_off() {
        let (cfg, mut s) = one_rock_far_off(40, 8);
        let built = (0..30_000).any(|_| {
            s.step(&cfg);
            !s.buildings.is_empty()
        });
        assert!(built, "no house, with {} stone", s.camp.stone);
    }

    #[test]
    fn nobody_goes_far_for_stone_no_house_waits_for() {
        // Enough for the house, which waits for wood.
        let (cfg, mut s) = one_rock_far_off(0, 12);
        for _ in 0..20_000 {
            s.step(&cfg);
            assert!(s.villagers.iter().all(|v| v.task.action != Action::Quarry));
        }
        assert_eq!(s.camp.stone, 12);
    }

    #[test]
    fn no_more_go_far_for_stone_than_a_house_waits_for() {
        let (cfg, mut s) = one_rock_far_off(40, 8);
        let (rx, ry) = {
            let rock = (0..s.world.len()).find(|&t| s.world.resource_at(t) == Resource::Stone);
            s.world.xy(rock.unwrap())
        };
        for d in 1..12 {
            let t = s.world.idx(rx, ry + d);
            s.world.set_resource_for_test(t, Resource::Stone, 12);
        }
        s.world.refresh_passage();
        let short = cfg.buildings.hut.stone - s.camp.stone;
        let enough = short.div_ceil(cfg.villagers.carry_capacity.into()) as usize;
        let mut went = false;
        for _ in 0..30_000 {
            s.step(&cfg);
            if !s.buildings.is_empty() {
                break;
            }
            let at_it = |v: &&Villager| v.task.action == Action::Quarry;
            let n = s.villagers.iter().filter(at_it).count();
            assert!(n <= enough, "{n} of {enough} at once");
            went |= n > 0;
        }
        assert!(went && !s.buildings.is_empty(), "no house");
    }

    #[test]
    fn stone_too_hard_to_get_to_is_not_tried_over_and_over() {
        // Rocks all along the far side, all past what a search may take.
        let (mut cfg, mut s) = one_rock_far_off(40, 8);
        cfg.villagers.path_max_nodes = 60;
        let rock = (0..s.world.len()).find(|&t| s.world.resource_at(t) == Resource::Stone);
        let (rx, ry) = s.world.xy(rock.unwrap());
        for d in 1..30 {
            let t = s.world.idx(rx, ry + d);
            s.world.set_resource_for_test(t, Resource::Stone, 12);
        }
        s.world.refresh_passage();
        let far = |s: &SimState, t: u32| {
            chebyshev(s.world.width(), t, s.camp.tile) > cfg.villagers.search_radius
        };
        let mut tries = std::collections::BTreeSet::new();
        // Less than a day, so that nobody has begun anew.
        for _ in 0..cfg.time.ticks_per_day / 2 {
            s.step(&cfg);
            for v in &s.villagers {
                let failed = v.failed_targets.iter().filter(|&&t| far(&s, t));
                tries.extend(failed.map(|&t| (v.id, t)));
            }
        }
        let rocks: std::collections::BTreeSet<_> = tries.iter().map(|t| t.1).collect();
        assert!(!tries.is_empty(), "nobody tried");
        assert!(tries.len() <= s.villagers.len(), "{} tries", tries.len());
        assert_eq!(rocks.len(), tries.len(), "a rock was tried twice");
    }

    /// A house in the open, with bushes by the two sides of its own corner
    /// that are not walls, and somebody hungry on that corner.
    fn boxed_in_a_house() -> (SimConfig, SimState, u32, u32) {
        let (cfg, mut s) = flat_town(128, 20_000);
        let (cx, cy) = s.world.xy(s.camp.tile as usize);
        let x = if cx < 64 { cx + 24 } else { cx - 24 };
        let y = if cy < 64 { cy + 24 } else { cy - 24 };
        let corner = s.world.idx(x, y) as u32;
        for t in crate::camp::footprint(&s.world, BuildingKind::Hut, corner) {
            s.world.set_structure(t as usize, true);
        }
        for (x, y) in [(x - 1, y), (x, y + 1)] {
            let i = s.world.idx(x, y);
            s.world.set_resource_for_test(i, Resource::Berries, 0);
        }
        s.world.refresh_passage();
        let id = strand(&mut s, corner);
        (cfg, s, id, corner)
    }

    #[test]
    fn whoever_is_boxed_in_a_house_comes_out_on_its_other_side() {
        let (cfg, mut s, id, corner) = boxed_in_a_house();
        let w = s.world.width();
        let mut last = corner;
        let ate = (0..6_000).any(|_| {
            s.step(&cfg);
            let v = s.villager(id).unwrap();
            let far = chebyshev(w, last, v.tile);
            assert!(far <= 2, "{far} tiles at once");
            last = v.tile;
            v.need(NeedKind::Food) > NEED_MAX / 4
        });
        assert!(ate, "still in the house");
    }

    #[test]
    fn whoever_the_bushes_closed_around_pushes_through() {
        let (cfg, mut s) = flat_town(128, 20_000);
        let (cx, cy) = s.world.xy(s.camp.tile as usize);
        let x = if cx < 64 { cx + 24 } else { cx - 24 };
        let y = if cy < 64 { cy + 24 } else { cy - 24 };
        let spot = s.world.idx(x, y) as u32;
        for t in crate::camp::neighbors8(&s.world, spot) {
            let bush = Resource::Berries;
            s.world.set_resource_for_test(t as usize, bush, 0);
        }
        s.world.refresh_passage();
        let id = strand(&mut s, spot);
        let ate = (0..6_000).any(|_| {
            s.step(&cfg);
            s.villager(id).unwrap().need(NeedKind::Food) > NEED_MAX / 4
        });
        assert!(ate, "still among the bushes");
        assert!(!passable(&s.world, spot - 1), "the bushes stand");
    }

    #[test]
    fn nobody_comes_out_of_a_house_across_water() {
        let (cfg, mut s, id, corner) = boxed_in_a_house();
        // A moat one tile from the walls.
        let (x, y) = s.world.xy(corner as usize);
        for b in y - 3..=y + 2 {
            for a in x - 2..=x + 3 {
                if a == x - 2 || a == x + 3 || b == y - 3 || b == y + 2 {
                    let i = s.world.idx(a, b);
                    s.world.set_terrain(i, Terrain::ShallowWater);
                }
            }
        }
        s.world.refresh_passage();
        for _ in 0..3_000 {
            s.step(&cfg);
            let Some(v) = s.villager(id) else { return };
            let far = chebyshev(s.world.width(), corner, v.tile);
            assert!(far <= 2, "over the moat");
        }
    }

    /// A finished building nobody can get to, with water all around it, near
    /// somebody who can walk to the fire.
    fn behind_a_moat(kind: BuildingKind) -> (SimConfig, SimState, u32) {
        let (cfg, mut s) = flat_town(128, 20_000);
        let (cx, cy) = s.world.xy(s.camp.tile as usize);
        let x = if cx < 64 { cx + 24 } else { cx - 24 };
        let y = if cy < 64 { cy + 24 } else { cy - 24 };
        for b in y - 3..=y + 2 {
            for a in x - 2..=x + 3 {
                if a == x - 2 || a == x + 3 || b == y - 3 || b == y + 2 {
                    let i = s.world.idx(a, b);
                    s.world.set_terrain(i, Terrain::ShallowWater);
                }
            }
        }
        s.world.refresh_passage();
        let mut house = Building::site(kind, s.world.idx(x, y) as u32);
        house.id = 900;
        house.progress = u32::MAX;
        s.buildings.push(house);
        assert!(s.buildings.iter().any(|b| b.id == 900 && b.complete()));
        let near = s.world.idx(x + 5, y) as u32;
        let id = strand(&mut s, near);
        (cfg, s, id)
    }

    #[test]
    fn whoever_cannot_get_home_sleeps_where_they_are_and_eats() {
        let (cfg, mut s, id) = behind_a_moat(BuildingKind::Hut);
        s.villagers[0].home = Some(900);
        s.villagers[0].needs[NeedKind::Rest as usize] = 0;
        let (mut slept, mut ate) = (false, false);
        for _ in 0..12_000 {
            s.step(&cfg);
            let v = s.villager(id).unwrap();
            slept |= v.sleeping;
            ate |= v.need(NeedKind::Food) > NEED_MAX / 4;
        }
        assert!(slept && ate, "slept {slept}, ate {ate}");
    }

    #[test]
    fn a_site_nobody_can_get_to_does_not_slow_the_town_down() {
        let (cfg, mut s, _) = behind_a_moat(BuildingKind::Hut);
        s.buildings.last_mut().unwrap().progress = 0;
        s.buildings.last_mut().unwrap().required = 600;
        s.step(&cfg);
        let (was, rev) = (s.path_stats().unwrap(), s.world.passage_rev());
        for _ in 0..3_000 {
            s.step(&cfg);
        }
        let now = s.path_stats().unwrap();
        let (failed, looked) = (
            now.failures - was.failures,
            now.tree_searches - was.tree_searches,
        );
        let changes = s.world.passage_rev() - rev;
        assert!(failed > 500, "only {failed} tries: nobody wants the site");
        assert!(
            looked <= 4 * (changes + 1),
            "{looked} looks over the whole land for {failed} tries and {changes} changes"
        );
    }

    /// More of a thing than anybody remembers failing at, on an island, and
    /// one farther off that can be walked to.
    fn most_of_it_on_an_island(what: Resource) -> (SimConfig, SimState, u32, u32) {
        let (cfg, mut s) = flat_town(128, 20_000);
        s.villagers.truncate(1);
        let (cx, cy) = s.world.xy(s.camp.tile as usize);
        let away = |c: u32, d: u32| if c < 64 { c + d } else { c - d };
        let (x, y) = (away(cx, 12), away(cy, 12));
        for b in y - 4..=y + 4 {
            for a in x - 4..=x + 4 {
                let i = s.world.idx(a, b);
                if a.abs_diff(x).max(b.abs_diff(y)) == 4 {
                    s.world.set_terrain(i, Terrain::ShallowWater);
                } else if (a + b) % 2 == 0 {
                    s.world.set_resource_for_test(i, what, 6);
                }
            }
        }
        let far = s.world.idx(away(cx, 30), cy);
        s.world.set_resource_for_test(far, what, 6);
        s.world.refresh_passage();
        let id = s.villagers[0].id;
        (cfg, s, id, far as u32)
    }

    #[test]
    fn food_nobody_can_walk_to_does_not_keep_them_from_the_food_behind_it() {
        let (cfg, mut s, id, far) = most_of_it_on_an_island(Resource::Berries);
        s.camp.food = 0;
        s.villagers[0].needs[NeedKind::Food as usize] = 0;
        let ate = (0..6_000).any(|_| {
            s.step(&cfg);
            s.villager(id).unwrap().need(NeedKind::Food) > 0
        });
        assert!(ate, "they never went to the bush they can walk to");
        assert!(s.world.amount_at(far as usize) < 6);
    }

    #[test]
    fn stone_nobody_can_walk_to_does_not_keep_them_from_the_stone_behind_it() {
        let (cfg, mut s, _, far) = most_of_it_on_an_island(Resource::Stone);
        s.camp.food = 500;
        s.camp.stone = 0;
        let took = (0..12_000).any(|_| {
            s.step(&cfg);
            s.world.amount_at(far as usize) < 6
        });
        assert!(took, "they never went to the stone they can walk to");
    }

    #[test]
    fn nobody_drops_what_they_do_for_stone_they_cannot_get_to() {
        let (cfg, mut s, _, far) = most_of_it_on_an_island(Resource::Stone);
        s.world.clear_resource(far as usize);
        s.world.refresh_passage();
        s.camp.food = 500;
        (s.camp.wood, s.camp.stone) = (500, 0);
        let first = s.villagers[0].task.serial;
        for _ in 0..6_000 {
            s.step(&cfg);
        }
        let begun = s.villagers[0].task.serial - first;
        assert!(begun < 200, "{begun} things begun in 6000 ticks");
    }

    #[test]
    fn nobody_wanders_towards_what_they_cannot_get_to() {
        let (cfg, mut s) = flat_town(96, 20_000);
        // Water all around the town, and land beyond it.
        let w = s.world.width();
        for i in 0..s.world.len() {
            if chebyshev(w, i as u32, s.camp.tile) == 7 {
                s.world.set_terrain(i, Terrain::ShallowWater);
            }
        }
        s.world.refresh_passage();
        s.camp.food = 500;
        (s.camp.wood, s.camp.stone) = (500, 500);
        let mut strolls = 0;
        for _ in 0..4_000 {
            s.step(&cfg);
            let out = |v: &&Villager| v.task.action == Action::Wander;
            strolls += s.villagers.iter().filter(out).count();
            let failed = s.villagers.iter().any(|v| !v.failed_targets.is_empty());
            assert!(!failed, "over the water");
        }
        assert!(strolls > 0);
    }

    #[test]
    fn whoever_cannot_get_to_the_store_eats_at_the_fire() {
        let (cfg, mut s, id) = behind_a_moat(BuildingKind::Storehouse);
        let ate = (0..6_000).any(|_| {
            s.step(&cfg);
            s.villager(id).unwrap().need(NeedKind::Food) > NEED_MAX / 4
        });
        assert!(ate, "they stand by the water");
    }

    #[test]
    fn no_tree_is_cleared_when_water_is_in_the_way() {
        let (cfg, mut s, gap) = town_with_a_sealed_gap();
        let (x, y) = s.world.xy(gap as usize);
        // A moat around the gap and the trees beside it.
        for d in 0..=12 {
            for (a, b) in [
                (x - 6 + d, y - 6),
                (x - 6 + d, y + 6),
                (x - 6, y - 6 + d),
                (x + 6, y - 6 + d),
            ] {
                let i = s.world.idx(a, b);
                s.world.set_terrain(i, Terrain::ShallowWater);
            }
        }
        s.world.refresh_passage();
        strand(&mut s, gap);
        let islet = |w: &World| {
            (y - 5..=y + 5)
                .flat_map(|b| (x - 5..=x + 5).map(move |a| (a, b)))
                .filter(|&(a, b)| w.tree_at(w.idx(a, b)))
                .count()
        };
        let before = islet(&s.world);
        assert!(before > 0);
        for _ in 0..300 {
            s.step(&cfg);
        }
        assert_eq!(islet(&s.world), before, "cut trees for nothing");
    }

    #[test]
    fn pressure_scales() {
        assert_eq!(pressure(0, 10), 1000);
        assert_eq!(pressure(5, 10), 500);
        assert_eq!(pressure(10, 10), 0);
        assert_eq!(pressure(3, 0), 0);
    }

    #[test]
    fn sq_curve_is_convex() {
        assert_eq!(sq(0), 0);
        assert_eq!(sq(500), 250);
        assert_eq!(sq(1000), 1000);
    }
}
