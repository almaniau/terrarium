//! Ponds and channels (L2): what becomes of the ground the player has dug
//! out, and of the earth that was in it.
//!
//! Marks and the work on them are those of `land`. A dug tile is a dry pit
//! that can be walked through until all of what was asked for around it is
//! dug and nobody stands in it; then the water comes into all of it at once,
//! so nobody digs themself onto an island. Where water would shut somebody
//! in or take the town's room to grow, none comes.
//!
//! The earth lies in heaps close by, which are in nobody's way, and filling
//! in uses it up. A heap that is in the player's way is carted off when asked.

use serde::{Deserialize, Serialize};

use crate::camp::{self, chebyshev, neighbors8};
use crate::config::SimConfig;
use crate::land::{Job, Land};
use crate::passage::{self, Object};
use crate::path::{self, passable};
use crate::place::{Cover, Refusal, land_allows, mark};
use crate::sim::SimState;
use crate::terrain::{Resource, Terrain};
use crate::world::World;

/// A stretch of thin water this long is a channel, and may get a bridge.
/// Anything shorter is a puddle.
const CHANNEL: usize = 6;
/// How far from a pit a heap goes where there is no room close by.
const FAR_HEAP: u32 = 24;

/// Append only: saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Hole {
    /// A pit without water.
    Dry,
    /// The water was to come in, but it would have shut somebody in. Tried
    /// again now and then.
    Waits,
    Wet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Dug {
    tile: u32,
    hole: Hole,
}

/// Earth that was dug out: enough to fill in `earth` tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heap {
    pub tile: u32,
    pub earth: u32,
}

/// What was dug, and where the earth lies (its own block in saves, from
/// v23). Both are sorted by tile.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Digs {
    dug: Vec<Dug>,
    heaps: Vec<Heap>,
}

impl Digs {
    /// Every dug tile, and whether there is water in it.
    pub fn dug(&self) -> impl Iterator<Item = (u32, bool)> + '_ {
        self.dug.iter().map(|d| (d.tile, d.hole == Hole::Wet))
    }

    pub fn heaps(&self) -> &[Heap] {
        &self.heaps
    }

    /// How many tiles could be filled in with what lies about.
    pub fn earth(&self) -> u32 {
        self.heaps.iter().map(|h| h.earth).sum()
    }

    /// How much earth lies in a heap on `tile`.
    pub fn earth_at(&self, tile: u32) -> u32 {
        let at = self.heaps.binary_search_by_key(&tile, |h| h.tile);
        at.map_or(0, |i| self.heaps[i].earth)
    }

    fn slot(&self, tile: u32) -> Result<usize, usize> {
        self.dug.binary_search_by_key(&tile, |d| d.tile)
    }

    fn set(&mut self, tile: u32, hole: Hole) {
        match self.slot(tile) {
            Ok(i) => self.dug[i].hole = hole,
            Err(i) => self.dug.insert(i, Dug { tile, hole }),
        }
    }

    /// The pits without water.
    fn dry(&self) -> impl Iterator<Item = u32> + '_ {
        let all = self.dug.iter().filter(|d| d.hole != Hole::Wet);
        all.map(|d| d.tile)
    }

    fn add_earth(&mut self, tile: u32, earth: u32) {
        match self.heaps.binary_search_by_key(&tile, |h| h.tile) {
            Ok(i) => self.heaps[i].earth += earth,
            Err(i) => self.heaps.insert(i, Heap { tile, earth }),
        }
    }

    /// Take a tile's worth from the heap nearest `tile`. False if there is
    /// none left.
    fn take_earth(&mut self, tile: u32, w: u32) -> bool {
        let near = |i: &usize| (chebyshev(w, self.heaps[*i].tile, tile), *i);
        let Some(i) = (0..self.heaps.len()).min_by_key(near) else {
            return false;
        };
        self.heaps[i].earth -= 1;
        if self.heaps[i].earth == 0 {
            self.heaps.remove(i);
        }
        true
    }

    /// Up to `earth` of the heap on `tile` is taken away for good.
    pub(crate) fn cart_off(&mut self, tile: u32, earth: u32) {
        let Ok(i) = self.heaps.binary_search_by_key(&tile, |h| h.tile) else {
            return;
        };
        self.heaps[i].earth = self.heaps[i].earth.saturating_sub(earth);
        if self.heaps[i].earth == 0 {
            self.heaps.remove(i);
        }
    }

    /// After loading: forget what is not on the land, and tell the world
    /// what was dug. Before the world is validated.
    pub(crate) fn settle(&mut self, world: &mut World) {
        let n = world.len();
        self.dug.retain(|d| (d.tile as usize) < n);
        self.dug.sort_by_key(|d| d.tile);
        self.dug.dedup_by_key(|d| d.tile);
        for d in &mut self.dug {
            let wet = world.terrain_at(d.tile as usize).is_water();
            if wet != (d.hole == Hole::Wet) {
                d.hole = if wet { Hole::Wet } else { Hole::Dry };
            }
            world.restore_dug(d.tile as usize);
        }
        self.heaps.retain(|h| (h.tile as usize) < n && h.earth > 0);
        self.heaps.sort_by_key(|h| h.tile);
        self.heaps.dedup_by_key(|h| h.tile);
    }
}

// ------------------------------------------------------------ the water

/// Water comes into these pits.
fn flood(world: &mut World, tiles: &[u32]) {
    for &t in tiles {
        let i = t as usize;
        world.set_dug(i, true);
        world.drown(i);
    }
    sort_water(world);
}

/// These are dry land again.
fn fill(world: &mut World, tiles: &[u32]) {
    for &t in tiles {
        let i = t as usize;
        world.set_dug(i, false);
        world.set_terrain(i, Terrain::Grass);
    }
    sort_water(world);
}

/// Which of the dug water is a pond (part of a block of 3 by 3) and which a
/// channel (a long thin stretch). Bridges are only laid over channels.
fn sort_water(world: &mut World) {
    let (w, h) = (world.width() as i32, world.height() as i32);
    let water = |x: i32, y: i32| {
        x >= 0 && y >= 0 && x < w && y < h && world.terrain(x as u32, y as u32).is_water()
    };
    let wide = |i: usize| {
        let (x, y) = world.xy(i);
        let (x, y) = (x as i32, y as i32);
        let block = |(bx, by): (i32, i32)| (0..9).all(|k| water(bx + k % 3, by + k / 3));
        (0..9).any(|k| block((x - k % 3, y - k / 3)))
    };
    let wet: Vec<usize> = (0..world.len())
        .filter(|&i| world.dug_at(i) && world.terrain_at(i).is_water())
        .collect();
    let (ponds, thin): (Vec<usize>, Vec<usize>) = wet.into_iter().partition(|&i| wide(i));
    let thin: Vec<u32> = thin.into_iter().map(|i| i as u32).collect();
    for i in ponds {
        world.set_terrain(i, Terrain::ShallowWater);
    }
    for stretch in joined(world, &thin) {
        let kind = if stretch.len() >= CHANNEL {
            Terrain::River
        } else {
            Terrain::ShallowWater
        };
        for t in stretch {
            world.set_terrain(t as usize, kind);
        }
    }
}

/// `tiles` (sorted) in groups that touch, corners included.
fn joined(world: &World, tiles: &[u32]) -> Vec<Vec<u32>> {
    let mut seen = vec![false; tiles.len()];
    let mut out = Vec::new();
    for start in 0..tiles.len() {
        if std::mem::replace(&mut seen[start], true) {
            continue;
        }
        let mut group = vec![tiles[start]];
        let mut next = 0;
        while let Some(&t) = group.get(next) {
            next += 1;
            for n in neighbors8(world, t) {
                if let Ok(i) = tiles.binary_search(&n)
                    && !std::mem::replace(&mut seen[i], true)
                {
                    group.push(n);
                }
            }
        }
        group.sort_unstable();
        out.push(group);
    }
    out
}

// ------------------------------------------------------------ marking

/// What the ground has to say against digging on `tile`.
fn ground_allows(world: &World, tile: u32) -> Result<(), Refusal> {
    let i = tile as usize;
    if world.dug_at(i) && !world.terrain_at(i).is_water() {
        return Err(Refusal::Taken);
    }
    land_allows(world, tile)?;
    let near = neighbors8(world, tile);
    if near.len() < 8 {
        return Err(Refusal::OffTheMap);
    }
    if near.iter().any(|&n| world.structure_at(n as usize)) {
        return Err(Refusal::Taken);
    }
    // Water lies level, and a bridge needs its banks.
    let level = |t: usize| world.level_at(t);
    if near.iter().any(|&n| level(n as usize) != level(i))
        || world.neighbors4(i).any(|n| world.bridge_at(n))
    {
        return Err(Refusal::Ground);
    }
    Ok(())
}

impl SimState {
    /// What the ground on `tile` has to say against digging there. Quick:
    /// whether a hole would block somebody's way takes `can_mark`.
    pub fn ground_for_digging(&self, tile: u32, cfg: &SimConfig) -> Result<(), Refusal> {
        if chebyshev(self.world.width(), tile, self.camp.tile) > cfg.land.farthest {
            return Err(Refusal::TooFar);
        }
        self.open_to_dig(tile)
    }

    fn open_to_dig(&self, tile: u32) -> Result<(), Refusal> {
        ground_allows(&self.world, tile)?;
        if self.trade.takes_up(tile, self.tick) {
            return Err(Refusal::Taken);
        }
        // Its banks are about to move.
        let moves = |&n: &u32| self.land.mark_at(n) == Some(Job::Level);
        if neighbors8(&self.world, tile).iter().any(moves) {
            return Err(Refusal::Ground);
        }
        Ok(())
    }

    /// `tile` can be dug out along with all that is marked already.
    pub(crate) fn may_dig(&mut self, tile: u32, cfg: &SimConfig) -> Result<(), Refusal> {
        self.open_to_dig(tile)?;
        let marks = self.land.marks().iter().filter(|m| m.job == Job::Dig);
        let mut all: Vec<u32> = marks.map(|m| m.tile).chain(self.digs.dry()).collect();
        // A mark may lie where something was put since.
        all.retain(|&t| self.world.object_at(t as usize).is_none());
        all.push(tile);
        all.sort_unstable();
        all.dedup();

        let before = self.world.begin_trial();
        mark(&mut self.world, &all, Some(false));
        let easy = path::way_around(&self.world, &[tile]);
        mark(&mut self.world, &all, None);
        let cuts_off = !easy && self.cuts_off(&all, cfg);
        let chokes = !cuts_off && self.chokes_town(&all, Cover::Water, cfg);
        self.world.end_trial(before);
        if cuts_off {
            // A bridge may do. That takes a real try.
            return self.try_water(&all, |w| flood(w, &all), cfg).map(|_| ());
        }
        if chokes {
            return Err(Refusal::TownNeedsIt);
        }
        Ok(())
    }

    /// `tile` can be filled in with the earth that is left over.
    pub(crate) fn may_fill(&self, tile: u32) -> Result<(), Refusal> {
        let (world, i) = (&self.world, tile as usize);
        let land = world.terrain_at(i);
        if land == Terrain::DeepWater {
            return Err(Refusal::TooDeep);
        }
        if !land.is_water() && !world.dug_at(i) {
            return Err(Refusal::Nothing);
        }
        if world.bridge_at(i) {
            return Err(Refusal::Taken);
        }
        let near = neighbors8(world, tile);
        if near.len() < 8 {
            return Err(Refusal::OffTheMap);
        }
        // No lump of land in the water, and no hole in a ledge.
        let level = passage::land_level(world, i);
        if near.iter().any(|&n| world.level_at(n as usize) != level) {
            return Err(Refusal::Ground);
        }
        if self.earth_spoken_for() >= self.digs.earth() {
            return Err(Refusal::NoEarth);
        }
        Ok(())
    }

    /// The world with its water changed on `tiles`, if nobody is worse off
    /// for it: everybody and everything that could be walked to still can
    /// be, over bridges if need be, and the town has its room to grow.
    fn try_water(
        &mut self,
        tiles: &[u32],
        change: impl FnOnce(&mut World),
        cfg: &SimConfig,
    ) -> Result<World, Refusal> {
        self.try_land(tiles, tiles, change, cfg)
    }

    /// The same for any change of the land on `tiles`, of which `gone` need
    /// not be walked on any more.
    pub(crate) fn try_land(
        &mut self,
        tiles: &[u32],
        gone: &[u32],
        change: impl FnOnce(&mut World),
        cfg: &SimConfig,
    ) -> Result<World, Refusal> {
        self.sync_structures();
        let used = self.used_from();
        let before = self.walked();
        let room = self.room_to_grow(tiles, cfg);

        let mut new = self.world.clone();
        change(&mut new);
        new.refresh_passage();
        std::mem::swap(&mut self.world, &mut new);
        let after = self.walked();
        let cuts_off = self.shut_out(gone, &used, &before, &after, cfg);
        let chokes = !cuts_off
            && room.is_some_and(|had| {
                let has = self.room_to_grow(tiles, cfg).unwrap_or_default();
                crate::place::fewer(&has, &had)
            });
        std::mem::swap(&mut self.world, &mut new);

        if cuts_off || self.leaves_in_the_lurch(&new) {
            return Err(Refusal::CutsOff);
        }
        if chokes {
            return Err(Refusal::TownNeedsIt);
        }
        Ok(new)
    }

    /// A bridge somebody is on, or a tree somebody asked for, would be gone
    /// in `new`.
    fn leaves_in_the_lurch(&self, new: &World) -> bool {
        let old = &self.world;
        let gone = |t: u32| old.bridge_at(t as usize) && !new.bridge_at(t as usize);
        let mut trees = self.land.planted().map(|(t, _)| t as usize);
        self.villagers
            .iter()
            .any(|v| gone(v.tile) || v.next.is_some_and(gone))
            || trees.any(|t| old.tree_at(t) && !new.tree_at(t))
            || (0..old.len() as u32).any(|t| gone(t) && self.visitors.stands_on(t))
    }
}

/// `job` on `tile`, digging or filling, asks for something that cannot be
/// any more.
pub(crate) fn is_over(world: &World, tile: u32, job: Job) -> bool {
    let i = tile as usize;
    if job == Job::Dig {
        return ground_allows(world, tile).is_err();
    }
    !world.terrain_at(i).is_water() && !world.dug_at(i)
}

// ------------------------------------------------------------ what is done

/// The ground is dug out: a dry pit for now.
pub(crate) fn dig_out(s: &mut SimState, tile: u32, cfg: &SimConfig) {
    s.world.set_dug(tile as usize, true);
    s.digs.set(tile, Hole::Dry);
    pour(s, tile, 1, cfg);
}

/// Fill in as many of `tiles` as there is earth for. False if somebody is in
/// the way, or would be shut in: what is left of a channel can be too short
/// for its bridge.
pub(crate) fn fill_in(s: &mut SimState, tiles: &[u32], cfg: &SimConfig) -> bool {
    let wet = |t: &u32| s.world.terrain_at(*t as usize).is_water();
    let had = tiles.len().min(s.digs.earth() as usize);
    let tiles = &tiles[..had];
    if tiles.iter().any(wet) {
        let Ok(new) = s.try_water(tiles, |w| fill(w, tiles), cfg) else {
            return false;
        };
        s.world = new;
    } else {
        fill(&mut s.world, tiles);
        s.world.refresh_passage();
    }
    let w = s.world.width();
    for &t in tiles {
        s.digs.take_earth(t, w);
        if let Ok(i) = s.digs.slot(t) {
            s.digs.dug.remove(i);
        }
        s.land.keep_clear(t);
    }
    true
}

/// Take a tile's worth of earth for `tile` from the nearest heap.
pub(crate) fn use_earth(s: &mut SimState, tile: u32) {
    let w = s.world.width();
    s.digs.take_earth(tile, w);
}

/// A heap can lie on `tile`: open ground that nobody has a use for.
fn heap_fits(world: &World, tile: u32) -> bool {
    let i = tile as usize;
    passable(world, tile)
        && world.is_known(i)
        && !world.dug_at(i)
        && !world.decor_at(i)
        && world.crossing_at(i) == 0
        && world.resource_at(i) == Resource::None
        && world.terrain_at(i) != Terrain::Farmland
}

/// Where a new heap for earth from `tile` goes: close by, but not right at
/// the edge of the pit, a door, or another heap, if there is room.
fn heap_spot(world: &World, land: &Land, heaps: &[Heap], tile: u32, near: u32) -> Option<u32> {
    let (w, h) = (world.width(), world.height());
    let level = |t: u32| world.level_at(t as usize);
    let dug =
        |t: u32| world.dug_at(t as usize) || matches!(land.mark_at(t), Some(Job::Dig | Job::Level));
    let heap = |t: u32| heaps.binary_search_by_key(&t, |h| h.tile).is_ok();
    let mut found = Vec::new();
    for r in 1..=FAR_HEAP {
        camp::ring(w, h, tile, r, |t| {
            if heap_fits(world, t) && !dug(t) && !heap(t) {
                found.push(t);
            }
            false
        });
        if r >= near && !found.is_empty() {
            break;
        }
    }
    let cost = |&t: &u32| {
        let by = neighbors8(world, t);
        let close = |n: &&u32| {
            let i = **n as usize;
            dug(**n) || heap(**n) || world.object_at(i) == Some(Object::Structure)
        };
        let crowded = by.iter().filter(close).count().min(1);
        let ((x, y), (ax, ay)) = (world.xy(t as usize), world.xy(tile as usize));
        let far = x.abs_diff(ax).pow(2) + y.abs_diff(ay).pow(2);
        (u32::from(level(t) != level(tile)), crowded, far, t)
    };
    found.into_iter().min_by_key(cost)
}

/// Put `earth` from `tile` on the heaps close by, or start a new one.
pub(crate) fn pour(s: &mut SimState, tile: u32, earth: u32, cfg: &SimConfig) {
    let c = &cfg.land;
    let w = s.world.width();
    for _ in 0..earth {
        let far = |h: &Heap| chebyshev(w, h.tile, tile);
        let old = s.digs.heaps.iter();
        let stays = |h: &Heap| s.land.mark_at(h.tile) != Some(Job::Clear);
        let old = old.filter(|h| h.earth < c.heap_most && far(h) <= c.heap_far && stays(h));
        let to = old.min_by_key(|h| (far(h), h.tile)).map(|h| h.tile);
        let to = to
            .or_else(|| heap_spot(&s.world, &s.land, &s.digs.heaps, tile, c.heap_far))
            // Nowhere at all: on whichever heap there is, or by the fire.
            .or_else(|| s.digs.heaps.first().map(|h| h.tile))
            .unwrap_or_else(|| camp::doorstep(&s.world, &s.camp));
        s.digs.add_earth(to, 1);
    }
}

/// Heaps move aside for whatever has come where they lie.
fn tidy(s: &mut SimState, cfg: &SimConfig) {
    let lies = |h: &&Heap| !heap_fits(&s.world, h.tile);
    let moved: Vec<Heap> = s.digs.heaps.iter().filter(lies).copied().collect();
    for h in moved {
        s.digs.heaps.retain(|o| o.tile != h.tile);
        pour(s, h.tile, h.earth, cfg);
    }
}

/// Let the water into a pit that is all dug and has nobody in it: one at a
/// time, as the ways through the land have to be looked at anew for each.
/// `again` for those it would have shut somebody in.
fn let_in(s: &mut SimState, again: bool, cfg: &SimConfig) {
    if again {
        for d in s.digs.dug.iter_mut().filter(|d| d.hole == Hole::Waits) {
            d.hole = Hole::Dry;
        }
    }
    let dry: Vec<u32> = s.digs.dry().collect();
    for pit in joined(&s.world, &dry) {
        let marked = |t: u32| matches!(s.land.mark_at(t), Some(Job::Dig | Job::Fill));
        let mut edge = pit.iter().flat_map(|&t| neighbors8(&s.world, t));
        if pit.iter().any(|&t| marked(t)) || edge.any(marked) {
            continue;
        }
        let waits = |t: &u32| {
            s.digs
                .slot(*t)
                .is_ok_and(|i| s.digs.dug[i].hole == Hole::Waits)
        };
        if pit.iter().any(waits) {
            continue;
        }
        let busy = |&t: &u32| s.is_stood_on(t) || s.trade.takes_up(t, s.tick);
        if pit.iter().any(busy) {
            continue;
        }
        let hole = match s.try_water(&pit, |w| flood(w, &pit), cfg) {
            Ok(new) => {
                s.world = new;
                Hole::Wet
            }
            Err(_) => Hole::Waits,
        };
        for t in pit {
            s.digs.set(t, hole);
        }
        return;
    }
}

/// See to the pits and the heaps. On slow ticks only.
pub(crate) fn step(s: &mut SimState, again: bool, cfg: &SimConfig) {
    if !s.digs.heaps.is_empty() {
        tidy(s, cfg);
    }
    if s.digs.dry().next().is_some() {
        let_in(s, again, cfg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::SplitMix64;

    #[test]
    fn the_only_room_for_a_house_stays_when_it_is_far_off() {
        // Woods as far as the town looks for room, and one clearing in them,
        // past where the player may build.
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let world = crate::world::tests::flat(128, 128);
        let mut s = SimState::with_band(1, 0, world, SplitMix64::new(1), &cfg);
        s.camp.tile = s.world.idx(64, 64) as u32;
        let (w, fire) = (s.world.width(), s.camp.tile);
        for t in 0..s.world.len() as u32 {
            if (2..=camp::AROUND_TOWN + 3).contains(&chebyshev(w, t, fire)) {
                s.world.set_terrain(t as usize, Terrain::Forest);
            }
        }
        let off = cfg.buildings.crowded_radius + 6;
        let room = s.world.idx(64 + off, 64) as u32;
        for t in 0..s.world.len() as u32 {
            if chebyshev(w, t, room) <= 2 {
                s.world.set_terrain(t as usize, Terrain::Grass);
            }
        }
        s.world.refresh_passage();
        assert_eq!(s.may_dig(room, &cfg), Err(Refusal::TownNeedsIt));
        // Woods nobody would build in are nothing to the town.
        let woods = s.world.idx(64 - off, 64) as u32;
        assert_eq!(s.may_dig(woods, &cfg), Ok(()));
    }
}
