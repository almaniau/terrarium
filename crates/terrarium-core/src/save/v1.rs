//! Frozen save format v1 (written by M1). Never edit these types: they must
//! keep decoding files that already exist on players' disks.

use serde::Deserialize;

use crate::terrain::{Resource, Terrain};

#[derive(Deserialize, Clone, Copy)]
pub enum TerrainV1 {
    DeepWater,
    ShallowWater,
    River,
    Sand,
    Grass,
    Forest,
    Hills,
    Mountain,
}

#[derive(Deserialize, Clone, Copy)]
pub enum ResourceV1 {
    None,
    Berries,
    Stone,
    Clay,
    CopperOre,
    IronOre,
}

#[derive(Deserialize)]
pub struct WorldV1 {
    pub width: u32,
    pub height: u32,
    pub elevation: Vec<u8>,
    pub moisture: Vec<u8>,
    pub terrain: Vec<TerrainV1>,
    pub resource: Vec<ResourceV1>,
}

#[derive(Deserialize)]
pub struct SplitMix64V1 {
    pub state: u64,
}

#[derive(Deserialize)]
pub struct SimStateV1 {
    pub seed: u64,
    pub tick: u64,
    pub world: WorldV1,
    pub rng: SplitMix64V1,
}

#[derive(Deserialize)]
pub struct SaveV1 {
    pub saved_at_unix: u64,
    pub sim: SimStateV1,
}

impl From<TerrainV1> for Terrain {
    fn from(t: TerrainV1) -> Self {
        match t {
            TerrainV1::DeepWater => Terrain::DeepWater,
            TerrainV1::ShallowWater => Terrain::ShallowWater,
            TerrainV1::River => Terrain::River,
            TerrainV1::Sand => Terrain::Sand,
            TerrainV1::Grass => Terrain::Grass,
            TerrainV1::Forest => Terrain::Forest,
            TerrainV1::Hills => Terrain::Hills,
            TerrainV1::Mountain => Terrain::Mountain,
        }
    }
}

impl From<ResourceV1> for Resource {
    fn from(r: ResourceV1) -> Self {
        match r {
            ResourceV1::None => Resource::None,
            ResourceV1::Berries => Resource::Berries,
            ResourceV1::Stone => Resource::Stone,
            ResourceV1::Clay => Resource::Clay,
            ResourceV1::CopperOre => Resource::CopperOre,
            ResourceV1::IronOre => Resource::IronOre,
        }
    }
}
