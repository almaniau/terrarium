//! The world sample (`--art-preview --scene world`, `--art-shot PATH --scene
//! world`): a small hand-laid island corner built only from the world kit,
//! on the real 16 px tile grid, in any season and light. It is the approval
//! gate for the cozy world (plan W0): what it shows is what the world gets.

use std::path::Path;

use terrarium_core::rng::SplitMix64;
use terrarium_core::time::Season;

use super::anim;
use super::book::{self, HEIGHT, Look, Pose};
use super::canvas::{Canvas, Rgb, hex};
use super::kit::{self, Critter, Flower, O, Species, Stage, TILE, TileMap, TreeArt};
use super::preview::{self, Light};

/// Ground: `.` grass, `,` meadow, `s` sand, `=` path, `~` shallow water,
/// `w` deep water, `^` rock.
pub const MAP: [&str; 14] = [
    "^^^^^.....,,,,..........",
    "^^^.......,,,,,.........",
    "..........,,,,,,........",
    ".........,,,,,,,........",
    "...........,,,,.........",
    "====........,,..........",
    "...======...............",
    "........=======.........",
    "..............====......",
    ".................===ss..",
    "..,,,............sss~~~s",
    ".,,,,,..........ss~~ww~~",
    "..,,,..........ss~~wwww~",
    ".........sssss~~~wwwwwww",
];

/// Height levels: a raised wood in the top-left corner.
pub const LEVELS: [&str; 14] = [
    "111111111000000000000000",
    "111111111000000000000000",
    "111111110000000000000000",
    "111111100000000000000000",
    "000000000000000000000000",
    "000000000000000000000000",
    "000000000000000000000000",
    "000000000000000000000000",
    "000000000000000000000000",
    "000000000000000000000000",
    "000000000000000000000000",
    "000000000000000000000000",
    "000000000000000000000000",
    "000000000000000000000000",
];

pub const W: i32 = 24 * TILE;
pub const H: i32 = 14 * TILE;
/// A stretch of open pond, in art pixels (x, y, w, h).
#[cfg(test)]
pub const POND: (i32, i32, i32, i32) = (19 * TILE, 11 * TILE, 5 * TILE, 3 * TILE);
/// The campfire, in art pixels.
pub const CAMPFIRE: (i32, i32) = (2 * TILE + 8, 7 * TILE + 10);

const SEED: u64 = 7;

/// Trees: foot (x, y), species, stage, and seed.
const TREES: [(i32, i32, Species, Stage, u64); 17] = [
    (20, 30, Species::Pine, Stage::Full, 1),
    (52, 22, Species::Pine, Stage::Full, 2),
    (98, 40, Species::Oak, Stage::Full, 3),
    (40, 54, Species::Pine, Stage::Young, 4),
    (80, 58, Species::Birch, Stage::Young, 5),
    (150, 30, Species::Birch, Stage::Full, 6),
    (178, 70, Species::Fruit, Stage::Full, 7),
    (262, 40, Species::Oak, Stage::Full, 8),
    (318, 28, Species::Fruit, Stage::Full, 9),
    (356, 70, Species::Pine, Stage::Full, 10),
    (302, 94, Species::Oak, Stage::Young, 11),
    (110, 178, Species::Oak, Stage::Full, 12),
    (16, 214, Species::Birch, Stage::Full, 13),
    (128, 212, Species::Fruit, Stage::Sapling, 14),
    (218, 168, Species::Oak, Stage::Stump, 15),
    (196, 146, Species::Birch, Stage::Young, 16),
    (72, 216, Species::Pine, Stage::Young, 17),
];

/// The villager's stroll along the path, feet positions in art pixels.
const PATH: [(f32, f32); 10] = [
    (4.0, 89.0),
    (54.0, 89.0),
    (58.0, 104.0),
    (132.0, 104.0),
    (136.0, 120.0),
    (228.0, 120.0),
    (232.0, 136.0),
    (276.0, 136.0),
    (280.0, 152.0),
    (316.0, 152.0),
];
const WALK_SPEED: f32 = 11.0;
const STROLL: f32 = 16.0;
const STOP: f32 = 2.5;

const BIRDS: [(f32, f32); 3] = [(176.0, 98.0), (250.0, 152.0), (120.0, 140.0)];
const BUTTERFLIES: [(f32, f32); 3] = [(200.0, 40.0), (56.0, 172.0), (280.0, 70.0)];
const DRAGONFLIES: [(f32, f32); 2] = [(330.0, 178.0), (300.0, 200.0)];
const FISH: [(f32, f32); 2] = [(345.0, 200.0), (362.0, 214.0)];
const FIREFLIES: [(f32, f32); 6] = [
    (60.0, 70.0),
    (150.0, 150.0),
    (300.0, 165.0),
    (100.0, 200.0),
    (220.0, 60.0),
    (30.0, 170.0),
];

const SHADOW: Rgb = hex(0x283e48);
const GLINT: Rgb = hex(0xd8f2f6);
const FISH_SHADE: Rgb = hex(0x23415e);
const BIRD: [Rgb; 3] = [hex(0x8a5a44), hex(0x6b4434), hex(0xf3e2c0)];
const BEAK: Rgb = hex(0xf0a040);
const WINGS: [Rgb; 3] = [hex(0xf49ac1), hex(0xffd75e), hex(0x8fc6e8)];
const DRAGON: [Rgb; 2] = [hex(0x2f8a86), hex(0xcdeff2)];
const FIREFLY: Rgb = hex(0xfff3a0);
const WARM_LIGHT: Rgb = [255, 190, 100];
const FLAME: [Rgb; 3] = [hex(0xe8603a), hex(0xffb347), hex(0xfff0a0)];
const STONE: [Rgb; 2] = [hex(0xb0a090), hex(0x8a7a6c)];
const LOG: [Rgb; 3] = [hex(0xa8694a), hex(0x8a5a44), hex(0xe0bc8a)];
const SMOKE: Rgb = hex(0xf4efe9);
const SNOWFLAKE: Rgb = hex(0xffffff);
const PETAL: Rgb = hex(0xf4a6c8);
const FALL_LEAVES: [Rgb; 3] = [hex(0xf0a640), hex(0xc84e3e), hex(0xd8b040)];
const MOTE: Rgb = hex(0xfffaf0);

/// Which style sample to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleScene {
    Cottage,
    World,
}

impl SampleScene {
    pub fn parse(s: &str) -> Option<SampleScene> {
        match s {
            "cottage" => Some(SampleScene::Cottage),
            "world" => Some(SampleScene::World),
            _ => None,
        }
    }
}

pub fn parse_season(s: &str) -> Option<Season> {
    match s {
        "spring" => Some(Season::Spring),
        "summer" => Some(Season::Summer),
        "autumn" | "fall" => Some(Season::Autumn),
        "winter" => Some(Season::Winter),
        _ => None,
    }
}

fn next_season(s: Season) -> Season {
    match s {
        Season::Spring => Season::Summer,
        Season::Summer => Season::Autumn,
        Season::Autumn => Season::Winter,
        Season::Winter => Season::Spring,
    }
}

pub fn map() -> TileMap {
    TileMap::parse(&MAP, &LEVELS).expect("the sample map is checked by the tests")
}

fn round(v: f32) -> i32 {
    v.round() as i32
}

fn unit(r: &mut SplitMix64) -> f32 {
    (r.next_u32() >> 8) as f32 / 16_777_216.0
}

/// Things drawn back to front by the y of their feet.
#[derive(Clone, Copy)]
enum Thing {
    Tree(usize),
    Walker,
    Bird(usize),
    Camp,
}

/// The baked pieces of the sample for one season.
pub struct WorldSample {
    season: Season,
    ground: Canvas,
    water: Vec<(i32, i32)>,
    trees: Vec<(i32, i32, Stage, TreeArt)>,
    flowers: Vec<(i32, i32, Flower)>,
    look: Look,
    /// Distance along the path at each corner.
    legs: Vec<f32>,
}

impl WorldSample {
    pub fn new(season: Season) -> WorldSample {
        let map = map();
        let ground = kit::bake_ground(&map, season, SEED);
        let pal = kit::palette(season);
        let mut water = Vec::new();
        for y in 0..H {
            for x in 0..W {
                if pal.water.contains(&ground.rgb(x, y)) {
                    water.push((x, y));
                }
            }
        }
        let trees = TREES
            .iter()
            .map(|&(x, y, sp, st, seed)| (x, y, st, kit::bake_tree(sp, season, st, seed)))
            .collect::<Vec<_>>();
        let (cx, cy) = CAMPFIRE;
        let flowers = if season == Season::Winter {
            Vec::new()
        } else {
            kit::flowers(&map, SEED)
                .into_iter()
                .enumerate()
                .filter(|&(i, (x, y, _))| {
                    let clear_of_trees = TREES
                        .iter()
                        .all(|&(tx, ty, ..)| (tx - x).abs() > 6 || (ty - y).abs() > 4);
                    let clear_of_fire = (cx - x).abs().max((cy - y).abs()) > 16;
                    let on_grass = (-1..=1).all(|d| pal.grass.contains(&ground.rgb(x + d, y)))
                        && pal.grass.contains(&ground.rgb(x, y - 1))
                        && pal.grass.contains(&ground.rgb(x, y + 1));
                    let thinned = season != Season::Autumn || i % 2 == 0;
                    clear_of_trees && clear_of_fire && on_grass && thinned
                })
                .map(|(_, f)| f)
                .collect()
        };
        let looks = book::embedded();
        let look = looks
            .iter()
            .find(|l| l.personality == "cheery")
            .unwrap_or(&looks[0])
            .clone();
        let mut legs = vec![0.0];
        for w in PATH.windows(2) {
            let d = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
            legs.push(legs[legs.len() - 1] + d);
        }
        WorldSample {
            season,
            ground,
            water,
            trees,
            flowers,
            look,
            legs,
        }
    }

    /// Where the villager's feet are at `t`, and whether they are walking.
    fn walker(&self, t: f32) -> ((f32, f32), bool) {
        let cycle = STROLL + STOP;
        let laps = (t / cycle).floor();
        let into = t - laps * cycle;
        let walked = laps * STROLL + into.min(STROLL);
        let total = self.legs[self.legs.len() - 1];
        let d = anim::ping_pong(walked, WALK_SPEED, total);
        let i = self
            .legs
            .windows(2)
            .position(|w| d <= w[1])
            .unwrap_or(self.legs.len() - 2);
        let f = (d - self.legs[i]) / (self.legs[i + 1] - self.legs[i]).max(0.001);
        let (a, b) = (PATH[i], PATH[i + 1]);
        (
            (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f),
            into <= STROLL,
        )
    }

    /// The sample at `t` seconds under `light`.
    pub fn render(&self, t: f32, light: Light) -> Canvas {
        let mut c = self.ground.clone();
        self.draw_water(&mut c, t);
        self.draw_flowers(&mut c, t);
        let (feet, walking) = self.walker(t);

        let mut things: Vec<(i32, Thing)> = Vec::new();
        for (i, &(x, y, st, _)) in self.trees.iter().enumerate() {
            let (rx, ry) = match st {
                Stage::Sapling => (4, 1),
                Stage::Young => (7, 2),
                Stage::Full => (11, 3),
                Stage::Stump => (5, 2),
            };
            c.oval_a(x + 2, y, rx, ry, SHADOW, 0.22);
            things.push((y, Thing::Tree(i)));
        }
        things.push((round(feet.1), Thing::Walker));
        things.push((CAMPFIRE.1 + 2, Thing::Camp));
        let awake = |c| kit::critter_awake(c, self.season, light);
        let birds: Vec<kit::BirdPose> = BIRDS
            .iter()
            .enumerate()
            .map(|(i, &home)| kit::bird_at(home, i as u32, t, Some(feet)))
            .collect();
        if awake(Critter::Bird) {
            for (i, b) in birds.iter().enumerate() {
                if !b.flying {
                    things.push((round(b.pos.1), Thing::Bird(i)));
                }
            }
        }
        things.sort_by_key(|&(y, _)| y);
        for (_, thing) in things {
            match thing {
                Thing::Tree(i) => {
                    let (x, y, _, art) = &self.trees[i];
                    let (ox, oy) = (x - art.foot.0, y - art.foot.1);
                    c.draw(&art.trunk, ox, oy);
                    c.draw(&art.canopy, ox + kit::canopy_sway(*x, *y, t), oy);
                }
                Thing::Walker => {
                    let (x, y) = (round(feet.0), round(feet.1));
                    c.oval_a(x, y, 5, 1, SHADOW, 0.3);
                    let pose = Pose {
                        leg: if walking { anim::walk_leg(t) } else { 0 },
                        blink: anim::blink(t, 2900, 130),
                        ..Pose::default()
                    };
                    let bob = if walking { anim::step_bob(t) } else { 0 };
                    self.look
                        .draw(&mut c, x - book::WIDTH / 2, y - HEIGHT + bob, pose);
                }
                Thing::Bird(i) => draw_bird(&mut c, birds[i].pos, false, t, i),
                Thing::Camp => draw_camp(&mut c),
            }
        }

        // The air: wings, drifting bits, and smoke.
        if awake(Critter::Bird) {
            for (i, b) in birds.iter().enumerate() {
                if b.flying {
                    draw_bird(&mut c, b.pos, true, t, i);
                }
            }
        }
        if awake(Critter::Butterfly) {
            for (i, &home) in BUTTERFLIES.iter().enumerate() {
                let p = kit::critter_pos(Critter::Butterfly, home, i as u32, t);
                draw_butterfly(&mut c, p, t + i as f32 * 0.37, WINGS[i % WINGS.len()]);
            }
        }
        if awake(Critter::Dragonfly) {
            for (i, &home) in DRAGONFLIES.iter().enumerate() {
                let p = kit::critter_pos(Critter::Dragonfly, home, 10 + i as u32, t);
                let (x, y) = (round(p.0), round(p.1));
                c.rect(x - 2, y, 4, 1, DRAGON[0]);
                let up = ((t * 24.0) as i64 + i as i64) % 2 == 0;
                let wy = if up { y - 1 } else { y + 1 };
                c.blend(x, wy, DRAGON[1], 0.8);
                c.blend(x + 1, wy, DRAGON[1], 0.8);
                c.blend(x - 1, wy, DRAGON[1], 0.6);
            }
        }
        self.draw_drift(&mut c, t);
        if light != Light::Night {
            draw_smoke(&mut c, t);
        }
        if light == Light::Day {
            let cx = (t * 5.0) % (W + 160) as f32 - 80.0;
            c.oval_a(round(cx), 70, 52, 18, SHADOW, 0.08);
            let cx = ((t + 40.0) * 4.0) % (W + 160) as f32 - 80.0;
            c.oval_a(round(cx), 180, 40, 14, SHADOW, 0.07);
        }

        match light {
            Light::Day => {}
            Light::Gold => {
                c.multiply(hex(0xffe2c4));
                c.add([80, 30, 20], 0.10);
            }
            Light::Night => {
                // Moonlit, not murky: a cool blue that keeps the greens apart.
                c.multiply(hex(0x5f70b4));
                c.add([24, 30, 62], 0.12);
                let (fx, fy) = CAMPFIRE;
                let pulse = 0.5 + 0.04 * (t * 11.0).sin() + 0.03 * (t * 7.3).sin();
                c.glow(fx, fy - 4, 38, WARM_LIGHT, pulse);
                if awake(Critter::Firefly) {
                    for (i, &home) in FIREFLIES.iter().enumerate() {
                        let p = kit::critter_pos(Critter::Firefly, home, 20 + i as u32, t);
                        let on = 0.5 + 0.5 * (t * 2.3 + i as f32 * 1.7).sin();
                        if on > 0.25 {
                            let (x, y) = (round(p.0), round(p.1));
                            c.glow(x, y, 5, FIREFLY, 0.3 * on);
                            c.put(x, y, FIREFLY);
                        }
                    }
                }
            }
        }
        draw_fire(&mut c, t);
        c
    }

    /// Glints that drift across open water, and fish below the surface.
    fn draw_water(&self, c: &mut Canvas, t: f32) {
        for (i, &home) in FISH.iter().enumerate() {
            let p = kit::critter_pos(Critter::Fish, home, 30 + i as u32, t);
            let q = kit::critter_pos(Critter::Fish, home, 30 + i as u32, t + 0.1);
            let dir = if q.0 >= p.0 { 1 } else { -1 };
            let (x, y) = (round(p.0), round(p.1));
            if is_water(&self.water, x, y) {
                c.oval_a(x, y, 3, 1, FISH_SHADE, 0.45);
                c.blend(x - dir * 4, y, FISH_SHADE, 0.35);
            }
        }
        for &(x, y) in &self.water {
            if y % 3 != 0 {
                continue;
            }
            let (fx, fy) = (x as f32, y as f32);
            let v = (fx * 0.45 + fy * 1.3 + t * 2.0).sin()
                + 0.8 * (fx * 0.11 - fy * 0.35 - t * 0.7).sin();
            if v > 1.35 {
                c.blend(x, y, GLINT, if v > 1.6 { 0.85 } else { 0.45 });
            }
        }
    }

    /// Flowers nod when the wind passes.
    fn draw_flowers(&self, c: &mut Canvas, t: f32) {
        let stem = kit::palette(self.season).tuft;
        for &(x, y, f) in &self.flowers {
            let (petal, heart) = kit::flower_colors(f);
            let dx = kit::canopy_sway(x + 5, y, t + 0.6);
            c.put(x, y + 1, stem);
            let hx = x + dx;
            c.put(hx - 1, y, petal);
            c.put(hx + 1, y, petal);
            c.put(hx, y - 1, petal);
            c.put(hx, y, heart);
        }
    }

    /// Seasonal bits on the wind: petals, motes, leaves, or snow.
    fn draw_drift(&self, c: &mut Canvas, t: f32) {
        if self.season == Season::Winter {
            for k in 0..70u64 {
                let mut r = SplitMix64::new(0x5a0 ^ k);
                let x0 = unit(&mut r) * W as f32;
                let y0 = unit(&mut r) * H as f32;
                let fall = 6.0 + unit(&mut r) * 6.0;
                let ph = unit(&mut r) * std::f32::consts::TAU;
                let y = (y0 + t * fall).rem_euclid(H as f32);
                let x = x0 + (t * 0.8 + ph).sin() * 4.0 + t * 1.5;
                c.blend(round(x.rem_euclid(W as f32)), round(y), SNOWFLAKE, 0.85);
            }
            return;
        }
        if self.season == Season::Summer {
            for k in 0..10u64 {
                let mut r = SplitMix64::new(0x307e ^ k);
                let x0 = 140.0 + unit(&mut r) * 120.0;
                let y0 = 10.0 + unit(&mut r) * 70.0;
                let ph = unit(&mut r) * std::f32::consts::TAU;
                let x = x0 + (t * 0.3 + ph).sin() * 18.0;
                let y = y0 + (t * 0.5 + ph).cos() * 6.0;
                c.blend(round(x), round(y), MOTE, 0.7);
            }
            return;
        }
        // Petals in spring from the fruit trees, leaves in autumn from all.
        let spring = self.season == Season::Spring;
        let sources: Vec<(i32, i32)> = TREES
            .iter()
            .filter(|&&(_, _, sp, st, _)| {
                st == Stage::Full && (!spring || sp == Species::Fruit) && sp != Species::Pine
            })
            .map(|&(x, y, ..)| (x, y))
            .collect();
        if sources.is_empty() {
            return;
        }
        let life = 6.0;
        for k in 0..18u64 {
            let off = k as f32 * life / 18.0;
            let round_no = ((t + off) / life).floor() as u64;
            let a = (t + off) - round_no as f32 * life;
            let mut r = SplitMix64::new(0x1eaf ^ k.wrapping_mul(977) ^ round_no.wrapping_mul(31));
            let (tx, ty) = sources[r.below(sources.len() as u32) as usize];
            let x = tx as f32 + (unit(&mut r) - 0.5) * 18.0 + a * 4.0 + (a * 2.5).sin() * 3.0;
            let y = ((ty - 30) as f32 + a * 7.0).min(ty as f32 + 6.0);
            let col = match (spring, r.below(4)) {
                (true, _) => PETAL,
                (false, 3) => kit::palette(self.season).canopy,
                (false, i) => FALL_LEAVES[i as usize],
            };
            let fade = (1.0 - (a - 4.5).max(0.0) / 1.5).clamp(0.0, 1.0);
            c.blend(round(x), round(y), col, fade);
            if !spring {
                c.blend(round(x) + 1, round(y), col, fade);
            }
        }
    }
}

/// Whether (x, y) is open water; `water` is in row order.
fn is_water(water: &[(i32, i32)], x: i32, y: i32) -> bool {
    water
        .binary_search_by(|&(a, b)| (b, a).cmp(&(y, x)))
        .is_ok()
}

/// A sitting bird, facing right, feet at the bottom middle.
const BIRD_SIT: [&str; 5] = [
    "...oo..", //
    "..obeo.", //
    "oobbbbk", //
    ".obhhbo", //
    "..oooo.", //
];
const BIRD_UP: [&str; 3] = ["o.....o", ".o.b.o.", "..obo.."];
const BIRD_DOWN: [&str; 3] = ["..obo..", ".o.b.o.", "o.....o"];

fn stamp(c: &mut Canvas, rows: &[&str], x: i32, y: i32) {
    for (dy, row) in rows.iter().enumerate() {
        for (dx, ch) in row.chars().enumerate() {
            let col = match ch {
                'o' => O,
                'b' => BIRD[0],
                'd' => BIRD[1],
                'h' => BIRD[2],
                'e' => O,
                'k' => BEAK,
                _ => continue,
            };
            c.put(x + dx as i32, y + dy as i32, col);
        }
    }
}

fn draw_bird(c: &mut Canvas, (x, y): (f32, f32), flying: bool, t: f32, i: usize) {
    let (x, y) = (round(x), round(y));
    if flying {
        let up = ((t * 9.0) as i64 + i as i64) % 2 == 0;
        stamp(c, if up { &BIRD_UP } else { &BIRD_DOWN }, x - 3, y - 2);
        return;
    }
    c.oval_a(x, y, 3, 1, SHADOW, 0.25);
    stamp(c, &BIRD_SIT, x - 3, y - 5);
}

fn draw_butterfly(c: &mut Canvas, (x, y): (f32, f32), t: f32, wing: Rgb) {
    let (x, y) = (round(x), round(y));
    let open = ((t * 10.0).floor() as i64).rem_euclid(2) == 1;
    let span = if open { 2 } else { 1 };
    c.rect(x, y, 1, 2, O);
    c.rect(x - span, y - 1, span, 2, wing);
    c.rect(x + 1, y - 1, span, 2, wing);
}

/// The fire ring and the log seats around it.
fn draw_camp(c: &mut Canvas) {
    let (fx, fy) = CAMPFIRE;
    // Log seats: round logs at villager scale, bark on top, a shadow
    // beneath, and the cut end facing the light.
    for (sx, sy) in [(fx - 22, fy + 2), (fx + 9, fy - 5)] {
        c.oval_a(sx + 7, sy + 6, 8, 2, SHADOW, 0.3);
        c.rect(sx, sy - 1, 13, 1, O);
        c.rect(sx - 1, sy, 15, 5, O);
        c.rect(sx, sy + 5, 13, 1, O);
        c.rect(sx, sy, 10, 5, LOG[1]);
        c.rect(sx, sy, 10, 1, LOG[0]);
        c.rect(sx, sy + 4, 10, 1, hex(0x6a4434));
        for bx in [2, 6] {
            c.rect(sx + bx, sy + 2, 2, 1, hex(0x74483a));
        }
        // The cut end: pale wood with a ring.
        c.rect(sx + 10, sy, 3, 5, LOG[2]);
        c.put(sx + 11, sy + 2, hex(0xc99a64));
        c.rect(sx + 10, sy, 1, 5, hex(0xc99a64));
    }
    c.oval_a(fx, fy, 7, 3, SHADOW, 0.3);
    for k in 0..8 {
        let a = k as f32 / 8.0 * std::f32::consts::TAU;
        let (x, y) = (fx + round(a.cos() * 6.0), fy + round(a.sin() * 3.0));
        c.rect(x - 1, y - 1, 2, 2, STONE[usize::from(k > 3)]);
        c.put(x - 1, y - 1, hex(0xc9b8a6));
    }
    c.rect(fx - 4, fy - 1, 8, 2, O);
    c.rect(fx - 3, fy - 1, 6, 1, LOG[1]);
}

/// Flames, lit from within, so they are drawn after the light.
fn draw_fire(c: &mut Canvas, t: f32) {
    let (fx, fy) = CAMPFIRE;
    let h = 7 + round((t * 13.0).sin() * 0.6 + (t * 7.3).sin() * 0.6);
    for dy in 0..h {
        let f = dy as f32 / h as f32;
        let half = ((1.0 - f) * 3.2).round() as i32;
        let lean = round((t * 9.0 + dy as f32 * 0.8).sin() * f * 1.6);
        for dx in -half..=half {
            let inner = dx.abs() < half - 1 && f < 0.6;
            let core = dx.abs() < half - 2 && f < 0.35;
            let col = if core {
                FLAME[2]
            } else if inner {
                FLAME[1]
            } else {
                FLAME[0]
            };
            c.put(fx + dx + lean, fy - 2 - dy, col);
        }
    }
    for k in 0..3 {
        let a = (t * 0.9 + k as f32 / 3.0).fract();
        let x = fx + round((t * 3.0 + k as f32 * 2.0).sin() * 2.5);
        let y = fy - 8 - round(a * 14.0);
        c.blend(x, y, FLAME[1], 1.0 - a);
    }
}

fn draw_smoke(c: &mut Canvas, t: f32) {
    let (fx, fy) = CAMPFIRE;
    for k in 0..4 {
        let a = (t * 0.25 + k as f32 / 4.0).fract();
        let x = fx as f32 + a * 8.0 + (a * 6.0 + t).sin() * 2.0;
        let y = (fy - 12) as f32 - a * 30.0;
        let r = 1 + round(a * 2.0);
        c.disc_a(round(x), round(y), r, SMOKE, (0.5 - a * 0.5).max(0.0));
    }
}

/// Writes the sample at `t` to a PNG, each art pixel `scale` screen pixels.
pub fn shot(path: &Path, t: f32, light: Light, season: Season, scale: i32) -> Result<(), String> {
    preview::save_png(
        path,
        &WorldSample::new(season).render(t, light).scaled(scale),
    )
}

/// The sample in a window: 1, 2, 3 or L change the light, S the season,
/// Esc quits.
pub async fn run(light: Light, season: Season) {
    use macroquad::prelude::{
        Color, DrawTextureParams, FilterMode, Image, KeyCode, Texture2D, WHITE, clear_background,
        draw_texture_ex, get_time, is_key_pressed, next_frame, screen_height, screen_width, vec2,
    };
    let mut season = season;
    let mut light = light;
    let mut sample = WorldSample::new(season);
    let texture = Texture2D::from_rgba8(W as u16, H as u16, &sample.render(0.0, light).rgba());
    texture.set_filter(FilterMode::Nearest);
    let began = get_time();
    loop {
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        if is_key_pressed(KeyCode::L) || is_key_pressed(KeyCode::Space) {
            light = light.next();
        }
        if is_key_pressed(KeyCode::S) {
            season = next_season(season);
            sample = WorldSample::new(season);
        }
        for (key, l) in [
            (KeyCode::Key1, Light::Day),
            (KeyCode::Key2, Light::Gold),
            (KeyCode::Key3, Light::Night),
        ] {
            if is_key_pressed(key) {
                light = l;
            }
        }
        let t = (get_time() - began) as f32;
        texture.update(&Image {
            bytes: sample.render(t, light).rgba(),
            width: W as u16,
            height: H as u16,
        });
        clear_background(Color::from_rgba(0x24, 0x1d, 0x22, 255));
        let k = (screen_width() / W as f32)
            .min(screen_height() / H as f32)
            .floor()
            .max(1.0);
        let (dw, dh) = (W as f32 * k, H as f32 * k);
        let (x, y) = (
            ((screen_width() - dw) / 2.0).floor(),
            ((screen_height() - dh) / 2.0).floor(),
        );
        draw_texture_ex(
            &texture,
            x,
            y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(dw, dh)),
                ..Default::default()
            },
        );
        next_frame().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::canvas::luma;
    use crate::art::kit::SEASONS;

    const LIGHTS: [Light; 3] = [Light::Day, Light::Gold, Light::Night];

    #[test]
    fn the_map_is_valid() {
        let m = map();
        assert_eq!((m.w * TILE, m.h * TILE), (W, H));
    }

    #[test]
    fn scenes_and_seasons_parse() {
        assert_eq!(SampleScene::parse("world"), Some(SampleScene::World));
        assert_eq!(SampleScene::parse("cottage"), Some(SampleScene::Cottage));
        assert_eq!(SampleScene::parse("castle"), None);
        assert_eq!(parse_season("autumn"), Some(Season::Autumn));
        assert_eq!(parse_season("fall"), Some(Season::Autumn));
        assert_eq!(parse_season("monsoon"), None);
    }

    #[test]
    fn the_same_moment_draws_the_same_frame() {
        let s = WorldSample::new(Season::Summer);
        assert_eq!(
            s.render(2.5, Light::Day).rgba(),
            s.render(2.5, Light::Day).rgba()
        );
    }

    #[test]
    fn every_season_and_light_renders_without_pure_black() {
        for season in SEASONS {
            let s = WorldSample::new(season);
            for light in LIGHTS {
                let c = s.render(1.0, light);
                assert_eq!((c.w, c.h), (W, H));
                for y in 0..H {
                    for x in 0..W {
                        assert_ne!(c.rgb(x, y), [0, 0, 0], "{season:?} {light:?} at ({x}, {y})");
                    }
                }
            }
        }
    }

    #[test]
    fn the_world_is_never_still() {
        let s = WorldSample::new(Season::Summer);
        for t in [0.5, 3.0, 7.0] {
            let (a, b) = (s.render(t, Light::Day), s.render(t + 0.4, Light::Day));
            let changed = |x0: i32, y0: i32, w: i32, h: i32| {
                (y0..y0 + h)
                    .flat_map(|y| (x0..x0 + w).map(move |x| (x, y)))
                    .filter(|&(x, y)| a.rgb(x, y) != b.rgb(x, y))
                    .count()
            };
            let (px, py, pw, ph) = POND;
            assert!(changed(px, py, pw, ph) > 10, "the pond is still at {t}");
            assert!(changed(0, 0, W, H) > 300, "the world is still at {t}");
        }
    }

    #[test]
    fn nights_glow_around_the_campfire() {
        let c = WorldSample::new(Season::Autumn).render(2.0, Light::Night);
        let around = |cx: i32, cy: i32| {
            let mut s = 0.0;
            for y in cy - 6..cy + 6 {
                for x in cx - 6..cx + 6 {
                    s += luma(c.rgb(x, y));
                }
            }
            s / 144.0
        };
        let (fx, fy) = CAMPFIRE;
        assert!(around(fx, fy - 8) > around(12 * TILE, 5 * TILE) + 25.0);
    }
}
