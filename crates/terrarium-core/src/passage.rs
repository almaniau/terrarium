//! Where feet can go: the land's ledges and the ramps up them, rivers and
//! the bridges over them, and the things that stand on a tile (trees,
//! boulders, bushes, buildings) that nobody walks through.
//!
//! Everything here is derived from the saved layers (and the buildings),
//! so it is rebuilt after a load and never saved or hashed. The render
//! reads the same answers, so what is drawn is what blocks.

use crate::world::World;

/// Smoothed elevation at which the land steps up a level.
pub const LEDGE_CUTS: [u8; 3] = [160, 212, 240];
/// Percent of wooded forest tiles that hold a tree; the rest is open
/// forest floor.
pub const TREE_PCT: u32 = 70;
/// Extra ramps and bridges keep about this many tiles apart.
pub const SPACING: u32 = 16;
/// The longest run of river a bridge spans.
pub const MAX_BRIDGE: u32 = 3;

/// Crossing bits per tile: a bridge (running north-south or east-west), or
/// a ramp to the neighbor on that side.
pub const BRIDGE_NS: u8 = 1;
pub const BRIDGE_EW: u8 = 1 << 1;
pub const RAMP_N: u8 = 1 << 2;
pub const RAMP_E: u8 = 1 << 3;
pub const RAMP_S: u8 = 1 << 4;
pub const RAMP_W: u8 = 1 << 5;

/// A stable per-tile hash (shared with the render, which places and dresses
/// trees by it).
pub fn tile_hash(x: u32, y: u32) -> u32 {
    let mut h = x.wrapping_mul(0x8DA6_B343) ^ y.wrapping_mul(0xD816_3841);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^ (h >> 15)
}

/// Something standing on a tile that blocks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Object {
    Tree,
    /// Stone or ore.
    Boulder,
    /// A berry bush, picked or not.
    Bush,
    /// A building, a building site, or the campfire.
    Structure,
}

/// The derived walking layers.
#[derive(Clone, Debug, Default)]
pub struct Passage {
    /// 0..=3 per tile; water is 0.
    pub level: Vec<u8>,
    /// Crossing bits per tile.
    pub cross: Vec<u8>,
}

/// Levels, ramps, and bridges for `world`, joining every stretch of land
/// that could be walked to before ledges and rivers blocked the way.
pub fn compute(_world: &World) -> Passage {
    todo!("W1b: passage layers")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SimConfig;
    use crate::path::{passable, step_cost, tile_cost};
    use crate::terrain::{Resource, Terrain};
    use crate::world::{Layers, World};
    use crate::worldgen;
    use std::collections::VecDeque;

    fn world(w: u32, h: u32, f: impl Fn(u32, u32) -> (u8, Terrain)) -> World {
        let n = (w * h) as usize;
        let mut l = Layers {
            elevation: vec![128; n],
            moisture: vec![128; n],
            terrain: vec![Terrain::Grass; n],
            resource: vec![Resource::None; n],
            amount: vec![0; n],
            wood: vec![0; n],
        };
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                let (e, t) = f(x, y);
                l.elevation[i] = e;
                l.terrain[i] = t;
                if t == Terrain::Forest {
                    l.wood[i] = 4;
                }
            }
        }
        World::new(w, h, l).unwrap()
    }

    /// Low land to the west, one level up to the east of x = 32.
    fn ledge() -> World {
        world(64, 64, |x, _| {
            (if x < 32 { 150 } else { 180 }, Terrain::Grass)
        })
    }

    /// Flat land split by a river running down column 32.
    fn river() -> World {
        world(64, 64, |x, _| {
            (
                128,
                if x == 32 {
                    Terrain::River
                } else {
                    Terrain::Grass
                },
            )
        })
    }

    fn bfs(w: &World, from: usize, step: impl Fn(usize, usize) -> bool) -> Vec<bool> {
        let mut seen = vec![false; w.len()];
        let mut q = VecDeque::from([from]);
        seen[from] = true;
        let (ww, wh) = (w.width() as i64, w.height() as i64);
        while let Some(i) = q.pop_front() {
            let (x, y) = (i as i64 % ww, i as i64 / ww);
            for (dx, dy) in [
                (0, -1),
                (1, 0),
                (0, 1),
                (-1, 0),
                (1, -1),
                (1, 1),
                (-1, 1),
                (-1, -1),
            ] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= ww || ny >= wh {
                    continue;
                }
                let n = (ny * ww + nx) as usize;
                if !seen[n] && step(i, n) {
                    seen[n] = true;
                    q.push_back(n);
                }
            }
        }
        seen
    }

    #[test]
    fn levels_follow_the_smoothed_height_and_water_lies_at_zero() {
        let w = world(32, 32, |x, y| match (x, y) {
            (0..8, _) => (100, Terrain::ShallowWater),
            (8..16, _) => (150, Terrain::Grass),
            (16..24, _) => (220, Terrain::Hills),
            _ => (250, Terrain::Mountain),
        });
        assert_eq!(w.level_at(w.idx(3, 5)), 0, "water");
        assert_eq!(w.level_at(w.idx(12, 5)), 0, "below the first cut");
        assert_eq!(w.level_at(w.idx(20, 5)), 2, "220 is past two cuts");
        assert_eq!(w.level_at(w.idx(28, 5)), 3);
        // Smoothed over the 3x3 around it: half 150, half 220 rounds down.
        let edge = w.level_at(w.idx(16, 5));
        assert!((1..=2).contains(&edge), "the edge is in between: {edge}");
    }

    #[test]
    fn trees_stand_on_most_wooded_forest_tiles_and_nowhere_else() {
        let mut w = world(64, 64, |x, _| {
            (
                128,
                if x < 32 {
                    Terrain::Forest
                } else {
                    Terrain::Grass
                },
            )
        });
        let trees = (0..w.len()).filter(|&i| w.tree_at(i)).count();
        assert!(
            (32 * 64 * 60 / 100..=32 * 64 * 80 / 100).contains(&trees),
            "about {TREE_PCT}% of the forest: {trees}"
        );
        assert!(
            (0..w.len())
                .filter(|&i| w.xy(i).0 >= 32)
                .all(|i| !w.tree_at(i))
        );
        // Felled to the last chop, the tree is gone.
        let t = (0..w.len()).find(|&i| w.tree_at(i)).unwrap();
        while w.chop(t) {}
        assert!(!w.tree_at(t));
    }

    #[test]
    fn trees_boulders_bushes_and_buildings_block_but_crops_clay_and_forest_floor_do_not() {
        let mut w = world(32, 32, |x, _| {
            (
                128,
                if x < 8 {
                    Terrain::Forest
                } else {
                    Terrain::Grass
                },
            )
        });
        let tree = (0..w.len()).find(|&i| w.tree_at(i)).unwrap();
        let floor = (0..w.len())
            .find(|&i| w.terrain_at(i) == Terrain::Forest && !w.tree_at(i))
            .unwrap();
        assert_eq!(w.object_at(tree), Some(Object::Tree));
        assert_eq!(w.object_at(floor), None);
        assert!(!passable(&w, tree as u32));
        assert!(passable(&w, floor as u32));

        let put = |w: &mut World, x: u32, r: Resource, n: u8| {
            let i = w.idx(x, 20);
            w.set_resource_for_test(i, r, n);
            i
        };
        let stone = put(&mut w, 10, Resource::Stone, 3);
        let ore = put(&mut w, 11, Resource::IronOre, 3);
        let bush = put(&mut w, 12, Resource::Berries, 0);
        let crop = put(&mut w, 13, Resource::Crop, 4);
        let clay = put(&mut w, 14, Resource::Clay, 4);
        assert_eq!(w.object_at(stone), Some(Object::Boulder));
        assert_eq!(w.object_at(ore), Some(Object::Boulder));
        assert_eq!(
            w.object_at(bush),
            Some(Object::Bush),
            "a picked bush still stands"
        );
        assert_eq!(w.object_at(crop), None);
        assert_eq!(w.object_at(clay), None);

        let hut = w.idx(20, 20);
        w.set_structure(hut, true);
        assert_eq!(w.object_at(hut), Some(Object::Structure));
        assert!(!passable(&w, hut as u32));
        w.set_structure(hut, false);
        assert!(passable(&w, hut as u32));
    }

    #[test]
    fn rivers_are_crossed_only_on_bridges() {
        let w = river();
        let bridges: Vec<usize> = (0..w.len()).filter(|&i| w.bridge_at(i)).collect();
        assert!(!bridges.is_empty(), "the two banks are joined");
        assert!(
            bridges.len() <= 64 / SPACING as usize + 1,
            "not crowded: {}",
            bridges.len()
        );
        for i in 0..w.len() {
            let on_river = w.terrain_at(i) == Terrain::River;
            assert_eq!(
                passable(&w, i as u32),
                !on_river || w.bridge_at(i),
                "tile {:?}",
                w.xy(i)
            );
        }
        let b = bridges[0];
        assert_eq!(
            w.crossing_at(b) & BRIDGE_EW,
            BRIDGE_EW,
            "it runs across the river"
        );
        let (x, y) = w.xy(b);
        assert!(step_cost(&w, w.idx(x - 1, y) as u32, b as u32).is_some());
        assert!(step_cost(&w, b as u32, w.idx(x + 1, y) as u32).is_some());
    }

    #[test]
    fn ledges_are_climbed_only_on_ramps() {
        let w = ledge();
        let mut ramps = 0;
        for y in 0..64 {
            for x in 0..63 {
                let (a, b) = (w.idx(x, y), w.idx(x + 1, y));
                let differ = w.level_at(a) != w.level_at(b);
                let open = step_cost(&w, a as u32, b as u32).is_some();
                if differ {
                    assert_eq!(open, w.ramp_between(a, b), "at {x},{y}");
                    ramps += usize::from(open);
                } else {
                    assert!(open);
                }
            }
        }
        assert!(ramps >= 1, "the levels are joined");
        assert!(ramps <= 64 / SPACING as usize + 1, "not crowded: {ramps}");
        // Diagonal steps never change level.
        for y in 1..63 {
            for x in 1..63 {
                let a = w.idx(x, y);
                for (dx, dy) in [(1i32, 1i32), (1, -1)] {
                    let b = w.idx((x as i32 + dx) as u32, (y as i32 + dy) as u32);
                    if w.level_at(a) != w.level_at(b) {
                        assert!(step_cost(&w, a as u32, b as u32).is_none());
                    }
                }
            }
        }
    }

    #[test]
    fn every_place_that_could_be_walked_to_still_can() {
        let cfg = SimConfig::embedded().unwrap();
        for seed in [1, 3, 7] {
            let w = worldgen::generate(seed, &cfg.worldgen).unwrap();
            let land = |i: usize| {
                tile_cost(w.terrain_at(i)).is_some() && w.terrain_at(i) != Terrain::River
            };
            // Start on the biggest stretch of land near the middle.
            let start = (0..w.len())
                .filter(|&i| land(i))
                .min_by_key(|&i| {
                    let (x, y) = w.xy(i);
                    x.abs_diff(w.width() / 2) + y.abs_diff(w.height() / 2)
                })
                .unwrap();
            // Before: anything but open water, rivers waded, no ledges.
            let old = bfs(&w, start, |_, n| tile_cost(w.terrain_at(n)).is_some());
            // Now: ledges by ramps, rivers by bridges; things standing on
            // tiles come and go, so they are not counted here.
            let new = bfs(&w, start, |a, n| w.step_ok(a, n));
            let lost: Vec<_> = (0..w.len())
                .filter(|&i| old[i] && land(i) && !new[i])
                .collect();
            assert!(
                lost.is_empty(),
                "seed {seed}: {} tiles cut off, e.g. {:?}",
                lost.len(),
                w.xy(lost[0])
            );
        }
    }

    #[test]
    fn crossings_avoid_trees_and_rocks_where_they_can() {
        let w = world(64, 64, |x, y| {
            let t = if x == 32 {
                Terrain::River
            } else if y < 40 && (30..35).contains(&x) {
                Terrain::Forest
            } else {
                Terrain::Grass
            };
            (128, t)
        });
        for i in (0..w.len()).filter(|&i| w.bridge_at(i)) {
            let (x, y) = w.xy(i);
            for end in [w.idx(x - 1, y), w.idx(x + 1, y)] {
                assert!(
                    w.object_at(end).is_none(),
                    "bridge at {x},{y} ends in a tree"
                );
            }
        }
    }

    #[test]
    fn changes_to_the_way_are_counted() {
        let mut w = world(32, 32, |x, _| {
            (
                128,
                if x < 8 {
                    Terrain::Forest
                } else {
                    Terrain::Grass
                },
            )
        });
        let t = (0..w.len()).find(|&i| w.tree_at(i)).unwrap();
        let r0 = w.passage_rev();
        w.chop(t);
        assert_eq!(
            w.passage_rev(),
            r0,
            "a chop that leaves the tree changes nothing"
        );
        while w.chop(t) {}
        assert!(w.passage_rev() > r0, "a felled tree opens the way");
        let r1 = w.passage_rev();
        w.set_structure(w.idx(20, 20), true);
        assert!(w.passage_rev() > r1, "a new building closes it");
    }

    #[test]
    fn the_hash_is_the_renders_tree_hash() {
        // Pinned so the render and the sim agree on where trees stand.
        assert_eq!(tile_hash(0, 0), 0);
        assert_eq!(tile_hash(3, 7), {
            let mut h = 3u32.wrapping_mul(0x8DA6_B343) ^ 7u32.wrapping_mul(0xD816_3841);
            h ^= h >> 13;
            h = h.wrapping_mul(0x5BD1_E995);
            h ^ (h >> 15)
        });
    }
}
