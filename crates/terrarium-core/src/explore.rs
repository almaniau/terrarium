//! Exploring (explore and fog, P2): the known land grows as villagers make
//! trips to its edge, more of them as the town grows.

use serde::Deserialize;

/// Tunables from `data/explore.ron`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ExploreConfig {
    /// How far an explorer sees, in tiles.
    pub sight: u32,
    /// Tiles walked past the first edge before turning home.
    pub trip_tiles: u32,
    /// Villagers and finished buildings per daily trip.
    pub town_per_trip: u32,
    pub max_trips_per_day: u32,
}

/// Trips a day for a town of this size.
pub fn trips_per_day(_population: u32, _buildings: u32, _cfg: &ExploreConfig) -> u32 {
    0
}
