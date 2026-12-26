//! The look of villagers shaping the land, drawn without a window for
//! approval before any of it goes into the game: what is marked, who is at
//! it, and what comes of it.

use macroquad::math::Vec2;
use terrarium_core::ai::{Action, Stage as Working};
use terrarium_core::camp::chebyshev;
use terrarium_core::land::Job;
use terrarium_core::passage::Object;
use terrarium_core::time::{Hemisphere, Season, WorldClock, days_from_civil};
use terrarium_core::villager::Villager;
use terrarium_core::{SimConfig, SimState};

use super::acts::Prop;
use super::book::View;
use super::canvas::{Canvas, hex};
use super::decor::Item;
use super::gather_sample::{VIEW, corner, with_cart};
use super::kit::{self, O, Species, TILE};
use super::land::{self, EARTH, PEG, ribbon, sapling, spade, tree};
use super::preview::Light;
use super::scenery;
use super::sprigs_sample::{
    Folk, SHELF, Stage, bars, folk, ghost, home, mouse, name, over, shelf, stands,
};
use super::ui_kit::{self as ui, Skin};
use crate::hud::AT;
use crate::render::marks::{self, What};
use crate::render::paths::worn_paths;
use crate::render::{needs, paint};
use crate::shelf::{self, Shelf, Spot};
use crate::ui::{Layout, Mouse, Parts};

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

/// What was dug out, in a heap.
pub(super) fn heap(w: i32) -> Canvas {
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
pub(super) fn pegs(s: &mut Stage, tiles: &[(i32, i32)]) {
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

pub(super) fn busy(
    at: (i32, i32),
    who: &'static str,
    id: u32,
    left: bool,
    tool: Option<Prop>,
) -> Folk {
    Folk {
        view: View::Side,
        left,
        tool: tool.map(|t| (t, 1)),
        ..folk(at, who, id)
    }
}

/// What can be asked for, on the shelf: no prices, nobody pays for it.
pub(super) fn tools(u: &mut Canvas, on: usize, k: &Skin) {
    let [fell, rock, plant] = Job::ALL.map(|j| land::model(j, Season::Summer));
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

pub(super) fn shot(s: Stage, paint: impl FnOnce(&mut Canvas, &Skin)) -> Canvas {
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
            let (r, at) = ribbon();
            a.draw(&r, foot.0 - at.0, foot.1 - at.1);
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

/// The corner of a real town where it is asked for, by the game's own shelf,
/// marks, and ground: just marked, being seen to, and a week later.
fn town() -> Vec<(String, Canvas)> {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let mut sim = SimState::new(42, &cfg).unwrap();
    sim.clock = WorldClock::starting_at(
        days_from_civil(2026, 6, 2) * 86_400 + 8 * 3600,
        0,
        Hemisphere::North,
    );
    let day = cfg.time.ticks_per_day;
    for _ in 0..day * 9 / 4 {
        sim.step(&cfg);
    }
    let w = sim.world.width();
    let near = |s: &SimState, r: u32| {
        let all = (0..s.world.len() as u32).filter(|&t| chebyshev(w, t, s.camp.tile) <= r);
        let mut all: Vec<u32> = all.collect();
        all.sort_by_key(|&t| (chebyshev(w, t, s.camp.tile), t));
        all
    };
    // Rocks with trees by them.
    let of = |s: &SimState, t: u32, r: u32, what| {
        let all = near(s, 34).into_iter().filter(|&x| chebyshev(w, x, t) <= r);
        all.filter(|&x| s.world.object_at(x as usize) == Some(what))
            .count()
    };
    let score = |t: &u32| {
        let rocks = of(&sim, *t, 4, Object::Boulder).min(8);
        rocks * 3 + of(&sim, *t, 6, Object::Tree).min(30)
    };
    let mid = near(&sim, 14).into_iter().step_by(5).max_by_key(score);
    let mid = mid.expect("somewhere");
    let from = corner(&sim, mid);
    let mut shelf = Shelf::default();
    shelf.press(Spot::Land, &mut sim, &cfg);
    let center = |t: u32| Vec2::new((t % w) as f32 + 0.5, (t / w) as f32 + 0.5);
    for (job, r, most) in [(Job::Fell, 5, 12), (Job::Clear, 5, 6)] {
        shelf.press(Spot::Shape(job), &mut sim, &cfg);
        let there = near(&sim, 34).into_iter();
        let there: Vec<u32> = there.filter(|&t| chebyshev(w, t, mid) <= r).collect();
        for t in there {
            if sim.land.marks().iter().filter(|m| m.job == job).count() < most
                && sim.can_mark(t, job, &cfg).is_ok()
            {
                shelf.shape(center(t), true, true, &mut sim, &cfg);
                shelf.shape(center(t), false, false, &mut sim, &cfg);
            }
        }
    }
    // A row of trees, in one drag.
    shelf.press(Spot::Shape(Job::Plant), &mut sim, &cfg);
    let row = |s: &mut SimState, t: u32| {
        let ok = |t: u32| s.can_mark(t, Job::Plant, &cfg).is_ok();
        (t..t + 12).step_by(2).map(ok).filter(|&b| b).count()
    };
    let all = near(&sim, 34).into_iter();
    let rows: Vec<u32> = all.filter(|&t| chebyshev(w, t + 6, mid) <= 5).collect();
    let west = rows.into_iter().max_by_key(|&t| row(&mut sim, t)).unwrap();
    shelf.shape(center(west), true, true, &mut sim, &cfg);
    shelf.shape(center(west + 11), false, false, &mut sim, &cfg);
    let mut out = Vec::new();
    let mut shots = |sim: &SimState, name: &str, shelf: Option<&Shelf>| {
        out.push((format!("land-{name}"), of_town(sim, &cfg, from, shelf)));
    };
    shots(&sim, "5-shelf", Some(&Shelf::default()));
    shots(&sim, "6-asked", Some(&shelf));
    let n = sim.land.marks().len();
    for _ in 0..day {
        sim.camp.food = sim.camp.food.max(200);
        sim.step(&cfg);
        let at_it = |v: &&Villager| {
            let (x, y) = ((v.tile % w) as i32 - from.0, (v.tile / w) as i32 - from.1);
            (1..VIEW.0 - 2).contains(&x)
                && (2..VIEW.1 - 2).contains(&y)
                && matches!(v.task.stage, Working::Work)
                && matches!(v.task.action, Action::Fell | Action::Clear | Action::Plant)
        };
        if sim.land.marks().len() + 2 < n && sim.villagers.iter().filter(at_it).count() > 1 {
            break;
        }
    }
    shots(&sim, "7-at-it", None);
    for _ in 0..day * 8 {
        sim.step(&cfg);
    }
    while sim.calendar(&cfg).minute_of_day != 11 * 60 {
        sim.step(&cfg);
    }
    shots(&sim, "8-a-week-later", None);
    out
}

/// A real town around `from`, on its own ground, and how `dark` it is.
pub(super) fn scene(sim: &SimState, cfg: &SimConfig, from: (i32, i32), dark: f32) -> Stage {
    let season = sim.calendar(cfg).season;
    let mut s = with_cart(sim, cfg, season, from, (dark, false, &[]));
    let mut painter = paint::Painter::with_town(season, Some(sim.camp.tile));
    painter.set_fields(&needs::fields(sim, cfg, None));
    let built: Vec<_> = sim.buildings.iter().map(|b| (b.kind, b.tile)).collect();
    let worn = worn_paths(&sim.world, sim.camp.tile, &built, 40_000);
    let (x, y) = (from.0 * TILE, from.1 * TILE);
    s.ground = painter.paint_window(&sim.world, &worn, x, y, VIEW.0 * TILE, VIEW.1 * TILE);
    s
}

fn of_town(sim: &SimState, cfg: &SimConfig, from: (i32, i32), shelf: Option<&Shelf>) -> Canvas {
    let mut s = scene(sim, cfg, from, 0.0);
    let (x, y) = (from.0 * TILE, from.1 * TILE);
    let season = sim.calendar(cfg).season;
    let view = Vec2::new(VIEW.0 as f32, VIEW.1 as f32);
    let corner = Vec2::new(from.0 as f32, from.1 as f32);
    for m in marks::seen(sim, corner, corner + view) {
        let at = (m.foot.0 - x, m.foot.1 - y);
        let (a, foot) = match m.what {
            What::Ribbon => ribbon(),
            What::Flag => land::flag(),
            What::Stake => land::stake(),
            What::ToCome(k) => {
                let kind = paint::GROVE[k / kit::TREE_LOOKS];
                let (a, foot) = sapling(kind, k % kit::TREE_LOOKS, season);
                ghost(&mut s, &a, foot, at, 0.55);
                continue;
            }
        };
        s.stand(a, foot, at);
    }
    let mut c = s.render(Light::Day).crop(0, 0, 1280, 720);
    let k = ui::skin(false);
    let Some(on) = shelf else {
        over(&mut c, 0, 0, 640, 360, |u| bars(u, &k));
        return c;
    };
    let parts = Parts {
        sign: 126,
        clock: 78,
        shelf: on.spots().len(),
        ..Parts::default()
    };
    let l = Layout::new(Vec2::new(1280.0, 720.0), 2.0, &parts);
    let spot = l.slot(1).expect("the shelf is there").center();
    let pointed = Mouse {
        at: spot,
        down: false,
    };
    over(&mut c, 0, 0, 640, 360, |u| {
        bars(u, &k);
        for (a, f) in shelf::picture(on, &l, (sim, cfg), pointed) {
            let at = (f.at / 2.0).round();
            u.draw(&a, at.x as i32 - AT, at.y as i32 - AT);
        }
        mouse(u, (spot.x / 2.0) as i32, (spot.y / 2.0) as i32);
    });
    c
}

pub fn all() -> Vec<(String, Canvas)> {
    let mut out = town();
    out.extend(drawn());
    out
}

fn drawn() -> Vec<(String, Canvas)> {
    vec![
        ("land-1-trees".into(), woods(false)),
        ("land-2-trees-later".into(), woods(true)),
        ("land-3-water".into(), water(false)),
        ("land-4-water-later".into(), water(true)),
    ]
}
