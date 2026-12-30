//! The open ground in every season, from close up to the whole map, drawn
//! from a town without a window.

use terrarium_core::{SimConfig, SimState};

use super::canvas::Canvas;
use super::kit::TILE;
use super::land_sample::scene;
use super::light_sample::at_hour;
use super::preview::Light;
use super::water_sample::town;
use super::year::Look;
use crate::render::lod::box_half;
use crate::render::paint;
use crate::render::paths::worn_paths;

type Tile = (i32, i32);

/// 20 x 11 tiles from `from`, with all that grows on them.
pub(super) fn view(sim: &SimState, cfg: &SimConfig, from: Tile) -> Canvas {
    let mut s = scene(sim, cfg, from, 0.0);
    let painter = paint::Painter::with_town(Look::today(sim, cfg), Some(sim.camp.tile));
    let built: Vec<_> = sim.buildings.iter().map(|b| (b.kind, b.tile)).collect();
    let worn = worn_paths(&sim.world, sim.camp.tile, &built, 40_000);
    let (x, y) = (from.0 * TILE, from.1 * TILE);
    painter.stamp_clutter(&mut s.ground, &sim.world, &worn, x, y, true);
    s.render(Light::Day).crop(0, 0, 1280, 704)
}

/// As the game draws it at 8 pixels to a tile.
pub(super) fn far(sim: &SimState, cfg: &SimConfig, from: Tile) -> Canvas {
    far_of(from, |at| view(sim, cfg, at))
}

/// The same of any picture of 20 x 11 tiles.
pub(super) fn far_of(from: Tile, near: impl Fn(Tile) -> Canvas + Sync) -> Canvas {
    let mut all = Canvas::new(640, 352);
    let part = &|i: i32, j: i32| {
        let c = near((from.0 + 20 * i, from.1 + 11 * j));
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

/// The same land as [`far`], off the map of the world.
pub(super) fn map(sim: &SimState, cfg: &SimConfig, from: Tile) -> Canvas {
    let side = paint::map_side(&sim.world);
    let mut all = vec![0; (side * sim.world.height() * paint::MAP_PX * 4) as usize];
    paint::paint_map(&sim.world, Look::today(sim, cfg), &mut all);
    let px = paint::MAP_PX as i32;
    let row = |y: i32| {
        let a = ((from.1 * px + y) * side as i32 + from.0 * px) as usize * 4;
        a..a + (80 * px * 4) as usize
    };
    let part: Vec<u8> = (0..44 * px)
        .flat_map(|y| all[row(y)].iter().copied())
        .collect();
    let c = Canvas::from_rgba(80 * px, 44 * px, &part).expect("whole");
    c.scaled(8 / px)
}

pub fn all() -> Vec<(String, Canvas)> {
    let (cfg, sim) = town();
    let w = sim.world.width();
    let (cx, cy) = ((sim.camp.tile % w) as i32, (sim.camp.tile / w) as i32);
    let from = (cx - 40, cy - 22);
    let mut out = Vec::new();
    for (season, month) in [("spring", 4), ("summer", 7), ("autumn", 10), ("winter", 1)] {
        let mut s = sim.clone();
        at_hour(&mut s, &cfg, (month, 14), 12 * 60);
        for (place, at) in [("town", (cx - 10, cy - 7)), ("land", (cx + 18, cy - 8))] {
            out.push((format!("turf-{place}-{season}"), view(&s, &cfg, at)));
        }
        out.push((format!("turf-far-{season}"), far(&s, &cfg, from)));
        out.push((format!("turf-map-{season}"), map(&s, &cfg, from)));
    }
    out
}
