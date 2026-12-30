//! The five bridges: what people walk on, and what stands before them, for
//! any number of tiles of water, from west to east or from north to south.

use terrarium_core::time::Season;

use super::buildings::WOOD;
use super::canvas::{Canvas, Rgb, hex};
use super::decor::{DONE, DecorArt, ICE, Item, SNOW, edge, snow};
use super::kit::{O, TILE};

type Tile = (i32, i32);

/// The bridges the shop sells, from cheap to dear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Log,
    Rope,
    Stone,
    Brick,
    Covered,
}

use Style::*;

pub const STYLES: [Style; 5] = [Log, Rope, Stone, Brick, Covered];

const BARK: [Rgb; 4] = [hex(0xd9a56c), hex(0xb67e4c), hex(0x8f5e3b), hex(0x6b4636)];
const PLANKS: [Rgb; 4] = [hex(0xe8c088), hex(0xd3a469), hex(0xb18050), hex(0x7f5640)];
const ROPES: [Rgb; 2] = [hex(0xf0dcae), hex(0xc0a070)];
const SLAB: [Rgb; 4] = [hex(0xe4ddd2), hex(0xc6bdb4), hex(0xa1979a), hex(0x7a7180)];
const WORN: [Rgb; 4] = [hex(0xf0dfc0), hex(0xdcc8a6), hex(0xb9a288), hex(0x94806f)];
const REDS: [Rgb; 4] = [hex(0xe29a78), hex(0xc87558), hex(0xa25648), hex(0x7a3f3f)];
const PALE: [Rgb; 3] = [hex(0xfff6e4), hex(0xe9dcc6), hex(0xc4b3a4)];
const SHINGLE: [Rgb; 4] = [hex(0xf08a72), hex(0xd9604f), hex(0xb34545), hex(0x86343f)];
const MOSS: [Rgb; 2] = [hex(0x9ccf6a), hex(0x5fa653)];
pub const UNDER: Rgb = hex(0x2f4a68);

fn speck(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^ (h >> 15)
}

/// How far a deck reaches onto either bank, and where its back edge is on
/// its picture.
pub const LAND: i32 = 12;
pub const BACK: i32 = 40;
pub const DEEP: i32 = 22;

pub struct Span {
    /// What people walk on and what is behind them; what is before them.
    pub under: Canvas,
    pub over: Canvas,
    /// How much higher (or lower) people stand along it.
    pub lift: Vec<i32>,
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

/// How much higher (or lower) than the banks a bridge that runs from west to
/// east over `n` tiles is, `x` texels from the west end of its picture.
pub fn lift(style: Style, n: i32, x: i32) -> i32 {
    let high = match style {
        Log => 0.0,
        Rope => -4.0,
        Stone => 7.0,
        Brick => 8.0,
        Covered => 3.0,
    };
    let w = n * TILE + 2 * LAND;
    let t = (x - 5).clamp(0, w - 10) as f32 / (w - 10) as f32;
    (high * (t * std::f32::consts::PI).sin()).round() as i32
}

/// A bridge that runs from west to east over `n` tiles of water.
pub fn across(style: Style, n: i32) -> Span {
    let w = n * TILE + 2 * LAND;
    let (mut c, mut f) = (Canvas::new(w, 80), Canvas::new(w, 80));
    let lift: Vec<i32> = (0..w).map(|x| lift(style, n, x)).collect();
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
pub fn along(style: Style, n: i32) -> (Canvas, Canvas) {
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

impl Style {
    pub fn of(item: Item) -> Option<Style> {
        Some(match item {
            Item::LogBridge => Log,
            Item::RopeBridge => Rope,
            Item::StoneBridge => Stone,
            Item::BrickBridge => Brick,
            Item::CoveredBridge => Covered,
            _ => return None,
        })
    }
}

/// Where the lanterns of a bridge hang in its picture, and how far they shine.
const SHINE: i32 = 30;
/// The first row of the deck of a bridge from north to south.
const TOP: i32 = 26;

/// Snow lying up to `deep` on whatever is highest in each column.
fn cap(c: &mut Canvas, deep: i32) {
    let solid = |c: &Canvas, x, y| c.get(x, y).is_some_and(|p| p[3] == 255);
    for x in 0..c.w {
        let Some(top) = (0..c.h).find(|&y| solid(c, x, y)) else {
            continue;
        };
        // It lies uneven, and thinner here and there.
        let thin = [0, 0, 1, 1, 0, 2, 1][(x / 2 % 7) as usize] * deep / 5;
        for y in 1..=deep - thin {
            let there = solid(c, x, top + y) && c.rgb(x, top + y) != O;
            if there {
                let low = y == deep - thin && deep > 2;
                c.put(x, top + y, if low { ICE } else { SNOW });
            }
        }
    }
}

/// The two pictures of a bridge over `n` tiles of water: what people walk on
/// with what is behind them, and what is before them. `turn` 0 runs from west
/// to east, 1 from north to south; `stage` is below `DONE` while it is built.
pub fn parts(style: Style, turn: u8, n: i32, stage: u8, season: Season) -> [DecorArt; 2] {
    let ns = turn % 2 == 1;
    let (under, over, foot) = if ns {
        let (under, over) = along(style, n);
        (under, over, (19, n * TILE + LAND + TOP - 1))
    } else {
        let Span { under, over, .. } = across(style, n);
        let foot = (under.w / 2, BACK + 2 * TILE - 6);
        (under, over, foot)
    };
    let long = n * TILE + 2 * LAND;
    let (mut under, mut over) = (under, over);
    if stage < DONE {
        // Built from both banks towards the middle.
        let share = [0, 26, 42][usize::from(stage)];
        let reach = long * share / 100;
        let there = |x: i32, y: i32, rise: i32| {
            let k = if ns { y - TOP + rise } else { x };
            k < reach || k >= long - reach
        };
        let rise = if ns { 10 } else { 0 };
        let mut site = scaffold(ns, n, under.w, under.h, stage);
        for y in 0..under.h {
            for x in 0..under.w {
                if let Some(p) = under.get(x, y).filter(|p| p[3] > 0)
                    && there(x, y, 0)
                {
                    site.set(x, y, p);
                }
                if stage < 2 || !there(x, y, rise) {
                    over.set(x, y, [0; 4]);
                }
            }
        }
        under = site;
    }
    // Its shadow on the water, where nothing else is.
    if stage > 0 {
        for k in LAND..long - LAND {
            for d in 0..11 {
                let (x, y) = if ns {
                    if d > 5 {
                        continue;
                    }
                    (32 + d, TOP + k)
                } else {
                    (k, BACK + DEEP + d)
                };
                if under.get(x, y).is_some_and(|p| p[3] == 0) {
                    under.blend(x, y, UNDER, 0.35);
                }
            }
        }
    }
    if season == Season::Winter {
        let roof = style == Covered && stage == DONE;
        cap(&mut under, 2);
        cap(&mut over, if roof { 6 } else { 2 });
        snow(&mut over);
    }
    let mut lights = Vec::new();
    if style == Brick && stage == DONE {
        lights = if ns {
            let all = [0, long - 4].map(|y| [7, 30].map(|x| (x, TOP + y - 15, SHINE)));
            all.concat()
        } else {
            let all = [BACK - 16, BACK + DEEP - 16].map(|y| [4, long - 5].map(|x| (x, y, SHINE)));
            all.concat()
        };
    }
    [(under, Vec::new()), (over, lights)].map(|(canvas, lights)| DecorArt {
        canvas,
        foot,
        lights,
    })
}

/// What there is of a bridge before its deck: the marked-out ends, then the
/// piles in the water with a beam over them.
fn scaffold(ns: bool, n: i32, w: i32, h: i32, stage: u8) -> Canvas {
    const ROPE: Rgb = hex(0xe8d6b4);
    let mut c = Canvas::new(w, h);
    let long = n * TILE + 2 * LAND;
    // `k` along the bridge, `v` across it.
    let at = |k: i32, v: i32| if ns { (6 + v, TOP + k) } else { (k, BACK + v) };
    let wide = if ns { 25 } else { DEEP - 1 };
    let stake = |c: &mut Canvas, (x, y): Tile, tall: i32| {
        c.rect(x - 1, y - tall, 3, tall + 1, WOOD[1]);
        c.rect(x - 1, y - tall, 1, tall + 1, WOOD[0]);
        c.rect(x + 1, y - tall, 1, tall + 1, WOOD[2]);
    };
    if stage > 0 {
        for v in [3, wide - 3] {
            for k in LAND..long - LAND {
                let (x, y) = at(k, v);
                c.put(x, y, WOOD[usize::from(!ns || v > 9)]);
                let (x, y) = if ns { (x + 1, y) } else { (x, y + 1) };
                c.put(x, y, WOOD[2]);
            }
            for k in (0..=n).map(|i| LAND + i * (long - 2 * LAND) / n) {
                let (x, y) = at(k.clamp(LAND + 2, long - LAND - 3), v);
                stake(&mut c, (x, y + 5), 9);
            }
        }
    }
    for k in [3, long - 4] {
        let ((x0, y0), (x1, y1)) = (at(k, 1), at(k, wide - 1));
        let m = (x1 - x0).max(y1 - y0);
        for i in 0..=m {
            let sag = i32::from((i * 2 - m).abs() < m / 2);
            c.put(
                x0 + (x1 - x0) * i / m,
                y0 + (y1 - y0) * i / m - 5 + sag,
                ROPE,
            );
        }
        stake(&mut c, (x0, y0), 7);
        stake(&mut c, (x1, y1), 7);
    }
    if stage == 0 {
        // What it will take, on the near bank: planks and a few stones.
        let (x, y) = if ns { (12, TOP + 5) } else { (4, BACK + 11) };
        for (d, up) in [(0, 0), (1, 2)] {
            c.rect(x - 2 + d, y - up, 11 - 2 * d, 2, WOOD[0]);
            c.rect(x - 2 + d, y - up + 1, 11 - 2 * d, 1, WOOD[1]);
        }
    }
    edge(&mut c);
    c
}

/// A bridge in one picture.
pub fn whole(style: Style, turn: u8, n: i32, stage: u8, season: Season) -> DecorArt {
    let [under, over] = parts(style, turn, n, stage, season);
    let mut canvas = under.canvas;
    canvas.draw_a(&over.canvas, 0, 0, 1.0);
    DecorArt { canvas, ..over }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inked(c: &Canvas) -> usize {
        let all = (0..c.h).flat_map(|y| (0..c.w).map(move |x| (x, y)));
        all.filter(|&(x, y)| c.get(x, y).is_some_and(|p| p[3] == 255))
            .count()
    }

    #[test]
    fn every_bridge_grows_from_both_banks_until_it_is_whole() {
        for style in STYLES {
            for turn in 0..2 {
                for n in 1..=5 {
                    let of = |stage| whole(style, turn, n, stage, Season::Summer);
                    let all: Vec<_> = (0..=DONE).map(of).collect();
                    let ink: Vec<_> = all.iter().map(|a| inked(&a.canvas)).collect();
                    assert!(
                        ink.windows(2).all(|p| p[0] < p[1]),
                        "{style:?} {turn} {n}: {ink:?}"
                    );
                    // Nothing moves while it grows.
                    assert!(all.iter().all(|a| a.foot == all[0].foot));
                    let size = |a: &DecorArt| (a.canvas.w, a.canvas.h);
                    assert!(all.iter().all(|a| size(a) == size(&all[0])));
                }
            }
        }
    }

    #[test]
    fn the_deck_covers_the_water_from_bank_to_bank() {
        for style in STYLES {
            for n in 1..=5 {
                let [under, _] = parts(style, 0, n, DONE, Season::Summer);
                for k in 0..n * TILE {
                    // The boards of a rope bridge have gaps.
                    let near = (k - 1..=k + 1).any(|x| {
                        let y = BACK + DEEP / 2 - lift(style, n, LAND + k);
                        under.canvas.get(LAND + x, y).is_some_and(|p| p[3] == 255)
                    });
                    assert!(near, "{style:?} {n} at {k}");
                }
                // The middle of its south edge is where its tiles end.
                let foot = under.foot;
                assert_eq!(foot.0 * 2, n * TILE + 2 * LAND);
                assert_eq!(foot.1 + 1 - 2 * TILE, BACK - 5);
            }
        }
    }

    #[test]
    fn only_brick_bridges_have_lanterns_and_only_once_they_are_done() {
        for style in STYLES {
            for turn in 0..2 {
                let lit = |stage| whole(style, turn, 3, stage, Season::Summer).lights.len();
                assert_eq!(lit(DONE), if style == Brick { 4 } else { 0 });
                assert_eq!(lit(2), 0);
            }
        }
        // Each hangs where the picture is bright.
        for turn in 0..2 {
            let a = whole(Brick, turn, 3, DONE, Season::Summer);
            for (x, y, _) in a.lights {
                let c = a.canvas.rgb(x, y);
                assert!(c[0] > 240 && c[1] > 190, "{turn}: {c:?} at {x},{y}");
            }
        }
    }
}
