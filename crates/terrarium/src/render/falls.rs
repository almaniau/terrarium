//! Water on the move where it falls from one height to a lower one. The
//! ground has the fall itself (`kit::bake_window`); here are the bits of
//! foam that run down it and the splash where it lands.

use macroquad::prelude::*;
use terrarium_core::{SimState, World};

use super::paint::TILE_PX;
use crate::art::kit::LEDGE_FACE;
use crate::camera::Camera;

const TILE: i32 = TILE_PX as i32;
/// Bits of foam run down in each tile of a fall.
const DROPS: u32 = 7;
/// How fast they fall (texels a second), and how fast down a side.
const SPEED: f32 = 13.0;
const SLIDE: f32 = 9.0;
/// How far a slide down a side reaches.
const REACH: i32 = 6;
/// The splash changes this often in a second.
const SPLASH: f32 = 5.0;
pub const FOAM: [u8; 3] = [0xf4, 0xfb, 0xfc];
/// How far in from its end the edge of a fall may waver (texels).
const EDGE: i32 = 4;
/// A texel smaller than this on the screen (px) shows none of it.
const SMALLEST: f32 = 1.0;

/// Where the lower ground is, seen from the water.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    South,
    East,
    West,
}

/// A tile of higher water, and one side it falls down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fall {
    pub tile: u32,
    pub way: Way,
    /// Whether it goes on in the tile before this one, and in the next (to
    /// the right or down). Its edge wavers where it ends.
    pub on: (bool, bool),
}

/// The height of the water on tile `i`, if there is some. It runs on under a
/// bridge.
fn surface(world: &World, i: usize) -> Option<u8> {
    let water = world.terrain_at(i).is_water();
    water.then(|| world.surface_at(i))
}

/// Every fall there is. Only dug water and the rivers are ever higher than
/// other water.
pub fn falls(sim: &SimState) -> impl Iterator<Item = Fall> + '_ {
    let (world, w) = (&sim.world, sim.world.width() as usize);
    let rivers = world.leveled().keys().copied();
    let rivers = rivers.filter(|&t| world.river_at(t as usize));
    let dug = sim.digs.dug().map(|d| d.0);
    dug.chain(rivers).flat_map(move |tile| {
        let i = tile as usize;
        let is = surface(world, i).unwrap_or(0);
        // Nothing is dug at the very edge of the world, so all these are
        // there.
        let at = move |d: i64| (i as i64 + d) as usize;
        // On water or on dry ground.
        let lower = move |a: i64, b: i64| {
            let there = at(a + b);
            there < world.len() && world.surface_at(there) < is
        };
        let up = move |a: i64| at(a) < world.len() && surface(world, at(a)) == Some(is);
        let down = w as i64;
        let sides = [
            (down, 1, Way::South),
            (1, down, Way::East),
            (-1, down, Way::West),
        ];
        sides.into_iter().filter_map(move |(to, along, way)| {
            let on = |d: i64| up(d) && lower(to, d);
            let on = (on(-along), on(along));
            (is > 0 && lower(to, 0)).then_some(Fall { tile, way, on })
        })
    })
}

fn mix(a: u32, b: u32) -> u32 {
    let h = (a ^ b.wrapping_mul(0x9E37_79B9)).wrapping_mul(0x85EB_CA6B);
    h ^ (h >> 15)
}

/// The foam of a fall at `t`: rectangles in texels of the world, and how
/// solid each is.
pub fn foam(f: Fall, w: u32, t: f64) -> Vec<((i32, i32, i32, i32), f32)> {
    let (x, y) = ((f.tile % w) as i32 * TILE, (f.tile / w) as i32 * TILE);
    let mut out = Vec::new();
    // Where along the edge there surely is water.
    let from = if f.on.0 { 0 } else { EDGE };
    let room = TILE - from - if f.on.1 { 0 } else { EDGE };
    let (length, speed) = match f.way {
        Way::South => (LEDGE_FACE, SPEED),
        _ => (REACH, SLIDE),
    };
    let round = f64::from(length + 3) / f64::from(speed);
    for k in 0..DROPS {
        let h = mix(f.tile, k);
        let late = f64::from(h % 97) / 97.0;
        // Another place in the fall each time around.
        let turns = t / round + late;
        let gone = (turns.fract() * f64::from(length + 3)) as i32;
        let place = mix(h, (turns.floor() as i64 & 0xffff) as u32);
        let across = from + (place % room as u32) as i32;
        let long = 2 + (place >> 8) as i32 % 2;
        let (top, to) = ((gone - long).max(0), gone.min(length));
        if to <= top {
            continue;
        }
        let r = match f.way {
            Way::South => (x + across, y + TILE + top, 1, to - top),
            Way::East => (x + TILE + top, y + across, to - top, 1),
            Way::West => (x - to, y + across, to - top, 1),
        };
        out.push((r, 0.9));
    }
    // It never lands quite the same.
    let beat = (t * f64::from(SPLASH)) as i64 as u32;
    for k in 0..4 {
        let h = mix(mix(f.tile, 40 + k), beat.wrapping_add(k) / 2);
        let along = from + (h % (room as u32 - 1)) as i32;
        let off = (h >> 9) as i32 % 3;
        let r = match f.way {
            Way::South => (x + along, y + TILE + LEDGE_FACE + off, 2, 1),
            Way::East => (x + TILE + REACH + off, y + along, 1, 2),
            Way::West => (x - REACH - off - 1, y + along, 1, 2),
        };
        out.push((r, 0.75));
    }
    out
}

pub fn draw(sim: &SimState, t: f64, cam: &Camera, screen: Vec2) {
    let texel = cam.scale / TILE as f32;
    if texel < SMALLEST {
        return;
    }
    let (min, max) = cam.visible_world(screen);
    let w = sim.world.width();
    let near = |f: &Fall| {
        let at = vec2((f.tile % w) as f32, (f.tile / w) as f32);
        at.cmpge(min - 2.0).all() && at.cmple(max + 2.0).all()
    };
    let [r, g, b] = FOAM;
    for f in falls(sim).filter(near) {
        for ((x, y, w, h), solid) in foam(f, w, t) {
            let at = cam.world_to_screen(vec2(x as f32, y as f32) / TILE as f32, screen);
            let color = Color::from_rgba(r, g, b, (solid * 255.0) as u8);
            draw_rectangle(at.x, at.y, w as f32 * texel, h as f32 * texel, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foam_runs_down_and_stays_in_the_fall() {
        for way in [Way::South, Way::East, Way::West] {
            let on = (true, false);
            let f = Fall { tile: 205, way, on };
            let mut seen = std::collections::BTreeSet::new();
            for i in 0..600 {
                let all = foam(f, 100, f64::from(i) / 60.0);
                assert!(all.len() > 4, "{way:?}");
                for ((x, y, w, h), _) in all {
                    let (x, y) = (x - 5 * TILE, y - 2 * TILE);
                    assert!(w > 0 && h > 0);
                    let inside = match way {
                        Way::South => {
                            x >= 0 && x + w <= TILE && y >= TILE && y + h <= TILE + LEDGE_FACE + 3
                        }
                        Way::East => y >= 0 && y + h <= TILE && x >= TILE && x + w <= TILE + 9,
                        Way::West => y >= 0 && y + h <= TILE && x + w <= 0 && x >= -9,
                    };
                    assert!(inside, "{way:?} at {x},{y}");
                    seen.insert((x, y));
                }
            }
            assert!(seen.len() > 50, "{way:?} stands still: {}", seen.len());
        }
    }
}
