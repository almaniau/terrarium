//! Visitors (earning rework, E3): people from elsewhere who come over for the
//! day to see what the player placed. Every different thing worth seeing
//! brings its own; another of the same brings nobody more. They walk in from
//! out of town, leave a few Sprigs at what they came for, look around, and go
//! home before night. A few more come for a market or an event that was paid
//! for.
//!
//! They are not villagers: nobody makes way for them, and nothing here
//! touches what the town does. Whatever is random comes from the world's seed
//! on a stream of its own. Amounts live in `data/visitors.ron`.

use serde::{Deserialize, Serialize};

use crate::camp::chebyshev;
use crate::catalog::CatalogConfig;
use crate::config::SimConfig;
use crate::gather::{Ground, Kind};
use crate::overseer::Source;
use crate::path::{Pathfinder, passable};
use crate::rng::SplitMix64;
use crate::sim::SimState;
use crate::terrain::{Resource, Terrain};
use crate::time::Calendar;
use crate::villager::STEP;
use crate::world::World;

const SALT: u64 = 0x5EE5_0000_0000_000F;
/// Path searches give up after this many tiles.
const SEARCH: u32 = 20_000;
/// Minutes until who found no way in looks again.
const WAIT: u32 = 5;
/// Ways into town that are tried on a day.
const WAYS: usize = 6;
/// How far from something they still stand to look at it.
const CLOSE: i32 = 3;
/// How near those who come for an event stand to it.
const CROWD: (u32, u32) = (3, 6);

/// Something worth coming for, by its key in the catalog.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SightDef {
    pub thing: String,
    pub draws: u32,
}

/// Tunables from `data/visitors.ron`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct VisitorsConfig {
    pub opens: u32,
    pub latest: u32,
    pub home_by: u32,
    pub stay: (u32, u32),
    pub look: (u32, u32),
    pub leaves: u32,
    pub most_a_day: u32,
    pub most_here: u32,
    pub fair_here: u32,
    pub from: (u32, u32),
    pub fair: u32,
    pub fairs: Vec<Kind>,
    pub sights: Vec<SightDef>,
}

impl VisitorsConfig {
    pub fn validate(&self, catalog: &CatalogConfig) -> Result<(), String> {
        if self.latest < self.opens || self.home_by <= self.latest || self.home_by >= 24 * 60 {
            return Err("they come from opens to latest, and are home by home_by".into());
        }
        for (least, most) in [self.stay, self.look] {
            if least == 0 || most < least {
                return Err("stay and look are (least, most) minutes".into());
            }
        }
        if self.from.0 < 8 || self.from.1 < self.from.0 {
            return Err("from is (nearest, farthest), and out of town".into());
        }
        if self.most_here == 0 || self.fair_here < self.most_here {
            return Err("most_here is 1 or more, and fair_here no less".into());
        }
        for (i, d) in self.sights.iter().enumerate() {
            if !catalog.things.iter().any(|t| t.key == d.thing) {
                return Err(format!("nothing is called {}", d.thing));
            }
            if d.draws == 0 {
                return Err(format!("{} draws nobody", d.thing));
            }
            if self.sights[..i].iter().any(|o| o.thing == d.thing) {
                return Err(format!("{} is listed twice", d.thing));
            }
        }
        Ok(())
    }
}

/// What somebody looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sees {
    /// Something that was placed, by its id.
    Thing(u32),
    /// The market, or the event that is on.
    Fair,
}

/// Somebody from elsewhere.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visitor {
    /// Never used again: how they look comes from it.
    pub id: u32,
    pub child: bool,
    /// What they came for.
    pub sees: Sees,
    /// What they are looking at now, or on their way to.
    at: Sees,
    tile: u32,
    /// The rest of the way, last tile first.
    path: Vec<u32>,
    /// When they set out from `tile`.
    since: u64,
    /// Ticks for a tile.
    pace: u32,
    /// Until when they look, once they are there.
    look: Option<u64>,
    /// From when on they have seen enough.
    enough: u64,
    going_home: bool,
    /// When they left something.
    left: Option<u64>,
    turns: u32,
}

impl Visitor {
    pub fn tile(&self) -> u32 {
        self.tile
    }

    pub fn moving(&self) -> bool {
        !self.path.is_empty()
    }

    /// The tile they step to next.
    pub fn next(&self) -> Option<u32> {
        self.path.last().copied()
    }

    /// The rest of the way, last tile first.
    pub fn way(&self) -> &[u32] {
        &self.path
    }

    pub fn going_home(&self) -> bool {
        self.going_home
    }

    /// The tick they left something at what they came for.
    pub fn left(&self) -> Option<u64> {
        self.left
    }

    /// Where they are, in fixed-point tiles.
    pub fn fp(&self, map_width: u32, tick: u64) -> (i32, i32) {
        let fp = |t: u32| {
            let (x, y) = (t % map_width, t / map_width);
            ((x * STEP) as i32, (y * STEP) as i32)
        };
        let (a, b) = (fp(self.tile), fp(self.next().unwrap_or(self.tile)));
        let gone = tick.saturating_sub(self.since).min(u64::from(self.pace)) as i32;
        let part = |a: i32, b: i32| a + (b - a) * gone / self.pace.max(1) as i32;
        (part(a.0, b.0), part(a.1, b.1))
    }

    /// The middle of what they are looking at, standing before it.
    pub fn looks_at(&self, s: &SimState, cfg: &SimConfig) -> Option<u32> {
        self.look.filter(|_| !self.moving())?;
        let tiles = s.sight_tiles(self.at, cfg)?;
        Some(tiles[tiles.len() / 2])
    }

    /// The tile they are on, or on their way to stand on.
    fn spot(&self) -> u32 {
        self.path.first().copied().unwrap_or(self.tile)
    }

    /// Walk on. False if something is in the way now.
    fn walk(&mut self, world: &World, tick: u64) -> bool {
        while let Some(&n) = self.path.last() {
            if !passable(world, n) || !world.step_ok(self.tile as usize, n as usize) {
                return false;
            }
            if tick < self.since + u64::from(self.pace) {
                return true;
            }
            self.path.pop();
            self.tile = n;
            self.since += u64::from(self.pace);
        }
        true
    }

    fn set_out(&mut self, path: Vec<u32>, tick: u64) {
        self.path = path;
        self.since = tick;
        self.look = None;
    }
}

/// Who is in town (their own block in saves, from v19).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visitors {
    here: Vec<Visitor>,
    day: Option<i64>,
    /// How many came today for what is placed, and the kinds they came for.
    came: u32,
    seen: Vec<u16>,
    /// Where they come into sight today, if there is a way.
    gate: Option<u32>,
    /// The start of the last event they came for, and how many did.
    fair: Option<(u64, u32)>,
    next_id: u32,
}

impl Visitors {
    pub fn here(&self) -> &[Visitor] {
        &self.here
    }

    /// Where they come into sight today.
    pub fn gate(&self) -> Option<u32> {
        self.gate
    }

    /// Where they all are.
    pub(crate) fn tiles(&self) -> impl Iterator<Item = u32> + '_ {
        self.here.iter().map(|v| v.tile)
    }

    /// Somebody is on `t`, or about to be.
    pub(crate) fn stands_on(&self, t: u32) -> bool {
        let mut all = self.here.iter();
        all.any(|v| v.tile == t || v.next() == Some(t))
    }
}

/// How many `item` draws, if it is worth coming for.
fn draws(item: u16, cfg: &SimConfig) -> u32 {
    let key = cfg.catalog.thing(item).map(|t| &t.key);
    let mut all = cfg.visitors.sights.iter();
    all.find(|d| Some(&d.thing) == key).map_or(0, |d| d.draws)
}

/// Those who come for page `i` of the field notes are due on their own, under
/// this number and `i`: a crowd for one thing would wait until all of it fits.
const PAGE: u16 = 0xFF00;

/// How many finished pages of the field notes there are to come for.
fn pages(s: &SimState, cfg: &SimConfig) -> impl Iterator<Item = (u16, u32)> {
    let done = |p: &(u16, crate::notes::Page)| s.notes.finished(p.1, &cfg.notes);
    let all = (0..).zip(crate::notes::PAGES).filter(done);
    all.map(|(i, _)| (PAGE | i, 1))
}

fn is_book(item: u16, cfg: &SimConfig) -> bool {
    let thing = cfg.catalog.thing(item);
    thing.is_some_and(|t| t.key == cfg.notes.stand)
}

/// The different things to see, by item number, and how many each draws, and
/// each finished page of the book.
fn sights(s: &SimState, cfg: &SimConfig) -> Vec<(u16, u32)> {
    let done = |p: &&crate::overseer::Placed| cfg.catalog.missing(p) == 0;
    let mut items: Vec<u16> = s
        .overseer
        .placed
        .iter()
        .filter(done)
        .map(|p| p.item)
        .collect();
    items.sort_unstable();
    items.dedup();
    let book = items.iter().any(|&i| is_book(i, cfg));
    let pages: Vec<(u16, u32)> = pages(s, cfg).filter(|_| book).collect();
    let worth = items.into_iter().map(|i| (i, draws(i, cfg)));
    worth.filter(|d| d.1 > 0).chain(pages).collect()
}

fn stream(seed: u64, a: u64, b: u64) -> SplitMix64 {
    let mix = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    SplitMix64::new(seed ^ SALT ^ mix)
}

/// The minute of `day` from which on somebody comes for `item`.
fn comes_at(seed: u64, day: i64, item: u16, cfg: &SimConfig) -> u32 {
    let c = &cfg.visitors;
    c.opens + stream(seed, day as u64, u64::from(item)).below(c.latest - c.opens + 1)
}

fn between(rng: &mut SplitMix64, (least, most): (u32, u32)) -> u64 {
    u64::from(least + rng.below(most - least + 1))
}

/// Ground to stand on without being in the way.
fn standable(world: &World, t: u32) -> bool {
    let i = t as usize;
    passable(world, t)
        && world.is_known(i)
        && world.crossing_at(i) == 0
        && world.terrain_at(i) != Terrain::Farmland
        && !world.dug_at(i)
        && world.resource_at(i) == Resource::None
}

/// Where to stand to look at `tiles`: before them, then beside them, then
/// wherever there is room close by.
fn before(world: &World, tiles: &[u32]) -> Vec<u32> {
    let (w, h) = (world.width() as i32, world.height() as i32);
    let xs = tiles.iter().map(|&t| t as i32 % w);
    let (x0, x1) = (xs.clone().min().unwrap_or(0), xs.max().unwrap_or(0));
    let ys = tiles.iter().map(|&t| t as i32 / w);
    let (y0, y1) = (ys.clone().min().unwrap_or(0), ys.max().unwrap_or(0));
    let mut all: Vec<(i32, i32, i32)> = Vec::new();
    for y in (y0 - CLOSE).max(0)..=(y1 + CLOSE).min(h - 1) {
        for x in (x0 - CLOSE).max(0)..=(x1 + CLOSE).min(w - 1) {
            let (dx, dy) = ((x0 - x).max(x - x1).max(0), (y0 - y).max(y - y1).max(0));
            if dx.max(dy) == 0 {
                continue;
            }
            // Seen from the front, and not from behind.
            let side = if y > y1 {
                dx
            } else if y < y0 {
                20
            } else {
                10
            };
            all.push((side + 2 * dy.max(dx), (2 * x - x0 - x1).abs(), y * w + x));
        }
    }
    all.sort_unstable();
    let tiles = all.into_iter().map(|a| a.2 as u32);
    tiles.filter(|&t| standable(world, t)).collect()
}

impl SimState {
    /// How many visitors come on a day like this one.
    pub fn visitors_a_day(&self, cfg: &SimConfig) -> u32 {
        let all: u32 = sights(self, cfg).iter().map(|d| d.1).sum();
        all.min(cfg.visitors.most_a_day)
    }

    /// How many more would come on a day if `item` were there, and finished.
    pub fn would_come_for(&self, item: u16, cfg: &SimConfig) -> u32 {
        if self.overseer.placed.iter().any(|p| p.item == item) {
            return 0;
        }
        let room = cfg.visitors.most_a_day - self.visitors_a_day(cfg);
        let pages = pages(self, cfg).filter(|_| is_book(item, cfg)).count();
        (draws(item, cfg) + pages as u32).min(room)
    }

    /// The tiles of what somebody sees, while it is there.
    pub fn sight_tiles(&self, what: Sees, cfg: &SimConfig) -> Option<Vec<u32>> {
        match what {
            Sees::Thing(id) => {
                let p = self.overseer.placed.iter().find(|p| p.id == id)?;
                Some(self.placed_tiles(p, cfg)).filter(|t| !t.is_empty())
            }
            Sees::Fair => fair_now(self, cfg).map(|g| vec![g.tile]),
        }
    }
}

/// What is on that people come over for.
fn fair_now<'a>(s: &'a SimState, cfg: &SimConfig) -> Option<&'a crate::gather::Gathering> {
    let now = s.gather.now();
    now.filter(|g| cfg.visitors.fairs.contains(&g.kind))
}

/// Where they come into sight: open land out of town that people can walk to.
fn find_gate(s: &SimState, day: i64, pf: &mut Pathfinder, cfg: &SimConfig) -> Option<u32> {
    let (w, h, fire) = (s.world.width(), s.world.height(), s.camp.tile);
    let (near, far) = cfg.visitors.from;
    let g = Ground::new(s);
    let (x, y) = s.world.xy(fire as usize);
    let rows = y.saturating_sub(far)..=(y + far).min(h - 1);
    let mut all: Vec<u32> = rows
        .flat_map(|y| (x.saturating_sub(far)..=(x + far).min(w - 1)).map(move |x| y * w + x))
        .filter(|&t| chebyshev(w, t, fire) >= near && g.open(t))
        .collect();
    let mut rng = stream(s.seed, day as u64, u64::MAX);
    for _ in 0..WAYS {
        if all.is_empty() {
            return None;
        }
        let t = all.swap_remove(rng.below(all.len() as u32) as usize);
        // Not the long way around a lake.
        let door = crate::camp::doorstep(&s.world, &s.camp);
        let way = pf.find(&s.world, t, door, SEARCH);
        if way.is_some_and(|p| p.len() <= 4 * far as usize) {
            return Some(t);
        }
    }
    None
}

/// A way for somebody on `from` to stand before `what`, where nobody else
/// does.
fn way_to(
    s: &SimState,
    from: u32,
    what: Sees,
    others: &[Visitor],
    pf: &mut Pathfinder,
    cfg: &SimConfig,
) -> Option<Vec<u32>> {
    let world = &s.world;
    let free = |t: &u32| others.iter().all(|v| v.spot() != *t);
    let spots: Vec<u32> = match what {
        Sees::Thing(_) => before(world, &s.sight_tiles(what, cfg)?),
        Sees::Fair => {
            let g = fair_now(s, cfg)?;
            let (w, covers) = (world.width(), g.covers(world));
            let (x, y) = world.xy(g.tile as usize);
            let rows = y..(y + CROWD.1).min(world.height());
            let mut all: Vec<u32> = rows
                .flat_map(|y| {
                    let cols = x.saturating_sub(CROWD.1)..=(x + CROWD.1).min(w - 1);
                    cols.map(move |x| y * w + x)
                })
                .filter(|&t| chebyshev(w, t, g.tile) >= CROWD.0 && standable(world, t))
                .filter(|t| !covers.contains(t) && g.guests.iter().all(|v| v.tile != *t))
                .collect();
            // Here and there, with room between them.
            let mut rng = stream(s.seed, u64::from(from), s.tick);
            for i in (1..all.len()).rev() {
                all.swap(i, rng.below(i as u32 + 1) as usize);
            }
            all.retain(|&t| others.iter().all(|v| chebyshev(w, v.spot(), t) > 1));
            all
        }
    };
    let mut ways = spots.into_iter().filter(free).take(WAYS);
    ways.find_map(|t| pf.find(world, from, t, SEARCH))
}

/// Somebody comes into sight, `behind` those they are with.
fn arrive(
    s: &mut SimState,
    sees: Sees,
    (behind, child): (u32, bool),
    pf: &mut Pathfinder,
    cfg: &SimConfig,
) -> bool {
    let Some(gate) = s.visitors.gate else {
        return false;
    };
    let Some(path) = way_to(s, gate, sees, &s.visitors.here, pf, cfg) else {
        return false;
    };
    let id = s.visitors.next_id;
    let pace = (STEP / cfg.villagers.walk_speed.max(1)).max(1);
    let minute = cfg.time.ticks_per_hour();
    let stay = between(&mut stream(s.seed, u64::from(id), 1), cfg.visitors.stay);
    s.visitors.next_id += 1;
    s.visitors.here.push(Visitor {
        id,
        child,
        sees,
        at: sees,
        tile: gate,
        path,
        since: s.tick + u64::from(2 * behind * pace),
        pace,
        look: None,
        enough: s.tick + stay * minute / 60,
        going_home: false,
        left: None,
        turns: 0,
    });
    true
}

/// Pay what `v` leaves, once.
fn leave_something(s: &mut SimState, v: &mut Visitor, cfg: &SimConfig) {
    if v.left.is_none() {
        v.left = Some(s.tick);
        let n = cfg.visitors.leaves;
        s.overseer.pay(Source::Guests, n, n, &cfg.economy);
    }
}

/// What `v` turns to when they have seen what is before them.
fn next_sight(s: &SimState, v: &Visitor, cfg: &SimConfig) -> Option<Sees> {
    let mut rng = stream(s.seed, u64::from(v.id), 2 + u64::from(v.turns));
    if fair_now(s, cfg).is_some() && v.at != Sees::Fair && rng.below(2) == 0 {
        return Some(Sees::Fair);
    }
    let worth = |p: &&crate::overseer::Placed| {
        cfg.catalog.missing(p) == 0 && Sees::Thing(p.id) != v.at && draws(p.item, cfg) > 0
    };
    let all: Vec<u32> = s
        .overseer
        .placed
        .iter()
        .filter(worth)
        .map(|p| p.id)
        .collect();
    let n = all.len() as u32;
    (n > 0).then(|| Sees::Thing(all[rng.below(n) as usize]))
}

/// One tick for `v`. False once they are gone.
fn go_on(
    s: &mut SimState,
    v: &mut Visitor,
    others: &[Visitor],
    late: bool,
    pf: &mut Pathfinder,
    cfg: &SimConfig,
) -> bool {
    let tick = s.tick;
    let clear = v.walk(&s.world, tick);
    let there = s.sight_tiles(v.at, cfg).is_some();
    if v.moving() && clear && (there || v.going_home) {
        return true;
    }
    if v.going_home {
        if !v.moving() {
            return false;
        }
        // The way home is closed: look for another.
        let way = pf.find(&s.world, v.tile, v.path[0], SEARCH);
        let found = way.is_some();
        v.set_out(way.unwrap_or_default(), tick);
        return found;
    }
    if there && !v.moving() {
        let Some(until) = v.look else {
            let mut rng = stream(s.seed, u64::from(v.id), 1_000 + u64::from(v.turns));
            let look = between(&mut rng, cfg.visitors.look);
            v.look = Some(tick + look * cfg.time.ticks_per_hour() / 60);
            return true;
        };
        if tick < until {
            return true;
        }
        if v.at == v.sees {
            leave_something(s, v, cfg);
        }
        // Those who came for an evening stay for all of it.
        if v.sees == Sees::Fair {
            return true;
        }
    }
    v.turns += 1;
    // What they came for first, wherever it is now.
    let unseen = v.left.is_none() && v.sees != Sees::Fair;
    let wants = if unseen {
        let there = s.sight_tiles(v.sees, cfg).is_some();
        (there && v.turns < 5).then_some(v.sees)
    } else if tick >= v.enough || late || v.sees == Sees::Fair {
        None
    } else {
        next_sight(s, v, cfg)
    };
    if let Some(what) = wants
        && let Some(path) = way_to(s, v.tile, what, others, pf, cfg)
    {
        v.at = what;
        v.set_out(path, tick);
        return true;
    }
    if !unseen && tick < v.enough && !late && v.sees != Sees::Fair && there {
        // Nothing else to see: another look at this.
        v.look = None;
        return true;
    }
    v.going_home = true;
    let home = s
        .visitors
        .gate
        .and_then(|g| pf.find(&s.world, v.tile, g, SEARCH));
    let found = home.is_some();
    v.set_out(home.unwrap_or_default(), tick);
    found && v.moving()
}

/// Who is due comes into sight. Looks once a game minute.
fn look_for_more(s: &mut SimState, cal: &Calendar, pf: &mut Pathfinder, cfg: &SimConfig) {
    let c = &cfg.visitors;
    let fair = fair_now(s, cfg).map(|g| g.since);
    let m = cal.minute_of_day;
    // Who was due and found the town full may still come a little later.
    let open = (c.opens..c.home_by.saturating_sub(c.stay.0).max(c.latest + 1)).contains(&m);
    let all = if open { sights(s, cfg) } else { Vec::new() };
    if fair.is_none() && all.is_empty() {
        return;
    }
    if s.visitors.day != Some(cal.day) {
        s.visitors.day = Some(cal.day);
        s.visitors.came = 0;
        s.visitors.seen.clear();
        s.visitors.gate = None;
    }
    if s.visitors.gate.is_none_or(|g| !passable(&s.world, g)) {
        s.visitors.gate = find_gate(s, cal.day, pf, cfg);
    }
    if let Some(since) = fair {
        let came = s.visitors.fair.filter(|f| f.0 == since).map_or(0, |f| f.1);
        if came < c.fair && s.visitors.here.len() < c.fair_here as usize {
            let child = came % 2 == 1 && odd(s);
            arrive(s, Sees::Fair, (0, child), pf, cfg);
            s.visitors.fair = Some((since, came + 1));
            return;
        }
    }
    let due = all.into_iter().filter(|d| !s.visitors.seen.contains(&d.0));
    let mut due: Vec<_> = due
        .map(|(item, n)| (comes_at(s.seed, cal.day, item, cfg), item, n))
        .filter(|d| d.0 <= m)
        .collect();
    due.sort_unstable();
    for (from, item, n) in due {
        // Whoever finds no way in now looks again in a while.
        if (m - from).is_multiple_of(WAIT) && come_for(s, item, n, pf, cfg) {
            return;
        }
    }
}

/// Those who come for `item`, if there is room for them and a way in.
fn come_for(s: &mut SimState, item: u16, n: u32, pf: &mut Pathfinder, cfg: &SimConfig) -> bool {
    let c = &cfg.visitors;
    let n = n.min(c.most_a_day.saturating_sub(s.visitors.came));
    let room = (c.most_here as usize).saturating_sub(s.visitors.here.len());
    if n == 0 || room < n as usize {
        return false;
    }
    // The newest of its kind.
    let of = |p: &&crate::overseer::Placed| {
        let it = p.item == item || (item >= PAGE && is_book(p.item, cfg));
        it && cfg.catalog.missing(p) == 0
    };
    let Some(id) = s.overseer.placed.iter().filter(of).map(|p| p.id).max() else {
        return false;
    };
    let mut some = 0;
    for k in 0..n {
        let child = k > 0 && odd(s);
        some += u32::from(arrive(s, Sees::Thing(id), (k, child), pf, cfg));
    }
    if some > 0 {
        s.visitors.came += some;
        s.visitors.seen.push(item);
    }
    some > 0
}

/// Whether the next to come is one of two sorts.
fn odd(s: &SimState) -> bool {
    stream(s.seed, u64::from(s.visitors.next_id), 0).below(2) == 1
}

/// One tick of the visitors' day.
pub(crate) fn step(s: &mut SimState, cal: &Calendar, cfg: &SimConfig) {
    let minute = (cfg.time.ticks_per_hour() / 60).max(1);
    let look = s.tick.is_multiple_of(minute);
    if !look && s.visitors.here.is_empty() {
        return;
    }
    let Some(mut pf) = s.rt.pf.take() else { return };
    let c = &cfg.visitors;
    let late = !(c.opens..c.home_by).contains(&cal.minute_of_day);
    let mut i = 0;
    while i < s.visitors.here.len() {
        let mut v = s.visitors.here.remove(i);
        let others = std::mem::take(&mut s.visitors.here);
        let stays = go_on(s, &mut v, &others, late, &mut pf, cfg);
        s.visitors.here = others;
        if stays {
            s.visitors.here.insert(i, v);
            i += 1;
        }
    }
    if look {
        look_for_more(s, cal, &mut pf, cfg);
    }
    s.rt.pf = Some(pf);
}

/// Nobody walks on a quiet day, which has just passed: those who were here
/// leave what they would have, and so do that day's own.
pub(crate) fn quiet_day(s: &mut SimState, cfg: &SimConfig) {
    let unpaid = s.visitors.here.iter().filter(|v| v.left.is_none()).count() as u32;
    let n = (unpaid + s.visitors_a_day(cfg)) * cfg.visitors.leaves;
    s.visitors.here.clear();
    let all = sights(s, cfg);
    if n == 0 && all.is_empty() {
        return;
    }
    s.overseer.pay(Source::Guests, n, n, &cfg.economy);
    // Who would have come by now has been.
    let cal = s.calendar(cfg);
    let been = |d: &&(u16, u32)| comes_at(s.seed, cal.day, d.0, cfg) <= cal.minute_of_day;
    let been: Vec<(u16, u32)> = all.iter().filter(been).copied().collect();
    s.visitors.day = Some(cal.day);
    s.visitors.gate = None;
    s.visitors.came = been.iter().map(|d| d.1).sum();
    s.visitors.seen = been.iter().map(|d| d.0).collect();
}
