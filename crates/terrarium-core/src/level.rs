//! Leveling (L3): ground is brought to a height the player picked, whatever
//! the land was like before.
//!
//! Marks and the work on them are those of `land`. Tiles marked for the same
//! height that touch are one piece, and all of it changes at once when all
//! of it is worked and nobody stands on it. Ramps up what is a ledge now
//! come by themselves (`passage`). It takes time and no earth, so anything
//! can be built up anywhere.
//!
//! Digging on raised ground is leveling too: it goes down a step
//! (`digs_down`). Wide flat land, and what is beside water already, becomes
//! water (`water`).

use std::collections::BTreeMap;

use crate::camp::{chebyshev, neighbors8};
use crate::config::SimConfig;
use crate::land::{Job, Land};
use crate::passage::{self, Object};
use crate::place::Refusal;
use crate::sim::SimState;
use crate::terrain::{Resource, Terrain};
use crate::world::World;

/// The highest land there is.
pub const TOP: u8 = passage::LEDGE_CUTS.len() as u8;

/// Raised ground of at most this many tiles is a mound, all of which digging
/// takes down. On anything wider that is so along its edge only.
const MOUND: usize = 64;

/// What the ground has to say against bringing `tile` to height `to` (or to
/// any at all).
fn ground_allows(world: &World, tile: u32, to: Option<u8>) -> Result<(), Refusal> {
    let i = tile as usize;
    if !world.is_known(i) {
        return Err(Refusal::Unseen);
    }
    let land = world.terrain_at(i);
    if land.is_water() {
        return Err(Refusal::Water);
    }
    if land == Terrain::Farmland {
        return Err(Refusal::Field);
    }
    if world.decor_at(i) || world.object_at(i) == Some(Object::Structure) || world.dug_at(i) {
        return Err(Refusal::Taken);
    }
    if world.object_at(i).is_some() || world.resource_at(i) != Resource::None {
        return Err(Refusal::Wild);
    }
    // A ramp may go: another comes where one is needed.
    let soft = matches!(
        land,
        Terrain::Grass | Terrain::Sand | Terrain::Forest | Terrain::Hills
    );
    if !soft || world.neighbors4(i).any(|n| world.bridge_at(n)) {
        return Err(Refusal::Ground);
    }
    let near = neighbors8(world, tile);
    if near.len() < 8 {
        return Err(Refusal::OffTheMap);
    }
    if near.iter().any(|&n| world.structure_at(n as usize)) {
        return Err(Refusal::Taken);
    }
    // Water lies level with its banks.
    let wet = |n: usize| world.terrain_at(n).is_water() || world.dug_at(n);
    let off = |n: usize| wet(n) && to.is_some_and(|to| world.level_at(n) != to);
    if near.iter().any(|&n| off(n as usize)) {
        return Err(Refusal::Ground);
    }
    Ok(())
}

/// The mark on `tile`, for the height `to`, asks for something that is done
/// or cannot be any more.
pub(crate) fn is_over(world: &World, tile: u32, to: Option<u8>) -> bool {
    let done = |to| world.level_at(tile as usize) == to;
    to.is_none_or(done) || ground_allows(world, tile, to).is_err()
}

impl SimState {
    /// The height digging brings `tile` to, if it is raised ground: at the
    /// edge of a step down, or on a mound. None where a pond would come.
    pub fn digs_down(&self, tile: u32) -> Option<u8> {
        let world = &self.world;
        let i = tile as usize;
        if i >= world.len() || world.terrain_at(i).is_water() || world.dug_at(i) {
            return None;
        }
        let level = |t: u32| world.level_at(t as usize);
        let is = level(tile);
        let to = is.checked_sub(1)?;
        let near = neighbors8(world, tile);
        // Beside water up here the water goes on: lower ground would let it
        // run out.
        let wet = |n: u32| {
            let i = n as usize;
            world.terrain_at(i).is_water()
                || world.dug_at(i)
                || self.land.mark_at(n) == Some(Job::Dig)
        };
        if near.iter().any(|&n| wet(n) && level(n) != to) {
            return None;
        }
        let lower = |&n: &u32| level(n) < is && !world.terrain_at(n as usize).is_water();
        if near.iter().any(lower) {
            return Some(to);
        }
        let mut mound = vec![tile];
        let mut next = 0;
        while let Some(&t) = mound.get(next) {
            next += 1;
            for n in world.neighbors4(t as usize).map(|n| n as u32) {
                if level(n) > is || mound.len() > MOUND {
                    return None;
                }
                if level(n) == is && !mound.contains(&n) {
                    mound.push(n);
                }
            }
        }
        (mound.len() <= MOUND).then_some(to)
    }

    /// What the ground on `tile` has to say against bringing it to `to`, or
    /// with None to any height. Quick, and says nothing about earth.
    pub fn ground_for_leveling(
        &self,
        tile: u32,
        to: Option<u8>,
        cfg: &SimConfig,
    ) -> Result<(), Refusal> {
        if chebyshev(self.world.width(), tile, self.camp.tile) > cfg.land.farthest {
            return Err(Refusal::TooFar);
        }
        ground_allows(&self.world, tile, to)?;
        if self.trade.takes_up(tile, self.tick) {
            return Err(Refusal::Taken);
        }
        // What is to be a pond needs its banks as they are.
        let level = |n: u32| self.world.level_at(n as usize);
        let pond = |n: u32| self.land.mark_at(n) == Some(Job::Dig);
        let near = neighbors8(&self.world, tile);
        if to.is_some_and(|to| near.iter().any(|&n| pond(n) && level(n) != to)) {
            return Err(Refusal::Ground);
        }
        Ok(())
    }

    /// Whether `tile` could be brought to the height `to` now.
    pub fn can_level(&mut self, tile: u32, to: u8, cfg: &SimConfig) -> Result<(), Refusal> {
        self.may_mark(tile, cfg)?;
        self.ground_for_leveling(tile, Some(to), cfg)?;
        let is = self.world.level_at(tile as usize);
        if to > TOP || to == is {
            return Err(Refusal::Nothing);
        }
        self.has_room_for_marks(cfg)
    }

    /// Ask for `tile` to be brought to the height `to`. It costs nothing but
    /// somebody's time.
    pub fn mark_level(&mut self, tile: u32, to: u8, cfg: &SimConfig) -> Result<(), Refusal> {
        self.can_level(tile, to, cfg)?;
        let steps = self.world.level_at(tile as usize).abs_diff(to);
        let rounds = cfg.land.dig_units.saturating_mul(steps);
        self.land.put(tile, Job::Level, rounds);
        self.land.heights.insert(tile, to);
        Ok(())
    }
}

/// Bring every piece to its height that is all worked, with `ready` the
/// marks that are and do not have to wait.
pub(crate) fn settle_pieces(s: &mut SimState, ready: &[u32], cfg: &SimConfig) {
    let mut left = ready.to_vec();
    while let Some(&first) = left.first() {
        let to = s.land.height_at(first);
        // All that touches it and goes to the same height.
        let mut piece = vec![first];
        let mut next = 0;
        while let Some(&t) = piece.get(next) {
            next += 1;
            for n in neighbors8(&s.world, t) {
                let same = s.land.mark_at(n) == Some(Job::Level) && s.land.height_at(n) == to;
                if same && !piece.contains(&n) {
                    piece.push(n);
                }
            }
        }
        piece.sort_unstable();
        left.retain(|t| piece.binary_search(t).is_err());
        let worked = piece.iter().all(|t| ready.binary_search(t).is_ok());
        let busy = |&t: &u32| s.is_stood_on(t) || s.trade.takes_up(t, s.tick);
        let Some(to) = to.filter(|_| worked && !piece.iter().any(busy)) else {
            continue;
        };
        if bring(s, &piece, to, cfg) {
            for t in piece {
                s.unmark(t);
            }
        } else {
            for t in piece {
                if crate::land::gives_up(&mut s.land, t) {
                    s.unmark(t);
                }
            }
        }
    }
}

/// Bring `piece` to the height `to`. False where that would shut somebody
/// in or take the town's room to grow.
fn bring(s: &mut SimState, piece: &[u32], to: u8, cfg: &SimConfig) -> bool {
    let change = |w: &mut World| {
        for &t in piece {
            let i = t as usize;
            w.set_level(i, to);
            if matches!(w.terrain_at(i), Terrain::Forest | Terrain::Hills) {
                w.set_terrain(i, Terrain::Grass);
            }
        }
    };
    let Ok(new) = s.try_land(piece, &[], change, cfg) else {
        return false;
    };
    s.world = new;
    for &t in piece {
        s.land.keep_clear(t);
    }
    true
}

/// After loading: the heights of what is marked, and what was leveled.
/// Before the world is validated.
pub(crate) fn restore(
    land: &mut Land,
    world: &mut World,
    heights: BTreeMap<u32, u8>,
    leveled: BTreeMap<u32, u8>,
) {
    land.heights = heights;
    land.match_heights();
    world.restore_leveled(leveled);
}
