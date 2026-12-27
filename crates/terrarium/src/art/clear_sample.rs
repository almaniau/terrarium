//! Two things that were hard to make out, drawn without a window for
//! approval: how people sit who face us, and why some ground cannot be dug.

use terrarium_core::land::Job;
use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState};

use super::book::{self, BODY_ROWS, HEAD_ROWS, Pose, View, WIDTH};
use super::canvas::{Canvas, Rgb, hex};
use super::gather;
use super::kit::TILE;
use super::land_sample::{marked, scene};
use super::notes_sample::LAWN;
use super::preview::Light;
use super::sprigs_sample::{Stage, ZOOM, bars, mouse, name, over};
use super::ui_kit as ui;
use super::water_sample::town;

/// Somebody who sits: where their feet are, who, and from which side.
type Sitter = ((i32, i32), (&'static str, u32), View, bool);

/// Legs bent over the edge of a seat, seen from the front: the lap, and the
/// feet a little apart.
#[rustfmt::skip]
const LAP: [&str; 3] = [
    "..oPPpooPPpo..",
    "..oppo..oppo..",
    "..oooo..oooo..",
];
/// Legs on the ground, stretched out to both sides.
#[rustfmt::skip]
const OUT: [&str; 2] = [
    "ooPPPpooPPPpoo",
    "oooPPpooPPpooo",
];

#[derive(Clone, Copy, PartialEq)]
enum Seat {
    /// As the game has it.
    Old,
    Log,
    Ground,
}

fn sitter(c: &mut Canvas, &(at, who, view, child): &Sitter, seat: Seat) {
    let book = book::embedded_book();
    let look = book.dressed(book.variant(who.0, who.1));
    let mut v = Canvas::new(WIDTH, HEAD_ROWS + BODY_ROWS + 3);
    let pose = Pose {
        seated: true,
        view,
        ..Pose::default()
    };
    look.draw(&mut v, 0, 0, pose);
    let mut rows = HEAD_ROWS + BODY_ROWS;
    if view == View::Front && seat != Seat::Old {
        let legs: &[&str] = if seat == Seat::Log { &LAP } else { &OUT };
        // The lap is before the last row of the body.
        rows -= if seat == Seat::Log { 1 } else { 2 };
        for (y, row) in legs.iter().enumerate() {
            for (x, ch) in row.chars().enumerate().filter(|x| x.1 != '.') {
                if let Some(col) = look.color(ch) {
                    v.put(x as i32, rows + y as i32, col);
                }
            }
        }
        rows += legs.len() as i32;
    }
    let big = if child { ZOOM } else { ZOOM + 1 };
    // Seen from behind, they are up on the log and not before it.
    let up = if seat == Seat::Log && view == View::Back {
        5 * ZOOM
    } else {
        0
    };
    let (x, y) = (at.0 * ZOOM, at.1 * ZOOM);
    if up == 0 {
        c.oval_a(x, y, 24, 6, hex(0x283e48), 0.3);
    }
    let v = v.crop(0, 0, WIDTH, rows).scaled(big);
    c.draw(&v, x - v.w / 2, y - v.h - up);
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
    let mut c = s.render(Light::Day).crop(0, 0, 160 * ZOOM, 180 * ZOOM);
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
    let seat = if new { Seat::Log } else { Seat::Old };
    for p in &logs {
        sitter(&mut c, p, seat);
    }
    evening(&mut c, (fx, fy - 14));
    c
}

/// The same people large, on a log and on the ground.
fn close(new: bool) -> Canvas {
    let mut s = Stage::new(&LAWN, Season::Summer);
    let log = gather::log_seat(50);
    s.lay(&log, 40 - 25, 36 - log.h);
    let mut c = s.render(Light::Day).crop(0, 0, 80 * ZOOM, 90 * ZOOM);
    let on = |x, y, who, child| ((x, y), who, View::Front, child);
    let seat = |s| if new { s } else { Seat::Old };
    for p in [
        on(26, 37, ("bookish", 5), false),
        on(42, 37, ("cheery", 8), false),
        on(56, 37, ("sporty", 12), true),
    ] {
        sitter(&mut c, &p, seat(Seat::Log));
    }
    for p in [
        on(28, 78, ("dreamy", 4), false),
        on(50, 78, ("gentle", 9), false),
    ] {
        sitter(&mut c, &p, seat(Seat::Ground));
    }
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
    let w = sim.world.width();
    let at = |x: i32, y: i32| (y * w as i32 + x) as u32;
    let mut probe = sim.clone();
    let level = |x: i32, y: i32| sim.world.level_at(at(x, y) as usize);
    let dry = |x: i32, y: i32| !sim.world.terrain_at(at(x, y) as usize).is_water();
    c.multiply(hex(0xc6b8e4));
    let red = hex(0xe0584c);
    if new {
        let mut no = Vec::new();
        for y in from.1..from.1 + 12 {
            for x in from.0..from.0 + 20 {
                let t = at(x, y);
                let free = sim.land.mark_at(t).is_none() && dry(x, y);
                if free && probe.can_mark(t, Job::Dig, &cfg).is_err() {
                    no.push((x, y));
                }
            }
        }
        for (x, y) in no {
            let (px, py) = ((x - from.0) * unit, (y - from.1) * unit);
            c.rect_a(px, py, unit, unit, red, 0.16);
        }
        // The edge of the higher ground.
        let edge = hex(0x7a4a3c);
        let light = hex(0xffe9c8);
        for y in from.1..from.1 + 12 {
            for x in from.0..from.0 + 20 {
                let (px, py) = ((x - from.0) * unit, (y - from.1) * unit);
                if dry(x, y) && dry(x, y + 1) && level(x, y) != level(x, y + 1) {
                    for k in 0..2 {
                        let left = px + k * unit / 2 + ZOOM;
                        c.rect(left, py + unit - ZOOM, 6 * ZOOM, ZOOM, light);
                        c.rect(left, py + unit, 6 * ZOOM, ZOOM, edge);
                    }
                }
                if dry(x, y) && dry(x + 1, y) && level(x, y) != level(x + 1, y) {
                    for k in 0..2 {
                        let top = py + k * unit / 2 + ZOOM;
                        c.rect(px + unit - ZOOM, top, ZOOM, 6 * ZOOM, light);
                        c.rect(px + unit, top, ZOOM, 6 * ZOOM, edge);
                    }
                }
            }
        }
    }
    // What the mouse is on, red as the game has it.
    let (mx, my) = ((mid.0 - from.0) * unit, (mid.1 - from.1) * unit);
    c.rect_a(mx, my, unit, unit, red, 0.45);
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        bars(u, &k);
        let (x, y) = (mx / 2 + unit / 4, my / 2);
        if new {
            name(u, x, y - 24, "Not level", &k);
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
