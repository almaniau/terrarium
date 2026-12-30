//! The trader's cart (earning rework, E2): every other day it rolls in and
//! stops by the fire with a few crates. The player picks one, villagers with
//! nothing better to do fill it (`ai`), and on the next evening it leaves and
//! pays for what is in the crate. Picking nothing costs nothing.
//!
//! What it brings comes from the world's seed and the day alone, on a random
//! stream of its own. Amounts live in `data/trade.ron`.

use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::camp::chebyshev;
use crate::chronicle::Event;
use crate::config::SimConfig;
use crate::gather::Ground;
use crate::overseer::Source;
use crate::path::way_around;
use crate::rng::SplitMix64;
use crate::sim::SimState;
use crate::time::Calendar;
use crate::villager::{Good, STEP};
use crate::world::{ResKind, World};

const SALT: u64 = 0x7ADE_0000_0000_000E;
/// Tiles the cart, the donkey, and the trader before it take up in a row.
pub const WIDE: u32 = 8;
/// How far from the fire a stop is looked for.
const ROOM: u32 = 16;
/// The least it must be seen to roll, in and out.
const LEAST_RUN: u32 = 4;
/// What a tile something stands on is worth, and a tile of road, against
/// the squared distance to the fire.
const HIDDEN: i64 = 40;
const ROAD: i64 = 6;
/// Crates hold whole fives, and pay in them.
const FIVE: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct GoodDef {
    pub good: Good,
    pub least: u32,
    pub most: u32,
    pub pays: u32,
}

/// Tunables from `data/trade.ron`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct TradeConfig {
    pub every_days: u32,
    pub comes: u32,
    pub latest: u32,
    pub leaves: u32,
    pub dusk: u32,
    pub dawn: u32,
    pub run: u32,
    pub farthest: u32,
    pub store_keeps: u32,
    pub swing: u32,
    pub goods: Vec<GoodDef>,
}

impl TradeConfig {
    pub fn validate(&self) -> Result<(), String> {
        if self.every_days < 2 {
            return Err("it stays a night, so every_days must be 2 or more".into());
        }
        let day = 24 * 60;
        if self.latest < self.comes || self.latest >= self.dusk {
            return Err("it comes between `comes` and `latest`, before dusk".into());
        }
        if self.dusk >= day || self.dawn >= self.leaves || self.leaves >= day {
            return Err("dawn, leaving, and dusk are minutes of a day".into());
        }
        if self.leaves <= self.comes {
            return Err("it leaves in the evening, not in the morning".into());
        }
        if self.goods.is_empty() || self.goods.len() > 3 {
            return Err("the cart has room for one to three crates".into());
        }
        for (i, g) in self.goods.iter().enumerate() {
            if self.goods[..i].iter().any(|o| o.good == g.good) {
                return Err(format!("{:?} is listed twice", g.good));
            }
            if g.least == 0 || g.most < g.least || g.pays == 0 {
                return Err(format!("{:?} needs 1 or more, and pay", g.good));
            }
        }
        if self.swing >= 100 {
            return Err("swing must be under 100, or a crate pays nothing".into());
        }
        if self.farthest == 0 || self.run < LEAST_RUN {
            return Err("farthest and run are too short".into());
        }
        Ok(())
    }
}

/// A crate on the cart: how much it holds, and what that pays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    pub good: Good,
    pub count: u32,
    pub pays: u32,
}

/// Where the cart is on its way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Roll {
    /// From where it stops, in fixed-point tiles; east is positive.
    pub off: i32,
    /// It faces east.
    pub east: bool,
    pub moving: bool,
}

/// The cart, from the moment it comes into sight until it is out of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visit {
    /// The west end of the `WIDE` tiles it stands on.
    pub stop: u32,
    /// Tiles it rolls in...
    pub run: u32,
    /// ...and out.
    out: u32,
    from_west: bool,
    /// It goes on the way it was going, and not back.
    onward: bool,
    map_width: u32,
    /// Ticks for a tile.
    pace: u32,
    since: u64,
    leaves: u64,
    pub crates: Vec<Order>,
    picked: Option<u8>,
    loaded: u32,
    paid: Option<u32>,
    /// The trader's way to the fire, from where the cart stops (nothing if
    /// there is none), and when they set out and turn back.
    walk: Vec<u32>,
    dusk: u64,
    dawn: u64,
}

impl Visit {
    fn stopped(&self) -> u64 {
        self.since + u64::from(self.run * self.pace)
    }

    fn gone(&self) -> u64 {
        self.leaves + u64::from(self.out * self.pace)
    }

    /// It stands on `t`, or did so far.
    pub(crate) fn covers(&self, t: u32) -> bool {
        (self.stop..self.stop + WIDE).contains(&t)
    }

    /// It stands by the fire.
    pub fn parked(&self, tick: u64) -> bool {
        (self.stopped()..self.leaves).contains(&tick)
    }

    pub fn picked(&self) -> Option<usize> {
        self.picked.map(usize::from)
    }

    /// The crate that is being filled.
    pub fn order(&self) -> Option<Order> {
        self.crates.get(self.picked()?).copied()
    }

    pub fn from_the_west(&self) -> bool {
        self.from_west
    }

    /// What is in the crate so far.
    pub fn loaded(&self) -> u32 {
        self.loaded
    }

    /// What it paid, once it has left.
    pub fn paid(&self) -> Option<u32> {
        self.paid
    }

    /// Fixed-point tiles covered in `ticks`.
    fn covered(&self, ticks: u64) -> i32 {
        (ticks * u64::from(STEP) / u64::from(self.pace.max(1))) as i32
    }

    pub fn roll(&self, tick: u64) -> Roll {
        let way = |east: bool| if east { 1 } else { -1 };
        if tick < self.stopped() {
            let left = (self.run * STEP) as i32 - self.covered(tick.saturating_sub(self.since));
            Roll {
                off: -way(self.from_west) * left,
                east: self.from_west,
                moving: true,
            }
        } else if tick < self.leaves {
            Roll {
                off: 0,
                east: self.from_west,
                moving: false,
            }
        } else {
            let east = self.from_west == self.onward;
            Roll {
                off: way(east) * self.covered(tick - self.leaves),
                east,
                moving: true,
            }
        }
    }

    /// Tiles of road there are the way it is going now.
    pub fn road(&self, tick: u64) -> u32 {
        if tick < self.leaves {
            self.run
        } else {
            self.out
        }
    }

    /// Where the trader stands beside the cart: before the donkey.
    fn spot(&self) -> u32 {
        if self.from_west {
            self.stop + WIDE - 1
        } else {
            self.stop
        }
    }

    /// The trader now, in fixed-point tiles: with the cart, or on the way to
    /// the fire, there, or on the way back.
    pub fn trader(&self, tick: u64) -> (i32, i32) {
        let fp = |t: u32| {
            let (x, y) = (t % self.map_width, t / self.map_width);
            ((x * STEP) as i32, (y * STEP) as i32)
        };
        let whole = (self.walk.len().saturating_sub(1) as u32 * STEP) as i32;
        if self.parked(tick) && tick >= self.dusk && whole > 0 {
            let out = self.covered(tick - self.dusk).min(whole);
            let back = self.covered(tick.saturating_sub(self.dawn)).min(whole);
            let at = (out - back).max(0);
            let i = (at / STEP as i32) as usize;
            let (a, b) = (fp(self.walk[i]), self.walk.get(i + 1).map(|&t| fp(t)));
            let b = b.unwrap_or(a);
            let part = |a: i32, b: i32| a + (b - a) * (at % STEP as i32) / STEP as i32;
            return (part(a.0, b.0), part(a.1, b.1));
        }
        let (x, y) = fp(self.spot());
        (x + self.roll(tick).off, y)
    }

    /// The trader sits by the fire.
    pub fn by_the_fire(&self, tick: u64) -> bool {
        let night = self.parked(tick) && (self.dusk..=self.dawn).contains(&tick);
        let seat = self.walk.last().filter(|_| night);
        seat.is_some_and(|&t| self.trader(tick) == self.center(t))
    }

    fn center(&self, t: u32) -> (i32, i32) {
        let (x, y) = (t % self.map_width, t / self.map_width);
        ((x * STEP) as i32, (y * STEP) as i32)
    }

    /// The tiles under the cart and the donkey.
    pub fn stands_on(&self) -> impl Iterator<Item = u32> + use<> {
        let spot = self.spot();
        (self.stop..self.stop + WIDE).filter(move |&t| t != spot)
    }

    /// Every tile it stands on or rolls over.
    pub fn ground(&self) -> impl Iterator<Item = u32> + '_ {
        let out_east = self.from_west == self.onward;
        let reach = |east: bool| {
            let came = if self.from_west != east { self.run } else { 0 };
            let goes = if out_east == east { self.out } else { 0 };
            came.max(goes)
        };
        self.stop - reach(false)..self.stop + WIDE + reach(true)
    }

    /// Where villagers stand to load: in front of the cart.
    pub(crate) fn side(&self, id: u32) -> u32 {
        let first = if self.from_west { 0 } else { WIDE - 4 };
        self.stop + self.map_width + first + id % 4
    }

    /// What is still wanted, while there is somebody to give it to.
    pub(crate) fn wants(&self, tick: u64) -> Option<(Good, u32)> {
        let order = self.order().filter(|_| self.parked(tick))?;
        let left = order.count.saturating_sub(self.loaded);
        (left > 0).then_some((order.good, left))
    }

    /// Put up to `n` in the crate. Returns how many went in.
    pub(crate) fn load(&mut self, good: Good, n: u32, tick: u64) -> u32 {
        let Some((want, left)) = self.wants(tick) else {
            return 0;
        };
        let n = if want == good { n.min(left) } else { 0 };
        self.loaded += n;
        n
    }
}

/// The trader's comings and goings (their own block in saves, from v18).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trade {
    visit: Option<Visit>,
    /// The day it last came.
    last: Option<i64>,
}

impl Trade {
    pub fn visit(&self) -> Option<&Visit> {
        self.visit.as_ref()
    }

    /// The cart stands on tile `t`, or will in a moment.
    pub(crate) fn takes_up(&self, t: u32, tick: u64) -> bool {
        let here = self.visit().filter(|v| tick < v.leaves);
        here.is_some_and(|v| v.covers(t))
    }

    /// The trader goes over `t` on the way to the fire and back, or the cart
    /// is there.
    pub(crate) fn passes(&self, t: u32, tick: u64) -> bool {
        let here = self.visit().filter(|v| tick < v.leaves);
        here.is_some_and(|v| v.covers(t) || v.walk.contains(&t))
    }

    pub(crate) fn wants(&self, tick: u64) -> Option<(Good, u32)> {
        self.visit.as_ref()?.wants(tick)
    }

    pub(crate) fn load(&mut self, good: Good, n: u32, tick: u64) -> u32 {
        let visit = self.visit.as_mut();
        visit.map_or(0, |v| v.load(good, n, tick))
    }
}

pub(crate) fn kind_of(good: Good) -> ResKind {
    match good {
        Good::Food => ResKind::Food,
        Good::Wood => ResKind::Wood,
        Good::Stone => ResKind::Stone,
    }
}

/// How much of `good` there is on tile `t`.
fn holds(world: &World, good: Good, t: u32) -> u32 {
    u32::from(match good {
        Good::Wood => world.wood_at(t as usize),
        _ => world.amount_at(t as usize),
    })
}

/// The nearest tile to the cart at `from` that has `good` and that `free`
/// lets them have.
pub(crate) fn nearest(
    world: &World,
    good: Good,
    from: u32,
    farthest: u32,
    free: impl FnMut(u32) -> bool,
) -> Option<u32> {
    world.nearest_offering(kind_of(good), from, farthest, free)
}

// ----------------------------------------------------------------- the stop

struct Stop {
    tile: u32,
    west: u32,
    east: u32,
}

/// How far it is clear, on one level, west and east of a cart on `tile`.
fn runs(g: &Ground, world: &World, tile: u32, longest: u32) -> (u32, u32) {
    let (w, x) = (world.width(), tile % world.width());
    let level = |t: u32| world.level_at(t as usize);
    let same = |t: u32| g.open(t) && level(t) == level(tile);
    let run = |next: &dyn Fn(u32) -> Option<u32>| {
        let on = |k: &u32| next(*k).is_some_and(same);
        (1..=longest).take_while(on).count() as u32
    };
    let last = x + WIDE - 1;
    (
        run(&|k| (k <= x).then(|| tile - k)),
        run(&|k| (last + k < w).then(|| tile + WIDE - 1 + k)),
    )
}

/// Open, level ground by the fire for the cart, with some to roll in on.
fn find_stop(g: &Ground, world: &World, fire: u32, longest: u32) -> Option<Stop> {
    let w = world.width();
    let (fx, fy) = world.xy(fire as usize);
    let level = |t: u32| world.level_at(t as usize);
    let clear = |t: u32| g.open(t);
    let mut best: Option<(i64, Stop)> = None;
    for y in fy.saturating_sub(ROOM)..(fy + ROOM).min(world.height().saturating_sub(3)) {
        for x in fx.saturating_sub(ROOM)..(fx + ROOM).min(w.saturating_sub(WIDE)) {
            let tile = world.idx(x, y) as u32;
            let same = |t: &u32| clear(*t) && level(*t) == level(tile);
            if !(tile..tile + WIDE).all(|t| same(&t)) || y == fy {
                continue;
            }
            // Room in front to load, wherever the cart's back is.
            if !(tile + w..tile + w + WIDE).all(|t| same(&t)) {
                continue;
            }
            let (west, east) = runs(g, world, tile, longest);
            if west.max(east) < LEAST_RUN {
                continue;
            }
            let off = (i64::from(2 * x + WIDE - 1) - i64::from(2 * fx)).pow(2) / 4
                + (i64::from(y) - i64::from(fy)).pow(2);
            let hidden = i64::from(g.taken(tile, ((0, 0), (WIDE as i32 - 1, 3))));
            // Both ways open is best: it need not turn around.
            let road = i64::from(west.min(12) + east.min(12));
            let turn = if west.min(east) < LEAST_RUN { 60 } else { 0 };
            let cost = off + HIDDEN * hidden - ROAD * road + turn;
            // People must get around it, not only past it.
            let foot: Vec<u32> = (tile..tile + WIDE).collect();
            if best.as_ref().is_none_or(|b| cost < b.0) && way_around(world, &foot) {
                best = Some((cost, Stop { tile, west, east }));
            }
        }
    }
    best.map(|b| b.1)
}

/// A way on foot from `from` to a seat by the fire, both ends included, or
/// nothing where there is none.
fn walk_to(g: &Ground, world: &World, from: u32, fire: u32) -> Vec<u32> {
    let w = world.width();
    let mut back: HashMap<u32, u32> = HashMap::from([(from, from)]);
    let mut next = VecDeque::from([from]);
    while let Some(t) = next.pop_front() {
        if chebyshev(w, t, fire) == 2 && g.open(t) {
            let mut way = vec![t];
            let mut at = t;
            while at != from {
                at = back[&at];
                way.push(at);
            }
            way.reverse();
            return way;
        }
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            if let Some(n) = g.at(t, (dx, dy))
                && !back.contains_key(&n)
                // Over ramps and bridges too.
                && g.reached(n)
                && chebyshev(w, n, fire) <= 2 * (ROOM + WIDE)
                && world.step_ok(t as usize, n as usize)
            {
                back.insert(n, t);
                next.push_back(n);
            }
        }
    }
    Vec::new()
}

// ---------------------------------------------------------------- the visit

/// To the nearest five, and at least that.
fn fives(tenths: u32) -> u32 {
    ((tenths + 25) / 50 * FIVE).max(FIVE)
}

/// The crates it brings on `day`: sized for the hands there are, and for what
/// there is to be had.
fn crates(s: &SimState, stop: u32, day: i64, cfg: &SimConfig) -> Vec<Order> {
    let c = &cfg.trade;
    let grown = s.villagers.iter().filter(|v| !v.is_child(s.tick, cfg));
    let hands = (grown.count() as u32).max(1);
    let (w, h) = (s.world.width(), s.world.height());
    let (x, y) = s.world.xy(stop as usize);
    let around = |good: Good| -> u32 {
        let rows = y.saturating_sub(c.farthest)..=(y + c.farthest).min(h - 1);
        let tiles = rows.flat_map(|y| {
            let cols = x.saturating_sub(c.farthest)..=(x + c.farthest).min(w - 1);
            cols.map(move |x| y * w + x)
        });
        let kind = kind_of(good);
        tiles
            .filter(|&t| s.world.offers(t as usize, kind))
            .map(|t| holds(&s.world, good, t))
            .sum()
    };
    let mut rng = SplitMix64::new(s.seed ^ SALT ^ (day as u64).wrapping_mul(0x9E37_79B9));
    c.goods
        .iter()
        .filter_map(|g| {
            let per_ten = g.least + rng.below(g.most - g.least + 1);
            // What the trader is short of pays better this time.
            let rate = 100 - c.swing + rng.below(2 * c.swing + 1);
            let wanted = fives(hands * per_ten);
            let most = match g.good {
                Good::Food => u32::MAX,
                good => around(good) / 2 / FIVE * FIVE,
            };
            let count = wanted.min(most);
            (count > 0).then(|| Order {
                good: g.good,
                count,
                pays: fives(count * g.pays * rate / 100),
            })
        })
        .collect()
}

/// Bring the cart into sight, or say that there is no way for it.
fn come(s: &mut SimState, cal: &Calendar, cfg: &SimConfig) -> bool {
    let c = &cfg.trade;
    let fire = s.camp.tile;
    let g = Ground::new(s);
    let Some(stop) = find_stop(&g, &s.world, fire, c.run) else {
        return false;
    };
    let from_west = stop.west >= stop.east;
    let (run, ahead) = if from_west {
        (stop.west, stop.east)
    } else {
        (stop.east, stop.west)
    };
    let onward = ahead >= LEAST_RUN;
    let hour = cfg.time.ticks_per_hour();
    let m = u64::from(cal.minute_of_day);
    let after = |minutes: u64| s.tick + minutes * hour / 60;
    let day = 24 * 60;
    let mut visit = Visit {
        stop: stop.tile,
        run,
        out: if onward { ahead } else { run },
        from_west,
        onward,
        map_width: s.world.width(),
        pace: (STEP / cfg.villagers.walk_speed.max(1)).max(1),
        since: s.tick,
        leaves: after(day - m + u64::from(c.leaves)),
        crates: crates(s, stop.tile, cal.day, cfg),
        picked: None,
        loaded: 0,
        paid: None,
        walk: Vec::new(),
        dusk: after(u64::from(c.dusk) - m),
        dawn: after(day - m + u64::from(c.dawn)),
    };
    visit.walk = walk_to(&g, &s.world, visit.spot(), fire);
    if visit.crates.is_empty() {
        return false;
    }
    s.trade.last = Some(cal.day);
    s.trade.visit = Some(visit);
    true
}

/// Look again which way is clear: the town may have built on the road.
fn find_way_out(s: &mut SimState, cfg: &SimConfig) {
    let Some(v) = s.trade.visit() else { return };
    let (west, east) = runs(&Ground::new(s), &s.world, v.stop, cfg.trade.run);
    let (ahead, back) = if v.from_west {
        (east, west)
    } else {
        (west, east)
    };
    if let Some(v) = s.trade.visit.as_mut() {
        v.onward = ahead >= LEAST_RUN || ahead >= back;
        v.out = if v.onward { ahead } else { back }.max(1);
    }
}

/// It leaves: pay for what is in the crate.
fn settle(s: &mut SimState, cfg: &SimConfig) {
    let Some(v) = s.trade.visit.as_mut().filter(|v| v.paid.is_none()) else {
        return;
    };
    let order = v.order();
    let count = v.loaded;
    let pays = order.map_or(0, |o| o.pays * count / o.count.max(1));
    v.paid = Some(pays);
    if let Some(Order { good, .. }) = order.filter(|_| count > 0) {
        s.overseer.pay(Source::Trade, pays, pays, &cfg.economy);
        s.chronicle
            .push(s.tick, Event::Traded { good, count, pays });
    }
}

/// One tick of the trader's comings and goings.
pub(crate) fn step(s: &mut SimState, cal: &Calendar, cfg: &SimConfig) {
    if let Some(v) = &s.trade.visit {
        if s.tick >= v.leaves && v.paid.is_none() {
            find_way_out(s, cfg);
            settle(s, cfg);
        }
        if s.trade.visit().is_some_and(|v| s.tick >= v.gone()) {
            s.trade.visit = None;
        }
        return;
    }
    let c = &cfg.trade;
    let minute = (cfg.time.ticks_per_hour() / 60).max(1);
    // Nobody is there to pick while time is only being caught up on.
    if !s.tick.is_multiple_of(minute)
        || s.rt.away
        || !(c.comes..=c.latest).contains(&cal.minute_of_day)
    {
        return;
    }
    let every = i64::from(c.every_days);
    let since = s.trade.last.map(|l| cal.day - l);
    let its_day = (cal.day + (s.seed % 1_000) as i64).rem_euclid(every) == 0;
    let due = match since {
        None => its_day,
        Some(n) => n > every || n == every && its_day,
    };
    if due && !come(s, cal, cfg) {
        // No way for it today: look again tomorrow, not every minute.
        s.trade.last = Some(cal.day + 1 - every);
    }
}

/// Nobody walks on a quiet day: the cart is off, and pays for what it has.
pub(crate) fn quiet_day(s: &mut SimState, cfg: &SimConfig) {
    settle(s, cfg);
    s.trade.visit = None;
}

impl SimState {
    /// Nobody walks through the cart while it stands there. Whoever is on its
    /// ground as it stops walks off first.
    pub(crate) fn sync_cart(&mut self) {
        let here = self.trade.visit().filter(|v| v.parked(self.tick));
        let had = &self.rt.cart;
        if here.is_none() && had.is_empty() {
            return;
        }
        let someone = |t: u32| {
            let mut all = self.villagers.iter();
            all.any(|v| v.tile == t || v.next == Some(t))
        };
        let now: Vec<u32> = here
            .into_iter()
            .flat_map(|v| v.stands_on())
            .filter(|&t| had.contains(&t) || !someone(t))
            .collect();
        for &t in had.iter().filter(|t| !now.contains(t)) {
            self.world.set_structure(t as usize, false);
        }
        for &t in &now {
            self.world.set_structure(t as usize, true);
        }
        self.rt.cart = now;
    }

    /// Have the town fill crate `i`, or put it back if it was the one. False
    /// if there is no such crate, or something is in the one picked already.
    pub fn pick_crate(&mut self, i: usize) -> bool {
        let tick = self.tick;
        let Some(v) = self.trade.visit.as_mut() else {
            return false;
        };
        if !v.parked(tick) || v.loaded > 0 || i >= v.crates.len() {
            return false;
        }
        let i = i as u8;
        v.picked = (v.picked != Some(i)).then_some(i);
        true
    }

    /// Where `order` would be filled from, nearest first: trees, rocks, or
    /// the store by the fire.
    pub fn comes_from(&self, order: Order, cfg: &SimConfig) -> Vec<u32> {
        let Some(v) = self.trade.visit() else {
            return Vec::new();
        };
        if order.good == Good::Food {
            return vec![self.camp.tile];
        }
        let (mut out, mut got) = (Vec::new(), 0);
        while got < order.count {
            let free = |t: u32| !out.contains(&t);
            let far = cfg.trade.farthest;
            let Some(t) = nearest(&self.world, order.good, v.stop, far, free) else {
                break;
            };
            got += holds(&self.world, order.good, t).max(1);
            out.push(t);
        }
        out
    }
}
