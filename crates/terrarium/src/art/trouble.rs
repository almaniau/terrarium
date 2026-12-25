//! What a need of the town looks like: small pictures for the sign and the
//! buttons, a dry field, rain, and a ladder against a wall.

use super::canvas::{Canvas, Rgb, hex};
use super::kit::{O, TILE};

/// What the town can be short of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Cold,
    Dry,
    Leak,
    Crowded,
    Low,
}

impl Need {
    /// What the mouse finds on it.
    pub fn name(self) -> &'static str {
        match self {
            Need::Cold => "Cold home",
            Need::Dry => "Dry field",
            Need::Leak => "Leaky roof",
            Need::Crowded => "No bed",
            Need::Low => "Low spirits",
        }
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
    let soil = |c: &Canvas, x: i32, y: i32| {
        let [r, g, _] = c.rgb(x, y);
        c.get(x, y).is_some() && r > g
    };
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

/// Rain over all of `c`: slanted streaks, and where they land. One of each
/// to a patch, so it falls evenly.
pub fn rain(c: &mut Canvas, z: i32) {
    let pick = |x: i32, y: i32, salt: u32, n: i32| {
        let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
        h = (h ^ salt ^ (h >> 15)).wrapping_mul(0xc2b2_ae3d);
        h = (h ^ (h >> 13)).wrapping_mul(0x27d4_eb2f);
        ((h ^ (h >> 16)) >> 1) as i32 % n
    };
    let (w, h) = (c.w / z, c.h / z);
    for (px, py) in (0..=h / 16).flat_map(|y| (0..=w / 16).map(move |x| (x, y))) {
        let (x, y) = (px * 16 + pick(px, py, 1, 16), py * 16 + pick(px, py, 2, 16));
        for k in 0..5 + pick(px, py, 3, 5) {
            c.rect_a((x - k / 3) * z, (y + k) * z, z, z, hex(0xc8e0ff), 0.5);
        }
        if (px + py) % 3 == 0 {
            let x = (px * 16 + pick(px, py, 4, 16)) * z;
            let y = (py * 16 + pick(px, py, 5, 16)) * z;
            c.rect_a(x, y, 3 * z, z, hex(0xdcecff), 0.4);
            c.rect_a(x - z, y - z, z, z, hex(0xdcecff), 0.3);
            c.rect_a(x + 3 * z, y - z, z, z, hex(0xdcecff), 0.3);
        }
    }
}
