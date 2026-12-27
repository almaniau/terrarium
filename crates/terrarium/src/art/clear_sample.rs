//! Two things that were hard to make out, before and now, drawn without a
//! window: how people sit who face us, and why some ground cannot be dug.

use macroquad::math::Vec2;
use terrarium_core::land::Job;
use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState};

use super::book::{Seat, View};
use super::canvas::{Canvas, Rgb, hex};
use super::gather;
use super::kit::TILE;
use super::land_sample::{marked, scene};
use super::notes_sample::LAWN;
use super::preview::Light;
use super::sprigs_sample::{Folk, Stage, ZOOM, bars, folk, mouse, name, over};
use super::ui_kit as ui;
use super::water_sample::town;
use crate::render::digging::{self, Ground, Spade, Step};

/// Somebody who sits: where their feet are, who, and from which side.
type Sitter = ((i32, i32), (&'static str, u32), View, bool);

/// `new` is as the game has it; before, everybody's legs were hidden.
fn sitter(s: &mut Stage, &(at, who, view, child): &Sitter, seat: Seat, new: bool) {
    s.folk.push(Folk {
        view,
        child,
        seat: Some(if new { seat } else { Seat::Behind }),
        ..folk(at, who.0, who.1)
    });
}

/// The light of an evening at the fire.
fn evening(c: &mut Canvas, fire: (i32, i32)) {
    c.multiply(hex(0xb2a2d8));
    let (x, y) = (fire.0 * ZOOM, fire.1 * ZOOM);
    let warm: Rgb = [255, 190, 100];
    c.glow(x, y, 86 * ZOOM, warm, 0.22);
    c.glow(x, y, 44 * ZOOM, warm, 0.28);
}

/// A campfire evening and a picnic, 160 by 180 texels.
fn sitting(new: bool) -> Canvas {
    let mut s = Stage::new(&LAWN, Season::Winter);
    let (fx, fy) = (80, 74);
    s.stand(gather::tall_fire(1), (16, 38), (fx, fy));
    for (x, y, w) in [(38, 72, 34), (122, 72, 34), (52, 112, 34), (108, 112, 34)] {
        let a = gather::log_seat(w);
        s.lay(&a, x - a.w / 2, y - a.h);
    }
    let logs: [Sitter; 8] = [
        ((30, 73), ("bookish", 5), View::Front, false),
        ((46, 73), ("sporty", 12), View::Front, true),
        ((114, 73), ("gentle", 3), View::Front, false),
        ((130, 73), ("gruff", 2), View::Front, false),
        ((44, 113), ("cheery", 1), View::Back, false),
        ((60, 113), ("sporty", 6), View::Back, false),
        ((100, 113), ("dreamy", 21), View::Back, false),
        ((116, 113), ("cheery", 9), View::Back, true),
    ];
    for p in &logs {
        sitter(&mut s, p, Seat::Edge, new);
    }
    let mut c = s.render(Light::Day).crop(0, 0, 160 * ZOOM, 180 * ZOOM);
    evening(&mut c, (fx, fy - 14));
    c
}

/// The same people large, on a log and on the ground.
fn close(new: bool) -> Canvas {
    let mut s = Stage::new(&LAWN, Season::Summer);
    let log = gather::log_seat(50);
    s.lay(&log, 40 - 25, 36 - log.h);
    let on = |x, y, who, child| ((x, y), who, View::Front, child);
    for p in [
        on(26, 37, ("bookish", 5), false),
        on(42, 37, ("cheery", 8), false),
        on(56, 37, ("sporty", 12), true),
    ] {
        sitter(&mut s, &p, Seat::Edge, new);
    }
    for p in [
        on(28, 78, ("dreamy", 4), false),
        on(50, 78, ("gentle", 9), false),
    ] {
        sitter(&mut s, &p, Seat::Ground, new);
    }
    let c = s.render(Light::Day).crop(0, 0, 80 * ZOOM, 90 * ZOOM);
    c.scaled(2)
}

/// `a` beside `b`, with a name under the top of each.
fn beside(a: &Canvas, b: &Canvas) -> Canvas {
    let mut c = Canvas::filled(1280, 720, hex(0x2c2030));
    c.draw(&a.crop(0, 0, 636, 720), 0, 0);
    c.draw(&b.crop(0, 0, 636, 720), 644, 0);
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        name(u, 160, 6, "Now", &k);
        name(u, 480, 6, "New", &k);
    });
    c
}

/// Two places to be dug with a ledge between them: those of the town if
/// there are some, else around the first ledge near the fire.
fn asked(sim: &mut SimState, cfg: &SimConfig) -> (i32, i32) {
    let w = sim.world.width();
    let xy = |t: u32| ((t % w) as i32, (t / w) as i32);
    let digs = sim.land.marks().iter().filter(|m| m.job == Job::Dig);
    if let Some(low) = digs.map(|m| m.tile).max() {
        let (x, y) = xy(low);
        return (x - 2, y - 2);
    }
    let level = |s: &SimState, t: u32| s.world.level_at(t as usize);
    let mut all: Vec<u32> = (5 * w..sim.world.len() as u32 - 5 * w).collect();
    all.sort_by_key(|&t| terrarium_core::camp::chebyshev(w, t, sim.camp.tile));
    for t in all.into_iter().take(4_000) {
        let ledge = (0..5).all(|x| level(sim, t + x) < level(sim, t + x + w));
        let rows = [t - 2 * w, t - w, t + 2 * w].map(|r| r..r + 5);
        let mut tiles = rows.into_iter().flatten();
        if ledge && tiles.all(|t| sim.mark(t, Job::Dig, cfg).is_ok()) {
            let (x, y) = xy(t);
            return (x + 2, y);
        }
    }
    xy(sim.camp.tile)
}

/// The Dig tool in hand, over ground that steps.
fn digging(new: bool) -> Canvas {
    let (cfg, mut sim) = town();
    let mid = asked(&mut sim, &cfg);
    let from = (mid.0 - 10, mid.1 - 6);
    let mut s = scene(&sim, &cfg, from, 0.0);
    marked(&mut s, &sim, &cfg, from);
    let mut c = s.render(Light::Day).crop(0, 0, 1280, 720);
    let unit = TILE * ZOOM;
    c.multiply(hex(0xc6b8e4));
    let red = hex(0xe0584c);
    if new {
        let corner = Vec2::new(from.0 as f32, from.1 as f32);
        let g = Ground::of(
            &sim,
            &cfg,
            Spade::Dig,
            corner,
            corner + Vec2::new(19.0, 11.0),
        );
        for (x, y, n) in g.red {
            let (px, py) = ((x - from.0) * unit, (y - from.1) * unit);
            c.rect_a(px, py, n * unit, unit, red, digging::RED);
        }
        for ((x, y, w, h), color) in g.steps.iter().flat_map(Step::dashes) {
            let (x, y) = (x - from.0 * TILE, y - from.1 * TILE);
            c.rect(x * ZOOM, y * ZOOM, w * ZOOM, h * ZOOM, color);
        }
    }
    let tile = mid.1 as u32 * sim.world.width() + mid.0 as u32;
    let can = sim.can_mark(tile, Job::Dig, &cfg);
    // What the mouse is on, red as the game has it.
    let (mx, my) = ((mid.0 - from.0) * unit, (mid.1 - from.1) * unit);
    c.rect_a(mx, my, unit, unit, red, 0.45);
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        bars(u, &k);
        let (x, y) = (mx / 2 + unit / 4, my / 2);
        if let (true, Err(r)) = (new, can) {
            name(u, x, y - 24, digging::why(&sim, tile, r, Spade::Dig), &k);
        }
        mouse(u, x + 2, y + unit / 4);
    });
    c
}

pub fn all() -> Vec<(String, Canvas)> {
    let mut out = vec![
        ("clear-1-close".into(), beside(&close(false), &close(true))),
        (
            "clear-2-evening".into(),
            beside(&sitting(false), &sitting(true)),
        ),
    ];
    out.push(("clear-3-dig-now".into(), digging(false)));
    out.push(("clear-4-dig-new".into(), digging(true)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_of_what_was_unclear_draws() {
        for (name, c) in all() {
            assert!(c.w == 1280 && c.h == 720, "{name}: {} x {}", c.w, c.h);
            assert!(c.rgba().chunks(4).all(|p| p[3] == 255), "{name} has holes");
        }
    }
}
