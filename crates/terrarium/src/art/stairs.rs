//! The five flights of stairs, a tile wide, for a ledge that faces any of the
//! four ways. They begin at its lip and come out onto the ground below.

use terrarium_core::time::Season;

use super::buildings::WOOD;
use super::canvas::{Canvas, Rgb, hex};
use super::decor::{DecorArt, ICE, SNOW, edge, snow};
use super::kit::{O, TILE};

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
/// Seen from the side, how high the top step is, and how far each one drops.
const HIGH: i32 = 11;
const DROP: i32 = 3;
/// From the side there are fewer steps, each a little longer.
const SIDE: i32 = 4;
const RUN: i32 = 5;
/// Seen from the side, the foot of the near wall and how deep the steps are.
const BASE: i32 = TILE + 2;
const DEEP: i32 = 12;

/// How far above the ground somebody is, `k` out from the lip, on a flight
/// that goes east or west.
pub fn lift(k: i32) -> i32 {
    let step = (k + CUT).div_euclid(RUN);
    if (0..SIDE).contains(&step) {
        HIGH - DROP * step - 2
    } else {
        0
    }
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
                // Lit along the back, and dark where the next one drops.
                let col = match k {
                    4 => r[3],
                    3 if style == Brick => PALE[1],
                    3 => r[g.max(1)],
                    _ => r[g],
                };
                let y = base - high - DEEP + v;
                c.put(x, y, col);
                let side = v.min(DEEP - 1 - v);
                if season == Season::Winter && k < 4 && side < 2 {
                    c.put(x, y, if side == 0 { SNOW } else { ICE });
                }
            }
            // The wall under it, in the shade of its edge.
            for d in 0..high {
                let y = base - high + d;
                let course = (y - base).div_euclid(3);
                let joint = (y - base).rem_euclid(3) == 0 || (x + course * 2) % 5 == 0;
                let col = match style {
                    // The end of a log, on trodden earth.
                    Log if d < 4 && k < 4 => match (k, d) {
                        (1 | 2, 1 | 2) => BARK[0],
                        _ => BARK[2],
                    },
                    Log => EARTH[3],
                    Plank if k == RUN - 1 => WOOD[2],
                    Plank => PLANKS[3],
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

/// The two pictures of a flight: what people tread on with what is behind
/// them, and what is before them.
pub fn parts(style: Style, down: Down, season: Season) -> [DecorArt; 2] {
    let mut under = Canvas::new(SIZE.0, SIZE.1);
    let mut over = Canvas::new(SIZE.0, SIZE.1);
    let along = matches!(down, Down::East | Down::West);
    if along {
        sideways(&mut under, style, season);
        sideways_side(&mut under, style, false, season);
        sideways_side(&mut over, style, true, season);
    } else {
        let away = down == Down::North;
        upright(&mut under, style, away, season);
        for left in [true, false] {
            upright_side(&mut under, style, away, left, season);
        }
    }
    edge(&mut under);
    edge(&mut over);
    if season == Season::Winter {
        snow(&mut under);
        snow(&mut over);
    }
    let foot = (AT.0 + TILE / 2, AT.1 + TILE - 1);
    let mut lights = Vec::new();
    if style == Brick {
        let (ax, ay) = AT;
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
    [(under, Vec::new()), (over, lights)].map(|(canvas, lights)| DecorArt {
        canvas,
        foot,
        lights,
    })
}
