//! Rain on a real town while the view glides over it, one picture for each
//! moment: by day, at night, and by the water. `TERRARIUM_TOWN` is a copy of a
//! save.

use super::canvas::{Canvas, hex};
use super::gather_sample::corner;
use super::light_sample::{at_hour, view};
use super::{trouble, water_sample};

const ZOOM: i32 = 4;
const TILE: i32 = 16;
/// Moments, how many there are in a second, and what is seen of the town.
const FRAMES: i32 = 40;
const RATE: f64 = 20.0;
const SEEN: (i32, i32) = (960, 540);

pub fn all() -> Vec<(String, Canvas)> {
    let (cfg, sim) = water_sample::town();
    let w = sim.world.width() as i32;
    let water = |x: i32, y: i32| sim.world.terrain_at((y * w + x) as usize).is_water();
    let fire = ((sim.camp.tile as i32 % w), (sim.camp.tile as i32 / w));
    let far = |t: &u32| (*t as i32 % w - fire.0).pow(2) + (*t as i32 / w - fire.1).pow(2);
    let wet = |t: &u32| sim.world.terrain_at(*t as usize).is_water();
    let shore = (0..sim.world.len() as u32).filter(wet).min_by_key(far);
    let shore = shore.unwrap_or(sim.camp.tile);
    let mut out = Vec::new();
    let scenes = [
        ("day", 13 * 60, sim.camp.tile),
        ("night", 22 * 60, sim.camp.tile),
        ("water", 13 * 60, shore),
    ];
    for (name, minute, spot) in scenes {
        let from = corner(&sim, spot);
        let mut then = sim.clone();
        at_hour(&mut then, &cfg, (5, 10), minute);
        let mut town = view(&then, &cfg, from, false, 1);
        if name != "night" {
            town.multiply(hex(0xc4cfe0));
        }
        for i in 0..FRAMES {
            // The view goes a texel to the right each time.
            let (dx, dy) = (20 + i, 22);
            let mut c = town.crop(dx * ZOOM, dy * ZOOM, SEEN.0, SEEN.1);
            let at = (from.0 * TILE + dx, from.1 * TILE + dy);
            trouble::rain(&mut c, ZOOM, 9.0 + f64::from(i) / RATE, at, water);
            out.push((format!("rain-{name}-{i:02}"), c));
        }
    }
    out
}
