//! Ponds and channels as the game itself makes them, without a window: asked
//! for on the shelf, being dug by the villagers, filled, and by night.

use macroquad::math::Vec2;
use terrarium_core::ai::{Action, Stage as Working};
use terrarium_core::camp::chebyshev;
use terrarium_core::land::Job;
use terrarium_core::villager::Villager;
use terrarium_core::{SimConfig, SimState, save};

use super::canvas::Canvas;
use super::gather_sample::{self, VIEW, corner};
use super::land_sample::of_town;
use super::light_sample::{at_hour, view};
use crate::shelf::{Shelf, Spot, Tool};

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

/// The rows of it, each a drag from west to east.
fn rows(at: (i32, i32)) -> impl Iterator<Item = ((i32, i32), i32)> {
    POND.iter().enumerate().map(move |(y, r)| {
        let first = r.find('#').unwrap_or_default() as i32;
        let n = r.matches('#').count() as i32;
        ((at.0 + first, at.1 + y as i32), n)
    })
}

pub(super) fn town() -> (SimConfig, SimState) {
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

/// Where most of the pond can be asked for, near the fire.
fn place(sim: &mut SimState, cfg: &SimConfig) -> (i32, i32) {
    let w = sim.world.width();
    let (fx, fy) = ((sim.camp.tile % w) as i32, (sim.camp.tile / w) as i32);
    let mut open = std::collections::HashMap::new();
    let mut best = (0, 0, (fx, fy));
    for dy in -14..=14 {
        for dx in -22..=12 {
            let at = (fx + dx, fy + dy);
            let far = (at.0 + 5 - fx).pow(2) + (at.1 + 3 - fy).pow(2);
            if far < 36 {
                continue;
            }
            let tiles = rows(at).flat_map(|((x, y), n)| (x..x + n).map(move |x| (x, y)));
            let mut can = |(x, y): &(i32, i32)| {
                let t = *y as u32 * w + *x as u32;
                *open
                    .entry(t)
                    .or_insert_with(|| sim.can_mark(t, Job::Dig, cfg).is_ok())
            };
            let n = tiles.filter(&mut can).count();
            if (n, -far) > (best.0, best.1) {
                best = (n, -far, at);
            }
        }
    }
    best.2
}

/// Go on until `done`, or for `days`, with enough to eat.
pub(super) fn until(
    sim: &mut SimState,
    cfg: &SimConfig,
    days: u32,
    done: impl Fn(&SimState) -> bool,
) {
    for _ in 0..days * cfg.time.ticks_per_day {
        if done(sim) {
            return;
        }
        sim.camp.food = sim.camp.food.max(200);
        sim.step(cfg);
    }
}

pub fn all() -> Vec<(String, Canvas)> {
    let (cfg, mut sim) = town();
    at_hour(&mut sim, &cfg, (6, 14), 9 * 60);
    let at = place(&mut sim, &cfg);
    let w = sim.world.width();
    let from = corner(&sim, (at.1 + 3) as u32 * w + (at.0 + 5) as u32);
    let mut shelf = Shelf::default();
    shelf.press(Spot::Land, &mut sim, &cfg);
    shelf.press(Spot::Shape(Tool::Water), &mut sim, &cfg);
    let center = |x: i32, y: i32| Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
    for ((x, y), n) in rows(at) {
        shelf.shape(center(x, y), true, true, &mut sim, &cfg);
        shelf.shape(center(x + n - 1, y), false, false, &mut sim, &cfg);
    }
    let asked = sim.land.marks().len();
    let mut out = Vec::new();
    let mut shot = |sim: &SimState, name: &str, shelf: Option<(&Shelf, usize)>| {
        let picture = of_town(sim, &cfg, from, shelf);
        out.push((format!("water-{name}"), picture));
    };
    shot(&sim, "1-asked", Some((&shelf, 3)));

    let at_it = |v: &&Villager| {
        let (x, y) = ((v.tile % w) as i32 - from.0, (v.tile / w) as i32 - from.1);
        (1..VIEW.0 - 2).contains(&x)
            && (2..VIEW.1 - 2).contains(&y)
            && v.task.stage == Working::Work
            && v.task.action == Action::DigOut
    };
    until(&mut sim, &cfg, 6, |s| {
        s.land.marks().len() * 2 < asked && s.villagers.iter().filter(at_it).count() > 1
    });
    shot(&sim, "2-at-it", None);
    let wet = |s: &SimState| {
        let mut dug = s.digs.dug();
        s.land.marks().is_empty() && dug.all(|(_, wet)| wet)
    };
    until(&mut sim, &cfg, 20, wet);
    at_hour(&mut sim, &cfg, (6, 14), 11 * 60);
    shot(&sim, "3-filled", None);

    // Some of it is filled in again.
    let mut less = sim.clone();
    let mut again = Shelf::default();
    again.press(Spot::Land, &mut less, &cfg);
    again.press(Spot::Shape(Tool::Water), &mut less, &cfg);
    for ((x, y), n) in rows(at).skip(4) {
        again.shape(center(x, y), true, true, &mut less, &cfg);
        again.shape(center(x + n - 1, y), false, false, &mut less, &cfg);
    }
    shot(&less, "4-less", Some((&again, 4)));

    // By night, with lamps from the shop beside it.
    let lamp = cfg.catalog.things.iter().find(|t| t.key == "lamp");
    let lamp = lamp.expect("lamps are sold").id;
    sim.overseer.grant(500, &cfg.economy);
    let mut by: Vec<u32> = (0..sim.world.len() as u32).collect();
    by.retain(|&t| {
        sim.world
            .neighbors4(t as usize)
            .any(|n| sim.world.dug_at(n))
    });
    let mut lamps: Vec<u32> = Vec::new();
    for t in by {
        let near = |&l: &u32| chebyshev(w, l, t) < 5;
        if !lamps.iter().any(near) && sim.place(lamp, t, 0, &cfg).is_ok() {
            lamps.push(t);
        }
    }
    at_hour(&mut sim, &cfg, (6, 14), 21 * 60 + 10);
    let night = view(&sim, &cfg, from, false, 1);
    at_hour(&mut sim, &cfg, (1, 14), 11 * 60);
    shot(&sim, "6-winter", None);
    out.insert(4, ("water-5-night".into(), night));
    out
}
