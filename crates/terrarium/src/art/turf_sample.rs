//! The open ground at three strengths beside today's, near and far, drawn
//! from a town without a window.

use terrarium_core::{SimConfig, SimState};

use super::canvas::Canvas;
use super::kit::TILE;
use super::land_sample::scene;
use super::light_sample::at_hour;
use super::preview::Light;
use super::turf;
use super::water_sample::town;
use crate::render::lod::box_half;
use crate::render::paint;
use crate::render::paths::worn_paths;

type Tile = (i32, i32);

/// 20 x 11 tiles from `from`, with all that grows on them.
fn view(sim: &SimState, cfg: &SimConfig, from: Tile) -> Canvas {
    let season = sim.calendar(cfg).season;
    let mut s = scene(sim, cfg, from, 0.0);
    let painter = paint::Painter::with_town(season, Some(sim.camp.tile));
    let built: Vec<_> = sim.buildings.iter().map(|b| (b.kind, b.tile)).collect();
    let worn = worn_paths(&sim.world, sim.camp.tile, &built, 40_000);
    let (x, y) = (from.0 * TILE, from.1 * TILE);
    painter.stamp_clutter(&mut s.ground, &sim.world, &worn, x, y, true);
    s.render(Light::Day).crop(0, 0, 1280, 704)
}

/// As the game draws it at 8 pixels to a tile.
fn far(sim: &SimState, cfg: &SimConfig, from: Tile) -> Canvas {
    let mut all = Canvas::new(640, 352);
    let part = |i: i32, j: i32| {
        let c = view(sim, cfg, (from.0 + 20 * i, from.1 + 11 * j));
        let mut c = Canvas::from_rgba(c.w / 4, c.h / 4, &every(&c, 4)).expect("whole");
        c = Canvas::from_rgba(
            c.w / 2,
            c.h / 2,
            &box_half(&c.rgba(), c.w as u32, c.h as u32),
        )
        .expect("whole");
        (i, j, c)
    };
    std::thread::scope(|t| {
        let rows = (0..4).map(|j| t.spawn(move || (0..4).map(|i| part(i, j)).collect::<Vec<_>>()));
        for row in rows.collect::<Vec<_>>() {
            for (i, j, c) in row.join().expect("drawn") {
                all.draw(&c, i * 160, j * 88);
            }
        }
    });
    all
}

/// One pixel of every `k` x `k`.
fn every(c: &Canvas, k: i32) -> Vec<u8> {
    let at = (0..c.h / k).flat_map(|y| (0..c.w / k).map(move |x| (x * k, y * k)));
    at.flat_map(|(x, y)| {
        let [r, g, b] = c.rgb(x, y);
        [r, g, b, 255]
    })
    .collect()
}

pub fn all() -> Vec<(String, Canvas)> {
    let (cfg, sim) = town();
    let w = sim.world.width();
    let (cx, cy) = ((sim.camp.tile % w) as i32, (sim.camp.tile / w) as i32);
    let mut out = Vec::new();
    for (season, day) in [("summer", (7, 14)), ("winter", (1, 14))] {
        let mut s = sim.clone();
        at_hour(&mut s, &cfg, day, 12 * 60);
        for k in 0..=3u8 {
            turf::set_strength(k);
            for (place, at) in [("town", (cx - 10, cy - 7)), ("land", (cx + 18, cy - 8))] {
                out.push((format!("turf-{place}-{season}-{k}"), view(&s, &cfg, at)));
            }
            let from = (cx - 40, cy - 22);
            out.push((format!("turf-far-{season}-{k}"), far(&s, &cfg, from)));
        }
    }
    turf::set_strength(0);
    out
}
