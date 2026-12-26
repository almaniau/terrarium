//! The look of villagers shaping the land, drawn without a window for
//! approval before any of it goes into the game: what is marked, who is at
//! it, and what comes of it.

use terrarium_core::time::Season;

use super::acts::Prop;
use super::book::View;
use super::canvas::{Canvas, Rgb, hex};
use super::decor::Item;
use super::kit::{self, O, Species, TILE, tree_seed};
use super::preview::Light;
use super::props;
use super::scenery;
use super::sprigs_sample::{
    Folk, SHELF, Stage, bars, folk, ghost, home, mouse, name, over, shelf, stands,
};
use super::ui_kit::{self as ui, Skin};

const RIBBON: [Rgb; 2] = [hex(0xd8463f), hex(0xa32f38)];
const PEG: [Rgb; 2] = [hex(0xe0b888), hex(0x9a6e4a)];
const EARTH: [Rgb; 3] = [hex(0xa97850), hex(0x8a5d3e), hex(0x6b4632)];
const STEEL: [Rgb; 2] = [hex(0xd6dde4), hex(0x8c98a6)];

const WOODS: [&str; 12] = [
    "....................",
    "....................",
    "....................",
    ".............,......",
    "....................",
    "....................",
    "====================",
    "====================",
    "....................",
    "...,................",
    "....................",
    "....................",
];

/// The river on the left, and the pond that is wanted: half of it dug.
const HALF: [&str; 12] = [
    "~~..................",
    "~~~.................",
    "~~~.........~~......",
    "~~~........~~~......",
    "~~~~~~~~~~~~~~......",
    "~~~........~~~......",
    "~~..................",
    "~~~.................",
    "~~~...,.............",
    "~~~.............,...",
    "~~..................",
    "~~..................",
];
const POND: [&str; 12] = [
    "~~..................",
    "~~~.................",
    "~~~.........~~~~....",
    "~~~........~~~~~~...",
    "~~~~~~~~~~~~~~~~~...",
    "~~~........~~~~~~...",
    "~~..........~~~~....",
    "~~~.................",
    "~~~...,.............",
    "~~~.............,...",
    "~~..................",
    "~~..................",
];
/// Still to be dug.
const PEGGED: [(i32, i32); 9] = [
    (14, 2),
    (15, 2),
    (14, 3),
    (15, 3),
    (16, 3),
    (14, 4),
    (15, 4),
    (16, 4),
    (14, 5),
];

fn tree(species: Species, look: usize, season: Season, stage: kit::Stage) -> (Canvas, (i32, i32)) {
    let a = kit::bake_tree(species, season, stage, tree_seed(species, look));
    let mut c = a.trunk;
    c.draw(&a.canopy, 0, 0);
    (c, a.foot)
}

/// A ribbon around the trunk: this one, please.
fn ribbon(c: &mut Canvas, foot: (i32, i32)) {
    let (x, y) = (foot.0 - 4, foot.1 - 9);
    c.rect(x, y, 9, 3, RIBBON[0]);
    c.rect(x, y + 2, 9, 1, RIBBON[1]);
    c.rect(x + 7, y + 3, 2, 4, RIBBON[0]);
    c.rect(x + 9, y + 3, 1, 3, RIBBON[1]);
}

/// A sapling tied to its stake.
fn sapling(species: Species, look: usize, season: Season) -> (Canvas, (i32, i32)) {
    let (mut c, foot) = tree(species, look, season, kit::Stage::Sapling);
    c.rect(foot.0 + 4, foot.1 - 13, 2, 14, PEG[1]);
    c.rect(foot.0 + 4, foot.1 - 13, 1, 14, PEG[0]);
    c.rect(foot.0, foot.1 - 7, 5, 1, RIBBON[0]);
    (c, foot)
}

/// A spade standing in the earth, or in somebody's hands.
fn spade() -> Canvas {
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

/// What was dug out, in a heap.
fn heap(w: i32) -> Canvas {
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

/// Pegs and string around the tiles still to be dug.
fn pegs(s: &mut Stage, tiles: &[(i32, i32)]) {
    let has = |x, y| tiles.contains(&(x, y));
    for &(x, y) in tiles {
        let (px, py) = (x * TILE, y * TILE);
        s.ground.rect_a(px, py, TILE, TILE, EARTH[0], 0.38);
        for (gone, r) in [
            (!has(x, y - 1), (px, py, TILE, 1)),
            (!has(x, y + 1), (px, py + TILE, TILE, 1)),
            (!has(x - 1, y), (px, py, 1, TILE)),
            (!has(x + 1, y), (px + TILE, py, 1, TILE)),
        ] {
            if gone {
                s.ground.rect(r.0, r.1, r.2, r.3, hex(0xf6efe0));
            }
        }
    }
    for &(x, y) in tiles {
        for (cx, cy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            // A corner of the whole shape: one or three of its tiles are in.
            let n = [(0, 0), (-1, 0), (0, -1), (-1, -1)]
                .iter()
                .filter(|(dx, dy)| has(x + cx + dx, y + cy + dy))
                .count();
            if n % 2 == 1 {
                let (px, py) = ((x + cx) * TILE, (y + cy) * TILE);
                let mut p = Canvas::new(3, 7);
                p.rect(0, 0, 3, 7, O);
                p.rect(0, 0, 2, 6, PEG[0]);
                p.rect(1, 1, 1, 5, PEG[1]);
                s.things.push((py + 2, p, (px - 1, py - 5)));
            }
        }
    }
}

fn busy(at: (i32, i32), who: &'static str, id: u32, left: bool, tool: Option<Prop>) -> Folk {
    Folk {
        view: View::Side,
        left,
        tool: tool.map(|t| (t, 1)),
        ..folk(at, who, id)
    }
}

/// What can be asked for, on the shelf: no prices, nobody pays for it.
fn tools(u: &mut Canvas, on: usize, k: &Skin) {
    let season = Season::Summer;
    // An axe in a stump.
    let (stump, _) = tree(Species::Oak, 0, season, kit::Stage::Stump);
    let mut fell = Canvas::new(20, 18);
    fell.draw(&stump.crop(8, 38, 18, 9), 0, 9);
    let art = props::embedded();
    let axe = &art.frames(Prop::Axe)[0].grid;
    axe.draw(&mut fell, 6, 11 - axe.h(), &|ch| art.color(ch));
    let fell = fell.scaled(2);
    let rock = scenery::boulder(0, false, season, None, true).scaled(2);
    let (plant, _) = sapling(Species::Birch, 1, season);
    let plant = plant.crop(6, 24, 22, 23).scaled(2);
    let mut dig = Canvas::new(22, 19);
    dig.draw(&heap(16), 0, 10);
    dig.draw(&spade(), 14, 1);
    let dig = dig.scaled(2);
    let fill = heap(22).scaled(2);
    shelf(u, 316, k);
    for (i, (a, says)) in [
        (fell, "Fell"),
        (rock, "Clear"),
        (plant, "Plant"),
        (dig, "Dig"),
        (fill, "Fill in"),
    ]
    .iter()
    .enumerate()
    {
        let x = 200 + i as i32 * 60;
        stands(u, a, x, if i == on { 6 } else { 0 });
        if i == on {
            name(u, x, SHELF - a.h - 26, says, k);
        }
    }
}

fn shot(s: Stage, paint: impl FnOnce(&mut Canvas, &Skin)) -> Canvas {
    let mut c = s.render(Light::Day).crop(0, 0, 1280, 720);
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        bars(u, &k);
        paint(u, &k);
    });
    c
}

/// The woods above a road: some trees and a rock are asked for, and a row of
/// saplings is being laid out. Later: the clearing, and the row grown.
fn woods(later: bool) -> Canvas {
    let season = Season::Summer;
    let mut s = Stage::new(&WOODS, season);
    let w = [Species::Oak, Species::Birch, Species::Pine];
    // Those that stay, and those that go.
    let stay = [
        (20, 34),
        (52, 22),
        (88, 30),
        (300, 28),
        (268, 20),
        (232, 32),
        (16, 76),
        (306, 74),
    ];
    for (i, &at) in stay.iter().enumerate() {
        let (a, foot) = tree(w[i % 3], i % 3, season, kit::Stage::Full);
        s.stand(a, foot, at);
    }
    let go = [(124, 40), (160, 30), (196, 42), (96, 80), (152, 72)];
    for (i, &at) in go.iter().enumerate() {
        if later {
            continue;
        }
        let gone = i == 3;
        let stage = if gone {
            kit::Stage::Stump
        } else {
            kit::Stage::Full
        };
        let (mut a, foot) = tree(w[(i + 1) % 3], i % 3, season, stage);
        if !gone {
            ribbon(&mut a, foot);
        }
        s.stand(a, foot, at);
    }
    if later {
        s.home_at(1, 2, (160, 74));
        s.decor(Item::Bench, 0, (216, 84));
    } else {
        let rock = scenery::boulder(0, false, season, None, false);
        let foot = (rock.w / 2, rock.h - 1);
        s.stand(rock, foot, (232, 84));
        for (x, y) in [(250, 88), (216, 90)] {
            let a = scenery::stones(1, season);
            s.lay(&a, x - a.w / 2, y - a.h);
        }
        let log = scenery::log(0, season);
        s.lay(&log, 62, 84);
    }
    // The row along the road.
    for i in 0..7 {
        let at = (56 + i * 32, 144);
        let k = i as usize;
        if later {
            let (a, foot) = tree(Species::Birch, k % 3, season, kit::Stage::Young);
            s.stand(a, foot, at);
        } else {
            let (a, foot) = sapling(Species::Birch, k % 3, season);
            if i < 2 {
                s.stand(a, foot, at);
            } else if i < 6 {
                ghost(&mut s, &a, foot, at, 0.55);
            }
        }
    }
    s.folk = if later {
        vec![
            busy((120, 118), "cheery", 1, false, None),
            folk((196, 96), "bookish", 5),
        ]
    } else {
        vec![
            busy((134, 76), "sporty", 6, false, Some(Prop::Axe)),
            busy((212, 88), "gruff", 2, false, Some(Prop::Pick)),
            folk((104, 142), "gentle", 3),
        ]
    };
    shot(s, |u, k| {
        if !later {
            tools(u, 2, k);
            mouse(u, 438, 276);
        }
    })
}

/// A channel from the river to a pond, half dug and done.
fn water(later: bool) -> Canvas {
    let season = Season::Spring;
    let mut s = Stage::new(if later { &POND } else { &HALF }, season);
    // The way across comes by itself, as over any stream.
    crate::render::paint::bridge(&mut s.ground, 7 * TILE, 4 * TILE, true);
    if !later {
        pegs(&mut s, &PEGGED);
        let a = heap(34);
        s.stand(a, (17, 16), (212, 118));
        s.stand(heap(22), (11, 10), (238, 124));
    }
    for (i, at) in [(300, 34), (76, 40), (300, 150), (94, 160)]
        .into_iter()
        .enumerate()
    {
        let (a, foot) = tree(
            [Species::Fruit, Species::Birch, Species::Oak][i % 3],
            i % 3,
            season,
            kit::Stage::Full,
        );
        s.stand(a, foot, at);
    }
    s.home_at(3, 1, (150, 160));
    if later {
        s.decor(Item::Bench, 0, (228, 132));
        s.decor(Item::Lamp, 0, (184, 126));
    }
    s.folk = if later {
        vec![
            Folk {
                view: View::Back,
                ..folk((206, 122), "bookish", 5)
            },
            busy((120, 100), "cheery", 1, false, None),
        ]
    } else {
        for (x, y) in [(226, 90), (253, 104)] {
            s.things.push((y + 1, spade(), (x, y - 15)));
        }
        vec![
            busy((222, 90), "sporty", 6, false, None),
            busy((262, 104), "gruff", 2, true, None),
            busy((120, 100), "cheery", 1, false, None),
        ]
    };
    shot(s, |u, k| {
        if !later {
            tools(u, 3, k);
            mouse(u, 544, 156);
        }
    })
}

impl Stage {
    fn home_at(&mut self, roof: u8, door: u8, at: (i32, i32)) {
        self.dwelling(home(roof.into(), door.into()), at);
    }
}

pub fn all() -> Vec<(String, Canvas)> {
    vec![
        ("land-1-trees".into(), woods(false)),
        ("land-2-trees-later".into(), woods(true)),
        ("land-3-water".into(), water(false)),
        ("land-4-water-later".into(), water(true)),
    ]
}
