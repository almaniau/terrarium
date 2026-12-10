//! Frozen sim body of save formats v2 (M2) and v3 (M3, which appended the
//! player block after this body). Never edit these types: they must keep
//! decoding files that already exist on players' disks.
//!
//! Fields whose types have not changed since v2 reuse the live types
//! (`World`, `Camp`, `Building`, `Task`, `PathRequest`, ...). If one of those
//! ever changes shape, freeze its v2 form here first.

use std::collections::VecDeque;

use serde::Deserialize;

use crate::ai::{PathRequest, Task};
use crate::camp::{Building, Camp};
use crate::rng::SplitMix64;
use crate::villager::{Good, Trait, Villager};
use crate::world::World;

#[derive(Deserialize)]
pub struct VillagerV2 {
    pub id: u32,
    pub name: String,
    pub traits: Vec<Trait>,
    pub age_days_at_spawn: u32,
    pub spawn_tick: u64,
    pub needs: [u32; 4],
    pub tile: u32,
    pub next: Option<u32>,
    pub progress: u32,
    pub path: Vec<u32>,
    pub task: Task,
    pub carrying: Option<(Good, u8)>,
    pub home: Option<u32>,
    pub sleeping: bool,
    pub failed_targets: Vec<u32>,
}

#[derive(Deserialize)]
pub struct SimStateV2 {
    pub seed: u64,
    pub tick: u64,
    pub world: World,
    pub rng: SplitMix64,
    pub villagers: Vec<VillagerV2>,
    pub next_villager_id: u32,
    pub camp: Camp,
    pub buildings: Vec<Building>,
    pub next_building_id: u32,
    pub path_queue: VecDeque<PathRequest>,
}

impl From<VillagerV2> for Villager {
    fn from(o: VillagerV2) -> Self {
        Villager {
            id: o.id,
            name: o.name,
            traits: o.traits,
            age_days_at_spawn: o.age_days_at_spawn,
            spawn_tick: o.spawn_tick,
            needs: o.needs,
            tile: o.tile,
            next: o.next,
            progress: o.progress,
            path: o.path,
            task: o.task,
            carrying: o.carrying,
            home: o.home,
            sleeping: o.sleeping,
            failed_targets: o.failed_targets,
            prev_fp: (0, 0),
            parents: [None, None],
            partner: None,
            children: 0,
            hungry_ticks: 0,
            affinity: Vec::new(),
            birth_ready_tick: 0,
        }
    }
}
