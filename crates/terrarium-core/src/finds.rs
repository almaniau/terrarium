//! What the player earns by hand: the day's finds, its treasure, and
//! planted Sprigs.
//!
//! Each game day a few small things turn up on land the villagers know, and
//! one treasure lies buried near the camp. Picking one up pays at once.
//! Where they lie comes from the world's seed and the day alone, on a random
//! stream of its own, so looking for them never changes village life.
//! Amounts live in `data/finds.ron`.

use serde::{Deserialize, Serialize};

use crate::config::SimConfig;
use crate::overseer::Source;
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

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct TreasureConfig {
    pub within: u32,
    /// What each dig pays, first to last.
    pub digs: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct PlantingConfig {
    pub cost: u32,
    pub gives: u32,
    /// Game days until it is ripe.
    pub days: u32,
}

/// Tunables from `data/finds.ron`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct FindsConfig {
    pub near: Spots,
    pub shore: Spots,
    pub far: u32,
    pub common: u32,
    pub nice: u32,
    pub rare: u32,
    pub nice_pct: u32,
    pub rare_pct: u32,
    pub favorite_pays: u32,
    pub favorite_count: u32,
    pub treasure: TreasureConfig,
    pub planting: PlantingConfig,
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
        if self.near.count < self.favorite_count {
            return Err("favorite_count must be <= near.count".into());
        }
        if self.near.within == 0 || self.shore.within == 0 || self.treasure.within == 0 {
            return Err("every distance must be > 0".into());
        }
        if self.treasure.digs.is_empty() || self.treasure.digs.len() > 100 {
            return Err("a treasure takes 1 to 100 digs".into());
        }
        if self.planting.gives <= self.planting.cost || self.planting.days == 0 {
            return Err("planting must give more than it costs, after a day or more".into());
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

/// The day's buried treasure. Dug out, it is an open hole to plant in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Treasure {
    pub tile: u32,
    /// Digs so far.
    pub dug: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Planting {
    pub tile: u32,
    /// The game day it was planted.
    pub day: i64,
}

/// What there is to find (its own block in saves from v12).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finds {
    /// The game day these turned up. None until the world first moves.
    day: Option<i64>,
    favorite: Option<FindKind>,
    items: Vec<Find>,
    treasure: Option<Treasure>,
    plantings: Vec<Planting>,
}

impl Finds {
    /// Still lying about today.
    pub fn items(&self) -> &[Find] {
        &self.items
    }

    /// The kind that pays more today.
    pub fn favorite(&self) -> Option<FindKind> {
        self.favorite
    }

    pub fn treasure(&self) -> Option<Treasure> {
        self.treasure
    }

    pub fn plantings(&self) -> &[Planting] {
        &self.plantings
    }

    /// The treasure or a planting is in the ground here.
    pub fn dug_at(&self, tile: u32) -> bool {
        self.treasure.is_some_and(|t| t.tile == tile)
            || self.plantings.iter().any(|p| p.tile == tile)
    }

    fn taken(&self, tile: u32) -> bool {
        self.items.iter().any(|f| f.tile == tile)
            || self.treasure.is_some_and(|t| t.tile == tile)
            || self.plantings.iter().any(|p| p.tile == tile)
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

/// Land the villagers know with nothing standing on it.
fn open(world: &World, tile: usize) -> bool {
    world.is_known(tile)
        && land_at(world, tile).is_some()
        && world.object_at(tile).is_none()
        && !world.decor_at(tile)
}

/// Open land in plain sight: no tree or roof beside it, or just south of it,
/// stands in front.
fn in_sight(world: &World, tile: usize) -> bool {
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
/// many tiles of the camp (anywhere for None).
fn somewhere(
    s: &SimState,
    rng: &mut SplitMix64,
    land: Option<Land>,
    within: Option<u32>,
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
        (fits && in_sight(w, t) && !s.finds.taken(t as u32)).then_some(t as u32)
    })
}

/// A free tile on the shore nearest the camp.
fn on_shore(s: &SimState, rng: &mut SplitMix64, within: u32) -> Option<u32> {
    let w = &s.world;
    let (cx, cy) = w.xy(s.camp.tile as usize);
    let mut sand: Vec<(u32, u32)> = Vec::new();
    for y in cy.saturating_sub(within)..=(cy + within).min(w.height() - 1) {
        for x in cx.saturating_sub(within)..=(cx + within).min(w.width() - 1) {
            let t = w.idx(x, y);
            if land_at(w, t) == Some(Land::Beach) && in_sight(w, t) && !s.finds.taken(t as u32) {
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

fn stream(seed: u64, day: i64) -> SplitMix64 {
    SplitMix64::new(seed ^ FINDS_SALT ^ (day as u64).wrapping_mul(0x9E37_79B9))
}

/// One tick: new things when the game day has turned, and anything that got
/// covered (built on, farmed, flooded, or grown over) moves to a free spot.
pub(crate) fn step(s: &mut SimState, day: i64, cfg: &SimConfig) {
    if s.finds.day.is_none_or(|d| day > d) {
        new_day(s, day, &cfg.finds);
    }
    uncover(s, &cfg.finds);
}

/// Put a find on `tile`, of a kind that belongs there. False without a tile.
fn place(s: &mut SimState, tile: Option<u32>, worth: Worth, cfg: &FindsConfig) -> bool {
    let Some((tile, land)) = tile.and_then(|t| Some((t, land_at(&s.world, t as usize)?))) else {
        return false;
    };
    let kind = cfg.kind_of(land, worth);
    s.finds.items.push(Find { tile, kind });
    true
}

fn new_day(s: &mut SimState, day: i64, cfg: &FindsConfig) {
    let rng = &mut stream(s.seed, day);
    s.finds = Finds {
        day: Some(day),
        plantings: std::mem::take(&mut s.finds.plantings),
        ..Finds::default()
    };
    let near = Some(cfg.near.within);

    // The favorite is a common kind from a land near the camp.
    let first = rng.below(INLAND.len() as u32) as usize;
    let favorite = (0..INLAND.len())
        .map(|i| INLAND[(first + i) % INLAND.len()])
        .find(|&land| somewhere(s, rng, Some(land), near).is_some());
    s.finds.favorite = favorite.map(|land| cfg.kind_of(land, Worth::Common));

    let mut left = cfg.near.count;
    if favorite.is_some() {
        for _ in 0..cfg.favorite_count {
            let tile = somewhere(s, rng, favorite, near);
            left -= u32::from(place(s, tile, Worth::Common, cfg));
        }
    }
    for _ in 0..cfg.shore.count {
        let tile = on_shore(s, rng, cfg.shore.within);
        let worth = roll_worth(rng, cfg);
        left += u32::from(!place(s, tile, worth, cfg));
    }
    let near = std::iter::repeat_n(near, left as usize);
    let far = std::iter::repeat_n(None, cfg.far as usize);
    for within in near.chain(far) {
        let land = INLAND[rng.below(INLAND.len() as u32) as usize];
        let tile =
            somewhere(s, rng, Some(land), within).or_else(|| somewhere(s, rng, None, within));
        let worth = roll_worth(rng, cfg);
        place(s, tile, worth, cfg);
    }
    s.finds.treasure =
        somewhere(s, rng, None, Some(cfg.treasure.within)).map(|tile| Treasure { tile, dug: 0 });
}

/// Where something on `tile` goes if the tile got covered: free land of the
/// same kind (any inland for None), near the camp if there is some.
fn moved(s: &SimState, tile: u32, land: Option<Land>, within: u32) -> Option<u32> {
    if open(&s.world, tile as usize) {
        return None;
    }
    let mut rng = stream(s.seed ^ u64::from(tile), s.finds.day.unwrap_or(0));
    somewhere(s, &mut rng, land, Some(within)).or_else(|| somewhere(s, &mut rng, land, None))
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
    for i in 0..s.finds.plantings.len() {
        if let Some(to) = moved(s, s.finds.plantings[i].tile, None, cfg.treasure.within) {
            s.finds.plantings[i].tile = to;
        }
    }
}

/// Each of these is an input from the player, like a command, and pays at
/// once.
impl SimState {
    /// What picking up a `kind` pays today.
    pub fn find_pays(&self, kind: FindKind, cfg: &SimConfig) -> u32 {
        let c = &cfg.finds;
        let worth = match c.def(kind).worth {
            Worth::Common => c.common,
            Worth::Nice => c.nice,
            Worth::Rare => c.rare,
        };
        if self.finds.favorite == Some(kind) {
            worth * c.favorite_pays
        } else {
            worth
        }
    }

    /// Pick up what lies on `tile`. Returns what it was and what it paid.
    pub fn pick_find(&mut self, tile: u32, cfg: &SimConfig) -> Option<(FindKind, u32)> {
        let i = self.finds.items.iter().position(|f| f.tile == tile)?;
        let Find { kind, .. } = self.finds.items.remove(i);
        let sprigs = self.find_pays(kind, cfg);
        self.overseer
            .pay(Source::Finds, sprigs, sprigs, &cfg.economy);
        Some((kind, sprigs))
    }

    /// Dig once at the day's treasure. Returns what the dig paid, or None
    /// when there is nothing left to dig for.
    pub fn dig(&mut self, cfg: &SimConfig) -> Option<u32> {
        let t = self.finds.treasure.as_mut()?;
        let sprigs = *cfg.finds.treasure.digs.get(usize::from(t.dug))?;
        t.dug += 1;
        self.overseer
            .pay(Source::Finds, sprigs, sprigs, &cfg.economy);
        Some(sprigs)
    }

    /// The treasure is dug out, and its hole is open for planting.
    pub fn hole_open(&self, cfg: &SimConfig) -> bool {
        self.finds
            .treasure
            .is_some_and(|t| usize::from(t.dug) >= cfg.finds.treasure.digs.len())
    }

    /// Plant Sprigs in the open hole. Returns false, changing nothing,
    /// without a hole or without the Sprigs.
    pub fn plant(&mut self, cfg: &SimConfig) -> bool {
        let Some(t) = self.finds.treasure.filter(|_| self.hole_open(cfg)) else {
            return false;
        };
        if !self.overseer.spend(cfg.finds.planting.cost) {
            return false;
        }
        self.finds.treasure = None;
        self.finds.plantings.push(Planting {
            tile: t.tile,
            day: self.calendar(cfg).day,
        });
        true
    }

    /// Game days until `p` is ripe (0: now).
    pub fn days_to_ripe(&self, p: &Planting, cfg: &SimConfig) -> u32 {
        let grown = (self.calendar(cfg).day - p.day).max(0);
        u32::try_from(i64::from(cfg.finds.planting.days) - grown).unwrap_or(0)
    }

    /// Gather the ripe planting on `tile`. Returns the Sprigs it gave; the
    /// ledger counts what that is over the Sprigs planted.
    pub fn gather(&mut self, tile: u32, cfg: &SimConfig) -> Option<u32> {
        let i = self.finds.plantings.iter().position(|p| p.tile == tile)?;
        if self.days_to_ripe(&self.finds.plantings[i], cfg) > 0 {
            return None;
        }
        self.finds.plantings.remove(i);
        let p = cfg.finds.planting;
        self.overseer
            .pay(Source::Plantings, p.gives, p.gives - p.cost, &cfg.economy);
        Some(p.gives)
    }
}
