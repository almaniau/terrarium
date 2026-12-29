//! Ways the player has built: bridges over water (`bridge`) and stairs up
//! ledges (`stairs`). Each is a placed thing like any other (`place`), whose
//! site is free and which is paid for bit by bit. Until then nobody gets over
//! it; from then on it stays while somebody would be left on the wrong side.

use crate::catalog::Thing;
use crate::config::SimConfig;
use crate::overseer::Placed;
use crate::place::{Loss, Refusal, mark};
use crate::sim::SimState;
use crate::world::{Deck, Flight, World};

/// A way as it lies in the world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    /// A bridge over these tiles.
    Bridge(Vec<u32>, Deck),
    Stairs(Flight),
}

impl Way {
    fn open(&self) -> bool {
        match self {
            Way::Bridge(_, deck) => deck.open,
            Way::Stairs(flight) => flight.open,
        }
    }

    pub(crate) fn lay(&self, world: &mut World) {
        match self {
            Way::Bridge(tiles, deck) => world.lay_deck(tiles, *deck),
            Way::Stairs(flight) => world.lay_flight(*flight),
        }
    }

    pub(crate) fn lift(&self, world: &mut World) {
        match self {
            Way::Bridge(tiles, _) => world.lift_deck(tiles),
            Way::Stairs(flight) => world.lift_flight(*flight),
        }
    }
}

impl SimState {
    /// `thing` as it would lie on `tiles`, paid for or not.
    fn way_on(&self, thing: &Thing, tiles: &[u32], turn: u8, open: bool) -> Way {
        if thing.span > 0 {
            let deck = crate::bridge::deck_of(&self.world, tiles, turn, open);
            Way::Bridge(tiles.to_vec(), deck)
        } else {
            Way::Stairs(crate::stairs::flight_of(tiles, turn, open))
        }
    }

    /// The way that `p` is, if it is one.
    pub(crate) fn way_of(&self, p: &Placed, cfg: &SimConfig) -> Option<Way> {
        let thing = cfg.catalog.thing(p.item).filter(|t| t.is_way())?;
        let tiles = self.placed_tiles(p, cfg);
        let open = cfg.catalog.missing(p) == 0;
        (!tiles.is_empty()).then(|| self.way_on(thing, &tiles, p.turn, open))
    }

    fn judge_way(&self, thing: &Thing, tile: u32, turn: u8) -> Result<Vec<u32>, Refusal> {
        if thing.span > 0 {
            self.judge_bridge(thing, tile, turn)
        } else {
            self.judge_stairs(thing, tile, turn)
        }
    }

    /// `check`, for a way. The world is tried out with it in place and left
    /// exactly as it was.
    pub(crate) fn check_way(
        &mut self,
        thing: &Thing,
        (tile, turn): (u32, u8),
        moving: Option<u32>,
        again: bool,
        cfg: &SimConfig,
    ) -> Result<Vec<u32>, Refusal> {
        let placed = &self.overseer.placed;
        let others = placed.iter().filter(|p| Some(p.id) != moving);
        if !again && others.count() >= cfg.catalog.most as usize {
            return Err(Refusal::TooMany);
        }
        let old = placed.iter().find(|p| Some(p.id) == moving).cloned();
        let old = old.and_then(|p| Some((self.placed_tiles(&p, cfg), self.way_of(&p, cfg)?)));
        let Some((from, was)) = old else {
            return self.judge_way(thing, tile, turn);
        };
        if was.open() && self.is_busy(&from) {
            return Err(Refusal::Somebody);
        }
        let ways = was.open().then(|| (self.used_from(), self.walked()));
        let before = self.world.begin_trial();
        mark(&mut self.world, &from, None);
        was.lift(&mut self.world);
        let mut verdict = self.judge_way(thing, tile, turn);
        if let (Ok(to), Some((used, had))) = (&verdict, &ways) {
            let new = self.way_on(thing, to, turn, true);
            new.lay(&mut self.world);
            let has = self.walked();
            let shut = self.shut_out(&from, used, had, &has, Loss::Way, cfg);
            new.lift(&mut self.world);
            if shut {
                verdict = Err(Refusal::CutsOff);
            }
        }
        mark(&mut self.world, &from, Some(true));
        was.lay(&mut self.world);
        self.world.end_trial(before);
        verdict
    }

    /// Somebody is on one of `tiles`, or about to be.
    fn is_busy(&self, tiles: &[u32]) -> bool {
        let busy = |&t: &u32| self.is_stood_on(t) || self.trade.passes(t, self.tick);
        tiles.iter().any(busy)
    }

    /// Whether placed thing `id` can be taken away now. A finished way stays
    /// while somebody is on it, or while anybody, a building, or a field would
    /// be left on the wrong side.
    pub fn may_take_away(&mut self, id: u32, cfg: &SimConfig) -> Result<(), Refusal> {
        let p = self.overseer.placed.iter().find(|p| p.id == id).cloned();
        let p = p.ok_or(Refusal::NotForSale)?;
        let Some(way) = self.way_of(&p, cfg).filter(Way::open) else {
            return Ok(());
        };
        let tiles = self.placed_tiles(&p, cfg);
        self.sync_structures();
        if self.is_busy(&tiles) {
            return Err(Refusal::Somebody);
        }
        let (used, had) = (self.used_from(), self.walked());
        let before = self.world.begin_trial();
        way.lift(&mut self.world);
        let has = self.walked();
        let shut = self.shut_out(&tiles, &used, &had, &has, Loss::Way, cfg);
        way.lay(&mut self.world);
        self.world.end_trial(before);
        if shut {
            return Err(Refusal::CutsOff);
        }
        Ok(())
    }
}
