//! A year in twelve looks, drawn from a town without a window: the edge of
//! the woods and the town month by month, beside the four seasons as they
//! are, and the lit firs by night.

use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState};

use super::canvas::{Canvas, Rgb};
use super::kit::{TILE, TREE_LOOKS};
use super::light_sample::{self, at_hour};
use super::sprigs_sample::ZOOM;
use super::turf_sample::{far, view};
use super::water_sample::town;
use super::year;
use crate::render::{clutter, paint};

const MONTHS: [(&str, u8, (u32, u32)); 13] = [
    ("01-jan", 1, (1, 14)),
    ("02-feb", 2, (2, 20)),
    ("03-mar", 3, (3, 14)),
    ("04-apr", 4, (4, 12)),
    ("05-may", 5, (5, 14)),
    ("06-jun", 6, (6, 14)),
    ("07-jul", 7, (7, 14)),
    ("08-aug", 8, (8, 14)),
    ("09-sep", 9, (9, 14)),
    ("10-oct", 10, (10, 14)),
    ("11-nov", 11, (11, 14)),
    ("12-dec-3", year::DUSTING, (12, 3)),
    ("12-dec-26", 12, (12, 26)),
];

/// Petals or leaves in the air about the trees in view.
fn drift(c: &mut Canvas, sim: &SimState, from: (i32, i32)) {
    let (x0, y0) = (from.0 * TILE, from.1 * TILE);
    let all = paint::stands(
        &sim.world,
        Some(sim.camp.tile),
        from.0 - 1,
        from.1,
        from.0 + 20,
        from.1 + 13,
    );
    for s in &all {
        let Some((_, cols)) = year::fallen(s) else {
            continue;
        };
        let petals = year::look() == 4;
        for k in 0..if petals { 3 } else { 1 } {
            let t = 40.0 + k as f32 * 1.7;
            let of = paint::Stand {
                look: s.look % TREE_LOOKS,
                ..*s
            };
            if let Some(((x, y), _)) = clutter::leaf(&of, Season::Autumn, t) {
                let aside = if petals { 6.0 * k as f32 } else { 0.0 };
                let col: Rgb = cols[(s.tile as usize + k) % 3];
                let (x, y) = ((x + aside) as i32 - x0, y as i32 - y0);
                c.rect(x * ZOOM, y * ZOOM, 2 * ZOOM, ZOOM, col);
            }
        }
    }
}

fn near(sim: &SimState, cfg: &SimConfig, from: (i32, i32)) -> Canvas {
    let mut c = view(sim, cfg, from);
    if year::look() > 0 {
        drift(&mut c, sim, from);
    }
    c
}

/// The lights on the firs keep their color in the dark, and glow a little.
fn by_night(sim: &SimState, cfg: &SimConfig, from: (i32, i32)) -> Canvas {
    let day = view(sim, cfg, from);
    let mut c = light_sample::view(sim, cfg, from, false, 4).crop(0, 0, 1280, 704);
    let on = |x: i32, y: i32| year::BULBS.contains(&day.rgb(x, y));
    let spots = (0..c.h / ZOOM).flat_map(|y| (0..c.w / ZOOM).map(move |x| (x * ZOOM, y * ZOOM)));
    let spots: Vec<_> = spots.filter(|&(x, y)| on(x + 1, y + 1)).collect();
    for &(x, y) in &spots {
        c.glow(x + 2, y + 2, 6 * ZOOM, day.rgb(x + 1, y + 1), 0.05);
    }
    for &(x, y) in &spots {
        c.rect(x, y, ZOOM, ZOOM, day.rgb(x + 1, y + 1));
    }
    c
}

pub fn all() -> Vec<(String, Canvas)> {
    let (cfg, sim) = town();
    let w = sim.world.width();
    let (cx, cy) = ((sim.camp.tile % w) as i32, (sim.camp.tile / w) as i32);
    let (edge, wide) = ((cx - 18, cy - 8), (cx - 40, cy - 22));
    let mut out = Vec::new();
    for (name, look, day) in MONTHS {
        let mut s = sim.clone();
        at_hour(&mut s, &cfg, day, 12 * 60);
        if matches!(look, 1 | 4 | 7 | 10) {
            year::set_look(0);
            out.push((format!("year-today-{name}"), near(&s, &cfg, edge)));
        }
        year::set_look(look);
        out.push((format!("year-edge-{name}"), near(&s, &cfg, edge)));
        out.push((format!("year-far-{name}"), far(&s, &cfg, wide)));
        if look == 12 {
            at_hour(&mut s, &cfg, day, 21 * 60 + 30);
            let woods = (edge.0 - 5, edge.1 + 1);
            out.push(("year-night-dec-26".into(), by_night(&s, &cfg, woods)));
        }
    }
    year::set_look(0);
    out
}
