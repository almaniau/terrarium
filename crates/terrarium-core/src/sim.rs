//! Fixed-step simulation state. One `step` = one sim tick (10 Hz by default).
//! Must stay deterministic: same seed + same inputs = same `hash()`.

use serde::{Deserialize, Serialize};

use crate::config::{EcologyConfig, SimConfig};
use crate::hash::Fnv64;
use crate::rng::SplitMix64;
use crate::terrain::Terrain;
use crate::world::{World, WorldError};
use crate::worldgen;

pub const TICKS_PER_SECOND: u32 = 10;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SimState {
    pub seed: u64,
    pub tick: u64,
    pub world: World,
    rng: SplitMix64,
}

impl SimState {
    pub fn new(seed: u64, cfg: &SimConfig) -> Result<Self, WorldError> {
        let world = worldgen::generate(seed, &cfg.worldgen)?;
        // Separate stream from worldgen so tuning worldgen does not shift
        // every later sim random draw for existing saves.
        let rng = SplitMix64::new(seed ^ 0x5133_D00D_0000_0001);
        Ok(Self {
            seed,
            tick: 0,
            world,
            rng,
        })
    }

    /// Re-check invariants and rebuild derived state after deserializing.
    pub fn validate(&mut self) -> Result<(), WorldError> {
        self.world.validate()
    }

    pub fn step(&mut self, cfg: &SimConfig) {
        self.tick += 1;
        ecology_step(&mut self.world, &mut self.rng, &cfg.ecology);
    }

    pub fn hash(&self) -> u64 {
        let mut h = Fnv64::new();
        h.u64(self.seed);
        h.u64(self.tick);
        h.u64(self.rng.state());
        self.world.hash_into(&mut h);
        h.finish()
    }
}

/// Forests slowly creep into adjacent moist grassland.
fn ecology_step(world: &mut World, rng: &mut SplitMix64, cfg: &EcologyConfig) {
    let n = world.len() as u32;
    for _ in 0..cfg.samples_per_tick {
        let i = rng.below(n) as usize;
        if world.terrain_at(i) != Terrain::Grass || world.moisture_at(i) < cfg.regrow_min_moisture {
            continue;
        }
        let near_forest = world
            .neighbors4(i)
            .any(|nb| world.terrain_at(nb) == Terrain::Forest);
        if near_forest && rng.chance_ppm(cfg.forest_spread_ppm) {
            world.set_terrain(i, Terrain::Forest);
        }
    }
}
