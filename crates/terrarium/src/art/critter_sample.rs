//! The look of the critters (W4), drawn without a window: every animal on one
//! sheet, and a shore with all of them about.

use terrarium_core::time::Season;

use super::book::{self, HEIGHT, WIDTH};
use super::canvas::{Canvas, Rgb, hex};
use super::critters::{self, CritterArt, Pose};
use super::kit::{self, Critter, O, Species, Stage, TileMap};
use super::preview::Light;
use super::{anim, decor_sample::text};

/// Screen pixels an art pixel in the shore scene and on the sheet.
const ZOOM: i32 = 4;
const SEED: u64 = 7;
const SHADOW: Rgb = hex(0x283e48);
const TEXT: Rgb = hex(0xf0f0eb);
const GLOW: Rgb = hex(0xffe25a);

/// Each animal, its name, and when it is about.
const CAST: [(Critter, &str, &str); 7] = [
    (Critter::Butterfly, "Butterfly", "Spring, summer, by day"),
    (Critter::Bird, "Songbird", "All year, by day"),
    (Critter::Dragonfly, "Dragonfly", "Spring, summer, by water"),
    (Critter::Crab, "Crab", "On sand, not in winter"),
    (Critter::Fish, "Fish", "All year, under water"),
    (Critter::Firefly, "Firefly", "Summer nights"),
    (Critter::Owl, "Owl", "All year, at night"),
];

fn flipped(c: &Canvas) -> Canvas {
    let mut f = Canvas::new(c.w, c.h);
    for y in 0..c.h {
        for x in 0..c.w {
            if c.get(x, y).is_some_and(|p| p[3] > 0) {
                f.put(c.w - 1 - x, y, c.rgb(x, y));
            }
        }
    }
    f
}

/// Draw `a` with its foot at (x, y), facing left or right.
fn place(c: &mut Canvas, a: &CritterArt, x: i32, y: i32, left: bool) {
    if left {
        let w = a.canvas.w;
        c.draw(&flipped(&a.canvas), x - (w - 1 - a.foot.0), y - a.foot.1);
    } else {
        c.draw(&a.canvas, x - a.foot.0, y - a.foot.1);
    }
}

/// A fish is a shadow in the water, not a thing on it.
fn shade(c: &mut Canvas, a: &CritterArt, x: i32, y: i32, left: bool) {
    for dy in 0..a.canvas.h {
        for dx in 0..a.canvas.w {
            if a.canvas.get(dx, dy).is_some_and(|p| p[3] > 0) {
                let sx = if left { a.canvas.w - 1 - dx } else { dx };
                let (px, py) = (x + sx - a.foot.0, y + dy - a.foot.1);
                c.blend(px, py, a.canvas.rgb(dx, dy), 0.5);
            }
        }
    }
}

/// Every animal: its colorings, its poses, and when it is about. A villager
/// on the left gives the size.
pub fn sheet(season: Season) -> Canvas {
    const ROW: i32 = 30;
    let grass = kit::palette(season).grass[1];
    let ink = if season == Season::Winter { O } else { TEXT };
    let mut c = Canvas::filled(384, ROW * CAST.len() as i32 + 8, grass);
    for (i, (who, name, when)) in CAST.into_iter().enumerate() {
        let y = 4 + i as i32 * ROW;
        let wet = matches!(who, Critter::Fish | Critter::Dragonfly);
        let back = match who {
            Critter::Crab => Some(hex(0xeed9a2)),
            Critter::Firefly | Critter::Owl => Some(hex(0x31484f)),
            _ if wet => Some(hex(0x5aa6cc)),
            _ => None,
        };
        if let Some(col) = back {
            c.rect(190, y, 190, ROW - 2, col);
        }
        text(&mut c, 30, y + 5, name, ink);
        text(&mut c, 30, y + 15, when, ink);
        let mut x = 204;
        for look in 0..critters::looks(who) {
            let all = critters::poses(who);
            let few = if look == 0 { all } else { &all[..1] };
            for &pose in few {
                let a = critters::art(who, look, pose, season);
                let foot = y + 14 + a.foot.1 - a.canvas.h / 2;
                if who == Critter::Firefly && pose == Pose::Up {
                    c.glow(x, foot, 7, GLOW, 0.5);
                }
                if who == Critter::Fish {
                    shade(&mut c, &a, x, foot, false);
                } else {
                    place(&mut c, &a, x, foot, false);
                }
                x += 20;
            }
        }
    }
    let mut v = Canvas::new(WIDTH, HEIGHT);
    book::embedded()[0].draw(&mut v, 0, 0, book::Pose::default());
    c.draw(&v, 8, 4 + ROW + 4);
    c.scaled(ZOOM)
}

const MAP: [&str; 14] = [
    "......,,,,..............",
    ".....,,,,,,.............",
    "....,,,,,,,.............",
    ".....,,,,,..............",
    "........................",
    "........................",
    "...................sssss",
    ".................sssssss",
    "..............ssssss~~~~",
    "............sssss~~~~~~~",
    ".........sssss~~~~wwwwww",
    "......ssssss~~~~wwwwwwww",
    "ssssssssss~~~~wwwwwwwwww",
    "sssssss~~~~~wwwwwwwwwwww",
];
const FLAT: [&str; 14] = ["000000000000000000000000"; 14];
const TREES: [(i32, i32, Species); 6] = [
    (24, 62, Species::Oak),
    (40, 120, Species::Birch),
    (322, 50, Species::Pine),
    (352, 66, Species::Oak),
    (286, 44, Species::Birch),
    (214, 40, Species::Fruit),
];
/// Where the owl sits: in the crown of the oak on the right.
const PERCH: (i32, i32) = (347, 51);
const BUTTERFLIES: [(f32, f32); 5] = [
    (96.0, 34.0),
    (140.0, 24.0),
    (120.0, 54.0),
    (70.0, 70.0),
    (170.0, 60.0),
];
const BIRDS: [(f32, f32); 6] = [
    (206.0, 92.0),
    (224.0, 104.0),
    (190.0, 112.0),
    (90.0, 112.0),
    (74.0, 128.0),
    (262.0, 78.0),
];
const DRAGONFLIES: [(f32, f32); 3] = [(286.0, 140.0), (200.0, 168.0), (340.0, 134.0)];
const CRABS: [(f32, f32); 4] = [
    (58.0, 202.0),
    (124.0, 188.0),
    (250.0, 142.0),
    (326.0, 116.0),
];
const FISH: [(f32, f32); 4] = [
    (236.0, 206.0),
    (300.0, 182.0),
    (344.0, 204.0),
    (196.0, 196.0),
];
const FIREFLIES: [(f32, f32); 12] = [
    (96.0, 40.0),
    (130.0, 60.0),
    (160.0, 34.0),
    (60.0, 90.0),
    (200.0, 70.0),
    (240.0, 100.0),
    (120.0, 110.0),
    (170.0, 120.0),
    (280.0, 80.0),
    (84.0, 150.0),
    (310.0, 96.0),
    (30.0, 140.0),
];

fn round(v: f32) -> i32 {
    v.round() as i32
}

/// Wings up on even beats, down on odd ones.
fn beat(t: f32, per_second: f32, i: usize) -> Pose {
    if ((t * per_second) as i64 + i as i64) % 2 == 0 {
        Pose::Up
    } else {
        Pose::Down
    }
}

/// A walk from right to left past the birds, then back, forever.
fn walker(t: f32) -> ((f32, f32), bool) {
    const PATH: (f32, f32) = (290.0, 130.0);
    let along = (t * 16.0) % (2.0 * (PATH.0 - PATH.1));
    let left = along < PATH.0 - PATH.1;
    let x = if left {
        PATH.0 - along
    } else {
        2.0 * PATH.1 - PATH.0 + along
    };
    ((x, 100.0), left)
}

/// Something that stands on the ground, and half the width of its shadow.
struct Standing {
    art: CritterArt,
    at: (i32, i32),
    left: bool,
    half: i32,
}

fn standing(art: CritterArt, at: (i32, i32), left: bool, half: i32) -> Standing {
    Standing {
        art,
        at,
        left,
        half,
    }
}

/// A shore with a meadow and a few trees, and every animal that is about.
pub fn shore(season: Season, light: Light, t: f32) -> Canvas {
    let map = TileMap::parse(&MAP, &FLAT).expect("the map above is checked by a test");
    let mut c = kit::bake_ground(&map, season, SEED);
    let awake = |who| kit::critter_awake(who, season, light);
    let at = |who, home, i: usize, t| kit::critter_pos(who, home, i as u32, t);
    let show = |who, look: usize, pose| critters::art(who, look as u8, pose, season);
    for (i, &home) in FISH.iter().enumerate() {
        let (p, q) = (
            at(Critter::Fish, home, i, t),
            at(Critter::Fish, home, i, t + 0.1),
        );
        let a = show(Critter::Fish, 0, beat(t, 3.0, i));
        shade(&mut c, &a, round(p.0), round(p.1), q.0 < p.0);
    }
    if matches!(season, Season::Spring | Season::Summer) {
        for (x, y, f) in kit::flowers(&map, SEED) {
            let (petal, heart) = kit::flower_colors(f);
            c.put(x, y + 1, kit::palette(season).tuft);
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1)] {
                c.put(x + dx, y + dy, petal);
            }
            c.put(x, y, heart);
        }
    }
    let (feet, left) = walker(t);
    // What stands on the ground, from the back to the front.
    let mut things: Vec<Standing> = Vec::new();
    let mut flying: Vec<(CritterArt, (i32, i32), bool)> = Vec::new();
    if awake(Critter::Bird) {
        for (i, &home) in BIRDS.iter().enumerate() {
            let b = kit::bird_at(home, i as u32, t, Some(feet));
            let to = (round(b.pos.0), round(b.pos.1));
            if b.flying {
                let a = show(Critter::Bird, i, beat(t, 9.0, i));
                // Beak first, also on the way home.
                let next = kit::bird_at(home, i as u32, t + 0.1, Some(walker(t + 0.1).0));
                flying.push((a, to, next.pos.0 < b.pos.0));
            } else {
                let pecks = (t * 0.7 + i as f32 * 0.31).fract() < 0.35;
                let a = show(
                    Critter::Bird,
                    i,
                    if pecks { Pose::Busy } else { Pose::Rest },
                );
                things.push(standing(a, to, i % 2 == 1, 4));
            }
        }
    }
    if awake(Critter::Crab) {
        for (i, &home) in CRABS.iter().enumerate() {
            let p = at(Critter::Crab, home, i, t);
            let moved = (p.0 - at(Critter::Crab, home, i, t + 0.2).0).abs() > 0.4;
            let pose = match (moved, i) {
                (true, _) => beat(t, 7.0, i),
                (false, 0 | 3) => Pose::Busy,
                _ => Pose::Rest,
            };
            let to = (round(p.0), round(p.1));
            things.push(standing(show(Critter::Crab, 0, pose), to, false, 6));
        }
    }
    for (x, y, species) in TREES {
        let a = kit::bake_tree(species, season, Stage::Full, kit::tree_seed(species, 0));
        let mut both = a.trunk.clone();
        both.draw(&a.canopy, kit::canopy_sway(x, y, t), 0);
        let foot = a.foot;
        things.push(standing(
            CritterArt { canvas: both, foot },
            (x, y),
            false,
            11,
        ));
    }
    let mut v = Canvas::new(WIDTH, HEIGHT);
    let pose = book::Pose {
        leg: anim::walk_leg(t),
        ..book::Pose::default()
    };
    book::embedded()[1].draw(&mut v, 0, 0, pose);
    let who = CritterArt {
        canvas: v,
        foot: (WIDTH / 2, HEIGHT),
    };
    things.push(standing(who, (round(feet.0), round(feet.1)), left, 5));
    things.sort_by_key(|s| s.at.1);
    for s in &things {
        let (x, y) = s.at;
        c.oval_a(x, y, s.half, 1 + s.half / 5, SHADOW, 0.25);
        place(&mut c, &s.art, x, y, s.left);
    }
    if awake(Critter::Owl) {
        let pose = match (t * 0.5).fract() {
            f if f < 0.1 => Pose::Busy,
            f if f > 0.7 => Pose::Up,
            _ => Pose::Rest,
        };
        place(
            &mut c,
            &show(Critter::Owl, 0, pose),
            PERCH.0,
            PERCH.1,
            false,
        );
    }
    for (a, (x, y), left) in &flying {
        c.oval_a(*x, y + 20, 4, 1, SHADOW, 0.18);
        place(&mut c, a, *x, *y, *left);
    }
    for (who, homes, rate) in [
        (Critter::Butterfly, &BUTTERFLIES[..], 6.0),
        (Critter::Dragonfly, &DRAGONFLIES[..], 14.0),
    ] {
        if awake(who) {
            for (i, &home) in homes.iter().enumerate() {
                let (p, q) = (at(who, home, i, t), at(who, home, i, t + 0.1));
                let (x, y) = (round(p.0), round(p.1));
                c.oval_a(x, y + 10, 3, 1, SHADOW, 0.15);
                place(&mut c, &show(who, i, beat(t, rate, i)), x, y, q.0 < p.0);
            }
        }
    }
    match light {
        Light::Day => {}
        Light::Gold => {
            c.multiply(hex(0xffe2c4));
            c.add([80, 30, 20], 0.10);
        }
        Light::Night => {
            c.multiply(hex(0x5f70b4));
            c.add([24, 30, 62], 0.12);
            if awake(Critter::Owl) {
                // Its eyes catch the moon.
                c.glow(PERCH.0, PERCH.1 - 7, 5, hex(0xffdf6e), 0.14);
            }
            if awake(Critter::Firefly) {
                for (i, &home) in FIREFLIES.iter().enumerate() {
                    let p = at(Critter::Firefly, home, i, t);
                    let on = 0.5 + 0.5 * (t * 2.3 + i as f32 * 1.7).sin();
                    let (x, y) = (round(p.0), round(p.1));
                    let lit = on > 0.25;
                    if lit {
                        c.glow(x, y, 7, GLOW, 0.45 * on);
                    }
                    let pose = if lit { Pose::Up } else { Pose::Down };
                    place(&mut c, &show(Critter::Firefly, 0, pose), x, y, false);
                }
            }
        }
    }
    c.scaled(ZOOM)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::canvas::luma;
    use crate::art::kit::SEASONS;
    use crate::art::preview::Light;
    use terrarium_core::time::Season;

    #[test]
    fn the_sheet_and_the_shore_draw_in_every_season() {
        for s in SEASONS {
            assert!(sheet(s).w > 1000, "{s:?}");
            assert!(shore(s, Light::Day, 2.0).w > 1000, "{s:?}");
        }
    }

    #[test]
    fn the_shore_is_darker_at_night_and_something_moves() {
        let mean = |c: &crate::art::canvas::Canvas| {
            (0..500).map(|i| luma(c.rgb(i * 2, 400))).sum::<f32>() / 500.0
        };
        let day = shore(Season::Summer, Light::Day, 2.0);
        let night = shore(Season::Summer, Light::Night, 2.0);
        assert!(mean(&night) < mean(&day) * 0.8);
        for light in [Light::Day, Light::Night] {
            let (a, b) = (
                shore(Season::Summer, light, 2.0),
                shore(Season::Summer, light, 2.4),
            );
            assert_ne!(a.rgba(), b.rgba(), "{light:?}");
        }
    }
}
