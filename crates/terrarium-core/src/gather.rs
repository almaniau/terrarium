//! Gatherings: picnics, campfires, and market days that villagers hold by
//! themselves, and feasts, puppet shows, and fireworks the player pays for.
//!
//! One at a time. Whoever is asked has a spot of their own and comes when
//! they can (`ai` walks them there). When it is over, those who came know
//! each other better and are in good spirits for a while, which makes them
//! quicker at work. When and with whom is decided on a random stream of its
//! own, so a day without a gathering is the day it always was.

use serde::{Deserialize, Serialize};

use crate::ai::{self, Action};
use crate::camp::{self, chebyshev};
use crate::catalog::CatalogConfig;
use crate::chronicle::Event;
use crate::config::SimConfig;
use crate::path::Reach;
use crate::place::Refusal;
use crate::rng::SplitMix64;
use crate::sim::SimState;
use crate::terrain::{Resource, Terrain};
use crate::time::{Calendar, Season};
use crate::villager::{NEED_MAX, NeedKind, Villager};
use crate::world::World;

const SALT: u64 = 0x6A7E_0000_0000_0012;
/// How far from where it should be a table or a blanket may end up, in tiles.
const ROOM: u32 = 16;
/// How many others each guest gets to know better.
const COMPANIONS: usize = 3;
/// The game day turns at five; an evening that late is the day before's.
const DAWN: u32 = 5 * 60;

/// Append only: saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Kind {
    Picnic,
    Campfire,
    Market,
    Feast,
    PuppetShow,
    Fireworks,
}

pub const KINDS: [Kind; 6] = [
    Kind::Picnic,
    Kind::Campfire,
    Kind::Market,
    Kind::Feast,
    Kind::PuppetShow,
    Kind::Fireworks,
];

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct KindDef {
    pub kind: Kind,
    pub price: u32,
    pub guests: u32,
    /// Minutes of the day between which it may start.
    pub starts: (u32, u32),
    pub minutes: u32,
    pub daily_pct: u32,
    pub every_days: u32,
    pub rouse_pct: u32,
    pub friends: u32,
    pub spirits_days: u32,
}

/// `data/gatherings.ron`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct GatherConfig {
    pub kinds: Vec<KindDef>,
    pub work_pct: u32,
    pub reach: u32,
    pub fewest: u32,
    pub tables: Vec<String>,
    pub at_a_table: u32,
    pub seats: Vec<String>,
    pub at_a_seat: u32,
    pub lamps: Vec<String>,
    pub near: u32,
    pub most_more: u32,
    pub longer: u32,
    pub stalls: Vec<String>,
    pub at_a_stall: u32,
}

impl GatherConfig {
    /// The entry for `kind` (`validate` makes sure there is one).
    pub fn def(&self, kind: Kind) -> &KindDef {
        let mut all = self.kinds.iter();
        all.find(|k| k.kind == kind)
            .expect("validated: every kind is listed")
    }

    pub fn validate(&self, catalog: &CatalogConfig) -> Result<(), String> {
        for k in KINDS {
            if self.kinds.iter().filter(|d| d.kind == k).count() != 1 {
                return Err(format!("{k:?} must be listed exactly once"));
            }
        }
        for d in &self.kinds {
            let (from, to) = d.starts;
            if from < DAWN || to < from || to >= 24 * 60 {
                return Err(format!("{:?}: starts within one day, after five", d.kind));
            }
            if d.minutes == 0 || d.every_days == 0 {
                return Err(format!("{:?}: minutes and every_days must be > 0", d.kind));
            }
            if d.daily_pct > 100 || d.rouse_pct > 100 {
                return Err(format!("{:?}: a percentage over 100", d.kind));
            }
        }
        if self.work_pct < 100 || self.fewest == 0 {
            return Err("work_pct must be >= 100 and fewest > 0".into());
        }
        let known = |k: &String| catalog.things.iter().any(|t| t.key == *k);
        for list in [&self.tables, &self.seats, &self.lamps, &self.stalls] {
            if list.is_empty() || !list.iter().all(known) {
                return Err("tables, seats, lamps, and stalls name things in the catalog".into());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guest {
    pub id: u32,
    /// Where they stand or sit.
    pub tile: u32,
    pub came: bool,
}

/// Something set out for a gathering, only there while it lasts: a blanket, a
/// log, a table, or the puppeteers' booth. Nobody is kept from walking there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    /// Its north-west corner.
    pub tile: u32,
    pub wide: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gathering {
    pub kind: Kind,
    /// Its middle: the fire, a table of the town, a stall, or the first thing
    /// set out for it.
    pub tile: u32,
    pub since: u64,
    pub until: u64,
    pub parts: Vec<Part>,
    /// Those asked, by id.
    pub guests: Vec<Guest>,
}

impl Gathering {
    /// The tiles taken up by what was set out and nobody sits on.
    pub fn covers(&self, world: &World) -> Vec<u32> {
        let deep = match self.kind {
            Kind::Feast | Kind::PuppetShow => 2,
            _ => 0,
        };
        let w = world.width();
        let of = |p: &Part| {
            let (at, wide) = (p.tile, u32::from(p.wide));
            (0..deep).flat_map(move |y| (0..wide).map(move |x| at + y * w + x))
        };
        self.parts.iter().flat_map(of).collect()
    }

    pub fn guest(&self, id: u32) -> Option<&Guest> {
        let i = self.guests.binary_search_by_key(&id, |g| g.id).ok()?;
        Some(&self.guests[i])
    }
}

/// Saved as its own block (v17).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gatherings {
    now: Option<Gathering>,
    /// Paid for and not yet held, with what it cost.
    booked: Option<(Kind, u32)>,
    /// The last game day each kind was held.
    held: Vec<(Kind, i64)>,
    /// The game day the town got its first stall.
    stall_day: Option<i64>,
    /// Who is in good spirits, by id, and until when.
    spirits: Vec<(u32, u64)>,
}

impl Gatherings {
    pub fn now(&self) -> Option<&Gathering> {
        self.now.as_ref()
    }

    pub fn booked(&self) -> Option<Kind> {
        self.booked.map(|b| b.0)
    }

    /// Something the player paid for is on, or will be.
    pub fn paid_for(&self) -> bool {
        let paid = |k: Kind| matches!(k, Kind::Feast | Kind::PuppetShow | Kind::Fireworks);
        self.booked.is_some() || self.now.as_ref().is_some_and(|g| paid(g.kind))
    }

    pub(crate) fn cheerful(&self, id: u32, tick: u64) -> bool {
        let i = self.spirits.binary_search_by_key(&id, |s| s.0);
        i.is_ok_and(|i| self.spirits[i].1 > tick)
    }

    pub(crate) fn arrived(&mut self, id: u32) {
        let Some(g) = &mut self.now else { return };
        if let Ok(i) = g.guests.binary_search_by_key(&id, |g| g.id) {
            g.guests[i].came = true;
        }
    }

    pub(crate) fn forget(&mut self, id: u32) {
        self.spirits.retain(|s| s.0 != id);
        if let Some(g) = &mut self.now {
            g.guests.retain(|x| x.id != id);
        }
    }

    fn last(&self, kind: Kind) -> Option<i64> {
        let mut all = self.held.iter();
        all.find(|h| h.0 == kind).map(|h| h.1)
    }

    fn note_held(&mut self, kind: Kind, day: i64) {
        self.held.retain(|h| h.0 != kind);
        self.held.push((kind, day));
        self.held.sort_unstable();
    }
}

/// Whether `v` has eaten and slept enough to be anywhere but at home. A feast
/// takes the hungry too.
pub(crate) fn fit(v: &Villager, kind: Kind) -> bool {
    let quarter = NEED_MAX / 4;
    v.need(NeedKind::Rest) >= quarter && (kind == Kind::Feast || v.need(NeedKind::Food) >= quarter)
}

/// Whether `v` would leave what they are doing for it.
pub(crate) fn may_come(v: &Villager, d: &KindDef) -> bool {
    let rested = v.need(NeedKind::Rest) >= NEED_MAX / 100 * d.rouse_pct;
    let free = match v.task.action {
        Action::Gather | Action::Explore | Action::Eat => false,
        Action::Sleep => rested && d.rouse_pct < 100,
        Action::Idle | Action::Wander | Action::Socialize | Action::Fetch => true,
        _ => d.price > 0,
    };
    free && fit(v, d.kind)
}

/// Minutes since the game day turned, so an evening past midnight is late.
fn into_day(minute: u32) -> u32 {
    (minute + 24 * 60 - DAWN) % (24 * 60)
}

/// Whether, and at what minute, `kind` starts by itself on `day`.
fn rolled(seed: u64, day: i64, d: &KindDef) -> Option<u32> {
    let mix = (day as u64) << 8 | d.kind as u64;
    let mut rng = SplitMix64::new(seed ^ SALT ^ mix);
    let holds = rng.below(100) < d.daily_pct;
    let at = d.starts.0 + rng.below(d.starts.1 - d.starts.0 + 1);
    holds.then_some(at)
}

// ---------------------------------------------------------------- the ground

/// Where a gathering may be: what can be walked to from the fire.
pub(crate) struct Ground<'a> {
    world: &'a World,
    reach: Reach,
}

/// Offsets from a corner or a middle, in the order they are taken.
type Seats = Vec<(i32, i32)>;
/// Two corners of a stretch of ground, as offsets.
pub(crate) type View = ((i32, i32), (i32, i32));
/// What a tile something stands on is worth, in half tiles squared.
const HIDDEN: u32 = 150;

impl<'a> Ground<'a> {
    pub(crate) fn new(s: &'a SimState) -> Self {
        let start = camp::doorstep(&s.world, &s.camp);
        let reach = Reach::new(&s.world, start, None, &[]);
        let world = &s.world;
        Self { world, reach }
    }

    pub(crate) fn at(&self, from: u32, (dx, dy): (i32, i32)) -> Option<u32> {
        let (x, y) = self.world.xy(from as usize);
        let (x, y) = (x.checked_add_signed(dx)?, y.checked_add_signed(dy)?);
        let inside = x < self.world.width() && y < self.world.height();
        inside.then(|| self.world.idx(x, y) as u32)
    }

    /// People can walk there from the fire.
    pub(crate) fn reached(&self, t: u32) -> bool {
        self.reach.has(t)
    }

    /// Open, known land that nothing grows on.
    pub(crate) fn open(&self, t: u32) -> bool {
        let (w, i) = (self.world, t as usize);
        self.reach.has(t)
            && w.is_known(i)
            && w.terrain_at(i) != Terrain::Farmland
            && !w.dug_at(i)
            && w.crossing_at(i) == 0
            && w.resource_at(i) == Resource::None
    }

    /// The open tiles among `seats` around `from`, on its level.
    fn flat(&self, from: u32, seats: &[(i32, i32)], taken: &[u32]) -> Vec<u32> {
        let level = |t: u32| self.world.level_at(t as usize);
        let mut out = self.free(from, seats, taken);
        out.retain(|&t| level(t) == level(from));
        out
    }

    /// The open tiles among `seats` around `from`.
    fn free(&self, from: u32, seats: &[(i32, i32)], taken: &[u32]) -> Vec<u32> {
        let tiles = seats.iter().filter_map(|&d| self.at(from, d));
        let mut out: Vec<u32> = Vec::new();
        for t in tiles {
            if self.open(t) && !taken.contains(&t) && !out.contains(&t) {
                out.push(t);
            }
        }
        out
    }

    /// How many tiles of `view` around `from` something stands on.
    pub(crate) fn taken(&self, from: u32, ((x0, y0), (x1, y1)): View) -> u32 {
        let all = (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (x, y)));
        let open = |d| self.at(from, d).is_some_and(|t| self.open(t));
        all.filter(|&d| !open(d)).count() as u32
    }

    /// The corner near `near` where `size` tiles are open and `want` can sit
    /// on `seats`, and those seats. `view` is what should be open around it,
    /// from one corner to the other: trees and houses there would hide it, so
    /// each is worth a longer walk.
    fn spot(
        &self,
        near: u32,
        (size, view): ((u32, u32), View),
        seats: &[(i32, i32)],
        want: usize,
        taken: &[u32],
    ) -> Option<(u32, Vec<u32>)> {
        let (w, h) = (self.world.width(), self.world.height());
        let (nx, ny) = self.world.xy(near as usize);
        let mut corners = Vec::new();
        for y in ny.saturating_sub(ROOM)..(ny + ROOM).min(h.saturating_sub(size.1) + 1) {
            for x in nx.saturating_sub(ROOM)..(nx + ROOM).min(w.saturating_sub(size.0) + 1) {
                let middle = (2 * x + size.0 - 1, 2 * y + size.1 - 1);
                let (dx, dy) = (middle.0.abs_diff(2 * nx), middle.1.abs_diff(2 * ny));
                let corner = self.world.idx(x, y) as u32;
                let hidden = HIDDEN * self.taken(corner, view);
                corners.push((dx * dx + dy * dy + hidden, corner));
            }
        }
        corners.sort_unstable();
        let whole: Seats = (0..size.1 as i32)
            .flat_map(|y| (0..size.0 as i32).map(move |x| (x, y)))
            .collect();
        corners.into_iter().find_map(|(_, c)| {
            if self.flat(c, &whole, taken).len() < whole.len() {
                return None;
            }
            let on = self.flat(c, seats, taken);
            (on.len() >= want).then_some((c, on))
        })
    }
}

/// Every second place first, so that a few people sit apart and a crowd
/// fills the gaps.
fn alternate(seats: Seats) -> Seats {
    let (a, b): (Seats, Seats) = seats.into_iter().partition(|s| (s.0 + s.1) % 2 == 0);
    [a, b].concat()
}

/// Both long sides of a table `wide` tiles long and two deep.
fn table_seats(wide: i32) -> Seats {
    let side = |odd: i32| {
        (0..wide)
            .filter(move |x| x % 2 == odd)
            .flat_map(|x| [(x, -1), (x, 2)])
    };
    side(0).chain(side(1)).collect()
}

/// Rows on the grass before the booth, a tile left free in front.
fn booth_seats() -> Seats {
    let row = |y: i32| {
        let mut xs: Vec<i32> = (-3..=6).collect();
        xs.sort_by_key(|x| ((2 * x - 3).abs(), *x));
        xs.into_iter().map(move |x| (x, 3 + y))
    };
    alternate((0..6).flat_map(row).collect())
}

/// Around a middle, `from` to `to` tiles out.
fn ring(from: i32, to: i32) -> Seats {
    let mut all: Seats = (-to..=to)
        .flat_map(|y| (-to..=to).map(move |x| (x, y)))
        .filter(|(x, y)| x.abs().max(y.abs()) >= from)
        .collect();
    all.sort_by_key(|&(x, y)| (x * x + y * y, y, x));
    alternate(all)
}

/// Around a thing of the town `size` tiles wide and deep.
fn sides(size: (u32, u32)) -> Seats {
    let (w, d) = (size.0 as i32, size.1 as i32);
    let mut all: Seats = (0..w).flat_map(|x| [(x, -1), (x, d)]).collect();
    all.extend((0..d).flat_map(|y| [(-1, y), (w, y)]));
    all.extend([(-1, -1), (w, d), (w, -1), (-1, d)]);
    all
}

/// The logs around the fire: where each lies and how long it is.
const LOGS: [((i32, i32), u8); 4] = [((-4, 0), 3), ((2, 0), 3), ((-3, 2), 2), ((2, 2), 2)];
/// And who sits where first.
const ON_LOGS: [(i32, i32); 8] = [
    (-3, 0),
    (3, 0),
    (-2, 2),
    (2, 2),
    (-4, 0),
    (4, 0),
    (-3, 2),
    (3, 2),
];
/// On a blanket: two at the back, two at the front.
const ON_BLANKET: [(i32, i32); 4] = [(0, 0), (2, 1), (3, 0), (1, 1)];

/// Where a gathering is held, what is set out, and where people go.
struct Scene {
    tile: u32,
    parts: Vec<Part>,
    seats: Vec<u32>,
}

/// Things of the town a gathering is better for.
#[derive(Default)]
struct Helps {
    /// The nearest table, and its size.
    table: Option<(u32, (u32, u32))>,
    seat: Option<u32>,
    /// Seats and lamps by the fire.
    by_fire: u32,
    stalls: Vec<u32>,
}

impl Ground<'_> {
    fn picnic(&self, fire: u32, n: usize, helps: &Helps) -> Option<Scene> {
        if let Some((tile, size)) = helps.table {
            let seats = self.flat(tile, &sides(size), &[]);
            let parts = Vec::new();
            return Some(Scene { tile, parts, seats });
        }
        let (mut parts, mut seats) = (Vec::new(), Vec::new());
        let view = ((-1, -1), (4, 3));
        let mut near = helps.seat.unwrap_or(fire);
        let mut taken = self.flat(fire, &ring(1, 2), &[]);
        while seats.len() < n {
            let Some((t, on)) = self.spot(near, ((4, 2), view), &ON_BLANKET, 4, &taken) else {
                break;
            };
            // And a tile of grass between it and the next.
            let around = |y| (-1..=4).map(move |x| (x, y));
            taken.extend(self.flat(t, &(-1..=2).flat_map(around).collect::<Seats>(), &[]));
            parts.push(Part { tile: t, wide: 4 });
            seats.extend(on);
            near = t;
        }
        let tile = parts.first()?.tile;
        Some(Scene { tile, parts, seats })
    }

    fn campfire(&self, fire: u32) -> Option<Scene> {
        let mut parts = Vec::new();
        for (at, wide) in LOGS {
            let whole: Seats = (0..i32::from(wide)).map(|x| (at.0 + x, at.1)).collect();
            if self.flat(fire, &whole, &[]).len() == whole.len() {
                let tile = self.at(fire, at)?;
                parts.push(Part { tile, wide });
            }
        }
        let on = |t: &u32| {
            let mut all = parts.iter();
            all.any(|p| (p.tile..p.tile + u32::from(p.wide)).contains(t))
        };
        let mut seats = self.flat(fire, &ON_LOGS, &[]);
        seats.retain(on);
        let mut around = self.free(fire, &ring(2, 5), &seats);
        around.retain(|t| !on(t));
        seats.extend(around);
        let tile = fire;
        Some(Scene { tile, parts, seats })
    }

    /// Somebody behind a stall for every three who come, and the others
    /// before them.
    fn market(&self, stalls: &[u32], n: usize) -> Option<Scene> {
        let front = |r: i32| vec![(1, r), (0, r), (2, r), (-1, r), (3, r)];
        let sold = |t: &&u32| self.at(**t, (1, -1)).is_some_and(|b| self.open(b));
        let open: Vec<u32> = stalls.iter().filter(sold).copied().collect();
        let open = if open.is_empty() { stalls } else { &open };
        let stalls = &open[..open.len().min((n / 3).max(1))];
        let mut seats = Vec::new();
        for row in [vec![(1, -1)], front(1), front(2)] {
            for &t in stalls {
                let on = self.free(t, &row, &seats);
                seats.extend(on);
            }
        }
        let (tile, parts) = (*stalls.first()?, Vec::new());
        Some(Scene { tile, parts, seats })
    }

    fn feast(&self, fire: u32, n: usize) -> Option<Scene> {
        let (mut parts, mut seats) = (Vec::new(), Vec::new());
        let mut near = fire;
        let mut taken = self.flat(fire, &ring(1, 1), &[]);
        while seats.len() < n {
            let left = n - seats.len();
            let found = [9i32, 7, 5].into_iter().find_map(|wide| {
                let on = table_seats(wide);
                let want = left.min(on.len());
                let view = ((-1, -2), (wide, 4));
                let at = self.spot(near, ((wide as u32, 2), view), &on, want, &taken)?;
                Some((wide, at))
            });
            let Some((wide, (t, on))) = found else { break };
            let around = |y| (0..wide).map(move |x| (x, y));
            taken.extend(self.flat(t, &(-1..=2).flat_map(around).collect::<Seats>(), &[]));
            let wide = wide as u8;
            parts.push(Part { tile: t, wide });
            seats.extend(on);
            near = t;
        }
        let tile = parts.first()?.tile;
        Some(Scene { tile, parts, seats })
    }

    fn puppet_show(&self, fire: u32, n: usize, fewest: usize) -> Option<Scene> {
        let taken = self.flat(fire, &ring(1, 1), &[]);
        let on = booth_seats();
        // The rows of people, and what stands behind the last of them.
        let view = ((-3, -1), (6, 5 + n as i32 / 5));
        let mut wants = [n, n * 3 / 4, fewest].into_iter();
        let (tile, seats) =
            wants.find_map(|want| self.spot(fire, ((4, 2), view), &on, want, &taken))?;
        let parts = vec![Part { tile, wide: 4 }];
        Some(Scene { tile, parts, seats })
    }
}

impl SimState {
    fn helps(&self, cfg: &SimConfig) -> Helps {
        let c = &cfg.gatherings;
        let (w, fire) = (self.world.width(), self.camp.tile);
        let mut out = Helps::default();
        let mut placed: Vec<_> = self.overseer.placed.iter().collect();
        placed.sort_by_key(|p| (chebyshev(w, p.tile, fire), p.id));
        for p in placed {
            let Some(thing) = cfg.catalog.thing(p.item) else {
                continue;
            };
            let is = |list: &[String]| list.contains(&thing.key);
            let far = chebyshev(w, p.tile, fire);
            if far <= c.near && (is(&c.seats) || is(&c.lamps)) {
                out.by_fire += 1;
            }
            if far > c.reach {
                continue;
            }
            if is(&c.tables) {
                out.table = out.table.or(Some((p.tile, thing.size(p.turn))));
            } else if is(&c.seats) {
                out.seat = out.seat.or(Some(p.tile));
            } else if is(&c.stalls) {
                out.stalls.push(p.tile);
            }
        }
        out
    }

    /// The ground for `kind` with up to `n` guests, or None where there is no
    /// room for it.
    fn scene(&self, kind: Kind, n: usize, helps: &Helps, cfg: &SimConfig) -> Option<Scene> {
        let g = Ground::new(self);
        let fire = self.camp.tile;
        let fewest = n.min(cfg.gatherings.fewest as usize);
        let mut scene = match kind {
            Kind::Picnic => g.picnic(fire, n, helps),
            Kind::Campfire => g.campfire(fire),
            Kind::Market => g.market(&helps.stalls, n),
            Kind::Feast => g.feast(fire, n),
            Kind::PuppetShow => g.puppet_show(fire, n, fewest),
            Kind::Fireworks => Some(Scene {
                tile: fire,
                parts: Vec::new(),
                seats: g.free(fire, &ring(2, 8), &[]),
            }),
        }?;
        scene.seats = scene.seats.into_iter().take(n).collect();
        (scene.seats.len() >= fewest).then_some(scene)
    }

    // ------------------------------------------------------------ the player

    /// `kind` would still be held on this game day.
    pub fn tonight(&self, kind: Kind, cfg: &SimConfig) -> bool {
        let now = into_day(self.calendar(cfg).minute_of_day);
        now <= into_day(cfg.gatherings.def(kind).starts.1)
    }

    /// Where `kind` would be held with everybody there, and what would be set
    /// out. None where there is no room for it.
    pub fn planned(&self, kind: Kind, cfg: &SimConfig) -> Option<(u32, Vec<Part>)> {
        let everybody = self.villagers.len();
        let scene = self.scene(kind, everybody, &Helps::default(), cfg)?;
        Some((scene.tile, scene.parts))
    }

    /// Pay for `kind`: it is held this evening, or the next one there is time
    /// for. Takes nothing if refused.
    pub fn book(&mut self, kind: Kind, cfg: &SimConfig) -> Result<(), Refusal> {
        let price = cfg.gatherings.def(kind).price;
        if price == 0 {
            return Err(Refusal::NotForSale);
        }
        let on = self.gather.now.as_ref();
        let paid = on.is_some_and(|g| cfg.gatherings.def(g.kind).price > 0);
        if paid || self.gather.booked.is_some() {
            return Err(Refusal::OneAtATime);
        }
        if self.overseer.sprigs() < price {
            return Err(Refusal::NotEnoughSprigs);
        }
        self.planned(kind, cfg).ok_or(Refusal::Crowded)?;
        self.overseer.spend(price);
        self.gather.booked = Some((kind, price));
        Ok(())
    }

    /// Give back what was paid for an event that has not started yet.
    pub fn call_off(&mut self, cfg: &SimConfig) -> bool {
        let Some((_, paid)) = self.gather.booked.take() else {
            return false;
        };
        self.overseer.grant(paid, &cfg.economy);
        true
    }

    /// Villager `id` still has a gathering to smile about.
    pub fn good_spirits(&self, id: u32) -> bool {
        self.gather.cheerful(id, self.tick)
    }

    /// Put villager `id` in good spirits for `days` game days from now.
    pub fn cheer_up(&mut self, id: u32, days: u32, cfg: &SimConfig) {
        let until = self.tick + u64::from(days) * u64::from(cfg.time.ticks_per_day);
        let all = &mut self.gather.spirits;
        match all.binary_search_by_key(&id, |s| s.0) {
            Ok(i) => all[i].1 = all[i].1.max(until),
            Err(i) => all.insert(i, (id, until)),
        }
    }
}

// ----------------------------------------------------------------- the clock

/// Those who come to `d` when it starts by itself: somebody free, awake if
/// anybody is, and the free ones they know best, then those nearest.
fn company(s: &SimState, d: &KindDef, n: usize, day: i64, cfg: &SimConfig) -> Vec<u32> {
    let (w, c) = (s.world.width(), &cfg.gatherings);
    let free: Vec<&Villager> = s
        .villagers
        .iter()
        .filter(|v| may_come(v, d) && chebyshev(w, v.tile, s.camp.tile) <= c.reach)
        .collect();
    let mut hosts = free.clone();
    hosts.retain(|v| !v.is_child(s.tick, cfg));
    // With everybody in bed, one of those who would get up for it does.
    if hosts.iter().any(|v| v.task.action != Action::Sleep) {
        hosts.retain(|v| v.task.action != Action::Sleep);
    }
    if hosts.is_empty() || free.len() < c.fewest as usize {
        return Vec::new();
    }
    let mut rng = SplitMix64::new(s.seed ^ SALT ^ (day as u64).rotate_left(20));
    let host = hosts[rng.below(hosts.len() as u32) as usize];
    let known = |id: u32| host.affinity.iter().find(|a| a.0 == id).map_or(0, |a| a.1);
    let mut all: Vec<_> = free
        .iter()
        .filter(|v| v.id != host.id)
        .map(|v| {
            let asleep = v.task.action == Action::Sleep;
            let far = chebyshev(w, v.tile, host.tile);
            (asleep, std::cmp::Reverse(known(v.id)), far, v.id)
        })
        .collect();
    all.sort_unstable();
    let others = all.into_iter().map(|a| a.3).take(n.saturating_sub(1));
    std::iter::once(host.id).chain(others).collect()
}

/// Hold `kind` now, or say that it cannot be.
fn start(s: &mut SimState, kind: Kind, day: i64, cfg: &SimConfig) -> bool {
    let c = &cfg.gatherings;
    let d = c.def(kind);
    let helps = s.helps(cfg);
    let more_stalls = (helps.stalls.len() as u32).saturating_sub(1);
    let (more, longer) = match kind {
        Kind::Picnic if helps.table.is_some() => (c.at_a_table, 0),
        Kind::Picnic if helps.seat.is_some() => (c.at_a_seat, 0),
        Kind::Campfire => {
            let n = helps.by_fire.min(c.most_more);
            (n, n * c.longer)
        }
        Kind::Market => (c.at_a_stall * more_stalls, 0),
        _ => (0, 0),
    };
    let asked = if d.price > 0 {
        s.villagers.iter().map(|v| v.id).collect()
    } else {
        company(s, d, (d.guests + more) as usize, day, cfg)
    };
    if d.price == 0 && asked.len() < c.fewest as usize {
        return false;
    }
    let Some(scene) = s.scene(kind, asked.len(), &helps, cfg) else {
        // The ground will not have changed in a minute: look again tomorrow.
        s.gather.note_held(kind, day + 1 - i64::from(d.every_days));
        return false;
    };
    let guest = |(id, &tile): (u32, &u32)| Guest {
        id,
        tile,
        came: false,
    };
    let mut guests: Vec<Guest> = asked.into_iter().zip(&scene.seats).map(guest).collect();
    guests.sort_unstable_by_key(|g| g.id);
    let minutes = u64::from(d.minutes + longer);
    s.gather.note_held(kind, day);
    s.gather.now = Some(Gathering {
        kind,
        tile: scene.tile,
        since: s.tick,
        until: s.tick + minutes * cfg.time.ticks_per_hour() / 60,
        parts: scene.parts,
        guests,
    });
    true
}

/// It is over: those who came know each other better and are in good spirits.
fn finish(s: &mut SimState, cfg: &SimConfig) {
    let Some(g) = s.gather.now.take() else { return };
    let d = cfg.gatherings.def(g.kind);
    for v in &mut s.villagers {
        if v.task.action == Action::Gather {
            v.path.clear();
            ai::end_task(v, &mut s.rt.claims);
        }
    }
    let came: Vec<&Guest> = g.guests.iter().filter(|x| x.came).collect();
    let w = s.world.width();
    let mut pairs = Vec::new();
    for a in &came {
        let friends = s.villager(a.id).map_or(&[][..], |v| &v.affinity);
        let known = |id: u32| friends.iter().find(|f| f.0 == id).map_or(0, |f| f.1);
        let mut others: Vec<_> = came
            .iter()
            .filter(|b| b.id != a.id)
            .map(|b| {
                let far = chebyshev(w, a.tile, b.tile);
                (std::cmp::Reverse(known(b.id)), far, b.id)
            })
            .collect();
        others.sort_unstable();
        let near = others.iter().take(COMPANIONS);
        pairs.extend(near.map(|o| (a.id.min(o.2), a.id.max(o.2))));
    }
    pairs.sort_unstable();
    pairs.dedup();
    let slots = cfg.life.affinity_slots;
    for (a, b) in pairs {
        for (one, other) in [(a, b), (b, a)] {
            if let Ok(i) = s.villagers.binary_search_by_key(&one, |v| v.id) {
                for _ in 0..d.friends {
                    s.villagers[i].bump_affinity(other, slots);
                }
            }
        }
    }
    for x in &came {
        s.cheer_up(x.id, d.spirits_days, cfg);
    }
    let day = s.calendar(cfg).day;
    s.troubles.gathered(came.iter().map(|x| x.id), day);
    if d.price > 0 {
        let (kind, guests) = (g.kind, came.len() as u32);
        s.chronicle.push(s.tick, Event::Gathered { kind, guests });
    }
}

fn has_stall(s: &SimState, cfg: &SimConfig) -> bool {
    let stalls = &cfg.gatherings.stalls;
    let of = |item| cfg.catalog.thing(item);
    let mut placed = s.overseer.placed.iter();
    placed.any(|p| of(p.item).is_some_and(|t| stalls.contains(&t.key)))
}

/// End what is over, and start what is due. Looks once a game minute.
pub(crate) fn step(s: &mut SimState, cal: &Calendar, cfg: &SimConfig) {
    if s.gather.now().is_some_and(|g| s.tick >= g.until) {
        finish(s, cfg);
    }
    let minute = (cfg.time.ticks_per_hour() / 60).max(1);
    if !s.tick.is_multiple_of(minute) {
        return;
    }
    let (c, m) = (&cfg.gatherings, cal.minute_of_day);
    let due = |k: Kind| (c.def(k).starts.0..=c.def(k).starts.1).contains(&m);
    // What was paid for waits until somebody is there to see it.
    if let Some(kind) = s.gather.booked().filter(|&k| due(k) && !s.rt.away) {
        finish(s, cfg);
        if start(s, kind, cal.day, cfg) {
            s.gather.booked = None;
        }
        return;
    }
    if s.gather.now.is_some() {
        return;
    }
    if !has_stall(s, cfg) {
        s.gather.stall_day = None;
    } else if s.gather.stall_day.is_none() {
        s.gather.stall_day = Some(cal.day);
    }
    for d in c.kinds.iter().filter(|d| d.price == 0 && due(d.kind)) {
        let last = s.gather.last(d.kind);
        let ready = last.is_none_or(|l| cal.day - l >= i64::from(d.every_days));
        let can = match d.kind {
            // Out on the grass, with something to eat.
            Kind::Picnic => {
                let enough = s.camp.food >= s.villagers.len() as u32;
                enough && cal.season != Season::Winter
            }
            Kind::Market => s.gather.stall_day.is_some_and(|t| cal.day > t),
            _ => true,
        };
        if ready
            && can
            && rolled(s.seed, cal.day, d).is_some_and(|at| m >= at)
            && start(s, d.kind, cal.day, cfg)
        {
            return;
        }
    }
}

/// The game day turned: let go of spirits that have passed.
pub(crate) fn new_day(s: &mut SimState) {
    let now = s.tick;
    s.gather.spirits.retain(|x| x.1 > now);
}

/// Nobody walks on a quiet day: what was on is over.
pub(crate) fn quiet_day(s: &mut SimState, cfg: &SimConfig) {
    finish(s, cfg);
}
