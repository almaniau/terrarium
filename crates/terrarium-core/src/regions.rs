//! The world as a grid of islands: the home island in the middle, new ones
//! around it, joined to it by sandbars.

/// Islands per side of the world.
pub const GRID: u32 = 3;

/// The seed of the island at grid position (`gx`, `gy`). The middle one is
/// the world's own seed, so the home island is the one a single-island world
/// of that seed would have.
pub fn region_seed(seed: u64, gx: u32, gy: u32) -> u64 {
    let _ = (seed, gx, gy);
    todo!("region seeds")
}
