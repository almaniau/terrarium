//! Frozen sim body of save format v6 (M5a: the world clock, before the
//! mailbox). Never edit this type: it must keep decoding files that already
//! exist on players' disks.
//!
//! Every field reuses a live type, as in `v5`. If one of them ever changes
//! shape, freeze its v6 form here first. (`Chronicle`'s `Event` gained
//! variants in v7; appending variants keeps v6 chronicles decodable.)

use std::collections::VecDeque;

use serde::Deserialize;

use crate::ai::PathRequest;
use crate::camp::{Building, Camp};
use crate::chronicle::Chronicle;
use crate::rng::SplitMix64;
use crate::settlement::Settlement;
use crate::time::WorldClock;
use crate::villager::Villager;
use crate::world::World;

#[derive(Deserialize)]
pub struct SimStateV6 {
    pub seed: u64,
    pub tick: u64,
    pub world: World,
    pub rng: SplitMix64,
    pub villagers: Vec<Villager>,
    pub next_villager_id: u32,
    pub camp: Camp,
    pub buildings: Vec<Building>,
    pub next_building_id: u32,
    pub path_queue: VecDeque<PathRequest>,
    pub chronicle: Chronicle,
    pub settlement: Settlement,
    pub clock: WorldClock,
}
