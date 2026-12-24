//! What gatherings bring out (a picnic blanket, log seats, a tall fire, market
//! stalls, bunting, a feast, a puppet show, and fireworks), crops in a field,
//! and the thoughts over people.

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

/// Small art by hand: a character a pixel, and what each one is.
fn grid(c: &mut Canvas, x: i32, y: i32, rows: &[&str], color: impl Fn(char) -> Option<Rgb>) {
    for (dy, row) in rows.iter().enumerate() {
        for (dx, ch) in row.chars().enumerate() {
            if let Some(p) = color(ch) {
                c.put(x + dx as i32, y + dy as i32, p);
            }
        }
    }
}

/// What stands on a feast table.
fn dish(ch: char) -> Option<Rgb> {
    Some(match ch {
        'o' => O,
        'w' => CREAM,
        'c' => CREAM_SHADE,
        'b' => hex(0xc9763c),
        'B' => hex(0xe6a35a),
        'd' => hex(0x8f4a2c),
        'r' => hex(0xd84a40),
        'R' => hex(0xf08a72),
        'g' => hex(0x5a9a52),
        'G' => hex(0x9ccc62),
        'y' => GOLD[0],
        'Y' => hex(0xffe9a0),
        't' => TEAL[0],
        'T' => TEAL[1],
        _ => return None,
    })
}

const ROAST: [&str; 9] = [
    "....oooooo.....",
    "..ooBBBBbboo...",
    ".oBBBBbbbbbboo.",
    ".oBBbbbbbbbdowo",
    "oobbbbbbbbddooo",
    "oGobbbbbddoGgo.",
    "oGGgoooooggGgo.",
    ".owwwwwwwwwco..",
    "..ooooooooooo..",
];
const LOAF: [&str; 7] = [
    "..ooooooo..",
    ".oBBoBBobo.",
    "oBBoBBobbdo",
    "oBbbbbbbddo",
    ".odddddddo.",
    "owwwwwwwwco",
    ".ooooooooo.",
];
const FRUIT: [&str; 9] = [
    "...ooo.....",
    "..orRooo...",
    ".oorrogGoo.",
    "oyYoooggoro",
    "oyyyorRorro",
    "ottttttttto",
    ".otttttTTo.",
    "..oTTTTTo..",
    "...ooooo...",
];
const PIE: [&str; 7] = [
    "...ooooooo...",
    ".ooBBBBBBboo.",
    "oBBrBBrBBrbbo",
    "oBBBBrBBrbbdo",
    "obbbbbbbbbddo",
    ".owwwwwwwwco.",
    "..ooooooooo..",
];
const JUG: [&str; 10] = [
    ".oooo..", "ottTo..", ".otTooo", ".ottToo", "ottttTo", "ottttTo", "ottttTo", "ottttTo",
    ".ottTo.", "..ooo..",
];
const CANDLES: [&str; 11] = [
    ".y...Y...y.",
    ".Y...y...Y.",
    ".w...w...w.",
    ".c...c...c.",
    ".oo..o..oo.",
    "..oyoyoyo..",
    "...oyyyo...",
    "....oyo....",
    "....oyo....",
    "...oyyyo...",
    "...ooooo...",
];

/// What stands on a feast table of 3, 5, 7, or 9 tiles, and where.
fn dishes(tiles: u8) -> &'static [(&'static [&'static str], i32)] {
    match tiles {
        ..5 => &[(&CANDLES, 5), (&ROAST, 19), (&JUG, 38)],
        5..7 => &[
            (&LOAF, 5),
            (&JUG, 20),
            (&ROAST, 32),
            (&CANDLES, 51),
            (&PIE, 66),
        ],
        7..9 => &[
            (&LOAF, 5),
            (&JUG, 19),
            (&FRUIT, 29),
            (&CANDLES, 41),
            (&ROAST, 53),
            (&CANDLES, 72),
            (&PIE, 85),
            (&JUG, 102),
        ],
        9.. => &[
            (&LOAF, 5),
            (&JUG, 20),
            (&FRUIT, 32),
            (&CANDLES, 48),
            (&ROAST, 64),
            (&CANDLES, 86),
            (&PIE, 103),
            (&JUG, 121),
            (&LOAF, 131),
        ],
    }
}

/// A long table laid for the whole town. People sit behind it and before it.
pub fn feast_table(tiles: u8) -> Canvas {
    let mut c = Canvas::new(i32::from(tiles) * TILE + 4, 38);
    let (top, deep, w) = (10, 15, c.w);
    for x in [6, w - 10] {
        c.rect(x, 26, 4, 11, WOOD[1]);
        c.rect(x, 26, 1, 11, WOOD[0]);
    }
    // The cloth: its top, and what hangs over the front.
    c.rect(1, top, w - 2, deep, CREAM);
    c.rect(1, top + deep, w - 2, 6, CREAM_SHADE);
    for x in (1..w - 1).step_by(8) {
        c.rect(x + 2, top + deep + 6, 5, 1, CREAM_SHADE);
        c.rect(x + 7, top + deep + 1, 1, 5, hex(0xcdb78f));
    }
    // A red runner down the middle.
    c.rect(1, top + 5, w - 2, 5, RED[0]);
    c.rect(1, top + 9, w - 2, 1, RED[1]);
    outline(&mut c);
    // Plates along both sides.
    for x in (8..w - 10).step_by(18) {
        for y in [top + 1, top + 11] {
            c.rect(x, y, 6, 3, hex(0xb9c9d4));
            c.rect(x + 1, y, 4, 2, hex(0xf4f8fa));
        }
    }
    let feet = top + 13;
    for &(rows, x) in dishes(tiles) {
        grid(&mut c, x, feet - rows.len() as i32, rows, dish);
    }
    c
}

const KING: [&str; 13] = [
    "..y.y.y..",
    "..yyyyy..",
    "..ooooo..",
    ".osssSSo.",
    ".oesseSo.",
    ".osssSSo.",
    ".owwwwwo.",
    "..owwwo..",
    ".oorrroo.",
    "osorrRoso",
    ".oorrroo.",
    "..orrro..",
    "..orrro..",
];
const DRAGON: [&str; 13] = [
    ".....oo.oo...",
    "....ogoogo...",
    "..oogggggoo..",
    ".oGGegggggo..",
    "oGGGGgggggoy.",
    "owowoogggoyo.",
    ".ooooogggooy.",
    "..oYYogggoyo.",
    "..oYYYogggoo.",
    ".ooYYYogggo..",
    ".ogoYYogggo..",
    "..ooYYogggo..",
    "...oYYogggo..",
];

fn doll(ch: char) -> Option<Rgb> {
    match ch {
        's' => Some(hex(0xf2c49a)),
        'S' => Some(hex(0xd99a70)),
        'e' => Some(O),
        _ => dish(ch),
    }
}

/// The king and the dragon by themselves.
pub fn puppets() -> Canvas {
    let mut c = Canvas::new(23, 13);
    grid(&mut c, 0, 0, &KING, doll);
    grid(&mut c, 10, 0, &DRAGON, doll);
    c
}

/// Rockets in a crate, ready for the evening.
pub fn rockets() -> Canvas {
    let mut c = Canvas::new(38, 42);
    for (x, y, [lit, dark]) in [(3, 9, TEAL), (24, 7, GOLD), (13, 3, RED)] {
        // The nose, the paper with its bands, and the stick below.
        for k in 0..5 {
            c.rect(
                x + 4 - k,
                y + k,
                2 + 2 * k,
                1,
                if k < 2 { CREAM } else { lit },
            );
        }
        c.rect(x + 1, y + 5, 8, 17, CREAM);
        c.rect(x + 7, y + 5, 2, 17, CREAM_SHADE);
        for band in [6, 12, 18] {
            c.rect(x + 1, y + band, 8, 3, lit);
            c.rect(x + 7, y + band, 2, 3, dark);
        }
        c.rect(x + 4, y + 22, 2, 14, WOOD[1]);
    }
    outline(&mut c);
    c.rect(1, 28, 36, 14, O);
    c.rect(2, 29, 34, 12, WOOD[1]);
    for y in [29, 35] {
        c.rect(2, y, 34, 2, WOOD[0]);
        c.rect(2, y + 5, 34, 1, WOOD[2]);
    }
    for x in [5, 31] {
        c.rect(x, 29, 2, 12, WOOD[2]);
    }
    c
}

/// The puppet troupe's stage: a striped booth with the show in its window.
pub fn puppet_booth() -> Canvas {
    let mut c = Canvas::new(62, 78);
    // The booth's cloth, in stripes, darker toward its right.
    for y in 14..76 {
        for x in 4..58 {
            let red = (x - 4) / 6 % 2 == 0;
            let col = match (red, x > 45) {
                (true, false) => RED[0],
                (true, true) => RED[1],
                (false, false) => CREAM,
                (false, true) => CREAM_SHADE,
            };
            c.put(x, y, col);
        }
    }
    // The roof, up to a point, with a flag on it.
    for k in 0..12 {
        let half = 5 + k * 2;
        let y = 6 + k;
        for x in 31 - half..31 + half {
            let lit = x < 31 + half / 2;
            c.put(x, y, if lit { TEAL[0] } else { TEAL[1] });
        }
    }
    for i in 0..9 {
        let x = 4 + i * 6;
        c.rect(x, 18, 6, 2, TEAL[1]);
        c.rect(x + 1, 20, 4, 1, TEAL[1]);
    }
    c.rect(30, 0, 1, 7, WOOD[1]);
    outline(&mut c);
    grid(&mut c, 31, 0, &["yyyy.", "yyyyy", "yyyy.", "yy..."], dish);
    // The window: a painted night over hills.
    c.rect(10, 23, 42, 28, O);
    c.rect(11, 24, 40, 26, hex(0x46588f));
    c.rect(11, 38, 40, 12, hex(0x5a6ca4));
    for (x, y) in [(20, 27), (27, 30), (35, 26), (41, 31), (31, 35)] {
        c.put(x, y, hex(0xffe9a0));
    }
    for x in 11..51 {
        let hill = 5.0 + 3.0 * ((x as f32) * 0.23).sin();
        let h = hill.round() as i32;
        c.rect(x, 50 - h, 1, h, hex(0x4f8a5a));
    }
    grid(&mut c, 18, 35, &KING, doll);
    grid(&mut c, 30, 35, &DRAGON, doll);
    // The ledge they stand behind, and curtains drawn aside.
    c.rect(8, 48, 46, 5, O);
    c.rect(9, 49, 44, 3, WOOD[0]);
    c.rect(9, 51, 44, 1, WOOD[2]);
    for k in 0..24 {
        let wide = 7 - (k / 6).min(3) + i32::from(k > 20);
        for (x, inner) in [(11, 1), (50, -1)] {
            for i in 0..wide {
                let fold = i % 3 == 2;
                let col = if fold { GOLD[1] } else { GOLD[0] };
                c.put(x + i * inner, 24 + k, col);
            }
            c.put(x + wide * inner, 24 + k, O);
        }
    }
    // A star on the front.
    let star = [
        "...y...", "...y...", "yyyyyyy", ".yyyyy.", ".yyyyy.", ".yy.yy.", "y.....y",
    ];
    c.disc(31, 63, 7, O);
    c.disc(31, 63, 6, TEAL[1]);
    grid(&mut c, 28, 60, &star, dish);
    c
}

/// How a firework opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Burst {
    /// A full ball of sparks.
    Bloom,
    /// One round of them.
    Ring,
    /// Long trails that droop.
    Willow,
}

/// A firework `age` (0 to 1) after it opened, up to `r` wide each way.
/// It opens fast, slows, and fades.
pub fn firework(b: Burst, r: i32, colors: [Rgb; 2], age: f32) -> Canvas {
    let mut c = Canvas::new(2 * r + 3, 2 * r + 3);
    let mid = r + 1;
    let age = age.clamp(0.0, 1.0);
    let open = 1.0 - (1.0 - age).powi(3);
    let left = (1.4 * (1.0 - age)).min(1.0);
    let rounds: &[(f32, i32, usize)] = match b {
        Burst::Bloom => &[(1.0, 28, 0), (0.74, 22, 1), (0.48, 14, 0), (0.22, 7, 1)],
        Burst::Ring => &[(0.95, 26, 0), (0.6, 14, 1), (0.2, 6, 0)],
        Burst::Willow => &[(0.95, 18, 0), (0.62, 12, 1), (0.3, 7, 0)],
    };
    let trail = match b {
        Burst::Bloom => 0.24,
        Burst::Ring => 0.08,
        Burst::Willow => 0.75,
    };
    for &(far, n, col) in rounds {
        for i in 0..n {
            let a = (i as f32 + far) / n as f32 * std::f32::consts::TAU;
            let steps = (trail * far * r as f32).ceil().max(1.0) as i32;
            for k in 0..=steps {
                let back = k as f32 / steps as f32;
                let d = far * open * r as f32 * (1.0 - trail * back);
                let fall = match b {
                    Burst::Willow => (d / r as f32).powi(2) * 0.45 * r as f32 * open,
                    _ => 0.0,
                };
                let x = mid + (a.cos() * d).round() as i32;
                let y = mid + (a.sin() * d * 0.92 + fall).round() as i32;
                let shine = left * (1.0 - 0.8 * back);
                c.blend(x, y, colors[col], shine);
                if k == 0 {
                    // The spark at the tip, hotter than its trail.
                    c.blend(x, y, hex(0xfffbe6), shine * 0.7);
                    c.blend(x + 1, y, colors[col], shine * 0.8);
                    c.blend(x, y + 1, colors[col], shine * 0.8);
                }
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
            feast_table(9),
            puppet_booth(),
            puppets(),
            rockets(),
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
    fn hand_drawn_pieces_have_even_rows() {
        let all: [&[&str]; 8] = [&ROAST, &LOAF, &FRUIT, &PIE, &JUG, &CANDLES, &KING, &DRAGON];
        for rows in all {
            assert!(rows.iter().all(|r| r.len() == rows[0].len()), "{rows:?}");
        }
    }

    #[test]
    fn fireworks_open_and_fade() {
        let colors = [GOLD[0], RED[0]];
        for b in [Burst::Bloom, Burst::Ring, Burst::Willow] {
            let at = |age| firework(b, 40, colors, age);
            let wide = |c: &Canvas| {
                let on = |x: i32| (0..c.h).any(|y| c.get(x, y).is_some_and(|p| p[3] > 0));
                (0..c.w).filter(|&x| on(x)).count()
            };
            let light = |c: &Canvas| c.rgba().chunks(4).map(|p| u64::from(p[3])).sum::<u64>();
            assert!(wide(&at(0.1)) < wide(&at(0.5)), "{b:?} opens");
            assert!(light(&at(0.9)) < light(&at(0.4)), "{b:?} fades");
            assert_eq!(light(&at(1.0)), 0, "{b:?} is gone");
        }
    }

    #[test]
    fn a_table_is_as_long_as_its_tiles_and_laid_from_end_to_end() {
        for tiles in [3, 5, 7, 9] {
            let c = feast_table(tiles);
            assert_eq!(c.w, i32::from(tiles) * TILE + 4);
            let cloth = |x: i32| c.rgb(x, 18);
            assert_ne!(cloth(c.w / 2), cloth(3), "something stands on it");
        }
        assert_ne!(feast_table(5).rgba(), feast_table(7).rgba());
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
