//! The small animals (W4), hand-placed pixel by pixel. All face right.

use terrarium_core::time::Season;

use super::canvas::{Canvas, Rgb, hex};
use super::kit::{Critter, O};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    /// Sitting, standing, or with wings folded.
    Rest,
    /// Pecking, claws raised, eyes shut.
    Busy,
    /// The two halves of a wing beat, a step, a tail stroke, or a glow.
    Up,
    Down,
}

pub struct CritterArt {
    pub canvas: Canvas,
    /// Where it touches what it stands on; the middle, for what flies.
    pub foot: (i32, i32),
}

/// The poses a critter has.
pub fn poses(c: Critter) -> &'static [Pose] {
    use Pose::*;
    match c {
        Critter::Butterfly => &[Rest, Up, Down],
        Critter::Dragonfly | Critter::Fish | Critter::Firefly => &[Up, Down],
        Critter::Bird | Critter::Crab => &[Rest, Busy, Up, Down],
        Critter::Owl => &[Rest, Busy, Up],
    }
}

/// How many colorings a critter comes in.
pub fn looks(c: Critter) -> u8 {
    match c {
        Critter::Butterfly => WINGS.len() as u8,
        Critter::Bird => BIRDS.len() as u8,
        Critter::Dragonfly => DRAGONS.len() as u8,
        _ => 1,
    }
}

/// Wing, its edge, and its spot.
const WINGS: [[Rgb; 3]; 4] = [
    [hex(0xf49ac1), hex(0x9c4a78), hex(0xfde3ee)],
    [hex(0xffc94a), hex(0xa8622a), hex(0xfff0b0)],
    [hex(0x86b8f0), hex(0x41619c), hex(0xe4f2ff)],
    [hex(0xfbf3e4), hex(0x927c78), hex(0xf0a860)],
];
/// Back, wing, breast, and its shade.
const BIRDS: [[Rgb; 4]; 3] = [
    [hex(0x9a6a4c), hex(0x6f4a3a), hex(0xea8650), hex(0xf6e3c4)],
    [hex(0x5d8fd0), hex(0x3e6299), hex(0xf6e6cc), hex(0xe0b890)],
    [hex(0xf2c53c), hex(0x8a6a3a), hex(0xfff0b4), hex(0xe6b060)],
];
/// Body, its bands, its wings, and their edge.
const DRAGONS: [[Rgb; 4]; 2] = [
    [hex(0x2f9a98), hex(0x1f5f6c), hex(0xe2f6f8), hex(0x4a7f94)],
    [hex(0xd8583e), hex(0x8e3038), hex(0xfbe9dc), hex(0x9a6258)],
];
const BEAK: Rgb = hex(0xf0a040);
const CRAB: [Rgb; 3] = [hex(0xe0603e), hex(0xf79a68), hex(0xa63c36)];
const FISH: Rgb = hex(0x23415e);
/// Feathers, wings, face and breast, and eyes.
const OWL: [Rgb; 4] = [hex(0xa8825a), hex(0x76563f), hex(0xf0dcb4), hex(0xffdf6e)];
const FIREFLY: [Rgb; 2] = [hex(0xfff3a0), hex(0x6a5a3c)];

const BUTTERFLY_UP: [&str; 6] = [
    ".xx...xx.", //
    "xwwxoxwwx", //
    "xwpwowpwx", //
    ".xwwowwx.", //
    ".xpwowpx.", //
    "..xx.xx..", //
];
const BUTTERFLY_DOWN: [&str; 6] = [
    "..x...x..", //
    ".xwxoxwx.", //
    ".xpwowpx.", //
    "..xwowx..", //
    "..xpopx..", //
    "...x.x...", //
];
const BUTTERFLY_REST: [&str; 6] = [
    ".xx...", //
    "xwwx.o", //
    "xwpwxo", //
    ".xwwo.", //
    ".xpwo.", //
    "..xx..", //
];
const BIRD_REST: [&str; 9] = [
    ".....ooo..",
    "....obbbo.",
    "....obbeok",
    "oo..obcco.",
    "obooddbcco",
    ".obddddcco",
    "..obddcso.",
    "...ooooo..",
    "....k.k...",
];
const BIRD_PUFFED: [&str; 10] = [
    "....oooo...",
    "...obbbbo..",
    "..obbbbeok.",
    "..obbbccco.",
    "o.obddccco.",
    "boobdddccco",
    "obobdddccco",
    ".oobbddcso.",
    "...oooooo..",
    "....k.k....",
];
const BIRD_PECK: [&str; 8] = [
    "oo.........",
    "oboooo.....",
    ".obdddoo...",
    "..obdddbbo.",
    "...occbbbbo",
    "....ooobebo",
    "....k.kook.",
    "....k.k.k..",
];
const BIRD_UP: [&str; 8] = [
    "....oo.......",
    "....oddo.....",
    "....odddo....",
    ".....oddooo..",
    "oo..obddbbeo.",
    "obbobbbbbbbok",
    ".ooocccccso..",
    "....oooooo...",
];
const BIRD_DOWN: [&str; 8] = [
    "........ooo..",
    "oo..ooobbbeo.",
    "obbobbbbbbbok",
    ".ooobddcccso.",
    "....odddooo..",
    "....oddo.....",
    "....odo......",
    ".....o.......",
];
const DRAGONFLY_UP: [&str; 7] = [
    "....xx..xx...",
    "....xgxxgx...",
    ".....xggggx..",
    "dtdtdtdttttee",
    ".....xggggx..",
    "....xgxxgx...",
    "....xx..xx...",
];
const DRAGONFLY_DOWN: [&str; 7] = [
    ".............",
    "....xxxxxx...",
    "...xggggggx..",
    "dtdtdtdttttee",
    "...xggggggx..",
    "....xxxxxx...",
    ".............",
];
const CRAB_REST: [&str; 7] = [
    "....e...e....",
    ".oo.ooooo.oo.",
    "orroohhhoorro",
    "orrorrrrrorro",
    ".ooorrrrrooo.",
    "..o.ossso.o..",
    ".o..o.o.o..o.",
];
const CRAB_CLAWS: [&str; 8] = [
    "orro.....orro",
    "orro.e.e.orro",
    ".oo.ooooo.oo.",
    "..ooohhhooo..",
    "...orrrrro...",
    "..oorrrrroo..",
    "..o.ossso.o..",
    ".o..o.o.o..o.",
];
const CRAB_STEP_A: [&str; 7] = [
    "....e...e....",
    ".oo.ooooo.oo.",
    "orroohhhoorro",
    "orrorrrrrorro",
    ".ooorrrrrooo.",
    ".o..ossso..o.",
    "o..o..o.o...o",
];
const CRAB_STEP_B: [&str; 7] = [
    "....e...e....",
    ".oo.ooooo.oo.",
    "orroohhhoorro",
    "orrorrrrrorro",
    ".ooorrrrrooo.",
    "..o.ossso.o..",
    "..o.o.o..o.o.",
];
const FISH_UP: [&str; 4] = [
    "f...ffffff..", //
    "fffffffffff.", //
    ".fffffffffff", //
    ".....fffff..", //
];
const FISH_DOWN: [&str; 4] = [
    "....ffffff..", //
    ".ffffffffff.", //
    "ffffffffffff", //
    "f....fffff..", //
];
/// The owl below its eyes, and the three faces it makes.
const OWL_EARS: [&str; 3] = [".o.....o.", ".obooobo.", "obbbbbbbo"];
const OWL_OPEN: [&str; 3] = ["oyyybyyyo", "oyeybyeyo", "obyykyybo"];
const OWL_SHUT: [&str; 3] = ["obbbbbbbo", "obooboobo", "obbbkbbbo"];
const OWL_ASIDE: [&str; 3] = ["oyyybyyyo", "oyyebyyeo", "obyykyybo"];
const OWL_BODY: [&str; 5] = [
    "odbcccbdo",
    "oddcbcddo",
    "oddcccddo",
    ".ooooooo.",
    "..k...k..",
];

fn grid(rows: &[&str], colors: &[(char, Rgb)]) -> Canvas {
    let w = rows.iter().map(|r| r.len()).max().unwrap_or(1) as i32;
    let mut c = Canvas::new(w, rows.len() as i32);
    for (y, row) in rows.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if let Some(&(_, col)) = colors.iter().find(|(k, _)| *k == ch) {
                c.put(x as i32, y as i32, col);
            }
        }
    }
    c
}

/// A critter in one coloring and pose. Only birds change with the season.
pub fn art(c: Critter, look: u8, pose: Pose, season: Season) -> CritterArt {
    let i = usize::from(look % looks(c));
    let canvas = match c {
        Critter::Butterfly => {
            let [w, x, p] = WINGS[i];
            let rows = match pose {
                Pose::Up => &BUTTERFLY_UP,
                Pose::Down => &BUTTERFLY_DOWN,
                _ => &BUTTERFLY_REST,
            };
            grid(rows, &[('o', O), ('w', w), ('x', x), ('p', p)])
        }
        Critter::Bird => {
            let [b, d, breast, s] = BIRDS[i];
            let rows: &[&str] = match pose {
                Pose::Rest if season == Season::Winter => &BIRD_PUFFED,
                Pose::Rest => &BIRD_REST,
                Pose::Busy => &BIRD_PECK,
                Pose::Up => &BIRD_UP,
                Pose::Down => &BIRD_DOWN,
            };
            let colors = [
                ('o', O),
                ('e', O),
                ('b', b),
                ('d', d),
                ('c', breast),
                ('s', s),
                ('k', BEAK),
            ];
            grid(rows, &colors)
        }
        Critter::Dragonfly => {
            let [t, d, g, x] = DRAGONS[i];
            let rows = match pose {
                Pose::Down => &DRAGONFLY_DOWN,
                _ => &DRAGONFLY_UP,
            };
            grid(rows, &[('t', t), ('d', d), ('g', g), ('x', x), ('e', O)])
        }
        Critter::Crab => {
            let [r, h, s] = CRAB;
            let rows: &[&str] = match pose {
                Pose::Rest => &CRAB_REST,
                Pose::Busy => &CRAB_CLAWS,
                Pose::Up => &CRAB_STEP_A,
                Pose::Down => &CRAB_STEP_B,
            };
            grid(rows, &[('o', O), ('e', O), ('r', r), ('h', h), ('s', s)])
        }
        Critter::Fish => {
            let rows = match pose {
                Pose::Down => &FISH_DOWN,
                _ => &FISH_UP,
            };
            grid(rows, &[('f', FISH)])
        }
        Critter::Firefly => {
            let [lit, body] = FIREFLY;
            let tail = if pose == Pose::Down { body } else { lit };
            grid(&["d", "y"], &[('d', body), ('y', tail)])
        }
        Critter::Owl => {
            let [b, d, face, y] = OWL;
            let eyes = match pose {
                Pose::Busy => OWL_SHUT,
                Pose::Up => OWL_ASIDE,
                _ => OWL_OPEN,
            };
            let rows: Vec<&str> = OWL_EARS.into_iter().chain(eyes).chain(OWL_BODY).collect();
            let colors = [
                ('o', O),
                ('e', O),
                ('b', b),
                ('d', d),
                ('c', face),
                ('y', y),
                ('k', BEAK),
            ];
            grid(&rows, &colors)
        }
    };
    let stands = match c {
        Critter::Crab | Critter::Owl => true,
        Critter::Bird => matches!(pose, Pose::Rest | Pose::Busy),
        _ => false,
    };
    let foot = (canvas.w / 2, if stands { canvas.h } else { canvas.h / 2 });
    CritterArt { canvas, foot }
}

/// The bubble over an owl that calls.
pub fn hoo() -> Canvas {
    grid(
        &[
            ".ooooooooooooo.",
            "opppppppppppppo",
            "opipppppppppppo",
            "opipppppppppppo",
            "opiippiiipiiipo",
            "opipipipipipipo",
            "opipipiiipiiipo",
            "opppppppppppppo",
            ".ooooopppooooo.",
            ".....opppo.....",
            "......opo......",
            ".......o.......",
        ],
        &[('o', O), ('p', hex(0xfffaee)), ('i', hex(0x5a4652))],
    )
}

/// The color a critter is known by.
#[cfg(test)]
pub fn main_color(c: Critter, look: u8) -> Rgb {
    let i = usize::from(look % looks(c));
    match c {
        Critter::Butterfly => WINGS[i][0],
        Critter::Bird => BIRDS[i][0],
        Critter::Dragonfly => DRAGONS[i][0],
        Critter::Crab => CRAB[0],
        Critter::Fish => FISH,
        Critter::Firefly => FIREFLY[0],
        Critter::Owl => OWL[0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::book;
    use crate::art::canvas::{Canvas, Rgb, delta_e};
    use crate::art::kit::{CRITTERS, Critter, SEASONS, critter_awake, palette};
    use crate::art::preview::Light;
    use terrarium_core::time::Season;

    fn pixels(c: &Canvas) -> Vec<(i32, i32, Rgb)> {
        (0..c.w * c.h)
            .map(|i| (i % c.w, i / c.w))
            .filter(|&(x, y)| c.get(x, y).is_some_and(|p| p[3] > 0))
            .map(|(x, y)| (x, y, c.rgb(x, y)))
            .collect()
    }

    fn every() -> Vec<(Critter, u8, Pose, Season, CritterArt)> {
        let mut v = Vec::new();
        for c in CRITTERS {
            for look in 0..looks(c) {
                for &pose in poses(c) {
                    for s in SEASONS {
                        v.push((c, look, pose, s, art(c, look, pose, s)));
                    }
                }
            }
        }
        v
    }

    #[test]
    fn every_critter_is_drawn_smaller_than_a_villager() {
        for (c, look, pose, s, a) in every() {
            let name = format!("{c:?} {look} {pose:?} {s:?}");
            let n = pixels(&a.canvas).len();
            assert!(n >= 2, "{name} has {n} pixels");
            assert!(
                a.canvas.w <= book::WIDTH && a.canvas.h < book::HEIGHT,
                "{name}"
            );
            let (x, y) = a.foot;
            assert!(
                (0..a.canvas.w).contains(&x) && (0..=a.canvas.h).contains(&y),
                "{name}"
            );
            for (_, _, col) in pixels(&a.canvas) {
                assert_ne!(col, [0, 0, 0], "{name}: nothing is pure black");
            }
        }
    }

    #[test]
    fn a_critter_is_one_piece() {
        for (c, look, pose, s, a) in every() {
            let mut left: Vec<(i32, i32)> = pixels(&a.canvas).iter().map(|p| (p.0, p.1)).collect();
            let mut next = vec![left.remove(0)];
            while let Some((x, y)) = next.pop() {
                let near = |p: &(i32, i32)| (p.0 - x).abs() <= 1 && (p.1 - y).abs() <= 1;
                next.extend(left.iter().copied().filter(near));
                left.retain(|p| !near(p));
            }
            assert!(
                left.is_empty(),
                "{c:?} {look} {pose:?} {s:?}: loose at {left:?}"
            );
        }
    }

    #[test]
    fn every_pose_is_another_picture_on_the_same_foot() {
        for c in CRITTERS {
            let all = poses(c);
            assert!(all.len() >= 2, "{c:?} never moves");
            for (i, &p) in all.iter().enumerate() {
                for &q in &all[..i] {
                    let (a, b) = (art(c, 0, p, Season::Summer), art(c, 0, q, Season::Summer));
                    assert_ne!(pixels(&a.canvas), pixels(&b.canvas), "{c:?} {p:?} {q:?}");
                }
            }
        }
    }

    #[test]
    fn looks_are_told_apart_by_color() {
        for c in [Critter::Butterfly, Critter::Bird] {
            assert!(looks(c) >= 3, "{c:?}");
            for i in 0..looks(c) {
                for j in 0..i {
                    let (a, b) = (main_color(c, i), main_color(c, j));
                    assert!(delta_e(a, b) > 20.0, "{c:?} {i} and {j}");
                }
            }
        }
    }

    /// What lives on the grass can be seen on it, whenever it is out.
    #[test]
    fn land_critters_stand_out_from_the_grass() {
        for c in [Critter::Butterfly, Critter::Bird] {
            for look in 0..looks(c) {
                for s in SEASONS
                    .into_iter()
                    .filter(|&s| critter_awake(c, s, Light::Day))
                {
                    let d = delta_e(main_color(c, look), palette(s).grass[1]);
                    assert!(d > 25.0, "{c:?} {look} in {s:?}: {d:.0}");
                }
            }
        }
    }

    #[test]
    fn birds_puff_up_in_winter() {
        let size = |s| pixels(&art(Critter::Bird, 0, Pose::Rest, s).canvas).len();
        assert!(size(Season::Winter) >= size(Season::Summer) + 8);
        assert_eq!(size(Season::Autumn), size(Season::Summer));
    }
}
