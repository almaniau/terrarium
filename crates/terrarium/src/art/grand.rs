//! The two tallest homes: two floors with a porch, and a manor with a turret,
//! a balcony, and a bay window; in several walls, roofs, and doors.

use terrarium_core::time::Season;

use super::buildings::{
    self, BRASS, GLASS, GLINT, SNOW, STONE, WOOD, flower_box, outline, snow_on, window,
};
use super::canvas::{Canvas, Rgb, hex};
use super::homes::{DOORS, HEARTH, Home, HomeArt, ROOFS, Warmth, cold, leak, logs};
use super::kit::O;

/// What is chosen for the tallest homes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Grand {
    /// 0 is none of them, 1 two floors, 2 a manor.
    pub step: u8,
    /// One of [`WALLS`].
    pub walls: u8,
    /// Shingles, thatch, or a bell roof.
    pub crown: u8,
    /// Square, round, or double.
    pub arch: u8,
}

pub const WALLS: [&str; 7] = ["Plaster", "Timber", "Brick", "Stone", "Sage", "Rose", "Sky"];
pub const CROWNS: [&str; 3] = ["Shingles", "Thatch", "Bell roof"];
pub const ARCHES: [&str; 3] = ["Square door", "Round door", "Double door"];

/// Lit, plain, and joint or shade of each wall.
const SKINS: [[Rgb; 3]; 7] = [
    [hex(0xf9ebca), hex(0xf2deb6), hex(0xe0c79c)],
    [hex(0xfbf0d8), hex(0xf5e6c6), hex(0xe4d0a8)],
    [hex(0xe0aa86), hex(0xd49a78), hex(0xb67c62)],
    [hex(0xd2cac0), hex(0xbfb5aa), hex(0x9c9188)],
    [hex(0xd0dfb8), hex(0xbfd2a6), hex(0xa2b98c)],
    [hex(0xf6d0c8), hex(0xecbcb4), hex(0xd29c98)],
    [hex(0xcce0ea), hex(0xb6d0de), hex(0x98b6c8)],
];
const BEAM: [Rgb; 2] = [hex(0x9a6844), hex(0x76492f)];
const TRIM: [Rgb; 2] = [hex(0xfaf2e0), hex(0xdccbb0)];

type Area = (i32, i32, i32, i32);

fn dark(c: Rgb) -> Rgb {
    c.map(|v| (f32::from(v) * 0.84) as u8)
}

/// A wall, its right edge in the shade.
fn wall(c: &mut Canvas, (x0, y0, w, h): Area, walls: u8) {
    let [lit, plain, joint] = SKINS[usize::from(walls) % SKINS.len()];
    let odd = |a: i32, b: i32| (a * 7 + b * 13 + a * b * 5).rem_euclid(11) < 3;
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            let (u, v) = (x - x0, y - y0);
            let col = match walls {
                2 => {
                    let row = v / 3;
                    let along = u + row % 2 * 2;
                    if v % 3 == 2 || along % 5 == 4 {
                        joint
                    } else if odd(along / 5, row) {
                        lit
                    } else {
                        plain
                    }
                }
                3 => {
                    let row = v / 4;
                    let long = [6, 5, 7][(row % 3) as usize];
                    let along = u + row * 3;
                    if v % 4 == 3 || along % long == long - 1 {
                        joint
                    } else if odd(along / long, row) || v % 4 == 0 {
                        lit
                    } else {
                        plain
                    }
                }
                1 => plain,
                0 if v % 4 == 3 => joint,
                4.. if v % 3 == 2 => joint,
                4.. if v % 3 == 0 => lit,
                _ => plain,
            };
            c.put(x, y, if u == w - 1 { dark(col) } else { col });
        }
    }
    if walls == 1 {
        for x in [x0, x0 + w - 2] {
            c.rect(x, y0, 2, h, BEAM[0]);
        }
        c.rect(x0, y0, w, 1, BEAM[1]);
    }
}

/// Beams across a timber wall: posts at `at` from the left, and a brace from
/// each to the next.
fn beams(c: &mut Canvas, (x0, y0, _, h): Area, at: &[i32], brace: &[(i32, i32)]) {
    for &(a, b) in brace {
        let step = (b - a).signum();
        for i in 0..(b - a).abs() {
            let y = y0 + h - 1 - i * h / (b - a).abs();
            c.rect(x0 + a + i * step, y - 1, 1, 2, BEAM[0]);
        }
    }
    for x in at {
        c.rect(x0 + x, y0, 2, h, BEAM[0]);
        c.rect(x0 + x + 1, y0, 1, h, BEAM[1]);
    }
}

/// A roof from the ridge on row `top` to the eave on row `bot`.
fn crown(
    c: &mut Canvas,
    (top, bot): (i32, i32),
    (x0, x1): (i32, i32),
    ridge: i32,
    ramp: &[Rgb; 5],
    shape: u8,
) {
    if shape == 0 {
        buildings::gable(c, top, bot, x0, x1, ridge, ramp);
        return;
    }
    let mid = (x0 + x1) as f32 / 2.0;
    let (full, least) = ((x1 - x0) as f32 / 2.0, ridge as f32 / 2.0);
    for y in top..=bot {
        let k = (y - top) as f32 / (bot - top).max(1) as f32;
        let out = match shape {
            // Thatch is fat, a bell runs out at the foot.
            1 => 1.0 - (1.0 - k).powf(1.9),
            _ => 0.55 * k + 0.45 * k.powi(4),
        };
        let half = least + (full - least) * out;
        let (a, b) = ((mid - half).round() as i32, (mid + half).round() as i32 - 1);
        for x in a..=b {
            let u = (x - a) as f32 / (b - a).max(1) as f32;
            let right = u > 0.66;
            let col = if shape == 1 {
                let straw = (x * 5 + y / 4 * 3).rem_euclid(7);
                match (straw, right) {
                    (0, false) => ramp[0],
                    (3, _) if y % 4 != 0 => ramp[if right { 3 } else { 2 }],
                    (_, false) => ramp[1],
                    (_, true) => ramp[2],
                }
            } else {
                // Round tiles, like scales.
                let row = (y - top) / 3;
                let (u, v) = ((x + row % 2 * 2).rem_euclid(4), (y - top) % 3);
                let base = if right { 2 } else { 1 };
                match (u, v) {
                    (0, _) | (1 | 3, 2) => ramp[base + 1],
                    (2, 0) if !right => ramp[0],
                    _ => ramp[base],
                }
            };
            let edge = y == bot || shape == 1 && y > bot - 3 && (x + y) % 2 == 0;
            let col = if y == top && u < 0.7 { ramp[0] } else { col };
            c.put(x, y, if edge { ramp[4] } else { col });
        }
    }
    if shape == 1 {
        // The ridge is sewn down.
        for x in (mid - least) as i32..(mid + least) as i32 {
            c.put(x, top + 2, ramp[if x % 3 == 0 { 4 } else { 3 }]);
        }
    }
}

/// A roof on a canvas of its own, with its outline and its snow.
fn roof(
    c: &mut Canvas,
    rows: (i32, i32),
    cols: (i32, i32),
    ridge: i32,
    (ramp, shape): (&[Rgb; 5], u8),
    winter: bool,
) {
    let mut d = Canvas::new(c.w, c.h);
    crown(&mut d, rows, cols, ridge, ramp, shape);
    outline(&mut d);
    if winter {
        snow_on(&mut d, ramp, rows.0 + (rows.1 - rows.0) / 3, rows.1);
    }
    c.draw(&d, 0, 0);
}

fn chimney(c: &mut Canvas, (x, y, w, h): Area, pots: i32, h_on: bool, winter: bool) {
    let mut d = Canvas::new(c.w, c.h);
    d.rect(x, y, w, h, STONE[1]);
    for i in 0..h {
        for j in 0..w {
            if (j + i / 3 * 2) % 4 == 0 || i % 3 == 2 {
                d.put(x + j, y + i, STONE[2]);
            }
        }
    }
    d.rect(x, y, 1, h, STONE[0]);
    d.rect(x - 1, y, w + 2, 2, STONE[2]);
    d.rect(x - 1, y, w + 2, 1, STONE[0]);
    for i in 0..pots {
        d.rect(x + 1 + i * 4, y - 2, 2, 2, hex(0xc47a54));
    }
    outline(&mut d);
    if winter {
        d.rect(x - 1, y - 1, w + 2, 1, SNOW);
    }
    if h_on {
        d.rect(x + 1, y + 2, w - 2, 1, hex(0xe0a070));
    }
    d.draw(c, 0, 0);
    *c = d;
}

/// A door whose sill is on row `foot`, its middle at `mid`.
fn door(c: &mut Canvas, mid: i32, foot: i32, paint: [Rgb; 2], arch: u8) {
    let (w, h) = if arch == 2 { (10, 12) } else { (6, 12) };
    let (x, y) = (mid - w / 2, foot - h);
    c.rect(x - 2, y - 2, w + 4, h + 2, O);
    c.rect(x - 1, y - 1, w + 2, h + 1, TRIM[1]);
    c.rect(x - 1, y - 1, w + 2, 1, TRIM[0]);
    c.rect(x, y, w, h, paint[0]);
    c.rect(x + w - 1, y, 1, h, paint[1]);
    c.rect(x, foot - 1, w, 1, paint[1]);
    match arch {
        1 => {
            // Round at the top, with a small pane in it.
            for (cx, far) in [(x - 2, 1), (x + w + 1, -1)] {
                let beside = c.rgb(cx - far, y - 2);
                c.put(cx, y - 2, beside);
                c.put(cx + far, y - 2, O);
                c.put(cx + far, y - 1, O);
                c.put(cx + 2 * far, y - 1, TRIM[0]);
                c.put(cx + 2 * far, y, TRIM[1]);
            }
            c.rect(mid - 1, y + 2, 2, 2, GLASS);
            c.put(mid - 1, y + 2, GLINT);
        }
        2 => {
            c.rect(mid, y, 1, h, O);
            for px in [x + 1, mid + 1] {
                c.rect(px, y + 2, 3, 3, GLASS);
                c.put(px, y + 2, GLINT);
            }
            c.put(mid - 1, y + 7, BRASS);
            c.put(mid + 1, y + 7, BRASS);
            return;
        }
        _ => {
            c.rect(x + 1, y + 1, w - 3, 1, paint[1]);
            c.rect(x + 1, y + 6, w - 3, 1, paint[1]);
        }
    }
    c.put(x + w - 2, y + 6, BRASS);
}

/// Shutters beside a window at (x, y), 5 wide.
fn shutters(c: &mut Canvas, x: i32, y: i32, paint: [Rgb; 2]) {
    for sx in [x - 4, x + 6] {
        c.rect(sx, y - 1, 3, 7, O);
        c.rect(sx + i32::from(sx < x), y, 2, 5, paint[0]);
        c.rect(sx + i32::from(sx < x), y + 2, 2, 1, paint[1]);
    }
}

fn base(c: &mut Canvas, x0: i32, foot: i32, wide: i32) {
    c.rect(x0, foot - 3, wide, 3, STONE[1]);
    c.rect(x0, foot - 3, wide, 1, STONE[0]);
    for x in (x0 + 3..x0 + wide - 2).step_by(5) {
        c.put(x, foot - 2, STONE[3]);
    }
}

fn warm(c: &mut Canvas) {
    for y in 0..c.h {
        for x in 0..c.w {
            match c.rgb(x, y) {
                p if p == GLASS => c.put(x, y, HEARTH[0]),
                p if p == GLINT => c.put(x, y, HEARTH[1]),
                _ => {}
            }
        }
    }
}

pub fn bake(h: Home, season: Season) -> HomeArt {
    let mut a = if h.grand.step == 1 {
        two_floors(h, season)
    } else {
        manor(h, season)
    };
    match h.warmth {
        Warmth::Hearth => warm(&mut a.canvas),
        Warmth::Cold => cold(
            &mut a.canvas,
            X0,
            WIDE,
            if h.grand.step == 1 { 30 } else { 33 },
        ),
        Warmth::Plain => {}
    }
    a
}

/// A picture of its own for each kind of wall, 12 by 12 like a pot of paint.
pub fn wall_card(walls: u8) -> Canvas {
    let mut c = Canvas::new(12, 12);
    c.rect(0, 0, 12, 12, O);
    wall(&mut c, (1, 1, 10, 10), walls);
    c
}

pub fn crown_card(shape: u8) -> Canvas {
    let mut c = Canvas::new(12, 12);
    crown(&mut c, (2, 9), (1, 11), 4, &ROOFS[0], shape);
    outline(&mut c);
    c
}

pub fn arch_card(arch: u8) -> Canvas {
    let mut c = Canvas::new(16, 16);
    c.rect(0, 0, 16, 16, SKINS[0][1]);
    door(&mut c, 8, 15, DOORS[0], arch);
    let mut card = Canvas::new(12, 12);
    card.draw_region(&c, 2, 2, 12, 12, 0, 0);
    card
}

/// Poles and planks to stand on, around a home whose foot is `foot`: people
/// go on living in it, so every window and the door stay free.
pub fn scaffold(c: &mut Canvas, (mid, foot): (i32, i32)) {
    let mut s = Canvas::new(c.w, c.h);
    for y in [foot - 19, foot - 36] {
        s.rect(mid - 15, y, 30, 2, WOOD[0]);
        s.rect(mid - 15, y + 1, 30, 1, WOOD[1]);
    }
    for x in [mid - 15, mid + 13] {
        s.rect(x, 3, 2, foot - 3, WOOD[1]);
        s.rect(x + 1, 3, 1, foot - 3, WOOD[2]);
    }
    outline(&mut s);
    c.draw(&s, 0, 0);
}

/// Both stand on two tiles, like every home: their walls are as wide as
/// those, and only an eave reaches over.
const X0: i32 = 8;
const WIDE: i32 = 28;
const MID: i32 = X0 + WIDE / 2;

fn two_floors(h: Home, season: Season) -> HomeArt {
    let ramp = &ROOFS[h.roof % ROOFS.len()];
    let paint = DOORS[h.door % DOORS.len()];
    let g = h.grand;
    let (winter, hearth) = (season == Season::Winter, h.warmth == Warmth::Hearth);
    let (x0, wide, mid, foot) = (X0, WIDE, MID, 62);
    let (eave, floor) = (29, 44);
    let mut c = Canvas::new(2 * MID + 2, foot + 2);
    let upper = (x0, eave, wide, floor - eave);
    wall(&mut c, upper, g.walls);
    wall(&mut c, (x0, floor, wide, foot - floor), g.walls);
    if g.walls == 1 {
        beams(&mut c, upper, &[13], &[(2, 12), (25, 15)]);
    }
    base(&mut c, x0, foot, wide);
    outline(&mut c);
    let mut lights = Vec::new();
    for x in [x0 + 4, x0 + 19] {
        window(&mut c, x, 35, 5, 5);
        if g.walls != 1 {
            shutters(&mut c, x, 35, paint);
        }
        lights.push((x + 2, 37, 14));
    }
    for x in [x0 + 2, x0 + 21] {
        window(&mut c, x, foot - 12, 5, 6);
        flower_box(&mut c, x, foot - 5, 5, season);
        lights.push((x + 2, foot - 10, 15));
    }
    door(&mut c, mid, foot, paint, g.arch);
    // The porch runs along the whole front, on a post at each end.
    let mut p = Canvas::new(c.w, c.h);
    for x in [x0 - 1, x0 + wide - 1] {
        p.rect(x, floor + 2, 2, foot - floor - 2, TRIM[0]);
        p.rect(x + 1, floor + 2, 1, foot - floor - 2, TRIM[1]);
    }
    p.rect(mid - 6, foot - 1, 12, 1, WOOD[0]);
    outline(&mut p);
    c.draw(&p, 0, 0);
    let along = (x0 - 2, x0 + wide + 2);
    roof(&mut c, (floor - 3, floor + 1), along, 26, (ramp, 0), winter);
    if hearth {
        logs(&mut c, x0 + 18, foot - 3);
    }
    roof(&mut c, (8, eave + 1), along, 16, (ramp, g.crown), winter);
    if h.leaks {
        leak(&mut c, x0, foot, eave, ramp);
    }
    chimney(&mut c, (mid + 3, 4, 6, 14), 0, hearth, winter);
    HomeArt {
        canvas: c,
        foot: (mid, foot),
        chimney: (mid + 6, 2),
        lights,
    }
}

fn manor(h: Home, season: Season) -> HomeArt {
    let ramp = &ROOFS[h.roof % ROOFS.len()];
    let paint = DOORS[h.door % DOORS.len()];
    let g = h.grand;
    let (winter, hearth) = (season == Season::Winter, h.warmth == Warmth::Hearth);
    let (x0, foot) = (X0, 68);
    let (eave, floor) = (32, 50);
    let mut c = Canvas::new(2 * MID + 2, foot + 2);
    // The house, with its gable to the front, and a tower at its side.
    let (house, tower) = (17, 12);
    let mid = x0 + house / 2;
    wall(&mut c, (x0, eave, house, foot - eave), g.walls);
    base(&mut c, x0, foot, house);
    outline(&mut c);
    let mut lights = Vec::new();
    // A tall window opens on the balcony.
    window(&mut c, mid - 2, 36, 5, 7);
    if g.walls != 1 {
        shutters(&mut c, mid - 2, 37, paint);
    }
    lights.push((mid, 39, 15));
    door(&mut c, mid, foot, paint, g.arch);
    let mut b = Canvas::new(c.w, c.h);
    b.rect(x0 - 1, floor - 2, house + 1, 2, TRIM[1]);
    b.rect(x0 - 1, floor - 7, house + 1, 1, TRIM[0]);
    for x in (x0 - 1..x0 + house).step_by(3) {
        b.rect(x, floor - 7, 1, 6, TRIM[0]);
    }
    outline(&mut b);
    c.draw(&b, 0, 0);
    if !winter {
        for (i, x) in (x0..x0 + house - 1).step_by(4).enumerate() {
            c.rect(x, floor - 8, 2, 2, hex(0x5a9a52));
            c.put(x, floor - 8, [hex(0xf4a0b8), hex(0xf6c64a)][i % 2]);
        }
    }
    let gable = (x0 - 2, x0 + house + 2);
    roof(&mut c, (12, eave + 1), gable, 5, (ramp, g.crown), winter);
    if h.leaks {
        leak(&mut c, x0 + 1, foot, eave, ramp);
    }
    // The tower is round, so it is lit from the left.
    let t = (x0 + house - 1, 26, tower, foot - 26);
    let mut d = Canvas::new(c.w, c.h);
    wall(&mut d, t, g.walls);
    for y in t.1..foot {
        for x in t.0 + 8..t.0 + t.2 {
            d.put(x, y, dark(d.rgb(x, y)));
        }
    }
    base(&mut d, t.0, foot, t.2);
    outline(&mut d);
    c.draw(&d, 0, 0);
    let middle = t.0 + t.2 / 2;
    window(&mut c, middle - 2, 33, 5, 6);
    lights.push((middle, 35, 15));
    // Its foot is a bay window, under a small roof.
    window(&mut c, middle - 4, foot - 13, 8, 7);
    c.rect(middle, foot - 13, 1, 7, O);
    lights.push((middle - 2, foot - 10, 13));
    lights.push((middle + 2, foot - 10, 13));
    flower_box(&mut c, middle - 4, foot - 5, 8, season);
    let bay = (t.0 - 1, t.0 + t.2 + 1);
    roof(&mut c, (foot - 19, foot - 15), bay, 9, (ramp, 0), winter);
    let cap = (ramp, if g.crown == 1 { 1 } else { 2 });
    roof(&mut c, (8, 27), (t.0 - 2, t.0 + t.2 + 1), 2, cap, winter);
    // A weather vane.
    c.rect(middle - 1, 2, 1, 6, O);
    c.rect(middle - 4, 4, 7, 1, BRASS);
    c.rect(middle - 4, 3, 1, 3, BRASS);
    c.rect(middle + 1, 3, 1, 3, BRASS);
    chimney(&mut c, (x0, 9, 7, 16), 2, hearth, winter);
    HomeArt {
        canvas: c,
        foot: (MID, foot),
        chimney: (x0 + 3, 6),
        lights,
    }
}
