//! Open ground: calm patches of a few tones with small clover worked into
//! them, and in winter snow with a crystal, each fading out at the edge of
//! its patch.
//!
//! Three strengths to choose from; until one is chosen the game draws none.

use std::sync::atomic::{AtomicU8, Ordering};

use terrarium_core::time::Season;

use super::canvas::{Rgb, hex};
use super::kit::hash;

/// Which strength is drawn: 0 is the ground as it is.
static STRENGTH: AtomicU8 = AtomicU8::new(0);

pub fn strength() -> usize {
    usize::from(STRENGTH.load(Ordering::Relaxed))
}

pub fn set_strength(to: u8) {
    STRENGTH.store(to.min(3), Ordering::Relaxed);
}

/// Pixels between two hopes of the pattern, across and down. Every other
/// row stands half a step to the side.
pub const STEP: (i32, i32) = (12, 8);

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

/// How the ground looks at each strength: how much of the land carries the
/// pattern, and how far it is from the ground it lies on.
fn look(season: Season) -> (f32, i32) {
    let all = match season {
        Season::Winter => [(0.0, 0), (0.42, 9), (0.60, 13), (0.85, 18)],
        _ => [(0.0, 0), (0.42, 9), (0.60, 14), (0.85, 20)],
    };
    all[strength()]
}

/// The three tones of the lowest ground, dark to light.
pub fn tones(season: Season, was: [Rgb; 3]) -> [Rgb; 3] {
    match season {
        Season::Winter => [hex(0xc6d5e9), hex(0xd6e2f0), hex(0xe1eaf4)],
        Season::Summer => [hex(0x6cab55), hex(0x78b75d), hex(0x86c366)],
        _ => was,
    }
}

/// The color of ground `level` steps up: lighter, but never washed out.
pub fn raise(c: Rgb, level: u8, season: Season) -> Rgb {
    let by = match season {
        Season::Winter => [8, 6, 4],
        _ => [9, 9, 5],
    };
    let top = [250, 252, 254];
    let k = i32::from(level);
    [0, 1, 2].map(|i| (i32::from(c[i]) + by[i] * k).min(top[i].max(i32::from(c[i]))) as u8)
}

/// Whether the pattern has a piece at step (`cx`, `cy`), where `thick` (0
/// to 1) of it grows, and how much darker or lighter than the ground it is.
pub fn piece(cx: i32, cy: i32, thick: f32, season: Season, seed: u64) -> Option<i32> {
    let (share, far) = look(season);
    let r = (hash(cx, cy, seed ^ 0x7a2f) % 1000) as f32 / 1000.0;
    // Whole in the thick of a patch, thinning out over its edge.
    let here = ((thick - (1.0 - share)) / 0.16).clamp(0.0, 1.0);
    (r < here).then_some(-far)
}

/// The pattern's color on ground of the color `own`: a deeper green, or a
/// bluer snow.
pub fn ink(own: Rgb, by: i32, season: Season) -> Rgb {
    let part = match season {
        Season::Winter => [10, 7, 2],
        _ => [10, 8, 7],
    };
    [0, 1, 2].map(|i| (i32::from(own[i]) + by * part[i] / 8).clamp(0, 255) as u8)
}
