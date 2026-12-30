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

/// A streak of rain: its top, and how long it is. It leans a texel to the
/// left for every three it falls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drop {
    pub x: i32,
    pub y: i32,
    pub len: i32,
}

/// Texels it falls in a second, and how long the ring shows where it lands.
const FALLS: f64 = 170.0;
const LANDS: f64 = 0.35;
/// One of each to a patch this wide, so rain falls evenly.
const PATCH: i32 = 16;

/// `n` or less, always the same for the same patch.
fn roll(x: i32, y: i32, salt: u32, n: i32) -> i32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    h = (h ^ salt ^ (h >> 15)).wrapping_mul(0xc2b2_ae3d);
    h = (h ^ (h >> 13)).wrapping_mul(0x27d4_eb2f);
    ((h ^ (h >> 16)) >> 1) as i32 % n
}

fn patches((w, h): (i32, i32)) -> impl Iterator<Item = (i32, i32)> {
    (0..=h / PATCH).flat_map(move |y| (0..=w / PATCH).map(move |x| (x, y)))
}

/// The rain over `size` texels, `t` seconds in.
pub fn drops(t: f64, size: (i32, i32)) -> Vec<Drop> {
    let whole = |n: i32| (n / PATCH + 1) * PATCH;
    let (w, h) = (whole(size.0), whole(size.1));
    let fell = (t * FALLS) as i64;
    let wrap = |v: i64, n: i32| v.rem_euclid(i64::from(n)) as i32;
    let one = |(px, py)| {
        let (x, y) = (
            px * PATCH + roll(px, py, 1, PATCH),
            py * PATCH + roll(px, py, 2, PATCH),
        );
        Drop {
            x: wrap(i64::from(x) - fell / 3, w),
            y: wrap(i64::from(y) + fell, h),
            len: 5 + roll(px, py, 3, 5),
        }
    };
    patches(size).map(one).collect()
}

/// Where rain lands on `size` texels, `t` seconds in.
pub fn splashes(t: f64, size: (i32, i32)) -> Vec<(i32, i32)> {
    let some = patches(size).filter(|(px, py)| (px + py) % 3 == 0);
    some.map(|(px, py)| {
        let late = f64::from(roll(px, py, 6, 100)) / 100.0;
        let n = (t / LANDS + late).floor() as i64 as u32;
        let salt = |k: u32| k ^ n.wrapping_mul(0x9e37_79b9);
        (
            px * PATCH + roll(px, py, salt(4), PATCH),
            py * PATCH + roll(px, py, salt(5), PATCH),
        )
    })
    .collect()
}

/// What rain is drawn as: its color, and how solid a streak, a ring, and the
/// ends of a ring are.
pub const RAIN: (Rgb, f32) = (hex(0xc8e0ff), 0.5);
pub const RING: (Rgb, f32, f32) = (hex(0xdcecff), 0.4, 0.3);

/// Rain over all of `c`: slanted streaks, and where they land.
pub fn rain(c: &mut Canvas, z: i32, t: f64) {
    let size = (c.w / z, c.h / z);
    for d in drops(t, size) {
        for k in 0..d.len {
            c.rect_a((d.x - k / 3) * z, (d.y + k) * z, z, z, RAIN.0, RAIN.1);
        }
    }
    for (x, y) in splashes(t, size) {
        c.rect_a(x * z, y * z, 3 * z, z, RING.0, RING.1);
        c.rect_a((x - 1) * z, (y - 1) * z, z, z, RING.0, RING.2);
        c.rect_a((x + 3) * z, (y - 1) * z, z, z, RING.0, RING.2);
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
                    assert!((g.x - x).abs() <= 3 && (g.y - y).abs() <= 3, "{x},{y} {g:?}");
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
