//! The world as a grid of islands: the home island in the middle, new ones
//! around it, joined to it by sandbars.
//!
//! Each island is generated on its own (heights are ranked per island, so a
//! larger map would reshape the home island). The home island is the world
//! of the world's own seed, kept exactly as it was; the others come from
//! seeds derived from it. Sandbars are carved across open water: each island
//! beside the home island to the land the camp stands on, and each corner
//! island to the island above or below the home island in its column, so no
//! sandbar is a shortcut between two home tiles. Near the lines where
//! islands meet, the newer one is shaped so the land runs on across.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::config::WorldGenConfig;
use crate::path::tile_cost;
use crate::rng::SplitMix64;
use crate::terrain::{Resource, Terrain};
use crate::world::{Layers, World, WorldError};
use crate::worldgen;

/// Islands per side of the world.
pub const GRID: u32 = 3;

const REGION_SALT: u64 = 0x15_1A4D_5EED_0B0A;

/// The middle of the grid, where the home island sits.
pub const HOME: (u32, u32) = (GRID / 2, GRID / 2);

/// Which way a new island lies from home.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Side {
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
    NorthWest,
}

impl Side {
    pub fn name(self) -> &'static str {
        match self {
            Side::North => "north",
            Side::NorthEast => "northeast",
            Side::East => "east",
            Side::SouthEast => "southeast",
            Side::South => "south",
            Side::SouthWest => "southwest",
            Side::West => "west",
            Side::NorthWest => "northwest",
        }
    }

    /// The side the island at grid position `g` lies on; None for home.
    pub fn of(g: (u32, u32)) -> Option<Side> {
        use std::cmp::Ordering::{Equal, Greater, Less};
        match (g.0.cmp(&HOME.0), g.1.cmp(&HOME.1)) {
            (Equal, Equal) => None,
            (Equal, Less) => Some(Side::North),
            (Greater, Less) => Some(Side::NorthEast),
            (Greater, Equal) => Some(Side::East),
            (Greater, Greater) => Some(Side::SouthEast),
            (Equal, Greater) => Some(Side::South),
            (Less, Greater) => Some(Side::SouthWest),
            (Less, Equal) => Some(Side::West),
            (Less, Less) => Some(Side::NorthWest),
        }
    }
}

/// The seed of the island at grid position (`gx`, `gy`). The middle one is
/// the world's own seed, so the home island is the one a single-island world
/// of that seed would have.
pub fn region_seed(seed: u64, gx: u32, gy: u32) -> u64 {
    if (gx, gy) == HOME {
        return seed;
    }
    SplitMix64::new(seed ^ REGION_SALT ^ (u64::from(gy * GRID + gx) << 40)).next_u64()
}

/// The island a sandbar joins this one to: the home island for the four
/// beside it, else the island in the home island's column of its row.
fn joined_to(g: (u32, u32)) -> (u32, u32) {
    if g.0 == HOME.0 || g.1 == HOME.1 {
        HOME
    } else {
        (HOME.0, g.1)
    }
}

/// Open water a sandbar may cross (never a river).
fn open_water(t: Terrain) -> bool {
    matches!(t, Terrain::DeepWater | Terrain::ShallowWater)
}

/// Land a foot can stand on.
fn walkable(t: Terrain) -> bool {
    tile_cost(t).is_some() && t != Terrain::River
}

/// Put `home` (a one-island world) in the middle of a grid of islands,
/// generate the others from `seed`, and carve the sandbars. `camp` is the
/// camp's tile in `home`. Every island keeps its cuts through the woods, and
/// the home island is the only land known.
pub(crate) fn compose(
    home: &World,
    seed: u64,
    camp: u32,
    cfg: &WorldGenConfig,
) -> Result<World, WorldError> {
    let (rw, rh) = (home.width(), home.height());
    let (gw, gh) = (rw * GRID, rh * GRID);
    let n = (gw as usize) * (gh as usize);
    let origin = (rw * HOME.0, rh * HOME.1);
    let mut l = Layers {
        elevation: vec![0; n],
        moisture: vec![0; n],
        terrain: vec![Terrain::DeepWater; n],
        resource: vec![Resource::None; n],
        amount: vec![0; n],
        wood: vec![0; n],
    };
    let mut clear = vec![false; n];
    let mut known = vec![false; n];
    let island_cfg = WorldGenConfig {
        width: rw,
        height: rh,
        ..cfg.clone()
    };
    let at = |g: (u32, u32), x: u32, y: u32| ((g.1 * rh + y) * gw + g.0 * rw + x) as usize;
    for gy in 0..GRID {
        for gx in 0..GRID {
            let made;
            let island = if (gx, gy) == HOME {
                home
            } else {
                made = worldgen::generate(region_seed(seed, gx, gy), &island_cfg)?;
                &made
            };
            for i in 0..island.len() {
                let (x, y) = island.xy(i);
                let j = at((gx, gy), x, y);
                l.elevation[j] = island.elevation_at(i);
                l.moisture[j] = island.moisture_at(i);
                l.terrain[j] = island.terrain_at(i);
                l.resource[j] = island.resource_at(i);
                l.amount[j] = island.amount_at(i);
                l.wood[j] = island.wood_at(i);
                clear[j] = island.cut_at(i);
                known[j] = (gx, gy) == HOME;
            }
        }
    }

    meet_neighbors(&mut l, &mut clear, (rw, rh), cfg);

    // Land stretches, the camp's first, and each island's largest. Two
    // islands may share one, where their land meets.
    let mut land_of = vec![u32::MAX; n];
    let (cx, cy) = home.xy(camp as usize);
    let mut next = u32::from(flood(&l.terrain, gw, gh, at(HOME, cx, cy), 0, &mut land_of) > 0);
    for j in 0..n {
        if land_of[j] == u32::MAX && walkable(l.terrain[j]) {
            flood(&l.terrain, gw, gh, j, next, &mut land_of);
            next += 1;
        }
    }
    let mut largest = vec![u32::MAX; (GRID * GRID) as usize];
    for gy in 0..GRID {
        for gx in 0..GRID {
            let mut sizes = vec![0u32; next as usize];
            for y in 0..rh {
                for x in 0..rw {
                    if let Some(size) = sizes.get_mut(land_of[at((gx, gy), x, y)] as usize) {
                        *size += 1;
                    }
                }
            }
            let k = (gy * GRID + gx) as usize;
            largest[k] = (0..next)
                .filter(|&id| sizes[id as usize] > 0)
                .max_by_key(|&id| (sizes[id as usize], std::cmp::Reverse(id)))
                .unwrap_or(u32::MAX);
            if (gx, gy) == HOME && land_of[at(HOME, cx, cy)] == 0 {
                largest[k] = 0;
            }
        }
    }

    // The islands beside home first, so the corners can join them.
    let mut order: Vec<(u32, u32)> = (0..GRID * GRID)
        .map(|k| (k % GRID, k / GRID))
        .filter(|&g| g != HOME)
        .collect();
    order.sort_by_key(|&g| (joined_to(g) != HOME, g.1, g.0));
    for g in order {
        let to = joined_to(g);
        let (a, b) = (
            largest[(g.1 * GRID + g.0) as usize],
            largest[(to.1 * GRID + to.0) as usize],
        );
        if a == u32::MAX || b == u32::MAX || a == b {
            continue;
        }
        let bounds = (
            g.0.min(to.0) * rw,
            g.1.min(to.1) * rh,
            (g.0.max(to.0) + 1) * rw,
            (g.1.max(to.1) + 1) * rh,
        );
        let bar = crossing(&l.terrain, &land_of, gw, bounds, b, a);
        for (k, &j) in bar.iter().enumerate() {
            // Two tiles wide: the second beside each step, across its way.
            let along = bar.get(k + 1).or_else(|| k.checked_sub(1).map(|p| &bar[p]));
            let side = match along {
                Some(&o) if o.abs_diff(j) == 1 => j + gw as usize,
                _ => j + 1,
            };
            for t in [j, side] {
                if t < n && open_water(l.terrain[t]) {
                    l.terrain[t] = Terrain::Sand;
                    l.elevation[t] = cfg.sea_level;
                    l.resource[t] = Resource::None;
                    l.amount[t] = 0;
                    l.wood[t] = 0;
                }
            }
        }
    }
    World::assemble(gw, gh, l, origin, clear, known)
}

/// How far from the line between two islands the land is shaped to meet.
const SEAM: u32 = 28;

/// Each island is made on its own, so its coasts and woods would stop dead
/// at the line where its square meets the next. Near such a line, the island
/// further from home takes on its neighbor's heights and moisture, mirrored
/// in the line, and eases back to its own over [`SEAM`] tiles. The home
/// island never changes.
fn meet_neighbors(l: &mut Layers, clear: &mut [bool], (rw, rh): (u32, u32), cfg: &WorldGenConfig) {
    let gw = rw * GRID;
    let far = |g: (u32, u32)| g.0.abs_diff(HOME.0) + g.1.abs_diff(HOME.1);
    let mut order: Vec<(u32, u32)> = (0..GRID * GRID).map(|k| (k % GRID, k / GRID)).collect();
    order.sort_by_key(|&g| far(g));
    for g in order {
        // The neighbor nearer home to each side: -1, 1, or none.
        let toward = |at: u32, home: u32| match at.cmp(&home) {
            std::cmp::Ordering::Less => Some(true),
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Greater => Some(false),
        };
        // Tiles from the line, and the tile mirrored in it.
        let mirror = |after: bool, v: u32, size: u32, start: u32| {
            if after {
                (size - 1 - v, start + 2 * size - 1 - v)
            } else {
                (v, start - 1 - v)
            }
        };
        for y in 0..rh {
            for x in 0..rw {
                let (wx, wy) = (g.0 * rw + x, g.1 * rh + y);
                let j = (wy * gw + wx) as usize;
                let side = toward(g.0, HOME.0).map(|a| mirror(a, x, rw, g.0 * rw));
                let end = toward(g.1, HOME.1).map(|a| mirror(a, y, rh, g.1 * rh));
                let side = side.filter(|s| s.0 < SEAM).map(|s| (s.0, wy * gw + s.1));
                let end = end.filter(|e| e.0 < SEAM).map(|e| (e.0, e.1 * gw + wx));
                let shape = |layer: &[u8]| -> Option<u8> {
                    let of = |t: (u32, u32)| (t.0, u32::from(layer[t.1 as usize]));
                    let (d, theirs) = match (side.map(of), end.map(of)) {
                        (None, None) => return None,
                        (Some(a), None) | (None, Some(a)) => a,
                        // Near both lines, the nearer one counts for more.
                        (Some((da, a)), Some((db, b))) => {
                            let (pa, pb) = (2 * db + 1, 2 * da + 1);
                            (da.min(db), (a * pa + b * pb) / (pa + pb))
                        }
                    };
                    // 256 at the line, easing to 0 at `SEAM`.
                    let t = 256 * (SEAM - d) / SEAM;
                    let t = t * t * (768 - 2 * t) / 65_536;
                    Some(((u32::from(layer[j]) * (256 - t) + theirs * t) / 256) as u8)
                };
                let (Some(e), Some(m)) = (shape(&l.elevation), shape(&l.moisture)) else {
                    continue;
                };
                l.elevation[j] = e;
                l.moisture[j] = m;
                let (was, now) = (l.terrain[j], worldgen::classify(e, m, cfg));
                if was == now || (was == Terrain::River && !now.is_water()) {
                    continue;
                }
                l.terrain[j] = now;
                l.resource[j] = Resource::None;
                l.amount[j] = 0;
                l.wood[j] = if now == Terrain::Forest {
                    cfg.forest_wood
                } else {
                    0
                };
                clear[j] = false;
            }
        }
    }
}

/// Mark the walkable land 4-joined to `start` as stretch `id`; its size.
fn flood(terrain: &[Terrain], w: u32, h: u32, start: usize, id: u32, out: &mut [u32]) -> usize {
    if !walkable(terrain[start]) {
        return 0;
    }
    out[start] = id;
    let mut stack = vec![start];
    let mut size = 0;
    while let Some(i) = stack.pop() {
        size += 1;
        for j in around(i, w, h) {
            if out[j] == u32::MAX && walkable(terrain[j]) {
                out[j] = id;
                stack.push(j);
            }
        }
    }
    size
}

/// The 4 neighbors of tile `i` in a `w` x `h` grid.
fn around(i: usize, w: u32, h: u32) -> impl Iterator<Item = usize> {
    let (w, h) = (w as usize, h as usize);
    let (x, y) = (i % w, i / w);
    [
        (x > 0).then(|| i - 1),
        (x + 1 < w).then(|| i + 1),
        (y > 0).then(|| i - w),
        (y + 1 < h).then(|| i + w),
    ]
    .into_iter()
    .flatten()
}

/// The fewest open-water tiles, inside `bounds` (x0, y0, x1, y1), that join
/// land stretch `from` to land stretch `to`, in order from `from`. Empty
/// when no such way exists.
fn crossing(
    terrain: &[Terrain],
    land_of: &[u32],
    w: u32,
    bounds: (u32, u32, u32, u32),
    from: u32,
    to: u32,
) -> Vec<usize> {
    let h = (terrain.len() / w as usize) as u32;
    let inside = |i: usize| {
        let (x, y) = ((i % w as usize) as u32, (i / w as usize) as u32);
        x >= bounds.0 && y >= bounds.1 && x < bounds.2 && y < bounds.3
    };
    let touches = |i: usize, c: u32| around(i, w, h).any(|j| land_of[j] == c);
    let mut parent = vec![usize::MAX; terrain.len()];
    let mut queue = VecDeque::new();
    for y in bounds.1..bounds.3 {
        for x in bounds.0..bounds.2 {
            let i = (y * w + x) as usize;
            if open_water(terrain[i]) && touches(i, from) {
                parent[i] = i;
                queue.push_back(i);
            }
        }
    }
    while let Some(i) = queue.pop_front() {
        if touches(i, to) {
            let mut way = vec![i];
            let mut k = i;
            while parent[k] != k {
                k = parent[k];
                way.push(k);
            }
            way.reverse();
            return way;
        }
        for j in around(i, w, h) {
            if parent[j] == usize::MAX && inside(j) && open_water(terrain[j]) {
                parent[j] = i;
                queue.push_back(j);
            }
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corner_islands_join_the_island_in_their_row_beside_home() {
        assert_eq!(joined_to((1, 0)), HOME);
        assert_eq!(joined_to((0, 1)), HOME);
        assert_eq!(joined_to((0, 0)), (1, 0));
        assert_eq!(joined_to((2, 2)), (1, 2));
    }

    #[test]
    fn a_crossing_takes_the_fewest_water_tiles() {
        // Land at x = 0 and x = 5 of a 6 x 3 strip of water.
        let w = 6;
        let mut terrain = vec![Terrain::ShallowWater; 18];
        let mut land_of = vec![u32::MAX; 18];
        for y in 0..3 {
            terrain[y * 6] = Terrain::Grass;
            land_of[y * 6] = 0;
            terrain[y * 6 + 5] = Terrain::Grass;
            land_of[y * 6 + 5] = 1;
        }
        let way = crossing(&terrain, &land_of, w, (0, 0, 6, 3), 0, 1);
        assert_eq!(way.len(), 4, "{way:?}");
        assert!(way.windows(2).all(|p| p[0].abs_diff(p[1]) == 1));
    }
}
