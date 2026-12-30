//! Homes in four steps, for approval: side by side, in every wall, roof, and
//! door, and in a real town (`TERRARIUM_TOWN`, a copy of a save).

use terrarium_core::SimState;
use terrarium_core::build::Lot;
use terrarium_core::camp::BuildingKind;
use terrarium_core::homes::{Fine, Upgrade};
use terrarium_core::time::Season;

use super::canvas::Canvas;
use super::gather_sample::corner;
use super::grand::{Grand, WALLS};
use super::homes::{Home, Warmth};
use super::light_sample::{at_hour, view};
use super::move_sample::{asked, put};
use super::preview::Light;
use super::sprigs_sample::{Folk, Stage, ZOOM, folk, over};
use super::ui_kit as ui;
use super::water_sample;
use crate::shelf::{NAME_H, plate, plate_w};
use crate::tend::Button;

fn step(n: u8, walls: u8, roof: usize) -> Home {
    Home {
        big: n == 1,
        warmth: if n == 0 {
            Warmth::Plain
        } else {
            Warmth::Hearth
        },
        roof,
        grand: Grand {
            step: n.saturating_sub(1),
            walls,
            ..Grand::default()
        },
        ..Home::default()
    }
}

/// `homes` in rows on the grass, each with its name under it.
fn sheet(homes: &[(Home, &str)], across: i32, people: &[Folk], season: Season) -> Canvas {
    let (cell, tall) = (320 / across, 98);
    let rows = (homes.len() as i32 + across - 1) / across;
    let grass = ["...................."].repeat((rows * tall / 16 + 1) as usize);
    let mut s = Stage::new(&grass, season);
    let at = |i: usize| {
        let (x, y) = (i as i32 % across, i as i32 / across);
        (x * cell + cell / 2, y * tall + 78)
    };
    for (i, (h, _)) in homes.iter().enumerate() {
        s.dwelling(*h, at(i));
    }
    s.folk.extend(people.iter().copied());
    let mut c = s.render(Light::Day);
    let k = ui::skin(false);
    let (w, h) = (c.w / 2, c.h / 2);
    over(&mut c, 0, 0, w, h, |u| {
        for (i, (_, name)) in homes.iter().enumerate() {
            let (x, y) = at(i);
            let half = ZOOM / 2;
            plate(
                u,
                x * half - plate_w(name) / 2,
                y * half + NAME_H / 2,
                name,
                &k,
            );
        }
    });
    c
}

/// One home of the town as it is played: asked about, paid for, built, and
/// then dressed.
fn played() -> Vec<(String, Canvas)> {
    let (cfg, mut sim) = water_sample::town();
    at_hour(&mut sim, &cfg, (7, 10), 11 * 60);
    let big = |id: &u32| sim.estate.lot(*id).big;
    let homes = sim.buildings.iter().filter(|b| b.kind == BuildingKind::Hut);
    let ids: Vec<u32> = homes.map(|b| b.id).collect();
    let id = ids.iter().copied().find(big).unwrap_or(ids[0]);
    sim.overseer.grant(20_000, &cfg.economy);
    let _ = sim.improve(id, Upgrade::Bigger, &cfg);
    let mut out = Vec::new();
    let mut shot = |name: &str, sim: &mut SimState, paint: bool, on: Button| {
        out.push((
            format!("steps-play-{name}"),
            asked(sim, &cfg, id, (paint, on)),
        ));
    };
    shot("1-next", &mut sim, false, Button::Grow(1));
    for (n, name) in [(1, "2-site"), (2, "4-site")] {
        sim.save_for(id, u32::MAX, &cfg).expect("it is paid for");
        shot(name, &mut sim, false, Button::Brush);
        for _ in 0..cfg.time.ticks_per_day + 5 {
            sim.step(&cfg);
        }
        assert_eq!(sim.fine(id).step, n);
        at_hour(&mut sim, &cfg, (7, 10 + u32::from(n)), 11 * 60);
        if n == 1 {
            sim.improve(id, Upgrade::Walls(3), &cfg).expect("it can");
            shot("3-walls", &mut sim, true, Button::Do(Upgrade::Walls(2)));
        }
    }
    sim.improve(id, Upgrade::Crown(2), &cfg).expect("it can");
    shot("5-shapes", &mut sim, true, Button::Do(Upgrade::Arch(1)));
    out
}

pub fn all() -> Vec<(String, Canvas)> {
    let four = [
        (step(0, 0, 0), "Cottage"),
        (step(1, 0, 0), "House"),
        (step(2, 0, 0), "Two floors"),
        (step(3, 0, 0), "Manor"),
    ];
    let people = [folk((66, 84), "forager", 3), folk((238, 84), "tinkerer", 7)];
    let mut out = vec![
        ("steps-1".into(), sheet(&four, 4, &people, Season::Summer)),
        ("steps-1-snow".into(), sheet(&four, 4, &[], Season::Winter)),
    ];
    let walls: Vec<(Home, &str)> = (0..8)
        .map(|i| {
            let w = i % 7;
            let roof = [0, 0, 1, 2, 3, 1, 4, 0][usize::from(i)];
            (
                step(if i == 7 { 3 } else { 2 }, if i == 7 { 1 } else { w }, roof),
                if i == 7 {
                    "Timber"
                } else {
                    WALLS[usize::from(w)]
                },
            )
        })
        .collect();
    out.push((
        "steps-2-walls".into(),
        sheet(&walls, 4, &[], Season::Summer),
    ));
    let shape = |n, walls, roof, crown, arch, door| {
        let mut h = step(n, walls, roof);
        (h.grand.crown, h.grand.arch, h.door) = (crown, arch, door);
        h
    };
    let shapes = [
        (shape(3, 0, 0, 0, 0, 0), "Shingles"),
        (shape(3, 1, 4, 1, 1, 2), "Thatch"),
        (shape(3, 3, 1, 2, 2, 1), "Bell roof"),
        (shape(2, 0, 0, 0, 0, 0), "Square door"),
        (shape(2, 1, 4, 1, 1, 2), "Round door"),
        (shape(2, 3, 1, 2, 2, 1), "Double door"),
    ];
    out.push((
        "steps-3-shapes".into(),
        sheet(&shapes, 3, &[], Season::Summer),
    ));

    out.extend(played());
    let (cfg, mut sim) = water_sample::town();
    let mut homes: Vec<(i32, u32)> = sim
        .buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::Hut)
        .map(|b| (b.tile as i32, b.id))
        .collect();
    homes.sort_unstable();
    let mixed = [
        shape(2, 2, 1, 0, 0, 1),
        shape(1, 0, 0, 0, 0, 0),
        shape(2, 4, 3, 0, 1, 2),
        shape(3, 0, 0, 0, 2, 0),
        shape(2, 1, 4, 1, 1, 3),
        shape(1, 0, 2, 0, 0, 0),
        shape(0, 0, 0, 0, 0, 0),
    ];
    let show = |sim: &mut SimState, all: &dyn Fn(usize) -> Home| {
        (sim.estate.lots, sim.fine) = (Vec::new(), Vec::new());
        for (i, &(_, building)) in homes.iter().enumerate() {
            let h = all(i);
            sim.estate.lots.push(Lot {
                building,
                big: h.big,
                hearth: h.warmth == Warmth::Hearth,
                roof: h.roof as u8,
                door: h.door as u8,
                ..Lot::default()
            });
            sim.fine.push(Fine {
                building,
                step: h.grand.step,
                until: u64::from(h.site) * u64::MAX,
                walls: h.grand.walls,
                crown: h.grand.crown,
                arch: h.grand.arch,
                ..Fine::default()
            });
        }
        sim.estate.lots.sort_by_key(|l| l.building);
        sim.fine.sort_by_key(|f| f.building);
    };
    let from = corner(&sim, sim.camp.tile);
    let from = (from.0, from.1 - 1);
    at_hour(&mut sim, &cfg, (7, 10), 13 * 60);
    out.push(("steps-4-now".into(), view(&sim, &cfg, from, false, 1)));
    show(&mut sim, &|i| mixed[i % mixed.len()]);
    out.push(("steps-5-town".into(), view(&sim, &cfg, from, false, 1)));
    show(&mut sim, &|i| Home {
        roof: i % 5,
        ..step(3, (i % 7) as u8, 0)
    });
    out.push(("steps-6-manors".into(), view(&sim, &cfg, from, false, 1)));
    show(&mut sim, &|i| mixed[i % mixed.len()]);
    at_hour(&mut sim, &cfg, (7, 10), 21 * 60 + 30);
    out.push(("steps-7-night".into(), view(&sim, &cfg, from, false, 1)));
    at_hour(&mut sim, &cfg, (1, 20), 13 * 60);
    out.push(("steps-8-snow".into(), view(&sim, &cfg, from, false, 1)));

    // The same homes with room around them: two streets.
    at_hour(&mut sim, &cfg, (7, 10), 13 * 60);
    let away = [
        (BuildingKind::Farm, (-14, 9)),
        (BuildingKind::Farm, (13, 9)),
        (BuildingKind::Storehouse, (-13, -4)),
        (BuildingKind::Well, (3, 1)),
    ];
    let mut others: Vec<(BuildingKind, u32)> =
        sim.buildings.iter().map(|b| (b.kind, b.id)).collect();
    for (kind, to) in away {
        if let Some(i) = others.iter().position(|b| b.0 == kind) {
            put(&mut sim, &cfg, others.remove(i).1, to);
        }
    }
    let streets = [
        (-8, -3),
        (-4, -3),
        (0, -3),
        (4, -3),
        (-7, 4),
        (-3, 4),
        (4, 4),
    ];
    for _ in 0..2 {
        for (h, to) in homes.iter().zip(streets) {
            put(&mut sim, &cfg, h.1, to);
        }
    }
    out.push(("steps-9-room".into(), view(&sim, &cfg, from, false, 1)));
    out
}
