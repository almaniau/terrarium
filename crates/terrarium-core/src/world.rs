//! Tile grid stored as struct-of-arrays, chunked for rendering invalidation.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::hash::Fnv64;
use crate::land::Growth;
use crate::overseer::LandBefore;
use crate::passage::{self, Object, Passage};
use crate::terrain::{Resource, Terrain};

/// Tiles per chunk side.
pub const CHUNK_SIZE: u32 = 32;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World {
    width: u32,
    height: u32,
    /// 0..=255, quantized at generation time so the sim never touches floats.
    elevation: Vec<u8>,
    moisture: Vec<u8>,
    terrain: Vec<Terrain>,
    resource: Vec<Resource>,
    /// Units left of `resource` on each tile.
    amount: Vec<u8>,
    /// Chops left on each forest tile; 0 elsewhere.
    wood: Vec<u8>,
    /// Bumped whenever a chunk's visuals change. Render-side invalidation
    /// only: not saved and not part of the world hash.
    #[serde(skip)]
    chunk_rev: Vec<u32>,
    /// Per chunk: count of tiles currently offering each `ResKind`. Derived
    /// (rebuilt in `validate`), so not saved or hashed. Lets resource
    /// searches skip empty chunks.
    #[serde(skip)]
    avail: Vec<[u16; 3]>,
    /// Levels, ramps, and bridges (`passage`). Derived, so not saved or
    /// hashed.
    #[serde(skip)]
    pub(crate) passage: Passage,
    /// Tiles a building, building site, or the campfire stands on. Set by
    /// the sim from its buildings; not saved or hashed.
    #[serde(skip)]
    structure: Vec<bool>,
    /// What the player put on each tile: nothing, something that lies flat,
    /// or something that stands. Set by the sim from what is placed; not
    /// saved or hashed.
    #[serde(skip)]
    decor: Vec<Decor>,
    /// Tiles something placed is on, or that were planted or dug out on
    /// request.
    #[serde(skip)]
    decorated: u32,
    /// Bumped whenever a tile opens or closes to walking, so cached paths
    /// are dropped. Not saved or hashed.
    #[serde(skip)]
    passage_rev: u64,
    /// Per kind, bumped whenever a tile begins to offer it. Not saved or
    /// hashed.
    #[serde(skip)]
    offered_rev: [u64; 3],
    /// Bumped when land becomes known, for the fog.
    #[serde(skip)]
    known_rev: u32,
    /// The land or water changed since `passage` was computed.
    #[serde(skip)]
    passage_dirty: bool,
    /// Tiles that became forest, or stopped being it, since the last
    /// `refresh_passage`.
    #[serde(skip)]
    woods_changed: Vec<u32>,
    /// Where the home island's top-left tile sits. Tile hashes use
    /// coordinates relative to it, so the home island looks the same inside
    /// a larger world. Saved beside the sim from v10.
    #[serde(skip)]
    origin: (u32, u32),
    /// Per tile: land the villagers know. Empty means all of it. Saved
    /// beside the sim from v10.
    #[serde(skip)]
    known: Vec<bool>,
    /// Trees planted on request, and how far along they are. Saved with the
    /// land's own block (v22).
    #[serde(skip)]
    planted: Vec<Option<Growth>>,
    /// Ground dug out on request: a dry pit while the tile is still land,
    /// water once it has filled. Saved with the land's own block.
    #[serde(skip)]
    dug: Vec<bool>,
    /// The level some ground was brought to on request, whatever its
    /// elevation. Saved beside the land's own block (v24).
    #[serde(skip)]
    leveled: BTreeMap<u32, u8>,
    /// Every tile a bridge covers, or will once it is paid for. Set by the sim
    /// from what is placed; not saved or hashed.
    #[serde(skip)]
    decks: BTreeMap<u32, Deck>,
    /// Every flight of stairs the player placed, by its top. As with `decks`.
    #[serde(skip)]
    flights: BTreeMap<u32, Flight>,
    /// On the home island no ledge has a ramp by itself: the player builds
    /// stairs. Saved beside the sim from v26.
    #[serde(skip)]
    ways_built: bool,
}

/// A tile of a bridge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Deck {
    /// `passage::BRIDGE_EW` or `BRIDGE_NS`: which way it runs.
    pub way: u8,
    /// The level of its banks.
    pub level: u8,
    /// It is paid for, and can be walked over.
    pub open: bool,
}

/// A flight of stairs, and the tiles it joins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Flight {
    pub top: u32,
    pub foot: u32,
    /// It is paid for, and can be climbed.
    pub open: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Decor {
    #[default]
    None,
    Flat,
    Stands,
}

/// What a search for the nearest thing asks about.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Look {
    /// Whether to look over a chunk at all.
    Chunk(u32),
    Tile(u32),
}

/// Gatherable things a villager searches for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResKind {
    /// Ripe berries or crops.
    Food = 0,
    Wood = 1,
    Stone = 2,
}

#[derive(Debug, thiserror::Error)]
#[error("invalid world data: {0}")]
pub struct WorldError(pub String);

/// The per-tile layers, in the order `World::new` takes them.
pub struct Layers {
    pub elevation: Vec<u8>,
    pub moisture: Vec<u8>,
    pub terrain: Vec<Terrain>,
    pub resource: Vec<Resource>,
    pub amount: Vec<u8>,
    pub wood: Vec<u8>,
}

impl World {
    pub fn new(width: u32, height: u32, l: Layers) -> Result<Self, WorldError> {
        Self::assemble(width, height, l, (0, 0), Vec::new(), Vec::new())
    }

    /// A world whose home island's top-left tile is at `origin`, with the
    /// cuts through the woods it keeps (`clear`, one per tile, or empty to
    /// find them afresh) and the land the villagers know (`known`, one per
    /// tile, or empty for all of it).
    pub(crate) fn assemble(
        width: u32,
        height: u32,
        l: Layers,
        origin: (u32, u32),
        clear: Vec<bool>,
        known: Vec<bool>,
    ) -> Result<Self, WorldError> {
        let mut w = Self {
            width,
            height,
            elevation: l.elevation,
            moisture: l.moisture,
            terrain: l.terrain,
            resource: l.resource,
            amount: l.amount,
            wood: l.wood,
            chunk_rev: Vec::new(),
            avail: Vec::new(),
            passage: Passage::default(),
            structure: Vec::new(),
            decor: Vec::new(),
            decorated: 0,
            passage_rev: 0,
            offered_rev: [0; 3],
            known_rev: 0,
            passage_dirty: false,
            woods_changed: Vec::new(),
            origin,
            known,
            planted: Vec::new(),
            dug: Vec::new(),
            leveled: Default::default(),
            decks: Default::default(),
            flights: Default::default(),
            ways_built: false,
        };
        w.passage.clear = clear;
        w.validate()?;
        Ok(w)
    }

    /// Check invariants and rebuild derived state. Call after deserializing.
    pub fn validate(&mut self) -> Result<(), WorldError> {
        if self.width == 0 || self.height == 0 {
            return Err(WorldError("zero dimension".into()));
        }
        if !self.width.is_multiple_of(CHUNK_SIZE) || !self.height.is_multiple_of(CHUNK_SIZE) {
            return Err(WorldError(format!(
                "{}x{} is not a multiple of chunk size {CHUNK_SIZE}",
                self.width, self.height
            )));
        }
        let n = (self.width as usize) * (self.height as usize);
        let lens = [
            self.elevation.len(),
            self.moisture.len(),
            self.terrain.len(),
            self.resource.len(),
            self.amount.len(),
            self.wood.len(),
        ];
        if lens.iter().any(|&l| l != n) {
            return Err(WorldError(format!("layer lengths {lens:?}, expected {n}")));
        }
        if !self.known.is_empty() && self.known.len() != n {
            return Err(WorldError(format!(
                "{} known tiles, expected {n}",
                self.known.len()
            )));
        }
        self.planted.resize(n, None);
        self.dug.resize(n, false);
        self.structure = vec![false; n];
        self.decor = vec![Decor::None; n];
        let dug = self.dug.iter().filter(|&&d| d).count();
        self.decorated = (self.planted.iter().flatten().count() + dug + self.leveled.len()) as u32;
        self.passage = passage::compute(self);
        self.passage_dirty = false;
        self.woods_changed.clear();
        self.passage_rev = self.passage_rev.wrapping_add(1);
        self.chunk_rev = vec![0; (self.chunks_x() * self.chunks_y()) as usize];
        self.avail = vec![[0; 3]; self.chunk_rev.len()];
        for rev in &mut self.offered_rev {
            *rev = rev.wrapping_add(1);
        }
        for i in 0..n {
            let f = self.flags(i);
            let c = self.chunk_of(i);
            for (k, count) in self.avail[c].iter_mut().enumerate() {
                if f & (1 << k) != 0 {
                    *count += 1;
                }
            }
        }
        Ok(())
    }

    /// Bit k set if the tile currently offers `ResKind` k.
    fn flags(&self, i: usize) -> u8 {
        // Nobody looks for work on land nobody has seen.
        if !self.is_known(i) {
            return 0;
        }
        let r = self.resource[i];
        let a = self.amount[i] > 0;
        u8::from(matches!(r, Resource::Berries | Resource::Crop) && a)
            // Nor for wood in a tree somebody asked for.
            | u8::from(self.tree_at(i) && self.growth_at(i).is_none()) << 1
            | u8::from(r == Resource::Stone && a) << 2
    }

    fn chunk_of(&self, i: usize) -> usize {
        let (x, y) = self.xy(i);
        ((y / CHUNK_SIZE) * self.chunks_x() + x / CHUNK_SIZE) as usize
    }

    /// Apply `f` to tile `i`, keeping availability counts in sync.
    fn edit(&mut self, i: usize, f: impl FnOnce(&mut Self)) {
        let before = self.flags(i);
        let blocked = (self.object_at(i).is_some(), self.clearable_at(i));
        let land = self.terrain[i];
        f(self);
        if self.terrain[i] != Terrain::Forest
            && self.planted.get_mut(i).is_some_and(|p| p.take().is_some())
        {
            self.decorated -= 1;
        }
        let after = self.flags(i);
        if (self.object_at(i).is_some(), self.clearable_at(i)) != blocked {
            self.passage_rev = self.passage_rev.wrapping_add(1);
        }
        if (land.is_water() != self.terrain[i].is_water())
            || ((land == Terrain::River) != (self.terrain[i] == Terrain::River))
        {
            // Regions, ramps, bridges, and cuts through the woods follow
            // the water: rebuilt by `refresh_passage` once the edit is
            // done.
            self.passage_dirty = true;
            self.passage_rev = self.passage_rev.wrapping_add(1);
        } else if (land == Terrain::Forest) != (self.terrain[i] == Terrain::Forest) {
            // The cuts follow the forest's edge too.
            self.woods_changed.push(i as u32);
        }
        if before != after {
            let c = self.chunk_of(i);
            for (k, count) in self.avail[c].iter_mut().enumerate() {
                let (b, a) = (before & (1 << k) != 0, after & (1 << k) != 0);
                if b && !a {
                    *count -= 1;
                } else if a && !b {
                    *count += 1;
                    self.offered_rev[k] = self.offered_rev[k].wrapping_add(1);
                }
            }
        }
    }

    /// Changes whenever a tile begins to offer `kind`.
    pub(crate) fn offered_rev(&self, kind: ResKind) -> u64 {
        self.offered_rev[kind as usize]
    }

    /// Whether any tile of chunk `chunk` offers `kind` and passes `pred`.
    pub(crate) fn chunk_offers(
        &self,
        chunk: u32,
        kind: ResKind,
        mut pred: impl FnMut(u32) -> bool,
    ) -> bool {
        let (cx, cy) = (chunk % self.chunks_x(), chunk / self.chunks_x());
        let (x0, y0) = (cx * CHUNK_SIZE, cy * CHUNK_SIZE);
        (y0..y0 + CHUNK_SIZE)
            .flat_map(|y| (x0..x0 + CHUNK_SIZE).map(move |x| (x, y)))
            .map(|(x, y)| self.idx(x, y))
            .any(|i| self.offers(i, kind) && pred(i as u32))
    }

    pub fn offers(&self, i: usize, kind: ResKind) -> bool {
        self.flags(i) & (1 << kind as u8) != 0
    }

    /// Nearest tile (Chebyshev distance, ties by lowest index) within
    /// `radius` of `from` that offers `kind` and passes `pred`. Visits chunks
    /// nearest-first and skips chunks with nothing available.
    pub fn nearest_offering(
        &self,
        kind: ResKind,
        from: u32,
        radius: u32,
        mut pred: impl FnMut(u32) -> bool,
    ) -> Option<u32> {
        self.nearest_offering_in(kind, from, radius, |look| match look {
            Look::Chunk(_) => true,
            Look::Tile(t) => pred(t),
        })
    }

    /// `nearest_offering`, where `pred` can pass over whole chunks.
    pub(crate) fn nearest_offering_in(
        &self,
        kind: ResKind,
        from: u32,
        radius: u32,
        mut pred: impl FnMut(Look) -> bool,
    ) -> Option<u32> {
        let (fx, fy) = self.xy(from as usize);
        let cs = CHUNK_SIZE;
        let gap = |lo: u32, v: u32| {
            if v < lo {
                lo - v
            } else if v >= lo + cs {
                v - (lo + cs - 1)
            } else {
                0
            }
        };
        let mut chunks: Vec<(u32, u32, u32)> = Vec::new();
        let last = |v: u32, count: u32| (v.saturating_add(radius) / cs).min(count - 1);
        for cy in fy.saturating_sub(radius) / cs..=last(fy, self.chunks_y()) {
            for cx in fx.saturating_sub(radius) / cs..=last(fx, self.chunks_x()) {
                let d = gap(cx * cs, fx).max(gap(cy * cs, fy));
                if d <= radius
                    && self.avail[(cy * self.chunks_x() + cx) as usize][kind as usize] > 0
                {
                    chunks.push((d, cy, cx));
                }
            }
        }
        chunks.sort_unstable();
        let mut best: Option<(u32, u32)> = None;
        for (d, cy, cx) in chunks {
            if best.is_some_and(|(bd, _)| d > bd) {
                break;
            }
            if !pred(Look::Chunk(cy * self.chunks_x() + cx)) {
                continue;
            }
            for y in cy * cs..(cy + 1) * cs {
                for x in cx * cs..(cx + 1) * cs {
                    let dist = x.abs_diff(fx).max(y.abs_diff(fy));
                    if dist > radius {
                        continue;
                    }
                    let t = y * self.width + x;
                    let cand = (dist, t);
                    if best.is_none_or(|b| cand < b)
                        && self.offers(t as usize, kind)
                        && pred(Look::Tile(t))
                    {
                        best = Some(cand);
                    }
                }
            }
        }
        best.map(|(_, t)| t)
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn len(&self) -> usize {
        self.terrain.len()
    }

    pub fn is_empty(&self) -> bool {
        self.terrain.is_empty()
    }

    pub fn chunks_x(&self) -> u32 {
        self.width / CHUNK_SIZE
    }

    pub fn chunks_y(&self) -> u32 {
        self.height / CHUNK_SIZE
    }

    #[inline]
    pub fn idx(&self, x: u32, y: u32) -> usize {
        debug_assert!(x < self.width && y < self.height);
        (y as usize) * (self.width as usize) + x as usize
    }

    #[inline]
    pub fn xy(&self, idx: usize) -> (u32, u32) {
        let w = self.width as usize;
        ((idx % w) as u32, (idx / w) as u32)
    }

    /// Where the home island's top-left tile sits, in tiles.
    pub fn origin(&self) -> (u32, u32) {
        self.origin
    }

    /// A tile's position relative to the home island's top-left tile. Tile
    /// hashes and drawn patterns use it, so the home island looks the same
    /// wherever it sits.
    pub fn map_xy(&self, idx: usize) -> (i32, i32) {
        let (x, y) = self.xy(idx);
        (
            x as i32 - self.origin.0 as i32,
            y as i32 - self.origin.1 as i32,
        )
    }

    /// Land the villagers know (all of it in a world without fog).
    pub fn is_known(&self, idx: usize) -> bool {
        self.known.is_empty() || self.known[idx]
    }

    /// Some land may still be unknown (there is fog at all).
    pub fn has_unknown(&self) -> bool {
        !self.known.is_empty()
    }

    /// The unknown tiles within about `sight` tiles of `center`, in order.
    pub(crate) fn unknown_near(&self, center: u32, sight: u32) -> Vec<u32> {
        if self.known.is_empty() {
            return Vec::new();
        }
        let (cx, cy) = self.xy(center as usize);
        let mut out = Vec::new();
        for y in cy.saturating_sub(sight)..=(cy + sight).min(self.height - 1) {
            for x in cx.saturating_sub(sight)..=(cx + sight).min(self.width - 1) {
                let (dx, dy) = (x.abs_diff(cx), y.abs_diff(cy));
                let i = self.idx(x, y);
                // A little over the radius, for a rounder edge.
                if dx * dx + dy * dy <= sight * (sight + 1) && !self.known[i] {
                    out.push(i as u32);
                }
            }
        }
        out
    }

    /// Changes whenever land becomes known.
    pub fn known_revision(&self) -> u32 {
        self.known_rev
    }

    /// These tiles are known from now on: what grows there is offered, and
    /// ways lead over them.
    pub(crate) fn reveal(&mut self, tiles: &[u32]) {
        for &t in tiles {
            let i = t as usize;
            self.edit(i, |w| w.known[i] = true);
        }
        if !tiles.is_empty() {
            self.passage_rev = self.passage_rev.wrapping_add(1);
            self.known_rev = self.known_rev.wrapping_add(1);
        }
    }

    /// Make only the tiles `f` picks known.
    #[cfg(test)]
    pub(crate) fn know_only(&mut self, f: impl Fn(u32) -> bool) {
        self.known = (0..self.len() as u32).map(f).collect();
        self.validate().unwrap();
    }

    pub fn terrain_at(&self, idx: usize) -> Terrain {
        self.terrain[idx]
    }

    pub fn elevation_at(&self, idx: usize) -> u8 {
        self.elevation[idx]
    }

    pub fn moisture_at(&self, idx: usize) -> u8 {
        self.moisture[idx]
    }

    pub fn resource_at(&self, idx: usize) -> Resource {
        self.resource[idx]
    }

    pub fn amount_at(&self, idx: usize) -> u8 {
        self.amount[idx]
    }

    pub fn wood_at(&self, idx: usize) -> u8 {
        self.wood[idx]
    }

    pub fn terrain(&self, x: u32, y: u32) -> Terrain {
        self.terrain[self.idx(x, y)]
    }

    pub fn set_terrain(&mut self, idx: usize, t: Terrain) {
        if self.terrain[idx] != t {
            self.edit(idx, |w| w.terrain[idx] = t);
            self.touch(idx);
        }
    }

    /// Set a tile's elevation. Hillshade reads the north-west neighbor, so
    /// the south-east neighbor's chunk is redrawn too.
    pub fn set_elevation(&mut self, idx: usize, e: u8) {
        if self.elevation[idx] == e {
            return;
        }
        self.elevation[idx] = e;
        self.passage_dirty = true;
        self.passage_rev = self.passage_rev.wrapping_add(1);
        self.touch(idx);
        let (x, y) = self.xy(idx);
        if x + 1 < self.width && y + 1 < self.height {
            self.touch(self.idx(x + 1, y + 1));
        }
    }

    /// Remove any resource from the tile (e.g. it flooded).
    pub fn clear_resource(&mut self, idx: usize) {
        if self.resource[idx] != Resource::None || self.amount[idx] != 0 {
            self.edit(idx, |w| {
                w.resource[idx] = Resource::None;
                w.amount[idx] = 0;
            });
            self.touch(idx);
        }
    }

    /// True if the incremental per-chunk availability counts match a full
    /// recount. For tests and debug checks.
    pub fn availability_consistent(&self) -> bool {
        let mut counts = vec![[0u16; 3]; self.avail.len()];
        for i in 0..self.len() {
            let f = self.flags(i);
            for (k, c) in counts[self.chunk_of(i)].iter_mut().enumerate() {
                if f & (1 << k) != 0 {
                    *c += 1;
                }
            }
        }
        counts == self.avail
    }

    /// Put a tile back as it was.
    pub(crate) fn restore_land(&mut self, was: &LandBefore) {
        let idx = was.tile as usize;
        self.set_elevation(idx, was.elevation);
        self.edit(idx, |w| {
            w.terrain[idx] = was.terrain;
            w.resource[idx] = was.resource;
            w.amount[idx] = was.amount;
            w.wood[idx] = was.wood;
        });
        self.touch(idx);
    }

    /// Turn a tile into forest with `wood` chops available.
    pub fn plant_forest(&mut self, idx: usize, wood: u8) {
        self.edit(idx, |w| w.wood[idx] = wood);
        self.set_terrain(idx, Terrain::Forest);
    }

    /// Take one unit of the tile's resource. Depleted berry bushes and crop
    /// fields stay (and regrow); depleted mineral deposits disappear.
    pub fn take_resource(&mut self, idx: usize) -> Option<Resource> {
        let r = self.resource[idx];
        if r == Resource::None || self.amount[idx] == 0 {
            return None;
        }
        self.edit(idx, |w| {
            w.amount[idx] -= 1;
            if w.amount[idx] == 0 && !matches!(r, Resource::Berries | Resource::Crop) {
                w.resource[idx] = Resource::None;
            }
        });
        if self.amount[idx] == 0 {
            self.touch(idx);
        }
        Some(r)
    }

    /// Add one berry to a bush, up to `max`. Returns true if it grew.
    pub fn regrow_berries(&mut self, idx: usize, max: u8) -> bool {
        if self.resource[idx] != Resource::Berries || self.amount[idx] >= max {
            return false;
        }
        self.edit(idx, |w| w.amount[idx] += 1);
        if self.amount[idx] == 1 {
            self.touch(idx);
        }
        true
    }

    /// Till a tile into an empty crop field.
    pub fn sow(&mut self, idx: usize) {
        self.edit(idx, |w| {
            w.resource[idx] = Resource::Crop;
            w.amount[idx] = 0;
            w.wood[idx] = 0;
        });
        self.set_terrain(idx, Terrain::Farmland);
    }

    /// Grow a crop field by `n`, up to `max`. Returns true if it grew.
    pub fn grow_crop(&mut self, idx: usize, n: u8, max: u8) -> bool {
        if n == 0 || self.resource[idx] != Resource::Crop || self.amount[idx] >= max {
            return false;
        }
        let was_bare = self.amount[idx] == 0;
        self.edit(idx, |w| {
            w.amount[idx] = w.amount[idx].saturating_add(n).min(max)
        });
        if was_bare {
            self.touch(idx);
        }
        true
    }

    /// One chop of a forest tile. The last chop clears it to grass.
    pub fn chop(&mut self, idx: usize) -> bool {
        if self.terrain[idx] != Terrain::Forest || self.wood[idx] == 0 {
            return false;
        }
        self.edit(idx, |w| w.wood[idx] -= 1);
        // The tree shrinks as it is felled: repaint (render only).
        self.touch(idx);
        if self.wood[idx] == 0 {
            self.set_terrain(idx, Terrain::Grass);
        }
        true
    }

    pub(crate) fn touch(&mut self, idx: usize) {
        let c = self.chunk_of(idx);
        self.chunk_rev[c] = self.chunk_rev[c].wrapping_add(1);
    }

    /// Force every chunk to re-bake (e.g. on a season change).
    pub fn touch_all(&mut self) {
        for r in &mut self.chunk_rev {
            *r = r.wrapping_add(1);
        }
    }

    pub fn chunk_revision(&self, cx: u32, cy: u32) -> u32 {
        self.chunk_rev[(cy * self.chunks_x() + cx) as usize]
    }

    /// The tile's level (0..=3); water is 0, and a bridge has its banks'.
    pub fn level_at(&self, idx: usize) -> u8 {
        self.passage.level[idx]
    }

    /// The tile's crossing bits (`passage::BRIDGE_NS` and friends).
    pub fn crossing_at(&self, idx: usize) -> u8 {
        self.passage.cross[idx]
    }

    /// A bridge leads over this tile. It can be walked.
    pub fn bridge_at(&self, idx: usize) -> bool {
        self.passage.cross[idx] & (passage::BRIDGE_NS | passage::BRIDGE_EW) != 0
    }

    /// A ramp joins the neighbors `a` and `b` (on different levels).
    pub fn ramp_between(&self, a: usize, b: usize) -> bool {
        self.ramp_towards(a, b)
            .is_some_and(|dir| self.passage.cross[a] & dir != 0)
    }

    /// The bit of a ramp from `a` to its neighbor `b`.
    fn ramp_towards(&self, a: usize, b: usize) -> Option<u8> {
        let w = self.width as usize;
        if b + w == a {
            Some(passage::RAMP_N)
        } else if b == a + 1 && !b.is_multiple_of(w) {
            Some(passage::RAMP_E)
        } else if b == a + w {
            Some(passage::RAMP_S)
        } else if b + 1 == a && !a.is_multiple_of(w) {
            Some(passage::RAMP_W)
        } else {
            None
        }
    }

    /// The tile is on a cut through the woods (kept clear of trees so
    /// villagers can pass).
    pub fn cut_at(&self, idx: usize) -> bool {
        self.passage.clear.get(idx).copied().unwrap_or(false)
    }

    /// A tree stands here: most wooded forest tiles, by a fixed hash.
    pub fn tree_at(&self, idx: usize) -> bool {
        if self.terrain[idx] != Terrain::Forest || self.wood[idx] == 0 {
            return false;
        }
        if self.passage.clear.get(idx).copied().unwrap_or(false) {
            return false;
        }
        self.wooded_at(idx)
    }

    /// A forest tile that shows a tree when there is wood on it and no cut
    /// goes through: most of them, by a fixed hash, and every one planted on
    /// request.
    pub(crate) fn wooded_at(&self, idx: usize) -> bool {
        self.terrain[idx] == Terrain::Forest
            && (self.growth_at(idx).is_some() || self.tile_hash_at(idx) % 100 < passage::TREE_PCT)
    }

    /// How far along the tree is that was planted here on request, if one
    /// was.
    pub fn growth_at(&self, idx: usize) -> Option<Growth> {
        self.planted.get(idx).copied().flatten()
    }

    /// The tile was dug out on request.
    pub fn dug_at(&self, idx: usize) -> bool {
        self.dug.get(idx).copied().unwrap_or(false)
    }

    /// Dig a pit, or fill one up. Water in it keeps to the level of the
    /// land it was dug into.
    pub fn set_dug(&mut self, idx: usize, on: bool) {
        if self.dug[idx] != on {
            self.dug[idx] = on;
            // The town builds around it with care.
            self.decorated = self.decorated + u32::from(on) - u32::from(!on);
            self.passage_dirty |= self.terrain[idx].is_water();
            self.touch(idx);
        }
    }

    /// The level this ground was brought to, if it was.
    pub fn leveled_to(&self, idx: usize) -> Option<u8> {
        self.leveled.get(&(idx as u32)).copied()
    }

    /// The ground that is not at the height it had by nature, and what
    /// level it is on.
    pub fn leveled(&self) -> &BTreeMap<u32, u8> {
        &self.leveled
    }

    /// A river too big to fill in, with its water at a height of its own.
    pub fn river_at(&self, idx: usize) -> bool {
        self.terrain[idx].is_water() && !self.dug_at(idx) && self.leveled_to(idx).is_some()
    }

    /// Let a river run over this tile with its water at `level`.
    pub fn run_river(&mut self, idx: usize, level: u8) {
        self.drown(idx);
        self.set_terrain(idx, Terrain::River);
        if self.leveled.insert(idx as u32, level).is_none() {
            // The town builds around it with care.
            self.decorated += 1;
        }
        self.passage_dirty = true;
    }

    /// The level of the land, or of the water where there is some, whatever
    /// leads over it.
    pub fn surface_at(&self, idx: usize) -> u8 {
        if self.terrain[idx].is_water() && !self.dug_at(idx) {
            self.leveled_to(idx).unwrap_or(0)
        } else if self.terrain[idx].is_water() {
            passage::land_level(self, idx)
        } else {
            self.level_at(idx)
        }
    }

    /// Every tile a bridge covers, or will once it is paid for.
    pub(crate) fn decks(&self) -> &BTreeMap<u32, Deck> {
        &self.decks
    }

    /// A bridge is here, or its site.
    pub fn deck_at(&self, idx: usize) -> bool {
        self.decks.contains_key(&(idx as u32))
    }

    /// Lay a bridge, or its site, over `tiles`. The ways over it are there at
    /// once, exactly as `passage::compute` would find them; the trees at its
    /// ends go with `look_at_ways`.
    pub(crate) fn lay_deck(&mut self, tiles: &[u32], deck: Deck) {
        for &t in tiles {
            self.decks.insert(t, deck);
            if deck.open {
                self.passage.cross[t as usize] |= deck.way;
                self.passage.level[t as usize] = deck.level;
            }
        }
        self.passage_rev = self.passage_rev.wrapping_add(1);
    }

    pub(crate) fn lift_deck(&mut self, tiles: &[u32]) {
        for &t in tiles {
            let i = t as usize;
            self.decks.remove(&t);
            self.passage.cross[i] &= !(passage::BRIDGE_EW | passage::BRIDGE_NS);
            self.passage.level[i] = self.surface_at(i);
        }
        self.passage_rev = self.passage_rev.wrapping_add(1);
    }

    /// The ends of a flight, and the ramp bits there and back.
    fn climb(&self, f: &Flight) -> (usize, usize, u8, u8) {
        let (a, b) = (f.top as usize, f.foot as usize);
        let bit = |a, b| self.ramp_towards(a, b).unwrap_or(0);
        (a, b, bit(a, b), bit(b, a))
    }

    /// Every flight that can be climbed: its ends, and the bits there and back.
    pub(crate) fn climbs(&self) -> impl Iterator<Item = (usize, usize, u8, u8)> + '_ {
        let open = self.flights.values().filter(|f| f.open);
        open.map(|f| self.climb(f))
    }

    /// Put up a flight of stairs, or its site. As with `lay_deck`.
    pub(crate) fn lay_flight(&mut self, f: Flight) {
        self.flights.insert(f.top, f);
        if f.open {
            let (a, b, there, back) = self.climb(&f);
            self.passage.cross[a] |= there;
            self.passage.cross[b] |= back;
        }
        self.passage_rev = self.passage_rev.wrapping_add(1);
    }

    pub(crate) fn lift_flight(&mut self, f: Flight) {
        self.flights.remove(&f.top);
        if f.open {
            let (a, b, there, back) = self.climb(&f);
            self.passage.cross[a] &= !there;
            self.passage.cross[b] &= !back;
        }
        self.passage_rev = self.passage_rev.wrapping_add(1);
    }

    /// The player placed a bridge or stairs somewhere.
    pub(crate) fn has_ways(&self) -> bool {
        !self.decks.is_empty() || !self.flights.is_empty()
    }

    /// The world is a grid of islands.
    pub(crate) fn has_islands(&self) -> bool {
        self.origin != (0, 0)
    }

    /// The tile is on the island the town lives on.
    pub fn at_home(&self, i: usize) -> bool {
        let ((x, y), (ox, oy)) = (self.xy(i), self.origin);
        !self.has_islands() || (ox..2 * ox).contains(&x) && (oy..2 * oy).contains(&y)
    }

    /// On the home island the player builds every way up a ledge.
    pub fn ways_are_built(&self) -> bool {
        self.ways_built
    }

    /// Take the slopes of the home island away, or bring them back.
    pub fn build_ways(&mut self, built: bool) {
        if self.ways_built != built {
            self.ways_built = built;
            self.passage_dirty = true;
            self.refresh_passage();
        }
    }

    /// Before `validate`.
    pub(crate) fn restore_ways(&mut self, built: bool) {
        self.ways_built = built && self.has_islands();
    }

    /// Ramps come by themselves here.
    pub(crate) fn slopes_at(&self, i: usize) -> bool {
        !self.ways_built || !self.at_home(i)
    }

    /// A rock or a bush comes up.
    pub(crate) fn put_resource(&mut self, idx: usize, kind: Resource, amount: u8) {
        self.edit(idx, |w| {
            w.resource[idx] = kind;
            w.amount[idx] = amount;
        });
        self.touch(idx);
    }

    /// `refresh_passage`, after a bridge or stairs came or went: the trees at
    /// its ends make way.
    pub(crate) fn look_at_ways(&mut self) {
        self.passage_dirty = true;
        self.refresh_passage();
    }

    /// Bring this ground to `level`. Ground at the level it always had
    /// counts as never touched.
    pub fn set_level(&mut self, idx: usize, level: u8) {
        let t = idx as u32;
        let old = if level == passage::natural_level(self, idx) {
            self.leveled.remove(&t)
        } else {
            self.leveled.insert(t, level)
        };
        let new = self.leveled_to(idx);
        if old != new {
            // The town builds around it with care.
            self.decorated = self.decorated + u32::from(new.is_some()) - u32::from(old.is_some());
            self.passage_dirty = true;
            self.touch(idx);
        }
    }

    /// After loading, before `validate`: this ground was leveled.
    pub(crate) fn restore_leveled(&mut self, mut leveled: BTreeMap<u32, u8>) {
        let n = self.len();
        leveled.retain(|&t, l| (t as usize) < n && *l <= crate::level::TOP);
        self.leveled = leveled;
    }

    /// After loading, before `validate`: this tile was dug out on request.
    pub(crate) fn restore_dug(&mut self, idx: usize) {
        self.dug.resize(self.terrain.len(), false);
        self.dug[idx] = true;
    }

    /// Have these count as dug (or no longer) while something is tried out.
    pub(crate) fn lend_dug(&mut self, tiles: &[u32], on: bool) {
        for &t in tiles {
            self.dug[t as usize] = on;
        }
    }

    /// Put the tile under water, with all that grew or lay on it.
    pub(crate) fn drown(&mut self, idx: usize) {
        self.edit(idx, |w| {
            w.resource[idx] = Resource::None;
            w.amount[idx] = 0;
            w.wood[idx] = 0;
        });
        self.set_terrain(idx, Terrain::ShallowWater);
    }

    /// After loading, before `validate`: this tree was planted on request.
    pub(crate) fn restore_planted(&mut self, idx: usize, growth: Growth) {
        self.planted.resize(self.terrain.len(), None);
        if self.terrain[idx] == Terrain::Forest {
            self.planted[idx] = Some(growth);
        }
    }

    /// Put a tree on the tile, over a cut through the woods if need be.
    pub(crate) fn plant_tree(&mut self, idx: usize, growth: Growth, wood: u8) {
        if self.terrain[idx] == Terrain::Forest {
            // Only its tree is new, which `edit` does not look for.
            self.woods_changed.push(idx as u32);
        }
        // The town builds around it with the same care as around what the
        // player put down.
        self.decorated += u32::from(self.planted[idx].is_none());
        self.edit(idx, |w| {
            w.passage.clear[idx] = false;
            w.terrain[idx] = Terrain::Forest;
            w.wood[idx] = wood;
            w.planted[idx] = Some(growth);
        });
        self.touch(idx);
    }

    pub(crate) fn grow_tree(&mut self, idx: usize, growth: Growth, wood: u8) {
        self.edit(idx, |w| {
            w.wood[idx] = wood;
            w.planted[idx] = Some(growth);
        });
        self.touch(idx);
    }

    /// A tree on the open tile `idx`, with more on `others`, would leave
    /// every meadow and crossing joined to the rest. The world is tried out
    /// with them and left as it was.
    pub(crate) fn can_wood(&mut self, idx: usize, others: &[u32]) -> bool {
        if self.passage.cross[idx] != 0 || self.neighbors4(idx).any(|n| self.deck_at(n)) {
            return false;
        }
        let mut was = Vec::with_capacity(others.len() + 1);
        for i in others.iter().map(|&t| t as usize).chain([idx]) {
            was.push((i, self.terrain[i], self.planted[i], self.passage.clear[i]));
            self.terrain[i] = Terrain::Forest;
            self.planted[i] = Some(Growth::Sapling);
            self.passage.clear[i] = false;
        }
        let fits = passage::cuts_after(self, idx) == passage::Cuts::Stand;
        for (i, terrain, planted, clear) in was.into_iter().rev() {
            self.terrain[i] = terrain;
            self.planted[i] = planted;
            self.passage.clear[i] = clear;
        }
        fits
    }

    /// A tree stands here and nothing else does: cleared, the way is open.
    pub(crate) fn clearable_at(&self, idx: usize) -> bool {
        self.tree_at(idx) && self.resource[idx] == Resource::None
    }

    /// The tile hash of a tile, from its position relative to the home
    /// island, so the home island's trees and crossings stay put wherever
    /// it sits.
    pub fn tile_hash_at(&self, idx: usize) -> u32 {
        let (x, y) = self.map_xy(idx);
        passage::tile_hash(x as u32, y as u32)
    }

    /// What stands on the tile and blocks it, if anything.
    pub fn object_at(&self, idx: usize) -> Option<Object> {
        let stands = self.decor.get(idx) == Some(&Decor::Stands);
        if stands || self.structure.get(idx).copied().unwrap_or(false) {
            return Some(Object::Structure);
        }
        if self.tree_at(idx) {
            return Some(Object::Tree);
        }
        match self.resource[idx] {
            Resource::Stone | Resource::CopperOre | Resource::IronOre if self.amount[idx] > 0 => {
                Some(Object::Boulder)
            }
            Resource::Berries => Some(Object::Bush),
            _ => None,
        }
    }

    pub fn structure_at(&self, idx: usize) -> bool {
        self.structure[idx]
    }

    /// Mark a tile as built on (or cleared).
    pub fn set_structure(&mut self, idx: usize, on: bool) {
        if self.structure[idx] != on {
            self.structure[idx] = on;
            self.passage_rev = self.passage_rev.wrapping_add(1);
        }
    }

    /// Mark what the player put on a tile: nothing, something flat
    /// (`Some(true)`), or something that stands.
    pub(crate) fn set_decor(&mut self, idx: usize, flat: Option<bool>) {
        let new = match flat {
            None => Decor::None,
            Some(true) => Decor::Flat,
            Some(false) => Decor::Stands,
        };
        let old = std::mem::replace(&mut self.decor[idx], new);
        self.decorated += u32::from(new != Decor::None);
        self.decorated -= u32::from(old != Decor::None);
        if (old == Decor::Stands) != (new == Decor::Stands) {
            self.passage_rev = self.passage_rev.wrapping_add(1);
        }
    }

    /// Something the player placed is on the tile.
    pub fn decor_at(&self, idx: usize) -> bool {
        self.decor.get(idx).is_some_and(|&d| d != Decor::None)
    }

    /// The player has placed something somewhere, or had it planted or dug.
    pub(crate) fn is_decorated(&self) -> bool {
        self.decorated > 0
    }

    /// Try something out until `end_trial`. Everything must be put back by
    /// then, and no ways looked up meanwhile: then all that was remembered
    /// about the world still holds.
    pub(crate) fn begin_trial(&mut self) -> u64 {
        // The town looks for sites as it will once the thing is there.
        self.decorated += 1;
        self.passage_rev
    }

    pub(crate) fn end_trial(&mut self, before: u64) {
        self.passage_rev = before;
        self.decorated -= 1;
    }

    /// Bumped whenever a tile opens or closes to walking, or clearing its
    /// tree would come to open it or no longer would.
    pub fn passage_rev(&self) -> u64 {
        self.passage_rev
    }

    /// Dry land, or a bridge.
    pub(crate) fn dry_at(&self, i: usize) -> bool {
        !self.terrain[i].is_water() || self.bridge_at(i)
    }

    /// The land itself allows a step from `a` to its neighbor `b`: no
    /// water without a bridge, no ledge without a ramp, nobody over the rails
    /// of a bridge, and never a diagonal. Things standing on tiles are not
    /// counted.
    pub fn step_ok(&self, a: usize, b: usize) -> bool {
        if !self.dry_at(b) || self.railed(a, b) || self.railed(b, a) {
            return false;
        }
        let ((ax, ay), (bx, by)) = (self.xy(a), self.xy(b));
        let (la, lb) = (self.level_at(a), self.level_at(b));
        (ax == bx || ay == by) && (la == lb || self.ramp_between(a, b))
    }

    /// `a` is on a bridge, over the water, and its neighbor `b` is on the
    /// other side of the rail.
    fn railed(&self, a: usize, b: usize) -> bool {
        let way = self.passage.cross[a] & (passage::BRIDGE_NS | passage::BRIDGE_EW);
        if way == 0 || !self.terrain[a].is_water() {
            return false;
        }
        let along = if a.abs_diff(b) == 1 {
            passage::BRIDGE_EW
        } else {
            passage::BRIDGE_NS
        };
        way != along && !self.bridge_at(b)
    }

    /// Rebuild levels, ramps, bridges, and the cuts through the woods if the
    /// land changed. Trees come and go with the cuts, so the availability
    /// counts follow them (exactly as a fresh load would count them), and
    /// every chunk whose ground changed is re-baked.
    pub fn refresh_passage(&mut self) {
        let woods = std::mem::take(&mut self.woods_changed);
        if !self.passage_dirty && !self.mend_cuts(&woods) {
            return;
        }
        let before: Vec<u8> = (0..self.len()).map(|i| self.flags(i)).collect();
        let new = passage::compute(self);
        let old = std::mem::replace(&mut self.passage, new);
        self.passage_dirty = false;
        self.passage_rev = self.passage_rev.wrapping_add(1);
        for (i, &b) in before.iter().enumerate() {
            let a = self.flags(i);
            if a != b {
                let c = self.chunk_of(i);
                for (k, count) in self.avail[c].iter_mut().enumerate() {
                    let (was, is) = (b & (1 << k) != 0, a & (1 << k) != 0);
                    if was && !is {
                        *count -= 1;
                    } else if is && !was {
                        *count += 1;
                    }
                }
            }
            if a != b
                || old.level[i] != self.passage.level[i]
                || old.cross[i] != self.passage.cross[i]
                || old.clear[i] != self.passage.clear[i]
            {
                self.touch(i);
            }
        }
    }

    /// Have the next `refresh_passage` look at the whole map if any trees
    /// came or went.
    pub(crate) fn look_again(&mut self) {
        self.passage_dirty |= !self.woods_changed.is_empty();
    }

    /// Add the cuts that trees come or gone at `woods` call for, one tile at
    /// a time. True when they are too close together to take one by one (a
    /// patch planted at once), so the whole map needs a new look.
    fn mend_cuts(&mut self, woods: &[u32]) -> bool {
        let close = |a: u32, b: u32| {
            let ((ax, ay), (bx, by)) = (self.xy(a as usize), self.xy(b as usize));
            ax.abs_diff(bx).max(ay.abs_diff(by)) <= 2
        };
        if woods.len() > 8
            || (1..woods.len()).any(|k| woods[..k].iter().any(|&b| close(woods[k], b)))
        {
            return true;
        }
        for &i in woods {
            match passage::cuts_after(self, i as usize) {
                passage::Cuts::Stand => {}
                passage::Cuts::Unknown => return true,
                passage::Cuts::Add(tiles) => self.cut_through(&tiles),
            }
        }
        false
    }

    /// Keep these wooded tiles clear from now on, as a cut through the woods
    /// (saved with the others).
    pub(crate) fn cut_through(&mut self, tiles: &[u32]) {
        for &t in tiles {
            let i = t as usize;
            self.edit(i, |w| w.passage.clear[i] = true);
            self.touch(i);
        }
    }

    /// Lift any deposit off a cleared tile, so nothing stands on a cut
    /// through the woods or at a crossing. Worldgen calls this once.
    pub(crate) fn clear_the_way(&mut self) {
        for i in 0..self.len() {
            if self.passage.clear[i] && self.resource[i] != Resource::None {
                self.edit(i, |w| {
                    w.resource[i] = Resource::None;
                    w.amount[i] = 0;
                });
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn set_resource_for_test(&mut self, idx: usize, r: Resource, n: u8) {
        self.edit(idx, |w| {
            w.resource[idx] = r;
            w.amount[idx] = n;
        });
    }

    /// 4-neighborhood indices in fixed order (N, E, S, W). Fixed order keeps
    /// tie-breaking deterministic.
    pub fn neighbors4(&self, idx: usize) -> impl Iterator<Item = usize> + use<> {
        let (x, y) = self.xy(idx);
        let (w, h) = (self.width, self.height);
        let width = w as usize;
        [
            (y > 0).then(|| idx - width),
            (x + 1 < w).then(|| idx + 1),
            (y + 1 < h).then(|| idx + width),
            (x > 0).then(|| idx - 1),
        ]
        .into_iter()
        .flatten()
    }

    pub fn hash_into(&self, h: &mut Fnv64) {
        h.u32(self.width);
        h.u32(self.height);
        h.bytes(&self.elevation);
        h.bytes(&self.moisture);
        for &t in &self.terrain {
            h.bytes(&[t as u8]);
        }
        for &r in &self.resource {
            h.bytes(&[r as u8]);
        }
        h.bytes(&self.amount);
        h.bytes(&self.wood);
    }

    /// The cuts through the woods, one bit per tile (saved from v9).
    pub(crate) fn woods_cut(&self) -> Vec<u8> {
        let mut bits = vec![0u8; self.len().div_ceil(8)];
        for (i, &c) in self.passage.clear.iter().enumerate() {
            if c {
                bits[i / 8] |= 1 << (i % 8);
            }
        }
        bits
    }

    /// Restore saved cuts before `validate`, which keeps them and adds any
    /// the land now needs. Ignored if the size is wrong.
    pub(crate) fn restore_woods_cut(&mut self, bits: &[u8]) {
        let n = self.elevation.len();
        if bits.len() == n.div_ceil(8) {
            self.passage.clear = (0..n).map(|i| bits[i / 8] & (1 << (i % 8)) != 0).collect();
        }
    }

    /// The land the villagers know, one bit per tile (saved from v10), or
    /// nothing when they know all of it.
    pub(crate) fn known_bits(&self) -> Vec<u8> {
        let mut bits = vec![0u8; self.known.len().div_ceil(8)];
        for (i, &k) in self.known.iter().enumerate() {
            if k {
                bits[i / 8] |= 1 << (i % 8);
            }
        }
        bits
    }

    /// Restore where the home island sits and the known land before
    /// `validate`. Known land of the wrong size means all of it is known.
    pub(crate) fn restore_regions(&mut self, origin: (u32, u32), known: &[u8]) {
        self.origin = origin;
        let n = self.elevation.len();
        self.known = if known.len() == n.div_ceil(8) {
            (0..n).map(|i| known[i / 8] & (1 << (i % 8)) != 0).collect()
        } else {
            Vec::new()
        };
    }

    pub fn hash(&self) -> u64 {
        let mut h = Fnv64::new();
        self.hash_into(&mut h);
        h.finish()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::rng::SplitMix64;

    pub(crate) fn flat(w: u32, h: u32) -> World {
        let n = (w * h) as usize;
        World::new(
            w,
            h,
            Layers {
                elevation: vec![128; n],
                moisture: vec![128; n],
                terrain: vec![Terrain::Grass; n],
                resource: vec![Resource::None; n],
                amount: vec![0; n],
                wood: vec![0; n],
            },
        )
        .unwrap()
    }

    #[test]
    fn rejects_mismatched_layers() {
        let r = World::new(
            32,
            32,
            Layers {
                elevation: vec![0; 10],
                moisture: vec![],
                terrain: vec![],
                resource: vec![],
                amount: vec![],
                wood: vec![],
            },
        );
        assert!(r.is_err());
    }

    #[test]
    fn set_terrain_bumps_only_its_chunk() {
        let mut w = flat(64, 64);
        let i = w.idx(40, 5); // chunk (1, 0)
        w.set_terrain(i, Terrain::Forest);
        assert_eq!(w.chunk_revision(1, 0), 1);
        assert_eq!(w.chunk_revision(0, 0), 0);
        // No-op writes do not invalidate.
        w.set_terrain(i, Terrain::Forest);
        assert_eq!(w.chunk_revision(1, 0), 1);
    }

    #[test]
    fn neighbors_respect_edges() {
        let w = flat(32, 32);
        assert_eq!(w.neighbors4(w.idx(0, 0)).count(), 2);
        assert_eq!(w.neighbors4(w.idx(5, 0)).count(), 3);
        assert_eq!(w.neighbors4(w.idx(5, 5)).count(), 4);
    }

    #[test]
    fn stone_deposit_depletes_and_disappears() {
        let mut w = flat(32, 32);
        w.resource[3] = Resource::Stone;
        w.amount[3] = 2;
        w.validate().unwrap();
        assert_eq!(w.take_resource(3), Some(Resource::Stone));
        assert_eq!(w.take_resource(3), Some(Resource::Stone));
        assert_eq!(w.resource_at(3), Resource::None);
        assert_eq!(w.take_resource(3), None);
    }

    #[test]
    fn every_chop_repaints_its_chunk() {
        // The tree shrinks as it is felled (W2), so its chunk re-bakes.
        let mut w = flat(64, 64);
        let i = w.idx(5, 5);
        w.plant_forest(i, 4);
        for _ in 0..4 {
            let before = w.chunk_revision(0, 0);
            assert!(w.chop(i));
            assert_ne!(w.chunk_revision(0, 0), before);
        }
        // Only render bookkeeping: the world's hash sees the wood alone.
        let mut a = flat(64, 64);
        a.plant_forest(i, 4);
        a.chop(i);
        let mut b = flat(64, 64);
        b.plant_forest(i, 3);
        assert_eq!(a.hash(), b.hash());
    }

    #[test]
    fn a_cut_through_the_woods_is_reported() {
        let mut w = flat(64, 64);
        let i = w.idx(7, 7);
        assert!(!w.cut_at(i));
        w.passage.clear = vec![false; w.len()];
        w.passage.clear[i] = true;
        assert!(w.cut_at(i));
        assert!(!w.cut_at(w.idx(8, 7)));
    }

    #[test]
    fn berries_deplete_then_regrow() {
        let mut w = flat(32, 32);
        w.resource[5] = Resource::Berries;
        w.amount[5] = 1;
        w.validate().unwrap();
        assert!(w.take_resource(5).is_some());
        assert_eq!(w.resource_at(5), Resource::Berries);
        assert_eq!(w.take_resource(5), None);
        assert!(w.regrow_berries(5, 3));
        assert_eq!(w.amount_at(5), 1);
    }

    #[test]
    fn availability_counts_track_edits_and_nearest_matches_brute_force() {
        let mut w = flat(64, 64);
        let mut rng = crate::rng::SplitMix64::new(4);
        for _ in 0..300 {
            let i = rng.below(64 * 64) as usize;
            match rng.below(4) {
                0 => w.plant_forest(i, 2),
                1 => {
                    let _ = w.chop(i);
                }
                2 => {
                    w.edit(i, |w| {
                        w.resource[i] = Resource::Berries;
                        w.amount[i] = 1;
                    });
                }
                _ => {
                    let _ = w.take_resource(i);
                }
            }
        }
        let live = w.avail.clone();
        w.validate().unwrap();
        assert_eq!(live, w.avail, "incremental counts drifted from a rebuild");
        for kind in [ResKind::Food, ResKind::Wood] {
            for from in [0u32, 1000, 2080, 4095] {
                let got = w.nearest_offering(kind, from, 40, |_| true);
                let (fx, fy) = (from % 64, from / 64);
                let want = (0..64 * 64u32)
                    .filter(|&t| w.offers(t as usize, kind))
                    .map(|t| ((t % 64).abs_diff(fx).max((t / 64).abs_diff(fy)), t))
                    .filter(|&(d, _)| d <= 40)
                    .min()
                    .map(|(_, t)| t);
                assert_eq!(got, want, "{kind:?} from {from}");
            }
        }
    }

    /// Plant and fell all over a real island, as the woods do over time.
    fn shuffle_woods(w: &mut World, rng: &mut SplitMix64) -> Option<usize> {
        let i = rng.below(w.len() as u32) as usize;
        match w.terrain_at(i) {
            Terrain::Grass if w.neighbors4(i).any(|n| w.terrain_at(n) == Terrain::Forest) => {
                w.plant_forest(i, 5);
            }
            Terrain::Forest => w.set_terrain(i, Terrain::Grass),
            _ => return None,
        }
        Some(i)
    }

    #[test]
    fn a_tree_grows_or_falls_without_a_new_look_at_the_whole_map() {
        let cfg = crate::config::SimConfig::embedded().unwrap();
        let mut w = crate::worldgen::generate(5, &cfg.worldgen).unwrap();
        let mut rng = SplitMix64::new(11);
        let mut changes = 0;
        while changes < 400 {
            if shuffle_woods(&mut w, &mut rng).is_some() {
                changes += 1;
                assert!(!w.passage_dirty, "change {changes}");
                let woods = std::mem::take(&mut w.woods_changed);
                assert!(!w.mend_cuts(&woods), "change {changes}");
            }
        }
    }

    #[test]
    fn a_fresh_look_never_has_a_cut_to_add_after_a_tree_grows_or_falls() {
        let cfg = crate::config::SimConfig::embedded().unwrap();
        for seed in [3, 5, 8] {
            let mut w = crate::worldgen::generate(seed, &cfg.worldgen).unwrap();
            let mut rng = SplitMix64::new(seed);
            let mut changes = 0;
            while changes < 300 {
                let Some(i) = shuffle_woods(&mut w, &mut rng) else {
                    continue;
                };
                changes += 1;
                // Several trees in one tick, now and then.
                if changes % 3 != 0 {
                    continue;
                }
                w.refresh_passage();
                let full = passage::compute(&w);
                let at = w.xy(i);
                assert!(full.level == w.passage.level, "levels after {at:?}");
                assert!(full.cross == w.passage.cross, "crossings after {at:?}");
                assert!(full.clear == w.passage.clear, "cuts after {at:?}");
            }
        }
    }

    #[test]
    fn chopping_clears_forest() {
        let mut w = flat(32, 32);
        w.plant_forest(7, 2);
        assert!(w.chop(7));
        assert_eq!(w.terrain_at(7), Terrain::Forest);
        assert!(w.chop(7));
        assert_eq!(w.terrain_at(7), Terrain::Grass);
        assert!(!w.chop(7));
    }

    #[test]
    fn woods_changed_at_run_time_count_their_trees_like_a_fresh_load() {
        let cfg = crate::config::SimConfig::embedded().unwrap();
        let mut w = crate::worldgen::generate(5, &cfg.worldgen).unwrap();
        let revs = w.chunk_rev.clone();
        // Fell a forest tile to grass and grow forest on grass elsewhere:
        // the cuts through the woods are found again.
        let forest = (0..w.len()).find(|&i| w.tree_at(i)).unwrap();
        while w.chop(forest) {}
        let grass = (0..w.len())
            .find(|&i| w.terrain[i] == Terrain::Grass && w.resource[i] == Resource::None)
            .unwrap();
        w.plant_forest(grass, 4);
        w.refresh_passage();
        let mut fresh = w.clone();
        fresh.validate().unwrap();
        assert_eq!(w.passage.clear, fresh.passage.clear);
        assert_eq!(w.avail, fresh.avail, "availability drifted from a load");
        assert_ne!(w.chunk_rev, revs, "changed ground is re-baked");
    }
}
