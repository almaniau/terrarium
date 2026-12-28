//! Open ground: calm patches of a few tones with small clover worked into
//! them, and in winter snow with crystals. The pattern grows on a good half
//! of the land and thins out over the edges of its groups.

use terrarium_core::time::Season;

use super::canvas::Rgb;
use super::kit::hash;

/// Pixels between two places the pattern may have a piece, across and down.
/// Every other row stands half a step to the side.
pub const STEP: (i32, i32) = (12, 8);

/// How much of the land is in a group, and over how much more it thins out.
const SHARE: f32 = 0.60;
const THINS: f32 = 0.16;

/// A clover, whose stem leans left in one row and right in the next, and a
/// crystal.
const CLOVER: [&str; 5] = ["..##..", "..##..", "##..##", "##..##", "..#..."];
const CRYSTAL: [&str; 5] = ["..#..", ".#.#.", "#...#", ".#.#.", "..#.."];

pub fn shape(season: Season) -> &'static [&'static str] {
    match season {
        Season::Winter => &CRYSTAL,
        _ => &CLOVER,
    }
}

/// As light as the ground gets: just short of white.
const LIGHTEST: [i32; 3] = [250, 252, 254];

fn up(c: Rgb, by: [i32; 3], level: u8) -> Rgb {
    [0, 1, 2].map(|i| {
        let own = i32::from(c[i]);
        (own + by[i] * i32::from(level)).min(LIGHTEST[i].max(own)) as u8
    })
}

/// The color of open ground `level` steps up: lighter, but it keeps its
/// green, and snow its blue.
pub fn raise(c: Rgb, level: u8, season: Season) -> Rgb {
    let by = match season {
        Season::Winter => [8, 6, 4],
        _ => [9, 9, 5],
    };
    up(c, by, level)
}

/// The color of any other ground (paths, sand, rock) `level` steps up.
pub fn raise_bare(c: Rgb, level: u8) -> Rgb {
    up(c, [11; 3], level)
}

/// Whether the pattern has a piece at step (`cx`, `cy`), where the ground
/// is as deep in a group as `thick` (0 to 1).
pub fn piece(cx: i32, cy: i32, thick: f32, seed: u64) -> bool {
    let r = (hash(cx, cy, seed ^ 0x7a2f) % 1000) as f32 / 1000.0;
    r < ((thick - (1.0 - SHARE)) / THINS).clamp(0.0, 1.0)
}

/// The pattern's color on ground of the color `own`: a deeper green, or a
/// bluer snow.
pub fn ink(own: Rgb, season: Season) -> Rgb {
    let by: [i32; 3] = match season {
        Season::Winter => [16, 11, 3],
        _ => [17, 14, 12],
    };
    [0, 1, 2].map(|i| (i32::from(own[i]) - by[i]).max(0) as u8)
}
