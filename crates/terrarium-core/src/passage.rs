//! Where feet can go: the land's ledges and the ramps up them, rivers and
//! the bridges over them, and the things that stand on a tile (trees,
//! boulders, bushes, buildings) that nobody walks through.
//!
//! Levels and crossings are derived from the saved layers, so they are
//! rebuilt after a load. Cuts through the woods only ever grow (a felled
//! tree never makes one move, so no tree springs up where a cut was), so
//! they are saved and counted in the sim's hash. The render reads the same
//! answers, so what is drawn is what blocks.

use crate::path::tile_cost;
use crate::terrain::Terrain;
use crate::world::World;

/// Smoothed elevation at which the land steps up a level.
pub const LEDGE_CUTS: [u8; 3] = [160, 212, 240];
/// Percent of wooded forest tiles that hold a tree; the rest is open
/// forest floor.
pub const TREE_PCT: u32 = 70;
/// Extra ramps and bridges between the same two regions keep about this
/// many tiles apart.
pub const SPACING: u32 = 8;
/// The longest run of river a bridge spans.
pub const MAX_BRIDGE: u32 = 3;
/// Water that was dug gets a bridge only where the walk around it is longer
/// than this.
pub const WALK_AROUND: u32 = 16;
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
    /// Tiles where no tree grows: crossings, their ends, and the fewest
    /// cuts through the woods that join every meadow and crossing end of a
    /// region.
    pub clear: Vec<bool>,
}

/// The level of every tile: 0 for water nobody dug, else how many of `LEDGE_CUTS`
/// the mean elevation of its 3 x 3 block reaches.
fn levels(world: &World) -> Vec<u8> {
    let (w, h) = (world.width() as i64, world.height() as i64);
    let mut level = vec![0u8; world.len()];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if !world.terrain_at(i).is_water() || world.dug_at(i) {
                level[i] = land_level(world, i);
            }
        }
    }
    level
}

/// The level tile `i` has as dry land.
pub(crate) fn land_level(world: &World, i: usize) -> u8 {
    world
        .leveled_to(i)
        .unwrap_or_else(|| natural_level(world, i))
}

/// The level it had before anybody leveled it.
pub(crate) fn natural_level(world: &World, i: usize) -> u8 {
    let (w, h) = (world.width() as i64, world.height() as i64);
    let (x, y) = (i as i64 % w, i as i64 / w);
    let mut sum = 0u32;
    for k in 0..9i64 {
        let (a, b) = (
            (x + k % 3 - 1).clamp(0, w - 1),
            (y + k / 3 - 1).clamp(0, h - 1),
        );
        sum += u32::from(world.elevation_at((b * w + a) as usize));
    }
    let mean = sum / 9;
    LEDGE_CUTS.iter().filter(|&&c| mean >= u32::from(c)).count() as u8
}

/// From `a` to `b` takes more than `WALK_AROUND` steps, within one stretch
/// of land and over the ramps in `cross`.
fn is_far(world: &World, region: &[u32], cross: &[u8], a: usize, b: usize) -> bool {
    let w = world.width() as usize;
    let ramp = |i: usize, n: usize| match n {
        _ if n == i + 1 => cross[i] & RAMP_E != 0,
        _ if n + 1 == i => cross[i] & RAMP_W != 0,
        _ if n == i + w => cross[i] & RAMP_S != 0,
        _ => cross[i] & RAMP_N != 0,
    };
    let mut seen = std::collections::HashSet::from([a]);
    let mut edge = vec![a];
    for _ in 0..WALK_AROUND {
        let mut next = Vec::new();
        for i in edge {
            for n in world.neighbors4(i) {
                if (region[n] == region[i] || ramp(i, n)) && seen.insert(n) {
                    if n == b {
                        return false;
                    }
                    next.push(n);
                }
            }
        }
        edge = next;
    }
    true
}

/// Dry land a foot can stand on (rivers are crossed only on bridges).
fn land(world: &World, i: usize) -> bool {
    let t = world.terrain_at(i);
    tile_cost(t).is_some() && t != Terrain::River
}

/// What makes a crossing the last to be picked.
const LATE: u32 = 1000;

/// A way across: a ramp between two neighbors, or a bridge over a short
/// run of river between two banks on the same level.
struct Candidate {
    /// Lower is better: (how steep or long, blocked by a tree or rock at
    /// an end, a hash so the choice looks natural).
    key: (u32, u32, u32),
    a: usize,
    b: usize,
    kind: Kind,
}

enum Kind {
    /// The direction bit from `a` to `b` and its opposite.
    Ramp(u8, u8),
    /// The river tiles spanned, and the bit for which way it runs.
    Bridge(Vec<usize>, u8),
}

fn find(parent: &mut [u32], mut x: u32) -> u32 {
    while parent[x as usize] != x {
        parent[x as usize] = parent[parent[x as usize] as usize];
        x = parent[x as usize];
    }
    x
}

/// Levels, ramps, and bridges for `world`, joining every stretch of land
/// that could be walked to before ledges and rivers blocked the way.
///
/// The land splits into regions of one level each (and rivers split them
/// further). First a spanning set of crossings joins every region its
/// neighbors can reach, cheapest first (a one-level ramp or a one-tile
/// bridge, clear of trees and rocks); then more are added wherever none is
/// within about `SPACING` tiles, so nobody walks far around a ledge.
pub fn compute(world: &World) -> Passage {
    let mut level = levels(world);
    let (w, h) = (world.width() as usize, world.height() as usize);
    let n = w * h;

    // Regions: 4-connected dry land of one level.
    const NONE: u32 = u32::MAX;
    let mut region = vec![NONE; n];
    let mut count = 0u32;
    let mut stack = Vec::new();
    for start in 0..n {
        if region[start] != NONE || !land(world, start) {
            continue;
        }
        region[start] = count;
        stack.push(start);
        while let Some(i) = stack.pop() {
            for nb in world.neighbors4(i) {
                if region[nb] == NONE && land(world, nb) && level[nb] == level[i] {
                    region[nb] = count;
                    stack.push(nb);
                }
            }
        }
        count += 1;
    }

    // Only the land's shape decides crossings (never what stands on it
    // now), so a loaded world finds exactly the ones it was saved with.
    let blocked = |i: usize| u32::from(world.tile_hash_at(i) % 100 < TREE_PCT);
    let at = |x: usize, y: usize| y * w + x;
    let no_ramps = vec![0u8; n];
    let mut cands = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let a = at(x, y);
            if land(world, a) {
                // Ramps to the east and south neighbors.
                for (b, there, back) in [
                    (x + 1 < w).then(|| (at(x + 1, y), RAMP_E, RAMP_W)),
                    (y + 1 < h).then(|| (at(x, y + 1), RAMP_S, RAMP_N)),
                ]
                .into_iter()
                .flatten()
                {
                    if land(world, b) && level[a] != level[b] {
                        let steep = u32::from(level[a].abs_diff(level[b])) - 1;
                        cands.push(Candidate {
                            key: (
                                steep * 3,
                                blocked(a) + blocked(b),
                                world.tile_hash_at(at(x, y)),
                            ),
                            a,
                            b,
                            kind: Kind::Ramp(there, back),
                        });
                    }
                }
            }
            if world.terrain_at(a) != Terrain::River {
                continue;
            }
            // Bridges starting at this river tile, east and south.
            for (dx, dy, bit) in [(1usize, 0usize, BRIDGE_EW), (0, 1, BRIDGE_NS)] {
                if x < dx || y < dy {
                    continue;
                }
                let bank = at(x - dx, y - dy);
                if !land(world, bank) {
                    continue;
                }
                let mut run = Vec::new();
                let (mut cx, mut cy) = (x, y);
                while cx < w && cy < h && world.terrain_at(at(cx, cy)) == Terrain::River {
                    run.push(at(cx, cy));
                    if run.len() as u32 > MAX_BRIDGE {
                        break;
                    }
                    cx += dx;
                    cy += dy;
                }
                if run.len() as u32 > MAX_BRIDGE || cx >= w || cy >= h {
                    continue;
                }
                let far = at(cx, cy);
                if !land(world, far) || level[bank] != level[far] {
                    continue;
                }
                // None along water that goes up or down a ledge.
                if run
                    .iter()
                    .any(|&r| world.dug_at(r) && level[r] != level[bank])
                {
                    continue;
                }
                let dug = run.iter().any(|&r| world.dug_at(r));
                let joined = region[bank] == region[far];
                if dug && joined && !is_far(world, &region, &no_ramps, bank, far) {
                    continue;
                }
                // Around the end of dug water that runs over a ledge, stairs
                // do before a bridge does.
                let late = if dug && !joined { LATE } else { 0 };
                cands.push(Candidate {
                    key: (
                        run.len() as u32 - 1 + late,
                        blocked(bank) + blocked(far),
                        world.tile_hash_at(at(x, y)),
                    ),
                    a: bank,
                    b: far,
                    kind: Kind::Bridge(run, bit),
                });
            }
        }
    }
    cands.sort_by_key(|c| (c.key, c.a, c.b));

    let mut cross = vec![0u8; n];
    let mut parent: Vec<u32> = (0..count).collect();
    // Crossings are spaced apart per kind and per pair of regions joined:
    // a ramp up one ledge does not stand in for a ramp up the next, nor a
    // ramp up a bank for a bridge over the river beside it.
    let mut near: std::collections::HashSet<(bool, u32, u32, usize, usize)> =
        std::collections::HashSet::new();
    let cell = |i: usize| ((i % w) / SPACING as usize, (i / w) / SPACING as usize);
    let pair = |c: &Candidate| {
        let (a, b) = (region[c.a], region[c.b]);
        (matches!(c.kind, Kind::Bridge(..)), a.min(b), a.max(b))
    };
    let mut taken = vec![false; cands.len()];
    let accept =
        |c: &Candidate,
         cross: &mut [u8],
         level: &mut [u8],
         near: &mut std::collections::HashSet<(bool, u32, u32, usize, usize)>| {
            match &c.kind {
                Kind::Ramp(there, back) => {
                    cross[c.a] |= there;
                    cross[c.b] |= back;
                }
                Kind::Bridge(run, bit) => {
                    for &r in run {
                        cross[r] |= bit;
                        level[r] = level[c.a];
                    }
                }
            }
            let (cx, cy) = cell(c.a);
            let (k, a, b) = pair(c);
            near.insert((k, a, b, cx, cy));
        };
    // A spanning set: every crossing that joins two regions not yet joined.
    for (k, c) in cands.iter().enumerate() {
        let (ra, rb) = (
            find(&mut parent, region[c.a]),
            find(&mut parent, region[c.b]),
        );
        if ra != rb {
            parent[ra as usize] = rb;
            taken[k] = true;
            accept(c, &mut cross, &mut level, &mut near);
        }
    }
    // More, wherever no crossing between the same two regions is close.
    for (k, c) in cands.iter().enumerate() {
        if taken[k] {
            continue;
        }
        let (cx, cy) = cell(c.a);
        let (kind, a, b) = pair(c);
        let crowded = (cy.saturating_sub(1)..=cy + 1)
            .any(|y| (cx.saturating_sub(1)..=cx + 1).any(|x| near.contains(&(kind, a, b, x, y))));
        let needless = c.key.0 >= LATE && !is_far(world, &region, &cross, c.a, c.b);
        if !crowded && !needless {
            accept(c, &mut cross, &mut level, &mut near);
        }
    }
    let clear = clearings(world, &region, &cross, &world.passage.clear);
    Passage {
        level,
        cross,
        clear,
    }
}

/// Clear tiles: every crossing and crossing end, plus the cheapest cuts
/// through the woods that join, within each region, every stretch of open
/// ground holding a meadow or a crossing end. Open forest floor sealed in
/// by trees is left to the woods.
///
/// Tiles already `cleared` stay clear and count as open ground, so new cuts
/// are only ever added. It reads the land's shape (terrain and the tree
/// hash) and the saved cuts, never the trees standing now, so a loaded
/// world clears the same tiles.
fn clearings(world: &World, region: &[u32], cross: &[u8], cleared: &[bool]) -> Vec<bool> {
    const NONE: u32 = u32::MAX;
    let n = world.len();
    let bridge = BRIDGE_NS | BRIDGE_EW;
    let mut clear = if cleared.len() == n {
        cleared.to_vec()
    } else {
        vec![false; n]
    };
    let mut key = vec![false; n];
    for i in 0..n {
        if cross[i] == 0 {
            continue;
        }
        clear[i] = true;
        if cross[i] & bridge == 0 {
            key[i] = true;
        } else {
            for nb in world.neighbors4(i) {
                if region[nb] != NONE {
                    clear[nb] = true;
                    key[nb] = true;
                }
            }
        }
    }
    // Looked up many times below, so worked out once.
    let wooded: Vec<bool> = (0..n).map(|i| world.wooded_at(i)).collect();
    let open = |i: usize, clear: &[bool]| region[i] != NONE && (clear[i] || !wooded[i]);
    for i in 0..n {
        if region[i] != NONE && world.terrain_at(i) != Terrain::Forest {
            key[i] = true;
        }
    }

    // Stretches of open ground: 4-connected, within one region.
    let mut comp = vec![NONE; n];
    let mut size = Vec::new();
    let mut keyed = Vec::new();
    let mut stack = Vec::new();
    for s in 0..n {
        if comp[s] != NONE || !open(s, &clear) {
            continue;
        }
        let c = size.len() as u32;
        let (mut count, mut has_key) = (0u32, false);
        comp[s] = c;
        stack.push(s);
        while let Some(i) = stack.pop() {
            count += 1;
            has_key |= key[i];
            for nb in world.neighbors4(i) {
                if comp[nb] == NONE && region[nb] == region[i] && open(nb, &clear) {
                    comp[nb] = c;
                    stack.push(nb);
                }
            }
        }
        size.push(count);
        keyed.push(has_key);
    }

    // The biggest keyed stretch of each region is its heart.
    let regions = region
        .iter()
        .filter(|&&r| r != NONE)
        .max()
        .map_or(0, |&r| r as usize + 1);
    let mut heart = vec![NONE; regions];
    for i in 0..n {
        let c = comp[i];
        if c == NONE || !keyed[c as usize] {
            continue;
        }
        let h = &mut heart[region[i] as usize];
        if *h == NONE || size[c as usize] > size[*h as usize] {
            *h = c;
        }
    }

    // 0-1 search out from every heart through its region: open ground is
    // free, a tree is one cut.
    let mut dist = vec![u32::MAX; n];
    let mut from = vec![NONE; n];
    let mut queue = std::collections::VecDeque::new();
    for i in 0..n {
        if comp[i] != NONE && heart[region[i] as usize] == comp[i] {
            dist[i] = 0;
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        for nb in world.neighbors4(i) {
            if region[nb] != region[i] {
                continue;
            }
            let cut = u32::from(!open(nb, &clear));
            let d = dist[i] + cut;
            if d < dist[nb] {
                dist[nb] = d;
                from[nb] = i as u32;
                if cut == 0 {
                    queue.push_front(nb);
                } else {
                    queue.push_back(nb);
                }
            }
        }
    }

    // Each other keyed stretch is cut through to its heart from its
    // nearest tile.
    let mut entry = vec![NONE; size.len()];
    for i in 0..n {
        let c = comp[i];
        if c == NONE || !keyed[c as usize] || heart[region[i] as usize] == c {
            continue;
        }
        let e = &mut entry[c as usize];
        if dist[i] != u32::MAX && (*e == NONE || dist[i] < dist[*e as usize]) {
            *e = i as u32;
        }
    }
    for e in entry.into_iter().filter(|&e| e != NONE) {
        let mut i = e as usize;
        // The whole way is kept clear (worldgen lifts deposits off it),
        // not just the trees cut.
        loop {
            clear[i] = true;
            if dist[i] == 0 {
                break;
            }
            i = from[i] as usize;
        }
    }
    clear
}

/// What the cuts through the woods need after land tile `i` turned into
/// forest, or from forest into open land.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Cuts {
    /// Nothing: every meadow and crossing is still joined.
    Stand,
    /// These tiles kept clear.
    Add(Vec<u32>),
    /// Too much changed to tell from here: `compute` them.
    Unknown,
}

/// The cuts to add for one tree come or gone at `i`, looking only at the
/// ground it touches, so a single tree never costs a look at the whole map.
/// Levels, ramps, and bridges do not depend on the forest. The answer may
/// differ from what `compute` would cut, but leaves it nothing to add, so a
/// loaded world agrees with a running one.
pub(crate) fn cuts_after(world: &World, i: usize) -> Cuts {
    let passage = &world.passage;
    if passage.level.len() != world.len() || passage.clear.len() != world.len() {
        return Cuts::Unknown;
    }
    let forest = |j: usize| world.terrain_at(j) == Terrain::Forest;
    let same = |j: usize| land(world, j) && passage.level[j] == passage.level[i];
    let open = |j: usize| same(j) && (passage.clear[j] || !world.wooded_at(j));
    // What `clearings` joins up: meadows, ramp ends, and bridge banks.
    let bridge = BRIDGE_NS | BRIDGE_EW;
    let key = |j: usize| {
        !forest(j)
            || passage.cross[j] & !bridge != 0
            || world.neighbors4(j).any(|k| passage.cross[k] & bridge != 0)
    };

    if !forest(i) {
        if world.neighbors4(i).any(|j| same(j) && !forest(j)) {
            return Cuts::Stand;
        }
        // Open ground of its own, maybe: the fewest trees to another
        // meadow or crossing on this level.
        let mut from = std::collections::HashMap::from([(i, (0u32, i))]);
        let mut queue = std::collections::VecDeque::from([(i, 0u32)]);
        while let Some((t, cut)) = queue.pop_front() {
            if from[&t].0 < cut {
                continue;
            }
            if t != i && open(t) && key(t) {
                if cut == 0 {
                    return Cuts::Stand;
                }
                let mut way = vec![t as u32];
                let mut k = t;
                while k != i {
                    k = from[&k].1;
                    way.push(k as u32);
                }
                return Cuts::Add(way);
            }
            for nb in world.neighbors4(t).filter(|&nb| same(nb)) {
                let d = cut + u32::from(!open(nb));
                if from.get(&nb).is_none_or(|&(old, _)| d < old) {
                    from.insert(nb, (d, t));
                    if d == cut {
                        queue.push_front((nb, d));
                    } else {
                        queue.push_back((nb, d));
                    }
                }
            }
        }
        return Cuts::Stand;
    }
    if open(i) {
        return Cuts::Stand;
    }

    // A tree may stand here now. The open tiles beside it are still one
    // stretch if each leads to the next around its corner.
    let (x, y) = world.xy(i);
    let ring = [
        (0, -1),
        (1, -1),
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
    ]
    .map(|(dx, dy)| {
        let (a, b) = (x as i32 + dx, y as i32 + dy);
        (a >= 0 && b >= 0 && (a as u32) < world.width() && (b as u32) < world.height())
            .then(|| world.idx(a as u32, b as u32))
            .filter(|&j| open(j))
    });
    let sides: Vec<usize> = ring.iter().step_by(2).copied().flatten().collect();
    let joined = (0..8)
        .step_by(2)
        .filter(|&k| ring[k].is_some() && ring[k + 1].is_some() && ring[(k + 2) % 8].is_some())
        .count();
    if joined + 1 >= sides.len() {
        return Cuts::Stand;
    }
    // It may part them. Fine unless two parts each hold a meadow or a
    // crossing: then this tile is the way between them, and stays clear.
    let mut seen = std::collections::HashSet::new();
    let mut keyed = 0;
    for s in sides {
        if !seen.insert(s) {
            continue;
        }
        let mut has_key = false;
        let mut stack = vec![s];
        while let Some(t) = stack.pop() {
            has_key |= key(t);
            for nb in world.neighbors4(t) {
                if open(nb) && seen.insert(nb) {
                    stack.push(nb);
                }
            }
        }
        keyed += u32::from(has_key);
    }
    if keyed > 1 {
        Cuts::Add(vec![i as u32])
    } else {
        Cuts::Stand
    }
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
    fn felling_trees_never_makes_another_spring_up() {
        let cfg = SimConfig::embedded().unwrap();
        let mut w = worldgen::generate(42, &cfg.worldgen).unwrap();
        let cut_before = w.passage.clear.clone();
        let trees_before: Vec<bool> = (0..w.len()).map(|i| w.tree_at(i)).collect();
        // Fell every tenth tree to the stump, refreshing as the sim does.
        let felled: Vec<usize> = (0..w.len())
            .filter(|&i| trees_before[i])
            .step_by(10)
            .collect();
        for &t in &felled {
            while w.chop(t) {}
            w.refresh_passage();
        }
        for i in 0..w.len() {
            assert!(
                !w.tree_at(i) || trees_before[i],
                "a tree sprang up at {:?}",
                w.xy(i)
            );
            assert!(
                !cut_before[i] || w.passage.clear[i],
                "a cut closed at {:?}",
                w.xy(i)
            );
        }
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

    #[test]
    fn no_meadow_or_crossing_is_walled_in_by_the_woods() {
        let cfg = SimConfig::embedded().unwrap();
        for seed in [1, 3, 42] {
            let w = worldgen::generate(seed, &cfg.worldgen).unwrap();
            let open_land = |i: usize| passable(&w, i as u32) && w.terrain_at(i) != Terrain::Forest;
            let start = (0..w.len())
                .filter(|&i| open_land(i))
                .min_by_key(|&i| {
                    let (x, y) = w.xy(i);
                    x.abs_diff(w.width() / 2) + y.abs_diff(w.height() / 2)
                })
                .unwrap();
            let land = bfs(&w, start, |a, n| w.step_ok(a, n));
            let walk = bfs(&w, start, |a, n| {
                step_cost(&w, a as u32, n as u32).is_some()
            });
            let meadows = (0..w.len()).filter(|&i| land[i] && open_land(i)).count();
            let walled = (0..w.len())
                .filter(|&i| land[i] && open_land(i) && !walk[i])
                .count();
            assert!(
                walled * 100 < meadows,
                "seed {seed}: {walled} of {meadows} open tiles are walled in by trees or rocks"
            );
            let clear = (0..w.len())
                .filter(|&i| w.terrain_at(i) == Terrain::Forest && !w.tree_at(i))
                .count();
            let forest = (0..w.len())
                .filter(|&i| w.terrain_at(i) == Terrain::Forest)
                .count();
            assert!(
                clear * 2 < forest,
                "seed {seed}: the woods are cut down: {clear} of {forest} clear"
            );
        }
    }
}
