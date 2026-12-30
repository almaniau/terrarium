//! The music player over a real town: by day with each button pointed at, by
//! night, and beside an open panel. `TERRARIUM_TOWN` is a copy of a save.

use macroquad::prelude::*;
use terrarium_core::{SimConfig, SimState};

use super::canvas::Canvas;
use super::gather_sample::corner;
use super::light_sample::{at_hour, view};
use super::sprigs_sample::{SCALE, mouse, over};
use super::water_sample;
use crate::hud::{self, AT, Playing};
use crate::shelf::{self, Shelf};
use crate::ui::{Dock, Layout, Mouse, Parts, Side, player_areas};

const SCREEN: Vec2 = vec2(1280.0, 720.0);

/// The town with the player as `now`, the mouse on button `on` of it.
fn shown(
    (sim, cfg): (&SimState, &SimConfig),
    now: Playing,
    on: Option<usize>,
    dock: Option<(Dock, i32, Side)>,
) -> Canvas {
    let mut c = view(sim, cfg, corner(sim, sim.camp.tile), false, 1);
    let s = SCALE as f32;
    let shelf = Shelf::default();
    let parts = Parts {
        sign: 126,
        clock: 78,
        shelf: shelf.spots().len(),
        dock,
        player: true,
        ..Parts::default()
    };
    let l = Layout::new(SCREEN, s, &parts);
    let f = l.player.expect("there is room for it");
    let at = on.map_or(SCREEN * 0.4, |i| f.sub(player_areas()[i]).center());
    let points = Mouse { at, down: false };
    let night = hud::by_night(
        1.0 - terrarium_core::time::daylight(sim.calendar(cfg).minute_of_day) as f32 / 1000.0,
    );
    over(&mut c, 0, 0, 640, 360, |u| {
        u.draw(&hud::sign_picture(sim), 8 - AT, 8 - AT);
        let mut all = shelf::picture(&shelf, &l, (sim, cfg), points);
        all.extend(hud::player_picture(&l, now, points, night));
        for (a, f) in all {
            let at = (f.at / s).round();
            u.draw(&a, at.x as i32 - AT, at.y as i32 - AT);
        }
        mouse(u, (at.x / s) as i32, (at.y / s) as i32);
    });
    c
}

pub fn all() -> Vec<(String, Canvas)> {
    let (cfg, mut sim) = water_sample::town();
    let song = |song, on, share| Playing { song, on, share };
    at_hour(&mut sim, &cfg, (5, 10), 13 * 60);
    let day = |now, on, dock| shown((&sim, &cfg), now, on, dock);
    let mut out = vec![
        ("player-day".into(), day(song(0, true, 0.35), None, None)),
        ("player-next".into(), day(song(9, true, 0.6), Some(2), None)),
        ("player-off".into(), day(song(7, false, 0.6), Some(1), None)),
    ];
    at_hour(&mut sim, &cfg, (5, 10), 22 * 60);
    let night = shown((&sim, &cfg), song(5, true, 0.8), None, None);
    out.push(("player-night".into(), night));
    out
}
