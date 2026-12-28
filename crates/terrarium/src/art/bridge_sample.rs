//! Rivers that divide the island, and bridges over them, drawn from a town
//! without a window.

use terrarium_core::terrain::{Resource, Terrain};
use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState};

use super::book::View;
use super::canvas::{Canvas, Rgb, hex};
use super::decor::edge;
use super::kit::{O, TILE};
use super::land_sample::scene;
use super::light_sample::at_hour;
use super::preview::Light;
use super::sprigs_sample::{Folk, Stage, folk};
use super::turf_sample::far_of;
use super::water_sample::town;
use super::year::Look;
use crate::render::paint;
use crate::render::paths::worn_paths;

type Tile = (i32, i32);

/// The island from above, `across` tiles from `from`, at 4 pixels a tile.
fn chart(sim: &SimState, look: Look, from: Tile, (tw, th): Tile) -> Canvas {
    let side = paint::map_side(&sim.world);
    let mut all = vec![0; (side * sim.world.height() * paint::MAP_PX * 4) as usize];
    paint::paint_map(&sim.world, look, &mut all);
    let px = paint::MAP_PX as i32;
    let part: Vec<u8> = (0..th * px)
        .flat_map(|y| {
            let a = ((from.1 * px + y) * side as i32 + from.0 * px) as usize * 4;
            all[a..a + (tw * px * 4) as usize].iter().copied()
        })
        .collect();
    let mut c = Canvas::from_rgba(tw * px, th * px, &part).expect("whole");
    let w = sim.world.width() as i32;
    let level = |x: i32, y: i32| sim.world.level_at((y * w + x) as usize);
    for y in 0..th - 1 {
        for x in 0..tw - 1 {
            let at = level(from.0 + x, from.1 + y);
            if at != level(from.0 + x + 1, from.1 + y) {
                c.rect_a(x * px + px - 1, y * px, 1, px, O, 0.35);
            }
            if at != level(from.0 + x, from.1 + y + 1) {
                c.rect_a(x * px, y * px + px - 1, px, 1, O, 0.35);
            }
        }
    }
    for b in &sim.buildings {
        let (x, y) = (
            (b.tile as i32 % w - from.0) * px,
            (b.tile as i32 / w - from.1) * px,
        );
        c.rect(x - 3, y - 4, 10, 9, O);
        c.rect(x - 2, y - 3, 8, 7, hex(0xe0473f));
        c.rect(x - 2, y + 1, 8, 3, hex(0xfffaf0));
    }
    let (x, y) = (
        sim.camp.tile as i32 % w - from.0,
        sim.camp.tile as i32 / w - from.1,
    );
    c.disc(x * px + 2, y * px + 2, 6, O);
    c.disc(x * px + 2, y * px + 2, 5, hex(0xffcf6a));
    c
}

/// The corner of the home island on the map of the world.
const HOME: Tile = (256, 256);

/// A way the rivers could run: lines downhill, from where water springs (or
/// leaves another line) to the sea, in tiles of the island.
struct Course {
    name: &'static str,
    lines: &'static [&'static [Tile]],
}

const COURSES: [Course; 3] = [
    Course {
        name: "1-two-rivers",
        lines: &[
            &[
                (90, 143),
                (81, 131),
                (79, 119),
                (68, 109),
                (54, 113),
                (34, 108),
            ],
            &[(90, 143), (97, 158), (91, 171), (99, 184), (109, 198)],
            &[
                (129, 146),
                (135, 139),
                (142, 130),
                (137, 118),
                (145, 106),
                (144, 90),
            ],
            &[(129, 146), (126, 158), (122, 172), (121, 186), (117, 200)],
        ],
    },
    Course {
        name: "2-close-by",
        lines: &[
            &[
                (92, 142),
                (85, 129),
                (83, 114),
                (84, 100),
                (91, 88),
                (101, 78),
                (112, 69),
                (126, 62),
            ],
            &[(92, 142), (98, 158), (99, 174), (109, 198)],
            &[
                (124, 144),
                (131, 134),
                (128, 122),
                (133, 110),
                (129, 99),
                (132, 86),
            ],
            &[(124, 144), (124, 160), (119, 176), (118, 200)],
        ],
    },
    Course {
        name: "3-one-fork",
        lines: &[
            &[
                (92, 142),
                (88, 128),
                (83, 114),
                (90, 100),
                (100, 90),
                (112, 82),
                (128, 76),
            ],
            &[(90, 100), (76, 97), (64, 105), (52, 111), (34, 108)],
            &[(92, 142), (97, 158), (91, 171), (99, 184), (109, 198)],
        ],
    },
];

/// A smooth line through `stops`, four samples a tile, winding a little.
fn winding(stops: &[Tile], salt: f32) -> Vec<(f32, f32)> {
    let p = |i: i32| {
        let (x, y) = stops[i.clamp(0, stops.len() as i32 - 1) as usize];
        (x as f32 + 0.5, y as f32 + 0.5)
    };
    let mut line = Vec::new();
    let mut gone = 0.0f32;
    for i in 0..stops.len() as i32 - 1 {
        let (a, b, c, d) = (p(i - 1), p(i), p(i + 1), p(i + 2));
        let long = (c.0 - b.0).hypot(c.1 - b.1);
        let n = (long * 4.0) as i32;
        for k in 0..n {
            let t = k as f32 / n as f32;
            let of = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t)
            };
            let side = ((c.1 - b.1) / long, (b.0 - c.0) / long);
            // Dead straight nowhere, but where lines meet they meet.
            let ends = ((i as f32 + t).min(stops.len() as f32 - 1.0 - i as f32 - t)).min(1.0);
            let sway = ends * 1.6 * (gone * 0.26 + salt).sin();
            line.push((
                of(a.0, b.0, c.0, d.0) + side.0 * sway,
                of(a.1, b.1, c.1, d.1) + side.1 * sway,
            ));
            gone += 0.25;
        }
    }
    line
}

/// Let the rivers of `course` run.
fn let_run(sim: &mut SimState, course: &Course) {
    let w = sim.world.width() as i32;
    let at = |x: i32, y: i32| ((HOME.1 + y) * w + HOME.0 + x) as usize;
    let mut water = std::collections::BTreeMap::new();
    for (n, stops) in course.lines.iter().enumerate() {
        let line = winding(stops, n as f32 * 2.1);
        let mut near: std::collections::BTreeMap<Tile, (f32, usize)> = Default::default();
        for (k, &(x, y)) in line.iter().enumerate() {
            let gone = k as f32 / 4.0;
            let wide = 1.55 + 0.85 * (gone * 0.11 + n as f32).sin().max(0.0);
            // A spring is a pool, and there is another on the way.
            let pool = 1.8 * (1.0 - gone / 4.0).max(0.0);
            let r = wide + if stops[0].1 > 135 { pool } else { 0.0 };
            for ty in (y - r) as i32 - 1..=(y + r) as i32 + 1 {
                for tx in (x - r) as i32 - 1..=(x + r) as i32 + 1 {
                    let d = (tx as f32 + 0.5 - x).hypot(ty as f32 + 0.5 - y);
                    if d <= r && near.get(&(tx, ty)).is_none_or(|o| d < o.0) {
                        near.insert((tx, ty), (d, k));
                    }
                }
            }
        }
        // It never runs uphill.
        let mut low = vec![9u8; line.len()];
        for (&(x, y), &(_, k)) in &near {
            low[k] = low[k].min(sim.world.level_at(at(x, y)));
        }
        let mut is = 9;
        for l in &mut low {
            is = is.min(*l);
            *l = is;
        }
        for ((x, y), (_, k)) in near {
            let old = water.entry((x, y)).or_insert(low[k]);
            *old = (*old).min(low[k]);
        }
    }
    for ((x, y), level) in water {
        let i = at(x, y);
        if sim.world.terrain_at(i).is_water() && !sim.world.dug_at(i) && level == 0 {
            continue;
        }
        let r = i as u32;
        for b in &sim.buildings {
            let (dx, dy) = (
                (b.tile as i32 % w - HOME.0 - x).abs(),
                (b.tile as i32 / w - HOME.1 - y).abs(),
            );
            assert!(
                dx.max(dy) > 4,
                "{} runs into a building at {x},{y} ({r})",
                course.name
            );
        }
        sim.world.clear_resource(i);
        sim.world.set_dug(i, true);
        sim.world.set_terrain(i, Terrain::ShallowWater);
        sim.world.set_level(i, level);
    }
    sim.world.refresh_passage();
}

/// What can be walked to from the fire without a bridge, within the island.
fn walked(sim: &SimState) -> Vec<bool> {
    let world = &sim.world;
    let w = world.width() as i32;
    let start = sim.camp.tile as usize;
    let mut seen = vec![false; world.len()];
    let mut next = vec![start];
    seen[start] = true;
    while let Some(a) = next.pop() {
        for b in world.neighbors4(a) {
            let (x, y) = (b as i32 % w - HOME.0, b as i32 / w - HOME.1);
            let home = (0..256).contains(&x) && (0..256).contains(&y);
            if home && !seen[b] && !world.bridge_at(b) && world.step_ok(a, b) {
                seen[b] = true;
                next.push(b);
            }
        }
    }
    seen
}

fn measure(name: &str, sim: &SimState) {
    let world = &sim.world;
    let w = world.width() as i32;
    let seen = walked(sim);
    let fire = (sim.camp.tile as i32 % w, sim.camp.tile as i32 / w);
    let far = |i: usize| {
        (i as i32 % w - fire.0)
            .abs()
            .max((i as i32 / w - fire.1).abs())
    };
    let home = |i: &usize| {
        let (x, y) = (*i as i32 % w - HOME.0, *i as i32 / w - HOME.1);
        (0..256).contains(&x) && (0..256).contains(&y)
    };
    let land = (0..world.len())
        .filter(home)
        .filter(|&i| !world.terrain_at(i).is_water());
    let (all, ours) = land.fold((0, 0), |n, i| (n.0 + 1, n.1 + i32::from(seen[i])));
    let near = (0..world.len())
        .filter(|&i| seen[i] && far(i) <= 32)
        .count();
    let homes = sim
        .buildings
        .iter()
        .filter(|b| world.neighbors4(b.tile as usize).any(|i| seen[i]));
    let folk = sim
        .villagers
        .iter()
        .filter(|v| seen[v.tile as usize])
        .count();
    let river = (0..world.len()).filter(|&i| world.dug_at(i)).map(far).min();
    let trees = (0..world.len())
        .filter(|&i| seen[i] && far(i) <= 48 && world.tree_at(i))
        .count();
    let of = |r: Resource| {
        (0..world.len())
            .filter(|&i| seen[i] && world.resource_at(i) == r && far(i) <= 48)
            .count()
    };
    println!(
        "{name}: town's part {ours} of {all} tiles ({}%), {near} within 32; {} of {} buildings, {folk} of {} people; river {river:?} tiles off; within 48: {trees} trees, {} stone, {} berries, {} clay, {} iron",
        ours * 100 / all,
        homes.count(),
        sim.buildings.len(),
        sim.villagers.len(),
        of(Resource::Stone),
        of(Resource::Berries),
        of(Resource::Clay),
        of(Resource::IronOre)
    );
}

/// A bridge that stands in a picture.
#[derive(Clone, Copy, Debug)]
struct Built {
    style: Style,
    /// The first tile of water, to the north west, of the world.
    at: Tile,
    n: i32,
    across: bool,
}

/// Where a bridge nearest to `goal` (on the island) can stand.
fn place(sim: &SimState, style: Style, goal: Tile, across: bool) -> Option<Built> {
    let world = &sim.world;
    let w = world.width() as i32;
    let i = |(x, y): Tile| (y * w + x) as usize;
    let wet = |t: Tile| world.terrain_at(i(t)).is_water();
    let goal = (goal.0 + HOME.0, goal.1 + HOME.1);
    let mut spots: Vec<Tile> = (-16..=16)
        .flat_map(|b| (-16..=16).map(move |a| (goal.0 + a, goal.1 + b)))
        .collect();
    spots.sort_by_key(|p| (p.0 - goal.0).pow(2) + (p.1 - goal.1).pow(2));
    let go = |(x, y): Tile, k: i32, side: i32| {
        if across {
            (x + k, y + side)
        } else {
            (x + side, y + k)
        }
    };
    spots.into_iter().find_map(|at| {
        let most = match style {
            Log => 3,
            Rope | Stone => 4,
            Brick | Covered => 5,
        };
        let n = (3..=most).find(|&n| {
            let banks = [-2, -1, n, n + 1];
            let ends = banks.iter().flat_map(|&k| [go(at, k, 0), go(at, k, 1)]);
            let level = world.level_at(i(go(at, -1, 0)));
            let firm = |t: Tile| {
                !wet(t)
                    && world.level_at(i(t)) == level
                    && !world.tree_at(i(t))
                    && world.crossing_at(i(t)) == 0
            };
            let half = |side: i32| (0..n).filter(|&k| wet(go(at, k, side))).count() as i32;
            ends.into_iter().all(firm)
                && half(0) >= n - 1
                && half(1) >= n - 1
                && (0..n).all(|k| wet(go(at, k, 0)) || wet(go(at, k, 1)))
        })?;
        Some(Built {
            style,
            at,
            n,
            across,
        })
    })
}

/// 20 x 11 tiles from `from`, with bridges, and people on them.
fn near(sim: &SimState, cfg: &SimConfig, from: Tile, bridges: &[Built], busy: bool) -> Canvas {
    let mut s = scene(sim, cfg, from, 0.0);
    let painter = paint::Painter::with_town(Look::today(sim, cfg), Some(sim.camp.tile));
    let built: Vec<_> = sim.buildings.iter().map(|b| (b.kind, b.tile)).collect();
    let worn = worn_paths(&sim.world, sim.camp.tile, &built, 40_000);
    let (x, y) = (from.0 * TILE, from.1 * TILE);
    painter.stamp_clutter(&mut s.ground, &sim.world, &worn, x, y, true);
    for b in bridges {
        let at = (b.at.0 - from.0, b.at.1 - from.1);
        if at.0 < -8 || at.1 < -8 || at.0 > 24 || at.1 > 16 {
            continue;
        }
        if b.across {
            let foot = (at.0 * TILE + b.n * TILE / 2, at.1 * TILE + 19);
            let who = [
                walks((foot.0 - 9, foot.1), "cheery", 2, false),
                walks(
                    (foot.0 + b.n * TILE / 2 + 34, foot.1 + 3),
                    "cheery",
                    5,
                    true,
                ),
            ];
            lay_across(&mut s, b.style, b.n, at, if busy { &who } else { &[] });
        } else {
            lay_along(&mut s, b.style, b.n, at);
        }
    }
    s.render(Light::Day).crop(0, 0, 1280, 704)
}

pub fn all() -> Vec<(String, Canvas)> {
    let (cfg, mut sim) = town();
    at_hour(&mut sim, &cfg, (6, 14), 11 * 60);
    let look = Look::today(&sim, &cfg);
    measure("today", &sim);
    let mut out = sheet(Season::Summer);
    out.push((
        "bridge-map-today".into(),
        chart(&sim, look, HOME, (200, 210)),
    ));
    // On each course, a bridge on either side of the town.
    let wanted: [[(Style, Tile, bool); 2]; 3] = [
        [(Stone, (138, 118), true), (Rope, (81, 124), true)],
        [(Brick, (131, 113), true), (Log, (84, 114), true)],
        [(Covered, (84, 116), true), (Brick, (103, 87), false)],
    ];
    for (c, wanted) in COURSES.iter().zip(wanted) {
        let mut s = sim.clone();
        let_run(&mut s, c);
        measure(c.name, &s);
        let bridges: Vec<Built> = wanted
            .into_iter()
            .filter_map(|(style, goal, across)| place(&s, style, goal, across))
            .collect();
        for b in &bridges {
            println!(
                "  {b:?} on the island {:?}",
                (b.at.0 - HOME.0, b.at.1 - HOME.1)
            );
        }
        let mut map = chart(&s, look, HOME, (200, 210));
        for b in &bridges {
            let (x, y) = ((b.at.0 - HOME.0) * 4, (b.at.1 - HOME.1) * 4);
            let (w, h) = if b.across {
                (b.n * 4 + 6, 8)
            } else {
                (8, b.n * 4 + 6)
            };
            let (x, y) = if b.across { (x - 3, y) } else { (x, y - 3) };
            map.rect(x - 1, y - 1, w + 2, h + 2, O);
            map.rect(x, y, w, h, hex(0xffcf6a));
        }
        out.push((format!("bridge-map-{}", c.name), map));
        for (k, b) in bridges.iter().enumerate() {
            let from = (b.at.0 - 8, b.at.1 - 5);
            out.push((
                format!("bridge-near-{}-{k}", c.name),
                near(&s, &cfg, from, &bridges, true),
            ));
        }
        let fire = (sim.camp.tile as i32 % 768, sim.camp.tile as i32 / 768);
        let wide = (fire.0 - 40, fire.1 - 22);
        let far = far_of(wide, |at| near(&s, &cfg, at, &bridges, false));
        out.push((format!("bridge-far-{}", c.name), far));
    }
    out
}

/// The bridges to choose from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Style {
    Log,
    Rope,
    Stone,
    Brick,
    Covered,
}

use Style::*;

const STYLES: [Style; 5] = [Log, Rope, Stone, Brick, Covered];

const BARK: [Rgb; 4] = [hex(0xd9a56c), hex(0xb67e4c), hex(0x8f5e3b), hex(0x6b4636)];
const PLANKS: [Rgb; 4] = [hex(0xe8c088), hex(0xd3a469), hex(0xb18050), hex(0x7f5640)];
const ROPES: [Rgb; 2] = [hex(0xf0dcae), hex(0xc0a070)];
const SLAB: [Rgb; 4] = [hex(0xe4ddd2), hex(0xc6bdb4), hex(0xa1979a), hex(0x7a7180)];
const WORN: [Rgb; 4] = [hex(0xf0dfc0), hex(0xdcc8a6), hex(0xb9a288), hex(0x94806f)];
const REDS: [Rgb; 4] = [hex(0xe29a78), hex(0xc87558), hex(0xa25648), hex(0x7a3f3f)];
const PALE: [Rgb; 3] = [hex(0xfff6e4), hex(0xe9dcc6), hex(0xc4b3a4)];
const SHINGLE: [Rgb; 4] = [hex(0xf08a72), hex(0xd9604f), hex(0xb34545), hex(0x86343f)];
const MOSS: [Rgb; 2] = [hex(0x9ccf6a), hex(0x5fa653)];
const UNDER: Rgb = hex(0x2f4a68);

fn speck(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^ (h >> 15)
}

/// How far a deck reaches onto either bank, and where its back edge is on
/// its picture.
const LAND: i32 = 12;
const BACK: i32 = 40;
const DEEP: i32 = 22;

struct Span {
    /// What people walk on and what is behind them; what is before them.
    under: Canvas,
    over: Canvas,
    /// How much higher (or lower) people stand along it.
    lift: Vec<i32>,
}

/// Stones or bricks laid in rows.
fn laid(x: i32, y: i32, (w, h): Tile, ramp: &[Rgb; 4]) -> Rgb {
    let row = y.div_euclid(h);
    let along = x + row.rem_euclid(2) * w / 2;
    if y.rem_euclid(h) == h - 1 || along.rem_euclid(w) == w - 1 {
        return ramp[2];
    }
    match speck(along.div_euclid(w), row) % 5 {
        0 => ramp[0],
        _ if y.rem_euclid(h) == 0 => ramp[0],
        _ => ramp[1],
    }
}

/// A bridge that runs from west to east over `n` tiles of water.
fn across(style: Style, n: i32) -> Span {
    let w = n * TILE + 2 * LAND;
    let (mut c, mut f) = (Canvas::new(w, 80), Canvas::new(w, 80));
    let high = match style {
        Log => 0.0,
        Rope => -4.0,
        Stone => 7.0,
        Brick => 8.0,
        Covered => 3.0,
    };
    let lift: Vec<i32> = (0..w)
        .map(|x| {
            let t = (x - 5).clamp(0, w - 10) as f32 / (w - 10) as f32;
            (high * (t * std::f32::consts::PI).sin()).round() as i32
        })
        .collect();
    let front = BACK + DEEP;
    for x in 1..w - 1 {
        let l = lift[x as usize];
        let wet = x >= LAND && x < w - LAND;
        for y in BACK..front {
            let (v, ends) = (y - BACK, x < 3 || x >= w - 3);
            let col = match style {
                Log => {
                    // Five trunks side by side, none quite as long as the next.
                    let (k, r) = (v / 5, v % 5);
                    let short = [3, 0, 4, 1, 2][k.min(4) as usize];
                    if v >= 22 || x < short || x >= w - (4 - short) {
                        continue;
                    }
                    let knot = speck(x / 3, k * 7).is_multiple_of(19);
                    match r {
                        4 => BARK[3],
                        0 => BARK[0],
                        _ if knot => BARK[2],
                        3 => BARK[2],
                        _ => BARK[1],
                    }
                }
                Rope => {
                    // Boards with the water showing between them.
                    if !(2..20).contains(&v) || (x % 6 == 5 && wet) {
                        continue;
                    }
                    match (x % 6, v) {
                        (5, _) => PLANKS[3],
                        (0, _) | (_, 2) => PLANKS[0],
                        (4, _) => PLANKS[2],
                        _ => PLANKS[1],
                    }
                }
                Stone => laid(x, v, (7, 5), &WORN),
                Brick => {
                    if (4..18).contains(&v) {
                        laid(x, v, (8, 4), &REDS)
                    } else {
                        PALE[1]
                    }
                }
                Covered => match (x % 5, ends) {
                    (4, _) => PLANKS[2],
                    (0, _) => PLANKS[0],
                    _ => PLANKS[1],
                },
            };
            c.put(x, y - l, col);
        }
    }
    let half = w / 2;
    match style {
        Log => {
            // The ends of the trunks, and stakes that hold them.
            for x in 1..w - 1 {
                f.put(x, front, BARK[3]);
            }
            for x in [LAND + 1, half - 2, w - LAND - 4] {
                f.rect(x, front - 5, 4, 14, BARK[2]);
                f.rect(x, front - 5, 1, 14, BARK[0]);
                f.rect(x, front - 7, 4, 2, PLANKS[0]);
                c.rect(x, BACK - 6, 4, 8, BARK[2]);
                c.rect(x, BACK - 7, 4, 2, PLANKS[0]);
            }
            for (x, y) in [(9, 0), (w - 16, 11), (half + 7, 5)] {
                c.rect(x, BACK + y, 5, 2, MOSS[1]);
                c.rect(x + 1, BACK + y, 3, 1, MOSS[0]);
            }
        }
        Rope => {
            for (c, foot) in [(&mut c, BACK + 3), (&mut f, front - 1)] {
                // Two ropes that hang from post to post, tied to the boards.
                for x in 4..w - 4 {
                    let l = lift[x as usize];
                    let t = (x - 4) as f32 / (w - 9) as f32;
                    let sag = (7.0 * (t * std::f32::consts::PI).sin()).round() as i32;
                    c.put(x, foot - 15 + sag, ROPES[0]);
                    c.put(x, foot - 14 + sag, ROPES[1]);
                    if x % 6 == 2 {
                        for y in foot - 13 + sag..foot - l {
                            c.put(x, y, ROPES[1]);
                        }
                    }
                    c.put(x, foot - l, ROPES[1]);
                }
                for x in [2, w - 7] {
                    c.rect(x, foot - 18, 5, 21, BARK[1]);
                    c.rect(x, foot - 18, 1, 21, BARK[0]);
                    c.rect(x + 4, foot - 18, 1, 21, BARK[3]);
                    c.rect(x, foot - 19, 5, 2, PLANKS[0]);
                    c.rect(x, foot - 14, 5, 2, ROPES[0]);
                }
            }
        }
        Stone | Brick => {
            let ramp = if style == Stone { &SLAB } else { &REDS };
            let brick = if style == Stone { (8, 5) } else { (6, 3) };
            // One arch for a small river, two for a wide one.
            let arches = if n >= 4 { 2 } else { 1 };
            let room = (w - 2 * LAND) / arches;
            for x in 1..w - 1 {
                let l = lift[x as usize];
                // The wall behind, its cap lit.
                for y in BACK - 6..BACK + 1 {
                    c.put(x, y - l, laid(x, y, brick, ramp));
                }
                c.rect(
                    x,
                    BACK - 8 - l,
                    1,
                    2,
                    if style == Stone { SLAB[0] } else { PALE[0] },
                );
                c.put(
                    x,
                    BACK - 6 - l,
                    if style == Stone { SLAB[2] } else { PALE[2] },
                );
                // It keeps the sun off the foot of the deck.
                c.rect_a(x, BACK + 1 - l, 1, 2, O, 0.22);
                // The wall before, down to the water.
                let down = front + 12;
                for y in front - 7 - l..down {
                    f.put(x, y, laid(x, y + l, brick, ramp));
                }
                f.rect(
                    x,
                    front - 8 - l,
                    1,
                    2,
                    if style == Stone { SLAB[0] } else { PALE[0] },
                );
                f.put(
                    x,
                    front - 6 - l,
                    if style == Stone { SLAB[3] } else { PALE[2] },
                );
                if x >= LAND && x < w - LAND {
                    let k = (x - LAND) % room;
                    let u = (k as f32 + 0.5 - room as f32 / 2.0) / (room as f32 / 2.0 - 3.0);
                    if u.abs() < 1.0 {
                        let up = ((1.0 - u * u).sqrt() * (9.0 + l as f32)).round() as i32;
                        for y in down - up..down {
                            f.put(x, y, if y < down - 5 { UNDER } else { hex(0x36608f) });
                        }
                        f.put(x, down - up - 1, ramp[0]);
                        f.put(x, down - up, ramp[3]);
                    }
                } else {
                    for y in down - 7..down {
                        f.set(x, y, [0; 4]);
                    }
                }
            }
            for x in [1, w - 8] {
                for (c, y) in [(&mut c, BACK - 12), (&mut f, front - 12)] {
                    let tones = if style == Stone {
                        [SLAB[0], SLAB[1], SLAB[3]]
                    } else {
                        PALE
                    };
                    c.rect(x, y, 7, 17, tones[1]);
                    c.rect(x, y, 1, 17, tones[0]);
                    c.rect(x + 6, y, 1, 17, tones[2]);
                    c.rect(x, y, 7, 2, tones[0]);
                    if style == Brick {
                        // A lantern on every post.
                        c.rect(x + 1, y - 7, 5, 7, O);
                        c.rect(x + 2, y - 6, 3, 5, hex(0xffcf6a));
                        c.rect(x + 2, y - 6, 1, 4, hex(0xfff0b4));
                        c.rect(x + 2, y - 8, 3, 1, O);
                    }
                }
            }
            if style == Stone {
                for (x, y) in [(10, 1), (w - 19, 4), (half - 3, 0)] {
                    let y = front - 7 + y - lift[x as usize];
                    f.rect(x, y, 6, 2, MOSS[1]);
                    f.rect(x + 1, y, 3, 1, MOSS[0]);
                    f.rect(x + 2, y + 2, 2, 2, MOSS[1]);
                }
            }
        }
        Covered => {
            // The far wall, with light between its boards.
            for x in 4..w - 4 {
                let l = lift[x as usize];
                for y in BACK - 14..BACK + 1 {
                    let col = if y > BACK - 6 {
                        SHINGLE[2]
                    } else {
                        hex(0x4a3038)
                    };
                    c.put(x, y - l, if x % 4 == 3 { SHINGLE[3] } else { col });
                }
                // The near side: a low wall, and open above it.
                for y in front - 6..front + 7 {
                    let col = match (x % 4, y) {
                        _ if y == front - 6 || y == front + 6 => PALE[0],
                        (3, _) => SHINGLE[2],
                        (0, _) => SHINGLE[0],
                        _ => SHINGLE[1],
                    };
                    f.put(x, y - l, col);
                }
            }
            let posts = n + 1;
            for k in 0..=posts {
                let x = 4 + k * (w - 12) / posts;
                let l = lift[x as usize + 1];
                f.rect(x, front - 20 - l, 4, 27, PALE[1]);
                f.rect(x, front - 20 - l, 1, 27, PALE[0]);
                f.rect(x + 3, front - 20 - l, 1, 27, PALE[2]);
                for d in 1..5 {
                    f.put(x - d, front - 20 - l + 5 - d, PALE[1]);
                    f.put(x + 3 + d, front - 20 - l + 5 - d, PALE[1]);
                }
            }
            // The roof over all of it, its ridge in the middle.
            let (top, eave) = (BACK - 26, front - 18);
            for x in 1..w - 1 {
                let l = lift[x as usize];
                for y in top..eave {
                    let r = y - top;
                    let row = r / 5;
                    let slot = (x + row * 3) % 7 == 0;
                    let col = match r % 5 {
                        4 => SHINGLE[3],
                        _ if slot => SHINGLE[2],
                        0 => SHINGLE[0],
                        _ if r < 4 => SHINGLE[0],
                        _ => SHINGLE[1],
                    };
                    f.put(x, y - l, col);
                }
                f.rect(x, top - 1 - l, 1, 2, PALE[1]);
                f.put(x, eave - l, PALE[0]);
                f.put(x, eave + 1 - l, PALE[2]);
            }
            for x in [LAND + 2, w - LAND - 6] {
                f.rect(x, front + 7, 4, 7, BARK[2]);
                f.rect(x, front + 7, 1, 7, BARK[0]);
            }
        }
    }
    edge(&mut c);
    edge(&mut f);
    if matches!(style, Stone | Brick) {
        // The river runs on out of the arches.
        for x in 0..w {
            if f.rgb(x, front + 11) == hex(0x36608f) {
                f.set(x, front + 12, [0; 4]);
            }
        }
    }
    Span {
        under: c,
        over: f,
        lift,
    }
}

/// A bridge that runs from north to south over `n` tiles of water: its
/// picture, and what stands before whoever crosses it.
fn along(style: Style, n: i32) -> (Canvas, Canvas) {
    let long = n * TILE + 2 * LAND;
    let (w, top) = (38, 26);
    let (mut c, mut f) = (Canvas::new(w, long + 50), Canvas::new(w, long + 50));
    let (x0, x1) = (6, 32);
    let mid = |y: i32| {
        let t = y as f32 / long as f32;
        (t * std::f32::consts::PI).sin()
    };
    for y in 0..long {
        let wet = y >= LAND && y < long - LAND;
        for x in x0..x1 {
            let v = x - x0;
            let col = match style {
                Log => {
                    let (k, r) = (v / 5, v % 5);
                    let short = [3, 0, 4, 1, 2][k.min(4) as usize];
                    if v >= 25 || y < short || y >= long - (4 - short) {
                        continue;
                    }
                    if y >= long - (4 - short) - 3 {
                        // The cut ends face us.
                        if r == 0 || r == 4 { BARK[3] } else { PLANKS[0] }
                    } else {
                        match r {
                            0 => BARK[0],
                            4 => BARK[3],
                            3 => BARK[2],
                            _ if speck(k * 7, y / 3).is_multiple_of(19) => BARK[2],
                            _ => BARK[1],
                        }
                    }
                }
                Rope => {
                    if !(2..24).contains(&v) || (y % 6 == 5 && wet) {
                        continue;
                    }
                    match (y % 6, v) {
                        (5 | 4, _) => PLANKS[2],
                        (0, _) => PLANKS[0],
                        _ => PLANKS[1],
                    }
                }
                Stone => laid(v, y, (7, 5), &WORN),
                Brick => {
                    if (5..21).contains(&v) {
                        laid(v, y, (8, 4), &REDS)
                    } else {
                        PALE[1]
                    }
                }
                Covered => match y % 5 {
                    4 => PLANKS[2],
                    0 => PLANKS[0],
                    _ => PLANKS[1],
                },
            };
            c.put(x, top + y, col);
        }
    }
    let foot = top + long;
    match style {
        Log => {
            for (x, y) in [(3, 12), (31, 12), (3, long - 18), (31, long - 18)] {
                c.rect(x, top + y, 4, 9, BARK[2]);
                c.rect(x, top + y, 4, 2, PLANKS[0]);
            }
            for (x, y) in [(9, 20), (20, long - 26)] {
                c.rect(x, top + y, 2, 5, MOSS[1]);
                c.rect(x, top + y + 1, 1, 3, MOSS[0]);
            }
        }
        Rope => {
            for x in [x0 + 1, x1 - 3] {
                for y in 4..long - 4 {
                    let out = (3.0 * mid(y)).round() as i32 * if x < 19 { -1 } else { 1 };
                    f.put(x + out, top + y - 8, ROPES[0]);
                    f.put(x + out + 1, top + y - 8, ROPES[1]);
                    if y % 6 == 2 {
                        for d in 0..6 {
                            f.put(x + out, top + y - 7 + d, ROPES[1]);
                        }
                    }
                }
                for y in [2, long - 3] {
                    f.rect(x - 1, top + y - 17, 5, 19, BARK[1]);
                    f.rect(x - 1, top + y - 17, 1, 19, BARK[0]);
                    f.rect(x + 3, top + y - 17, 1, 19, BARK[3]);
                    f.rect(x - 1, top + y - 18, 5, 2, PLANKS[0]);
                }
            }
        }
        Stone | Brick => {
            let (cap, ramp) = if style == Stone {
                ([SLAB[0], SLAB[1], SLAB[2]], &SLAB)
            } else {
                (PALE, &REDS)
            };
            for x in [x0 - 1, x1 - 4] {
                for y in 0..long {
                    // It is higher in the middle, so its walls are lit there.
                    let up = 5 + (3.0 * mid(y)).round() as i32;
                    let y = top + y;
                    f.rect(
                        x,
                        y - up,
                        5,
                        2,
                        cap[usize::from(speck(x, y / 7).is_multiple_of(4))],
                    );
                    f.rect(x + 4, y - up, 1, 2, cap[2]);
                }
                for y in foot - 5..foot + 1 {
                    for k in 0..5 {
                        f.put(x + k, y, laid(k, y, (6, 3), ramp));
                    }
                }
                for y in [0, long - 4] {
                    f.rect(x - 1, top + y - 11, 7, 15, cap[1]);
                    f.rect(x - 1, top + y - 11, 1, 15, cap[0]);
                    f.rect(x + 5, top + y - 11, 1, 15, cap[2]);
                    f.rect(x - 1, top + y - 11, 7, 2, cap[0]);
                    if style == Brick {
                        f.rect(x, top + y - 18, 5, 7, O);
                        f.rect(x + 1, top + y - 17, 3, 5, hex(0xffcf6a));
                        f.rect(x + 1, top + y - 17, 1, 4, hex(0xfff0b4));
                    }
                }
            }
        }
        Covered => {
            // The gable at the south end, and both slopes of the roof.
            for x in [x0 - 1, x1 - 3] {
                f.rect(x, foot - 24, 4, 24, PALE[1]);
                f.rect(x, foot - 24, 1, 24, PALE[0]);
                f.rect(x + 3, foot - 24, 1, 24, PALE[2]);
            }
            let ridge = w / 2;
            for x in 2..w - 2 {
                let slope = (x - ridge).abs() * 7 / 10;
                for y in 0..long - 6 {
                    let row = (x - ridge).abs() / 4;
                    let left = x < ridge;
                    let col = match ((x - ridge).abs() % 4, (y + row * 3) % 7) {
                        (3, _) => SHINGLE[3],
                        (_, 0) => SHINGLE[2],
                        _ if left => SHINGLE[if row == 0 { 0 } else { 1 }],
                        _ => SHINGLE[2],
                    };
                    let col = if left && (x - ridge).abs() % 4 == 0 {
                        SHINGLE[0]
                    } else {
                        col
                    };
                    f.put(x, top + y - 22 + slope, col);
                }
                // The boards of the gable.
                let under = foot - 28 + slope;
                for y in under..foot - 15 {
                    f.put(x, y, if x % 4 == 0 { SHINGLE[2] } else { SHINGLE[1] });
                }
                f.rect(x, under - 1, 1, 3, PALE[0]);
            }
            for y in 0..long - 6 {
                f.put(ridge, top + y - 23, PALE[1]);
            }
            f.disc(ridge, foot - 20, 2, PALE[0]);
            f.disc(ridge, foot - 20, 1, O);
        }
    }
    edge(&mut c);
    edge(&mut f);
    (c, f)
}

/// Lay a bridge from west to east, its deck over the tiles of water from
/// (`x`, `y`) and the row below, on a picture of land from `from`.
fn lay_across(s: &mut Stage, style: Style, n: i32, (x, y): Tile, walkers: &[Folk]) {
    let a = across(style, n);
    let (px, py) = (x * TILE - LAND, y * TILE + 5 - BACK);
    let w = a.under.w;
    for sx in LAND..w - LAND {
        s.ground
            .rect_a(px + sx, py + BACK + DEEP, 1, 11, UNDER, 0.35);
    }
    s.ground.draw(&a.under, px, py);
    s.things.push((py + BACK + DEEP, a.over, (px, py)));
    for f in walkers {
        let mut f = *f;
        f.at.1 -= a.lift[(f.at.0 - px).clamp(0, w - 1) as usize];
        s.folk.push(f);
    }
}

fn lay_along(s: &mut Stage, style: Style, n: i32, (x, y): Tile) {
    let (under, over) = along(style, n);
    let (px, py) = (x * TILE - 3, y * TILE - LAND - 26);
    let base = py + 26 + n * TILE + 2 * LAND;
    for sy in LAND..n * TILE + LAND {
        s.ground.rect_a(px + 32, py + 26 + sy, 6, 1, UNDER, 0.35);
    }
    s.ground.draw(&under, px, py);
    s.things.push((base, over, (px, py)));
}

fn walks(at: (i32, i32), who: &'static str, id: u32, left: bool) -> Folk {
    Folk {
        view: View::Side,
        left,
        leg: 1,
        ..folk(at, who, id)
    }
}

/// All five on two straight rivers.
fn sheet(season: Season) -> Vec<(String, Canvas)> {
    let row = "........www..............";
    let mut s = Stage::new(&[row; 24], season);
    for (i, style) in STYLES.into_iter().enumerate() {
        let y = 2 + i as i32 * 4 + i32::from(i > 3);
        let who = walks(
            (8 * TILE + 20, y * TILE + 21),
            "cheery",
            i as u32 + 1,
            i % 2 == 1,
        );
        lay_across(&mut s, style, 3, (8, y), &[who]);
    }
    let a = s.render(Light::Day);
    let mut rows = vec!["............................"; 4];
    rows.extend(["wwwwwwwwwwwwwwwwwwwwwwwwwwww"; 3]);
    rows.extend(["............................"; 4]);
    let mut s = Stage::new(&rows, season);
    for (i, style) in STYLES.into_iter().enumerate() {
        lay_along(&mut s, style, 3, (2 + i as i32 * 5, 4));
    }
    let b = s.render(Light::Day);
    let mut rows = vec!["............................"; 0];
    rows.extend(["......wwwww......wwww......."; 9]);
    let mut s = Stage::new(&rows, season);
    lay_across(&mut s, Brick, 5, (6, 3), &[]);
    lay_across(&mut s, Covered, 4, (17, 4), &[]);
    vec![
        ("bridge-sheet-across".into(), a),
        ("bridge-sheet-along".into(), b),
        ("bridge-sheet-wide".into(), s.render(Light::Day)),
    ]
}
