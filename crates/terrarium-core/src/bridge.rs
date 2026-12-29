//! Bridges: the player picks one and a spot, and pays for it bit by bit.
//! Until then it is a site, and nobody crosses.
//!
//! A bridge is a placed thing like any other (`place`). It is two tiles wide
//! and as long as the water between its banks, so only the tile it begins on
//! is saved, and the ground at both ends stays as it is while it stands. Its
//! banks are on one level, and so is the water, unless that is the sea or a
//! brook, which lies at the bottom of its bed.

use crate::catalog::Thing;
use crate::config::SimConfig;
use crate::passage::{BRIDGE_EW, BRIDGE_NS, Object};
use crate::place::{Refusal, land_allows};
use crate::sim::SimState;
use crate::terrain::Terrain;
use crate::world::{Deck, World};

/// What a bridge covers, and where it stands.
pub(crate) struct Span {
    /// Every tile of it, the north-west one first.
    pub tiles: Vec<u32>,
    /// The two tiles at either end.
    banks: [u32; 4],
}

impl Span {
    /// The water and both banks are on one level.
    pub(crate) fn is_level(&self, world: &World) -> bool {
        let level = world.level_at(self.banks[0] as usize);
        let same = |&t: &u32| world.surface_at(t as usize) == level;
        self.tiles.iter().chain(&self.banks).all(same)
    }

    /// One end of it is on `side`.
    pub(crate) fn touches(&self, side: &[bool]) -> bool {
        self.banks.iter().any(|&t| side[t as usize])
    }
}

/// The two tiles abreast that are `k` tiles on from `tile`, or None beyond
/// the edge of the map. Turn 0 runs from west to east, 1 from north to south.
fn abreast(world: &World, tile: u32, turn: u8, k: i64) -> Option<[u32; 2]> {
    let (x, y) = world.xy(tile as usize);
    let at = |side: i64| {
        let (dx, dy) = if turn.is_multiple_of(2) {
            (k, side)
        } else {
            (side, k)
        };
        let (x, y) = (i64::from(x) + dx, i64::from(y) + dy);
        let on = x >= 0 && y >= 0 && x < world.width().into() && y < world.height().into();
        on.then(|| world.idx(x as u32, y as u32) as u32)
    };
    Some([at(0)?, at(1)?])
}

fn wet(world: &World, tiles: [u32; 2]) -> bool {
    let water = |&t: &u32| world.terrain_at(t as usize).is_water();
    tiles.iter().any(water)
}

/// From `tile` over the water to the other side, as far as `thing` goes.
pub(crate) fn span(world: &World, thing: &Thing, tile: u32, turn: u8) -> Result<Span, Refusal> {
    if tile as usize >= world.len() {
        return Err(Refusal::OffTheMap);
    }
    let at = |k: u32| abreast(world, tile, turn, i64::from(k)).ok_or(Refusal::OffTheMap);
    let near = abreast(world, tile, turn, -1).ok_or(Refusal::OffTheMap)?;
    if !wet(world, at(0)?) {
        return Err(Refusal::Dry);
    }
    if wet(world, near) {
        return Err(Refusal::TooWide);
    }
    let mut tiles = Vec::new();
    for k in 0..=thing.span {
        let next = at(k)?;
        if !wet(world, next) {
            // A notch in the bank is nothing to go over.
            let water = |t: &u32| world.terrain_at(*t as usize).is_water();
            if (0..2).any(|lane| !tiles.iter().skip(lane).step_by(2).any(water)) {
                return Err(Refusal::Dry);
            }
            return Ok(Span {
                tiles,
                banks: [near[0], near[1], next[0], next[1]],
            });
        }
        tiles.extend(next);
    }
    Err(Refusal::TooWide)
}

/// Somebody can walk onto a bridge from `bank`, or could once a wild tree is
/// out of the way.
fn bank_allows(world: &World, bank: u32) -> Result<(), Refusal> {
    let i = bank as usize;
    if !world.is_known(i) {
        return Err(Refusal::Unseen);
    }
    match world.object_at(i) {
        Some(Object::Structure) => return Err(Refusal::Taken),
        Some(Object::Tree) if world.growth_at(i).is_none() => {}
        Some(_) => return Err(Refusal::Wild),
        None => {}
    }
    if world.dug_at(i) {
        return Err(Refusal::Ground);
    }
    Ok(())
}

impl SimState {
    /// What the land has to say against `thing` there, if it goes over the
    /// water at all.
    pub(crate) fn judge_bridge(
        &self,
        thing: &Thing,
        tile: u32,
        turn: u8,
    ) -> Result<Vec<u32>, Refusal> {
        let world = &self.world;
        let Span { tiles, banks } = span(world, thing, tile, turn)?;
        let near = |t: u32| world.neighbors4(t as usize).any(|n| world.deck_at(n));
        if tiles.iter().any(|&t| world.deck_at(t as usize) || near(t)) {
            return Err(Refusal::Taken);
        }
        let level = world.level_at(banks[0] as usize);
        for &t in &tiles {
            let i = t as usize;
            if !world.is_known(i) {
                return Err(Refusal::Unseen);
            }
            if self.trade.takes_up(t, self.tick) {
                return Err(Refusal::Taken);
            }
            if world.terrain_at(i) == Terrain::DeepWater {
                return Err(Refusal::TooDeep);
            }
            if !world.terrain_at(i).is_water() {
                // Where a bank juts out into the water.
                land_allows(world, t)?;
            } else if !world.dug_at(i) && !world.river_at(i) {
                continue;
            }
            if world.surface_at(i) != level {
                return Err(Refusal::Uneven);
            }
        }
        for bank in banks {
            bank_allows(world, bank)?;
            if world.level_at(bank as usize) != level {
                return Err(Refusal::Uneven);
            }
        }
        Ok(tiles)
    }

    /// How many tiles of water `item`, a bridge, goes over from `tile`; none
    /// if it cannot span them.
    pub fn bridge_long(&self, item: u16, tile: u32, turn: u8, cfg: &SimConfig) -> Option<u8> {
        let thing = cfg.catalog.thing(item).filter(|t| t.span > 0)?;
        let over = span(&self.world, thing, tile, turn).ok()?;
        Some((over.tiles.len() / 2) as u8)
    }

    /// Where `item`, a bridge, begins to go over the water at `at`, and how it
    /// is turned: as asked for, or else the other way.
    pub fn bridge_spot(
        &mut self,
        item: u16,
        at: u32,
        turn: u8,
        cfg: &SimConfig,
    ) -> Option<(u32, u8)> {
        let thing = cfg.catalog.thing(item).filter(|t| t.span > 0)?;
        let world = &self.world;
        let mut all = Vec::new();
        for turn in [turn % 2, (turn + 1) % 2] {
            // `at` is on either lane.
            let beside = abreast(world, at, turn ^ 1, -1).map(|b| b[0]);
            for lane in [Some(at), beside].into_iter().flatten() {
                let begins = |&k: &i64| {
                    let is = abreast(world, lane, turn, -k).is_some_and(|t| wet(world, t));
                    let on = abreast(world, lane, turn, -k - 1);
                    is && on.is_none_or(|t| !wet(world, t))
                };
                let first = abreast(world, lane, turn, 0).filter(|&t| wet(world, t));
                let k = first.and_then(|_| (0..i64::from(thing.span)).find(begins));
                let start = k.and_then(|k| abreast(world, lane, turn, -k));
                if let Some([t, _]) = start
                    && span(world, thing, t, turn).is_ok()
                {
                    all.push((t, turn));
                }
            }
        }
        let fits = |&(t, turn): &(u32, u8)| self.judge_bridge(thing, t, turn).is_ok();
        all.iter().copied().find(fits).or(all.first().copied())
    }
}

pub(crate) fn deck_of(world: &World, tiles: &[u32], turn: u8, open: bool) -> Deck {
    let bank = abreast(world, tiles[0], turn, -1).map_or(tiles[0], |b| b[0]);
    Deck {
        way: if turn.is_multiple_of(2) {
            BRIDGE_EW
        } else {
            BRIDGE_NS
        },
        level: world.level_at(bank as usize),
        open,
    }
}
