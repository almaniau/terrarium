//! A* on the tile grid with integer costs, deterministic tie-breaking, and a
//! path cache.
//!
//! Determinism rules:
//! - Budgets are counted (requests per tick, nodes per search), never timed.
//! - Every accepted request completes in its tick, and the cache returns the
//!   exact path a fresh search would, so the cache only changes speed. That
//!   holds because move costs never change in M2 (grass and forest cost the
//!   same; water never changes). Terraforming (M3) must call `invalidate`.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, VecDeque};

use crate::terrain::Terrain;
use crate::world::World;

/// Cost to enter a tile on a straight step, or None if impassable.
pub fn tile_cost(t: Terrain) -> Option<u32> {
    match t {
        Terrain::Grass | Terrain::Forest | Terrain::Farmland => Some(10),
        Terrain::Sand => Some(12),
        Terrain::Hills => Some(20),
        Terrain::Mountain => Some(40),
        Terrain::River => Some(60),
        Terrain::DeepWater | Terrain::ShallowWater => None,
    }
}

pub fn passable(world: &World, idx: u32) -> bool {
    tile_cost(world.terrain_at(idx as usize)).is_some()
}

/// Cost of stepping from `from` into the adjacent `to`.
pub fn step_cost(world: &World, from: u32, to: u32) -> Option<u32> {
    let c = tile_cost(world.terrain_at(to as usize))?;
    let w = world.width();
    let diagonal = from % w != to % w && from / w != to / w;
    Some(if diagonal { c * 14 / 10 } else { c })
}

/// Admissible octile heuristic for minimum tile cost 10.
fn heuristic(w: u32, a: u32, b: u32) -> u32 {
    let dx = (a % w).abs_diff(b % w);
    let dy = (a / w).abs_diff(b / w);
    10 * dx.max(dy) + 4 * dx.min(dy)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PathStats {
    pub searches: u64,
    pub cache_hits: u64,
    pub nodes_expanded: u64,
    pub failures: u64,
}

pub struct Pathfinder {
    g: Vec<u32>,
    parent: Vec<u32>,
    stamp: Vec<u32>,
    closed: Vec<u32>,
    current: u32,
    heap: BinaryHeap<Reverse<(u32, u32, u32)>>,
    cache: HashMap<(u32, u32), Vec<u32>>,
    cache_order: VecDeque<(u32, u32)>,
    cache_cap: usize,
    pub stats: PathStats,
}

impl Pathfinder {
    pub fn new(tiles: usize, cache_cap: usize) -> Self {
        Self {
            g: vec![0; tiles],
            parent: vec![0; tiles],
            stamp: vec![0; tiles],
            closed: vec![0; tiles],
            current: 0,
            heap: BinaryHeap::new(),
            cache: HashMap::new(),
            cache_order: VecDeque::new(),
            cache_cap,
            stats: PathStats::default(),
        }
    }

    pub fn invalidate(&mut self) {
        self.cache.clear();
        self.cache_order.clear();
    }

    /// Path from `from` to `to` as steps to take, last step first (so callers
    /// `pop()` the next tile). Excludes `from`. `Some(empty)` if already there.
    pub fn find(&mut self, world: &World, from: u32, to: u32, max_nodes: u32) -> Option<Vec<u32>> {
        if from == to {
            return Some(Vec::new());
        }
        if !passable(world, to) {
            self.stats.failures += 1;
            return None;
        }
        if let Some(p) = self.cache.get(&(from, to)) {
            self.stats.cache_hits += 1;
            return Some(p.clone());
        }
        self.stats.searches += 1;
        let result = self.search(world, from, to, max_nodes);
        match &result {
            Some(p) => self.remember(from, to, p.clone()),
            None => self.stats.failures += 1,
        }
        result
    }

    /// Path from `from` to a tile beside `object` (8 around it, on its
    /// level, open to walking): where a villager stands to chop, pick,
    /// build, or knock. `Some(empty)` if already beside it.
    pub fn find_beside(
        &mut self,
        _world: &World,
        _from: u32,
        _object: u32,
        _max_nodes: u32,
    ) -> Option<Vec<u32>> {
        todo!("W1b: paths that end beside an object")
    }

    fn remember(&mut self, from: u32, to: u32, path: Vec<u32>) {
        if self.cache_cap == 0 {
            return;
        }
        if self.cache.len() >= self.cache_cap
            && let Some(old) = self.cache_order.pop_front()
        {
            self.cache.remove(&old);
        }
        if self.cache.insert((from, to), path).is_none() {
            self.cache_order.push_back((from, to));
        }
    }

    fn search(&mut self, world: &World, from: u32, to: u32, max_nodes: u32) -> Option<Vec<u32>> {
        self.current = self.current.wrapping_add(1);
        if self.current == 0 {
            // Stamp wrapped: reset so stale stamps cannot alias.
            self.stamp.fill(0);
            self.closed.fill(0);
            self.current = 1;
        }
        let cur = self.current;
        let w = world.width();
        let h = world.height();
        self.heap.clear();
        self.g[from as usize] = 0;
        self.stamp[from as usize] = cur;
        self.heap.push(Reverse((heuristic(w, from, to), 0, from)));
        let mut expanded = 0u32;

        while let Some(Reverse((_, g, node))) = self.heap.pop() {
            if self.closed[node as usize] == cur || g > self.g[node as usize] {
                continue;
            }
            self.closed[node as usize] = cur;
            if node == to {
                return Some(self.reconstruct(from, to));
            }
            expanded += 1;
            self.stats.nodes_expanded += 1;
            if expanded > max_nodes {
                return None;
            }
            let (x, y) = (node % w, node / w);
            // Fixed neighbor order: N, E, S, W, NE, SE, SW, NW.
            const DIRS: [(i32, i32); 8] = [
                (0, -1),
                (1, 0),
                (0, 1),
                (-1, 0),
                (1, -1),
                (1, 1),
                (-1, 1),
                (-1, -1),
            ];
            for (dx, dy) in DIRS {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let nb = ny as u32 * w + nx as u32;
                if dx != 0 && dy != 0 {
                    // No corner cutting past impassable tiles.
                    let side_a = y * w + nx as u32;
                    let side_b = ny as u32 * w + x;
                    if !passable(world, side_a) || !passable(world, side_b) {
                        continue;
                    }
                }
                let Some(c) = step_cost(world, node, nb) else {
                    continue;
                };
                let ng = g + c;
                let i = nb as usize;
                if self.stamp[i] != cur || ng < self.g[i] {
                    self.stamp[i] = cur;
                    self.g[i] = ng;
                    self.parent[i] = node;
                    self.heap.push(Reverse((ng + heuristic(w, nb, to), ng, nb)));
                }
            }
        }
        None
    }

    fn reconstruct(&self, from: u32, to: u32) -> Vec<u32> {
        let mut out = Vec::new();
        let mut n = to;
        while n != from {
            out.push(n);
            n = self.parent[n as usize];
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::tests::flat;

    fn cost_of(world: &World, from: u32, path: &[u32]) -> u32 {
        let mut prev = from;
        let mut total = 0;
        for &t in path.iter().rev() {
            total += step_cost(world, prev, t).unwrap();
            prev = t;
        }
        total
    }

    #[test]
    fn straight_and_diagonal_costs() {
        let w = flat(32, 32);
        let mut pf = Pathfinder::new(w.len(), 0);
        let from = w.idx(0, 0) as u32;
        let p = pf.find(&w, from, w.idx(5, 0) as u32, 10_000).unwrap();
        assert_eq!(p.len(), 5);
        assert_eq!(cost_of(&w, from, &p), 50);
        let d = pf.find(&w, from, w.idx(5, 5) as u32, 10_000).unwrap();
        assert_eq!(d.len(), 5);
        assert_eq!(cost_of(&w, from, &d), 70);
    }

    #[test]
    fn routes_around_water() {
        let mut w = flat(32, 32);
        for y in 0..20 {
            let i = w.idx(10, y);
            w.set_terrain(i, Terrain::ShallowWater);
        }
        let mut pf = Pathfinder::new(w.len(), 0);
        let from = w.idx(5, 5) as u32;
        let p = pf.find(&w, from, w.idx(15, 5) as u32, 10_000).unwrap();
        assert!(p.iter().all(|&t| passable(&w, t)));
        assert!(
            p.iter().any(|&t| t / 32 >= 20),
            "must go around the wall's end"
        );
    }

    #[test]
    fn unreachable_fails_within_budget() {
        let mut w = flat(32, 32);
        for y in 0..32 {
            let i = w.idx(16, y);
            w.set_terrain(i, Terrain::DeepWater);
        }
        let mut pf = Pathfinder::new(w.len(), 4);
        assert!(
            pf.find(&w, w.idx(2, 2) as u32, w.idx(30, 2) as u32, 100_000)
                .is_none()
        );
        assert!(
            pf.find(&w, w.idx(2, 2) as u32, w.idx(16, 2) as u32, 100_000)
                .is_none()
        );
    }

    #[test]
    fn node_budget_is_enforced() {
        let w = flat(64, 64);
        let mut pf = Pathfinder::new(w.len(), 0);
        assert!(pf.find(&w, 0, w.idx(63, 63) as u32, 5).is_none());
    }

    #[test]
    fn cache_returns_identical_path() {
        let mut w = flat(32, 32);
        for y in 3..30 {
            let i = w.idx(12, y);
            w.set_terrain(i, Terrain::Hills);
        }
        let (a, b) = (w.idx(1, 20) as u32, w.idx(25, 10) as u32);
        let fresh = Pathfinder::new(w.len(), 0).find(&w, a, b, 10_000).unwrap();
        let mut cached = Pathfinder::new(w.len(), 8);
        let first = cached.find(&w, a, b, 10_000).unwrap();
        let second = cached.find(&w, a, b, 10_000).unwrap();
        assert_eq!(fresh, first);
        assert_eq!(first, second);
        assert_eq!(cached.stats.cache_hits, 1);
    }

    #[test]
    fn no_corner_cutting() {
        let mut w = flat(32, 32);
        let i = w.idx(1, 0);
        w.set_terrain(i, Terrain::DeepWater);
        let mut pf = Pathfinder::new(w.len(), 0);
        let p = pf
            .find(&w, w.idx(0, 0) as u32, w.idx(1, 1) as u32, 1000)
            .unwrap();
        // Must step S then E (or similar), never the diagonal past water.
        assert_eq!(p.len(), 2);
    }

    fn chebyshev(w: &World, a: u32, b: u32) -> u32 {
        let ((ax, ay), (bx, by)) = (w.xy(a as usize), w.xy(b as usize));
        ax.abs_diff(bx).max(ay.abs_diff(by))
    }

    #[test]
    fn a_beside_path_ends_next_to_the_object() {
        let mut w = flat(32, 32);
        let hut = w.idx(10, 10) as u32;
        w.set_structure(hut as usize, true);
        let mut pf = Pathfinder::new(w.len(), 16);
        let from = w.idx(2, 2) as u32;
        assert!(
            pf.find(&w, from, hut, 10_000).is_none(),
            "nobody walks into the hut"
        );
        let p = pf.find_beside(&w, from, hut, 10_000).unwrap();
        let end = p[0];
        assert_eq!(chebyshev(&w, end, hut), 1);
        assert!(p.iter().all(|&t| passable(&w, t)));
        // The shortest way there: 7 diagonal steps to (9, 9).
        assert_eq!(p.len(), 7);
        let near = w.idx(9, 10) as u32;
        assert_eq!(pf.find_beside(&w, near, hut, 10_000), Some(Vec::new()));
    }

    #[test]
    fn beside_means_on_the_same_level() {
        // A shelf one level up east of x = 16; the object sits on its rim.
        let n = 32 * 32;
        let mut l = crate::world::Layers {
            elevation: vec![150; n],
            moisture: vec![128; n],
            terrain: vec![Terrain::Grass; n],
            resource: vec![crate::terrain::Resource::None; n],
            amount: vec![0; n],
            wood: vec![0; n],
        };
        for i in 0..n {
            if i % 32 >= 16 {
                l.elevation[i] = 180;
            }
        }
        let mut w = World::new(32, 32, l).unwrap();
        let obj = w.idx(17, 5);
        w.set_structure(obj, true);
        let mut pf = Pathfinder::new(w.len(), 0);
        let p = pf
            .find_beside(&w, w.idx(2, 5) as u32, obj as u32, 50_000)
            .unwrap();
        assert_eq!(w.level_at(p[0] as usize), w.level_at(obj));
    }

    #[test]
    fn paths_go_around_what_stands_in_the_way() {
        let mut w = flat(32, 32);
        for y in 0..30 {
            w.set_structure(w.idx(16, y), true);
        }
        let mut pf = Pathfinder::new(w.len(), 0);
        let p = pf
            .find(&w, w.idx(2, 5) as u32, w.idx(30, 5) as u32, 10_000)
            .unwrap();
        assert!(p.iter().all(|&t| passable(&w, t)));
        assert!(p.iter().any(|&t| t / 32 >= 30), "around the end of the row");
    }

    #[test]
    fn the_path_cache_forgets_when_the_way_changes() {
        let mut w = flat(32, 32);
        for y in 0..30 {
            w.set_structure(w.idx(16, y), true);
        }
        let (a, b) = (w.idx(2, 5) as u32, w.idx(30, 5) as u32);
        let mut cached = Pathfinder::new(w.len(), 8);
        let long = cached.find(&w, a, b, 10_000).unwrap();
        w.set_structure(w.idx(16, 5), false);
        let fresh = Pathfinder::new(w.len(), 0).find(&w, a, b, 10_000).unwrap();
        let again = cached.find(&w, a, b, 10_000).unwrap();
        assert!(fresh.len() < long.len());
        assert_eq!(again, fresh, "the old way is forgotten");
    }
}
