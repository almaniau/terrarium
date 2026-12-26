//! The look of ponds and channels the villagers dig, on the game's own ground
//! and without a window: asked for, half dug, filled, and by night.

use terrarium_core::camp::chebyshev;
use terrarium_core::{SimConfig, SimState, Terrain, save};

use super::acts::Prop;
use super::canvas::Canvas;
use super::decor::Item;
use super::gather_sample::{self, corner};
use super::kit::TILE;
use super::land::spade;
use super::land_sample::{busy, heap, pegs, scene, shot, tools};
use super::light_sample::{at_hour, view};
use super::sprigs_sample::{Folk, folk, mouse};

/// A pond that is wanted, and the channel out of it.
const POND: [&str; 7] = [
    "..###.........",
    ".######.......",
    "########......",
    "##############",
    "########......",
    ".######.......",
    "...##.........",
];

fn tiles(at: (i32, i32)) -> Vec<(i32, i32)> {
    let row = |(y, r): (usize, &&'static str)| {
        let on = r.char_indices().filter(|c| c.1 == '#');
        on.map(|(x, _)| (at.0 + x as i32, at.1 + y as i32))
            .collect::<Vec<_>>()
    };
    POND.iter().enumerate().flat_map(row).collect()
}

fn town() -> (SimConfig, SimState) {
    match std::env::var("TERRARIUM_TOWN") {
        Ok(p) => {
            let cfg = SimConfig::embedded().expect("the data is good");
            let bytes = std::fs::read(p).expect("a copy of a save");
            let sim = save::decode(&bytes, &cfg).expect("it opens").sim;
            (cfg.with_fast_clock(), sim)
        }
        Err(_) => gather_sample::town(),
    }
}

/// Where the pond fits best near the fire: open, level, and free ground.
fn place(sim: &SimState) -> (i32, i32) {
    let w = sim.world.width();
    let (fx, fy) = ((sim.camp.tile % w) as i32, (sim.camp.tile / w) as i32);
    let home = sim.world.level_at(sim.camp.tile as usize);
    let bad = |(x, y): (i32, i32)| {
        let all = tiles((x, y));
        let spoiled = |&(x, y): &(i32, i32)| {
            let i = sim.world.idx(x as u32, y as u32);
            let taken = |b: &terrarium_core::camp::Building| chebyshev(w, b.tile, i as u32) <= 2;
            sim.world.object_at(i).is_some()
                || sim.world.decor_at(i)
                || sim.world.crossing_at(i) != 0
                || sim.world.level_at(i) != home
                || sim.world.terrain_at(i) != Terrain::Grass
                || sim.buildings.iter().any(taken)
        };
        all.iter().filter(|t| spoiled(t)).count()
    };
    let spots = (-14..=14).flat_map(|dy| (-22..=12).map(move |dx| (fx + dx, fy + dy)));
    let far = |&(x, y): &(i32, i32)| (x + 5 - fx).pow(2) + (y + 3 - fy).pow(2);
    let spots = spots.filter(|s| far(s) >= 36);
    spots
        .min_by_key(|s| (bad(*s) * 100, far(s)))
        .expect("somewhere")
}

/// Dig `all` out, with water in it if `wet`.
fn dig(sim: &mut SimState, all: &[(i32, i32)], wet: bool) {
    for &(x, y) in all {
        let i = sim.world.idx(x as u32, y as u32);
        sim.world.set_dug(i, true);
        if wet {
            let has = |dx, dy| all.contains(&(x + dx, y + dy));
            let thin = !has(0, 1) && !has(0, -1);
            let kind = if thin {
                Terrain::River
            } else {
                Terrain::ShallowWater
            };
            sim.world.set_terrain(i, kind);
        }
    }
    sim.world.refresh_passage();
}

pub fn all() -> Vec<(String, Canvas)> {
    let (cfg, mut sim) = town();
    at_hour(&mut sim, &cfg, (6, 14), 11 * 60);
    let at = place(&sim);
    let want = tiles(at);
    let w = sim.world.width();
    let mid = ((at.1 + 3) as u32) * w + (at.0 + 5) as u32;
    let from = corner(&sim, mid);
    let here = |t: (i32, i32)| (t.0 - from.0, t.1 - from.1);
    let foot = |t: (i32, i32)| {
        let (x, y) = here(t);
        (x * TILE + 8, y * TILE + 14)
    };
    let mut out = Vec::new();

    let mut s = scene(&sim, &cfg, from, 0.0);
    pegs(&mut s, &want.iter().map(|&t| here(t)).collect::<Vec<_>>());
    let to = foot((at.0 + 13, at.1 + 3));
    out.push((
        "water-1-asked".into(),
        shot(s, |u, k| {
            tools(u, 3, k);
            mouse(u, to.0 * 2, to.1 * 2);
        }),
    ));

    // The western half is dug, the rest still to do.
    let split = |t: &&(i32, i32)| t.0 < at.0 + 5;
    let (done, left): (Vec<_>, Vec<_>) = want.iter().partition(|t| split(t));
    let mut half = sim.clone();
    dig(&mut half, &done, false);
    let mut s = scene(&half, &cfg, from, 0.0);
    pegs(&mut s, &left.iter().map(|&t| here(t)).collect::<Vec<_>>());
    for (w, dx, dy) in [(34, 11, 6), (22, 9, 7)] {
        let a = heap(w);
        let base = (a.w / 2, a.h - 1);
        s.stand(a, base, foot((at.0 + dx, at.1 + dy)));
    }
    let diggers = [((4, 2), "sporty", 6, false), ((5, 5), "gruff", 2, true)];
    for ((dx, dy), who, id, left) in diggers {
        let (x, y) = foot((at.0 + dx, at.1 + dy));
        s.things
            .push((y + 1, spade(), (x + if left { -9 } else { 4 }, y - 15)));
        s.folk.push(busy((x, y), who, id, left, None::<Prop>));
    }
    out.push(("water-2-at-it".into(), shot(s, |_, _| {})));

    // The day it is done, and a while later with a few things by it.
    let mut full = sim.clone();
    dig(&mut full, &want, true);
    out.push((
        "water-3-filled".into(),
        shot(scene(&full, &cfg, from, 0.0), |_, _| {}),
    ));
    let mut s = scene(&full, &cfg, from, 0.0);
    let set = [(Item::Lamp, (6, 7)), (Item::Lamp, (0, 0))];
    for (item, (dx, dy)) in set {
        s.decor(item, 0, foot((at.0 + dx, at.1 + dy)));
    }
    let (x, y) = foot((at.0 + 9, at.1 + 5));
    s.folk.push(Folk {
        view: super::book::View::Back,
        ..folk((x, y), "bookish", 5)
    });
    out.push(("water-4-later".into(), shot(s, |_, _| {})));

    // By night, with real lamps from the shop beside it.
    let lamp = cfg.catalog.things.iter().find(|t| t.key == "lamp");
    let lamp = lamp.expect("lamps are sold").id;
    full.overseer.grant(500, &cfg.economy);
    for (dx, dy) in [(0, 0), (6, 0), (4, 7), (9, 2)] {
        let near = [(0, 0), (1, 0), (-1, 0), (0, -1), (0, 1)];
        for (x, y) in near {
            let t = (at.1 + dy + y) as u32 * w + (at.0 + dx + x) as u32;
            if full.place(lamp, t, 0, &cfg).is_ok() {
                break;
            }
        }
    }
    at_hour(&mut full, &cfg, (6, 14), 21 * 60 + 10);
    out.push(("water-5-night".into(), view(&full, &cfg, from, false, 1)));
    at_hour(&mut full, &cfg, (1, 14), 11 * 60);
    out.push((
        "water-6-winter".into(),
        shot(scene(&full, &cfg, from, 0.0), |_, _| {}),
    ));
    out
}
