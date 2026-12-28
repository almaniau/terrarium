//! A year in twelve looks: how the land and its trees change from month to
//! month, and the short windows in it (blossom, the first dusting of snow,
//! and lights on some firs).
//!
//! To be chosen from pictures; until then the game shows four seasons.

use std::sync::atomic::{AtomicU8, Ordering};

use terrarium_core::World;

use super::canvas::{Canvas, Rgb, hex};
use super::kit::{O, Palette, Species, Stage, TREE_LOOKS, hash};
use crate::render::paint::Stand;

/// The look that is drawn: 0 for the four seasons as they are, else a month
/// from 1 to 12, or [`DUSTING`].
static LOOK: AtomicU8 = AtomicU8::new(0);

/// The first days of December, before the snow settles.
pub const DUSTING: u8 = 13;

pub fn look() -> u8 {
    LOOK.load(Ordering::Relaxed)
}

pub fn set_look(to: u8) {
    LOOK.store(to, Ordering::Relaxed);
}

/// The season's colors, as this month has them.
pub fn palette(mut p: Palette) -> Palette {
    let (grass, tuft): ([u32; 3], u32) = match look() {
        3 => ([0x93a961, 0xa3b66c, 0xb4c57d], 0x7a8f4e),
        4 => ([0x79b85a, 0x89c565, 0x9cd374], 0x64a350),
        5 => ([0x6db355, 0x7bc05f, 0x8bcc6a], 0x579a4a),
        6 => ([0x68ad54, 0x75b95c, 0x84c566], 0x549449),
        7 => ([0x6cab55, 0x78b75d, 0x86c366], 0x5a964c),
        8 => ([0x7aac50, 0x88b85a, 0x98c465], 0x66944a),
        9 => ([0x8ea854, 0x9cb45e, 0xacc06a], 0x778f49),
        10 => ([0xb0a452, 0xbdb05c, 0xcabc68], 0x968a48),
        11 => ([0x9f9556, 0xaca162, 0xb9ae70], 0x827748),
        _ => return p,
    };
    p.grass = grass.map(hex);
    p.tuft = hex(tuft);
    p
}

/// How much of the ground lies under snow while some of it shows, and the
/// tones of what shows.
pub fn cover() -> Option<(f32, [Rgb; 3])> {
    match look() {
        DUSTING => Some((0.64, [hex(0xb0ae8c), hex(0xb9b696), hex(0xc2bfa0)])),
        2 => Some((0.90, [hex(0xa9b58a), hex(0xb3be94), hex(0xbdc79f)])),
        _ => None,
    }
}

/// What a broadleaf tree wears this month.
pub enum Crown {
    /// Leaves, dark edge to highlight.
    Leaves([Rgb; 5]),
    /// Bare twigs, with this much snow (0 to 1) along the top.
    Bare(f32),
    /// Bare twigs with the first green on them.
    Buds,
}

const BLOSSOM: [u32; 5] = [0xa8587c, 0xdc86a8, 0xf0a6c2, 0xf9c8d8, 0xfdeaf0];

pub fn crown(species: Species, seed: u64) -> Option<Crown> {
    use Species::{Birch, Fruit, Pine};
    let k = (seed % 3) as usize;
    if species == Pine {
        return None;
    }
    let leaves = match (look(), species) {
        (1 | 12, _) => return Some(Crown::Bare(1.0)),
        (2, _) => return Some(Crown::Bare(0.3)),
        (DUSTING, _) => return Some(Crown::Bare(0.5)),
        (3, _) => return Some(Crown::Buds),
        (4, Fruit) => BLOSSOM,
        (4, Birch) => [0x567f3e, 0x7aa64c, 0x9cc65e, 0xbcdc74, 0xe0f0a0],
        (4, _) if k == 0 => BLOSSOM,
        (4, _) => [0x4a7a3a, 0x68a248, 0x88c05a, 0xa8d66e, 0xd2ee98],
        (5, Birch) => [0x46743e, 0x62944c, 0x80b45c, 0xa2cc6c, 0xd0e894],
        (5, _) => [0x3a6a3a, 0x4f8f48, 0x64ad58, 0x86c86a, 0xb4e08a],
        (6, Birch) => [0x426f3c, 0x5e8f4a, 0x7bae59, 0x9dc869, 0xcae48f],
        (6, _) => [0x34623a, 0x478546, 0x59a455, 0x79c064, 0xa9da7c],
        (7, Birch) => [0x3f6a3a, 0x5a8a48, 0x76a856, 0x98c466, 0xc4e08a],
        (7, _) => [0x2f5a3a, 0x3f7a45, 0x4f9a52, 0x6db85e, 0x9fd46e],
        (8, Birch) => [0x4a6a36, 0x688a42, 0x86a64e, 0xa6c05e, 0xcedc82],
        (8, _) => [0x34583a, 0x497640, 0x5f924a, 0x7dac56, 0xaac86a],
        (9, Birch) => [0x6a6a30, 0x94923c, 0xb8b04a, 0xd2c85e, 0xece68c],
        (9, _) => [
            [0x44582e, 0x64783a, 0x829448, 0xa0ac56, 0xc6c872],
            [0x5e5a2c, 0x868038, 0xa89c46, 0xc4b656, 0xe2d47c],
            [0x3c5a36, 0x567a40, 0x70944a, 0x8eac58, 0xb6c874],
        ][k],
        (10, Birch) => [0x7a5a22, 0xc0942a, 0xe4b83c, 0xf4d25c, 0xfff0a0],
        (10, _) => [
            [0x7a3a2a, 0xb85a2e, 0xd9822e, 0xf0a640, 0xffd070],
            [0x6a4a2a, 0xb08a2a, 0xd8b040, 0xecc85a, 0xfff0a0],
            [0x7a3226, 0xb44a2c, 0xd2662e, 0xe88a42, 0xfab872],
        ][k],
        (11, Birch) => return Some(Crown::Bare(0.0)),
        (11, _) => [
            [0x54262a, 0x823430, 0xa04638, 0xba6048, 0xd68a66],
            [0x5a3028, 0x86482c, 0xa46236, 0xbe7e48, 0xd8a468],
            [0x4c2a2c, 0x70403a, 0x8c5644, 0xa67056, 0xc49676],
        ][k],
        _ => return None,
    };
    Some(Crown::Leaves(leaves.map(hex)))
}

/// Fruit hangs from midsummer until the leaves turn.
pub fn fruit() -> bool {
    matches!(look(), 7..=9)
}

/// Out of a hundred: how many of the flowers and mushrooms of the fullest
/// month there are.
pub fn flowers() -> Option<u32> {
    Some(match look() {
        0 => return None,
        2 => 22,
        3 => 45,
        4 => 80,
        5 => 130,
        6 | 7 => 100,
        8 => 75,
        9 => 40,
        10 => 12,
        _ => 0,
    })
}

pub fn mushrooms() -> Option<u32> {
    Some(match look() {
        0 => return None,
        3..=5 => 30,
        6..=8 => 70,
        9 => 180,
        10 => 420,
        11 => 150,
        _ => 0,
    })
}

/// What lies under the trees and drifts down from them: its colors.
pub fn fallen(s: &Stand) -> Option<(u32, [Rgb; 3])> {
    let (species, k) = (s.look / TREE_LOOKS, s.look % TREE_LOOKS);
    let pink = [hex(0xf6b4cc), hex(0xfbd6e2), hex(0xe88fb0)];
    Some(match (look(), species) {
        (_, 2) => return None,
        (4, 3) => (26, pink),
        (4, 0) if blooms(0, k) => (26, pink),
        (9, 1) => (6, [hex(0xd2c85e), hex(0xb8b04a), hex(0xe2d47c)]),
        (10, 1) => (18, [hex(0xf4d25c), hex(0xe4b83c), hex(0xc0942a)]),
        (10, _) => (20, [hex(0xe07a2e), hex(0xf0a640), hex(0xc4562e)]),
        (11, 1) => (24, [hex(0xc89a3c), hex(0xa87c34), hex(0xdcb860)]),
        (11, _) => (28, [hex(0xa04638), hex(0xbe7e48), hex(0x7e4034)]),
        _ => return None,
    })
}

/// Whether look `k` of an oak or a fruit tree is one that blossoms.
fn blooms(species: usize, k: usize) -> bool {
    let kind = if species == 3 {
        Species::Fruit
    } else {
        Species::Oak
    };
    species == 3 || super::kit::tree_seed(kind, k).is_multiple_of(3)
}

/// Petals or leaves lying about the foot of a tree, on a window from
/// (`x0`, `y0`).
pub fn litter(c: &mut Canvas, s: &Stand, x0: i32, y0: i32, lies: impl Fn(i32, i32) -> bool) {
    let Some((n, cols)) = fallen(s).filter(|_| s.stage == Stage::Full) else {
        return;
    };
    for i in 0..n as i32 {
        let r = hash(i, s.tile as i32, 0xfa11e4);
        let (a, b) = (
            (r % 1000) as f32 / 1000.0,
            ((r >> 10) % 1000) as f32 / 1000.0,
        );
        let (sin, cos) = (a * std::f32::consts::TAU).sin_cos();
        let far = 3.0 + 14.0 * b;
        let x = s.foot.0 + (cos * far * 1.1) as i32;
        let y = s.foot.1 + (sin * far * 0.6) as i32;
        if lies(x, y) && lies(x + 1, y) {
            let col = cols[(r >> 20) as usize % 3];
            c.put(x - x0, y - y0, col);
            if !(r >> 24).is_multiple_of(3) {
                c.put(x + 1 - x0, y - y0, col);
            }
        }
    }
}

/// Colors of the lights on firs: mostly warm.
pub const BULBS: [Rgb; 4] = [hex(0xffd45f), hex(0xff6b57), hex(0x6fd0ff), hex(0xffd460)];

/// Whether a tree is a fir with lights on it: some of those near town, from
/// the middle of December until just after New Year.
pub fn lit(world: &World, town: Option<u32>, s: &Stand) -> bool {
    let near = town.is_some_and(|c| {
        let ((ax, ay), (bx, by)) = (world.xy(c as usize), world.xy(s.tile as usize));
        ax.abs_diff(bx).max(ay.abs_diff(by)) <= 26
    });
    look() == 12
        && s.look / TREE_LOOKS == 2
        && s.stage == Stage::Full
        && near
        && hash(s.tile as i32, 7, 0x1167).is_multiple_of(2)
}

/// Hang strings of lights on a fir: they sag from left to right down it.
pub fn hang(c: &mut Canvas) {
    let leafy =
        |c: &Canvas, x: i32, y: i32| c.get(x, y).is_some_and(|p| p[3] > 0) && c.rgb(x, y) != O;
    let (mut top, mut low) = (c.h, 0);
    for y in 0..c.h {
        if (0..c.w).any(|x| leafy(c, x, y)) {
            top = top.min(y);
            low = low.max(y);
        }
    }
    let mut n = 0;
    for y0 in (top + 6..low + 4).step_by(6) {
        let mut spots = Vec::new();
        for x in (0..c.w).filter(|x| x % 3 == 1) {
            let y = y0 + (x - c.w / 2) / 5;
            if leafy(c, x, y) && leafy(c, x - 1, y) && leafy(c, x + 1, y) {
                spots.push((x, y));
            }
        }
        for (x, y) in spots {
            c.put(x, y, BULBS[n % 4]);
            n += 1;
        }
    }
    // A star on the top.
    let mid = c.w / 2;
    for (x, y) in [(0, -2), (-1, -1), (0, -1), (1, -1), (0, 0)] {
        c.put(mid + x, top + y, BULBS[0]);
    }
}
