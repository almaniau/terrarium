//! Moving the buildings of a real town: the button beside a home and beside a
//! farm, and the town as it is and laid out anew. `TERRARIUM_TOWN` is a copy
//! of a save.

use macroquad::prelude::*;
use terrarium_core::camp::{self, BuildingKind};
use terrarium_core::{SimConfig, SimState};

use super::canvas::Canvas;
use super::gather_sample::corner;
use super::kit::TILE;
use super::light_sample::{at_hour, view};
use super::sprigs_sample::{SCALE, ZOOM, mouse, over};
use super::water_sample;
use crate::hud::AT;
use crate::render::structures;
use crate::tend::{self, Button, Tend, Yard};
use crate::ui::Mouse;

/// Where the homes go in the new town, from the fire: two streets.
const STREETS: [(i32, i32); 6] = [(-8, -5), (-5, -5), (-2, -5), (1, -5), (4, -5), (7, -5)];
/// And the farms, the well, and the storehouse.
const REST: [(BuildingKind, (i32, i32)); 4] = [
    (BuildingKind::Farm, (-6, 5)),
    (BuildingKind::Farm, (6, 5)),
    (BuildingKind::Well, (0, 5)),
    (BuildingKind::Storehouse, (-5, 0)),
];

/// The town with `on` beside building `id` pointed at, with the paint out or
/// not.
pub(super) fn asked(
    sim: &mut SimState,
    cfg: &SimConfig,
    id: u32,
    (paint, on): (bool, Button),
) -> Canvas {
    let b = sim
        .buildings
        .iter()
        .find(|b| b.id == id)
        .expect("it stands");
    let (kind, tile, w) = (b.kind, b.tile, sim.world.width());
    let from = corner(sim, tile);
    let mut c = view(sim, cfg, from, false, 1);
    let foot = structures::foot(kind, tile, w) - vec2(from.0 as f32, from.1 as f32);
    let facts = Tend::default().facts(id, sim, cfg).expect("it is there");
    let s = SCALE as f32;
    let screen = vec2(c.w as f32, c.h as f32);
    let yard = Yard::new(
        &facts,
        paint,
        (foot * (TILE * ZOOM) as f32, ZOOM as f32),
        screen,
        s,
    );
    let p = yard.spot(on).expect("it is there").center();
    let (w, h) = (c.w / SCALE, c.h / SCALE);
    over(&mut c, 0, 0, w, h, |u| {
        let (a, f) = tend::picture(&yard, &facts, Mouse { at: p, down: false });
        let at = (f.at / s).round();
        u.draw(&a, at.x as i32 - AT, at.y as i32 - AT);
        mouse(u, (p.x / s) as i32 + 2, (p.y / s) as i32 + 2);
    });
    c
}

/// Set building `id` down as near to `to` (from the fire) as it fits.
pub(super) fn put(sim: &mut SimState, cfg: &SimConfig, id: u32, to: (i32, i32)) {
    let (w, h) = (sim.world.width(), sim.world.height());
    let (fx, fy) = sim.world.xy(sim.camp.tile as usize);
    let at = (fy as i32 + to.1) as u32 * w + (fx as i32 + to.0) as u32;
    for r in 0..12 {
        let mut ring = Vec::new();
        camp::ring(w, h, at, r, |t| {
            ring.push(t);
            false
        });
        if ring
            .into_iter()
            .any(|t| sim.move_building(id, t, cfg).is_ok())
        {
            return;
        }
    }
}

pub fn all() -> Vec<(String, Canvas)> {
    let (cfg, mut sim) = water_sample::town();
    at_hour(&mut sim, &cfg, (5, 10), 13 * 60);
    let ids = |sim: &SimState, kind| -> Vec<u32> {
        let all = sim.buildings.iter().filter(|b| b.kind == kind);
        all.map(|b| b.id).collect()
    };
    let homes = ids(&sim, BuildingKind::Hut);
    let farms = ids(&sim, BuildingKind::Farm);
    let fire = sim.camp.tile;
    let mut out = vec![
        (
            "move-home".into(),
            asked(&mut sim, &cfg, homes[0], (false, Button::Move)),
        ),
        (
            "move-farm".into(),
            asked(&mut sim, &cfg, farms[0], (false, Button::Move)),
        ),
        (
            "move-before".into(),
            view(&sim, &cfg, corner(&sim, fire), false, 1),
        ),
    ];
    let mut left: Vec<(BuildingKind, u32)> =
        sim.buildings.iter().rev().map(|b| (b.kind, b.id)).collect();
    // Out of the way first, so that the streets are free.
    for (kind, to) in REST {
        if let Some(i) = left.iter().position(|b| b.0 == kind) {
            put(&mut sim, &cfg, left.remove(i).1, to);
        }
    }
    for _ in 0..2 {
        for (&id, to) in homes.iter().zip(STREETS) {
            put(&mut sim, &cfg, id, to);
        }
    }
    out.push((
        "move-after".into(),
        view(&sim, &cfg, corner(&sim, fire), false, 1),
    ));
    out
}
