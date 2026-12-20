//! Frozen player block of save formats v3 to v10 (influence, before Sprigs).
//! Never edit this type: it must keep decoding files that already exist on
//! players' disks.
//!
//! The rest of those bodies is frozen in `v2` to `v7`, or still has its live
//! shape. If `Command` or `Effect` ever change shape, freeze them here first.

use serde::Deserialize;

use crate::overseer::Overseer;
use crate::player::{Command, Effect, POWERS, PlayerState};

#[derive(Deserialize)]
pub struct PlayerStateV10 {
    influence_milli: u32,
    _regen_acc: u32,
    pending: Vec<(u32, Command)>,
    next_serial: u32,
    ready_at: [u64; POWERS.len()],
    effects: Vec<Effect>,
}

impl PlayerStateV10 {
    /// Influence becomes Sprigs, one for one (whole points, as it was shown).
    pub fn into_current(self) -> (PlayerState, Overseer) {
        (
            PlayerState::from_parts(self.pending, self.next_serial, self.ready_at, self.effects),
            Overseer::with_wallet(self.influence_milli / 1000),
        )
    }
}
