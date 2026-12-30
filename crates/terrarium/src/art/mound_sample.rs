//! A whole mound of a real town coming down from its rim: as it is, partly
//! down, and gone. `TERRARIUM_TOWN` is a copy of a save.

use terrarium_core::SimState;

use super::canvas::Canvas;
use super::gather_sample::corner;
use super::light_sample::{at_hour, view};
use super::water_sample;

/// Tiles south of the fire where the mound begins and ends, and how far it
/// goes to either side.
const MOUND: (u32, u32, u32) = (18, 48, 28);
/// Tiles south of the fire in the middle of the picture.
const SEEN: u32 = 23;
/// Days away until each picture.
const DAYS: [u32; 3] = [0, 4, 40];

pub fn all() -> Vec<(String, Canvas)> {
    let (cfg, mut sim) = water_sample::town();
    let w = sim.world.width();
    let fire = sim.camp.tile;
    let mut out = Vec::new();
    let picture = |sim: &SimState| {
        let mut then = sim.clone();
        at_hour(&mut then, &cfg, (5, 10), 13 * 60);
        view(&then, &cfg, corner(sim, fire + SEEN * w), false, 1)
    };
    let mut day = 0;
    for until in DAYS {
        if until > 0 && sim.land.marks().is_empty() {
            for dy in MOUND.0..=MOUND.1 {
                for t in fire + dy * w - MOUND.2..=fire + dy * w + MOUND.2 {
                    if sim.world.level_at(t as usize) == 3 {
                        _ = sim.mark_level(t, 2, &cfg);
                    }
                }
            }
        }
        while day < until {
            sim.camp.food = 400;
            sim.quiet_day(&cfg);
            sim.step(&cfg);
            day += 1;
        }
        out.push((format!("mound-{until:02}"), picture(&sim)));
    }
    out
}
