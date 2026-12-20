//! The overseer: the unseen caretaker's wallet, and what it buys.
//! STUB for the RED run: nothing is earned, paid, or saved yet.

use serde::{Deserialize, Serialize};

use crate::terrain::{Resource, Terrain};

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct EconomyConfig {
    pub name: String,
    pub start: u32,
    pub cap: u32,
    pub village: u32,
    pub per_villager: u32,
    pub crops_per_sprig: u32,
    pub building: u32,
    pub bundle: u32,
    pub bundle_pays: u32,
    pub traveler: u32,
    pub gift: u32,
}

impl EconomyConfig {
    pub fn validate(&self) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    Village,
    Harvests,
    Crafts,
    Visitors,
    Gift,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger(Vec<(Source, u32)>);

impl Ledger {
    pub fn amount(&self, _: Source) -> u32 {
        0
    }
    pub fn total(&self) -> u32 {
        0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    pub id: u32,
    pub item: u16,
    pub tile: u32,
    pub turn: u8,
    pub paid: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LandBefore {
    pub tile: u32,
    pub elevation: u8,
    pub terrain: Terrain,
    pub resource: Resource,
    pub amount: u8,
    pub wood: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Edit {
    Placed { id: u32 },
    Moved { id: u32, tile: u32, turn: u8 },
    Removed(Placed),
    Land(Vec<LandBefore>),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Charm {
    pub score: u32,
    pub level: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Overseer {
    pub owned: Vec<u16>,
    pub placed: Vec<Placed>,
    pub next_placed_id: u32,
    pub journal: Vec<Edit>,
    pub charm: Charm,
}

impl Overseer {
    pub fn sprigs(&self) -> u32 {
        0
    }
    pub fn grant(&mut self, _points: u32, _cfg: &EconomyConfig) {}
    pub fn last_payday(&self) -> &Ledger {
        const { &Ledger(Vec::new()) }
    }
}
