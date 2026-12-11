//! Worn paths (W1): desire lines from the camp to every building, drawn as
//! path ground. Cosmetic only: they are found by a render-side search and
//! never touch the sim or its hash.
//!
//! Each route is the cheapest walk the villagers themselves could take
//! (around trees, rocks, and buildings, over rivers only on bridges, up
//! ledges only on ramps), stepping edge to edge. Buildings are
//! joined nearest-first, in tile order on ties, and tiles already worn cost
//! less, so later routes merge into earlier ones like real desire lines.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use terrarium_core::World;
use terrarium_core::path::{passable, tile_cost};

/// Walking a worn tile costs this many tenths of walking it fresh.
const WORN_TENTHS: u32 = 6;

/// The worn path tiles (one flag per world tile) joining `camp` to each of
/// `buildings`, edge to edge and never on water. A building no route
/// reaches (or none within `max_nodes` searched tiles) gets no path.
pub fn worn_paths(world: &World, camp: u32, buildings: &[u32], max_nodes: u32) -> Vec<bool> {
    let mut on = vec![false; world.len()];
    let w = world.width();
    let dist = |t: u32| (t % w).abs_diff(camp % w) + (t / w).abs_diff(camp / w);
    let mut order: Vec<u32> = buildings.to_vec();
    order.sort_by_key(|&t| (dist(t), t));
    order.dedup();
    for b in order {
        if let Some(route) = route(world, &on, camp, b, max_nodes) {
            for t in route {
                on[t as usize] = true;
            }
        }
    }
    on
}

/// What it costs to step onto a tile, or None where nobody can stand (the
/// route's own ends excepted: the camp and the building it joins).
fn cost(world: &World, worn: &[bool], i: usize, end: bool) -> Option<u32> {
    if !end && !passable(world, i as u32) {
        return None;
    }
    let t = world.terrain_at(i);
    let c = if world.bridge_at(i) {
        tile_cost(terrarium_core::Terrain::Grass)?
    } else {
        tile_cost(t)?
    };
    if t.is_water() && !world.bridge_at(i) {
        return None;
    }
    Some(if worn[i] { c * WORN_TENTHS / 10 } else { c })
}

/// The cheapest 4-connected walk from `from` to `to` over land, both ends
/// included (A* with a Manhattan bound). Among equally cheap walks it
/// keeps nearest the straight line, so a path steps diagonally like a
/// trodden line rather than turning one sharp corner; then by tile index.
fn route(world: &World, worn: &[bool], from: u32, to: u32, max_nodes: u32) -> Option<Vec<u32>> {
    let (fi, ti) = (from as usize, to as usize);
    cost(world, worn, fi, true)?;
    cost(world, worn, ti, true)?;
    let w = world.width();
    // The cheapest step anywhere is a worn grass tile.
    let floor = tile_cost(terrarium_core::Terrain::Grass)? * WORN_TENTHS / 10;
    let bound = |i: u32| floor * ((i % w).abs_diff(to % w) + (i / w).abs_diff(to / w));
    let xy = |i: u32| (i64::from(i % w), i64::from(i / w));
    let ((fx, fy), (tx, ty)) = (xy(from), xy(to));
    let off_line = |i: u32| {
        let (x, y) = xy(i);
        ((x - tx) * (fy - ty) - (fx - tx) * (y - ty)).unsigned_abs()
    };
    let mut g = vec![u32::MAX; world.len()];
    let mut parent = vec![u32::MAX; world.len()];
    let mut heap = BinaryHeap::new();
    g[fi] = 0;
    heap.push(Reverse((bound(from), 0, from)));
    let mut expanded = 0;
    while let Some(Reverse((f, _, i))) = heap.pop() {
        if i == to {
            let mut path = vec![to];
            let mut at = to;
            while at != from {
                at = parent[at as usize];
                path.push(at);
            }
            return Some(path);
        }
        if f > g[i as usize].saturating_add(bound(i)) {
            continue;
        }
        expanded += 1;
        if expanded > max_nodes {
            return None;
        }
        for n in world.neighbors4(i as usize) {
            if !world.step_ok(i as usize, n) {
                continue;
            }
            let Some(c) = cost(world, worn, n, n == ti) else {
                continue;
            };
            let ng = g[i as usize] + c;
            if ng < g[n] {
                g[n] = ng;
                parent[n] = i;
                heap.push(Reverse((
                    ng + bound(n as u32),
                    off_line(n as u32),
                    n as u32,
                )));
            }
        }
    }
    None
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
        let mut tiles = buildings.to_vec();
        tiles.sort_unstable();
        tiles.dedup();
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for v in std::iter::once(camp).chain(tiles) {
            h = (h ^ u64::from(v)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        if self.key == Some(h) {
            return false;
        }
        self.key = Some(h);
        self.on = worn_paths(world, camp, buildings, max_nodes);
        true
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

    #[test]
    fn worn_paths_go_around_trees_and_cross_on_bridges_and_ramps() {
        let w = world();
        let (camp, buildings) = town(&w);
        let on = worn_paths(&w, camp, &buildings, 20_000);
        let ends: Vec<u32> = buildings.iter().copied().chain([camp]).collect();
        for i in (0..w.len()).filter(|&i| on[i] && !ends.contains(&(i as u32))) {
            assert!(
                w.object_at(i).is_none(),
                "a path through a {:?} at {:?}",
                w.object_at(i),
                w.xy(i)
            );
        }
        // Every building is joined by steps the land allows.
        let mut seen = vec![false; on.len()];
        let mut q = VecDeque::from([camp as usize]);
        seen[camp as usize] = true;
        while let Some(i) = q.pop_front() {
            for n in w.neighbors4(i) {
                if on[n] && !seen[n] && w.step_ok(i, n) {
                    seen[n] = true;
                    q.push_back(n);
                }
            }
        }
        for &b in &buildings {
            assert!(
                seen[b as usize],
                "building at {:?} is joined only over a ledge or river",
                w.xy(b as usize)
            );
        }
    }
}
