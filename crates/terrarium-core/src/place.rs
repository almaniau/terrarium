//! Putting things from the shop into the world, moving them, taking them
//! away, and undoing it.
//!
//! Each of these is an input from the player, applied and paid at once. A
//! thing's `tile` is the north-west corner of what it stands on. What lies
//! flat only keeps the town from building, farming, or growing there; what
//! stands also blocks the way.

use crate::config::SimConfig;
use crate::overseer::Placed;
use crate::sim::SimState;

/// Why a thing cannot go somewhere, or an edit cannot be undone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Refusal {
    NotForSale,
    NotEnoughSprigs,
    OffTheMap,
    Unseen,
    Water,
    /// Hills, rock, or the end of a ramp or bridge, or not all on one level.
    Ground,
    Field,
    /// A tree, a bush, or a rock.
    Wild,
    /// A building, the fire, or another placed thing.
    Taken,
    /// The day's treasure, or a planting.
    Dug,
    Somebody,
    CutsOff,
    TownNeedsIt,
    Crowded,
    TooMany,
    NothingToUndo,
}

impl Refusal {
    pub fn message(self) -> &'static str {
        match self {
            Refusal::NotForSale => "That is not for sale today",
            Refusal::NotEnoughSprigs => "You have not saved up enough for that",
            Refusal::OffTheMap => "That is beyond the edge of the world",
            Refusal::Unseen => "Nobody has seen that land yet",
            Refusal::Water => "That would get wet",
            Refusal::Ground => "It needs level grass, sand, or forest floor",
            Refusal::Field => "Food grows there",
            Refusal::Wild => "Something grows or lies there",
            Refusal::Taken => "Something is in the way",
            Refusal::Dug => "Something is buried there",
            Refusal::Somebody => "Somebody is standing there",
            Refusal::CutsOff => "That would block somebody's way",
            Refusal::TownNeedsIt => "The town needs that spot to grow",
            Refusal::Crowded => "There is no room for more around here",
            Refusal::TooMany => "The world is full of things already",
            Refusal::NothingToUndo => "There is nothing to undo",
        }
    }
}

/// What `undo` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Undone {
    /// Taken away again, and this much paid back.
    Placed {
        item: u16,
        back: u32,
    },
    Moved {
        item: u16,
    },
    /// Put back, and this much paid again.
    Removed {
        item: u16,
        cost: u32,
    },
}

impl SimState {
    /// The placed thing standing or lying on `tile`.
    pub fn placed_at(&self, _tile: u32, _cfg: &SimConfig) -> Option<&Placed> {
        None
    }

    /// The tiles a placed thing covers.
    pub fn placed_tiles(&self, _p: &Placed, _cfg: &SimConfig) -> Vec<u32> {
        Vec::new()
    }

    /// Whether `item` could go on `tile` now, Sprigs aside. `moving` is the
    /// placed thing being moved there, if it is one.
    pub fn can_place(
        &mut self,
        _item: u16,
        _tile: u32,
        _turn: u8,
        _moving: Option<u32>,
        _cfg: &SimConfig,
    ) -> Result<(), Refusal> {
        Err(Refusal::NotForSale)
    }

    /// Buy a thing and put it down. Returns its id; takes nothing if refused.
    pub fn place(
        &mut self,
        _item: u16,
        _tile: u32,
        _turn: u8,
        _cfg: &SimConfig,
    ) -> Result<u32, Refusal> {
        Err(Refusal::NotForSale)
    }

    /// Move or turn a placed thing. Free.
    pub fn move_placed(
        &mut self,
        _id: u32,
        _tile: u32,
        _turn: u8,
        _cfg: &SimConfig,
    ) -> Result<(), Refusal> {
        Err(Refusal::NotForSale)
    }

    /// Take a placed thing away. Returns the Sprigs paid back: all of them.
    pub fn take_away(&mut self, _id: u32, _cfg: &SimConfig) -> Option<u32> {
        None
    }

    /// Undo the last placement, move, or removal that still can be.
    pub fn undo(&mut self, _cfg: &SimConfig) -> Result<Undone, Refusal> {
        Err(Refusal::NothingToUndo)
    }

    /// After loading: mark what is placed in the world. A thing the catalog
    /// no longer knows, or that cannot stand where it says, is paid back.
    pub(crate) fn settle_placed(&mut self, _cfg: &SimConfig) {}
}
