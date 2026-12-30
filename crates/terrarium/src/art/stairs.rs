//! The five flights of stairs, a tile wide, for a ledge that faces any of the
//! four ways. They begin at its lip and come out onto the ground below.

use terrarium_core::time::Season;

use super::buildings::WOOD;
use super::canvas::{Canvas, Rgb, hex};
use super::decor::{CARD, DONE, DecorArt, ICE, Item, SNOW, edge, snow};
use super::kit::{self, O, TILE, TileMap};

type Tile = (i32, i32);

/// The stairs the shop sells, from cheap to dear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Log,
    Plank,
    Stone,
    Brick,
    Garden,
}

use Style::*;

pub const STYLES: [Style; 5] = [Log, Plank, Stone, Brick, Garden];

/// Which way a flight goes down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Down {
    South,
    West,
    North,
    East,
}

pub const WAYS: [Down; 4] = [Down::South, Down::West, Down::North, Down::East];

/// Light, middle, and dark of what is trodden on, and its riser.
type Tread = [Rgb; 4];
const EARTH: Tread = [hex(0xe0bd8c), hex(0xcaa174), hex(0xb08860), hex(0x8f6a4c)];
const BARK: [Rgb; 4] = [hex(0xd9a56c), hex(0xb67e4c), hex(0x8f5e3b), hex(0x6b4636)];
const PLANKS: Tread = [hex(0xf0cc94), hex(0xdcae72), hex(0xbd8c58), hex(0x8a5f42)];
const SLAB: Tread = [hex(0xf1ebe0), hex(0xd8d0c5), hex(0xb9afa9), hex(0x8b8088)];
const REDS: Tread = [hex(0xe9a582), hex(0xcf7d5e), hex(0xa9594a), hex(0x7f4241)];
const PALE: Tread = [hex(0xfffaf0), hex(0xf2e7d5), hex(0xd8c8b4), hex(0xb09c98)];
const LEAF: [Rgb; 3] = [hex(0x9ccf6a), hex(0x5fa653), hex(0x3f8148)];
const BLOOMS: [Rgb; 4] = [hex(0xff8fa6), hex(0xffd76a), hex(0xfffaf0), hex(0xc79bea)];
const GLOW: [Rgb; 2] = [hex(0xfff0b4), hex(0xffcf6a)];
const IRON: [Rgb; 2] = [hex(0x566679), hex(0x3f4b5d)];

/// Where the tile at the foot of the ledge is on a picture of a flight.
pub const AT: Tile = (12, 24);
const SIZE: Tile = (TILE + 2 * AT.0, TILE + AT.1 + 12);
/// How many steps there are, and from the back of one to the next.
const STEPS: i32 = 5;
const STEP: i32 = 4;
/// How far they cut into the lip.
const CUT: i32 = 2;
/// Seen from the side, how high the top step is over the ground below, as high
/// as a ledge looks from the front, and how far each one drops.
const HIGH: i32 = kit::LEDGE_FACE;
const DROP: i32 = 3;
/// How thick a step is from the side. What holds them up shows under them.
const THICK: i32 = 4;
/// From the side there are fewer steps, each a little longer.
const SIDE: i32 = 4;
const RUN: i32 = 5;
/// Seen from the side, the foot of the near wall and how deep the steps are.
/// The top step lies on the tile it leads to; the ground below is as much
/// farther down the screen as at the front of a ledge.
const BASE: i32 = TILE + 9;
const DEEP: i32 = 12;

/// How many texels up the screen somebody is moved, `k` out from the lip, on a
/// flight that goes east or west: hardly at all on the top step, which lies
/// level with the ground it leads to, and down with every step from there.
/// They come to either end over a few texels.
pub fn lift(k: f32) -> f32 {
    const NEAR: f32 = 8.0;
    /// Where their feet are on a tile, and on a step from its near edge.
    const FEET: i32 = 13;
    const ON: i32 = 4;
    let k = k + CUT as f32;
    let long = (SIDE * RUN) as f32;
    let step = (k / RUN as f32).floor().clamp(0.0, (SIDE - 1) as f32);
    let up = (FEET + ON + HIGH - BASE) as f32 - DROP as f32 * step;
    let past = (-k).max(k - long).max(0.0);
    up * (1.0 - past / NEAR).max(0.0)
}

fn speck(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^ (h >> 15)
}

/// A post or a pier `wide` and `tall`, standing on (`x`, `y`).
fn post(c: &mut Canvas, (x, y): Tile, wide: i32, tall: i32, ramp: [Rgb; 3]) {
    let left = x - wide / 2;
    c.rect(left, y - tall + 1, wide, tall, ramp[1]);
    c.rect(left, y - tall + 1, 1, tall, ramp[0]);
    c.rect(left + wide - 1, y - tall + 1, 1, tall, ramp[2]);
    c.rect(left, y - tall + 1, wide, 1, ramp[0]);
}

fn lantern(c: &mut Canvas, (x, y): Tile) {
    c.rect(x - 2, y - 7, 5, 1, IRON[1]);
    c.rect(x - 1, y - 8, 3, 1, IRON[0]);
    c.rect(x - 1, y - 6, 3, 4, GLOW[1]);
    c.rect(x - 1, y - 6, 2, 2, GLOW[0]);
    c.rect(x - 2, y - 2, 5, 1, IRON[0]);
}

/// Leaves and a few blooms in a trough `wide` across.
fn planting(c: &mut Canvas, (x, y): Tile, (wide, deep): Tile, season: Season) {
    for b in 0..deep {
        for a in 0..wide {
            let h = speck(x + a * 3, y + b * 5);
            if b == 0 && h.is_multiple_of(3) {
                continue;
            }
            let bloom = h % 7 == 1 && season != Season::Winter;
            let shade = usize::from(b * 3 >= deep) + usize::from(b * 3 >= 2 * deep);
            let col = if bloom {
                BLOOMS[(h >> 5) as usize % 4]
            } else if season == Season::Winter && speck((x + a) / 2, (y + b) / 2) % 5 < 3 {
                // Snow lies on it in lumps, leaves showing between them.
                if h.is_multiple_of(4) { ICE } else { SNOW }
            } else {
                LEAF[shade]
            };
            c.put(x + a, y + b, col);
        }
    }
}

/// What a step is made of, `v` across it: light, middle, or dark.
fn grain(style: Style, step: i32, v: i32) -> usize {
    let h = speck(v / 3, step * 11);
    match style {
        Log => usize::from(h.is_multiple_of(4)),
        Plank => usize::from((v + step * 5) % 9 == 0) * 2,
        Stone if (v + step * 4) % 7 == 6 => 2,
        Stone => usize::from(speck((v + step * 4) / 7, step).is_multiple_of(3)),
        Brick if (v + step % 2 * 2) % 5 == 4 => 2,
        Brick => usize::from(!h.is_multiple_of(4)),
        Garden => usize::from((v + step * 6) % 11 == 10) * 2,
    }
}

fn ramp(style: Style) -> Tread {
    match style {
        Log => BARK,
        Plank => PLANKS,
        Stone => SLAB,
        Brick => REDS,
        Garden => PALE,
    }
}

/// The steps of a flight that goes down towards us, or away.
fn upright(c: &mut Canvas, style: Style, away: bool, season: Season) {
    let r = ramp(style);
    let (ax, ay) = AT;
    if away {
        // The ledge hides most of each step: the lower, the darker.
        for step in 0..STEPS {
            let y = ay + TILE + CUT - 2 - 2 * step;
            // With nothing beside them, they narrow as they go down.
            let n = if style == Log { (step + 1) / 2 } else { 0 };
            for v in n..TILE - n {
                let tall = if step == 0 { 4 } else { 2 };
                for d in 0..tall {
                    c.put(ax + v, y + d, r[grain(style, step, v).min(1)]);
                    c.blend(ax + v, y + d, O, 0.13 * step as f32);
                }
                c.put(ax + v, y, r[2]);
                c.blend(ax + v, y, O, 0.15 * step as f32);
            }
        }
        return;
    }
    for step in 0..STEPS {
        let y = ay - CUT + step * STEP;
        // No two logs are cut alike.
        let out = |left: bool| match style {
            Log => (speck(step, i32::from(left)) % 3) as i32,
            _ => 0,
        };
        for v in -out(true)..TILE + out(false) {
            let g = grain(style, step, v);
            c.put(ax + v, y, r[g]);
            c.put(
                ax + v,
                y + 1,
                if style == Brick { PALE[1] } else { r[g.max(1)] },
            );
            c.put(ax + v, y + 2, r[3]);
            c.put(ax + v, y + 3, r[3]);
            c.blend(ax + v, y + 3, O, 0.35);
            // Swept to the sides.
            let side = v.min(TILE - 1 - v);
            if season == Season::Winter && side < 3 - (speck(step, v) % 2) as i32 {
                c.put(ax + v, y, SNOW);
                c.put(ax + v, y + 1, ICE);
            }
        }
    }
}

/// What stands beside a flight that goes down towards us, or away.
fn upright_side(c: &mut Canvas, style: Style, away: bool, left: bool, season: Season) {
    let (ax, ay) = AT;
    let r = ramp(style);
    // The top and the foot of the flight.
    let (top, foot) = if away {
        (ay + TILE - 8, ay + TILE + CUT)
    } else {
        (ay - CUT, ay - CUT + STEPS * STEP - 1)
    };
    let x = if left { ax - 3 } else { ax + TILE };
    let mid = x + 1;
    match style {
        Log => {}
        Plank => {
            for y in top - 6..foot - 5 {
                c.put(mid, y, WOOD[0]);
                c.put(mid + 1, y, WOOD[2]);
            }
            for y in [top, foot] {
                post(c, (mid + 1, y), 3, 8, [WOOD[0], WOOD[1], WOOD[2]]);
            }
        }
        _ => {
            let cap = if style == Brick { PALE } else { r };
            for y in top - 2..=foot - 3 {
                for a in 0..3 {
                    let joint = (y - top).rem_euclid(6) == 5;
                    c.put(x + a, y, cap[if joint { 2 } else { [0, 1, 2][a as usize] }]);
                }
            }
            for y in foot - 2..=foot {
                c.rect(x, y, 3, 1, r[if y == foot { 3 } else { 2 }]);
            }
            pier(c, style, (mid, foot), season);
        }
    }
}

/// What the dearer flights have at their foot.
fn pier(c: &mut Canvas, style: Style, (x, y): Tile, season: Season) {
    let r = ramp(style);
    let tall = match style {
        Brick => 7,
        Garden => 5,
        _ => return,
    };
    post(c, (x, y), 5, tall, [r[0], r[1], r[2]]);
    c.rect(x - 3, y - tall, 7, 1, PALE[0]);
    c.rect(x - 3, y - tall + 1, 7, 1, PALE[2]);
    if style == Brick {
        lantern(c, (x, y - tall));
    } else {
        planting(c, (x - 3, y - tall - 5), (7, 5), season);
    }
}

/// The steps of a flight that goes down to the east.
fn sideways(c: &mut Canvas, style: Style, season: Season) {
    let r = ramp(style);
    let (ax, ay) = AT;
    let base = ay + BASE;
    for step in 0..SIDE {
        let high = HIGH - DROP * step;
        for k in 0..RUN {
            let x = ax - CUT + step * RUN + k;
            for v in 0..DEEP {
                let g = grain(style, step, v);
                // In the shade of the step above, and lit along its edge.
                let col = match (style, RUN - 1 - k) {
                    (Log, 0) => BARK[2],
                    (Log, 1) => BARK[usize::from(g > 0)],
                    (Log, _) => EARTH[usize::from(speck(x, v * 3).is_multiple_of(9))],
                    (Brick, 0) => PALE[1],
                    (_, 0) => r[0],
                    _ => r[g.max(1)],
                };
                let y = base - high - DEEP + v;
                c.put(x, y, col);
                if k == 0 && step > 0 {
                    c.put(x, y, if style == Log { EARTH[3] } else { r[3] });
                } else if k == 1 && step > 0 {
                    c.blend(x, y, O, 0.16);
                }
                let side = v.min(DEEP - 1 - v);
                if season == Season::Winter && k > 0 && side < 2 {
                    c.put(x, y, if side == 0 { SNOW } else { ICE });
                }
            }
            // Its near end, in the shade of its edge.
            for d in 0..THICK {
                let y = base - high + d;
                let course = (y - base).div_euclid(3);
                let joint = (y - base).rem_euclid(3) == 0 || (x + course * 2) % 5 == 0;
                let col = match style {
                    // The end of a log, on trodden earth.
                    Log if d < 3 && k >= RUN - 3 => match (RUN - 1 - k, d) {
                        (1, 1) => BARK[0],
                        _ => BARK[2],
                    },
                    Log => EARTH[3],
                    Plank if d == THICK - 1 => PLANKS[3],
                    Plank if k == RUN - 1 => WOOD[2],
                    Plank => PLANKS[2],
                    Stone | Brick if joint => r[3],
                    _ => r[2],
                };
                c.put(x, y, col);
                let shade = if d == 0 && style != Log { 0.45 } else { 0.12 };
                c.blend(x, y, O, shade);
            }
        }
    }
}

/// What holds up the steps of a flight that goes down to the east: each
/// stands on the ground in its own way, and none on a plain wall, or the
/// flight looks like a crate.
fn support(c: &mut Canvas, style: Style, season: Season) {
    let (ax, ay) = AT;
    let r = ramp(style);
    let first = ax - CUT;
    let ground = ay + BASE;
    // The first row under the steps, `k` along them.
    let under = |k: i32| ground - HIGH + k / RUN * DROP + THICK;
    let long = SIDE * RUN;
    for k in CUT..long {
        let x = first + k;
        for y in under(k)..=ground {
            let shade = if y == under(k) { 0.35 } else { 0.0 };
            let h = speck(x, y * 5);
            let col = match style {
                // Trodden into a bank of earth.
                Log if h.is_multiple_of(7) => EARTH[1],
                Log => EARTH[2],
                // Behind the posts it is dark.
                Plank => PLANKS[3],
                Stone | Brick => r[3],
                Garden if season == Season::Winter && speck(x / 2, y / 2) % 5 < 2 => {
                    if h.is_multiple_of(3) { ICE } else { SNOW }
                }
                Garden if y < ground => LEAF[1 + usize::from(!h.is_multiple_of(3))],
                Garden => LEAF[2],
            };
            c.put(x, y, col);
            let shade = match style {
                Plank => 0.45,
                Stone => 0.4,
                _ => shade,
            };
            c.blend(x, y, O, shade);
        }
    }
    match style {
        Log => {}
        Plank => {
            // Posts on a sill, with a brace.
            c.rect(first + CUT, ground - 1, long - CUT, 1, WOOD[0]);
            c.rect(first + CUT, ground, long - CUT, 1, WOOD[2]);
            for k in [CUT + 1, CUT + 7, CUT + 13] {
                let tall = ground - under(k) + 1;
                c.rect(first + k, under(k), 1, tall, WOOD[0]);
                c.rect(first + k + 1, under(k), 1, tall, WOOD[1]);
            }
        }
        Stone => {
            // Boulders, the biggest against the ledge.
            for (k, up, wide, tall) in [
                (2, 0, 5, 4),
                (2, 5, 3, 3),
                (6, 3, 4, 4),
                (8, 0, 5, 3),
                (14, 0, 3, 2),
            ] {
                let (x, y) = (first + k, ground - up - tall + 1);
                for b in 0..tall {
                    for a in 0..wide {
                        let corner = (a == 0 || a == wide - 1) && (b == 0 || b == tall - 1);
                        if corner || y + b < under(k + a) {
                            continue;
                        }
                        let col = if a + b < 3 && b < 2 {
                            r[0]
                        } else if b == tall - 1 || a == wide - 1 {
                            r[2]
                        } else {
                            r[1]
                        };
                        c.put(x + a, y + b, col);
                    }
                }
            }
        }
        Brick => {
            // Courses on a pale footing.
            for k in CUT..long {
                for y in under(k) + 1..ground {
                    let course = ground - y;
                    let joint = (k + course % 2 * 2) % 5 == 0;
                    let col = if joint {
                        r[3]
                    } else {
                        r[1 + (course % 2) as usize]
                    };
                    c.put(first + k, y, col);
                }
                c.put(first + k, ground, PALE[2]);
            }
        }
        Garden => {
            for (n, k) in (CUT + 1..long - 5).step_by(3).enumerate() {
                let y = under(k) + 1 + (speck(k, 3) % 3) as i32;
                if y < ground && season != Season::Winter {
                    c.put(first + k, y, BLOOMS[n % 4]);
                }
            }
        }
    }
}

/// The top step of a flight that goes down to the east lies open to the ground
/// it leads to: no outline across the way. Earth and leaves lie on the ground
/// without a dark line around them.
fn open_up(c: &mut Canvas, style: Style) {
    let (ax, ay) = AT;
    for v in 0..=DEEP + THICK {
        c.set(ax - CUT - 1, ay + BASE - HIGH - DEEP + v, [0; 4]);
    }
    let rim = match style {
        Log => EARTH[3],
        Garden => LEAF[2],
        _ => return,
    };
    for x in ax..ax - CUT + SIDE * RUN - RUN {
        // Here and there it lies a little farther out.
        let y = ay + BASE + 1;
        c.put(x, y, rim);
        if speck(x / 2, 7).is_multiple_of(3) {
            c.put(x, y + 1, rim);
        }
    }
}

/// What stands beside a flight that goes down to the east, on the `near`
/// side or behind it.
fn sideways_side(c: &mut Canvas, style: Style, near: bool, season: Season) {
    let (ax, ay) = AT;
    // The ground under this side.
    let base = ay + BASE - if near { 0 } else { DEEP };
    let long = SIDE * RUN;
    let first = ax - CUT;
    let up = |k: i32| HIGH - DROP * k * SIDE / long;
    match style {
        Log | Stone => {}
        Plank => {
            for k in 1..long - 1 {
                c.put(first + k, base - up(k) - 6, WOOD[0]);
                c.put(first + k, base - up(k) - 5, WOOD[2]);
            }
            for k in [1, long - 2] {
                let ramp = [WOOD[0], WOOD[1], WOOD[2]];
                post(c, (first + k, base - up(k) + 1), 3, 8, ramp);
            }
        }
        // One at the foot is enough: two would stand in each other's way.
        Brick | Garden if near => {
            if style == Garden {
                for k in 0..long - 3 {
                    let hang = 2 + (speck(k / 2, 5) % 3) as i32;
                    planting(c, (first + k, base - up(k)), (1, hang), season);
                }
            }
            pier(c, style, (first + long, base), season);
        }
        Brick | Garden => {}
    }
}

fn mirrored(c: &Canvas) -> Canvas {
    let mut m = Canvas::new(c.w, c.h);
    for y in 0..c.h {
        for x in 0..c.w {
            if let Some(p) = c.get(x, y) {
                m.set(c.w - 1 - x, y, p);
            }
        }
    }
    m
}

/// What there is of a flight before its steps: the marked-out ground at its
/// foot, then the beams they will lie on, `beams` telling where from and to.
fn site(stage: u8, beams: &[(Tile, Tile)]) -> Canvas {
    const ROPE: Rgb = hex(0xe8d6b4);
    let mut c = Canvas::new(SIZE.0, SIZE.1);
    let (ax, ay) = AT;
    if stage > 0 {
        for &((x0, y0), (x1, y1)) in beams {
            let m = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
            for i in 0..=m {
                let (x, y) = (x0 + (x1 - x0) * i / m, y0 + (y1 - y0) * i / m);
                c.rect(x, y, 2, 2, WOOD[1]);
                c.put(x, y, WOOD[0]);
            }
        }
    }
    let (far, near) = (ay + 3, ay + TILE + 1);
    let (left, right) = (ax - 1, ax + TILE);
    for y in [far, near] {
        for x in left..=right {
            let sag = i32::from((2 * x - left - right).abs() < TILE / 2);
            c.put(x, y - 5 + sag, ROPE);
        }
    }
    for (x, y) in [(left, far), (right, far), (left, near), (right, near)] {
        post(&mut c, (x, y), 3, 8, [WOOD[0], WOOD[1], WOOD[2]]);
    }
    if stage == 0 {
        // What it will take, in a small stack.
        for (d, up) in [(0, 0), (1, 2)] {
            c.rect(ax + 3 + d, ay + 11 - up, 10 - 2 * d, 2, WOOD[0]);
            c.rect(ax + 3 + d, ay + 12 - up, 10 - 2 * d, 1, WOOD[1]);
        }
    }
    c
}

/// The two pictures of a flight: what people tread on with what is behind
/// them, and what is before them. `turn` is the way it goes down, as in
/// `WAYS`; `stage` is below `DONE` while it is built, from its foot up.
pub fn parts(style: Style, turn: u8, stage: u8, season: Season) -> [DecorArt; 2] {
    let down = WAYS[usize::from(turn % 4)];
    let mut under = Canvas::new(SIZE.0, SIZE.1);
    let mut over = Canvas::new(SIZE.0, SIZE.1);
    let along = matches!(down, Down::East | Down::West);
    let done = stage == DONE;
    let (ax, ay) = AT;
    if along {
        support(&mut under, style, season);
        sideways(&mut under, style, season);
    } else {
        upright(&mut under, style, down == Down::North, season);
    }
    if !done {
        // The first row or column of the steps that are there.
        let built = |all: i32| all - [0, all / 3 + 1, all - 1][usize::from(stage)];
        let there = |x: i32, y: i32| match down {
            Down::South => y >= ay - CUT + built(STEPS) * STEP,
            Down::North => y < ay + TILE + CUT - 2 * built(STEPS),
            _ => x >= ax - CUT + built(SIDE) * RUN,
        };
        let beams = match down {
            Down::South => [2, TILE - 4].map(|v| {
                let x = ax + v;
                ((x, ay - CUT), (x, ay - CUT + STEPS * STEP - 2))
            }),
            Down::North => [2, TILE - 4].map(|v| {
                let x = ax + v;
                ((x, ay + TILE + CUT - 2 * STEPS), (x, ay + TILE))
            }),
            _ => [0, DEEP - 2].map(|v| {
                let y = ay + BASE - DEEP + v;
                ((ax - CUT, y - HIGH), (ax - CUT + SIDE * RUN - 2, y - 2))
            }),
        };
        let mut site = site(stage, &beams);
        for y in 0..under.h {
            for x in 0..under.w {
                if let Some(p) = under.get(x, y).filter(|p| p[3] > 0)
                    && there(x, y)
                {
                    site.set(x, y, p);
                }
            }
        }
        under = site;
    } else if along {
        sideways_side(&mut under, style, false, season);
        sideways_side(&mut over, style, true, season);
    } else {
        for left in [true, false] {
            upright_side(&mut under, style, down == Down::North, left, season);
        }
    }
    edge(&mut under);
    edge(&mut over);
    if along && done {
        open_up(&mut under, style);
    }
    if season == Season::Winter {
        snow(&mut under);
        snow(&mut over);
    }
    let mut lights = Vec::new();
    if style == Brick && done {
        let end = ax - CUT + SIDE * RUN;
        lights = match down {
            Down::South => vec![(ax - 2, ay + 6, 26), (ax + TILE + 1, ay + 6, 26)],
            Down::North => vec![(ax - 2, ay + 7, 26), (ax + TILE + 1, ay + 7, 26)],
            _ => vec![(end, ay + BASE - 11, 26)],
        };
    }
    if down == Down::West {
        (under, over) = (mirrored(&under), mirrored(&over));
        for l in &mut lights {
            l.0 = SIZE.0 - 1 - l.0;
        }
    }
    // It covers the tile up on the ledge too.
    let foot = match down {
        Down::South => (ax + TILE / 2, ay + TILE - 1),
        Down::North => (ax + TILE / 2, ay + 2 * TILE - 1),
        Down::West => (ax + TILE, ay + TILE - 1),
        Down::East => (ax, ay + TILE - 1),
    };
    [(under, Vec::new()), (over, lights)].map(|(canvas, lights)| DecorArt {
        canvas,
        foot,
        lights,
    })
}

/// A flight on its card in the shop: down a ledge from one side of the card
/// to the other.
pub fn card(style: Style, season: Season) -> Canvas {
    let levels = ["11111", "11111", "00000", "00000"];
    let map = TileMap::parse(&["....."; 4], &levels).expect("a map");
    let ground = kit::bake_ground(&map, season, 42);
    let (x0, y0) = ((ground.w - CARD.0 + 1) / 2, 2 * TILE - 17);
    let mut c = ground.crop(x0, y0, CARD.0, CARD.1);
    let [under, _] = parts(style, 0, DONE, season);
    c.draw_a(
        &under.canvas,
        2 * TILE - AT.0 - x0,
        2 * TILE - AT.1 - y0,
        1.0,
    );
    c
}

impl Style {
    pub fn of(item: Item) -> Option<Style> {
        Some(match item {
            Item::LogSteps => Log,
            Item::PlankStairs => Plank,
            Item::StoneStairs => Stone,
            Item::BrickStairs => Brick,
            Item::GardenStairs => Garden,
            _ => return None,
        })
    }
}

/// A flight in one picture.
pub fn whole(style: Style, turn: u8, stage: u8, season: Season) -> DecorArt {
    let [under, over] = parts(style, turn, stage, season);
    let mut canvas = under.canvas;
    canvas.draw_a(&over.canvas, 0, 0, 1.0);
    DecorArt { canvas, ..over }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::kit::SEASONS;

    fn inked(c: &Canvas) -> usize {
        let all = (0..c.h).flat_map(|y| (0..c.w).map(move |x| (x, y)));
        all.filter(|&(x, y)| c.get(x, y).is_some_and(|p| p[3] == 255))
            .count()
    }

    /// More and more of it is as it will be one day, and nothing moves.
    #[test]
    fn every_flight_grows_from_its_foot_until_it_is_whole() {
        for style in STYLES {
            for turn in 0..4 {
                let of = |stage| parts(style, turn, stage, Season::Summer);
                let whole = of(DONE);
                let alike = |stage| {
                    let [a, b] = of(stage);
                    assert_eq!((a.foot, a.canvas.w), (whole[0].foot, whole[0].canvas.w));
                    assert!(stage == DONE || inked(&b.canvas) == 0);
                    let (a, w) = (&a.canvas, &whole[0].canvas);
                    let all = (0..a.h).flat_map(|y| (0..a.w).map(move |x| (x, y)));
                    let there = all.filter(|&(x, y)| a.get(x, y).is_some_and(|p| p[3] == 255));
                    there.filter(|&(x, y)| a.get(x, y) == w.get(x, y)).count()
                };
                let n: Vec<usize> = (0..=DONE).map(alike).collect();
                assert!(n.windows(2).all(|p| p[0] < p[1]), "{style:?} {turn}: {n:?}");
            }
        }
    }

    /// Whoever comes to a side flight walks straight on to its top step: it
    /// lies level with the ground up there, with nothing across the way. From
    /// there every step is lower.
    #[test]
    fn a_side_flight_begins_level_with_the_ledge_and_only_goes_down() {
        assert_eq!(lift(-(TILE as f32)), 0.0);
        let long = SIDE * RUN - CUT;
        assert!(lift(0.0).abs() <= 3.0, "{} above the ground", lift(0.0));
        let out: Vec<f32> = (0..long).map(|k| lift(k as f32)).collect();
        assert!(out.windows(2).all(|p| p[0] >= p[1]), "{out:?}");
        assert!(
            out[0] - out[out.len() - 1] >= 6.0,
            "hardly a climb: {out:?}"
        );
        assert_eq!(lift((long + TILE) as f32), 0.0);
        let dark = |c: &Canvas, x: i32, y: i32| {
            let p = c.get(x, y).filter(|p| p[3] > 0);
            p.is_some_and(|p| p[..3].iter().all(|&v| v < 90))
        };
        for style in STYLES {
            for (turn, lip) in [(1, SIZE.0 - 1 - AT.0 + CUT + 1), (3, AT.0 - CUT - 1)] {
                let [under, _] = parts(style, turn, DONE, Season::Summer);
                // Where their feet are when they come up to it.
                for y in AT.1 + 6..AT.1 + 12 {
                    assert!(
                        !dark(&under.canvas, lip, y),
                        "{style:?} {turn}: shut at {y}"
                    );
                }
            }
        }
    }

    /// Under a side flight, something stands on the ground by the ledge, in
    /// the middle, and at its foot, all the way up to the steps.
    #[test]
    fn a_side_flight_stands_on_the_ground_and_does_not_float() {
        let ground = AT.1 + BASE;
        for season in SEASONS {
            for style in STYLES {
                let c = &parts(style, 3, DONE, season)[0].canvas;
                let solid = |x: i32, y: i32| c.get(x, y).is_some_and(|p| p[3] == 255);
                for third in 0..3 {
                    let from = AT.0 + third * 6;
                    let held = (from..from + 6)
                        .filter(|&x| (ground - HIGH..=ground).all(|y| solid(x, y)))
                        .count();
                    assert!(held >= 2, "{style:?} {season:?}: {third} hangs in the air");
                }
            }
        }
    }

    #[test]
    fn no_two_flights_look_alike_whichever_way_they_go() {
        for season in SEASONS {
            let mut seen: Vec<Canvas> = Vec::new();
            for style in STYLES {
                for turn in 0..4 {
                    let c = whole(style, turn, DONE, season).canvas;
                    assert!(inked(&c) > 150, "{style:?} {turn}");
                    assert!(!seen.contains(&c), "{style:?} {turn} {season:?}");
                    seen.push(c);
                }
            }
        }
    }

    #[test]
    fn only_brick_stairs_have_lanterns_and_only_once_they_are_done() {
        for style in STYLES {
            for turn in 0..4 {
                let lit = |stage| parts(style, turn, stage, Season::Summer)[1].lights.len();
                assert_eq!(lit(DONE) > 0, style == Brick, "{style:?}");
                assert!((0..DONE).all(|s| lit(s) == 0));
            }
        }
    }
}
