//! Water that runs over a ledge, asked for on the shelf and dug by the
//! villagers, drawn without a window.

use macroquad::math::Vec2;
use terrarium_core::{SimConfig, SimState};

use super::canvas::Canvas;
use super::gather_sample::VIEW;
use super::heights_sample::{mound, xy};
use super::kit::TILE;
use super::land_sample::{marked, scene};
use super::light_sample::at_hour;
use super::preview::Light;
use super::water_sample::{town, until};
use crate::render::falls;
use crate::shelf::{Shelf, Spot, Tool};

type Tile = (i32, i32);

fn view(sim: &SimState, cfg: &SimConfig, from: Tile, t: f64) -> Canvas {
    let mut s = scene(sim, cfg, from, 0.0);
    let w = sim.world.width();
    for f in falls::falls(sim) {
        for ((x, y, w, h), solid) in falls::foam(f, w, t) {
            let at = (x - from.0 * TILE, y - from.1 * TILE);
            s.ground.rect_a(at.0, at.1, w, h, falls::FOAM, solid);
        }
    }
    marked(&mut s, sim, cfg, from);
    s.render(Light::Day).crop(0, 0, 1280, 720)
}

/// Drags with Water over `stops`, one after the other, with the mouse held.
fn drag(sim: &mut SimState, cfg: &SimConfig, stops: &[Tile]) {
    let mut shelf = Shelf::default();
    shelf.press(Spot::Land, sim, cfg);
    shelf.press(Spot::Shape(Tool::Water), sim, cfg);
    let mid = |p: Tile| Vec2::new(p.0 as f32 + 0.5, p.1 as f32 + 0.5);
    for (i, &p) in stops.iter().enumerate() {
        shelf.shape(mid(p), i == 0, i + 1 < stops.len(), sim, cfg);
    }
}

pub fn all() -> Vec<(String, Canvas)> {
    let (cfg, mut sim) = town();
    at_hour(&mut sim, &cfg, (6, 14), 11 * 60);
    let tiles: Vec<Tile> = mound(&sim).iter().map(|&t| xy(&sim, t)).collect();
    let of = |f: fn(&Tile) -> i32| {
        let all = tiles.iter().map(f);
        (all.clone().min().unwrap_or(0), all.max().unwrap_or(0))
    };
    let ((x0, x1), (y0, y1)) = (of(|p| p.0), of(|p| p.1));
    let (x, y) = ((x0 + x1) / 2, (y0 + y1) / 2);
    let from = (x - VIEW.0 / 2, y - VIEW.1 / 2);
    // From the low ground to the south up over the mound, down again on its
    // east side, and to its west edge, where it falls on dry ground.
    for dx in 0..2 {
        let run: Vec<Tile> = (y0..=y1 + 4).rev().map(|b| (x + dx, b)).collect();
        drag(&mut sim, &cfg, &run);
    }
    for (b, end) in [(y, x1 + 4), (y + 1, x0)] {
        let step = (end - x).signum();
        let row: Vec<Tile> = (0..=(end - x).abs()).map(|k| (x + k * step, b)).collect();
        // It begins on water that is asked for: from outside in, then.
        let row: Vec<Tile> = row.into_iter().rev().collect();
        drag(&mut sim, &cfg, &row);
    }
    let mut out = vec![("falls-1-asked".to_string(), view(&sim, &cfg, from, 0.0))];
    until(&mut sim, &cfg, 25, |s| {
        s.land.marks().is_empty() && s.digs.dug().all(|(_, wet)| wet)
    });
    for (day, name) in [
        ((6, 14), "summer"),
        ((11, 14), "autumn"),
        ((1, 14), "winter"),
    ] {
        at_hour(&mut sim, &cfg, day, 11 * 60);
        out.push((format!("falls-2-{name}"), view(&sim, &cfg, from, 3.0)));
    }
    at_hour(&mut sim, &cfg, (6, 14), 11 * 60);
    for i in 0..16 {
        let t = 3.0 + f64::from(i) / 10.0;
        out.push((format!("falls-3-film-{i:02}"), view(&sim, &cfg, from, t)));
    }
    out
}
