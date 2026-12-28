//! What villagers find: small things that turn up through the day on land
//! they know, and now and then a buried treasure.
//!
//! Whoever has nothing better to do picks one up or digs (`ai`), carries it
//! home, and there it pays. The player has no hand in it. Where things lie
//! comes from the world's seed and the day alone, on a random stream of its
//! own. Amounts live in `data/finds.ron`.

use serde::{Deserialize, Serialize};

use crate::camp;
use crate::config::SimConfig;
use crate::overseer::Source;
use crate::path::{Reach, passable};
use crate::rng::SplitMix64;
use crate::sim::SimState;
use crate::terrain::Terrain;
use crate::world::World;

const FINDS_SALT: u64 = 0xF14D_5000_0000_000C;

/// Tries at a free tile before looking somewhere else.
const TRIES: u32 = 2_000;

/// A shore find lies on one of this many sand tiles nearest the camp.
const NEAREST_SAND: usize = 24;

/// Where a kind turns up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Land {
    Beach,
    Grass,
    Woods,
    Hills,
}

const INLAND: [Land; 3] = [Land::Grass, Land::Woods, Land::Hills];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Worth {
    Common,
    Nice,
    Rare,
}

/// Append only: finds are saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FindKind {
    Shell,
    SeaGlass,
    Pearl,
    Button,
    Clover,
    OldCoin,
    Pinecone,
    Feather,
    Amber,
    Pebble,
    Quartz,
    Geode,
}

pub const KINDS: [FindKind; 12] = [
    FindKind::Shell,
    FindKind::SeaGlass,
    FindKind::Pearl,
    FindKind::Button,
    FindKind::Clover,
    FindKind::OldCoin,
    FindKind::Pinecone,
    FindKind::Feather,
    FindKind::Amber,
    FindKind::Pebble,
    FindKind::Quartz,
    FindKind::Geode,
];

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct KindDef {
    pub kind: FindKind,
    pub land: Land,
    pub worth: Worth,
    pub name: String,
    pub plural: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Spots {
    pub count: u32,
    /// Tiles from the camp (Chebyshev).
    pub within: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct TreasureConfig {
    pub within: u32,
    /// How many days in a hundred bury one, while none is buried.
    pub chance_pct: u32,
    /// How often somebody digs until it is out.
    pub digs: u32,
    pub pays: u32,
}

/// Tunables from `data/finds.ron`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct FindsConfig {
    pub near: Spots,
    pub shore: Spots,
    /// A day's things turn up evenly over this many hours.
    pub hours: u32,
    pub common: u32,
    pub nice: u32,
    pub rare: u32,
    pub nice_pct: u32,
    pub rare_pct: u32,
    pub treasure: TreasureConfig,
    /// How far off somebody notices a thing, in tiles: a grown-up...
    pub notice: u32,
    /// ...and a child.
    pub child_notice: u32,
    /// How often in a hundred a grown-up with nothing to do sets out for
    /// something farther off.
    pub outing_pct: u32,
    /// How many things in a hundred are found on a quiet day.
    pub quiet_pct: u32,
    pub kinds: Vec<KindDef>,
}

impl FindsConfig {
    pub fn validate(&self) -> Result<(), String> {
        for k in KINDS {
            if self.kinds.iter().filter(|d| d.kind == k).count() != 1 {
                return Err(format!("{k:?} must be listed exactly once"));
            }
        }
        for land in [Land::Beach, Land::Grass, Land::Woods, Land::Hills] {
            for worth in [Worth::Common, Worth::Nice, Worth::Rare] {
                let fits = |d: &&KindDef| d.land == land && d.worth == worth;
                if self.kinds.iter().filter(fits).count() != 1 {
                    return Err(format!("{land:?} needs exactly one {worth:?} kind"));
                }
            }
        }
        if self.nice_pct + self.rare_pct > 100 {
            return Err("nice_pct and rare_pct add up to more than 100".into());
        }
        if self.near.within == 0 || self.shore.within == 0 || self.treasure.within == 0 {
            return Err("every distance must be > 0".into());
        }
        if self.hours == 0 || self.hours > 24 {
            return Err("hours must be 1 to 24".into());
        }
        if self.treasure.digs == 0 || self.treasure.digs > 100 {
            return Err("a treasure takes 1 to 100 digs".into());
        }
        if self.treasure.chance_pct.max(self.outing_pct) > 100 || self.quiet_pct > 100 {
            return Err("a chance is at most 100 in a hundred".into());
        }
        Ok(())
    }

    /// The entry for `kind` (`validate` makes sure there is one).
    pub fn def(&self, kind: FindKind) -> &KindDef {
        self.kinds
            .iter()
            .find(|d| d.kind == kind)
            .expect("validated: every kind is listed")
    }

    fn kind_of(&self, land: Land, worth: Worth) -> FindKind {
        self.kinds
            .iter()
            .find(|d| d.land == land && d.worth == worth)
            .expect("validated: every land has one of each worth")
            .kind
    }
}

/// Something lying on a tile, waiting to be found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Find {
    pub tile: u32,
    pub kind: FindKind,
}

/// A buried treasure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Treasure {
    pub tile: u32,
    /// Digs so far.
    pub dug: u8,
}

/// What somebody is bringing home. Append only: it is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Loot {
    Find(FindKind),
    Treasure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    pub villager: u32,
    pub what: Loot,
}

/// What there is to find, and what is on its way home (its own block in
/// saves; this shape is from v16).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finds {
    /// The game day these turned up. None until the world first moves.
    day: Option<i64>,
    /// Things that have turned up today, of `day_brings`...
    shown: u32,
    /// ...and the tick the next one does.
    next: u64,
    items: Vec<Find>,
    treasure: Option<Treasure>,
    held: Vec<Held>,
}

impl Finds {
    /// What an older save knew, on its way into this shape: what lay about
    /// that day, and a treasure nobody had touched.
    pub(crate) fn from_older(day: Option<i64>, items: Vec<Find>, treasure: Option<u32>) -> Self {
        Self {
            day,
            shown: u32::MAX,
            items,
            treasure: treasure.map(|tile| Treasure { tile, dug: 0 }),
            ..Self::default()
        }
    }

    /// Still lying about.
    pub fn items(&self) -> &[Find] {
        &self.items
    }

    pub fn treasure(&self) -> Option<Treasure> {
        self.treasure
    }

    /// Everything on its way home, and who has it.
    pub fn held(&self) -> &[Held] {
        &self.held
    }

    /// What villager `id` is bringing home.
    pub fn held_by(&self, id: u32) -> Option<Loot> {
        self.held.iter().find(|h| h.villager == id).map(|h| h.what)
    }

    /// Villager `id` picks up what lies on `tile`. False if nothing does.
    pub(crate) fn pick(&mut self, tile: u32, id: u32) -> bool {
        let Some(i) = self.items.iter().position(|f| f.tile == tile) else {
            return false;
        };
        let what = Loot::Find(self.items.remove(i).kind);
        self.held.push(Held { villager: id, what });
        true
    }

    /// Villager `id` digs once at `tile`. None with no treasure there, else
    /// whether that was the last of it.
    pub(crate) fn dig(&mut self, tile: u32, id: u32, digs: u32) -> Option<bool> {
        let t = self.treasure.as_mut().filter(|t| t.tile == tile)?;
        t.dug += 1;
        let out = u32::from(t.dug) >= digs;
        if out {
            self.treasure = None;
            self.held.push(Held {
                villager: id,
                what: Loot::Treasure,
            });
        }
        Some(out)
    }

    fn taken(&self, tile: u32) -> bool {
        self.items.iter().any(|f| f.tile == tile) || self.treasure.is_some_and(|t| t.tile == tile)
    }
}

/// What kind of land a tile is, if things can turn up there.
pub fn land_at(world: &World, tile: usize) -> Option<Land> {
    match world.terrain_at(tile) {
        Terrain::Sand => Some(Land::Beach),
        Terrain::Grass => Some(Land::Grass),
        Terrain::Forest => Some(Land::Woods),
        Terrain::Hills | Terrain::Mountain => Some(Land::Hills),
        _ => None,
    }
}

/// Land the villagers know and can stand on, with nothing on it.
pub(crate) fn open(world: &World, tile: usize) -> bool {
    world.is_known(tile)
        && passable(world, tile as u32)
        && land_at(world, tile).is_some()
        && world.object_at(tile).is_none()
        && !world.decor_at(tile)
        && !world.dug_at(tile)
}

/// Open land in plain sight: no tree or roof beside it, or just south of it,
/// stands in front.
pub(crate) fn in_sight(world: &World, tile: usize) -> bool {
    const FRONT: [(i32, u32); 6] = [(-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1), (0, 2)];
    let (x, y) = world.xy(tile);
    open(world, tile)
        && FRONT.iter().all(|&(dx, dy)| {
            let (x, y) = (x.checked_add_signed(dx), y + dy);
            match x {
                Some(x) if x < world.width() && y < world.height() => {
                    world.object_at(world.idx(x, y)).is_none()
                }
                _ => true,
            }
        })
}

/// A random free tile of `land` (any but the beach for None) `within` so
/// many tiles of the camp (anywhere for None), out of those in `reach`.
fn somewhere(
    s: &SimState,
    rng: &mut SplitMix64,
    land: Option<Land>,
    within: Option<u32>,
    reach: &Reach,
) -> Option<u32> {
    let w = &s.world;
    let (cx, cy) = w.xy(s.camp.tile as usize);
    let span = |c: u32, size: u32| match within {
        Some(r) => (c.saturating_sub(r), (c + r).min(size - 1)),
        None => (0, size - 1),
    };
    let ((x0, x1), (y0, y1)) = (span(cx, w.width()), span(cy, w.height()));
    (0..TRIES).find_map(|_| {
        let x = x0 + rng.below(x1 - x0 + 1);
        let y = y0 + rng.below(y1 - y0 + 1);
        let t = w.idx(x, y);
        let here = land_at(w, t)?;
        let fits = land.map_or(here != Land::Beach, |l| l == here);
        let free = fits && in_sight(w, t) && !s.finds.taken(t as u32);
        (free && reach.has(t as u32)).then_some(t as u32)
    })
}

/// A free tile on the shore nearest the camp.
fn on_shore(s: &SimState, rng: &mut SplitMix64, within: u32, reach: &Reach) -> Option<u32> {
    let w = &s.world;
    let (cx, cy) = w.xy(s.camp.tile as usize);
    let mut sand: Vec<(u32, u32)> = Vec::new();
    for y in cy.saturating_sub(within)..=(cy + within).min(w.height() - 1) {
        for x in cx.saturating_sub(within)..=(cx + within).min(w.width() - 1) {
            let t = w.idx(x, y);
            let free = land_at(w, t) == Some(Land::Beach) && !s.finds.taken(t as u32);
            if free && in_sight(w, t) && reach.has(t as u32) {
                sand.push((x.abs_diff(cx).max(y.abs_diff(cy)), t as u32));
            }
        }
    }
    sand.sort_unstable();
    let n = sand.len().min(NEAREST_SAND) as u32;
    (n > 0).then(|| sand[rng.below(n) as usize].1)
}

fn roll_worth(rng: &mut SplitMix64, cfg: &FindsConfig) -> Worth {
    let n = rng.below(100);
    if n < cfg.rare_pct {
        Worth::Rare
    } else if n < cfg.rare_pct + cfg.nice_pct {
        Worth::Nice
    } else {
        Worth::Common
    }
}

/// The random stream for the `n`th thing of `day`.
fn stream(seed: u64, day: i64, n: u32) -> SplitMix64 {
    let day = (day as u64).wrapping_mul(0x9E37_79B9);
    SplitMix64::new(seed ^ FINDS_SALT ^ day ^ (u64::from(n) << 48))
}

/// The number a day's treasure has among the things of the day.
const TREASURE: u32 = 0xFFFF;
/// And the number of the stream that says what a quiet day finds.
const QUIET: u32 = 0xFFFE;

/// Things a whole day brings.
fn day_brings(cfg: &FindsConfig) -> u32 {
    cfg.shore.count + cfg.near.count
}

/// One tick: the next thing of the day turns up when it is time, anything
/// that got covered (built on, farmed, flooded, or grown over) moves to a
/// free spot, and what has come home is paid.
pub(crate) fn step(s: &mut SimState, day: i64, cfg: &SimConfig) {
    let brings = day_brings(&cfg.finds);
    if s.finds.day.is_none_or(|d| day > d) {
        new_day(s, day, &cfg.finds);
    }
    if s.finds.shown < brings && s.tick >= s.finds.next {
        turn_up(s, &cfg.finds);
        let hours = u64::from(cfg.finds.hours) * cfg.time.ticks_per_hour();
        s.finds.next = s.tick + (hours / u64::from(brings)).max(1);
    }
    uncover(s, &cfg.finds);
    bring_home(s, cfg);
}

/// A quiet day: what somebody had with them is home, and what turned up is
/// found or not, without anybody walking.
pub(crate) fn quiet_day(s: &mut SimState, cfg: &SimConfig) {
    let day = s.calendar(cfg).day;
    if s.finds.day.is_none_or(|d| day > d) {
        new_day(s, day, &cfg.finds);
    }
    let mut home: Vec<Loot> = s.finds.held.drain(..).map(|h| h.what).collect();
    if !s.villagers.is_empty() {
        while s.finds.shown < day_brings(&cfg.finds) {
            turn_up(s, &cfg.finds);
        }
        let mut rng = stream(s.seed, day, QUIET);
        let mut found = || rng.below(100) < cfg.finds.quiet_pct;
        s.finds.items.retain(|f| {
            let left = !found();
            if !left {
                home.push(Loot::Find(f.kind));
            }
            left
        });
        if s.finds.treasure.is_some() && found() {
            s.finds.treasure = None;
            home.push(Loot::Treasure);
        }
    }
    for what in home {
        s.pay_loot(what, cfg);
    }
}

/// Pay for what is beside the fire or a store by now, and for what somebody
/// had with them who is not here any more.
fn bring_home(s: &mut SimState, cfg: &SimConfig) {
    let w = s.world.width();
    for i in (0..s.finds.held.len()).rev() {
        let Held { villager, what } = s.finds.held[i];
        let home = s.villager(villager).is_none_or(|v| {
            let store = camp::drop_point(w, s.camp.tile, &s.buildings, v.tile);
            camp::chebyshev(w, v.tile, store) <= 1
        });
        if home {
            s.finds.held.remove(i);
            s.pay_loot(what, cfg);
        }
    }
}

/// Put a thing on `tile`, of a kind that belongs there. False without a tile.
fn place(s: &mut SimState, tile: Option<u32>, worth: Worth, cfg: &FindsConfig) -> bool {
    let Some((tile, land)) = tile.and_then(|t| Some((t, land_at(&s.world, t as usize)?))) else {
        return false;
    };
    let kind = cfg.kind_of(land, worth);
    s.finds.items.push(Find { tile, kind });
    true
}

/// Yesterday's things are gone; a treasure stays until it is dug up.
fn new_day(s: &mut SimState, day: i64, cfg: &FindsConfig) {
    s.finds.day = Some(day);
    s.finds.items.clear();
    s.finds.shown = 0;
    s.finds.next = s.tick;
    let mut rng = stream(s.seed, day, TREASURE);
    let reach = s.walked();
    let new = s.finds.treasure.is_none() && rng.below(100) < cfg.treasure.chance_pct;
    // Nobody gets to one beyond a river whose bridge is gone.
    let lost = s.finds.treasure.is_some_and(|t| !reach.has(t.tile));
    if new || lost {
        let tile = somewhere(s, &mut rng, None, Some(cfg.treasure.within), &reach);
        s.finds.treasure = tile.map(|tile| Treasure { tile, dug: 0 });
    }
}

/// The next thing of the day: first those on the shore, then those near the
/// camp. With no shore in reach, those lie near the camp too.
fn turn_up(s: &mut SimState, cfg: &FindsConfig) {
    let n = s.finds.shown;
    s.finds.shown += 1;
    let mut rng = stream(s.seed, s.finds.day.unwrap_or(0), n);
    let worth = roll_worth(&mut rng, cfg);
    let reach = s.walked();
    if n < cfg.shore.count {
        let tile = on_shore(s, &mut rng, cfg.shore.within, &reach);
        if place(s, tile, worth, cfg) {
            return;
        }
    }
    let near = Some(cfg.near.within);
    let land = INLAND[rng.below(INLAND.len() as u32) as usize];
    let tile = somewhere(s, &mut rng, Some(land), near, &reach)
        .or_else(|| somewhere(s, &mut rng, None, near, &reach));
    place(s, tile, worth, cfg);
}

/// Where something on `tile` goes if the tile got covered: free land of the
/// same kind (any inland for None), near the camp if there is some.
fn moved(s: &SimState, tile: u32, land: Option<Land>, within: u32) -> Option<u32> {
    if open(&s.world, tile as usize) {
        return None;
    }
    let mut rng = stream(s.seed ^ u64::from(tile), s.finds.day.unwrap_or(0), 0);
    let reach = s.walked();
    somewhere(s, &mut rng, land, Some(within), &reach)
        .or_else(|| somewhere(s, &mut rng, land, None, &reach))
}

fn uncover(s: &mut SimState, cfg: &FindsConfig) {
    for i in 0..s.finds.items.len() {
        let Find { tile, kind } = s.finds.items[i];
        let land = Some(cfg.def(kind).land);
        if let Some(to) = moved(s, tile, land, cfg.shore.within) {
            s.finds.items[i].tile = to;
        }
    }
    if let Some(t) = s.finds.treasure
        && let Some(tile) = moved(s, t.tile, None, cfg.treasure.within)
    {
        s.finds.treasure = Some(Treasure { tile, ..t });
    }
}

impl SimState {
    /// What `what` pays once it is home.
    pub fn loot_pays(&self, what: Loot, cfg: &SimConfig) -> u32 {
        let c = &cfg.finds;
        match what {
            Loot::Treasure => c.treasure.pays,
            Loot::Find(kind) => match c.def(kind).worth {
                Worth::Common => c.common,
                Worth::Nice => c.nice,
                Worth::Rare => c.rare,
            },
        }
    }

    fn pay_loot(&mut self, what: Loot, cfg: &SimConfig) {
        let sprigs = self.loot_pays(what, cfg);
        self.overseer
            .pay(Source::Finds, sprigs, sprigs, &cfg.economy);
    }
}
