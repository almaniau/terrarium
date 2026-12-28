//! A year in twelve looks, drawn from a town without a window: the edge of
//! the woods and the town month by month, and the lit firs by night.

use terrarium_core::time::Hemisphere;
use terrarium_core::{SimConfig, SimState};

use super::canvas::Canvas;
use super::kit::TILE;
use super::light_sample::{self, at_hour};
use super::sprigs_sample::ZOOM;
use super::turf_sample::{far, map, view};
use super::water_sample::town;
use super::year::{Falling, Look};
use crate::render::{clutter, paint};

const MONTHS: [(&str, (u32, u32)); 17] = [
    ("01-jan", (1, 14)),
    ("02-feb", (2, 20)),
    ("03-mar", (3, 14)),
    ("04-apr", (4, 14)),
    ("05-may", (5, 14)),
    ("06-jun", (6, 14)),
    ("07-jul", (7, 14)),
    ("08-aug", (8, 14)),
    ("09-sep", (9, 14)),
    ("10-oct", (10, 14)),
    ("11-nov", (11, 14)),
    ("12-dec-3", (12, 3)),
    ("12-dec-26", (12, 26)),
    // How one look becomes the next.
    ("x-mar-2", (3, 2)),
    ("x-mar-26", (3, 26)),
    ("x-apr-22", (4, 22)),
    ("x-nov-22", (11, 22)),
];

/// The town with the petals or leaves in the air about its trees.
fn near(sim: &SimState, cfg: &SimConfig, from: (i32, i32)) -> Canvas {
    let mut c = view(sim, cfg, from);
    let falling = Falling::on(Look::today(sim, cfg));
    let (x0, y0) = (from.0 * TILE, from.1 * TILE);
    let to = (from.0 + 20, from.1 + 13);
    let town = Some(sim.camp.tile);
    for s in paint::stands(&sim.world, town, from.0 - 1, from.1, to.0, to.1) {
        for k in 0..3 {
            if let Some(((x, y), col)) = clutter::leaf(&s, &falling, 40.0, k) {
                let (x, y) = (x as i32 - x0, y as i32 - y0);
                c.rect(x * ZOOM, y * ZOOM, 2 * ZOOM, ZOOM, col);
            }
        }
    }
    c
}

pub fn all() -> Vec<(String, Canvas)> {
    let (cfg, sim) = town();
    let w = sim.world.width();
    let (cx, cy) = ((sim.camp.tile % w) as i32, (sim.camp.tile / w) as i32);
    let (edge, wide) = ((cx - 18, cy - 8), (cx - 40, cy - 22));
    let mut out = Vec::new();
    for (name, day) in MONTHS {
        let mut s = sim.clone();
        at_hour(&mut s, &cfg, day, 12 * 60);
        assert_eq!(
            Look::today(&s, &cfg),
            Look::on(day.0, day.1, Hemisphere::North)
        );
        out.push((format!("year-edge-{name}"), near(&s, &cfg, edge)));
        out.push((format!("year-far-{name}"), far(&s, &cfg, wide)));
        out.push((format!("year-map-{name}"), map(&s, &cfg, wide)));
        if day == (12, 26) {
            at_hour(&mut s, &cfg, day, 21 * 60 + 30);
            for (place, from) in [("woods", (edge.0 - 5, edge.1 + 1)), ("town", edge)] {
                let c = light_sample::view(&s, &cfg, from, false, 1).crop(0, 0, 1280, 704);
                out.push((format!("year-night-{place}"), c));
            }
        }
    }
    out
}
