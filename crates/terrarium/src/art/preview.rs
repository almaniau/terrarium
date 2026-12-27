//! The style sample (`--art-preview`, `--art-shot`): one small corner of a
//! village drawn in the pocket diorama style, alive at any time of day.
//! Everything is a pure function of time, so a frame can be checked in tests
//! and exported to PNG without a window.

use std::f32::consts::TAU;
use std::path::Path;

use terrarium_core::rng::SplitMix64;

use super::anim;
use super::book::{self, HEIGHT, Look, Pose};
use super::canvas::{Canvas, Rgb, hex};
use super::sprite::Grid;

/// The scene in art pixels.
pub const W: i32 = 200;
pub const H: i32 = 130;

/// Top-left of each house window pane (5 x 4 pixels).
pub const WINDOW_GLASS: [(i32, i32); 2] = [(29, 37), (54, 37)];
/// A pixel of plain house wall, for comparing with the windows.
#[cfg(test)]
pub const WALL_PROBE: (i32, i32) = (38, 46);

// The palette. Shadows lean blue-green, highlights lean yellow, and the
// outline is a warm plum: never black.
const O: Rgb = hex(0x3b2a35);
const GRASS: [Rgb; 3] = [hex(0x6ea957), hex(0x7bb661), hex(0x89c268)];
const GRASS_TUFT: Rgb = hex(0x5f9a4f);
const GRASS_TIP: Rgb = hex(0xa9d36e);
const STEM: Rgb = hex(0x4f8a4b);
const PATH_EDGE: Rgb = hex(0xb8915f);
const PATH_FILL: Rgb = hex(0xdcb98a);
const PEBBLE: [Rgb; 2] = [hex(0xc49a68), hex(0xecd2a2)];
const WATER: [Rgb; 3] = [hex(0x3f6fa8), hex(0x5b9bd5), hex(0x7fc0e2)];
const BANK: Rgb = hex(0x2f5a8a);
const SHORE: Rgb = hex(0x3b4a6a);
const SAND: [Rgb; 2] = [hex(0xe8d3a0), hex(0xd4b880)];
const SHIMMER: Rgb = hex(0xcdeff2);
const SHADOW: Rgb = hex(0x283e48);
const LEAF: [Rgb; 5] = [
    hex(0x24463f),
    hex(0x2f6b4f),
    hex(0x4f9a56),
    hex(0x86c35a),
    hex(0xc4e27a),
];
const LEAF_TICK: [Rgb; 2] = [hex(0x3f8a50), hex(0xa6d46a)];
const AUTUMN_LEAF: Rgb = hex(0xf0a040);
const WOOD: [Rgb; 3] = [hex(0x7a4b3a), hex(0xa8694a), hex(0xc98b5c)];
const DARK_WOOD: Rgb = hex(0x5a4038);
const BARK: [Rgb; 2] = [hex(0x8a5a44), hex(0x6b4434)];
const PEACH: [Rgb; 3] = [hex(0xf08a6a), hex(0xffd9c0), hex(0xc9545a)];
const WALL: Rgb = hex(0xf3e2c0);
const WALL_SHADE: Rgb = hex(0xe9d3ac);
const WALL_LINE: Rgb = hex(0xe6cfa6);
const WALL_DEEP: Rgb = hex(0xd9bf98);
const STONE: [Rgb; 4] = [hex(0xc9b8a6), hex(0xb0a090), hex(0x9c8a7c), hex(0x8a7a6c)];
const ROOF: Rgb = hex(0xe07a6a);
const ROOF_SHADE: Rgb = hex(0xc9606a);
const ROOF_DEEP: Rgb = hex(0xb8505a);
const ROOF_DEEP_SHADE: Rgb = hex(0xa24652);
const ROOF_LIGHT: Rgb = hex(0xf4a585);
const ROOF_EAVE: Rgb = hex(0x8a3a44);
const DOOR: [Rgb; 3] = [hex(0x4fb8a8), hex(0x2f8a86), hex(0x1f3a3a)];
const BRASS: Rgb = hex(0xffd25e);
const GLASS: Rgb = hex(0x8fd0e8);
const GLINT: Rgb = hex(0xe8f8f8);
const LIT: Rgb = hex(0xffd98a);
const LIT_FRAME: Rgb = hex(0xf3c46a);
const LAMP_DAY: Rgb = hex(0xcfe6f0);
const LAMP_NIGHT: Rgb = hex(0xfff3c0);
const MAIL: [Rgb; 2] = [hex(0x5b9bd5), hex(0x8fc6e8)];
const RED: Rgb = hex(0xe05a4f);
const CREAM: Rgb = hex(0xfff6e8);
const BUBBLE: Rgb = hex(0xfffaf0);
const HEART: Rgb = hex(0xf06b8a);
const DOZE: Rgb = hex(0x7d58a3);
const PINK: Rgb = hex(0xf49ac1);
const GOLD: Rgb = hex(0xffd75e);
const SMOKE: [Rgb; 2] = [hex(0xf4efe9), hex(0xb8b8c8)];
const FIREFLY: Rgb = hex(0xfff3a0);
const WARM_LIGHT: Rgb = [255, 190, 100];
const FLOWERS: [(Rgb, Rgb); 4] = [
    (PINK, GOLD),
    (CREAM, GOLD),
    (GOLD, hex(0xe07a3a)),
    (hex(0xa9b8ff), CREAM),
];

const POND: [(f32, f32, f32, f32); 2] = [(165.0, 106.0, 24.0, 15.0), (148.0, 113.0, 11.0, 8.0)];
const PATH: [(f32, f32); 8] = [
    (45.0, 54.0),
    (45.0, 64.0),
    (48.0, 76.0),
    (58.0, 88.0),
    (76.0, 96.0),
    (98.0, 99.0),
    (118.0, 97.0),
    (134.0, 93.0),
];
const HOUSE_AT: (i32, i32) = (18, 6);
const CHIMNEY_TOP: (f32, f32) = (57.0, 4.0);
const LAMP: (i32, i32) = (36, 77);
const REEDS: [(i32, i32); 5] = [(143, 100), (145, 103), (186, 95), (189, 98), (184, 118)];
/// The walker strolls for 12 seconds, then stops for 2.
const STROLL: f32 = 12.0;
const STOP: f32 = 2.0;
const WALK_SPEED: f32 = 9.0;

const HEART_ICON: [&str; 4] = [".p.p.", "ppppp", ".ppp.", "..p.."];
const NOTE_ICON: [&str; 5] = ["..oo", "..o.", "..o.", "ooo.", "oo.."];
const Z_ICON: [&str; 4] = ["oooo", "..o.", ".o..", "oooo"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Day,
    Gold,
    Night,
}

impl Light {
    pub fn parse(s: &str) -> Option<Light> {
        match s {
            "day" => Some(Light::Day),
            "gold" => Some(Light::Gold),
            "night" => Some(Light::Night),
            _ => None,
        }
    }

    pub fn next(self) -> Light {
        match self {
            Light::Day => Light::Gold,
            Light::Gold => Light::Night,
            Light::Night => Light::Day,
        }
    }
}

fn unit(r: &mut SplitMix64) -> f32 {
    (r.next_u32() >> 8) as f32 / 16_777_216.0
}

fn pond_dist(x: i32, y: i32) -> f32 {
    POND.iter()
        .map(|&(cx, cy, rx, ry)| ((x as f32 - cx) / rx).hypot((y as f32 - cy) / ry))
        .fold(f32::MAX, f32::min)
}

/// Smooth value noise on a 10-pixel lattice, for soft patches of grass.
struct Noise {
    g: Vec<f32>,
}

impl Noise {
    const GW: usize = 23;
    const GH: usize = 16;

    fn new(r: &mut SplitMix64) -> Noise {
        Noise {
            g: (0..Self::GW * Self::GH).map(|_| unit(r)).collect(),
        }
    }

    fn at(&self, x: i32, y: i32) -> f32 {
        let (a, b) = (x.max(0) as f32 / 10.0, y.max(0) as f32 / 10.0);
        let (i, j) = (a.floor() as usize, b.floor() as usize);
        let s = |f: f32| f * f * (3.0 - 2.0 * f);
        let (u, v) = (s(a - i as f32), s(b - j as f32));
        let k =
            |ii: usize, jj: usize| self.g[jj.min(Self::GH - 1) * Self::GW + ii.min(Self::GW - 1)];
        let (p, q, r, t) = (k(i, j), k(i + 1, j), k(i, j + 1), k(i + 1, j + 1));
        p + (q - p) * u + (r - p) * v + (p - q - r + t) * u * v
    }
}

/// The footpath sampled one point per pixel of length.
fn trace(path: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut pts = Vec::new();
    for w in path.windows(2) {
        let ((a, b), (c, d)) = (w[0], w[1]);
        let n = (c - a).hypot(d - b).ceil() as usize;
        for i in 0..n {
            let f = i as f32 / n as f32;
            pts.push((a + (c - a) * f, b + (d - b) * f));
        }
    }
    pts.extend(path.last());
    pts
}

fn near(pts: &[(f32, f32)], x: i32, y: i32, r: f32) -> bool {
    pts.iter()
        .any(|&(a, b)| (a - x as f32).powi(2) + (b - y as f32).powi(2) < r * r)
}

fn round(v: f32) -> i32 {
    v.round() as i32
}

struct Tree {
    x: i32,
    y: i32,
    sprite: Canvas,
    phase: f32,
}

#[derive(Clone, Copy)]
enum Thing {
    Tree(usize),
    House,
    Bench,
    Mailbox,
    Lantern,
    Fence,
    Bush,
    Walker,
    Fisher,
}

/// The baked parts of the scene (ground, house, trees) and where things go.
pub struct Scene {
    ground: Canvas,
    house: Canvas,
    trees: Vec<Tree>,
    tufts: Vec<(i32, i32)>,
    flowers: Vec<(i32, i32, Rgb, Rgb)>,
    flies: Vec<(f32, f32, f32)>,
    path: Vec<(f32, f32)>,
    looks: Vec<Look>,
    heart: Grid,
    note: Grid,
    zed: Grid,
}

impl Scene {
    pub fn new() -> Scene {
        let mut r = SplitMix64::new(11);
        let noise = Noise::new(&mut r);
        let path = trace(&PATH);
        let ground = bake_ground(&mut r, &noise, &path);
        let house = bake_house(&mut r);
        let trees = [
            (18, 93, 3, false, 0.0),
            (126, 40, 8, false, 1.7),
            (190, 51, 21, true, 3.1),
        ]
        .into_iter()
        .map(|(x, y, seed, fruit, phase)| Tree {
            x,
            y,
            sprite: bake_tree(seed, fruit),
            phase,
        })
        .collect();
        let mut tufts = Vec::new();
        for _ in 0..70 {
            let x = (unit(&mut r) * W as f32) as i32;
            let y = (8.0 + unit(&mut r) * (H - 10) as f32) as i32;
            let by_house = x > 18 && x < 72 && y < 60;
            if pond_dist(x, y) < 1.35 || near(&path, x, y, 7.0) || by_house {
                continue;
            }
            tufts.push((x, y));
        }
        let mut flowers = Vec::new();
        let beds = [
            (26, 62, 0),
            (64, 108, 1),
            (100, 80, 2),
            (30, 116, 3),
            (122, 74, 0),
            (176, 80, 1),
            (112, 116, 2),
            (8, 40, 1),
        ];
        for (cx, cy, k) in beds {
            for i in 0..5 {
                let x = cx + round((unit(&mut r) - 0.5) * 10.0);
                let y = cy + round((unit(&mut r) - 0.5) * 6.0);
                if near(&path, x, y, 6.0) || pond_dist(x, y) < 1.35 {
                    continue;
                }
                let (petal, heart) = FLOWERS[(k + usize::from(i == 2)) % FLOWERS.len()];
                flowers.push((x, y, petal, heart));
            }
        }
        let flies = (0..14)
            .map(|_| {
                (
                    unit(&mut r) * W as f32,
                    30.0 + unit(&mut r) * 95.0,
                    unit(&mut r) * TAU,
                )
            })
            .collect();
        let icon = |rows: &[&str]| Grid::parse(rows).expect("built-in icons are well formed");
        Scene {
            ground,
            house,
            trees,
            tufts,
            flowers,
            flies,
            path,
            looks: book::embedded(),
            heart: icon(&HEART_ICON),
            note: icon(&NOTE_ICON),
            zed: icon(&Z_ICON),
        }
    }

    /// The footpath, one point per pixel of length.
    #[cfg(test)]
    pub fn path(&self) -> &[(f32, f32)] {
        &self.path
    }

    fn look(&self, personality: &str) -> &Look {
        self.looks
            .iter()
            .find(|l| l.personality == personality)
            .unwrap_or(&self.looks[0])
    }

    /// Seconds spent walking by `t`, and whether the walker is resting now.
    fn walk_time(t: f32) -> (f32, bool) {
        let cycle = STROLL + STOP;
        let laps = (t / cycle).floor();
        let into = t - laps * cycle;
        (laps * STROLL + into.min(STROLL), into > STROLL)
    }

    /// Where the walking villager's feet are at `t`.
    pub fn walker(&self, t: f32) -> (i32, i32) {
        let (tw, _) = Self::walk_time(t);
        let last = self.path.len() - 1;
        let i = anim::ping_pong(tw, WALK_SPEED, last as f32).floor() as usize;
        let (x, y) = self.path[i.min(last)];
        (round(x), round(y))
    }

    /// The scene at `t` seconds under `light`.
    pub fn render(&self, t: f32, light: Light) -> Canvas {
        let mut c = self.ground.clone();
        self.draw_ground_life(&mut c, t);
        let (wx, wy) = self.walker(t);
        let mut things: Vec<(f32, Thing)> = self
            .trees
            .iter()
            .enumerate()
            .map(|(i, tr)| (tr.y as f32, Thing::Tree(i)))
            .collect();
        things.extend([
            (53.0, Thing::House),
            (55.5, Thing::Bench),
            (63.0, Thing::Mailbox),
            (65.0, Thing::Bush),
            (71.0, Thing::Fence),
            (89.0, Thing::Lantern),
            (92.0, Thing::Fisher),
            (wy as f32 + 0.1, Thing::Walker),
        ]);
        things.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, thing) in things {
            self.draw_thing(&mut c, thing, t, light, (wx, wy));
        }
        self.draw_air(&mut c, t, light, (wx, wy));
        self.light(&mut c, t, light);
        c
    }

    fn draw_ground_life(&self, c: &mut Canvas, t: f32) {
        for i in 0..7 {
            let s = (t * 0.25 + i as f32 * 1.3).sin();
            if s < 0.2 {
                continue;
            }
            let x = round(150.0 + ((i * 23) as f32 + t * 3.0) % 40.0);
            let y = 95 + (i * 7) % 22;
            if pond_dist(x, y) < 0.85 && pond_dist(x + 3, y) < 0.85 {
                c.rect(x, y, if s > 0.7 { 4 } else { 2 }, 1, SHIMMER);
            }
        }
        c.rect(172, 110, 4, 3, LEAF[2]);
        c.rect(173, 109, 2, 1, LEAF[2]);
        c.put(175, 110, WATER[0]);
        c.put(173, 110, PINK);
        for &(x, y) in &self.tufts {
            let w = anim::wind(x, t);
            c.put(x, y, STEM);
            c.put(x - 1, y - 1, GRASS_TUFT);
            c.put(x + 1, y - 1, GRASS_TUFT);
            c.put(x + w, y - 2, GRASS_TIP);
        }
        for &(x, y, petal, heart) in &self.flowers {
            let w = anim::wind(x, t);
            c.put(x, y, STEM);
            c.put(x + w, y - 1, STEM);
            let (fx, fy) = (x + w, y - 3);
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                c.put(fx + dx, fy + dy, petal);
            }
            c.put(fx, fy, heart);
        }
        for (x, y) in REEDS {
            let w = anim::wind(x, t);
            c.rect(x, y - 3, 1, 4, STEM);
            c.rect(x + w, y - 6, 1, 3, GRASS_TUFT);
            c.rect(x + w, y - 7, 1, 2, WOOD[0]);
        }
    }

    fn draw_thing(&self, c: &mut Canvas, thing: Thing, t: f32, light: Light, walker: (i32, i32)) {
        match thing {
            Thing::Tree(i) => {
                let tr = &self.trees[i];
                c.draw_region(&tr.sprite, 0, 28, 30, 12, tr.x - 15, tr.y - 12);
                let sw = anim::sway(t, tr.phase);
                c.draw_region(&tr.sprite, 0, 0, 30, 28, tr.x - 15 + sw, tr.y - 40);
            }
            Thing::House => c.draw(&self.house, HOUSE_AT.0, HOUSE_AT.1),
            Thing::Bench => {
                // The backrest shows either side of her shoulders; the seat
                // hides her legs, and her book rests in her hands.
                c.rect(78, 43, 24, 3, O);
                c.rect(79, 44, 22, 1, WOOD[2]);
                c.rect(79, 45, 22, 1, WOOD[1]);
                let pose = Pose {
                    seat: Some(book::Seat::Behind),
                    blink: Self::dozing(t) || anim::blink(t, 3400, 140),
                    breath: anim::breath(t, 0.8),
                    ..Pose::default()
                };
                self.look("bookish").draw(c, 83, 33, pose);
                c.rect(87, 47, 6, 3, O);
                c.rect(88, 47, 4, 1, CREAM);
                c.rect(88, 48, 4, 1, RED);
                c.rect(77, 50, 26, 3, O);
                c.rect(78, 50, 24, 1, WOOD[2]);
                c.rect(78, 51, 24, 1, WOOD[1]);
                c.rect(79, 53, 1, 3, O);
                c.rect(100, 53, 1, 3, O);
            }
            Thing::Mailbox => {
                c.rect(55, 59, 1, 4, DARK_WOOD);
                c.rect(56, 56, 1, 3, DARK_WOOD);
                c.rect(53, 52, 7, 4, O);
                c.rect(54, 53, 5, 2, MAIL[0]);
                c.rect(54, 53, 5, 1, MAIL[1]);
                c.rect(59, 49, 1, 4, O);
                c.rect(60, 49, 2, 2, RED);
            }
            Thing::Lantern => {
                c.rect(36, 79, 1, 10, DARK_WOOD);
                c.rect(34, 74, 5, 6, O);
                let glass = if light == Light::Night {
                    LAMP_NIGHT
                } else {
                    LAMP_DAY
                };
                c.rect(35, 75, 3, 4, glass);
                c.rect(34, 73, 5, 1, DARK_WOOD);
            }
            Thing::Fence => {
                for i in 0..5 {
                    let x = 150 + i * 7;
                    let h = if i == 3 { 5 } else { 6 };
                    let lean = i32::from(i == 2);
                    c.rect(x, 71 - h, 2, h, O);
                    c.rect(x + lean, 71 - h, 1, h - 1, WOOD[2]);
                }
                c.rect(150, 66, 30, 1, WOOD[1]);
                c.rect(150, 67, 30, 1, WOOD[2]);
                c.rect(150, 68, 30, 1, WOOD[1]);
            }
            Thing::Bush => {
                c.disc(108, 61, 4, LEAF[0]);
                c.disc(108, 61, 3, LEAF[2]);
                c.disc(107, 60, 2, LEAF[3]);
                for (x, y) in [(106, 62), (110, 60), (109, 63)] {
                    c.put(x, y, RED);
                }
            }
            Thing::Walker => {
                let (x, y) = walker;
                let (_, resting) = Self::walk_time(t);
                c.oval_a(x, y, 5, 1, SHADOW, 0.3);
                let pose = Pose {
                    leg: if resting { 0 } else { anim::walk_leg(t) },
                    blink: anim::blink(t, 2900, 130),
                    ..Pose::default()
                };
                let bob = if resting { 0 } else { anim::step_bob(t) };
                self.look("cheery").draw(c, x - 7, y - HEIGHT + bob, pose);
            }
            Thing::Fisher => {
                let pose = Pose {
                    blink: anim::blink(t, 3700, 130),
                    breath: anim::breath(t, 0.9),
                    ..Pose::default()
                };
                self.look("sporty").draw(c, 133, 73, pose);
                for i in 0..10 {
                    c.put(145 + i, 88 - i, WOOD[0]);
                }
                let bob = round((t * 2.2).sin());
                for i in 0..=8 {
                    let u = i as f32 / 8.0;
                    let y = 79.0 + (20 + bob) as f32 * u * u;
                    c.blend(round(154.0 + 6.0 * u), round(y), CREAM, 0.75);
                }
                c.rect(160, 99 + bob, 2, 1, RED);
                c.rect(160, 100 + bob, 2, 1, CREAM);
                let ripple = (t % 2.4) / 2.4;
                if ripple < 0.8 {
                    let rad = (2.0 + ripple * 5.0).round();
                    let mut a = 0.0f32;
                    while a < TAU {
                        let (x, y) = (161.0 + a.cos() * rad, 101.0 + a.sin() * rad * 0.4);
                        c.blend(round(x), round(y), SHIMMER, 0.8 - ripple);
                        a += 0.4;
                    }
                }
            }
        }
    }

    fn dozing(t: f32) -> bool {
        t % 9.0 > 5.0
    }

    fn bubble(&self, c: &mut Canvas, x: i32, y: i32, icon: &Grid, age: f32) {
        let y = y + anim::pop(age);
        c.rect(x + 1, y, 9, 8, O);
        c.rect(x, y + 1, 11, 6, O);
        c.rect(x + 1, y + 1, 9, 6, BUBBLE);
        c.rect(x + 2, y + 8, 2, 1, O);
        c.rect(x + 2, y + 7, 2, 1, BUBBLE);
        icon.draw(c, x + 3, y + 2, &|ch| match ch {
            'p' => Some(HEART),
            'o' => Some(O),
            _ => None,
        });
    }

    fn stamp(c: &mut Canvas, g: &Grid, x: i32, y: i32, col: Rgb, a: f32) {
        for (i, on) in g.mask().into_iter().enumerate() {
            if on {
                let (dx, dy) = (i as i32 % g.w(), i as i32 / g.w());
                c.blend(x + dx, y + dy, col, a);
            }
        }
    }

    /// Things in the air: smoke, falling leaves, emotes, a butterfly, and a
    /// passing cloud's shadow.
    fn draw_air(&self, c: &mut Canvas, t: f32, light: Light, walker: (i32, i32)) {
        let smoke = if light == Light::Night {
            SMOKE[1]
        } else {
            SMOKE[0]
        };
        let (first, last) = (
            ((t - 4.0) / 0.9).floor().max(0.0) as i64,
            (t / 0.9).floor() as i64,
        );
        for k in first..=last {
            let a = t - k as f32 * 0.9;
            if !(0.0..=4.0).contains(&a) {
                continue;
            }
            let x = CHIMNEY_TOP.0 + a * 3.0 + (a * 2.0).sin() * 1.5;
            let y = CHIMNEY_TOP.1 - a * 5.0;
            let r = (1.0 + a * 0.6).round() as i32;
            c.disc_a(round(x), round(y), r, smoke, (0.75 - a * 0.18).max(0.0));
        }
        let (first, last) = (
            ((t - 6.0) / 2.6).floor().max(0.0) as i64,
            (t / 2.6).floor() as i64,
        );
        for k in first..=last {
            let a = t - k as f32 * 2.6;
            if !(0.0..6.0).contains(&a) {
                continue;
            }
            let mut r = SplitMix64::new(0x1eaf_u64 ^ k as u64);
            let tr = &self.trees[1 + r.below(2) as usize];
            let x = tr.x as f32 + (unit(&mut r) - 0.5) * 16.0 + (a * 3.0).sin() * 3.0;
            let y = ((tr.y - 22) as f32 + a * 7.0).min(tr.y as f32);
            let col = if light == Light::Gold {
                AUTUMN_LEAF
            } else {
                LEAF[3]
            };
            c.rect(round(x), round(y), 2, 1, col);
        }
        let (wx, wy) = walker;
        let age = t % 7.0;
        if age < 2.2 {
            self.bubble(c, wx - 2, wy - 31, &self.heart, age);
        }
        let age = (t + 3.0) % 6.0;
        if age < 1.8 {
            self.bubble(c, 135, 61, &self.note, age);
        }
        if Self::dozing(t) {
            for k in 0..3 {
                let a = (t * 0.6 + k as f32 * 0.8) % 2.4;
                let (x, y) = (round(97.0 + a * 3.0), round(32.0 - a * 6.0));
                Self::stamp(c, &self.zed, x, y, DOZE, 1.0 - a / 2.4);
            }
        }
        if light != Light::Night {
            let bx = round(100.0 + (t * 0.7).sin() * 46.0);
            let by = round(72.0 + (t * 1.3).sin() * 16.0 + (t * 7.0).sin() * 1.5);
            let open = ((t * 10.0).floor() as i64).rem_euclid(2) == 1;
            let span = if open { 2 } else { 1 };
            c.rect(bx, by, 1, 2, O);
            c.rect(bx - span, by - 1, span, 2, PINK);
            c.rect(bx + 1, by - 1, span, 2, PINK);
        }
        if light == Light::Day {
            let cx = (t * 6.0) % (W + 120) as f32 - 60.0;
            c.oval_a(round(cx), 60, 40, 14, LEAF[0], 0.12);
        }
    }

    fn light(&self, c: &mut Canvas, t: f32, light: Light) {
        match light {
            Light::Day => {}
            Light::Gold => {
                // A light rosy tint keeps the greens fresh; a strong peach
                // one turns them olive.
                c.multiply(hex(0xffe2c4));
                c.add([80, 30, 20], 0.10);
            }
            Light::Night => {
                c.multiply(hex(0x4b5a9e));
                for (x, y) in WINDOW_GLASS {
                    c.rect(x, y, 5, 4, LIT);
                    c.rect(x + 2, y, 1, 4, LIT_FRAME);
                    c.rect(x, y + 2, 5, 1, LIT_FRAME);
                }
                c.rect(LAMP.0 - 1, LAMP.1 - 2, 3, 4, LAMP_NIGHT);
                for (x, y) in WINDOW_GLASS {
                    c.glow(x + 2, y + 3, 16, WARM_LIGHT, 0.38);
                }
                c.glow(LAMP.0, LAMP.1, 18, WARM_LIGHT, 0.38);
                for &(fx, fy, ph) in &self.flies {
                    let x = round(fx + (t * 0.5 + ph).sin() * 12.0);
                    let y = round(fy + (t * 0.8 + ph * 2.0).sin() * 6.0);
                    if (t * 2.0 + ph * 3.0).sin() > 0.2 {
                        c.rect_a(x - 1, y - 1, 3, 3, [255, 240, 140], 0.25);
                        c.put(x, y, FIREFLY);
                    }
                }
            }
        }
    }
}

fn bake_ground(r: &mut SplitMix64, noise: &Noise, path: &[(f32, f32)]) -> Canvas {
    let mut g = Canvas::filled(W, H, GRASS[1]);
    for y in 0..H {
        for x in 0..W {
            let n = noise.at(x, y) + (unit(r) - 0.5) * 0.12;
            let c = if n < 0.32 {
                GRASS[0]
            } else if n < 0.64 {
                GRASS[1]
            } else {
                GRASS[2]
            };
            g.put(x, y, c);
        }
    }
    for _ in 0..260 {
        let x = (unit(r) * W as f32) as i32;
        let y = (unit(r) * H as f32) as i32;
        if noise.at(x, y) < 0.45 {
            g.rect(x, y, 2, 1, GRASS_TUFT);
        } else {
            g.put(x, y, GRASS_TIP);
        }
    }
    for &(a, b) in path {
        g.disc(round(a), round(b), 5, PATH_EDGE);
    }
    for &(a, b) in path {
        g.disc(round(a), round(b), 4, PATH_FILL);
    }
    let pick = |r: &mut SplitMix64| path[(unit(r) * path.len() as f32) as usize % path.len()];
    for _ in 0..70 {
        let (a, b) = pick(r);
        let x = round(a) + round((unit(r) - 0.5) * 6.0);
        let y = round(b) + round((unit(r) - 0.5) * 6.0);
        g.put(x, y, PEBBLE[usize::from(unit(r) < 0.5)]);
    }
    for _ in 0..40 {
        let (a, b) = pick(r);
        let side = if unit(r) < 0.5 { -1 } else { 1 };
        g.put(
            round(a) + 5 * side,
            round(b) + round((unit(r) - 0.5) * 4.0),
            GRASS[1],
        );
    }
    for y in 80..H {
        for x in 128..W {
            let e = pond_dist(x, y);
            let c = if e <= 1.0 {
                if pond_dist(x, y - 2) > 1.0 || pond_dist(x, y - 1) > 1.0 {
                    BANK
                } else if e < 0.5 {
                    WATER[0]
                } else if e < 0.82 {
                    WATER[1]
                } else {
                    WATER[2]
                }
            } else if e < 1.09 {
                SHORE
            } else if e < 1.28 {
                SAND[usize::from(unit(r) < 0.18)]
            } else {
                continue;
            };
            g.put(x, y, c);
        }
    }
    for (cx, cy, rx, ry) in [
        (52, 54, 27, 4),
        (18, 94, 11, 3),
        (126, 41, 11, 3),
        (190, 52, 10, 3),
        (90, 56, 13, 2),
        (108, 64, 7, 2),
        (139, 92, 6, 1),
    ] {
        g.oval_a(cx, cy, rx, ry, SHADOW, 0.26);
    }
    g
}

fn bake_house(r: &mut SplitMix64) -> Canvas {
    let mut h = Canvas::new(52, 50);
    // The chimney goes first so the roof covers its foot.
    h.rect(35, 0, 8, 13, O);
    h.rect(36, 1, 6, 11, WOOD[1]);
    h.rect(36, 1, 1, 11, WOOD[2]);
    for y in [3, 6, 9] {
        h.rect(36, y, 6, 1, WOOD[0]);
    }
    h.rect(34, 0, 10, 2, O);
    h.rect(35, 0, 8, 1, DARK_WOOD);
    // Plank walls, shaded on the right, away from the light.
    h.rect(5, 25, 42, 22, O);
    h.rect(6, 26, 40, 20, WALL);
    h.rect(40, 26, 6, 20, WALL_SHADE);
    for y in [29, 33, 37, 41] {
        for x in 6..46 {
            if unit(r) > 0.15 {
                h.put(x, y, if x >= 40 { WALL_DEEP } else { WALL_LINE });
            }
        }
    }
    h.rect(6, 26, 40, 2, WALL_DEEP);
    // A stone footing with one cracked stone.
    h.rect(5, 43, 42, 4, O);
    h.rect(6, 44, 40, 2, STONE[0]);
    h.rect(6, 45, 40, 1, STONE[1]);
    for x in (8..46).step_by(5) {
        h.rect(x, 44, 1, 2, STONE[2]);
    }
    h.rect(17, 44, 2, 1, STONE[3]);
    // Shingled roof: rows of scallops, lit on the left.
    let (top, bot) = (6, 27);
    h.rect(9, top - 1, 34, 1, O);
    for y in top..=bot {
        let k = (y - top) as f32 / (bot - top) as f32;
        let (x0, x1) = (round(10.0 - 9.0 * k), round(41.0 + 9.0 * k));
        h.put(x0 - 1, y, O);
        h.put(x1 + 1, y, O);
        let (ry, row) = ((y - top) % 3, (y - top) / 3);
        for x in x0..=x1 {
            let u = (x - x0) as f32 / (x1 - x0) as f32;
            let right = u > 0.66;
            let mut c = if right { ROOF_SHADE } else { ROOF };
            if ry == 2 && (x + row * 2) % 4 != 0 {
                c = if right { ROOF_DEEP_SHADE } else { ROOF_DEEP };
            }
            if ry == 0 && u < 0.45 {
                c = ROOF_LIGHT;
            }
            if y == top {
                c = ROOF_LIGHT;
            }
            if y == bot {
                c = ROOF_EAVE;
            }
            h.put(x, y, c);
        }
    }
    // A missing shingle and a dip in the ridge: lived-in, not new.
    h.rect(17, 15, 2, 2, ROOF_EAVE);
    h.rect(26, top, 2, 1, ROOF);
    // A round-topped door, left a little ajar.
    h.rect(22, 32, 10, 14, O);
    h.rect(23, 33, 8, 13, DOOR[0]);
    h.put(22, 32, WALL);
    h.put(31, 32, WALL);
    h.put(23, 33, O);
    h.put(30, 33, O);
    h.rect(29, 34, 1, 11, DOOR[1]);
    h.rect(24, 35, 2, 4, DOOR[1]);
    h.rect(27, 35, 2, 4, DOOR[1]);
    h.rect(24, 41, 5, 1, DOOR[1]);
    h.put(28, 39, BRASS);
    h.rect(30, 34, 1, 11, DOOR[2]);
    h.rect(25, 28, 4, 3, LEAF[2]);
    h.rect(26, 29, 2, 1, RED);
    h.rect(21, 46, 12, 2, STONE[0]);
    h.rect(21, 47, 12, 1, STONE[2]);
    // Two windows with flower boxes.
    for wx in [9, 34] {
        let wy = 29;
        h.rect(wx, wy, 9, 8, O);
        h.rect(wx + 1, wy + 1, 7, 6, CREAM);
        h.rect(wx + 2, wy + 2, 5, 4, GLASS);
        h.rect(wx + 4, wy + 2, 1, 4, CREAM);
        h.rect(wx + 2, wy + 4, 5, 1, CREAM);
        h.put(wx + 2, wy + 2, GLINT);
        h.put(wx + 5, wy + 2, GLINT);
        h.rect(wx - 1, wy + 8, 11, 3, O);
        h.rect(wx, wy + 9, 9, 1, WOOD[1]);
        for i in 0..9 {
            let c = if i % 2 == 1 {
                LEAF[2]
            } else if i % 4 != 0 {
                PINK
            } else {
                GOLD
            };
            h.put(wx + i, wy + 7, c);
        }
    }
    h
}

/// A tree from overlapping leaf clumps (never one perfect circle), shaded
/// from the top left, on a short trunk. Rows 0 to 27 are the crown.
fn bake_tree(seed: u64, fruit: bool) -> Canvas {
    let mut r = SplitMix64::new(seed);
    let mut c = Canvas::new(30, 40);
    let lumps: Vec<(f32, f32, f32)> = [
        (15, 14, 9),
        (9, 16, 7),
        (21, 16, 7),
        (15, 8, 7),
        (10, 10, 5),
        (20, 10, 5),
    ]
    .into_iter()
    .map(|(a, b, s)| {
        let jx = ((unit(&mut r) - 0.5) * 2.0).round();
        let jy = ((unit(&mut r) - 0.5) * 2.0).round();
        (a as f32 + jx, b as f32 + jy, s as f32)
    })
    .collect();
    let inside = |x: i32, y: i32| {
        lumps.iter().any(|&(a, b, s)| {
            let (dx, dy) = (x as f32 - a, y as f32 - b);
            dx * dx + dy * dy <= s * s + s * 0.5
        })
    };
    c.rect(13, 22, 5, 13, O);
    c.rect(14, 22, 3, 12, BARK[0]);
    c.rect(14, 22, 1, 12, WOOD[1]);
    c.rect(16, 22, 1, 12, BARK[1]);
    c.rect(12, 33, 7, 2, O);
    c.rect(13, 33, 5, 1, BARK[1]);
    for y in 0..28 {
        for x in 0..30 {
            if inside(x, y) {
                let mut best = lumps[0];
                let mut depth = f32::MIN;
                for &l in &lumps {
                    let d = l.2 - (x as f32 - l.0).hypot(y as f32 - l.1);
                    if d > depth {
                        depth = d;
                        best = l;
                    }
                }
                let (ox, oy) = ((x as f32 - best.0) / best.2, (y as f32 - best.1) / best.2);
                let b = -(ox * 0.55 + oy * 0.85) - (y as f32 - 13.0) / 26.0 * 0.7
                    + (unit(&mut r) - 0.5) * 0.3;
                let col = if b > 0.8 {
                    LEAF[4]
                } else if b > 0.3 {
                    LEAF[3]
                } else if b > -0.3 {
                    LEAF[2]
                } else {
                    LEAF[1]
                };
                c.put(x, y, col);
            } else if inside(x + 1, y) || inside(x - 1, y) || inside(x, y + 1) || inside(x, y - 1) {
                c.put(x, y, LEAF[0]);
            }
        }
    }
    for _ in 0..26 {
        let x = (unit(&mut r) * 30.0) as i32;
        let y = (unit(&mut r) * 26.0) as i32;
        if inside(x, y) && inside(x + 1, y) && inside(x, y - 1) {
            c.rect(x, y, 2, 1, LEAF_TICK[0]);
            c.put(x, y - 1, LEAF_TICK[1]);
        }
    }
    if fruit {
        for (a, b) in [(9, 13), (19, 11), (14, 18), (22, 17)] {
            c.rect(a, b, 2, 2, PEACH[0]);
            c.put(a, b, PEACH[1]);
            c.put(a + 1, b + 1, PEACH[2]);
        }
    }
    c
}

/// Writes the scene at `t` to a PNG, each art pixel `scale` screen pixels.
pub fn shot(path: &Path, t: f32, light: Light, scale: i32) -> Result<(), String> {
    save_png(path, &Scene::new().render(t, light).scaled(scale))
}

/// Writes a canvas to a PNG.
pub fn save_png(path: &Path, c: &Canvas) -> Result<(), String> {
    let name = path.to_str().ok_or("the path must be valid UTF-8")?;
    std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // `export_png` flips rows (it expects render-target images), so the rows
    // go in bottom first.
    let row = (c.w * 4) as usize;
    let bytes: Vec<u8> = c.rgba().chunks(row).rev().flatten().copied().collect();
    let image = macroquad::texture::Image {
        bytes,
        width: c.w as u16,
        height: c.h as u16,
    };
    image.export_png(name);
    Ok(())
}

/// The style sample in a window: 1, 2, 3 or L to change the light,
/// Esc to quit.
pub async fn run(start: Light) {
    use macroquad::prelude::{
        Color, DrawTextureParams, FilterMode, Image, KeyCode, Texture2D, WHITE, clear_background,
        draw_texture_ex, get_time, is_key_pressed, next_frame, screen_height, screen_width, vec2,
    };
    let scene = Scene::new();
    let mut light = start;
    let first = scene.render(0.0, light);
    let texture = Texture2D::from_rgba8(W as u16, H as u16, &first.rgba());
    texture.set_filter(FilterMode::Nearest);
    let began = get_time();
    loop {
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        if is_key_pressed(KeyCode::L) || is_key_pressed(KeyCode::Space) {
            light = light.next();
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
        let frame = scene.render(t, light);
        texture.update(&Image {
            bytes: frame.rgba(),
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

    fn mean(c: &Canvas, f: impl Fn([u8; 3]) -> f32) -> f32 {
        let mut s = 0.0;
        for y in 0..c.h {
            for x in 0..c.w {
                s += f(c.rgb(x, y));
            }
        }
        s / (c.w * c.h) as f32
    }

    #[test]
    fn light_parses_and_cycles() {
        assert_eq!(Light::parse("day"), Some(Light::Day));
        assert_eq!(Light::parse("gold"), Some(Light::Gold));
        assert_eq!(Light::parse("night"), Some(Light::Night));
        assert_eq!(Light::parse("noon"), None);
        assert_eq!(Light::Day.next().next().next(), Light::Day);
    }

    #[test]
    fn render_fills_the_scene() {
        let c = Scene::new().render(1.0, Light::Day);
        assert_eq!((c.w, c.h), (W, H));
        assert!(c.rgba().chunks(4).all(|p| p[3] == 255));
    }

    #[test]
    fn a_moment_always_looks_the_same() {
        let s = Scene::new();
        assert_eq!(s.render(3.3, Light::Gold), s.render(3.3, Light::Gold));
        assert_eq!(
            Scene::new().render(3.3, Light::Gold),
            s.render(3.3, Light::Gold)
        );
    }

    #[test]
    fn the_scene_is_alive() {
        let s = Scene::new();
        let (a, b) = (s.render(1.0, Light::Day), s.render(1.25, Light::Day));
        let changed = (0..H)
            .flat_map(|y| (0..W).map(move |x| (x, y)))
            .filter(|&(x, y)| a.rgb(x, y) != b.rgb(x, y))
            .count();
        assert!(
            changed >= 40,
            "only {changed} pixels moved in a quarter second"
        );
    }

    #[test]
    fn night_is_darker_and_golden_hour_is_warmer() {
        let s = Scene::new();
        let day = s.render(2.0, Light::Day);
        let gold = s.render(2.0, Light::Gold);
        let night = s.render(2.0, Light::Night);
        assert!(mean(&night, luma) < 0.6 * mean(&day, luma));
        let warmth = |c: [u8; 3]| c[0] as f32 - c[2] as f32;
        assert!(mean(&gold, warmth) > mean(&day, warmth) + 10.0);
    }

    #[test]
    fn windows_glow_at_night() {
        let s = Scene::new();
        let day = s.render(2.0, Light::Day);
        let night = s.render(2.0, Light::Night);
        let (wx, wy) = WALL_PROBE;
        for (gx, gy) in WINDOW_GLASS {
            let g = day.rgb(gx, gy + 1);
            assert!(g[2] > g[0], "daytime glass reflects the sky");
            assert!(
                luma(night.rgb(gx, gy + 1)) > 1.5 * luma(night.rgb(wx, wy)),
                "lit windows outshine the wall at night"
            );
        }
    }

    #[test]
    fn the_walker_stays_on_the_path() {
        let s = Scene::new();
        for i in 0..80 {
            let (x, y) = s.walker(i as f32 * 0.37);
            let near = s
                .path()
                .iter()
                .any(|&(px, py)| (px - x as f32).abs() <= 1.5 && (py - y as f32).abs() <= 1.5);
            assert!(near, "({x}, {y}) is off the path");
        }
    }

    #[test]
    fn daylight_has_no_pure_black() {
        let c = Scene::new().render(4.0, Light::Day);
        assert!(c.rgba().chunks(4).all(|p| p[..3] != [0, 0, 0]));
    }

    #[test]
    fn shot_writes_a_scaled_png() {
        let path = std::env::temp_dir().join(format!("terrarium-shot-{}.png", std::process::id()));
        shot(&path, 1.0, Light::Night, 3).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
        assert_eq!((width, height), (W as u32 * 3, H as u32 * 3));
    }
}
