//! Leveling (L3): ground is brought to a height the player picked, whatever
//! the land was like before.
//!
//! Marks and the work on them are those of `land`. Tiles marked for the same
//! height that touch are one piece, and all of it changes at once when all
//! of it is worked and nobody stands on it. Where nobody can get to the rest
//! of it, up on a mound, what is worked goes first, and so they come to the
//! next of it, from the rim inward. What is a ledge now takes stairs
//! (`stairs`), but where slopes come by themselves (`passage`). It takes time
//! and no earth, so anything can be built up anywhere.
//!
//! Water keeps its height whatever becomes of the ground beside it: next to
//! higher ground it lies at the foot of a ledge, and over lower ground it
//! falls (`water`).

use std::collections::{BTreeMap, BTreeSet};

use crate::camp::{self, chebyshev, neighbors8};
use crate::config::SimConfig;
use crate::land::{self, Job, Land};
use crate::passage::{self, Object};
use crate::place::{Loss, Refusal};
use crate::sim::SimState;
use crate::terrain::{Resource, Terrain};
use crate::world::World;

/// The highest land there is.
pub const TOP: u8 = passage::LEDGE_CUTS.len() as u8;

/// What the ground has to say against bringing `tile` to another height.
fn ground_allows(world: &World, tile: u32) -> Result<(), Refusal> {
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
    // A slope that came by itself may go: another comes where one is needed.
    let soft = matches!(
        land,
        Terrain::Grass | Terrain::Sand | Terrain::Forest | Terrain::Hills | Terrain::Mountain
    );
    if !soft || world.neighbors4(i).any(|n| world.deck_at(n)) {
        return Err(Refusal::Ground);
    }
    let near = neighbors8(world, tile);
    if near.len() < 8 {
        return Err(Refusal::OffTheMap);
    }
    if near.iter().any(|&n| world.structure_at(n as usize)) {
        return Err(Refusal::Taken);
    }
    Ok(())
}

/// The mark on `tile`, for the height `to`, asks for something that is done
/// or cannot be any more.
pub(crate) fn is_over(world: &World, tile: u32, to: Option<u8>) -> bool {
    let done = |to| world.level_at(tile as usize) == to;
    to.is_none_or(done) || ground_allows(world, tile).is_err()
}

impl SimState {
    /// What the ground on `tile` has to say against bringing it to another
    /// height. Quick.
    pub fn ground_for_leveling(&self, tile: u32, cfg: &SimConfig) -> Result<(), Refusal> {
        if chebyshev(self.world.width(), tile, self.camp.tile) > cfg.land.farthest {
            return Err(Refusal::TooFar);
        }
        ground_allows(&self.world, tile)?;
        if self.trade.takes_up(tile, self.tick) {
            return Err(Refusal::Taken);
        }
        Ok(())
    }

    /// Whether `tile` could be brought to the height `to` now.
    pub fn can_level(&mut self, tile: u32, to: u8, cfg: &SimConfig) -> Result<(), Refusal> {
        self.may_mark(tile, cfg)?;
        self.ground_for_leveling(tile, cfg)?;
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
    let mut left: BTreeSet<u32> = ready.iter().copied().collect();
    while let Some(&first) = left.first() {
        let to = s.land.height_at(first);
        // All that touches it and goes to the same height.
        let mut all = BTreeSet::from([first]);
        let mut next = vec![first];
        while let Some(t) = next.pop() {
            for n in neighbors8(&s.world, t) {
                // Only leveling has a height.
                if s.land.height_at(n) == to && all.insert(n) {
                    next.push(n);
                }
            }
        }
        left.retain(|t| !all.contains(t));
        let (piece, rest): (Vec<u32>, Vec<u32>) = all
            .into_iter()
            .partition(|t| ready.binary_search(t).is_ok());
        let worked = rest.is_empty() || nobody_gets_to(s, &rest);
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

/// All of `rest` is still to be worked, and nobody can get to any of it.
fn nobody_gets_to(s: &mut SimState, rest: &[u32]) -> bool {
    let from = camp::doorstep(&s.world, &s.camp);
    let (world, pf) = (&s.world, s.rt.pf.as_mut().expect("runtime initialized"));
    let waits = |t: &u32| s.land.is_worked(*t);
    !rest.iter().any(waits)
        && !rest
            .iter()
            .any(|&t| land::can_be_worked(world, pf, from, t))
}

/// Bring `piece` to the height `to`. False where that would shut somebody
/// in or take the town's room to grow.
fn bring(s: &mut SimState, piece: &[u32], to: u8, cfg: &SimConfig) -> bool {
    let change = |w: &mut World| {
        for &t in piece {
            let i = t as usize;
            w.set_level(i, to);
            if matches!(
                w.terrain_at(i),
                Terrain::Forest | Terrain::Hills | Terrain::Mountain
            ) {
                w.set_terrain(i, Terrain::Grass);
            }
        }
    };
    // Stairs lead up to it and down to it.
    let loss = if s.world.ways_are_built() {
        Loss::Land
    } else {
        Loss::Yard
    };
    let Ok(new) = s.try_land((piece, &[]), loss, change, cfg) else {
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
