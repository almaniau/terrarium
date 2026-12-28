//! The year on the land: what grass, trees, and snow look like on each day.
//! Every color is set for the middle of each month and drifts between those,
//! so no day looks much unlike the one before. In it are a few short windows:
//! blossom with petals in the air, mushrooms, a first dusting before the snow
//! settles, a thaw, and lights on some firs around the end of December.
//!
//! The sim keeps its four seasons; this only dresses them.

use terrarium_core::time::{Hemisphere, Season, season_of};
use terrarium_core::{SimConfig, SimState, World};

use super::canvas::{Canvas, Rgb, hex};
use super::kit::{O, Species, Stage, TREE_LOOKS, hash, tree_seed};
use crate::render::paint::{GROVE, Stand};

/// Days in the year that is drawn: the 29th of February looks like the 28th.
const YEAR: i32 = 365;

/// The day of the year (0 to 364) of a date in a year without a leap day.
const fn date(month: u32, day: u32) -> i32 {
    const BEFORE: [i32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let last = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month as usize - 1];
    let day = if day > last { last } else { day };
    BEFORE[month as usize - 1] + day as i32 - 1
}

/// What the land looks like on one day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Look {
    /// The day of the northern year: the south is half a year ahead.
    day: i32,
    /// Whether some firs have lights on them.
    pub lights: bool,
}

impl Look {
    pub fn on(month: u32, day: u32, half: Hemisphere) -> Look {
        let own = date(month, day);
        let north = match half {
            Hemisphere::North => month,
            Hemisphere::South => (month + 5) % 12 + 1,
        };
        Look {
            day: date(north, day),
            // The end of the year is the same day everywhere.
            lights: own >= date(12, 10) || own <= date(1, 5),
        }
    }

    /// Today, in town.
    pub fn today(sim: &SimState, cfg: &SimConfig) -> Look {
        let d = sim.calendar(cfg).date;
        Look::on(d.month, d.day, sim.clock.hemisphere)
    }

    /// The season the sim has on this day.
    pub fn season(self) -> Season {
        let month = (1..=12).rev().find(|&m| date(m, 1) <= self.day);
        season_of(month.unwrap_or(1), Hemisphere::North)
    }

    /// How deep the snow lies: below 0 there is none, 1 covers nearly all of
    /// the ground, and from [`WHOLE`] on none of it shows.
    pub fn snow(self) -> f32 {
        let keys = &SNOW;
        let (a, b, part) = between(keys, |k| k.0, self.day);
        a.1 + (b.1 - a.1) * part
    }

    /// Whether any snow lies.
    pub fn white(self) -> bool {
        self.snow() > NONE
    }

    /// How wintry what does not turn white is (paths, water), 0 to 1.
    pub fn cold(self) -> f32 {
        self.snow().clamp(0.0, 1.0)
    }

    /// How much of the open ground is white from afar, 0 to 1.
    pub fn cover(self) -> f32 {
        (self.snow() / 1.07).clamp(0.0, 1.0)
    }

    /// Open ground without snow: its three tones, and its tufts.
    pub fn ground(self) -> [Rgb; 4] {
        blend(&GROUND, self.day)
    }

    /// The season whose pattern open ground has where no snow lies.
    pub fn bare(self) -> Season {
        match self.season() {
            Season::Winter if self.day > YEAR / 2 => Season::Autumn,
            Season::Winter => Season::Spring,
            other => other,
        }
    }

    /// What worn earth looks like.
    pub fn path(self) -> Rgb {
        let [own] = blend(&PATH, self.day);
        mix(own, hex(0xb9aa9a), self.cold())
    }

    /// Out of a hundred: how many of the flowers of a summer meadow bloom.
    pub fn flowers(self) -> u32 {
        amount(&FLOWERS, self.day)
    }

    /// Out of a thousand: how many places in the woods have mushrooms.
    pub fn mushrooms(self) -> u32 {
        amount(&MUSHROOMS, self.day)
    }

    /// The leaves of the blossom tree from the shop, pink all year.
    pub fn pinks(self) -> [Rgb; 5] {
        blend(&PINKS, self.day)
    }

    /// How many apples a fruit tree bears.
    pub fn apples(self) -> usize {
        amount(&APPLES, self.day) as usize
    }
}

/// The middle day of a season.
impl From<Season> for Look {
    fn from(s: Season) -> Look {
        let month = match s {
            Season::Spring => 4,
            Season::Summer => 7,
            Season::Autumn => 10,
            Season::Winter => 1,
        };
        Look::on(month, 14, Hemisphere::North)
    }
}

/// No snow at all, and snow that nothing shows through ([`Look::snow`]).
pub const NONE: f32 = -0.3;
pub const WHOLE: f32 = 1.3;

/// The first snow only dusts the ground, for about a week.
const SNOW: [(i32, f32); 10] = [
    (date(2, 8), WHOLE),
    (date(2, 14), 0.98),
    (date(2, 20), 0.90),
    (date(2, 27), 0.55),
    (date(3, 6), NONE),
    (date(11, 30), NONE),
    (date(12, 1), 0.20),
    (date(12, 3), 0.64),
    (date(12, 7), 0.70),
    (date(12, 12), WHOLE),
];

const GROUND: [(i32, [u32; 4]); 12] = [
    (date(1, 15), [0xb0ae8c, 0xb9b696, 0xc2bfa0, 0xb8a47a]),
    (date(2, 20), [0xa9b58a, 0xb3be94, 0xbdc79f, 0xa3a36c]),
    (date(3, 14), [0x93a961, 0xa3b66c, 0xb4c57d, 0x7a8f4e]),
    (date(4, 14), [0x79b85a, 0x89c565, 0x9cd374, 0x64a350]),
    (date(5, 14), [0x6db355, 0x7bc05f, 0x8bcc6a, 0x579a4a]),
    (date(6, 14), [0x68ad54, 0x75b95c, 0x84c566, 0x549449]),
    (date(7, 14), [0x6cab55, 0x78b75d, 0x86c366, 0x5a964c]),
    (date(8, 14), [0x7aac50, 0x88b85a, 0x98c465, 0x66944a]),
    (date(9, 14), [0x8ea854, 0x9cb45e, 0xacc06a, 0x778f49]),
    (date(10, 14), [0xaea352, 0xbaae5e, 0xc6b96b, 0x968a48]),
    (date(11, 14), [0x9f9556, 0xaca162, 0xb9ae70, 0x827748]),
    (date(12, 5), [0xb0ae8c, 0xb9b696, 0xc2bfa0, 0xb8a47a]),
];

const PATH: [(i32, [u32; 1]); 3] = [
    (date(4, 14), [0xecd6aa]),
    (date(7, 14), [0xe2c597]),
    (date(10, 14), [0xecd2a4]),
];

const PINKS: [(i32, [u32; 5]); 3] = [
    (
        date(4, 14),
        [0x9c4a78, 0xd9749f, 0xf4a6c8, 0xfbd0e0, 0xfff2f6],
    ),
    (
        date(7, 14),
        [0x7c4a6c, 0xb0688f, 0xc47b9f, 0xd78fb0, 0xeab4c8],
    ),
    (
        date(10, 14),
        [0x7a2f44, 0xb04660, 0xd8687a, 0xf09498, 0xfcc4bc],
    ),
];

const FLOWERS: [(i32, u32); 12] = [
    (date(2, 10), 0),
    (date(2, 20), 22),
    (date(3, 14), 45),
    (date(4, 14), 80),
    (date(5, 14), 130),
    (date(6, 14), 100),
    (date(7, 14), 100),
    (date(8, 14), 75),
    (date(9, 14), 40),
    (date(10, 14), 12),
    (date(11, 10), 0),
    (date(12, 31), 0),
];

const MUSHROOMS: [(i32, u32); 9] = [
    (date(2, 28), 0),
    (date(3, 20), 30),
    (date(5, 14), 30),
    (date(7, 14), 70),
    (date(9, 1), 110),
    (date(10, 8), 420),
    (date(10, 22), 420),
    (date(11, 14), 150),
    (date(12, 1), 0),
];

const APPLES: [(i32, u32); 4] = [
    (date(6, 10), 0),
    (date(7, 10), 5),
    (date(10, 5), 5),
    (date(10, 25), 0),
];

/// The two of `keys` that `day` lies between, around the turn of the year,
/// and how far it is from the first to the second.
fn between<T>(keys: &[T], of: impl Fn(&T) -> i32, day: i32) -> (&T, &T, f32) {
    let after = keys.iter().position(|k| of(k) > day).unwrap_or(0);
    let (a, b) = (&keys[(after + keys.len() - 1) % keys.len()], &keys[after]);
    let span = (of(b) - of(a)).rem_euclid(YEAR).max(1);
    let past = (day - of(a)).rem_euclid(YEAR);
    (a, b, past as f32 / span as f32)
}

fn blend<const N: usize>(keys: &[(i32, [u32; N])], day: i32) -> [Rgb; N] {
    let (a, b, part) = between(keys, |k| k.0, day);
    std::array::from_fn(|i| mix(hex(a.1[i]), hex(b.1[i]), part))
}

fn amount(keys: &[(i32, u32)], day: i32) -> u32 {
    let (a, b, part) = between(keys, |k| k.0, day);
    (a.1 as f32 + (b.1 as f32 - a.1 as f32) * part).round() as u32
}

/// `a` with `part` of `b` in it.
pub fn mix(a: Rgb, b: Rgb, part: f32) -> Rgb {
    let at = |i: usize| f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * part;
    [0, 1, 2].map(|i| at(i).round() as u8)
}

/// Up from 0 at `from` to 1 at `to`, and on at 1.
fn rise(day: i32, from: i32, to: i32) -> f32 {
    ((day - from) as f32 / (to - from) as f32).clamp(0.0, 1.0)
}

/// What a broadleaf tree wears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crown {
    /// Its leaves, dark edge to highlight.
    pub leaves: [Rgb; 5],
    /// How much of the crown they cover, 0 (bare twigs) to 1.
    pub full: f32,
    /// How much of the leaves is blossom, 0 to 1, and its colors.
    pub bloom: f32,
    pub blossom: [Rgb; 5],
    /// How much snow lies along the top of its twigs, 0 to 1.
    pub snow: f32,
    pub apples: usize,
}

const BLOSSOM: [u32; 5] = [0xa8587c, 0xdc86a8, 0xf0a6c2, 0xf9c8d8, 0xfdeaf0];
/// The first green of the year.
const BUDS: [u32; 5] = [0x486e36, 0x7fae50, 0x9cc45e, 0xb8d876, 0xd8ee9a];

/// A birch's leaves through the year.
const BIRCH: [(i32, [u32; 5]); 9] = [
    (date(3, 14), BUDS),
    (
        date(4, 14),
        [0x44703a, 0x7aa64c, 0x9cc65e, 0xbcdc74, 0xe0f0a0],
    ),
    (
        date(5, 14),
        [0x46743e, 0x62944c, 0x80b45c, 0xa2cc6c, 0xd0e894],
    ),
    (
        date(6, 14),
        [0x426f3c, 0x5e8f4a, 0x7bae59, 0x9dc869, 0xcae48f],
    ),
    (
        date(7, 14),
        [0x3f6a3a, 0x5a8a48, 0x76a856, 0x98c466, 0xc4e08a],
    ),
    (
        date(8, 14),
        [0x4a6a36, 0x688a42, 0x86a64e, 0xa6c05e, 0xcedc82],
    ),
    (
        date(9, 14),
        [0x6a6a30, 0x94923c, 0xb8b04a, 0xd2c85e, 0xece68c],
    ),
    (
        date(10, 14),
        [0x7a5a22, 0xc0942a, 0xe4b83c, 0xf4d25c, 0xfff0a0],
    ),
    (
        date(11, 14),
        [0x7a4f2a, 0xa87c34, 0xc89a3c, 0xdcb860, 0xf0d890],
    ),
];

/// The other broadleaf trees' leaves until the end of summer, and then for
/// each of three kinds of autumn.
const GREEN: [(i32, [u32; 5]); 6] = [
    (date(3, 14), BUDS),
    (
        date(4, 14),
        [0x3c6a34, 0x68a248, 0x88c05a, 0xa8d66e, 0xd2ee98],
    ),
    (
        date(5, 14),
        [0x3a6a3a, 0x4f8f48, 0x64ad58, 0x86c86a, 0xb4e08a],
    ),
    (
        date(6, 14),
        [0x34623a, 0x478546, 0x59a455, 0x79c064, 0xa9da7c],
    ),
    (
        date(7, 14),
        [0x2f5a3a, 0x3f7a45, 0x4f9a52, 0x6db85e, 0x9fd46e],
    ),
    (
        date(8, 14),
        [0x34583a, 0x497640, 0x5f924a, 0x7dac56, 0xaac86a],
    ),
];
const TURNING: [[(i32, [u32; 5]); 3]; 3] = [
    [
        (
            date(9, 14),
            [0x44582e, 0x64783a, 0x829448, 0xa0ac56, 0xc6c872],
        ),
        (
            date(10, 14),
            [0x7a3a2a, 0xb85a2e, 0xd9822e, 0xf0a640, 0xffd070],
        ),
        (
            date(11, 14),
            [0x54262a, 0x823430, 0xa04638, 0xba6048, 0xd68a66],
        ),
    ],
    [
        (
            date(9, 14),
            [0x5e5a2c, 0x868038, 0xa89c46, 0xc4b656, 0xe2d47c],
        ),
        (
            date(10, 14),
            [0x6a4a2a, 0xb08a2a, 0xd8b040, 0xecc85a, 0xfff0a0],
        ),
        (
            date(11, 14),
            [0x5a3028, 0x86482c, 0xa46236, 0xbe7e48, 0xd8a468],
        ),
    ],
    [
        (
            date(9, 14),
            [0x3c5a36, 0x567a40, 0x70944a, 0x8eac58, 0xb6c874],
        ),
        (
            date(10, 14),
            [0x7a3226, 0xb44a2c, 0xd2662e, 0xe88a42, 0xfab872],
        ),
        (
            date(11, 14),
            [0x4c2a2c, 0x70403a, 0x8c5644, 0xa67056, 0xc49676],
        ),
    ],
];

/// Whether this tree is one that blossoms: every fruit tree, and one look in
/// three of the oaks.
fn blooms(species: Species, seed: u64) -> bool {
    species == Species::Fruit || (species == Species::Oak && seed.is_multiple_of(3))
}

/// What a broadleaf tree wears on this day. Trees of other looks are a few
/// days early or late.
pub fn crown(species: Species, seed: u64, look: Look) -> Crown {
    let kind = (seed % 3) as usize;
    let (day, late) = (look.day, kind as i32 * 4);
    let leaves = if species == Species::Birch {
        blend(&BIRCH, day)
    } else {
        let all: Vec<_> = GREEN.iter().chain(&TURNING[kind]).copied().collect();
        blend(&all, day)
    };
    let (sprouts, falls) = match species {
        Species::Birch => (date(3, 6), (date(10, 20), date(11, 14))),
        _ => (date(3, 8), (date(11, 6), date(11, 26))),
    };
    let out = rise(day, sprouts + late, sprouts + late + 24);
    let down = rise(day, falls.0 + late, falls.1 + late);
    let bloom = rise(day, date(4, 2), date(4, 8)) - rise(day, date(4, 18), date(4, 25));
    Crown {
        leaves,
        full: out - down,
        bloom: if blooms(species, seed) { bloom } else { 0.0 },
        blossom: BLOSSOM.map(hex),
        snow: (look.snow() - 0.1).clamp(0.0, 1.0),
        apples: if species == Species::Fruit {
            look.apples()
        } else {
            0
        },
    }
}

/// What comes down from a tree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fallen {
    /// How many petals or leaves lie about its foot.
    pub lies: u32,
    /// How many are in the air at a time, on one tree in `of`.
    pub air: u32,
    pub of: u32,
    pub colors: [Rgb; 3],
}

/// What falls from every tree of the woods on one day, by `Stand::look`.
#[derive(Clone, Debug)]
pub struct Falling([Option<Fallen>; GROVE.len() * TREE_LOOKS]);

impl Falling {
    pub fn on(look: Look) -> Falling {
        Falling(std::array::from_fn(|tree| fallen(tree, look)))
    }

    pub fn from(&self, tree: usize) -> Option<&Fallen> {
        self.0.get(tree)?.as_ref()
    }

    /// The most that is in the air from one tree.
    pub fn most(&self) -> u32 {
        self.0.iter().flatten().map(|f| f.air).max().unwrap_or(0)
    }
}

/// The petals or leaves of a tree of the woods (`Stand::look`) on this day.
fn fallen(tree: usize, look: Look) -> Option<Fallen> {
    let species = GROVE[tree / TREE_LOOKS];
    if species == Species::Pine {
        return None;
    }
    let seed = tree_seed(species, tree % TREE_LOOKS);
    let c = crown(species, seed, look);
    let day = look.day;
    let share = |most: u32, part: f32| (most as f32 * part).round() as u32;
    if (date(4, 1)..date(5, 7)).contains(&day) {
        let part = rise(day, date(4, 6), date(4, 14)) - rise(day, date(4, 24), date(5, 6));
        let some = Fallen {
            lies: share(26, part),
            air: share(3, c.bloom),
            of: 1,
            colors: [hex(0xf6b4cc), hex(0xfbd6e2), hex(0xe88fb0)],
        };
        return blooms(species, seed).then_some(some);
    }
    if day < date(9, 1) && day > date(1, 31) {
        return None;
    }
    // They lie until the snow has covered them.
    let gone = if day < date(9, 1) {
        1.0
    } else {
        rise(day, date(12, 1), date(12, 8))
    };
    let from = date(9, if species == Species::Birch { 6 } else { 20 });
    let part = rise(day, from, date(11, 10)) - gone;
    let turned = rise(day, from, from + 10) > 0.0 && c.full > 0.02;
    let some = Fallen {
        lies: share(28, part),
        air: u32::from(turned),
        of: if c.full < 0.98 { 2 } else { 3 },
        colors: [c.leaves[2], c.leaves[3], c.leaves[1]],
    };
    (some.lies > 0 || some.air > 0).then_some(some)
}

/// Petals or leaves lying about the foot of a tree, on a window from
/// (`x0`, `y0`), wherever something `lies` there.
pub fn litter(
    c: &mut Canvas,
    s: &Stand,
    falling: &Falling,
    x0: i32,
    y0: i32,
    lies: impl Fn(i32, i32) -> bool,
) {
    let Some(f) = falling.from(s.look).filter(|_| s.stage == Stage::Full) else {
        return;
    };
    for i in 0..f.lies as i32 {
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
            let col = f.colors[(r >> 20) as usize % 3];
            c.put(x - x0, y - y0, col);
            if !(r >> 24).is_multiple_of(3) {
                c.put(x + 1 - x0, y - y0, col);
            }
        }
    }
}

/// Colors of the lights on firs: mostly warm.
pub const BULBS: [Rgb; 4] = [hex(0xffd45f), hex(0xff6b57), hex(0x6fd0ff), hex(0xffd460)];

/// How far from the fire firs have lights, in tiles.
pub const LIT_RADIUS: u32 = 26;

/// Whether a tree is a fir with lights on it: some of those near town.
pub fn lit(world: &World, town: Option<u32>, look: Look, s: &Stand) -> bool {
    look.lights
        && s.look / TREE_LOOKS == 2
        && s.stage == Stage::Full
        && hash(s.tile as i32, 7, 0x1167).is_multiple_of(2)
        && town.is_some_and(|c| {
            let ((ax, ay), (bx, by)) = (world.xy(c as usize), world.xy(s.tile as usize));
            ax.abs_diff(bx).max(ay.abs_diff(by)) <= LIT_RADIUS
        })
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::kit::{self, bake_tree};

    const NORTH: Hemisphere = Hemisphere::North;
    const LEAFY: [Species; 3] = [Species::Oak, Species::Birch, Species::Fruit];

    /// Every day of the year, and the day after it.
    fn days() -> Vec<(u32, u32, Look)> {
        let long = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        (1..=12)
            .flat_map(|m| (1..=long[m as usize - 1]).map(move |d| (m, d, Look::on(m, d, NORTH))))
            .collect()
    }

    fn pairs() -> Vec<((u32, u32), Look, Look)> {
        let all = days();
        let next = |i: usize| all[(i + 1) % all.len()].2;
        all.iter()
            .enumerate()
            .map(|(i, &(m, d, a))| ((m, d), a, next(i)))
            .collect()
    }

    fn apart(a: Rgb, b: Rgb) -> i32 {
        (0..3)
            .map(|i| (i32::from(a[i]) - i32::from(b[i])).abs())
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn the_look_keeps_the_seasons_of_the_sim_in_both_halves_of_the_world() {
        for half in [NORTH, Hemisphere::South] {
            for m in 1..=12 {
                for d in [1, 14, 28, 29, 30, 31] {
                    let look = Look::on(m, d, half);
                    assert_eq!(look.season(), season_of(m, half), "{half:?} {m}/{d}");
                }
            }
        }
        for s in [
            Season::Spring,
            Season::Summer,
            Season::Autumn,
            Season::Winter,
        ] {
            assert_eq!(Look::from(s).season(), s);
        }
    }

    #[test]
    fn every_month_has_a_look_of_its_own() {
        let on = |m: u32| Look::on(m, 14, NORTH);
        for m in 1..=12 {
            let (a, b) = (on(m), on(m % 12 + 1));
            let ground = apart(kit::palette(a).grass[1], kit::palette(b).grass[1]);
            let crown = |l| crown(Species::Birch, 1, l);
            let leaves = apart(crown(a).leaves[2], crown(b).leaves[2]);
            let full = (crown(a).full - crown(b).full).abs();
            let snow = (a.snow() - b.snow()).abs();
            assert!(
                ground >= 3 || leaves >= 3 || full > 0.2 || snow > 0.2,
                "{m} looks like the month after it"
            );
        }
    }

    #[test]
    fn grass_and_leaves_drift_and_never_jump_overnight() {
        for (day, a, b) in pairs() {
            for (x, y) in a.ground().into_iter().zip(b.ground()) {
                assert!(apart(x, y) <= 4, "{day:?}: the ground jumps");
            }
            assert!(apart(a.path(), b.path()) <= 24, "{day:?}: paths jump");
            for sp in LEAFY {
                for look in 0..TREE_LOOKS {
                    let seed = tree_seed(sp, look);
                    let (p, q) = (crown(sp, seed, a), crown(sp, seed, b));
                    // Bare twigs show no leaves to change color.
                    let shows = p.full.max(q.full) > 0.0;
                    let far = (0..5).map(|i| apart(p.leaves[i], q.leaves[i]));
                    let far = far.max().unwrap_or(0);
                    assert!(!shows || far <= 6, "{day:?} {sp:?} {look}: {far}");
                    assert!((p.full - q.full).abs() <= 0.08, "{day:?} {sp:?} {look}");
                    assert!((p.bloom - q.bloom).abs() <= 0.21, "{day:?} {sp:?} {look}");
                }
            }
        }
    }

    #[test]
    fn a_crown_thins_out_leaf_by_leaf() {
        for sp in LEAFY {
            let seed = tree_seed(sp, 1);
            for (day, a, b) in pairs() {
                let (p, q) = (
                    bake_tree(sp, a, Stage::Full, seed).canopy,
                    bake_tree(sp, b, Stage::Full, seed).canopy,
                );
                let at = (0..p.h).flat_map(|y| (0..p.w).map(move |x| (x, y)));
                let all = at
                    .clone()
                    .filter(|&(x, y)| p.get(x, y).is_some_and(|c| c[3] > 0));
                let all = all.count().max(1);
                let other = |&(x, y): &(i32, i32)| {
                    let (a, b) = (p.get(x, y).unwrap_or([0; 4]), q.get(x, y).unwrap_or([0; 4]));
                    (a[3] > 0) != (b[3] > 0) || apart([a[0], a[1], a[2]], [b[0], b[1], b[2]]) > 14
                };
                let n = at.filter(other).count();
                assert!(n * 100 <= all * 24, "{day:?} {sp:?}: {n} of {all} change");
            }
        }
    }

    #[test]
    fn snow_dusts_the_ground_settles_and_thaws() {
        let snow = |m, d| Look::on(m, d, NORTH).snow();
        assert!(!Look::on(11, 30, NORTH).white());
        assert!((0.1..0.9).contains(&snow(12, 1)));
        assert!((0.5..0.8).contains(&snow(12, 5)), "only a dusting");
        for (m, d) in [(12, 12), (12, 31), (1, 1), (1, 20), (2, 8)] {
            assert!(snow(m, d) >= WHOLE, "{m}/{d}");
        }
        assert!((0.8..WHOLE).contains(&snow(2, 18)), "the thaw begins");
        assert!(!Look::on(3, 6, NORTH).white());
        for (day, a, b) in pairs() {
            let (p, q) = (a.snow(), b.snow());
            // Snow may come overnight, but it only melts bit by bit.
            assert!(q - p <= 0.51 && p - q <= 0.15, "{day:?}: {p} to {q}");
        }
    }

    #[test]
    fn blossom_lasts_about_ten_days() {
        let seed = tree_seed(Species::Fruit, 0);
        let of = |l: Look| crown(Species::Fruit, seed, l).bloom;
        let full: Vec<_> = days().into_iter().filter(|d| of(d.2) >= 0.99).collect();
        assert!((9..=13).contains(&full.len()), "{} days", full.len());
        assert!(full.iter().all(|d| d.0 == 4));
        let some = days().into_iter().filter(|d| of(d.2) > 0.0).count();
        assert!(some <= 24, "{some} days");
        // In the south it is October.
        assert!(of(Look::on(10, 12, Hemisphere::South)) >= 0.99);
        assert_eq!(of(Look::on(4, 12, Hemisphere::South)), 0.0);
        // Only then are petals in the air, and only from trees that blossom.
        for (m, d, look) in days() {
            for tree in 0..4 * TREE_LOOKS {
                let petals = fallen(tree, look).filter(|f| m < 6 && f.air > 0);
                assert!(petals.is_none() || (m == 4 && (3..=25).contains(&d)));
                assert!(tree / TREE_LOOKS != 2 || petals.is_none(), "a pine's");
            }
        }
        let april = Look::on(4, 14, NORTH);
        let n = (0..4 * TREE_LOOKS).filter(|&k| fallen(k, april).is_some());
        assert_eq!(n.count(), 4, "one oak in three, and every fruit tree");
    }

    #[test]
    fn firs_are_lit_around_the_end_of_december_all_over_the_world() {
        for half in [NORTH, Hemisphere::South] {
            for (m, d, _) in days() {
                let wants = (m == 12 && d >= 10) || (m == 1 && d <= 5);
                assert_eq!(Look::on(m, d, half).lights, wants, "{half:?} {m}/{d}");
            }
        }
        let fir = |l| bake_tree(Species::Pine, l, Stage::Full, tree_seed(Species::Pine, 0)).canopy;
        let mut c = fir(Look::on(12, 26, NORTH));
        let bulbs = |c: &Canvas| {
            let at = (0..c.h).flat_map(|y| (0..c.w).map(move |x| (x, y)));
            at.filter(|&(x, y)| BULBS.contains(&c.rgb(x, y))).count()
        };
        assert_eq!(bulbs(&c), 0);
        hang(&mut c);
        assert!((12..60).contains(&bulbs(&c)), "{} bulbs", bulbs(&c));
    }

    #[test]
    fn mushrooms_have_their_weeks_and_flowers_their_months() {
        let at = |m| Look::on(m, 14, NORTH);
        let most = (1..=12).max_by_key(|&m| at(m).mushrooms());
        assert_eq!(most, Some(10));
        assert!(at(10).mushrooms() >= 3 * at(8).mushrooms());
        assert_eq!((1..=12).max_by_key(|&m| at(m).flowers()), Some(5));
        for m in [12, 1] {
            assert_eq!((at(m).flowers(), at(m).mushrooms()), (0, 0));
        }
        assert!(at(2).flowers() > 0, "the first ones come in the thaw");
        assert!(at(8).apples() > 0 && at(12).apples() == 0);
    }

    #[test]
    fn leaves_turn_from_green_to_gold_to_red_brown_and_fall() {
        let on = |m| {
            crown(
                Species::Oak,
                tree_seed(Species::Oak, 2),
                Look::on(m, 14, NORTH),
            )
        };
        let [r, g, _] = on(7).leaves[2];
        assert!(g > r, "green in July");
        let [r, g, b] = on(10).leaves[2];
        assert!(r > g && g > b && r > 200, "gold or orange in October");
        let [r, g, _] = on(11).leaves[2];
        assert!(r < 190 && r > g + 60, "red-brown in November");
        for m in [12, 1, 2] {
            assert_eq!(on(m).full, 0.0, "bare in month {m}");
        }
        for m in 5..=10 {
            assert_eq!(on(m).full, 1.0, "in full leaf in month {m}");
        }
        assert!((0.05..0.6).contains(&on(3).full), "buds in March");
    }
}
