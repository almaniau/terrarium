//! Terrarium simulation core. No windowing or rendering dependencies, so it
//! runs headless for tests, benchmarks, and offline catch-up.

pub mod ai;
pub mod away;
pub mod bridge;
pub mod build;
pub mod camp;
pub mod catalog;
pub mod chronicle;
pub mod config;
pub mod explore;
pub mod finds;
pub mod gather;
pub mod hash;
pub mod homes;
pub mod land;
pub mod level;
pub mod life;
pub mod neighbors;
pub mod notes;
pub mod overseer;
pub mod passage;
pub mod path;
pub mod people;
pub mod place;
pub mod player;
pub mod regions;
pub mod rivers;
pub mod rng;
pub mod save;
pub mod settlement;
pub mod showers;
pub mod sim;
pub mod spatial;
pub mod terrain;
pub mod time;
pub mod trade;
pub mod troubles;
pub mod villager;
pub mod visitors;
pub mod water;
pub mod world;
pub mod worldgen;

pub use config::{EcologyConfig, SimConfig, WorldGenConfig};
pub use sim::SimState;
pub use terrain::{Resource, Terrain};
pub use world::{CHUNK_SIZE, World};
