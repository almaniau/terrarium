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
use super::canvas::Canvas;
use super::decor::Item;
use super::gather_sample::{VIEW, corner, with_cart};
use super::kit::{self, Species, TILE};
use super::land::{self, ribbon, sapling, tree};
use super::preview::Light;
use super::scenery;
use super::sprigs_sample::{
    Folk, SHELF, Stage, bars, folk, ghost, home, mouse, name, over, shelf, stands,
};
use super::ui_kit::{self as ui, Skin};
use super::year::Look;
use crate::hud::AT;
use crate::render::marks::{self, What};
use crate::render::paths::worn_paths;
use crate::render::{needs, paint};
use crate::shelf::{self, Shelf, Spot, Tool};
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
    let all = Tool::ALL.map(|t| land::model(t, Season::Summer));
    let names = ["Fell", "Clear", "Plant", "Water", "Raise", "Lower"];
    shelf(u, 316, k);
    for (i, (a, says)) in all.iter().zip(names).enumerate() {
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
    for (tool, job, r, most) in [
        (Tool::Fell, Job::Fell, 5, 12),
        (Tool::Clear, Job::Clear, 5, 6),
    ] {
        shelf.press(Spot::Shape(tool), &mut sim, &cfg);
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
    shelf.press(Spot::Shape(Tool::Plant), &mut sim, &cfg);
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
    let mut shots = |sim: &SimState, name: &str, shelf: Option<(&Shelf, usize)>| {
        out.push((format!("land-{name}"), of_town(sim, &cfg, from, shelf)));
    };
    shots(&sim, "5-shelf", Some((&Shelf::default(), 1)));
    shots(&sim, "6-asked", Some((&shelf, 1)));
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
    let mut painter = paint::Painter::with_town(Look::today(sim, cfg), Some(sim.camp.tile));
    painter.set_fields(&needs::fields(sim, cfg, None));
    let built: Vec<_> = sim.buildings.iter().map(|b| (b.kind, b.tile)).collect();
    let worn = worn_paths(&sim.world, sim.camp.tile, &built, 40_000);
    let (x, y) = (from.0 * TILE, from.1 * TILE);
    s.ground = painter.paint_window(&sim.world, &worn, x, y, VIEW.0 * TILE, VIEW.1 * TILE);
    s
}

/// The marks and heaps of a real town, on a picture of it from `from`.
pub(super) fn marked(s: &mut Stage, sim: &SimState, cfg: &SimConfig, from: (i32, i32)) {
    let (x, y) = (from.0 * TILE, from.1 * TILE);
    let view = Vec2::new(VIEW.0 as f32, VIEW.1 as f32);
    let corner = Vec2::new(from.0 as f32, from.1 as f32);
    for lot in marks::lots(sim, corner, corner + view) {
        if let (Some(open), Some(What::Bare(k))) = (lot.bare, lot.earth().map(|e| e.what)) {
            let at = (lot.tile.0 * TILE - x, lot.tile.1 * TILE - y);
            s.ground.draw(&land::bare(open, k / 16).0, at.0, at.1);
        }
        for (r, color, solid) in lot.parts() {
            s.ground.rect_a(r.0 - x, r.1 - y, r.2, r.3, color, solid);
        }
    }
    for m in marks::seen(sim, corner, corner + view) {
        let at = (m.foot.0 - x, m.foot.1 - y);
        let (a, foot) = match m.what {
            What::Ribbon => ribbon(),
            What::Flag => land::flag(),
            What::Stake => land::stake(),
            What::Peg => land::peg(),
            What::Heap(earth) => land::heap(earth),
            What::Bare(_) => continue,
            What::ToCome(k) => {
                let kind = paint::GROVE[k / kit::TREE_LOOKS];
                let (a, foot) = sapling(kind, k % kit::TREE_LOOKS, Look::today(sim, cfg));
                ghost(s, &a, foot, at, 0.55);
                continue;
            }
        };
        s.stand(a, foot, at);
    }
}

pub(super) fn of_town(
    sim: &SimState,
    cfg: &SimConfig,
    from: (i32, i32),
    shelf: Option<(&Shelf, usize)>,
) -> Canvas {
    let mut s = scene(sim, cfg, from, 0.0);
    marked(&mut s, sim, cfg, from);
    let mut c = s.render(Light::Day).crop(0, 0, 1280, 720);
    let k = ui::skin(false);
    let Some((on, i)) = shelf else {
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
    let spot = l.slot(i).expect("the shelf is there").center();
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
    ]
}
