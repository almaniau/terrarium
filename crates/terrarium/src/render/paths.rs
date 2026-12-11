//! Worn paths (W1): desire lines from the camp to every building, the
//! shortest walkable route each, drawn as path ground. Cosmetic only: they
//! are found with a render-side pathfinder and never touch the sim.

use terrarium_core::World;
use terrarium_core::path::Pathfinder;

/// The worn path tiles (one flag per world tile) joining `camp` to each of
/// `buildings`. Diagonal steps are filled in so a path is joined edge to
/// edge, and no path tile lies on water. A building no route reaches gets
/// no path.
pub fn worn_paths(world: &World, camp: u32, buildings: &[u32], max_nodes: u32) -> Vec<bool> {
    let _ = (world, camp, buildings, max_nodes, Pathfinder::new(0, 0));
    todo!("W1: worn paths")
}

/// The worn paths for the town as it is now, found again only when the
/// camp moves or the set of buildings changes.
pub struct WornPaths {
    key: Option<u64>,
    /// One flag per world tile.
    pub on: Vec<bool>,
}

impl WornPaths {
    pub fn new(world: &World) -> WornPaths {
        WornPaths {
            key: None,
            on: vec![false; world.len()],
        }
    }

    /// Finds the paths again if the town changed; true if it did.
    pub fn update(&mut self, world: &World, camp: u32, buildings: &[u32], max_nodes: u32) -> bool {
        let _ = (world, camp, buildings, max_nodes, &mut self.key);
        todo!("W1: refresh the worn paths")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use terrarium_core::path::passable;
    use terrarium_core::worldgen::generate;
    use terrarium_core::{SimConfig, Terrain};

    fn world() -> World {
        generate(3, &SimConfig::embedded().unwrap().worldgen).unwrap()
    }

    /// A camp on open grass near the middle and five grass tiles around it.
    fn town(w: &World) -> (u32, Vec<u32>) {
        let (cx, cy) = (w.width() / 2, w.height() / 2);
        let grass = |x: u32, y: u32| w.terrain(x, y) == Terrain::Grass;
        let mut around = (0..40u32)
            .flat_map(|r| (0..=2 * r).map(move |k| (cx + k - r, cy - r)))
            .filter(|&(x, y)| grass(x, y));
        let (x, y) = around.next().expect("grass near the middle");
        let camp = w.idx(x, y) as u32;
        let mut buildings = Vec::new();
        for (dx, dy) in [(9i32, 2i32), (-7, 6), (3, -11), (-12, -4), (14, 12)] {
            let (bx, by) = ((x as i32 + dx) as u32, (y as i32 + dy) as u32);
            if passable(w, w.idx(bx, by) as u32) {
                buildings.push(w.idx(bx, by) as u32);
            }
        }
        assert!(buildings.len() >= 3, "too few buildings on land");
        (camp, buildings)
    }

    /// Tiles reachable from `from` over path tiles, stepping edge to edge.
    fn joined(w: &World, on: &[bool], from: u32) -> Vec<bool> {
        let mut seen = vec![false; on.len()];
        let mut q = VecDeque::from([from as usize]);
        seen[from as usize] = true;
        while let Some(i) = q.pop_front() {
            for n in w.neighbors4(i) {
                if on[n] && !seen[n] {
                    seen[n] = true;
                    q.push_back(n);
                }
            }
        }
        seen
    }

    #[test]
    fn paths_join_the_camp_to_every_building_over_land() {
        let w = world();
        let (camp, buildings) = town(&w);
        let on = worn_paths(&w, camp, &buildings, 20_000);
        assert!(on[camp as usize], "the camp is on the path");
        let reach = joined(&w, &on, camp);
        for &b in &buildings {
            assert!(
                reach[b as usize],
                "building at {b} is not joined edge to edge"
            );
        }
        for (i, &p) in on.iter().enumerate() {
            if p {
                assert!(!w.terrain_at(i).is_water(), "a path on water at {i}");
            }
        }
        let n = on.iter().filter(|&&p| p).count();
        assert!(n < 200, "paths cover too much: {n} tiles");
    }

    #[test]
    fn the_order_of_buildings_does_not_matter() {
        let w = world();
        let (camp, mut buildings) = town(&w);
        let a = worn_paths(&w, camp, &buildings, 20_000);
        buildings.reverse();
        assert_eq!(a, worn_paths(&w, camp, &buildings, 20_000));
    }

    #[test]
    fn a_building_no_route_reaches_gets_no_path() {
        let w = world();
        let (camp, mut buildings) = town(&w);
        let sea = (0..w.len())
            .find(|&i| w.terrain_at(i) == Terrain::DeepWater)
            .unwrap() as u32;
        let base = worn_paths(&w, camp, &buildings, 20_000);
        buildings.push(sea);
        assert_eq!(base, worn_paths(&w, camp, &buildings, 20_000));
        // No town at all: no paths.
        let none = worn_paths(&w, camp, &[], 20_000);
        assert!(none.iter().all(|&p| !p));
    }

    #[test]
    fn paths_are_found_again_only_when_the_town_changes() {
        let w = world();
        let (camp, buildings) = town(&w);
        let mut p = WornPaths::new(&w);
        assert!(
            p.update(&w, camp, &buildings[..2], 20_000),
            "the first look"
        );
        let first = p.on.clone();
        assert!(
            !p.update(&w, camp, &buildings[..2], 20_000),
            "nothing changed"
        );
        assert!(p.update(&w, camp, &buildings, 20_000), "a new building");
        assert_ne!(first, p.on);
        assert_eq!(p.on, worn_paths(&w, camp, &buildings, 20_000));
    }
}
