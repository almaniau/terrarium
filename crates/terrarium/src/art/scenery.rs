//! What lies about the land: boulders, berry bushes, loose stones, grass,
//! ferns, and fallen logs, each in several shapes, drawn by
//! hand as character grids. Where they go is decided in `render/paint.rs`
//! and `render/clutter.rs`.

use terrarium_core::time::Season;

use crate::art::canvas::{Canvas, hex};
use crate::art::kit::{self, O};

type Rgb = [u8; 3];

/// 'o' outline, 'L' lit, 'M' middle, 'S' shade, 'D' deep shade.
const BOULDERS: [&[&str]; 10] = [
    // Two crags, wider than their tile.
    &[
        "........oooo..........",
        "......ooLLLMoo........",
        ".....oLLLLMMMMo.ooo...",
        "....oLLLLMMMMMSoLLMo..",
        "...oLLLLMMMMMSSoLMMSo.",
        "..oLLLMMMMMMMSSoLMMSSo",
        ".oLLLMMMSMMMMSSoMMMSSo",
        ".oLLMMMMSSMMMSSoMMMSSo",
        "oLLMMMMMMSMMSSSDoMSSDo",
        "oLMMMMMMMMMMSSSDoMSSDo",
        "oMMMSMMMMMMSSSDDoSSDDo",
        "oMMSSSMMMSSSSDDDoSDDDo",
        ".oSSSDSSSSSDDDDooDDDo.",
        "..oooooooooooooooooo..",
    ],
    &[
        ".......ooooo........",
        ".....ooLLLLMoo......",
        "...ooLLLLLMMMMoo....",
        "..oLLLLLMMMMMMMMo...",
        ".oLLLLMMMMMMSMMMSo..",
        ".oLLMMMMMMMSSMMMSSo.",
        "oLLMMMSMMMMSMMMMSSo.",
        "oLMMMSSMMMMMMMMSSSDo",
        "oMMMMSMMMMMMMSSSSSDo",
        "oMMMMMMMMSSMSSSSSDDo",
        ".oMSSMMMSSSSSSSDDDo.",
        "..oooooooooooooooo..",
    ],
    // Big: a round one, a double peak, and a leaning one.
    &[
        ".....oooo......",
        "...ooLLLLoo....",
        "..oLLLLLMMMoo..",
        ".oLLLLMMMMMMMo.",
        ".oLLMMMMMSMMMSo",
        "oLLMMMMMSSMMMSo",
        "oLMMMMMMSMMMSSo",
        "oMMMSMMMMMMSSSo",
        "oMMSSMMMMSSSSDo",
        ".oMSSMMSSSSDDo.",
        "..ooooooooooo..",
    ],
    &[
        "..........ooo...",
        "...oooo..oLLMo..",
        "..oLLLMooLLMMSo.",
        ".oLLLMMSoLMMMSo.",
        ".oLLMMMSoMMMSSo.",
        "oLLMMMSSoMMMSSDo",
        "oLMMMMSSoMMSSSDo",
        "oMMMSSSSSoMSSDDo",
        ".oMSSSSSDoSSDDo.",
        "..oooooooooooo..",
    ],
    &[
        "......ooooo...",
        "....ooLLLLMo..",
        "..ooLLLLMMMSo.",
        ".oLLLLMMMMMSo.",
        ".oLLMMMSMMSSSo",
        "oLLMMMSSMMSSSo",
        "oLMMMMMSMSSSDo",
        "oMMSMMMMSSSDDo",
        ".oSSSSMSSSDDo.",
        "..ooooooooooo.",
    ],
    // Middling: a lump, a standing one, and a flat slab.
    &[
        "...oooo....",
        "..oLLLMoo..",
        ".oLLMMMMMo.",
        "oLLMMSMMSSo",
        "oLMMSSMSSSo",
        "oMMMMSSSDDo",
        ".ooooooooo.",
    ],
    &[
        "...ooo...",
        "..oLLMo..",
        ".oLLMMSo.",
        ".oLMMMSo.",
        "oLLMMSSo.",
        "oLMMSSSSo",
        "oMMMMSSDo",
        "oMSMSSDDo",
        ".ooooooo.",
    ],
    &[
        "...oooooooo..",
        ".ooLLLLLMMMo.",
        "oLLLLMMMMMMSo",
        "oMMSMMMSSSSDo",
        ".oSSSDDDDDDo.",
        "..ooooooooo..",
    ],
    // Small: a pair and a trio.
    &[
        "..ooo.......",
        ".oLLMo.ooo..",
        "oLLMMSoLLMo.",
        "oLMMSSoLMSSo",
        "oMMSSDoMSSDo",
        ".oooooooooo.",
    ],
    &[
        ".....ooo.....",
        "....oLLMo....",
        ".oo.oLMMSo...",
        "oLMooMMSSooo.",
        "oMSSoMSSDoLMo",
        "oSSDooooooMSo",
        ".oooo....ooo.",
    ],
];
/// How many of `BOULDERS` are big; then come the middling, then the small.
pub const BIG: usize = 5;
pub const MIDDLING: usize = 3;
pub const SMALL: usize = 2;

/// Leaves: 'L' lit, 'M' middle, 'S' shade. 'b' is where a berry hangs.
const BUSHES: [&[&str]; 4] = [
    &[
        "....oooo.....",
        "..ooLLLMoo...",
        ".oLLbLMMMMoo.",
        "oLLLMMbMLLMMo",
        "oLMMMMMLLbMMo",
        "oMbMMSMLMMMSo",
        "oMMMSSMMbMSSo",
        ".oSSSSSMSSSo.",
        "..oooooooo...",
    ],
    &[
        "......ooo....",
        "..oooLLLMo...",
        ".oLLMoLbMMo..",
        "oLbLMMMMMMSo.",
        "oLMMMMMbLLMSo",
        "oMMMbSMLLMMSo",
        "oMSMSSMMMbSSo",
        ".oSSSSSSSSSo.",
        "..ooooooooo..",
    ],
    &[
        ".....ooo...",
        "...ooLLMo..",
        "..oLLbMMMo.",
        ".oLLMMMMbMo",
        ".oLMMMSMMSo",
        "oLbMMSSMMSo",
        "oMMMMMbMSSo",
        "oMMSbSSSSSo",
        ".oSSSSSSSo.",
        "..ooooooo..",
    ],
    &[
        "..oooo.ooo...",
        ".oLLLMoLLMo..",
        "oLLbMMMLbMMo.",
        "oLMMMSMMMMMMo",
        "oMMbSSMMbMSSo",
        ".oSSSSSSSSSo.",
        "..ooooooooo..",
    ],
];
pub const BUSH_SHAPES: usize = BUSHES.len();

/// Loose stones, small enough to step over.
const STONES: [&[&str]; 5] = [
    &[".ooo.", "oLMMo", "oMSSo", ".ooo."],
    &["..oo...", ".oLMo..", "oLMMSoo", "oMSSoMo", ".oooooo"],
    &[".ooo....", "oLMMo...", "oMSSo.oo", ".ooo.oMo", "......oo"],
    &["..oooo..", ".oLLMMo.", "oLMMMSSo", "oMSSSSDo", ".oooooo."],
    &[".oo.....", "oLSo.oo.", ".oo.oMSo", ".....oo."],
];

/// Grass: 'l' lit, 'd' dark. The rows from the third up from the foot sway.
const TUFTS: [&[&str]; 5] = [
    &["d...d", "l.d.l", ".ldl.", ".lll.", "..d.."],
    &[
        "..l......",
        "d.l...d..",
        "l.d.l.l.d",
        ".ldl.ld.l",
        ".lll.lll.",
        "..d...d..",
    ],
    &[
        "...l...", ".d.l.d.", ".l.d.l.", "l.ldl.l", ".lldll.", "..ldl..",
    ],
    &["d..", "l.d", "ll.", ".d."],
    &[
        "..s...s", ".sl..s.", ".l.s.l.", ".l.l.l.", "..lll..", "..ldl..",
    ],
];

const FERNS: [&[&str]; 2] = [
    &[
        "...l.l...",
        ".l.dld.l.",
        "l.l.d.l.l",
        ".dl.d.ld.",
        "l.dldld.l",
        "..d.d.d..",
    ],
    &["..l..l.", "l.dl.d.", ".l.dl.l", "ldldld.", "..ddd.."],
];

/// 'B' bark, 'b' dark bark, 'E' the cut end, 'e' its ring, 'm' moss.
const LOGS: [&[&str]; 3] = [
    &[
        "..ooooooooooo..",
        ".oBmmBBBBmBBBo.",
        "oEEoBBbBBBBbBBo",
        "oEeoBBBBbbBBBbo",
        "oEEobbBbbbbbbbo",
        ".oo.ooooooooo..",
    ],
    &[
        "...ooooo...",
        "..oEEEEEo..",
        "..oEeeeEo..",
        "..oEEEEEo..",
        "..oBbBBbo..",
        ".oBbBBbBbo.",
        ".ooooooooo.",
    ],
    &["o......o..", ".oo..oo.oo", "...oo.oo..", ".oo..o...."],
];

fn shade(c: Rgb, d: i32) -> Rgb {
    c.map(|v| (i32::from(v) + d).clamp(0, 255) as u8)
}

/// `rows` in the colors of `pal`, left to right or `mirrored`.
fn grid(rows: &[&str], mirrored: bool, pal: &dyn Fn(char) -> Option<Rgb>) -> Canvas {
    let w = rows.iter().map(|r| r.len()).max().unwrap_or(1) as i32;
    let mut c = Canvas::new(w, rows.len() as i32);
    for (y, row) in rows.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if let Some(col) = pal(ch) {
                let x = x as i32;
                c.put(if mirrored { w - 1 - x } else { x }, y as i32, col);
            }
        }
    }
    c
}

/// Lays snow (or moss) on what faces up: the first `deep` texels under the
/// outline of each column, one less in every third.
fn cap(c: &mut Canvas, col: Rgb, deep: i32) {
    for x in 0..c.w {
        let filled = |y: i32| {
            c.get(x, y)
                .is_some_and(|p| p[3] > 0 && [p[0], p[1], p[2]] != O)
        };
        let Some(top) = (0..c.h).find(|&y| filled(y)) else {
            continue;
        };
        // Only near the top of the thing, not on its flanks low down.
        if top > c.h * 3 / 5 {
            continue;
        }
        let n = deep - i32::from((x * 5 + 2) % 3 == 0);
        let on: Vec<i32> = (top..top + n).filter(|&y| filled(y)).collect();
        for y in on {
            c.put(x, y, col);
        }
    }
}

/// Trades the hard outline for a soft one: `lit` on the top half, `low`
/// underneath, so what lies on the ground stays behind the villagers.
fn soften(c: &mut Canvas, lit: Rgb, low: Rgb) {
    for y in 0..c.h {
        for x in 0..c.w {
            if c.get(x, y).is_some_and(|p| p[3] > 0) && c.rgb(x, y) == O {
                c.put(x, y, if y * 2 < c.h { lit } else { low });
            }
        }
    }
}

/// The soft outline of stones.
fn stone_edge(c: &mut Canvas, season: Season) {
    let lit = if season == Season::Winter {
        hex(0xa9b2c0)
    } else {
        hex(0x91877c)
    };
    soften(c, lit, hex(0x6f665f));
}

const SNOW: Rgb = [0xf4, 0xf8, 0xfc];

/// Boulder `shape` (big ones first) in `season`; `ore` flecks it, and moss
/// grows on some.
pub fn boulder(
    shape: usize,
    mirrored: bool,
    season: Season,
    ore: Option<Rgb>,
    moss: bool,
) -> Canvas {
    let (l, m, s, d) = (hex(0xd2cabf), hex(0xb1a79c), hex(0x8d8379), hex(0x6f665f));
    let mut c = grid(BOULDERS[shape % BOULDERS.len()], mirrored, &|ch| match ch {
        'o' => Some(O),
        'L' => Some(l),
        'M' => Some(m),
        'S' => Some(s),
        'D' => Some(d),
        _ => None,
    });
    if season == Season::Winter {
        cap(&mut c, SNOW, if shape < BIG { 3 } else { 2 });
    } else if moss {
        cap(&mut c, shade(kit::palette(season).tuft, 24), 2);
    }
    if let Some(ore) = ore {
        // Every eighth texel of the stone that still shows.
        let (w, h, mut k) = (c.w, c.h, 0);
        for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
            let bare = c.get(x, y).is_some_and(|p| p[3] > 0) && [l, m, s, d].contains(&c.rgb(x, y));
            k += i32::from(bare);
            if bare && k % 8 == 3 {
                c.put(x, y, shade(ore, if k % 3 == 0 { 40 } else { 0 }));
            }
        }
    }
    stone_edge(&mut c, season);
    c
}

/// Berry bush `shape`, with its berries or picked bare.
pub fn bush(shape: usize, mirrored: bool, season: Season, ripe: bool) -> Canvas {
    let (l, m, s) = match season {
        Season::Spring => (hex(0x8fd06a), hex(0x5fae52), hex(0x3f8a4a)),
        Season::Summer => (hex(0x7cc466), hex(0x4f9a52), hex(0x357a46)),
        Season::Autumn => (hex(0xc0b04e), hex(0x8a9440), hex(0x5f7038)),
        Season::Winter => (hex(0x5a8670), hex(0x3f6a55), hex(0x2f5145)),
    };
    let mut c = grid(BUSHES[shape % BUSHES.len()], mirrored, &|ch| match ch {
        'o' => Some(O),
        'L' => Some(l),
        'M' | 'b' => Some(m),
        'S' => Some(s),
        _ => None,
    });
    if season == Season::Winter {
        cap(&mut c, SNOW, 2);
    }
    if ripe {
        let berries = grid(BUSHES[shape % BUSHES.len()], mirrored, &|ch| {
            (ch == 'b').then_some(hex(0xd8404c))
        });
        c.draw(&berries, 0, 0);
    }
    soften(&mut c, shade(s, 6), shade(s, -22));
    c
}

/// Loose stones, snowed on in winter.
pub fn stones(shape: usize, season: Season) -> Canvas {
    let mut c = grid(STONES[shape % STONES.len()], false, &|ch| match ch {
        'o' => Some(O),
        'L' => Some(hex(0xd2cabf)),
        'M' => Some(hex(0xb1a79c)),
        'S' => Some(hex(0x8d8379)),
        'D' => Some(hex(0x6f665f)),
        _ => None,
    });
    if season == Season::Winter {
        cap(&mut c, SNOW, 1);
    }
    stone_edge(&mut c, season);
    c
}

/// Grass in `blade` color; its last shape has gone to seed.
pub fn tuft(shape: usize, blade: Rgb) -> Canvas {
    grid(TUFTS[shape % TUFTS.len()], false, &|ch| match ch {
        'l' => Some(shade(blade, 16)),
        'd' => Some(shade(blade, -34)),
        's' => Some(hex(0xe0c880)),
        _ => None,
    })
}

/// Ferns on the forest floor: green, then rust.
pub fn fern(shape: usize, season: Season) -> Canvas {
    let leaf = match season {
        Season::Autumn => hex(0xc08a44),
        Season::Winter => hex(0x9a7a52),
        _ => hex(0x5fa04e),
    };
    grid(FERNS[shape % FERNS.len()], false, &|ch| match ch {
        'l' => Some(shade(leaf, 14)),
        'd' => Some(shade(leaf, -30)),
        _ => None,
    })
}

/// A fallen log, a stump, or a few sticks.
pub fn log(shape: usize, season: Season) -> Canvas {
    let sticks = shape % LOGS.len() == 2;
    let mut c = grid(LOGS[shape % LOGS.len()], false, &|ch| match ch {
        'o' if sticks => Some(hex(0x7a5638)),
        'o' => Some(O),
        'B' => Some(hex(0x9a6e4a)),
        'b' => Some(hex(0x7a5638)),
        'E' => Some(hex(0xe0b888)),
        'e' => Some(hex(0xb98a5e)),
        'm' if season == Season::Winter => Some(hex(0x9a6e4a)),
        'm' => Some(kit::palette(season).tuft),
        _ => None,
    });
    if season == Season::Winter && !sticks {
        cap(&mut c, SNOW, 2);
    }
    soften(&mut c, hex(0x83593f), hex(0x5f4033));
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::kit::SEASONS;

    fn texels(c: &Canvas) -> impl Iterator<Item = Rgb> + '_ {
        (0..c.h)
            .flat_map(|y| (0..c.w).map(move |x| (x, y)))
            .filter(|&(x, y)| c.get(x, y).is_some_and(|p| p[3] > 0))
            .map(|(x, y)| c.rgb(x, y))
    }

    #[test]
    fn every_shape_is_cut_square_and_unlike_the_others() {
        for shapes in [
            &BOULDERS[..],
            &BUSHES[..],
            &STONES[..],
            &TUFTS[..],
            &FERNS[..],
            &LOGS[..],
        ] {
            for (k, rows) in shapes.iter().enumerate() {
                assert!(rows.iter().all(|r| r.len() == rows[0].len()), "{rows:?}");
                assert!(!shapes[..k].contains(rows), "twice: {rows:?}");
            }
        }
        assert_eq!(BOULDERS.len(), BIG + MIDDLING + SMALL);
    }

    #[test]
    fn what_lies_on_the_ground_has_no_hard_outline() {
        for season in SEASONS {
            let mut all = Vec::new();
            for k in 0..BOULDERS.len() {
                all.push(boulder(k, k % 2 == 0, season, None, true));
            }
            all.extend((0..BUSHES.len()).map(|k| bush(k, false, season, true)));
            all.extend((0..STONES.len()).map(|k| stones(k, season)));
            all.extend((0..LOGS.len()).map(|k| log(k, season)));
            for c in &all {
                assert!(texels(c).count() > 6);
                assert!(texels(c).all(|p| p != O), "{season:?}: a hard outline");
            }
        }
    }

    #[test]
    fn snow_lies_on_boulders_in_winter_only() {
        for k in 0..BOULDERS.len() {
            for season in SEASONS {
                let snow = texels(&boulder(k, false, season, None, true))
                    .filter(|&p| p == SNOW)
                    .count();
                assert_eq!(snow > 0, season == Season::Winter, "{k} {season:?}: {snow}");
            }
        }
    }

    #[test]
    fn ore_shows_on_every_boulder() {
        let copper = hex(0xd6803e);
        for k in 0..BOULDERS.len() {
            for season in SEASONS {
                let plain: Vec<Rgb> = texels(&boulder(k, false, season, None, false)).collect();
                let ore: Vec<Rgb> =
                    texels(&boulder(k, false, season, Some(copper), false)).collect();
                let flecks = plain.iter().zip(&ore).filter(|(a, b)| a != b).count();
                assert!(flecks >= 2, "{k} {season:?}: {flecks} flecks");
            }
        }
    }

    #[test]
    fn a_ripe_bush_has_berries_and_a_picked_one_has_none() {
        let red = |c: &Canvas| texels(c).filter(|&p| p == hex(0xd8404c)).count();
        for k in 0..BUSH_SHAPES {
            for season in SEASONS {
                assert!(red(&bush(k, false, season, true)) >= 3, "{k} {season:?}");
                assert_eq!(red(&bush(k, true, season, false)), 0, "{k} {season:?}");
            }
        }
    }
}
