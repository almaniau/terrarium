//! What a need of the town looks like: small pictures for the sign and the
//! buttons, a dry field, rain, and a ladder against a wall.

use terrarium_core::troubles::Need;

use super::canvas::{Canvas, Rgb, hex};
use super::kit::{O, TILE};
use super::ui_kit::{self, Icon};

/// What stands for a need, on the sign.
pub fn icon(n: Need) -> Canvas {
    let of = |i: Icon| {
        let (w, h) = ui_kit::icon_size(i);
        let mut c = Canvas::new(w, h);
        ui_kit::icon(&mut c, i, 0, 0);
        c
    };
    match n {
        Need::Cold => frost(),
        Need::Dry => wilted(),
        Need::Leak => leak(),
        Need::NoBed => of(Icon::Bed),
        Need::Low => of(Icon::Low),
    }
}

fn paint(rows: &[&str]) -> Canvas {
    let mut c = Canvas::new(rows[0].len() as i32, rows.len() as i32);
    for (y, row) in rows.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            let col = match ch {
                'o' => O,
                'i' => hex(0xd4f0fb),
                'I' => hex(0x8cc4e4),
                'r' => hex(0xe06a58),
                'R' => hex(0xb84a46),
                'd' => hex(0x3a2a33),
                'u' => hex(0x5fa8e0),
                'y' => hex(0xe0c070),
                'Y' => hex(0xb08c48),
                'b' => hex(0xa9764a),
                'B' => hex(0x7e5438),
                's' => hex(0xc4cdd8),
                'S' => hex(0x8e9aac),
                'w' => hex(0xfdf3dc),
                _ => continue,
            };
            c.put(x as i32, y as i32, col);
        }
    }
    c
}

/// A snowflake, for a home without a fire in winter.
pub fn frost() -> Canvas {
    paint(&[
        "......i......",
        "..i..iii..i..",
        "..ii..i..ii..",
        "....i.i.i....",
        ".i...iii...i.",
        "iiiiiiIiiiiii",
        ".i...iii...i.",
        "....i.i.i....",
        "..ii..i..ii..",
        "..i..iii..i..",
        "......i......",
    ])
}

/// A bent stalk.
pub fn wilted() -> Canvas {
    paint(&[
        "...ooooo....",
        "..oyyoyyoo..",
        ".oyyoYooyyo.",
        ".oyo.oYooyyo",
        "oyyo..oYooyo",
        "oyo...oYo.oo",
        "ooo...oYo...",
        ".....ooYoo..",
        "...oobbbbboo",
        "...oBBoBBBBo",
        "...ooooooooo",
    ])
}

/// A roof with a hole in it, and a drop.
pub fn leak() -> Canvas {
    paint(&[
        "......oo......",
        ".....orro.....",
        "....orrrro....",
        "...ordddrro...",
        "..orrddrrRro..",
        ".oRRRRRRRRRRo.",
        "oooooooooooooo",
        "..owwwuwwwwo..",
        "..owwwuwwwwo..",
        "..owwuuuwwwo..",
        "..owwuuuwwwo..",
        "..oooooooooo..",
    ])
}

/// A hammer, for mending.
pub fn hammer() -> Canvas {
    paint(&[
        "...ooooo...",
        "..ossssso..",
        ".osssSSSSo.",
        ".oSSSoSSSo.",
        "..ooobbooo.",
        "....obo....",
        "....obo....",
        "....obo....",
        "....oBo....",
        "....oBo....",
        "....ooo....",
    ])
}

/// Shoots on a tile of a field whose corner is at `(ox, oy)` of `c`: rows on
/// the ridges, or bent ones where the ground has dried and cracked. Only the
/// soil changes, so a field keeps its uneven edge.
pub fn shoots(c: &mut Canvas, (ox, oy): (i32, i32), dry: bool) {
    let soil = |c: &Canvas, x: i32, y: i32| c.get(x, y).is_some_and(|[r, g, ..]| r > g);
    let at: Vec<(i32, i32)> = (0..TILE * TILE)
        .map(|i| (i % TILE, i / TILE))
        .filter(|&(x, y)| soil(c, ox + x, oy + y))
        .collect();
    let on = |x: i32, y: i32| at.contains(&(x, y));
    if dry {
        for &(x, y) in &at {
            c.blend(ox + x, oy + y, hex(0xe2c492), 0.7);
        }
        for (x, y) in [
            (2, 2),
            (3, 3),
            (3, 4),
            (4, 5),
            (9, 9),
            (10, 10),
            (10, 11),
            (11, 12),
            (12, 12),
            (13, 1),
            (12, 2),
            (12, 3),
        ] {
            if on(x, y) {
                c.put(ox + x, oy + y, hex(0x96724e));
            }
        }
    }
    let [stem, head]: [Rgb; 2] = if dry {
        [hex(0x8a7038), hex(0xa88c48)]
    } else {
        [hex(0x4f8e45), hex(0x9ad06c)]
    };
    for i in 0..16 {
        let (x, y) = (i % 4 * 4 + 1 + i / 4 % 2, i / 4 * 4 + 1);
        let all = if dry {
            // Fallen over.
            [(x, y + 1, stem), (x + 1, y, stem), (x + 2, y + 1, head)]
        } else {
            [(x, y, head), (x + 1, y, stem), (x, y + 1, stem)]
        };
        if all.iter().all(|&(x, y, _)| on(x, y)) {
            all.iter()
                .for_each(|&(x, y, col)| c.put(ox + x, oy + y, col));
            if !dry && on(x, y - 1) {
                c.put(ox + x, oy + y - 1, head);
            }
        }
    }
}

/// A ladder, `h` texels high, to lean against a wall.
pub fn ladder(h: i32) -> Canvas {
    let mut c = Canvas::new(9, h);
    for x in [0, 6] {
        c.rect(x, 0, 3, h, O);
        c.rect(x + 1, 1, 1, h - 2, hex(0xc48a58));
    }
    for y in (3..h - 2).step_by(5) {
        c.rect(2, y, 5, 3, O);
        c.rect(2, y + 1, 5, 1, hex(0xa9764a));
    }
    c
}

/// A bit of rain on the world, in texels: a piece of a drop that falls, or of
/// the splash where it landed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bit {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub solid: f32,
    pub falls: bool,
}

/// Texels in a tile.
const PATCH: i32 = 16;
/// Every tile has one drop at a time: from one to the next (s), how long it
/// falls, and how long its splash shows.
const EACH: f64 = 1.5;
const FALLS: f64 = 0.42;
const LANDS: f64 = 0.42;
/// From how high up it falls, and how long a drop is (texels). It leans a
/// texel to the right for every four up.
pub const HIGH: i32 = 46;
const LONG: i32 = 5;
const LEAN: i32 = 4;
/// Drops are not there all at once as there are more of them.
const SOFTLY: f32 = 0.12;

/// `n` or less, always the same for the same patch.
fn roll(x: i32, y: i32, salt: u32, n: i32) -> i32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    h = (h ^ salt ^ (h >> 15)).wrapping_mul(0xc2b2_ae3d);
    h = (h ^ (h >> 13)).wrapping_mul(0x27d4_eb2f);
    ((h ^ (h >> 16)) >> 1) as i32 % n
}

/// The rain on one tile, `t` seconds in. `much` is the share of tiles it falls
/// on. It lands somewhere else each time, and makes a ring on water.
pub fn rain_on((tx, ty): (i32, i32), t: f64, much: f32, water: bool) -> Vec<Bit> {
    let late = f64::from(roll(tx, ty, 6, 1_000)) / 1_000.0;
    let turns = t / EACH + late;
    let n = (turns.floor() as i64 as u32).wrapping_mul(0x9e37_79b9);
    let at = |k: u32, of: i32| roll(tx, ty, k ^ n, of);
    let rank = at(7, 1_000) as f32 / 1_000.0;
    // As `much` grows, one more comes in softly after the other.
    let there = ((much * (1.0 + SOFTLY) - rank) / SOFTLY).min(1.0);
    if there <= 0.0 {
        return Vec::new();
    }
    let (x, y) = (tx * PATCH + at(4, PATCH), ty * PATCH + at(5, PATCH));
    let bit = |x: i32, y: i32, w: i32, h: i32, solid: f32, falls: bool| Bit {
        x,
        y,
        w,
        h,
        solid: solid * there,
        falls,
    };
    let gone = turns.fract() * EACH;
    if gone < FALLS {
        // It shows more and more as it comes down.
        let part = (gone / FALLS) as f32;
        let up = ((1.0 - part) * HIGH as f32) as i32;
        let solid = (2.0 * part).min(1.0);
        let pieces = (0..LONG).map(|k| (up + k, k));
        return pieces
            .map(|(up, k)| {
                let fades = 1.0 - 0.5 * k as f32 / LONG as f32;
                bit(x + up / LEAN, y - up - 1, 1, 1, solid * fades, true)
            })
            .collect();
    }
    let part = ((gone - FALLS) / LANDS) as f32;
    if part >= 1.0 {
        return Vec::new();
    }
    let solid = 1.0 - part;
    if water {
        // A ring that grows and fades.
        let r = 1 + (3.0 * part) as i32;
        return vec![
            bit(x - r + 1, y - r / 2 - 1, 2 * r - 1, 1, solid, false),
            bit(x - r + 1, y + r / 2 + 1, 2 * r - 1, 1, solid, false),
            bit(x - r, y - r / 2, 1, 2 * (r / 2) + 1, solid, false),
            bit(x + r, y - r / 2, 1, 2 * (r / 2) + 1, solid, false),
        ];
    }
    // A speck, and two that hop off it.
    let off = 1 + (2.0 * part) as i32;
    let hop = i32::from((0.2..0.7).contains(&part));
    vec![
        bit(x, y, 1, 1, solid, false),
        bit(x - off, y - hop, 1, 1, 0.8 * solid, false),
        bit(x + off, y - hop, 1, 1, 0.8 * solid, false),
    ]
}

/// What a drop and its splash are drawn as: a color, and how solid.
pub const RAIN: (Rgb, f32) = (hex(0xc8e0ff), 0.5);
pub const SPLASH: (Rgb, f32) = (hex(0xdcecff), 0.5);

/// Rain over all of `c`, whose corner is at `from` (texels) in the world.
pub fn rain(c: &mut Canvas, z: i32, t: f64, from: (i32, i32), water: impl Fn(i32, i32) -> bool) {
    let last = |n: i32, from: i32, more: i32| (from + n / z + more).div_euclid(PATCH);
    let (x0, y0) = (from.0.div_euclid(PATCH) - 1, from.1.div_euclid(PATCH));
    for ty in y0..=last(c.h, from.1, HIGH + LONG) {
        for tx in x0..=last(c.w, from.0, 0) {
            for b in rain_on((tx, ty), t, 1.0, water(tx, ty)) {
                let (color, solid) = if b.falls { RAIN } else { SPLASH };
                let (x, y) = ((b.x - from.0) * z, (b.y - from.1) * z);
                c.rect_a(x, y, b.w * z, b.h * z, color, solid * b.solid);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drop_falls_to_where_it_splashes() {
        let mut landed = 0;
        for i in 0..40 {
            let tile = (i * 7, i * 3);
            // Watched closely: the last that is seen of it in the air is right
            // above the first that is seen on the ground.
            let mut last: Option<(i32, i32)> = None;
            for k in 0..600 {
                let bits = rain_on(tile, f64::from(k) / 120.0, 1.0, false);
                let air = bits.iter().filter(|b| b.falls).max_by_key(|b| b.y + b.h);
                let ground = bits.iter().find(|b| !b.falls);
                if let (Some((x, y)), Some(g), None) = (last, ground, air) {
                    assert!(
                        (g.x - x).abs() <= 3 && (g.y - y).abs() <= 3,
                        "{x},{y} {g:?}"
                    );
                    let (tx, ty) = (tile.0 * PATCH, tile.1 * PATCH);
                    assert!((tx - 4..tx + PATCH + 4).contains(&g.x), "{g:?}");
                    assert!((ty - 4..ty + PATCH + 4).contains(&g.y), "{g:?}");
                    landed += 1;
                }
                last = air.map(|b| (b.x, b.y + b.h));
            }
        }
        assert!(landed > 80, "{landed}");
    }
}
