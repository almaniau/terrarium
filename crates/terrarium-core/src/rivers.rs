//! Brooks and rivers.
//!
//! The brooks of an island (`worldgen`) are one tile wide, and part nothing:
//! wherever one would, or would send the town a long way around, there is a
//! ford.
//!
//! Two rivers part the home island on purpose, one on either side of the
//! town where there is room: each springs somewhere inland and runs down to the
//! sea both ways, so what lies beyond takes a bridge. On a new island their course is looked
//! for once the camp is chosen (`run`), so that the town's side has enough to
//! live off. On an island people lived on before there were rivers it is one
//! drawn by hand (`data/rivers.ron`), or there are none.
//!
//! Determinism: the lines are bent with IEEE add, multiply, divide, floor, and
//! square root only, which are the same on every platform.

use std::collections::{BTreeMap, VecDeque};

use serde::Deserialize;

use crate::ai::Task;
use crate::bridge;
use crate::camp::{self, chebyshev, neighbors8};
use crate::catalog::Sale;
use crate::config::{SimConfig, WorldGenConfig};
use crate::passage::{land_level, tile_hash};
use crate::path::{beside, passable};
use crate::rng::SplitMix64;
use crate::sim::SimState;
use crate::terrain::{Resource, Terrain};
use crate::world::World;
use crate::worldgen::classify;

const SALT: u64 = 0x5403_0000_0000_0025;

/// Tunables from `data/rivers.ron`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RiversConfig {
    pub town: u32,
    pub near: u32,
    pub far: u32,
    pub farther: u32,
    pub clear: u32,
    pub share: (u32, u32),
    pub part: u32,
    pub reach: u32,
    pub trees: u32,
    pub stone: u32,
    pub berries: u32,
    pub tries: u32,
    pub looks: u32,
    pub drawn: Vec<Drawn>,
}

/// The rivers of one island, drawn by hand.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Drawn {
    pub seed: u64,
    pub lines: Vec<Line>,
}

/// Where a river passes, downhill from its spring, in tiles from the
/// north-west corner of the island. Two lines may share a spring.
pub type Line = Vec<(i32, i32)>;

impl RiversConfig {
    pub fn validate(&self) -> Result<(), String> {
        if self.near < self.clear || self.far < self.near || self.clear < 8 {
            return Err("a river passes at least 8 tiles off, and near <= far".into());
        }
        if self.share.0 >= self.share.1 || self.share.1 + 2 * self.part > 100 {
            return Err("the shares of the island do not add up".into());
        }
        if self
            .drawn
            .iter()
            .flat_map(|d| &d.lines)
            .any(|l| l.len() < 2)
        {
            return Err("a line needs a spring and an end".into());
        }
        Ok(())
    }
}

/// The widest stretch of brook that has a ford.
const FORD: usize = 3;

fn find(parent: &mut [u32], mut x: u32) -> u32 {
    while parent[x as usize] != x {
        parent[x as usize] = parent[parent[x as usize] as usize];
        x = parent[x as usize];
    }
    x
}

/// The fewest and shortest straight stretches of brook without which all the
/// land is joined that only brooks part. Sorted.
pub(crate) fn fords(terrain: &[Terrain], w: u32) -> Vec<usize> {
    let (w, n) = (w as usize, terrain.len());
    let land = |i: usize| !terrain[i].is_water();
    let beside = |i: usize| {
        [
            (i >= w).then(|| i - w),
            (i % w + 1 < w).then(|| i + 1),
            (i + w < n).then(|| i + w),
            (!i.is_multiple_of(w)).then(|| i - 1),
        ]
        .into_iter()
        .flatten()
    };
    let mut parent: Vec<u32> = (0..n as u32).collect();
    let mut join = |a: usize, b: usize| {
        let (a, b) = (find(&mut parent, a as u32), find(&mut parent, b as u32));
        parent[a as usize] = b;
        a != b
    };
    for i in (0..n).filter(|&i| land(i)) {
        if i % w + 1 < w && land(i + 1) {
            join(i, i + 1);
        }
        if i + w < n && land(i + w) {
            join(i, i + w);
        }
    }
    let mut ways = Vec::new();
    for i in (0..n).filter(|&i| land(i)) {
        for step in [1, w] {
            let same_row = |j: usize| step == w || j / w == i / w;
            let run: Vec<usize> = (1..=FORD + 1)
                .map(|k| i + k * step)
                .take_while(|&j| j < n && same_row(j) && terrain[j] == Terrain::River)
                .collect();
            let far = i + (run.len() + 1) * step;
            if (1..=FORD).contains(&run.len()) && far < n && same_row(far) && land(far) {
                let hash = tile_hash((i % w) as u32, (i / w) as u32);
                ways.push(((run.len(), hash, i, step), run, far));
            }
        }
    }
    ways.sort_unstable_by_key(|w| w.0);
    let mut out = Vec::new();
    for ((_, _, near, _), run, far) in ways {
        if join(near, far) {
            for &t in &run {
                join(near, t);
                for o in beside(t).filter(|&o| land(o)) {
                    join(near, o);
                }
            }
            out.extend(run);
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// What the ground of a ford is like.
pub(crate) fn ford_ground(elevation: u8, moisture: u8, cfg: &WorldGenConfig) -> Terrain {
    match classify(elevation, moisture, cfg) {
        t if t.is_water() || t == Terrain::Forest => Terrain::Grass,
        t => t,
    }
}

/// Give the brooks of an older world their fords.
pub(crate) fn lay_fords(world: &mut World, cfg: &WorldGenConfig) {
    let terrain: Vec<Terrain> = (0..world.len()).map(|i| world.terrain_at(i)).collect();
    for i in fords(&terrain, world.width()) {
        if !world.dug_at(i) {
            let ground = ford_ground(world.elevation_at(i), world.moisture_at(i), cfg);
            world.set_terrain(i, ground);
        }
    }
    world.refresh_passage();
    lead_over(world, cfg);
}

/// Land smaller than this may stay on its own.
const LARGE: u32 = 400;

/// Where a brook runs between two large stretches of land that join only up a
/// ledge or through a wood, there is a ford as well.
fn lead_over(world: &mut World, cfg: &WorldGenConfig) {
    let (w, n) = (world.width() as usize, world.len());
    let mut parent: Vec<u32> = (0..n as u32).collect();
    let mut size = vec![1u32; n];
    let mut join = |parent: &mut Vec<u32>, a: usize, b: usize| {
        let (a, b) = (find(parent, a as u32), find(parent, b as u32));
        if a != b {
            parent[a as usize] = b;
            size[b as usize] += size[a as usize];
        }
        (a != b, size[b as usize])
    };
    for i in (0..n).filter(|&i| passable(world, i as u32)) {
        for o in world.neighbors4(i).filter(|&o| o > i) {
            if passable(world, o as u32) && world.step_ok(i, o) {
                join(&mut parent, i, o);
            }
        }
    }
    let brook =
        |i: usize| world.terrain_at(i) == Terrain::River && !world.dug_at(i) && !world.river_at(i);
    let mut ways = Vec::new();
    for i in (0..n).filter(|&i| passable(world, i as u32)) {
        for step in [1, w] {
            let same_row = |j: usize| step == w || j / w == i / w;
            let run: Vec<usize> = (1..=FORD + 1)
                .map(|k| i + k * step)
                .take_while(|&j| j < n && same_row(j) && brook(j))
                .collect();
            let far = i + (run.len() + 1) * step;
            if (1..=FORD).contains(&run.len())
                && far < n
                && same_row(far)
                && passable(world, far as u32)
                && world.level_at(i) == world.level_at(far)
            {
                let hash = tile_hash((i % w) as u32, (i / w) as u32);
                ways.push(((run.len(), hash, i, step), run, far));
            }
        }
    }
    ways.sort_unstable_by_key(|w| w.0);
    let mut out = Vec::new();
    for ((_, _, near, _), run, far) in ways {
        let both = [near, far].map(|t| join(&mut parent, t, t).1);
        if both.iter().all(|&s| s >= LARGE) && join(&mut parent, near, far).0 {
            out.extend(run);
        }
    }
    for &i in &out {
        let ground = ford_ground(world.elevation_at(i), world.moisture_at(i), cfg);
        world.set_terrain(i, ground);
    }
    if !out.is_empty() {
        world.refresh_passage();
    }
}

/// How many tiles longer a walk around a brook in town may be.
const DETOUR: u32 = 40;
/// A town never needs more fords than this.
const MOST: usize = 12;

/// Steps from `from` to every tile that can be walked to in `most`.
fn walks(world: &World, from: usize, most: u32) -> Vec<u32> {
    let mut far = vec![u32::MAX; world.len()];
    far[from] = 0;
    let mut q = VecDeque::from([from]);
    while let Some(i) = q.pop_front() {
        if far[i] == most {
            break;
        }
        for n in world.neighbors4(i) {
            if far[n] == u32::MAX && passable(world, n as u32) && world.step_ok(i, n) {
                far[n] = far[i] + 1;
                q.push_back(n);
            }
        }
    }
    far
}

/// A brook within `near` tiles of the fire does not cut the town in two:
/// where going around it is a long way, there is a ford.
fn mend_town(world: &mut World, fire: u32, near: u32, cfg: &WorldGenConfig) {
    let (w, n) = (world.width() as usize, world.len());
    let mut done: Vec<usize> = Vec::new();
    for _ in 0..MOST {
        let far = walks(world, fire as usize, 4 * near);
        let brook = |i: usize| {
            world.terrain_at(i) == Terrain::River && !world.dug_at(i) && !world.river_at(i)
        };
        let mut best: Option<((u32, usize), Vec<usize>)> = None;
        for i in (0..n).filter(|&i| far[i] < u32::MAX) {
            if chebyshev(world.width(), i as u32, fire) > near {
                continue;
            }
            for step in [1, w, 1usize.wrapping_neg(), w.wrapping_neg()] {
                let tile = |k: usize| i.wrapping_add(step.wrapping_mul(k));
                let run: Vec<usize> = (1..=FORD + 1)
                    .map(tile)
                    .take_while(|&t| t < n && brook(t))
                    .collect();
                let to = tile(run.len() + 1);
                let good = (1..=FORD).contains(&run.len())
                    && to < n
                    && chebyshev(world.width(), to as u32, fire) <= near
                    && passable(world, to as u32)
                    && world.level_at(to) == world.level_at(i)
                    && far[to] > far[i].saturating_add(DETOUR)
                    && !done.contains(&run[0]);
                let key = (far[i] + run.len() as u32, i);
                if good && best.as_ref().is_none_or(|b| key < b.0) {
                    best = Some((key, run));
                }
            }
        }
        let Some((_, run)) = best else {
            return;
        };
        for &t in &run {
            let ground = ford_ground(world.elevation_at(t), world.moisture_at(t), cfg);
            world.set_terrain(t, ground);
        }
        done.extend(run);
        world.refresh_passage();
    }
}

// ------------------------------------------------------------ the course

/// A smooth wave between -1 and 1 that comes round every 2 pi, close to a
/// sine.
fn wave(x: f64) -> f64 {
    let t = x / std::f64::consts::TAU;
    let t = t - t.floor();
    if t < 0.5 {
        16.0 * t * (0.5 - t)
    } else {
        16.0 * (t - 0.5) * (t - 1.0)
    }
}

fn long((x, y): (f64, f64)) -> f64 {
    (x * x + y * y).sqrt()
}

/// A smooth line through `stops`, four samples a tile, winding a little.
fn winding(stops: &[(i32, i32)], salt: f64) -> Vec<(f64, f64)> {
    let last = stops.len() as i32 - 1;
    let p = |i: i32| {
        let (x, y) = stops[i.clamp(0, last) as usize];
        (f64::from(x) + 0.5, f64::from(y) + 0.5)
    };
    let mut line = Vec::new();
    let mut gone = 0.0;
    for i in 0..last {
        let (a, b, c, d) = (p(i - 1), p(i), p(i + 1), p(i + 2));
        let far = long((c.0 - b.0, c.1 - b.1)).max(1.0);
        let n = (far * 4.0) as u32;
        for k in 0..n {
            let t = f64::from(k) / f64::from(n);
            let of = |a: f64, b: f64, c: f64, d: f64| {
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t)
            };
            let side = ((c.1 - b.1) / far, (b.0 - c.0) / far);
            // Dead straight nowhere, but where lines meet they meet.
            let at = f64::from(i) + t;
            let ends = at.min(f64::from(last) - at).min(1.0);
            let sway = ends * 1.6 * wave(gone * 0.26 + salt);
            line.push((
                of(a.0, b.0, c.0, d.0) + side.0 * sway,
                of(a.1, b.1, c.1, d.1) + side.1 * sway,
            ));
            gone += 0.25;
        }
    }
    line
}

/// The part of the world a town's own island is.
#[derive(Clone, Copy)]
struct Island {
    corner: (u32, u32),
    size: (u32, u32),
}

impl Island {
    fn home(world: &World) -> Self {
        let corner = world.origin();
        let size = if corner == (0, 0) {
            (world.width(), world.height())
        } else {
            corner
        };
        Self { corner, size }
    }

    /// The tile there: maybe on the next island, which this one may touch.
    fn at(&self, world: &World, (x, y): (i32, i32)) -> Option<usize> {
        let x = u32::try_from(x + self.corner.0 as i32).ok()?;
        let y = u32::try_from(y + self.corner.1 as i32).ok()?;
        (x < world.width() && y < world.height()).then(|| world.idx(x, y))
    }

    /// Where a tile of the world is on the island.
    fn xy(&self, world: &World, t: usize) -> (i32, i32) {
        let (x, y) = world.xy(t);
        (
            x as i32 - self.corner.0 as i32,
            y as i32 - self.corner.1 as i32,
        )
    }

    fn tiles<'a>(&self, world: &'a World) -> impl Iterator<Item = usize> + use<'a> {
        let ((x, y), (w, h)) = (self.corner, self.size);
        (y..y + h).flat_map(move |y| (x..x + w).map(move |x| world.idx(x, y)))
    }
}

/// The sea, and the ponds an island came with.
fn is_sea(world: &World, i: usize) -> bool {
    let open = matches!(
        world.terrain_at(i),
        Terrain::DeepWater | Terrain::ShallowWater
    );
    open && !world.dug_at(i)
}

/// The tiles `lines` run over, and how high the water is on each. It springs
/// from a pool, never runs uphill, and lies level across. `after` lines were
/// laid before these: no two wind alike.
fn lay(world: &World, island: Island, lines: &[Line], after: usize) -> BTreeMap<usize, u8> {
    // The closest place on the line to each tile: how far off, and which.
    let mut near = Vec::new();
    for (n, stops) in lines.iter().enumerate() {
        let n = n + after;
        let line = winding(stops, n as f64 * 2.1);
        let mut close: BTreeMap<usize, (f64, usize)> = BTreeMap::new();
        for (k, &(x, y)) in line.iter().enumerate() {
            let gone = k as f64 / 4.0;
            let wide = 1.55 + 0.85 * wave(gone * 0.11 + n as f64).max(0.0);
            let pool = 1.8 * (1.0 - gone / 4.0).max(0.0);
            let r = wide + pool;
            for ty in (y - r) as i32 - 1..=(y + r) as i32 + 1 {
                for tx in (x - r) as i32 - 1..=(x + r) as i32 + 1 {
                    let d = long((f64::from(tx) + 0.5 - x, f64::from(ty) + 0.5 - y));
                    if d > r {
                        continue;
                    }
                    let Some(i) = island.at(world, (tx, ty)) else {
                        continue;
                    };
                    let best = close.entry(i).or_insert((d, k));
                    if d < best.0 {
                        *best = (d, k);
                    }
                }
            }
        }
        near.push((close, line.len()));
    }
    let height = |i: usize| match world.terrain_at(i) {
        _ if is_sea(world, i) => 0,
        // A brook it takes up does not pull it down into its bed.
        Terrain::River => land_level(world, i),
        _ => world.level_at(i),
    };
    let lows: Vec<Vec<u8>> = near
        .iter()
        .map(|(close, n)| {
            let mut low = vec![u8::MAX; *n];
            for (&i, &(_, k)) in close {
                low[k] = low[k].min(height(i));
            }
            low
        })
        .collect();
    let mut water: BTreeMap<usize, u8> = BTreeMap::new();
    for ((close, _), (n, low)) in near.iter().zip(lows.iter().enumerate()) {
        // All that leaves one spring leaves it at one height.
        let spring = lines.iter().zip(&lows).filter(|(l, _)| l[0] == lines[n][0]);
        let pool = spring.flat_map(|(_, low)| low.iter().take(16));
        let mut is = pool.copied().min().unwrap_or(0);
        let run: Vec<u8> = low
            .iter()
            .map(|&l| {
                is = is.min(l);
                is
            })
            .collect();
        for (&i, &(_, k)) in close {
            let old = water.entry(i).or_insert(run[k]);
            *old = (*old).min(run[k]);
        }
    }
    water.retain(|&i, _| !is_sea(world, i));
    water
}

fn let_run(world: &mut World, water: &BTreeMap<usize, u8>) {
    for (&i, &level) in water {
        world.run_river(i, level);
    }
    world.refresh_passage();
}

// ------------------------------------------------------------ a new island

/// What somebody at the fire can get to, with `water` in the way, and without
/// going farther than `out` tiles off the island. Ledges are no hindrance:
/// there are ramps.
fn side_of(
    world: &World,
    (island, out): (Island, u32),
    from: usize,
    water: &BTreeMap<usize, u8>,
) -> Vec<bool> {
    let ((x0, y0), (w, h)) = (island.corner, island.size);
    let within = |i: usize| {
        let (x, y) = world.xy(i);
        (x0.saturating_sub(out)..x0 + w + out).contains(&x)
            && (y0.saturating_sub(out)..y0 + h + out).contains(&y)
    };
    let mut seen = vec![false; world.len()];
    seen[from] = true;
    let mut next = vec![from];
    while let Some(t) = next.pop() {
        for n in world.neighbors4(t) {
            if !seen[n] && within(n) && !world.terrain_at(n).is_water() && !water.contains_key(&n) {
                seen[n] = true;
                next.push(n);
            }
        }
    }
    seen
}

/// Trees, stone, and berries on `side` near the fire.
fn stores(world: &World, fire: u32, reach: u32, side: impl Fn(usize) -> bool) -> [u32; 3] {
    let (w, h) = (world.width(), world.height());
    let (x, y) = world.xy(fire as usize);
    let mut n = [0; 3];
    for y in y.saturating_sub(reach)..=(y + reach).min(h - 1) {
        for x in x.saturating_sub(reach)..=(x + reach).min(w - 1) {
            let i = world.idx(x, y);
            if side(i) {
                n[0] += u32::from(world.tree_at(i));
                n[1] += u32::from(world.resource_at(i) == Resource::Stone);
                n[2] += u32::from(world.resource_at(i) == Resource::Berries);
            }
        }
    }
    n
}

/// How far off the island people go around a river, in tiles. Where it takes
/// more, by way of another island, a bridge is well worth it.
const OUT: u32 = 30;

/// Stretches of about 15 tiles one half of a river has at the most.
const LONGEST: u32 = 12;

/// One river past the fire: a line from coast to coast, `off` tiles away on
/// `side`, and its spring where the land is highest. Where it meets `other`,
/// it runs into that.
fn propose(
    world: &World,
    island: Island,
    fire: (f64, f64),
    (along, side): ((f64, f64), (f64, f64)),
    off: f64,
    other: &BTreeMap<usize, u8>,
    rng: &mut SplitMix64,
) -> Option<[Line; 2]> {
    let mut some = |most: u32| f64::from(rng.below(2 * most + 1)) - f64::from(most);
    let shift = some(12);
    let mid = (
        fire.0 + side.0 * off + along.0 * shift,
        fire.1 + side.1 * off + along.1 * shift,
    );
    let tile = |p: (f64, f64)| (p.0.floor() as i32, p.1.floor() as i32);
    let sea = |p| island.at(world, tile(p)).map(|i| is_sea(world, i));
    let joins = |p| {
        island
            .at(world, tile(p))
            .is_some_and(|i| other.contains_key(&i))
    };
    if sea(mid)? || joins(mid) {
        return None;
    }
    let mut arm = |ahead: f64| -> Option<Vec<(f64, f64)>> {
        // Rather away from the town than towards it.
        let lean = (some(45) + 10.0) / 100.0;
        let go = (
            along.0 * ahead + side.0 * lean,
            along.1 * ahead + side.1 * lean,
        );
        let mut stops = vec![mid];
        let mut at = mid;
        for _ in 0..LONGEST {
            let (step, bend) = (15.0 + some(3), some(5));
            let to = (
                at.0 + go.0 * step + side.0 * bend,
                at.1 + go.1 * step + side.1 * bend,
            );
            for k in 1..=16 {
                let t = f64::from(k) / 16.0;
                let p = (at.0 + (to.0 - at.0) * t, at.1 + (to.1 - at.1) * t);
                if joins(p) {
                    stops.push((p.0 + go.0, p.1 + go.1));
                    return Some(stops);
                }
                if sea(p)? {
                    // On into the sea, so its mouth is open.
                    stops.push((p.0 + go.0 * 3.0, p.1 + go.1 * 3.0));
                    return Some(stops);
                }
            }
            stops.push(to);
            at = to;
        }
        None
    };
    let (up, down) = (arm(-1.0)?, arm(1.0)?);
    let mut all: Vec<(i32, i32)> = up
        .iter()
        .rev()
        .chain(&down[1..])
        .map(|&p| tile(p))
        .collect();
    all.dedup();
    let high = |k: &usize| {
        let i = island.at(world, all[*k]);
        i.map_or((0, 0), |i| (land_level(world, i), world.elevation_at(i)))
    };
    let spring = (1..all.len().checked_sub(1)?).max_by_key(high)?;
    let mut back = all[..=spring].to_vec();
    back.reverse();
    Some([back, all[spring..].to_vec()])
}

/// How many bridges of at most `most` tiles could stand over `water` with one
/// end on `side`, counted along the river in steps of a bridge's width.
fn spots(
    world: &World,
    water: &BTreeMap<usize, u8>,
    most: u32,
    side: &[bool],
    cfg: &SimConfig,
) -> usize {
    let mut things = cfg.catalog.things.iter();
    let Some(thing) = things.find(|t| t.sale == Sale::Bridge && t.span == most) else {
        return 0;
    };
    let fits = |&(t, turn): &(usize, u8)| {
        let span = bridge::span(world, thing, t as u32, turn);
        span.is_ok_and(|s| s.is_level(world) && s.touches(side))
    };
    let two = |t: usize| world.xy(t).0.is_multiple_of(2) && world.xy(t).1.is_multiple_of(2);
    let all = water.keys().filter(|&&t| two(t));
    all.flat_map(|&t| [(t, 0), (t, 1)]).filter(fits).count()
}

/// A course for two rivers around a fire, if the island has room for one.
fn course(world: &World, fire: u32, seed: u64, cfg: &SimConfig) -> Option<BTreeMap<usize, u8>> {
    let c = &cfg.rivers;
    let island = Island::home(world);
    let mut rng = SplitMix64::new(seed ^ SALT);
    let from = neighbors8(world, fire)
        .into_iter()
        .find(|&t| crate::path::beside(world, t, fire))? as usize;
    let had = stores(world, fire, c.reach, |_| true);
    let want = [c.trees, c.stone, c.berries];
    let need: Vec<u32> = (0..3).map(|k| want[k].min(had[k] * 7 / 10)).collect();
    let land = island
        .tiles(world)
        .filter(|&i| !world.terrain_at(i).is_water());
    let land = land.count().max(1);
    let at = island.xy(world, fire as usize);
    let middle = (f64::from(at.0) + 0.5, f64::from(at.1) + 0.5);
    let none = BTreeMap::new();
    let near = (island, OUT);
    let whole = side_of(world, near, from, &none);
    let mut best: Option<(u32, BTreeMap<usize, u8>)> = None;
    let mut looked = 0;
    for k in 0..c.tries {
        if looked == c.looks {
            break;
        }
        // Farther and farther off, where there is no room close by: a camp on
        // the coast has the sea on one side of it.
        let far = c.far + k * c.farther / c.tries;
        let one = |ways: Option<(f64, f64)>, far, other: &_, rng: &mut SplitMix64| {
            let side = match ways {
                Some(s) => s,
                None => {
                    let mut d = || f64::from(rng.below(201)) - 100.0;
                    let d = (d(), d());
                    let n = long(d);
                    if !(30.0..=100.0).contains(&n) {
                        return None;
                    }
                    (d.0 / n, d.1 / n)
                }
            };
            let off = f64::from(c.near + rng.below(far - c.near + 1));
            let ways = ((-side.1, side.0), side);
            let lines = propose(world, island, middle, ways, off, other, rng)?;
            Some((lines, side))
        };
        let Some((first, side)) = one(None, far, &none, &mut rng) else {
            continue;
        };
        // The second on the other side of the town if it can be.
        let opposite = rng.below(2) == 0;
        let (ways, far) = if opposite {
            (Some((-side.0, -side.1)), far)
        } else {
            (None, far + c.farther)
        };
        let mut water = lay(world, island, &first, 0);
        let Some((second, _)) = one(ways, far, &water, &mut rng) else {
            continue;
        };
        let more = lay(world, island, &second, first.len());
        // Where they meet, the second comes down to the first.
        let uphill = |(&i, l): (&usize, &u8)| {
            let mut near = world.neighbors4(i).filter_map(|n| water.get(&n));
            !water.contains_key(&i) && near.any(|n| n > l)
        };
        if more.iter().any(uphill) {
            continue;
        }
        for (i, level) in more {
            water.entry(i).or_insert(level);
        }
        let close = |&i: &usize| chebyshev(world.width(), i as u32, fire) < c.clear;
        if water.keys().any(close) {
            continue;
        }
        looked += 1;
        let ours = side_of(world, near, from, &water);
        let mine = island.tiles(world).filter(|&i| ours[i]).count();
        let share = (mine * 100 / land) as u32;
        // The other parts, each at least so big.
        let mut seen = ours.clone();
        let mut parts = 0;
        for i in island.tiles(world) {
            if seen[i] || !whole[i] || water.contains_key(&i) {
                continue;
            }
            let part = side_of(world, near, i, &water);
            let size = island.tiles(world).filter(|&j| part[j]).count();
            parts += u32::from(size * 100 >= land * c.part as usize);
            for (s, p) in seen.iter_mut().zip(part) {
                *s |= p;
            }
        }
        if !(c.share.0..=c.share.1).contains(&share) || parts == 0 {
            continue;
        }
        let has = stores(world, fire, c.reach, |i| ours[i]);
        let shore = |i: usize| {
            let off = chebyshev(world.width(), i as u32, fire);
            let far = cfg.people.lands;
            ours[i]
                && (far.0..=far.1).contains(&off)
                && world.neighbors4(i).any(|n| is_sea(world, n))
        };
        if island.tiles(world).filter(|&i| shore(i)).count() < 12 {
            continue;
        }
        // Two parts beyond that take a bridge each are better than one, and
        // best of all if there is no way around at all.
        let all = side_of(world, (island, u32::MAX / 4), from, &water);
        let around = island.tiles(world).any(|i| all[i] && !ours[i]);
        let less = u32::from(around) * 100 + u32::from(parts < 2) * 200;
        let short: u32 = less
            + (0..3)
                .map(|k| need[k].saturating_sub(has[k]) * 100 / need[k].max(1))
                .sum::<u32>();
        if best.as_ref().is_some_and(|b| short >= b.0) {
            continue;
        }
        let mut with = world.clone();
        let_run(&mut with, &water);
        let bridges = (
            spots(&with, &water, 3, &ours, cfg),
            spots(&with, &water, 5, &ours, cfg),
        );
        if bridges.0 < 3 || bridges.1 < 10 {
            continue;
        }
        if short == 0 {
            return Some(water);
        }
        best = Some((short, water));
    }
    best.map(|b| b.1)
}

/// Let the rivers of a new island run.
pub(crate) fn run(s: &mut SimState, cfg: &SimConfig) {
    // Sandbars join the islands where no brook had land on both sides yet.
    lay_fords(&mut s.world, &cfg.worldgen);
    s.sync_structures();
    mend_town(&mut s.world, s.camp.tile, cfg.rivers.town, &cfg.worldgen);
    if let Some(water) = course(&s.world, s.camp.tile, s.seed, cfg) {
        let_run(&mut s.world, &water);
        s.bring_over();
    }
}

// ------------------------------------------------------------ an older one

impl SimState {
    /// A town from before v25, where bridges came by themselves: they go. Its
    /// brooks have fords instead, and if rivers were drawn for the island,
    /// they run now. Whoever is on the wrong side comes over first.
    pub(crate) fn take_free_bridges(&mut self, cfg: &SimConfig) {
        lay_fords(&mut self.world, &cfg.worldgen);
        let drawn = cfg.rivers.drawn.iter().find(|d| d.seed == self.seed);
        if let Some(d) = drawn {
            let water = lay(&self.world, Island::home(&self.world), &d.lines, 0);
            if !self.is_in_the_way(&water, cfg) {
                let_run(&mut self.world, &water);
            }
        }
        self.sync_structures();
        mend_town(
            &mut self.world,
            self.camp.tile,
            cfg.rivers.town,
            &cfg.worldgen,
        );
        self.bring_over();
    }

    /// A building, a field, or something the player put there or had dug,
    /// planted, or leveled is on `water`, or right beside it.
    fn is_in_the_way(&self, water: &BTreeMap<usize, u8>, cfg: &SimConfig) -> bool {
        let world = &self.world;
        let mut taken = vec![self.camp.tile];
        for b in &self.buildings {
            taken.extend(camp::footprint(world, b.kind, b.tile));
        }
        for p in &self.overseer.placed {
            taken.extend(self.placed_tiles(p, cfg));
        }
        let beside = |&t: &u32| {
            let mut near = neighbors8(world, t).into_iter().chain([t]);
            near.any(|n| water.contains_key(&(n as usize)))
        };
        taken.iter().any(beside)
            || water.keys().any(|&i| {
                world.terrain_at(i) == Terrain::Farmland
                    || world.growth_at(i).is_some()
                    || world.dug_at(i)
            })
    }

    /// Whoever cannot walk to the fire any more is beside it now.
    pub(crate) fn bring_over(&mut self) {
        let reach = self.walked();
        let door = camp::doorstep(&self.world, &self.camp);
        for v in &mut self.villagers {
            let near = neighbors8(&self.world, v.tile);
            // A way out of what they stand in, and not up a ledge.
            let out = |n: u32| reach.has(n) && beside(&self.world, n, v.tile);
            if !reach.has(v.tile) && !near.into_iter().any(out) {
                (v.tile, v.next, v.progress) = (door, None, 0);
                v.path.clear();
                v.failed_targets.clear();
                v.sleeping = false;
                v.task = Task::idle();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn land(rows: &[&str]) -> (Vec<Terrain>, u32) {
        let of = |c: char| match c {
            '~' => Terrain::River,
            'o' => Terrain::DeepWater,
            _ => Terrain::Grass,
        };
        let all = rows.iter().flat_map(|r| r.chars().map(of)).collect();
        (all, rows[0].len() as u32)
    }

    #[test]
    fn a_brook_that_parts_the_land_has_one_ford() {
        let (t, w) = land(&["..~...", "..~...", "..~...", "..~..."]);
        assert_eq!(fords(&t, w).len(), 1);
        // One that does not has none, nor has the sea.
        let (t, w) = land(&["..~...", "..~...", "......"]);
        assert!(fords(&t, w).is_empty());
        let (t, w) = land(&["..o...", "..o...", "..o..."]);
        assert!(fords(&t, w).is_empty());
    }

    #[test]
    fn a_ford_is_as_short_as_it_can_be_and_nothing_wide_has_one() {
        let (t, w) = land(&["..~~~..", "..~~...", "..~~~.."]);
        assert_eq!(fords(&t, w), [9, 10]);
        let (t, w) = land(&["..~~~~..", "..~~~~.."]);
        assert!(fords(&t, w).is_empty());
    }

    #[test]
    fn the_wave_is_close_to_a_sine() {
        for k in -200..200 {
            let x = f64::from(k) * 0.1;
            assert!((wave(x) - x.sin()).abs() < 0.07, "{x}");
        }
    }

    #[test]
    fn three_parts_take_two_fords() {
        let (t, w) = land(&["..~..", "..~..", "~~~~~", "....."]);
        assert_eq!(fords(&t, w).len(), 2);
    }
}
