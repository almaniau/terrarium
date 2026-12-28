//! What shaping the land looks like: the ribbon around a tree that may go,
//! the flag on a rock, a sapling tied to its stake, the pegs around a pond to
//! be, the earth that was in it, and what stands on the shelf to ask for each.

use terrarium_core::land::Job;
use terrarium_core::passage::tile_hash;
use terrarium_core::time::Season;

use super::acts::Prop;
use super::canvas::{Canvas, Rgb, hex};
use super::kit::{self, O, Species, Stage, tree_seed};
use super::props;
use super::scenery;
use super::year::Look;
use crate::shelf::Tool;

const RIBBON: [Rgb; 2] = [hex(0xd8463f), hex(0xa32f38)];
pub const PEG: [Rgb; 2] = [hex(0xe0b888), hex(0x9a6e4a)];
/// The string between the pegs.
pub const STRING: Rgb = hex(0xf6efe0);
pub const EARTH: [Rgb; 3] = [hex(0xa97850), hex(0x8a5d3e), hex(0x6b4632)];
/// Water that is to come: a wave, the water, and the string around it.
const WET: [Rgb; 3] = [hex(0xd6f0fa), hex(0x3a7fbe), hex(0x8fd2f2)];
/// Ground that is to be even.
const EVEN: Rgb = hex(0xf4c542);
const STEEL: [Rgb; 2] = [hex(0xd6dde4), hex(0x8c98a6)];

/// A picture, and the point of it that is where the thing meets the ground.
pub type Footed = (Canvas, (i32, i32));

pub fn tree(species: Species, look: usize, on: impl Into<Look>, stage: Stage) -> Footed {
    let a = kit::bake_tree(species, on, stage, tree_seed(species, look));
    let mut c = a.trunk;
    c.draw(&a.canopy, 0, 0);
    (c, a.foot)
}

/// A ribbon to go around a trunk: this one, please.
pub fn ribbon() -> Footed {
    let mut c = Canvas::new(10, 7);
    c.rect(0, 0, 9, 3, RIBBON[0]);
    c.rect(0, 2, 9, 1, RIBBON[1]);
    c.rect(7, 3, 2, 4, RIBBON[0]);
    c.rect(9, 3, 1, 3, RIBBON[1]);
    (c, (4, 9))
}

/// A ribbon on a peg, stuck in front of a rock.
pub fn flag() -> Footed {
    let mut c = Canvas::new(8, 10);
    c.rect(0, 0, 3, 10, O);
    c.rect(1, 1, 1, 8, PEG[0]);
    c.rect(2, 1, 5, 3, RIBBON[0]);
    c.rect(2, 3, 5, 1, RIBBON[1]);
    // The two tails of it.
    c.rect(7, 1, 1, 1, RIBBON[0]);
    c.rect(7, 3, 1, 1, RIBBON[1]);
    (c, (1, 9))
}

/// The stake a sapling is tied to, by the sapling's foot.
pub fn stake() -> Footed {
    let mut c = Canvas::new(6, 14);
    c.rect(4, 0, 2, 14, PEG[1]);
    c.rect(4, 0, 1, 14, PEG[0]);
    c.rect(0, 6, 5, 1, RIBBON[0]);
    (c, (0, 13))
}

/// A sapling tied to its stake.
pub fn sapling(species: Species, look: usize, on: impl Into<Look>) -> Footed {
    let (mut c, foot) = tree(species, look, on, Stage::Sapling);
    let (s, at) = stake();
    c.draw(&s, foot.0 - at.0, foot.1 - at.1);
    (c, foot)
}

/// A spade standing in the earth, or in somebody's hands.
pub fn spade() -> Canvas {
    let mut c = Canvas::new(7, 18);
    c.rect(1, 0, 5, 2, PEG[1]);
    c.rect(3, 1, 1, 10, PEG[0]);
    c.rect(4, 1, 1, 10, PEG[1]);
    c.rect(1, 10, 6, 6, O);
    c.rect(2, 11, 4, 5, STEEL[0]);
    c.rect(5, 11, 1, 5, STEEL[1]);
    c.rect(2, 16, 4, 1, STEEL[1]);
    c
}

/// The string around what is to be done to the ground: blue for water, yellow
/// for level ground, plain for earth.
pub fn string(job: Job) -> Rgb {
    match job {
        Job::Dig => WET[2],
        Job::Level => EVEN,
        _ => STRING,
    }
}

/// The color over that ground, and how solid.
pub fn wash(job: Job) -> (Rgb, f32) {
    match job {
        Job::Dig => (WET[1], 0.5),
        // What is to be leveled stays ground.
        Job::Level => (EVEN, 0.2),
        _ => (EARTH[1], 0.5),
    }
}

/// What is drawn on each tile of it, so that it takes no color to tell them
/// apart: waves, clods of earth, or even lines.
pub fn strokes(job: Job) -> &'static [(i32, i32, i32, i32)] {
    match job {
        Job::Dig => &[
            (2, 5, 2, 1),
            (4, 4, 3, 1),
            (7, 5, 2, 1),
            (7, 11, 2, 1),
            (9, 10, 3, 1),
            (12, 11, 2, 1),
        ],
        Job::Level => &[(3, 5, 10, 1), (3, 11, 10, 1)],
        _ => &[(3, 4, 3, 2), (10, 6, 3, 2), (5, 11, 3, 2)],
    }
}

/// Which way ground goes that is brought to another height.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Way {
    Up,
    Down,
}

/// Dark behind the arrows, so that they show on snow as well as on grass.
pub const ARROW: [Rgb; 2] = [hex(0xfff6dc), hex(0x4a3038)];

/// The color over ground that goes up, as if the sun were on it, or down,
/// as if it lay in the shade.
pub fn way_wash(way: Way) -> (Rgb, f32) {
    match way {
        Way::Up => (EVEN, 0.3),
        Way::Down => (EARTH[2], 0.34),
    }
}

/// A big arrow on each tile, up or down, light on a dark edge.
pub fn arrow(way: Way) -> Vec<((i32, i32, i32, i32), Rgb)> {
    // Half its width in each row, from the tip on.
    let rows = [1, 2, 3, 4, 1, 1, 1, 1];
    let at = |i: usize| match way {
        Way::Up => 4 + i as i32,
        Way::Down => 11 - i as i32,
    };
    let rows = || rows.iter().enumerate().map(|(i, &half)| (at(i), half));
    let edge = rows().map(|(y, half)| ((7 - half, y - 1, 2 * half + 2, 3), ARROW[1]));
    let fill = rows().map(|(y, half)| ((8 - half, y, 2 * half, 1), ARROW[0]));
    edge.chain(fill).collect()
}

/// The color of those.
pub fn stroke(job: Job) -> Rgb {
    match job {
        Job::Dig => WET[0],
        Job::Level => EVEN,
        _ => EARTH[2],
    }
}

/// How wide a heap can get.
pub const HEAP_MOST: i32 = 36;

/// How wide a heap of what was in `earth` tiles is.
pub fn heap_w(earth: u32) -> i32 {
    (12 + 2 * earth.min(99) as i32).min(HEAP_MOST)
}

/// What was dug out of `earth` tiles, in a heap.
pub fn heap(earth: u32) -> Footed {
    let c = mound(heap_w(earth));
    let foot = (c.w / 2, c.h - 1);
    (c, foot)
}

/// A peg at a corner of what is to be dug or filled in.
pub fn peg() -> Footed {
    let mut p = Canvas::new(3, 7);
    p.rect(0, 0, 3, 7, O);
    p.rect(0, 0, 2, 6, PEG[0]);
    p.rect(1, 1, 1, 5, PEG[1]);
    (p, (1, 5))
}

/// How many looks bare earth has for the same edges.
pub const BARE_LOOKS: usize = 4;

/// A tile somebody has been at with a spade, with a soft edge on those of
/// its sides (north, south, west, and east) where no other lies bare.
pub fn bare(open: [bool; 4], look: usize) -> Footed {
    let n = kit::TILE;
    let mut c = Canvas::new(n, n);
    for k in 0..n * n {
        let (x, y) = (k % n, k / n);
        let hash = |x: i32, y: i32| tile_hash((x + look as i32 * 31) as u32, y as u32);
        let near = [y, n - 1 - y, x, n - 1 - x];
        let edge = near.into_iter().zip(open).filter(|e| e.1).map(|e| e.0);
        let wave = (x / 3 + y / 3) % 2 + 1;
        if edge.min().is_some_and(|e| e < wave) {
            continue;
        }
        let color = match (hash(x / 3, y / 2 + 40) % 9, hash(x, y) % 40) {
            (0, _) => EARTH[1],
            (_, 0) => PEG[0],
            (_, 1) => EARTH[2],
            _ => EARTH[0],
        };
        c.put(x, y, color);
    }
    (c, (0, 0))
}

fn mound(w: i32) -> Canvas {
    let h = w / 2;
    let mut c = Canvas::new(w, h + 1);
    for y in 0..h {
        // Rounder at the top than a cone.
        let half = ((w / 2 - 1) as f32 * ((y + 1) as f32 / h as f32).sqrt()) as i32;
        c.rect(w / 2 - half - 1, y, 2 * half + 2, 2, O);
    }
    for y in 1..h {
        let half = ((w / 2 - 1) as f32 * (y as f32 / h as f32).sqrt()) as i32;
        c.rect(w / 2 - half, y, 2 * half, 1, EARTH[1]);
        c.rect(w / 2 - half, y, half, 1, EARTH[0]);
        c.rect(w / 2 + half - half / 3, y, half / 3, 1, EARTH[2]);
    }
    for (i, y) in (2..h - 1).step_by(3).enumerate() {
        c.rect(w / 2 - 2 + (i as i32 * 5) % 7, y, 2, 1, EARTH[2]);
    }
    c
}

/// An axe in a stump, a rock, a sapling, a pond and a spade, and a step in
/// the land with the way it goes: what the town can be asked for, as it
/// stands on the shelf.
pub fn model(tool: Tool, season: Season) -> Canvas {
    match tool {
        Tool::Fell => {
            let (stump, _) = tree(Species::Oak, 0, season, Stage::Stump);
            let mut c = Canvas::new(20, 18);
            c.draw(&stump.crop(8, 38, 18, 9), 0, 9);
            let art = props::embedded();
            let axe = &art.frames(Prop::Axe)[0].grid;
            axe.draw(&mut c, 6, 11 - axe.h(), &|ch| art.color(ch));
            c.scaled(2)
        }
        Tool::Clear => scenery::boulder(0, false, season, None, true).scaled(2),
        Tool::Plant => {
            let (c, _) = sapling(Species::Birch, 1, season);
            c.crop(6, 24, 22, 23).scaled(2)
        }
        Tool::Water => {
            // A pond in the grass, and the spade that made it.
            let grass = kit::palette(season).grass;
            let mut c = Canvas::new(26, 19);
            c.rect(2, 8, 22, 11, O);
            c.rect(0, 10, 26, 7, O);
            c.rect(3, 9, 20, 9, grass[2]);
            c.rect(1, 11, 24, 5, grass[2]);
            c.rect(5, 10, 16, 7, EARTH[2]);
            c.rect(3, 12, 20, 3, EARTH[2]);
            c.rect(5, 12, 16, 5, WET[1]);
            c.rect(4, 13, 18, 2, WET[1]);
            c.rect(6, 13, 4, 1, WET[0]);
            c.rect(11, 15, 4, 1, WET[0]);
            c.draw(&spade(), 17, -1);
            c.scaled(2)
        }
        Tool::Raise => step(Way::Up, season).scaled(2),
        Tool::Lower => step(Way::Down, season).scaled(2),
    }
}

/// A block that stands up out of the ground, or a gap in high ground, and
/// a big arrow over it for the way it goes.
fn step(way: Way, season: Season) -> Canvas {
    let grass = kit::palette(season).grass;
    let mut c = Canvas::new(22, 19);
    // The low ground runs under all of it.
    c.rect(0, 13, 22, 6, O);
    c.rect(1, 14, 20, 3, grass[0]);
    c.rect(1, 17, 20, 1, EARTH[2]);
    let mut block = |x: i32, y: i32, w: i32| {
        c.rect(x, y, w, 19 - y, O);
        c.rect(x + 1, y + 1, w - 2, 2, grass[2]);
        c.rect(x + 1, y + 3, w - 2, 1, grass[0]);
        c.rect(x + 1, y + 4, w - 2, 14 - y, EARTH[0]);
        c.rect(x + 1, 16, w - 2, 2, EARTH[2]);
    };
    let (ax, ay) = match way {
        Way::Up => {
            block(2, 10, 18);
            (3, -3)
        }
        Way::Down => {
            block(0, 5, 6);
            block(16, 5, 6);
            (3, 1)
        }
    };
    for ((x, y, w, h), color) in arrow(way) {
        c.rect(ax + x, ay + y, w, h, color);
    }
    c
}

/// All of it: a rock, a sapling, and a spade.
pub fn all(season: Season) -> Canvas {
    let (tree, _) = tree(Species::Pine, 0, season, Stage::Sapling);
    let rock = scenery::boulder(scenery::BIG, false, season, None, false);
    let mut c = Canvas::new(36, 23);
    c.draw(&tree.crop(6, 24, 20, 23), 0, 0);
    c.draw(&rock, 26 - rock.w / 2, 22 - rock.h);
    c.draw(&spade(), 14, 5);
    c.scaled(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::canvas::delta_e;

    #[test]
    fn what_is_asked_of_the_ground_is_told_apart_at_a_glance() {
        let jobs = [Job::Dig, Job::Fill, Job::Level];
        let grounds = [hex(0x8fb573), hex(0xe6edf2), EARTH[0]];
        let on = |ground: Rgb, job: Job| {
            let mut c = Canvas::filled(1, 1, ground);
            let (tint, solid) = wash(job);
            c.rect_a(0, 0, 1, 1, tint, solid);
            c.rgb(0, 0)
        };
        for (i, &a) in jobs.iter().enumerate() {
            for &b in &jobs[i + 1..] {
                for g in &grounds[..2] {
                    let far = delta_e(on(*g, a), on(*g, b));
                    assert!(far > 12.0, "{a:?} and {b:?} look alike: {far}");
                }
                // Not by color alone.
                assert_ne!(strokes(a), strokes(b));
                assert!(delta_e(string(a), string(b)) > 12.0);
            }
        }
        for job in jobs {
            assert!(!strokes(job).is_empty());
            let n = kit::TILE;
            let inside =
                |&(x, y, w, h): &(i32, i32, i32, i32)| x >= 1 && y >= 1 && x + w <= n && y + h <= n;
            assert!(strokes(job).iter().all(inside));
        }
    }

    #[test]
    fn up_and_down_are_told_apart_by_shape_and_by_shade() {
        let on = |ground: Rgb, way: Way| {
            let mut c = Canvas::filled(16, 16, ground);
            let (tint, solid) = way_wash(way);
            c.rect_a(0, 0, 16, 16, tint, solid);
            for ((x, y, w, h), color) in arrow(way) {
                assert!(x >= 1 && y >= 1 && x + w <= 15 && y + h <= 15);
                c.rect(x, y, w, h, color);
            }
            c
        };
        for ground in [hex(0x8fb573), hex(0xe6edf2), hex(0xf2d9b4)] {
            let (up, down) = (on(ground, Way::Up), on(ground, Way::Down));
            assert!(delta_e(up.rgb(1, 1), down.rgb(1, 1)) > 12.0);
            // The one is the other upside down.
            let light = |c: &Canvas, y: i32| (0..16).filter(|&x| c.rgb(x, y) == ARROW[0]).count();
            for y in 0..16 {
                assert_eq!(light(&up, y), light(&down, 15 - y));
            }
            assert!(light(&up, 7) > light(&up, 4), "it points up");
        }
    }

    #[test]
    fn only_water_shows_water_on_the_shelf_and_a_step_shows_its_way() {
        let count = |tool: Tool, is: fn(&[u8]) -> bool| {
            let c = model(tool, Season::Summer);
            c.rgba().chunks(4).filter(|p| p[3] > 0 && is(p)).count()
        };
        let blue = |p: &[u8]| p[2] > p[0].saturating_add(40);
        let light = |p: &[u8]| p[..3] == ARROW[0];
        assert!(count(Tool::Water, blue) > 60);
        for tool in [Tool::Raise, Tool::Lower] {
            assert_eq!(count(tool, blue), 0);
            assert!(count(tool, light) > 60, "{tool:?} has no arrow");
        }
    }
}
