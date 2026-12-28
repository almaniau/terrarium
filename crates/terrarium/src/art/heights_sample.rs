//! A mound, what Dig makes of it, and ground brought up and down beside each
//! other, drawn without a window.

use terrarium_core::camp::chebyshev;
use terrarium_core::{SimConfig, SimState};

use super::canvas::Canvas;
use super::kit::TILE;
use super::land_sample::{marked, scene};
use super::light_sample::at_hour;
use super::preview::Light;
use super::water_sample::{town, until};

type Tile = (i32, i32);

pub(super) fn xy(sim: &SimState, t: u32) -> Tile {
    let w = sim.world.width();
    ((t % w) as i32, (t / w) as i32)
}

/// The tiles of the mound nearest the fire.
pub(super) fn mound(sim: &SimState) -> Vec<u32> {
    let w = sim.world.width();
    let level = |t: u32| sim.world.level_at(t as usize);
    let mut near: Vec<u32> = (0..sim.world.len() as u32).collect();
    near.retain(|&t| chebyshev(w, t, sim.camp.tile) < 30);
    near.sort_by_key(|&t| chebyshev(w, t, sim.camp.tile));
    for &t in &near {
        let mut all = vec![t];
        let mut next = 0;
        while let Some(&a) = all.get(next).filter(|_| all.len() < 40) {
            next += 1;
            let sides = sim.world.neighbors4(a as usize).map(|n| n as u32);
            let more: Vec<u32> = sides.filter(|&n| level(n) == level(t)).collect();
            all.extend(
                more.into_iter()
                    .filter(|n| !all.contains(n))
                    .collect::<Vec<_>>(),
            );
        }
        if (6..40).contains(&all.len()) && level(t) > 0 {
            return all;
        }
    }
    near[..9].to_vec()
}

fn view(sim: &SimState, cfg: &SimConfig, from: Tile) -> Canvas {
    let mut s = scene(sim, cfg, from, 0.0);
    marked(&mut s, sim, cfg, from);
    s.render(Light::Day).crop(0, 0, 1280, 720)
}

pub fn all() -> Vec<(String, Canvas)> {
    let (cfg, mut sim) = town();
    at_hour(&mut sim, &cfg, (11, 14), 11 * 60);
    let tiles = mound(&sim);
    let (x, y) = xy(&sim, tiles[0]);
    let from = (x - 9, y - 6);
    let mut out = vec![("heights-1-mound".into(), view(&sim, &cfg, from))];
    let mut asked = sim.clone();
    for &t in &tiles {
        if let Some(to) = asked.world.level_at(t as usize).checked_sub(1) {
            let _ = asked.mark_level(t, to, &cfg);
        }
    }
    // And a block that goes up, and one that goes down, on the flat.
    let w = sim.world.width() as i32;
    let is = |t: u32| sim.world.level_at(t as usize);
    let block = |(x, y): Tile| {
        let all = (0..3).flat_map(move |b| (0..4).map(move |a| (x + a, y + b)));
        all.map(move |(x, y)| (y * w + x) as u32)
    };
    for by in [1i32, -1] {
        let near = (-7..7).flat_map(|b| (-14..12).map(move |a| (x + a, y + b)));
        let mut spots: Vec<Tile> = near.collect();
        spots.sort_by_key(|p| (p.0 - x).abs() + (p.1 - y).abs());
        for p in spots {
            let to = |t: u32| (i32::from(is(t)) + by).max(0) as u8;
            let flat = block(p).all(|t| is(t) == is(block(p).next().unwrap_or(t)));
            let mut trial = asked.clone();
            if flat && block(p).all(|t| trial.mark_level(t, to(t), &cfg).is_ok()) {
                asked = trial;
                break;
            }
        }
    }
    out.push(("heights-2-asked".into(), view(&asked, &cfg, from)));
    until(&mut asked, &cfg, 20, |s| s.land.marks().is_empty());
    for (day, name) in [
        ((6, 14), "summer"),
        ((11, 14), "autumn"),
        ((1, 14), "winter"),
    ] {
        at_hour(&mut asked, &cfg, day, 11 * 60);
        let c = view(&asked, &cfg, from);
        out.push((
            format!("heights-3-{name}"),
            c.crop(0, 0, 40 * 2 * TILE, 720),
        ));
    }
    out
}
