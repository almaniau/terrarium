//! Field notes (L1): what lives around the town, and the book the villagers
//! draw it in.
//!
//! At its hours an animal is somewhere on land the town knows, whether or not
//! anybody looks. Once there is a book stand, whoever has time to spare draws
//! what is not in the book yet when they come across it (`ai`), and goes to
//! look for the one the player circled. Where and when something is about
//! comes from the world's seed and the day, on a random stream of its own;
//! frog and snail are only out in a shower (`showers`).
//! What lives where is in `data/notes.ron`.

use serde::{Deserialize, Serialize};

use crate::ai::Action;
use crate::camp::chebyshev;
use crate::catalog::CatalogConfig;
use crate::chronicle::Event;
use crate::config::SimConfig;
use crate::finds;
use crate::land::Growth;
use crate::passage::Object;
use crate::path::{Pathfinder, passable};
use crate::rng::SplitMix64;
use crate::showers::ShowersConfig;
use crate::sim::SimState;
use crate::terrain::Terrain;
use crate::time::{Calendar, MINUTES_PER_DAY, Season};
use crate::world::World;

const NOTES_SALT: u64 = 0xF1E1_D000_0000_0021;

/// How far from the fire a place is looked for, nearest first, in tiles.
const REACH: [u32; 3] = [20, 36, 56];
/// Nothing wild comes closer to the fire than this.
const SHY: u32 = 5;
/// And no closer to another animal than this.
const APART: u32 = 3;
/// Places tried in one stretch of land before looking farther out.
const TRIES: u32 = 12;

/// Append only: what is in the book is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Species {
    RoseButterfly,
    HoneyButterfly,
    SkyButterfly,
    CreamButterfly,
    Robin,
    Bluebird,
    Goldfinch,
    BlueDragonfly,
    RedDragonfly,
    Crab,
    Carp,
    Frog,
    Heron,
    Squirrel,
    Hedgehog,
    Woodpecker,
    Snail,
    Fox,
    SnowHare,
    Owl,
    Firefly,
    Moth,
    Bat,
    NorthernLights,
}

/// Everything in the book, page by page.
pub const SPECIES: [Species; 24] = [
    Species::RoseButterfly,
    Species::HoneyButterfly,
    Species::SkyButterfly,
    Species::CreamButterfly,
    Species::Robin,
    Species::Bluebird,
    Species::Goldfinch,
    Species::BlueDragonfly,
    Species::RedDragonfly,
    Species::Crab,
    Species::Carp,
    Species::Frog,
    Species::Heron,
    Species::Squirrel,
    Species::Hedgehog,
    Species::Woodpecker,
    Species::Snail,
    Species::Fox,
    Species::SnowHare,
    Species::Owl,
    Species::Firefly,
    Species::Moth,
    Species::Bat,
    Species::NorthernLights,
];

/// The four pages of the book.
pub const PAGES: [Page; 4] = [Page::Meadow, Page::Water, Page::Woods, Page::Night];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Page {
    Meadow,
    Water,
    Woods,
    Night,
}

/// Where something is to be seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Habitat {
    /// Open grass.
    Grass,
    /// In the water, next to land.
    Shore,
    /// In the water, away from land.
    Water,
    Sand,
    /// Open ground with a tree close by.
    Edge,
    /// In a tree that others do not hide.
    Tree,
    /// Over the town: the tile is where to look up from.
    Sky,
    /// Right beside a lamp, or over open grass where there is none.
    Lamp,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SpeciesDef {
    pub species: Species,
    pub name: String,
    pub page: Page,
    pub land: Habitat,
    pub seasons: Vec<Season>,
    /// Minutes of the day it is about, on past midnight if need be.
    pub hours: (u32, u32),
    /// Minutes it is in one place.
    pub stays: u32,
    /// How many of a hundred such stays it comes for at all.
    pub pct: u32,
    /// Only out while a shower falls, within its hours.
    #[serde(default)]
    pub rain: bool,
}

impl SpeciesDef {
    /// The stay it is in at `minute` of the day, the first being 0, and how
    /// many minutes of that are left. None out of hours.
    fn stay(&self, (from, to): (u32, u32), minute: u32) -> Option<(u32, u32)> {
        let into = (minute + MINUTES_PER_DAY - from % MINUTES_PER_DAY) % MINUTES_PER_DAY;
        let left = (to - from).checked_sub(into).filter(|&n| n > 0)?;
        let n = into / self.stays;
        Some((n, left.min((n + 1) * self.stays - into)))
    }

    /// The hours it comes on a day in this season with this `shower`, if it
    /// comes at all.
    fn comes(&self, season: Season, shower: Option<(u32, u32)>) -> Option<(u32, u32)> {
        let hours = if self.rain { shower } else { Some(self.hours) };
        hours.filter(|_| self.seasons.contains(&season))
    }
}

/// Tunables from `data/notes.ron`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct NotesConfig {
    pub stand: String,
    /// What draws moths (catalog.ron).
    pub lamp: String,
    pub notice: u32,
    pub outing_pct: u32,
    pub rest_days: u32,
    pub draw_ticks: u32,
    pub asked_pct: u32,
    pub quiet_pct: u32,
    pub showers: ShowersConfig,
    pub species: Vec<SpeciesDef>,
}

impl NotesConfig {
    pub fn validate(&self, catalog: &CatalogConfig) -> Result<(), String> {
        for s in SPECIES {
            if self.species.iter().filter(|d| d.species == s).count() != 1 {
                return Err(format!("{s:?} must be listed exactly once"));
            }
        }
        for d in &self.species {
            let (from, to) = d.hours;
            if from >= to || to - from > MINUTES_PER_DAY || from >= MINUTES_PER_DAY {
                return Err(format!("{:?} has no such hours", d.species));
            }
            if d.stays == 0 || d.seasons.is_empty() {
                return Err(format!("{:?} is never about", d.species));
            }
            if d.pct > 100 {
                return Err("a chance is at most 100 in a hundred".into());
            }
        }
        for key in [&self.stand, &self.lamp] {
            if !catalog.things.iter().any(|t| t.key == *key) {
                return Err(format!("there is no {key} in the catalog"));
            }
        }
        self.showers.validate()?;
        if self.draw_ticks == 0 || self.notice == 0 {
            return Err("notice and draw_ticks must be > 0".into());
        }
        if self.outing_pct.max(self.asked_pct).max(self.quiet_pct) > 100 {
            return Err("a chance is at most 100 in a hundred".into());
        }
        Ok(())
    }

    /// The entry for `species` (`validate` makes sure there is one).
    pub fn def(&self, species: Species) -> &SpeciesDef {
        self.species
            .iter()
            .find(|d| d.species == species)
            .expect("validated: every species is listed")
    }
}

/// An animal that is somewhere to be seen right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sight {
    pub species: Species,
    pub tile: u32,
    pub since: u64,
    /// The tick it goes, unless somebody is drawing it.
    pub until: u64,
}

/// Somebody on the way to draw something, or drawing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artist {
    pub villager: u32,
    pub species: Species,
    done: bool,
}

/// A picture in the book. Who drew it is kept with it, as they may leave.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub species: Species,
    pub villager: u32,
    /// Whose face they have (`SimState::soul`).
    pub soul: u32,
    pub name: String,
    /// The game day it was drawn.
    pub day: i64,
}

/// The book, and what is about (its own block in saves, from v21).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notes {
    /// In the order they were drawn.
    entries: Vec<Entry>,
    /// What the player circled.
    wanted: Option<Species>,
    about: Vec<Sight>,
    artist: Option<Artist>,
    /// The last day somebody drew what nobody had asked for.
    rested: Option<i64>,
}

impl Notes {
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn entry(&self, species: Species) -> Option<&Entry> {
        self.entries.iter().find(|e| e.species == species)
    }

    pub fn wanted(&self) -> Option<Species> {
        self.wanted
    }

    /// Everything on `page` is in the book.
    pub fn finished(&self, page: Page, cfg: &NotesConfig) -> bool {
        let mut on = cfg.species.iter().filter(|d| d.page == page);
        on.all(|d| self.entry(d.species).is_some())
    }

    /// Everything that is about, at most one of each.
    pub fn about(&self) -> &[Sight] {
        &self.about
    }

    pub fn sight(&self, species: Species) -> Option<&Sight> {
        self.about.iter().find(|s| s.species == species)
    }

    pub fn artist(&self) -> Option<Artist> {
        self.artist
    }

    /// Somebody may draw what nobody asked for again.
    fn rested(&self, day: i64, cfg: &NotesConfig) -> bool {
        self.rested
            .is_none_or(|d| day - d >= i64::from(cfg.rest_days))
    }

    /// What somebody at `tile` with time to spare could go and draw, and how
    /// far off it is: the circled one, else the nearest that is not in the
    /// book.
    pub(crate) fn to_draw(
        &self,
        tile: u32,
        w: u32,
        day: i64,
        asked_only: bool,
        cfg: &NotesConfig,
    ) -> Option<(Sight, u32)> {
        if self.artist.is_some() {
            return None;
        }
        let far = |s: &Sight| chebyshev(w, tile, s.tile);
        if let Some(s) = self.wanted.and_then(|x| self.sight(x)) {
            return Some((*s, far(s)));
        }
        if asked_only || !self.rested(day, cfg) {
            return None;
        }
        let new = self
            .about
            .iter()
            .filter(|s| self.entry(s.species).is_none());
        let near = new.min_by_key(|s| (far(s), s.species))?;
        Some((*near, far(near)))
    }

    pub(crate) fn begin(&mut self, villager: u32, species: Species) {
        self.artist = Some(Artist {
            villager,
            species,
            done: false,
        });
    }

    /// What villager `id` is drawing, while it is still there.
    pub(crate) fn drawn_by(&self, id: u32) -> Option<&Sight> {
        let a = self.artist.filter(|a| a.villager == id)?;
        self.sight(a.species)
    }

    pub(crate) fn finish(&mut self, id: u32) {
        if let Some(a) = self.artist.as_mut().filter(|a| a.villager == id) {
            a.done = true;
        }
    }

    /// Forget what is not on the land (a file somebody changed).
    pub(crate) fn settle(&mut self, tiles: usize) {
        self.about.retain(|s| (s.tile as usize) < tiles);
    }
}

impl SimState {
    /// There is a book for the notes to go into.
    pub fn has_book(&self, cfg: &SimConfig) -> bool {
        let mut things = cfg.catalog.things.iter();
        let stand = things.find(|t| t.key == cfg.notes.stand);
        stand.is_some_and(|t| self.overseer.placed.iter().any(|p| p.item == t.id))
    }

    /// Circle what they should look for next, or nothing. False if there is no
    /// book, or it is in there already.
    pub fn circle(&mut self, what: Option<Species>, cfg: &SimConfig) -> bool {
        if !self.has_book(cfg) || what.is_some_and(|x| self.notes.entry(x).is_some()) {
            return false;
        }
        self.notes.wanted = what;
        true
    }

    /// Villager `id` has drawn `species`.
    fn note_down(&mut self, id: u32, species: Species, day: i64) {
        if self.notes.wanted == Some(species) {
            self.notes.wanted = None;
        } else {
            self.notes.rested = Some(day);
        }
        let Some(name) = self.villager(id).map(|v| v.name.clone()) else {
            return;
        };
        if self.notes.entry(species).is_some() {
            return;
        }
        self.notes.entries.push(Entry {
            species,
            villager: id,
            soul: self.soul(id),
            name: name.clone(),
            day,
        });
        let event = Event::Drew { id, name, species };
        self.chronicle.push(self.tick, event);
    }
}

/// The random stream of `species` in stay `n` of `day`.
fn stream(seed: u64, day: i64, species: Species, n: u32) -> SplitMix64 {
    let day = (day as u64).wrapping_mul(0x9E37_79B9);
    let which = (u64::from(n) << 40) ^ ((species as u64) << 56);
    SplitMix64::new(seed ^ NOTES_SALT ^ day ^ which)
}

/// The stay number that decides what a quiet day brings.
const QUIET: u32 = 0xFFFF;

/// The tile `dx`, `dy` from `tile`, if the world goes that far.
fn off(world: &World, tile: u32, dx: i32, dy: i32) -> Option<usize> {
    let (x, y) = world.xy(tile as usize);
    let (x, y) = (x.checked_add_signed(dx)?, y.checked_add_signed(dy)?);
    (x < world.width() && y < world.height()).then(|| world.idx(x, y))
}

/// An animal of this kind of land could be on `tile`, in plain sight.
fn suits(world: &World, land: Habitat, tile: u32) -> bool {
    let i = tile as usize;
    if !world.is_known(i) {
        return false;
    }
    let here = world.terrain_at(i);
    let bare = |dx, dy| off(world, tile, dx, dy).is_none_or(|t| world.object_at(t).is_none());
    // A sapling is no place for a bird.
    let tree = |t: usize| {
        world.object_at(t) == Some(Object::Tree) && world.growth_at(t) != Some(Growth::Sapling)
    };
    let wet = |t: usize| world.terrain_at(t).is_water();
    match land {
        Habitat::Grass => here == Terrain::Grass && finds::in_sight(world, i),
        Habitat::Sky => here != Terrain::Sand && finds::in_sight(world, i),
        // Up by the light, where little hides it.
        Habitat::Lamp => finds::open(world, i),
        Habitat::Sand => here == Terrain::Sand && finds::in_sight(world, i),
        Habitat::Shore => {
            let land = |t: usize| !wet(t);
            wet(i)
                && !world.bridge_at(i)
                && !world.decor_at(i)
                && world.neighbors4(i).any(land)
                && bare(0, 1)
                && bare(0, 2)
        }
        Habitat::Water => {
            let clear = |t: usize| wet(t) && !world.bridge_at(t) && !world.decor_at(t);
            clear(i) && world.neighbors4(i).all(clear)
        }
        Habitat::Edge => {
            let by = |dx, dy| off(world, tile, dx, dy).is_some_and(tree);
            let close = (-2..=0).any(|dy| (-2..=2).any(|dx| by(dx, dy)));
            matches!(here, Terrain::Grass | Terrain::Forest) && close && finds::in_sight(world, i)
        }
        Habitat::Tree => {
            // Neither its trunk nor its crown behind another tree.
            let open = [(0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (-1, 1)];
            tree(i) && open.into_iter().all(|(dx, dy)| bare(dx, dy))
        }
    }
}

/// Where somebody could stand to draw what is on `tile`, best first: two
/// tiles to its left or right, else close by, never right behind it.
fn places(land: Habitat) -> Vec<(i32, i32)> {
    if land == Habitat::Sky {
        return vec![(0, 0)];
    }
    let mut all: Vec<(i32, i32)> = (-1..=3)
        .flat_map(|dy| (-3..=3).map(move |dx| (dx, dy)))
        .filter(|&(dx, dy)| dx != 0 || dy > 0)
        .collect();
    let worse = |&(dx, dy): &(i32, i32)| {
        let beside = if dx == 0 { 5 } else { (dx.abs() - 2).abs() * 2 };
        (dy.abs() * 3 + beside, dy, dx)
    };
    all.sort_by_key(worse);
    all
}

/// The best place to draw what is on `tile` that is free and that somebody at
/// `from` can walk to.
pub(crate) fn place_to_draw(
    world: &World,
    pf: &mut Pathfinder,
    land: Habitat,
    tile: u32,
    from: u32,
    free: impl Fn(u32) -> bool,
) -> Option<u32> {
    places(land).into_iter().find_map(|(dx, dy)| {
        let t = off(world, tile, dx, dy)? as u32;
        let open = world.is_known(t as usize) && passable(world, t) && free(t);
        (open && pf.gets_to(world, from, t)).then_some(t)
    })
}

/// Right beside one of the town's lamps, before it if there is room, where
/// somebody could draw it.
fn by_a_lamp(s: &mut SimState, rng: &mut SplitMix64, cfg: &SimConfig) -> Option<u32> {
    let key = |p: &crate::overseer::Placed| cfg.catalog.thing(p.item).map(|t| &t.key);
    let all = s.overseer.placed.iter();
    let lamps = all.filter(|p| key(p) == Some(&cfg.notes.lamp) && cfg.catalog.missing(p) == 0);
    let mut fit: Vec<u32> = lamps
        .flat_map(|p| s.placed_tiles(p, cfg))
        .filter_map(|t| {
            let sides = [(0, 1), (1, 0), (-1, 0), (0, -1)].into_iter();
            let mut sides = sides.filter_map(|(dx, dy)| off(&s.world, t, dx, dy));
            sides.find(|&n| suits(&s.world, Habitat::Lamp, n as u32))
        })
        .map(|t| t as u32)
        .collect();
    let (w, camp) = (&s.world, s.camp.tile);
    let pf = s.rt.pf.as_mut()?;
    for _ in 0..TRIES.min(fit.len() as u32) {
        let t = fit.swap_remove(rng.below(fit.len() as u32) as usize);
        if place_to_draw(w, pf, Habitat::Lamp, t, camp, |_| true).is_some() {
            return Some(t);
        }
    }
    None
}

/// Somewhere for an animal of this land to be, as near the fire as there is.
fn somewhere(s: &mut SimState, land: Habitat, rng: &mut SplitMix64) -> Option<u32> {
    let pf = s.rt.pf.as_mut()?;
    let (w, camp) = (&s.world, s.camp.tile);
    let (cx, cy) = w.xy(camp as usize);
    let alone = |t: u32| {
        let mut others = s.notes.about.iter();
        others.all(|o| chebyshev(w.width(), o.tile, t) >= APART)
    };
    let mut nearer = SHY - 1;
    for reach in REACH {
        let mut fit = Vec::new();
        for y in cy.saturating_sub(reach)..=(cy + reach).min(w.height() - 1) {
            for x in cx.saturating_sub(reach)..=(cx + reach).min(w.width() - 1) {
                let t = w.idx(x, y) as u32;
                let far = x.abs_diff(cx).max(y.abs_diff(cy));
                if far > nearer && suits(w, land, t) && alone(t) {
                    fit.push(t);
                }
            }
        }
        for _ in 0..TRIES.min(fit.len() as u32) {
            let t = fit.swap_remove(rng.below(fit.len() as u32) as usize);
            if place_to_draw(w, pf, land, t, camp, |_| true).is_some() {
                return Some(t);
            }
        }
        nearer = reach;
    }
    None
}

/// One tick: a finished picture goes into the book, and on slow ticks animals
/// come and go.
pub(crate) fn step(s: &mut SimState, cal: &Calendar, cfg: &SimConfig) {
    if let Some(a) = s.notes.artist {
        let at_it = |v: &crate::villager::Villager| v.task.action == Action::Sketch;
        if a.done {
            s.note_down(a.villager, a.species, cal.day);
        }
        if a.done || !s.villager(a.villager).is_some_and(at_it) {
            s.notes.artist = None;
        }
    }
    let pace = u64::from(cfg.time.pace.max(1));
    if !s.tick.is_multiple_of(pace) {
        return;
    }
    let drawn = s.notes.artist.map(|a| a.species);
    let (world, tick) = (&s.world, s.tick);
    s.notes.about.retain(|x| {
        let stays = tick < x.until || drawn == Some(x.species);
        stays && suits(world, cfg.notes.def(x.species).land, x.tile)
    });
    let before = s.clock.calendar(s.tick - pace, &cfg.time).minute_of_day;
    if before == cal.minute_of_day {
        return;
    }
    let shower = cfg.notes.showers.on(s.seed, cal);
    for d in &cfg.notes.species {
        let Some(hours) = d.comes(cal.season, shower) else {
            continue;
        };
        let Some((n, left)) = d.stay(hours, cal.minute_of_day) else {
            continue;
        };
        let new = d.stay(hours, before).map(|b| b.0) != Some(n);
        if !new || s.notes.sight(d.species).is_some() {
            continue;
        }
        let mut rng = stream(s.seed, cal.day, d.species, n);
        let asked = s.notes.wanted == Some(d.species);
        let pct = if asked {
            d.pct.max(cfg.notes.asked_pct)
        } else {
            d.pct
        };
        if rng.below(100) >= pct {
            continue;
        }
        let tile = match d.land {
            Habitat::Lamp => {
                by_a_lamp(s, &mut rng, cfg).or_else(|| somewhere(s, Habitat::Grass, &mut rng))
            }
            land => somewhere(s, land, &mut rng),
        };
        if let Some(tile) = tile {
            let stay = u64::from(left) * cfg.time.ticks_per_hour() / 60;
            s.notes.about.push(Sight {
                species: d.species,
                tile,
                since: s.tick,
                until: s.tick + stay,
            });
        }
    }
}

/// A quiet day: nothing is left about, and somebody drew what they were asked
/// to, or something they came across.
pub(crate) fn quiet_day(s: &mut SimState, cfg: &SimConfig) {
    s.notes.about.clear();
    s.notes.artist = None;
    if !s.has_book(cfg) {
        return;
    }
    let cal = s.calendar(cfg);
    let mut rng = stream(s.seed, cal.day, SPECIES[0], QUIET);
    let grown = |v: &&crate::villager::Villager| !v.is_child(s.tick, cfg);
    let grown: Vec<u32> = s.villagers.iter().filter(grown).map(|v| v.id).collect();
    if grown.is_empty() || rng.below(100) >= cfg.notes.quiet_pct {
        return;
    }
    let shower = cfg.notes.showers.on(s.seed, &cal);
    let comes = |x: Species| cfg.notes.def(x).comes(cal.season, shower).is_some();
    let asked = s.notes.wanted.filter(|&x| comes(x));
    let what = match asked {
        Some(x) => (rng.below(100) < cfg.notes.def(x).pct.max(cfg.notes.asked_pct)).then_some(x),
        None if s.notes.rested(cal.day, &cfg.notes) => {
            let new = |&x: &Species| comes(x) && s.notes.entry(x).is_none();
            let mut all: Vec<Species> = SPECIES.into_iter().filter(new).collect();
            all.retain(|&x| rng.below(100) < cfg.notes.def(x).pct);
            let n = all.len() as u32;
            (n > 0).then(|| all[rng.below(n) as usize])
        }
        None => None,
    };
    if let Some(what) = what {
        let who = grown[rng.below(grown.len() as u32) as usize];
        s.note_down(who, what, cal.day);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stay_is_counted_from_its_first_hour_and_past_midnight() {
        let cfg = SimConfig::embedded().unwrap();
        let owl = cfg.notes.def(Species::Owl);
        let (from, to) = owl.hours;
        let stay = |m| owl.stay(owl.hours, m);
        assert_eq!(stay(from - 1), None);
        assert_eq!(stay(from), Some((0, owl.stays)));
        assert_eq!(stay(from + owl.stays), Some((1, owl.stays)));
        assert_eq!(stay(to - 1440 - 1).map(|s| s.1), Some(1));
        assert_eq!(stay(to - 1440), None);
    }

    #[test]
    fn whoever_draws_stands_beside_it_if_they_can() {
        assert_eq!(places(Habitat::Edge)[..2], [(-2, 0), (2, 0)]);
        assert!(!places(Habitat::Tree).contains(&(0, 0)));
        assert_eq!(places(Habitat::Sky), [(0, 0)]);
    }
}
