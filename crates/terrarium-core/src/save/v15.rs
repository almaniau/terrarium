//! Frozen finds block of save formats v12 to v15 (finds, digging, and
//! planting by hand). Never edit this type: it must keep decoding files that
//! already exist on players' disks.

use serde::Deserialize;

use crate::config::SimConfig;
use crate::finds::{Find, FindKind, Finds};
use crate::overseer::{Overseer, Source};

/// What planted Sprigs cost, and what they gave back when ripe.
const PLANTED: u32 = 20;
const GAVE: u32 = 40;

#[derive(Deserialize)]
struct TreasureV15 {
    tile: u32,
    dug: u8,
}

#[derive(Deserialize)]
struct PlantingV15 {
    _tile: u32,
    _day: i64,
}

#[derive(Deserialize)]
pub struct FindsV15 {
    day: Option<i64>,
    _favorite: Option<FindKind>,
    items: Vec<Find>,
    treasure: Option<TreasureV15>,
    plantings: Vec<PlantingV15>,
}

impl FindsV15 {
    /// What lies about stays, for villagers to find. A treasure that was dug
    /// at has paid already. Planted Sprigs are paid out in full, ripe or not.
    pub fn into_current(self, overseer: &mut Overseer, cfg: &SimConfig) -> Finds {
        for _ in &self.plantings {
            overseer.pay(Source::Plantings, GAVE, GAVE - PLANTED, &cfg.economy);
        }
        let buried = self.treasure.filter(|t| t.dug == 0).map(|t| t.tile);
        Finds::from_older(self.day, self.items, buried)
    }
}
