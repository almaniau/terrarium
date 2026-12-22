//! What gatherings bring out (a picnic blanket, log seats, a tall fire, market
//! stalls, and bunting), crops in a field, and the thoughts over people.

use super::buildings::{STONE, WOOD, outline};
use super::canvas::{Canvas, Rgb, hex};
use super::kit::{O, TILE};
use super::ui_kit::{self, Icon};

const CREAM: Rgb = hex(0xfdf3dc);
const CREAM_SHADE: Rgb = hex(0xe2d0ae);
const RED: [Rgb; 2] = [hex(0xe06a58), hex(0xb84a46)];
const TEAL: [Rgb; 2] = [hex(0x5fb0a6), hex(0x3f8480)];
const GOLD: [Rgb; 2] = [hex(0xf2c45a), hex(0xc99438)];
const FLAME: [Rgb; 3] = [hex(0xe8552e), hex(0xf6a032), hex(0xffe08a)];

/// A picnic basket with a cloth and a loaf in it.
pub fn basket() -> Canvas {
    let mut c = Canvas::new(14, 13);
    c.rect(0, 3, 14, 10, O);
    c.rect(1, 5, 12, 7, WOOD[0]);
    for y in [6, 8, 10] {
        for x in (1..13).step_by(2) {
            c.put(x + y / 2 % 2, y, WOOD[1]);
        }
    }
    c.rect(1, 4, 12, 1, WOOD[2]);
    c.rect(2, 0, 10, 1, O);
    c.rect(1, 1, 1, 3, O);
    c.rect(12, 1, 1, 3, O);
    c.rect(4, 3, 4, 2, CREAM);
    c.rect(8, 3, 3, 2, hex(0xd9984e));
    c
}

/// A checkered blanket with a basket, a pie, and a jug on it.
pub fn blanket() -> Canvas {
    let mut c = Canvas::new(58, 36);
    for y in 1..34 {
        for x in 1..57 {
            let (a, b) = ((x - 1) / 4 % 2, (y - 1) / 3 % 2);
            let col = match a + b {
                0 => CREAM,
                1 => hex(0xf0a898),
                _ => RED[0],
            };
            c.put(x, y, col);
        }
    }
    c.rect(1, 33, 56, 1, RED[1]);
    // A fringe at both ends.
    for y in (1..34).step_by(2) {
        c.put(0, y, CREAM_SHADE);
        c.put(57, y, CREAM_SHADE);
    }
    outline(&mut c);
    c.draw(&basket(), 22, 6);
    // The pie.
    c.disc(17, 24, 4, O);
    c.disc(17, 24, 3, hex(0xe0a458));
    c.disc(17, 24, 1, hex(0x9a2440));
    // The jug and a cup.
    c.rect(39, 20, 6, 8, O);
    c.rect(40, 21, 4, 6, TEAL[0]);
    c.rect(43, 21, 1, 6, TEAL[1]);
    c.rect(47, 24, 4, 4, O);
    c.rect(48, 25, 2, 2, CREAM);
    c
}

/// A log to sit on, `w` long, seen from the side.
pub fn log_seat(w: i32) -> Canvas {
    let mut c = Canvas::new(w, 9);
    c.rect(1, 1, w - 2, 7, WOOD[1]);
    c.rect(1, 1, w - 2, 2, WOOD[0]);
    c.rect(1, 6, w - 2, 2, WOOD[2]);
    for x in (6..w - 5).step_by(7) {
        c.rect(x, 4, 4, 1, WOOD[2]);
    }
    outline(&mut c);
    c.disc(3, 4, 3, hex(0xecc994));
    c.disc(3, 4, 1, hex(0xc99a64));
    c.rect(0, 1, 1, 7, O);
    c
}

/// The fire on a campfire evening, stacked high. Its foot is the middle of
/// its bottom row.
pub fn tall_fire(frame: usize) -> Canvas {
    let mut c = Canvas::new(32, 40);
    for (x, y, w) in [(7, 30, 18), (9, 27, 14), (11, 24, 10)] {
        c.rect(x, y, w, 3, WOOD[1]);
        c.rect(x, y, w, 1, WOOD[0]);
        c.rect(x, y + 2, w, 1, WOOD[2]);
        c.rect(x, y, 2, 3, hex(0xecc994));
        c.rect(x + w - 2, y, 2, 3, hex(0xc99a64));
    }
    let (tall, lean) = [(23, 0), (26, 1), (21, -1), (24, 1)][frame % 4];
    for k in 0..tall {
        let up = k as f32 / tall as f32;
        // Widest a little above the logs, and drawn to a point.
        let half = (8.5 * (1.0 - up).powf(0.8) * (0.75 + 0.6 * up)).ceil() as i32;
        let x = 16 + (lean as f32 * up * 3.0).round() as i32;
        let y = 28 - k;
        c.rect(x - half, y, 2 * half, 1, FLAME[0]);
        if half > 2 {
            c.rect(x - half + 2, y, 2 * half - 4, 1, FLAME[1]);
        }
        if half > 4 && k < tall * 2 / 3 {
            c.rect(x - half + 4, y, 2 * half - 8, 1, FLAME[2]);
        }
    }
    outline(&mut c);
    for (x, y) in [
        (1, 32),
        (5, 35),
        (10, 36),
        (15, 37),
        (20, 36),
        (25, 35),
        (28, 32),
    ] {
        c.rect(x, y - 1, 4, 3, O);
        c.rect(x, y - 1, 3, 2, STONE[1]);
        c.put(x, y - 1, STONE[0]);
    }
    c
}

/// What a stall sells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wares {
    Fruit,
    Flowers,
    Crafts,
}

/// A market stall under a striped awning, 3 tiles wide.
pub fn stall(w: Wares) -> Canvas {
    let mut c = Canvas::new(50, 54);
    let [lit, dark] = match w {
        Wares::Fruit => RED,
        Wares::Flowers => TEAL,
        Wares::Crafts => GOLD,
    };
    for x in [4, 43] {
        c.rect(x, 12, 3, 40, WOOD[1]);
        c.rect(x, 12, 1, 40, WOOD[0]);
    }
    // The counter, with boards below.
    c.rect(2, 36, 46, 4, WOOD[0]);
    c.rect(2, 39, 46, 1, WOOD[2]);
    c.rect(5, 40, 40, 11, WOOD[1]);
    for x in (12..45).step_by(8) {
        c.rect(x, 40, 1, 11, WOOD[2]);
    }
    // The awning: stripes that widen toward the front, and a scalloped edge.
    for y in 2..15 {
        let inset = (14 - y) / 3;
        for x in 1 + inset..49 - inset {
            let stripe = (x - 1) / 6 % 2 == 0;
            let col = match (stripe, y > 11) {
                (true, false) => lit,
                (true, true) => dark,
                (false, false) => CREAM,
                (false, true) => CREAM_SHADE,
            };
            c.put(x, y, col);
        }
    }
    for i in 0..8 {
        let x = 1 + i * 6;
        let col = if i % 2 == 0 { dark } else { CREAM_SHADE };
        c.rect(x, 15, 6, 1, col);
        c.rect(x + 1, 16, 4, 1, col);
    }
    outline(&mut c);
    // Wares on both sides, with whoever sells them between.
    for (i, x) in [5, 13, 30, 38].into_iter().enumerate() {
        match w {
            Wares::Fruit => {
                let col = [hex(0xe0453c), hex(0xf09a3a), hex(0x8fbf4a)][i % 3];
                c.rect(x - 1, 32, 8, 5, O);
                c.rect(x, 34, 6, 2, WOOD[2]);
                for k in 0..3 {
                    c.rect(x + k * 2, 32 - k % 2, 2, 2, col);
                }
            }
            Wares::Flowers => {
                let col = [hex(0xf4a0b8), hex(0xf6c64a), hex(0xb98ad0)][i % 3];
                c.rect(x, 32, 5, 5, O);
                c.rect(x + 1, 33, 3, 3, hex(0xc9764e));
                c.rect(x, 29, 5, 3, hex(0x5a9a52));
                for (dx, dy) in [(0, 0), (2, -1), (4, 0), (1, 2), (3, 2)] {
                    c.put(x + dx, 29 + dy, col);
                }
            }
            Wares::Crafts => {
                let col = [TEAL[0], RED[0], hex(0xa777a2)][i % 3];
                c.rect(x, 29, 6, 8, O);
                c.rect(x + 1, 30, 4, 6, col);
                c.rect(x + 1, 32, 4, 1, CREAM);
                c.put(x + 1, 30, CREAM);
            }
        }
    }
    c
}

/// A string of flags `w` wide between two posts.
pub fn bunting(w: i32) -> Canvas {
    let mut c = Canvas::new(w, 34);
    for x in [1, w - 4] {
        c.rect(x, 2, 2, 31, WOOD[1]);
        c.rect(x, 2, 1, 31, WOOD[0]);
    }
    outline(&mut c);
    let sag = |x: i32| {
        let t = (x - 2) as f32 / (w - 5) as f32;
        4 + (4.0 * t * (1.0 - t) * 6.0).round() as i32
    };
    for x in 2..w - 2 {
        c.put(x, sag(x), O);
    }
    for (i, x) in (6..w - 10).step_by(8).enumerate() {
        let y = sag(x + 2) + 1;
        let [lit, dark] = [RED, GOLD, TEAL][i % 3];
        for k in 0..4 {
            c.rect(x + k / 2, y + k, 6 - 2 * (k / 2) - k % 2, 1, lit);
        }
        c.rect(x, y, 6, 1, dark);
    }
    c
}

/// One tile of crops: tall and green, or wilted on cracked earth.
pub fn crops(dry: bool) -> Canvas {
    let mut c = Canvas::new(TILE, TILE);
    let (soil, row) = if dry {
        (hex(0xc9a578), hex(0xa9835c))
    } else {
        (hex(0x8a5f45), hex(0x6d4838))
    };
    c.rect(0, 0, TILE, TILE, soil);
    for y in [7, 15] {
        c.rect(0, y, TILE, 1, row);
    }
    if dry {
        for (x, y) in [
            (2, 1),
            (3, 2),
            (4, 2),
            (9, 10),
            (10, 9),
            (11, 10),
            (13, 3),
            (13, 4),
        ] {
            c.put(x, y, row);
        }
    }
    for (x, y) in [(1, 0), (9, 0), (1, 8), (9, 8)] {
        if dry {
            // Bent over, with a leaf on the ground.
            let (stem, leaf) = (hex(0x8a6a34), hex(0x6e5230));
            c.rect(x + 1, y + 2, 1, 5, stem);
            c.rect(x + 1, y + 1, 3, 1, stem);
            c.rect(x + 4, y + 2, 1, 2, leaf);
            c.rect(x + 3, y + 3, 2, 1, leaf);
            c.rect(x + 3, y + 6, 3, 1, leaf);
        } else {
            let (leaf, lit) = (hex(0x3f8044), hex(0x82c05a));
            c.rect(x, y + 3, 6, 3, leaf);
            c.rect(x + 1, y + 1, 4, 6, leaf);
            c.rect(x + 1, y + 2, 2, 2, lit);
            c.rect(x + 4, y + 3, 1, 1, lit);
            c.rect(x + 3, y + 1, 2, 2, hex(0xf6cf5a));
        }
    }
    c
}

/// A thought over somebody, in interface pixels. Its foot is the
/// middle of its bottom row.
pub fn mark(i: Icon) -> Canvas {
    const W: i32 = 21;
    let mut c = Canvas::new(W, 24);
    ui_kit::slab(&mut c, 0, 0, W, 19, hex(0xfffaeb));
    for k in 0..4 {
        c.rect(W / 2 - 3 + k, 18 + k, 7 - 2 * k, 1, O);
        if k < 3 {
            c.rect(W / 2 - 2 + k, 18 + k, 5 - 2 * k, 1, hex(0xfffaeb));
        }
    }
    ui_kit::icon_mid(&mut c, i, W / 2, 9);
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn painted(c: &Canvas) -> usize {
        c.rgba().chunks(4).filter(|p| p[3] > 0).count()
    }

    #[test]
    fn everything_for_a_gathering_draws() {
        for c in [
            blanket(),
            log_seat(26),
            tall_fire(0),
            stall(Wares::Fruit),
            stall(Wares::Flowers),
            stall(Wares::Crafts),
            bunting(80),
        ] {
            assert!(painted(&c) * 8 > (c.w * c.h) as usize, "{} x {}", c.w, c.h);
        }
    }

    #[test]
    fn the_fire_flickers_and_stalls_differ() {
        for f in 0..4 {
            assert_ne!(tall_fire(f).rgba(), tall_fire(f + 1).rgba());
        }
        assert_ne!(stall(Wares::Fruit).rgba(), stall(Wares::Crafts).rgba());
        assert_ne!(crops(true).rgba(), crops(false).rgba());
    }

    #[test]
    fn thoughts_differ() {
        let marks = [Icon::Book, Icon::Treat, Icon::Flowers, Icon::Bed];
        for (n, &a) in marks.iter().enumerate() {
            for &b in &marks[..n] {
                assert_ne!(mark(a).rgba(), mark(b).rgba(), "{a:?} and {b:?}");
            }
        }
    }
}
