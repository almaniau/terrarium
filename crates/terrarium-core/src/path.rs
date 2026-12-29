//! A* on the tile grid with integer costs, deterministic tie-breaking, and a
//! path cache.
//!
//! Determinism rules:
//! - Budgets are counted (requests per tick, nodes per search), never timed.
//! - Every accepted request completes in its tick, and the cache returns the
//!   exact path a fresh search would, so the cache only changes speed. The
//!   cache is dropped whenever the world's `passage_rev` moves (a tree
//!   felled, a building placed, the land reshaped), so it never returns a
//!   way that has since opened or closed.
//! - Searches for a goal on another walk component than the start fail at
//!   once: components are labeled per `passage_rev`, and a search across
//!   them could only fail, so this changes speed, never a result.
//!
//! Villagers walk only north, east, south, and west, the ways they are
//! drawn. Each turn costs a little (`TURN`), so of many equally short ways
//! the search takes long straight runs, not a staircase.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};

use crate::camp::{chebyshev, neighbors8};
use crate::terrain::Terrain;
use crate::world::{ResKind, World};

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

/// A tile a villager can stand on: dry land or a bridge, with nothing
/// standing on it (no tree, boulder, bush, or building).
pub fn passable(world: &World, idx: u32) -> bool {
    let i = idx as usize;
    world.dry_at(i) && world.object_at(i).is_none()
}

/// Cost of stepping from `from` into the adjacent `to`, or None if the step
/// is not allowed: `to` must be open and straight north, east, south, or
/// west, and the land must allow it (ramps and bridges).
pub fn step_cost(world: &World, from: u32, to: u32) -> Option<u32> {
    if !passable(world, to) || !world.step_ok(from as usize, to as usize) {
        return None;
    }
    let ti = to as usize;
    if world.bridge_at(ti) {
        tile_cost(Terrain::Grass)
    } else {
        tile_cost(world.terrain_at(ti))
    }
}

/// `tile` is a place to stand and work at `object`: one of the 8 around
/// it, open, and on the object's level.
pub fn beside(world: &World, tile: u32, object: u32) -> bool {
    next_to(world, tile, object) && passable(world, tile)
}

/// `tile` is one of the 8 around `object` and on its level, whatever stands
/// there.
fn next_to(world: &World, tile: u32, object: u32) -> bool {
    let ((tx, ty), (ox, oy)) = (world.xy(tile as usize), world.xy(object as usize));
    tx.abs_diff(ox).max(ty.abs_diff(oy)) == 1
        && world.level_at(tile as usize) == world.level_at(object as usize)
}

/// Search costs per unit of `step_cost`, so a turn can cost less than one.
const SCALE: u32 = 10;
/// What a turn costs in a search: a tenth of a step over grass.
const TURN: u32 = SCALE;

/// The way a step goes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    Across,
    Along,
}

/// The axis of the straight step from `a` to `b` on a map `w` wide.
fn axis(w: u32, a: u32, b: u32) -> Axis {
    if a / w == b / w {
        Axis::Across
    } else {
        Axis::Along
    }
}

/// The least a way can still cost with `dx` tiles to go across and `dy`
/// along, over grass and headed along `now`: the steps, and a turn when one
/// straight run cannot get there.
fn at_least(dx: u32, dy: u32, now: Option<Axis>) -> u32 {
    let turn = match now {
        Some(Axis::Across) => dy > 0,
        Some(Axis::Along) => dx > 0,
        None => dx > 0 && dy > 0,
    };
    10 * SCALE * (dx + dy) + if turn { TURN } else { 0 }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PathStats {
    pub searches: u64,
    pub cache_hits: u64,
    pub nodes_expanded: u64,
    pub failures: u64,
    /// Looks over the land for trees to clear (`trees_in_the_way`).
    pub tree_searches: u64,
}

pub struct Pathfinder {
    g: Vec<u32>,
    parent: Vec<u32>,
    stamp: Vec<u32>,
    closed: Vec<u32>,
    current: u32,
    /// (cost through a tile at the least, the part of it still to go, the
    /// tile): of equal ways, the one nearest its goal goes first.
    heap: BinaryHeap<Reverse<(u32, u32, u32)>>,
    cache: HashMap<(u32, u32), Vec<u32>>,
    cache_order: VecDeque<(u32, u32)>,
    cache_cap: usize,
    /// The world's `passage_rev` the cache was filled under.
    rev: u64,
    /// Walk component of every passable tile (`NO_LABEL` otherwise), and
    /// the `passage_rev` it was labeled under.
    label: Vec<u32>,
    label_rev: Option<u64>,
    /// What each label was joined to as land was found (itself until then).
    joined: Vec<u32>,
    /// Searches that gave up, and after how many nodes. They are forgotten
    /// with the paths: this changes speed, never a result.
    given_up: HashMap<(u32, u32), u32>,
    /// Walk component and object pairs with no way between them even through
    /// the trees, and the `passage_rev` that was found under.
    hopeless: HashSet<(Start, u32)>,
    hopeless_rev: u64,
    /// Whether there is any of a kind in a chunk that can be got to from a
    /// walk component, and what that was found under (`gets_any`).
    in_reach: [HashMap<(u32, u32), bool>; 3],
    in_reach_rev: [(u64, u64); 3],
    /// From which tile of a walk component something up or down a ledge is
    /// worked on, if from any (`side_of`), since the last labeling.
    sides: HashMap<(u32, u32), Option<u32>>,
    pub stats: PathStats,
}

/// So many searches that gave up are remembered at once.
const GIVEN_UP: usize = 1 << 14;

/// Where a look for trees to clear starts: every tile of a walk component
/// gives the same answer.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Start {
    Component(u32),
    /// A tile something stands on.
    Tile(u32),
}

/// Where a search ends.
#[derive(Clone, Copy)]
enum Goal {
    At(u32),
    /// Any tile `beside` this object.
    Beside(u32),
}

/// Marks a cache key as a `Beside` search.
const BESIDE_KEY: u32 = 1 << 31;
/// The label of a tile nobody can stand on.
const NO_LABEL: u32 = u32::MAX;
/// Fixed neighbor order: N, E, S, W, NE, SE, SW, NW. The first
/// `STRAIGHT` are the steps a villager can take.
const STRAIGHT: usize = 4;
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

/// `step_cost`, for villagers going about their day: they keep to land they
/// know.
fn known_step(world: &World, from: u32, to: u32) -> Option<u32> {
    if world.is_known(to as usize) {
        step_cost(world, from, to)
    } else {
        None
    }
}

/// The in-bounds neighbors of `node`, all 8 around it, in `DIRS` order.
fn around(world: &World, node: u32) -> impl Iterator<Item = u32> + use<> {
    toward(world, node, DIRS.len())
}

/// The in-bounds tiles one step from `node`: north, east, south, and west.
fn steps(world: &World, node: u32) -> impl Iterator<Item = u32> + use<> {
    toward(world, node, STRAIGHT)
}

/// The in-bounds neighbors of `node` in the first `n` of `DIRS`.
fn toward(world: &World, node: u32, n: usize) -> impl Iterator<Item = u32> + use<> {
    let (w, h) = (world.width() as i32, world.height() as i32);
    let (x, y) = ((node % w as u32) as i32, (node / w as u32) as i32);
    DIRS.into_iter().take(n).filter_map(move |(dx, dy)| {
        let (nx, ny) = (x + dx, y + dy);
        (nx >= 0 && ny >= 0 && nx < w && ny < h).then_some((ny * w + nx) as u32)
    })
}

/// The next open, known tiles from `t`.
fn straight(world: &World, t: u32) -> impl Iterator<Item = u32> + '_ {
    steps(world, t).filter(move |&n| known_step(world, t, n).is_some())
}

/// The known tiles that can be walked to from somewhere.
pub(crate) struct Reach {
    /// The north-west corner of the part of the map looked at, and its size.
    corner: (u32, u32),
    size: (u32, u32),
    map_width: u32,
    seen: Vec<bool>,
}

impl Reach {
    /// From `start`, never over `blocked`. With `within`, only tiles that far
    /// from the one it names are looked at.
    pub(crate) fn new(
        world: &World,
        start: u32,
        within: Option<(u32, u32)>,
        blocked: &[u32],
    ) -> Self {
        let (w, h) = (world.width(), world.height());
        let (corner, size) = within.map_or(((0, 0), (w, h)), |(center, r)| {
            let (x, y) = world.xy(center as usize);
            let (x0, y0) = (x.saturating_sub(r), y.saturating_sub(r));
            let (x1, y1) = ((x + r + 1).min(w), (y + r + 1).min(h));
            ((x0, y0), (x1 - x0, y1 - y0))
        });
        let mut out = Self {
            corner,
            size,
            map_width: w,
            seen: vec![false; (size.0 * size.1) as usize],
        };
        let mut stack = Vec::new();
        if let Some(i) = out.slot(start) {
            out.seen[i] = true;
            stack.push(start);
        }
        while let Some(t) = stack.pop() {
            for n in straight(world, t) {
                if let Some(i) = out.slot(n)
                    && !out.seen[i]
                    && !blocked.contains(&n)
                {
                    out.seen[i] = true;
                    stack.push(n);
                }
            }
        }
        out
    }

    fn slot(&self, t: u32) -> Option<usize> {
        let x = (t % self.map_width).checked_sub(self.corner.0)?;
        let y = (t / self.map_width).checked_sub(self.corner.1)?;
        (x < self.size.0 && y < self.size.1).then_some((y * self.size.0 + x) as usize)
    }

    pub(crate) fn has(&self, t: u32) -> bool {
        self.slot(t).is_some_and(|i| self.seen[i])
    }

    pub(crate) fn tiles(&self) -> impl Iterator<Item = u32> + '_ {
        let seen = self.seen.iter().enumerate().filter(|&(_, &s)| s);
        seen.map(|(i, _)| {
            let i = i as u32;
            let (x, y) = (i % self.size.0, i / self.size.0);
            (self.corner.1 + y) * self.map_width + self.corner.0 + x
        })
    }
}

/// How far through what is in the way `way_out` looks: a house is two tiles
/// wide.
const THROUGH: u32 = 1;
/// How much shaped ground `side_of` looks over.
const MOST_SHAPED: usize = 600;

/// The player built this up, took it down, or dug it out, in a world where
/// they build every way. Not only at home: the next island begins in the
/// middle of a meadow.
pub(crate) fn is_shaped(world: &World, i: usize) -> bool {
    let shaped = world.dug_at(i) || world.leveled_to(i).is_some();
    shaped && world.ways_are_built() && !world.river_at(i)
}

/// How far out of the way `way_around` looks.
pub(crate) const DETOUR: u32 = 3;

/// With `tiles` blocked, the open tiles around them still reach each other
/// without going far. Then nothing can be cut off: any way over `tiles` came
/// and went through these.
pub(crate) fn way_around(world: &World, tiles: &[u32]) -> bool {
    let w = world.width();
    let near = |t: u32| tiles.iter().any(|&o| chebyshev(w, t, o) <= DETOUR);
    let open = |t: u32| passable(world, t) && world.is_known(t as usize) && !tiles.contains(&t);
    let mut ring: Vec<u32> = tiles
        .iter()
        .flat_map(|&t| neighbors8(world, t))
        .filter(|&n| open(n))
        .collect();
    ring.sort_unstable();
    ring.dedup();
    let Some(&first) = ring.first() else {
        return true;
    };
    let mut seen = vec![first];
    let mut next = 0;
    while let Some(&t) = seen.get(next) {
        next += 1;
        for n in straight(world, t) {
            if near(n) && open(n) && !seen.contains(&n) {
                seen.push(n);
            }
        }
    }
    ring.iter().all(|t| seen.contains(t))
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
            rev: 0,
            label: Vec::new(),
            joined: Vec::new(),
            label_rev: None,
            given_up: HashMap::new(),
            hopeless: HashSet::new(),
            sides: HashMap::new(),
            hopeless_rev: 0,
            in_reach: Default::default(),
            in_reach_rev: [(0, 0); 3],
            stats: PathStats::default(),
        }
    }

    pub fn invalidate(&mut self) {
        self.cache.clear();
        self.cache_order.clear();
        self.given_up.clear();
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
        self.cached_search(world, from, Goal::At(to), (from, to), max_nodes)
    }

    /// Path from `from` to a tile beside `object` (8 around it, on its
    /// level, open to walking): where a villager stands to chop, pick,
    /// build, or knock. `Some(empty)` if already beside it.
    pub fn find_beside(
        &mut self,
        world: &World,
        from: u32,
        object: u32,
        max_nodes: u32,
    ) -> Option<Vec<u32>> {
        if beside(world, from, object) {
            return Some(Vec::new());
        }
        let key = (from, object | BESIDE_KEY);
        self.cached_search(world, from, Goal::Beside(object), key, max_nodes)
    }

    /// The way from `from` to the nearest edge of the known land (a tile
    /// with unknown ground next to it, by walking cost). An edge with more
    /// land beyond it is worth `detour` more walking than one with only sea.
    pub fn find_edge(&mut self, world: &World, from: u32, detour: u32) -> Option<Vec<u32>> {
        let w = world.width();
        let detour = detour.saturating_mul(SCALE);
        let cur = self.fresh();
        self.heap.clear();
        self.g[from as usize] = 0;
        self.stamp[from as usize] = cur;
        self.heap.push(Reverse((0, 0, from)));
        let mut sea: Option<(u32, u32)> = None;
        while let Some(Reverse((g, _, node))) = self.heap.pop() {
            if self.closed[node as usize] == cur || g > self.g[node as usize] {
                continue;
            }
            if sea.is_some_and(|(s, _)| g > s.saturating_add(detour)) {
                break;
            }
            self.closed[node as usize] = cur;
            self.stats.nodes_expanded += 1;
            let mut beyond = around(world, node)
                .filter(|&t| !world.is_known(t as usize))
                .peekable();
            if beyond.peek().is_some() {
                if beyond.any(|t| !world.terrain_at(t as usize).is_water()) {
                    return Some(self.reconstruct(from, node));
                }
                sea = sea.or(Some((g, node)));
            }
            let now = self.heading(w, from, node);
            for nb in steps(world, node) {
                let Some(c) = known_step(world, node, nb) else {
                    continue;
                };
                let turn = now.is_some_and(|a| a != axis(w, node, nb));
                let ng = g + c * SCALE + if turn { TURN } else { 0 };
                let i = nb as usize;
                if self.stamp[i] != cur || ng < self.g[i] {
                    self.stamp[i] = cur;
                    self.g[i] = ng;
                    self.parent[i] = node;
                    self.heap.push(Reverse((ng, 0, nb)));
                }
            }
        }
        sea.map(|(_, node)| self.reconstruct(from, node))
    }

    fn cached_search(
        &mut self,
        world: &World,
        from: u32,
        goal: Goal,
        key: (u32, u32),
        max_nodes: u32,
    ) -> Option<Vec<u32>> {
        if world.passage_rev() != self.rev {
            self.invalidate();
            self.rev = world.passage_rev();
        }
        if let Some(p) = self.cache.get(&key) {
            self.stats.cache_hits += 1;
            return Some(p.clone());
        }
        if self.given_up.get(&key).is_some_and(|&n| max_nodes <= n) {
            self.stats.cache_hits += 1;
            self.stats.failures += 1;
            return None;
        }
        self.stats.searches += 1;
        let result = if self.apart(world, from, goal) {
            None
        } else {
            let found = self.search(world, from, goal, max_nodes);
            if found.is_none() && self.cache_cap > 0 {
                if self.given_up.len() >= GIVEN_UP {
                    self.given_up.clear();
                }
                self.given_up.insert(key, max_nodes);
            }
            found
        };
        match &result {
            Some(p) => self.remember(key.0, key.1, p.clone()),
            None => self.stats.failures += 1,
        }
        result
    }

    /// Where somebody with no way at all to the `fire` gets out: the nearest
    /// open tile around `from` that has one. They come out on another side of
    /// a house, push through a bush, or climb a ledge, but never cross water.
    /// None when they can walk to the fire, or no such tile is near.
    pub(crate) fn way_out(&mut self, world: &World, from: u32, fire: u32) -> Option<u32> {
        if !self.apart(world, from, Goal::Beside(fire)) {
            return None;
        }
        let w = world.width();
        let mut through = vec![from];
        let mut next = 0;
        while let Some(&t) = through.get(next) {
            next += 1;
            for n in steps(world, t) {
                if !world.is_known(n as usize) || !world.dry_at(n as usize) {
                    continue;
                }
                if passable(world, n) && !self.apart(world, n, Goal::Beside(fire)) {
                    return Some(n);
                }
                if chebyshev(w, from, n) <= THROUGH && !through.contains(&n) {
                    through.push(n);
                }
            }
        }
        None
    }

    /// Somebody at `from` could walk to a tile beside `object`.
    pub(crate) fn reaches(&mut self, world: &World, from: u32, object: u32) -> bool {
        !self.apart(world, from, Goal::Beside(object))
    }

    /// Where somebody at `from` could work on `tile` from, as near to it as
    /// they get, though it is up or down a ledge. Remembered until a way opens
    /// or closes: this changes speed, never a result.
    pub(crate) fn side_of(&mut self, world: &World, from: u32, tile: u32) -> Option<u32> {
        if !world.ways_are_built() {
            return None;
        }
        self.keep_labels(world);
        let homes = self.homes(world, from);
        if let Some(&side) = self.sides.get(&(homes[0], tile))
            && homes[0] != NO_LABEL
        {
            return side;
        }
        let home = |t: u32| {
            let l = self.home(t);
            l != NO_LABEL && homes.contains(&l)
        };
        let mut seen = vec![tile];
        let mut next = 0;
        let mut side = None;
        while let Some(&t) = seen.get(next) {
            next += 1;
            side = around(world, t).find(|&n| home(n) && passable(world, n));
            if side.is_some() || seen.len() > MOST_SHAPED {
                break;
            }
            for n in steps(world, t) {
                if is_shaped(world, n as usize) && !seen.contains(&n) {
                    seen.push(n);
                }
            }
        }
        if homes[0] != NO_LABEL {
            self.sides.insert((homes[0], tile), side);
        }
        side
    }

    /// Somebody at `from` could walk to something in `chunk` that offers
    /// `kind`. Remembered until a way opens or closes or more of it grows:
    /// this changes speed, never a result.
    pub(crate) fn gets_any(&mut self, world: &World, from: u32, kind: ResKind, chunk: u32) -> bool {
        self.keep_labels(world);
        let home = self.home(from);
        if home == NO_LABEL {
            return true;
        }
        let (k, rev) = (
            kind as usize,
            (world.passage_rev(), world.offered_rev(kind)),
        );
        if self.in_reach_rev[k] != rev {
            self.in_reach[k].clear();
            self.in_reach_rev[k] = rev;
        }
        if let Some(&any) = self.in_reach[k].get(&(home, chunk)) {
            return any;
        }
        let any = world.chunk_offers(chunk, kind, |t| self.reaches(world, from, t));
        self.in_reach[k].insert((home, chunk), any);
        any
    }

    /// Somebody at `from` could walk to `tile` itself.
    pub(crate) fn gets_to(&mut self, world: &World, from: u32, tile: u32) -> bool {
        !self.apart(world, from, Goal::At(tile))
    }

    /// `from` stands on open ground and no goal tile shares its walk
    /// component, so no search could get there. Labels are rebuilt the
    /// first time they are asked for after the way changes.
    fn apart(&mut self, world: &World, from: u32, goal: Goal) -> bool {
        self.keep_labels(world);
        let homes = self.homes(world, from);
        let home = |l: u32| l != NO_LABEL && homes.contains(&l);
        match goal {
            Goal::At(to) => !home(self.home(to)),
            Goal::Beside(o) => !around(world, o).any(|t| home(self.home(t)) && beside(world, t, o)),
        }
    }

    /// The labels somebody on `from` is at home on: that of the tile, or,
    /// starting off the open ground (where a tree grew or a house went up),
    /// those of the open neighbors the first step goes to.
    fn homes(&self, world: &World, from: u32) -> [u32; 1 + STRAIGHT] {
        let mut homes = [NO_LABEL; 1 + STRAIGHT];
        homes[0] = self.home(from);
        if homes[0] == NO_LABEL {
            for (k, n) in steps(world, from).enumerate() {
                if known_step(world, from, n).is_some() {
                    homes[k + 1] = self.home(n);
                }
            }
        }
        homes
    }

    /// Label the land again if a way changed since it was labeled.
    fn keep_labels(&mut self, world: &World) {
        if self.label_rev != Some(world.passage_rev()) {
            self.relabel(world);
            self.label_rev = Some(world.passage_rev());
        }
    }

    /// Label every passable, known tile with its walk component. Steps between
    /// passable tiles go both ways, so these are true components.
    fn relabel(&mut self, world: &World) {
        let n = world.len();
        self.sides.clear();
        self.label.clear();
        self.label.resize(n, NO_LABEL);
        let mut stack = Vec::new();
        let mut next = 0u32;
        for s in 0..n as u32 {
            if self.label[s as usize] != NO_LABEL
                || !world.is_known(s as usize)
                || !passable(world, s)
            {
                continue;
            }
            self.label[s as usize] = next;
            stack.push(s);
            while let Some(node) = stack.pop() {
                for nb in steps(world, node) {
                    if self.label[nb as usize] == NO_LABEL && known_step(world, node, nb).is_some()
                    {
                        self.label[nb as usize] = next;
                        stack.push(nb);
                    }
                }
            }
            next += 1;
        }
        self.joined = (0..next).collect();
    }

    /// The walk component of `t`: its label, or the one that label was
    /// joined to as land was found.
    fn home(&self, t: u32) -> u32 {
        let mut l = self.label[t as usize];
        while l != NO_LABEL && self.joined[l as usize] != l {
            l = self.joined[l as usize];
        }
        l
    }

    /// Each tile's component as the first tile in it, to compare labels.
    #[cfg(test)]
    pub(crate) fn components(&mut self, world: &World) -> Vec<u32> {
        self.keep_labels(world);
        let mut first = HashMap::new();
        (0..world.len() as u32)
            .map(|t| match self.home(t) {
                NO_LABEL => NO_LABEL,
                l => *first.entry(l).or_insert(t),
            })
            .collect()
    }

    /// `tiles` become known. New land only adds ways, so the labels are
    /// extended rather than rebuilt: explorers find land with nearly every
    /// step, and a rebuild looks at the whole map. Paths found before are
    /// dropped, as a shorter way may now lead over the new land.
    pub fn reveal(&mut self, world: &mut World, tiles: &[u32]) {
        let current = self.label_rev == Some(world.passage_rev());
        world.reveal(tiles);
        if !current {
            return;
        }
        for &t in tiles.iter().filter(|&&t| passable(world, t)) {
            let new = self.joined.len() as u32;
            self.joined.push(new);
            self.label[t as usize] = new;
        }
        for &t in tiles.iter().filter(|&&t| passable(world, t)) {
            for n in steps(world, t) {
                if known_step(world, t, n).is_some() {
                    let (a, b) = (self.home(t), self.home(n));
                    if b != NO_LABEL {
                        // The older label wins, which keeps the chains short.
                        self.joined[a.max(b) as usize] = a.min(b);
                    }
                }
            }
        }
        self.label_rev = Some(world.passage_rev());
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

    /// A new stamp, so the scratch layers start empty without clearing them.
    fn fresh(&mut self) -> u32 {
        self.current = self.current.wrapping_add(1);
        if self.current == 0 {
            // Stamp wrapped: reset so stale stamps cannot alias.
            self.stamp.fill(0);
            self.closed.fill(0);
            self.current = 1;
        }
        self.current
    }

    /// The trees to clear (as few as can be) so that a villager at `from`
    /// can walk to an open tile beside `object`, or, with none of those to
    /// get to, to one that has a tree on it. None when no way exists even
    /// through the trees (water, a ledge, a building, or land not yet known
    /// is in the way).
    ///
    /// Finding that out takes a look at all the land there is, and whoever
    /// wants to get there asks again within a few ticks, so a None is
    /// remembered until something changes: this changes speed, never a
    /// result.
    pub fn trees_in_the_way(&mut self, world: &World, from: u32, object: u32) -> Option<Vec<u32>> {
        if self.hopeless_rev != world.passage_rev() {
            self.hopeless.clear();
            self.hopeless_rev = world.passage_rev();
        }
        self.keep_labels(world);
        let start = match self.home(from) {
            NO_LABEL => Start::Tile(from),
            l => Start::Component(l),
        };
        if self.hopeless.contains(&(start, object)) {
            return None;
        }
        let way = self.look_for_trees(world, from, object);
        if way.is_none() {
            self.hopeless.insert((start, object));
        }
        way
    }

    fn look_for_trees(&mut self, world: &World, from: u32, object: u32) -> Option<Vec<u32>> {
        self.stats.tree_searches += 1;
        let tree = |t: u32| world.clearable_at(t as usize);
        let cur = self.fresh();
        let mut queue = VecDeque::from([from]);
        self.g[from as usize] = 0;
        self.parent[from as usize] = from;
        self.stamp[from as usize] = cur;
        // Trees all around it: the first one come to, as fewer trees are in
        // the way there than at any later one.
        let mut wooded = None;
        let mut end = None;
        while let Some(i) = queue.pop_front() {
            if beside(world, i, object) {
                end = Some(i);
                break;
            }
            if wooded.is_none() && tree(i) && next_to(world, i, object) {
                wooded = Some(i);
            }
            for n in steps(world, i) {
                if !world.is_known(n as usize) {
                    continue;
                }
                let trees = if step_cost(world, i, n).is_some() {
                    0
                } else if tree(n) && world.step_ok(i as usize, n as usize) {
                    1
                } else {
                    continue;
                };
                let d = self.g[i as usize] + trees;
                let k = n as usize;
                if self.stamp[k] != cur || d < self.g[k] {
                    self.stamp[k] = cur;
                    self.g[k] = d;
                    self.parent[k] = i;
                    if trees == 0 {
                        queue.push_front(n);
                    } else {
                        queue.push_back(n);
                    }
                }
            }
        }
        let mut t = end.or(wooded)?;
        let mut way = Vec::new();
        loop {
            if tree(t) {
                way.push(t);
            }
            if t == from {
                return Some(way);
            }
            t = self.parent[t as usize];
        }
    }

    fn search(&mut self, world: &World, from: u32, goal: Goal, max_nodes: u32) -> Option<Vec<u32>> {
        let w = world.width();
        // A tile beside the object is one nearer than it each way at most.
        let (goal_tile, near) = match goal {
            Goal::At(to) => (to, 0),
            Goal::Beside(o) => (o, 1),
        };
        let h = |n: u32, now: Option<Axis>| {
            let dx = (n % w).abs_diff(goal_tile % w).saturating_sub(near);
            let dy = (n / w).abs_diff(goal_tile / w).saturating_sub(near);
            at_least(dx, dy, now)
        };
        let done = |n: u32| match goal {
            Goal::At(to) => n == to,
            Goal::Beside(o) => beside(world, n, o),
        };
        let cur = self.fresh();
        self.heap.clear();
        self.g[from as usize] = 0;
        self.stamp[from as usize] = cur;
        let start = h(from, None);
        self.heap.push(Reverse((start, start, from)));
        let mut expanded = 0u32;

        while let Some(Reverse((f, left, node))) = self.heap.pop() {
            let g = f - left;
            if self.closed[node as usize] == cur || g > self.g[node as usize] {
                continue;
            }
            self.closed[node as usize] = cur;
            if done(node) {
                return Some(self.reconstruct(from, node));
            }
            expanded += 1;
            self.stats.nodes_expanded += 1;
            if expanded > max_nodes {
                return None;
            }
            let now = self.heading(w, from, node);
            for nb in steps(world, node) {
                let Some(c) = known_step(world, node, nb) else {
                    continue;
                };
                let next = axis(w, node, nb);
                let turn = now.is_some_and(|a| a != next);
                let ng = g + c * SCALE + if turn { TURN } else { 0 };
                let i = nb as usize;
                if self.stamp[i] != cur || ng < self.g[i] {
                    self.stamp[i] = cur;
                    self.g[i] = ng;
                    self.parent[i] = node;
                    let left = h(nb, Some(next));
                    self.heap.push(Reverse((ng + left, left, nb)));
                }
            }
        }
        None
    }

    /// The axis the search came to `node` along; none where it began.
    fn heading(&self, w: u32, from: u32, node: u32) -> Option<Axis> {
        (node != from).then(|| axis(w, self.parent[node as usize], node))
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
    use crate::terrain::Resource;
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

    /// How often a path (last step first) from `from` changes direction.
    fn turns(from: u32, path: &[u32]) -> usize {
        let way: Vec<i64> = std::iter::once(from)
            .chain(path.iter().rev().copied())
            .map(i64::from)
            .collect();
        let steps: Vec<i64> = way.windows(2).map(|p| p[1] - p[0]).collect();
        steps.windows(2).filter(|p| p[0] != p[1]).count()
    }

    #[test]
    fn paths_go_only_north_east_south_and_west() {
        let w = flat(32, 32);
        let mut pf = Pathfinder::new(w.len(), 0);
        let from = w.idx(0, 0) as u32;
        let p = pf.find(&w, from, w.idx(5, 0) as u32, 10_000).unwrap();
        assert_eq!(p.len(), 5);
        assert_eq!(cost_of(&w, from, &p), 50);
        let d = pf.find(&w, from, w.idx(5, 5) as u32, 10_000).unwrap();
        assert_eq!(d.len(), 10, "across and then down, never both at once");
        assert_eq!(cost_of(&w, from, &d), 100);
        assert_eq!(
            step_cost(&w, w.idx(4, 4) as u32, w.idx(5, 5) as u32),
            None,
            "a diagonal is no step"
        );
    }

    #[test]
    fn open_ground_takes_one_turn_at_most_and_little_searching() {
        let w = flat(64, 64);
        let from = w.idx(30, 30) as u32;
        for (x, y) in [(50, 41), (3, 60), (30, 2), (31, 29), (12, 13)] {
            let to = w.idx(x, y) as u32;
            let mut pf = Pathfinder::new(w.len(), 0);
            let p = pf.find(&w, from, to, 10_000).unwrap();
            let far = x.abs_diff(30) + y.abs_diff(30);
            assert_eq!(p.len() as u32, far, "the shortest way to ({x}, {y})");
            assert!(turns(from, &p) <= 1, "{} turns", turns(from, &p));
            assert!(
                pf.stats.nodes_expanded <= u64::from(4 * far + 8),
                "{} tiles looked at for {far} steps",
                pf.stats.nodes_expanded
            );
        }
    }

    #[test]
    fn a_house_is_rounded_with_as_few_turns_as_it_has_corners() {
        let mut w = flat(32, 32);
        for (x, y) in [(12, 9), (13, 9), (12, 10), (13, 10)] {
            w.set_structure(w.idx(x, y), true);
        }
        let mut pf = Pathfinder::new(w.len(), 0);
        let from = w.idx(5, 10) as u32;
        let p = pf.find(&w, from, w.idx(20, 10) as u32, 10_000).unwrap();
        assert_eq!(p.len(), 17, "one row down and back up");
        assert!(turns(from, &p) <= 4, "{} turns", turns(from, &p));
        // Past the house on a slant: still at most two turns.
        let p = pf.find(&w, from, w.idx(20, 16) as u32, 10_000).unwrap();
        assert_eq!(p.len(), 21);
        assert!(turns(from, &p) <= 2, "{} turns", turns(from, &p));
    }

    #[test]
    fn what_is_remembered_of_a_patch_of_land_is_what_a_look_at_it_finds() {
        let cfg = crate::SimConfig::embedded().unwrap().with_fast_clock();
        let mut s = crate::SimState::new(5, &cfg).unwrap();
        let mut pf = Pathfinder::new(s.world.len(), 0);
        let kinds = [ResKind::Food, ResKind::Wood, ResKind::Stone];
        let chunks = s.world.chunks_x() * s.world.chunks_y();
        let (mut some, mut none) = (0, 0);
        for _ in 0..8 {
            // Trees fall, berries ripen, and land is found.
            for _ in 0..400 {
                s.step(&cfg);
            }
            let from = s.villagers[0].tile;
            for (kind, chunk) in kinds
                .into_iter()
                .flat_map(|k| (0..chunks).map(move |c| (k, c)))
            {
                let mut afresh = |t| pf.reaches(&s.world, from, t);
                let is = s.world.chunk_offers(chunk, kind, &mut afresh);
                for _ in 0..2 {
                    assert_eq!(
                        pf.gets_any(&s.world, from, kind, chunk),
                        is,
                        "{kind:?} {chunk}"
                    );
                }
                (some, none) = (some + u32::from(is), none + u32::from(!is));
            }
        }
        assert!(some > 100 && none > 100, "{some} and {none}");
    }

    #[test]
    fn a_goal_walled_off_fails_without_searching() {
        let mut w = flat(32, 32);
        // A pond ring around (20, 20).
        for y in 17..=23 {
            for x in 17..=23 {
                if x == 17 || x == 23 || y == 17 || y == 23 {
                    let i = w.idx(x, y);
                    w.set_terrain(i, Terrain::ShallowWater);
                }
            }
        }
        let mut pf = Pathfinder::new(w.len(), 0);
        let from = w.idx(2, 2) as u32;
        assert!(pf.find(&w, from, w.idx(20, 20) as u32, 1_000_000).is_none());
        assert!(
            pf.find_beside(&w, from, w.idx(20, 20) as u32, 1_000_000)
                .is_none()
        );
        assert_eq!(pf.stats.nodes_expanded, 0, "no search ran");
        assert_eq!(pf.stats.failures, 2);
        // Inside the ring it still finds its way.
        let inside = w.idx(19, 19) as u32;
        assert!(pf.find(&w, inside, w.idx(21, 21) as u32, 10_000).is_some());
        // Drain one tile of the ring and the way opens.
        let gap = w.idx(23, 20);
        w.set_terrain(gap, Terrain::Grass);
        w.refresh_passage();
        assert!(pf.find(&w, from, w.idx(20, 20) as u32, 1_000_000).is_some());
    }

    #[test]
    fn trees_to_clear_are_looked_for_again_only_once_something_changed() {
        // A goal inside a pond ring, a tree on top of a boulder in the ring's
        // only gap, and people outside.
        let mut w = flat(32, 32);
        let gap = (18..=22)
            .map(|y| w.idx(17, y))
            .find(|&i| w.tile_hash_at(i) % 100 < crate::passage::TREE_PCT)
            .unwrap();
        for y in 17..=23 {
            for x in 17..=23 {
                if (x == 17 || x == 23 || y == 17 || y == 23) && w.idx(x, y) != gap {
                    let i = w.idx(x, y);
                    w.set_terrain(i, Terrain::ShallowWater);
                }
            }
        }
        w.refresh_passage();
        w.plant_forest(gap, 5);
        assert!(w.tree_at(gap), "a tree in the gap");
        w.set_resource_for_test(gap, Resource::Stone, 1);
        let goal = w.idx(20, 20) as u32;
        let mut pf = Pathfinder::new(w.len(), 0);
        // From open ground, and from under something that just went up.
        let shut = w.idx(5, 5);
        w.set_structure(shut, true);
        for _ in 0..50 {
            for (x, y) in [(2, 2), (30, 30), (9, 20), (5, 5)] {
                let from = w.idx(x, y) as u32;
                assert_eq!(pf.trees_in_the_way(&w, from, goal), None);
            }
        }
        let n = pf.stats.tree_searches;
        assert!(n <= 2, "looked {n} times over land that never changed");
        // Another goal is another question.
        let near = w.idx(10, 10) as u32;
        let from = w.idx(2, 2) as u32;
        assert_eq!(pf.trees_in_the_way(&w, from, near), Some(Vec::new()));
        // Once the boulder is gone only the tree is left, and it blocks the
        // tile as before: that counts as a change.
        w.set_resource_for_test(gap, Resource::None, 0);
        assert!(w.tree_at(gap));
        let way = pf.trees_in_the_way(&w, from, goal);
        assert_eq!(way, Some(vec![gap as u32]));
    }

    #[test]
    fn a_goal_with_trees_on_every_side_takes_one_of_them_away() {
        // Trees on the sides of the goal, and bushes where none can stand.
        let mut w = flat(32, 32);
        let goal = w.idx(16, 16) as u32;
        let around = neighbors8(&w, goal);
        for &t in &around {
            w.plant_forest(t as usize, 5);
            if !w.tree_at(t as usize) {
                w.set_resource_for_test(t as usize, Resource::Berries, 0);
            }
        }
        w.refresh_passage();
        assert!(!around.iter().any(|&t| passable(&w, t)), "a side is open");
        let mut pf = Pathfinder::new(w.len(), 0);
        let from = w.idx(2, 2) as u32;
        let way = pf.trees_in_the_way(&w, from, goal).expect("only trees");
        assert!(way.len() <= 2, "{} trees for one side", way.len());
        w.cut_through(&way);
        assert!(pf.find_beside(&w, from, goal, 1 << 20).is_some());
    }

    #[test]
    fn a_walled_off_goal_fails_fast_even_from_a_blocked_tile() {
        // Someone standing where a house just went up (a blocked tile) on
        // open ground, and a goal inside a pond ring: no search can get
        // there, so none runs.
        let mut w = flat(32, 32);
        for y in 17..=23 {
            for x in 17..=23 {
                if x == 17 || x == 23 || y == 17 || y == 23 {
                    let i = w.idx(x, y);
                    w.set_terrain(i, Terrain::ShallowWater);
                }
            }
        }
        let from = w.idx(2, 2);
        w.set_structure(from, true);
        let mut pf = Pathfinder::new(w.len(), 0);
        let from = from as u32;
        assert!(pf.find(&w, from, w.idx(20, 20) as u32, 1_000_000).is_none());
        assert!(
            pf.find_beside(&w, from, w.idx(20, 20) as u32, 1_000_000)
                .is_none()
        );
        assert_eq!(pf.stats.nodes_expanded, 0, "no search ran");
        // It still walks off to open ground.
        assert!(pf.find(&w, from, w.idx(6, 6) as u32, 10_000).is_some());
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
    fn a_search_that_gave_up_is_not_made_again_unless_it_may_look_farther() {
        let mut w = flat(64, 64);
        for y in 0..63 {
            w.set_terrain(w.idx(32, y), Terrain::DeepWater);
        }
        let (from, to) = (w.idx(30, 2) as u32, w.idx(34, 2) as u32);
        let mut pf = Pathfinder::new(w.len(), 16);
        assert!(pf.find(&w, from, to, 100).is_none());
        let n = pf.stats.nodes_expanded;
        assert!(pf.find(&w, from, to, 100).is_none());
        assert!(pf.find(&w, from, to, 50).is_none());
        assert_eq!(pf.stats.nodes_expanded, n, "looked again");
        assert_eq!(pf.stats.failures, 3);
        assert!(pf.find(&w, from, to, 100_000).is_some(), "the long way");
        // With a way through, it looks again.
        assert!(pf.find(&w, to, from, 100).is_none());
        w.set_terrain(w.idx(32, 2), Terrain::Grass);
        w.refresh_passage();
        assert!(pf.find(&w, to, from, 100).is_some());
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
        // The shortest way there: 14 steps to (9, 9), its nearest corner.
        assert_eq!(p.len(), 14);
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
        for (i, e) in l.elevation.iter_mut().enumerate() {
            if i % 32 >= 16 {
                *e = 180;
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
