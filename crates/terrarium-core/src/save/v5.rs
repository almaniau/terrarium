//! Frozen sim body of save format v5 (M4b: the settlement's name and tier,
//! before the world ran on the player's clock). Never edit this type: it
//! must keep decoding files that already exist on players' disks.
//!
//! Every field reuses a live type, as in `v4`. If one of them ever changes
//! shape, freeze its v5 form here first.

use std::collections::VecDeque;

use serde::Deserialize;

use crate::ai::PathRequest;
use crate::camp::{Building, Camp};
use crate::chronicle::Chronicle;
use crate::rng::SplitMix64;
use crate::settlement::Settlement;
use crate::villager::Villager;
use crate::world::World;

#[derive(Deserialize)]
pub struct SimStateV5 {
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
}
