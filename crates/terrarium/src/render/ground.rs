//! The real world as ground for the cozy world kit (W1): terrain becomes kit
//! ground, the world's ledge levels (from the sim's `passage`, so what is
//! drawn is what blocks) become soft ledges, and worn paths become path
//! ground. Render only: nothing here feeds the sim or its hash.

use serde::Deserialize;
use terrarium_core::{CHUNK_SIZE, Terrain, World};

use super::paint::rocky;
use crate::art::kit::{Ground, GroundMap};

pub const GROUND_RON: &str = include_str!("../../../../data/art/ground.ron");

/// Tiles around a chunk whose look reaches into it: ledge faces, wobbly
/// edges, the shore's depth bands, and the canopies of trees standing just
/// below it.
pub const MARGIN: u32 = 3;

/// How the world is drawn, from `data/art/ground.ron`.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct GroundRules {
    /// Search budget for each worn path.
    pub path_nodes: u32,
    /// Seed for the kit's noise, the same for every chunk.
    pub seed: u64,
}

impl GroundRules {
    pub fn parse(text: &str) -> Result<GroundRules, String> {
        let r: GroundRules = ron::from_str(text).map_err(|e| format!("ground.ron: {e}"))?;
        if r.path_nodes == 0 {
            return Err("ground.ron: path_nodes must be above 0".into());
        }
        Ok(r)
    }

    pub fn embedded() -> GroundRules {
        GroundRules::parse(GROUND_RON).expect("data/art/ground.ron is valid")
    }
}

/// The kit ground a terrain is drawn as (before worn paths).
pub fn ground_of(t: Terrain) -> Ground {
    match t {
        Terrain::DeepWater => Ground::Deep,
        Terrain::ShallowWater | Terrain::River => Ground::Shallow,
        Terrain::Sand => Ground::Sand,
        Terrain::Grass | Terrain::Forest | Terrain::Hills => Ground::Grass,
        Terrain::Mountain => Ground::Rock,
        Terrain::Farmland => Ground::Soil,
    }
}

/// A block of the world's tiles as kit ground. Tiles outside the block
/// answer as its nearest edge tile.
pub struct WorldGround {
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    ground: Vec<Ground>,
    level: Vec<u8>,
    dug: Vec<bool>,
}

impl WorldGround {
    /// The `w` x `h` tiles from (`x0`, `y0`), with worn paths (`paths`, one
    /// flag per world tile) laid on land that is not tilled.
    pub fn new(
        world: &World,
        _rules: &GroundRules,
        paths: &[bool],
        x0: i32,
        y0: i32,
        w: i32,
        h: i32,
    ) -> WorldGround {
        let (ww, wh) = (world.width() as i32, world.height() as i32);
        let mut ground = Vec::with_capacity((w * h) as usize);
        let mut level = Vec::with_capacity((w * h) as usize);
        let mut dug = Vec::with_capacity((w * h) as usize);
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                let (tx, ty) = (x.clamp(0, ww - 1) as u32, y.clamp(0, wh - 1) as u32);
                let i = world.idx(tx, ty);
                let t = world.terrain_at(i);
                let worn = paths[i] && !t.is_water() && t != Terrain::Farmland;
                let pit = world.dug_at(i) && !t.is_water();
                ground.push(if pit {
                    Ground::Pit
                } else if worn {
                    Ground::Path
                } else {
                    ground_of(t)
                });
                // A bridge carries its banks' level, but the river under it
                // is drawn as water.
                dug.push(world.dug_at(i));
                let low = t.is_water() && !world.dug_at(i);
                level.push(if low { 0 } else { world.level_at(i) });
            }
        }
        WorldGround {
            x0,
            y0,
            w,
            h,
            ground,
            level,
            dug,
        }
    }

    /// The same ground, read with tile positions moved by (`dx`, `dy`).
    pub fn shifted(mut self, dx: i32, dy: i32) -> WorldGround {
        self.x0 += dx;
        self.y0 += dy;
        self
    }

    fn idx(&self, x: i32, y: i32) -> usize {
        let (x, y) = (
            (x - self.x0).clamp(0, self.w - 1),
            (y - self.y0).clamp(0, self.h - 1),
        );
        (y * self.w + x) as usize
    }
}

impl GroundMap for WorldGround {
    fn ground(&self, x: i32, y: i32) -> Ground {
        self.ground[self.idx(x, y)]
    }

    fn level(&self, x: i32, y: i32) -> u8 {
        self.level[self.idx(x, y)]
    }

    fn dug(&self, x: i32, y: i32) -> bool {
        self.dug[self.idx(x, y)]
    }
}

/// A digest of what a chunk's look depends on outside its own revision:
/// the terrain, elevation, and quarries within [`MARGIN`] tiles around it, and
/// the worn paths, ramps, and bridges on and around it (crossings move
/// when the land is reshaped anywhere, without touching the chunk). A crop growing inside a
/// neighbor does not change it; the land rising at its border does.
pub fn margin_key(world: &World, paths: &[bool], cx: u32, cy: u32) -> u64 {
    let (x0, y0) = (cx * CHUNK_SIZE, cy * CHUNK_SIZE);
    let (x1, y1) = (x0 + CHUNK_SIZE, y0 + CHUNK_SIZE);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |v: u64| h = (h ^ v).wrapping_mul(0x0000_0100_0000_01b3);
    for y in y0.saturating_sub(MARGIN)..(y1 + MARGIN).min(world.height()) {
        for x in x0.saturating_sub(MARGIN)..(x1 + MARGIN).min(world.width()) {
            let i = world.idx(x, y);
            let inside = (x0..x1).contains(&x) && (y0..y1).contains(&y);
            // Inside, the world's own revision covers terrain and height.
            if !inside {
                mix(world.terrain_at(i) as u64);
                mix(u64::from(world.elevation_at(i)));
                mix(u64::from(world.leveled_to(i).map_or(0, |l| l + 1)));
                // Quarries spill over the edge: their boulders and gravel.
                mix(u64::from(rocky(world.resource_at(i))));
                mix(u64::from(world.dug_at(i)));
            }
            mix(u64::from(paths[i]));
            mix(u64::from(world.crossing_at(i)));
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrarium_core::worldgen::generate;
    use terrarium_core::{Resource, SimConfig};

    fn world() -> World {
        generate(3, &SimConfig::embedded().unwrap().worldgen).unwrap()
    }

    #[test]
    fn the_embedded_rules_are_valid() {
        let r = GroundRules::embedded();
        assert!(r.path_nodes > 0);
    }

    #[test]
    fn bad_rules_are_named() {
        // Levels and tree density moved to the sim (`passage`), since they
        // decide where villagers can walk.
        let ok = "(path_nodes: 100, seed: 1)";
        assert!(GroundRules::parse(ok).is_ok());
        let blind = "(path_nodes: 0, seed: 1)";
        assert!(
            GroundRules::parse(blind)
                .unwrap_err()
                .contains("path_nodes")
        );
        assert!(GroundRules::parse("(levels: [1, 2, 3])").is_err());
    }

    #[test]
    fn terrain_becomes_kit_ground() {
        assert_eq!(ground_of(Terrain::DeepWater), Ground::Deep);
        assert_eq!(ground_of(Terrain::ShallowWater), Ground::Shallow);
        assert_eq!(ground_of(Terrain::River), Ground::Shallow);
        assert_eq!(ground_of(Terrain::Sand), Ground::Sand);
        assert_eq!(ground_of(Terrain::Grass), Ground::Grass);
        assert_eq!(ground_of(Terrain::Forest), Ground::Grass);
        assert_eq!(ground_of(Terrain::Hills), Ground::Grass);
        assert_eq!(ground_of(Terrain::Mountain), Ground::Rock);
        assert_eq!(ground_of(Terrain::Farmland), Ground::Soil);
    }

    fn first(w: &World, t: Terrain) -> (u32, u32) {
        (0..w.len())
            .map(|i| w.xy(i))
            .find(|&(x, y)| w.terrain(x, y) == t)
            .unwrap()
    }

    #[test]
    fn worn_paths_lie_on_land_but_never_on_water_or_fields() {
        let mut w = world();
        let rules = GroundRules::embedded();
        let mut paths = vec![true; w.len()];
        let (gx, gy) = first(&w, Terrain::Grass);
        let (sx, sy) = first(&w, Terrain::DeepWater);
        // Till one grass tile next to the probe, so a field is covered too.
        let (fx, fy) = (gx + 1, gy);
        w.set_terrain(w.idx(fx, fy), Terrain::Farmland);
        paths[w.idx(gx, gy + 1)] = false;
        let g = WorldGround::new(
            &w,
            &rules,
            &paths,
            0,
            0,
            w.width() as i32,
            w.height() as i32,
        );
        assert_eq!(g.ground(gx as i32, gy as i32), Ground::Path);
        assert_eq!(g.ground(sx as i32, sy as i32), Ground::Deep);
        assert_eq!(g.ground(fx as i32, fy as i32), Ground::Soil);
        let below = ground_of(w.terrain(gx, gy + 1));
        assert_eq!(g.ground(gx as i32, gy as i32 + 1), below);
    }

    #[test]
    fn a_block_answers_like_the_whole_world_and_clamps_outside() {
        let w = world();
        let rules = GroundRules::embedded();
        let paths = vec![false; w.len()];
        let all = WorldGround::new(
            &w,
            &rules,
            &paths,
            0,
            0,
            w.width() as i32,
            w.height() as i32,
        );
        let part = WorldGround::new(&w, &rules, &paths, 90, 100, 40, 30);
        for y in 100..130 {
            for x in 90..130 {
                assert_eq!(part.ground(x, y), all.ground(x, y), "({x}, {y})");
                assert_eq!(part.level(x, y), all.level(x, y), "({x}, {y})");
            }
        }
        assert_eq!(part.ground(80, 95), all.ground(90, 100));
        assert_eq!(all.ground(-5, -5), all.ground(0, 0));
    }

    #[test]
    fn levels_rise_with_the_land_and_water_lies_flat() {
        let w = world();
        let paths = vec![false; w.len()];
        let all = WorldGround::new(
            &w,
            &GroundRules::embedded(),
            &paths,
            0,
            0,
            w.width() as i32,
            w.height() as i32,
        );
        let mut sum = [0u64; 3];
        let mut n = [0u64; 3];
        for i in 0..w.len() {
            let (x, y) = w.xy(i);
            // A bridge stands at its banks' height; the river under it
            // lies flat like all water.
            let l = if w.bridge_at(i) { 0 } else { w.level_at(i) };
            assert!(l <= 3);
            assert_eq!(
                all.level(x as i32, y as i32),
                l,
                "the ground draws the world's level"
            );
            let t = w.terrain(x, y);
            if t.is_water() {
                assert_eq!(l, 0, "water at ({x}, {y}) is raised");
            }
            let k = match t {
                Terrain::Grass | Terrain::Forest => 0,
                Terrain::Hills => 1,
                Terrain::Mountain => 2,
                _ => continue,
            };
            sum[k] += u64::from(l);
            n[k] += 1;
        }
        let mean = |k: usize| sum[k] as f64 / n[k].max(1) as f64;
        assert!(
            mean(0) < mean(1) && mean(1) < mean(2),
            "{:?}",
            [mean(0), mean(1), mean(2)]
        );
        assert!(mean(2) > 2.0, "mountains stand tall: {}", mean(2));
    }

    #[test]
    fn a_quarry_across_the_border_changes_the_key_only_once_it_is_mined_out() {
        let mut w = world();
        let paths = vec![false; w.len()];
        let last = CHUNK_SIZE - 1;
        // Boulders lean and gravel runs over a chunk's edge, so stone up to
        // two tiles beyond it shows inside.
        let (i, cx, cy) = (0..w.len())
            .filter(|&i| w.resource_at(i) == Resource::Stone && w.amount_at(i) > 1)
            .find_map(|i| {
                let (x, y) = w.xy(i);
                let into = x % CHUNK_SIZE;
                let near = into < 2 && x > into;
                let far = into > last - 2 && x + 2 < w.width();
                let (cx, cy) = (x / CHUNK_SIZE, y / CHUNK_SIZE);
                near.then(|| (i, cx - 1, cy))
                    .or_else(|| (far && cx + 1 < w.chunks_x()).then_some((i, cx + 1, cy)))
            })
            .expect("stone beside a chunk's edge");
        let before = margin_key(&w, &paths, cx, cy);
        assert!(w.take_resource(i).is_some());
        assert_eq!(before, margin_key(&w, &paths, cx, cy), "one stone taken");
        while w.take_resource(i).is_some() {}
        assert_ne!(before, margin_key(&w, &paths, cx, cy), "mined out");
    }

    #[test]
    fn the_border_of_a_neighbor_changes_the_key_but_its_crops_do_not() {
        let mut w = world();
        let paths = vec![false; w.len()];
        let (cx, cy) = (w.chunks_x() / 2, w.chunks_y() / 2);
        let before = margin_key(&w, &paths, cx, cy);
        assert_eq!(before, margin_key(&w, &paths, cx, cy), "the key is stable");

        // A resource deep inside the chunk to the right is taken.
        let x0 = (cx + 1) * CHUNK_SIZE;
        let inner = (x0 + 8..x0 + 24)
            .flat_map(|x| (cy * CHUNK_SIZE + 8..cy * CHUNK_SIZE + 24).map(move |y| (x, y)))
            .find(|&(x, y)| w.resource_at(w.idx(x, y)) != Resource::None)
            .expect("a resource to take");
        w.take_resource(w.idx(inner.0, inner.1));
        assert_eq!(
            before,
            margin_key(&w, &paths, cx, cy),
            "a far change leaks in"
        );

        // The land rises on the first column of that neighbor.
        let edge = w.idx(x0, cy * CHUNK_SIZE + 5);
        let e = w.elevation_at(edge);
        w.set_elevation(edge, e.wrapping_add(40));
        let raised = margin_key(&w, &paths, cx, cy);
        assert_ne!(before, raised, "the border change is missed");

        // A worn path appears just outside the chunk.
        let mut paths = paths;
        paths[w.idx(cx * CHUNK_SIZE - 2, cy * CHUNK_SIZE + 9)] = true;
        assert_ne!(
            raised,
            margin_key(&w, &paths, cx, cy),
            "the new path is missed"
        );
    }
}
