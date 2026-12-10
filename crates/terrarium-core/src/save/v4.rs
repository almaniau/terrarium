//! Frozen sim body of save format v4 (M4a: lineage and the chronicle, before
//! the settlement had a name and tier). Never edit this type: it must keep
//! decoding files that already exist on players' disks.
//!
//! Every field reuses a live type. Since v4 those types only gained enum
//! variants appended at the end (`Terrain::Farmland`, `Resource::Crop`,
//! `BuildingKind::{Farm, Storehouse, Well}`, chronicle events), which
//! postcard decodes from older files unchanged. If one of them ever changes
//! shape, freeze its v4 form here first.

use std::collections::VecDeque;

use serde::Deserialize;

use crate::ai::PathRequest;
use crate::camp::{Building, Camp};
use crate::chronicle::Chronicle;
use crate::rng::SplitMix64;
use crate::villager::Villager;
use crate::world::World;

#[derive(Deserialize)]
pub struct SimStateV4 {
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
}
