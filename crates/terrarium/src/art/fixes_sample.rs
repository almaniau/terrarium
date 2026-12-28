//! Four things that looked wrong in play, before and now, drawn without a
//! window: the glow on the water by zoom, people at night, what is to be dug beside what is to
//! be leveled, and how sharp the ground is.

use macroquad::math::Vec2;
use terrarium_core::land::Job;
use terrarium_core::{SimConfig, SimState};

use super::canvas::{Canvas, Rgb, hex};
use super::gather_sample::{VIEW, corner};
use super::kit::TILE;
use super::land;
use super::land_sample::{marked, scene};
use super::light::{self, Area, Sky};
use super::light_sample::{at_hour, with_folk};
use super::preview::Light;
use super::sprigs_sample::{SHELF, Stage, ZOOM, folk, name, over, shelf, stands};
use super::ui_kit as ui;
use super::water_sample::town;
use crate::render::light as game;
use crate::render::lod;
use crate::render::marks;
use crate::shelf::Tool;

type Tile = (i32, i32);

const BACK: Rgb = hex(0x2c2030);

/// Where the most lit things and some water are in one view near the fire.
fn shore(sim: &SimState) -> Tile {
    let w = sim.world.width() as i32;
    let (fx, fy) = (sim.camp.tile as i32 % w, sim.camp.tile as i32 / w);
    let wet = |(x, y): Tile| {
        let tiles = (0..12).flat_map(|b| (0..16).map(move |a| (x + a, y + b)));
        let on = tiles.filter(|&(a, b)| game::wet(&sim.world, a * TILE, b * TILE));
        on.count() as i32
    };
    let all = (-60..=60).step_by(4);
    let all = all.flat_map(|dy| (-60..=60).step_by(4).map(move |dx| (fx + dx, fy + dy)));
    let far = |(x, y): Tile| (x + 8 - fx).abs().max((y + 6 - fy).abs());
    all.filter(|&p| wet(p) >= 80)
        .min_by_key(|&p| far(p))
        .unwrap_or((fx - 8, fy - 6))
}

/// A lamp on the shore of the water, at `scale` units of the screen to a
/// tile, `new` or as it was: no moon on the water below 24.
fn water(sim: &SimState, cfg: &SimConfig, scale: f32, new: bool) -> Canvas {
    let (wide, high) = (312, 316);
    let sky = Sky::at(0);
    let step = game::step(scale);
    let at = shore(sim);
    let mid = ((at.0 + 8) * TILE, (at.1 + 6) * TILE);
    let texels = |n: i32| (n as f32 * TILE as f32 / scale) as i32;
    let (tw, th) = (texels(wide) + 1, texels(high) + 1);
    let (x, y) = (mid.0 - tw / 2, mid.1 - th / 2);
    let mut painter =
        crate::render::paint::Painter::with_town(sim.calendar(cfg).season, Some(sim.camp.tile));
    painter.set_fields(&[]);
    let worn = vec![false; sim.world.len()];
    let ground = painter.paint_window(&sim.world, &worn, x, y, tw, th);
    let a = Area {
        x: x.div_euclid(step) * step,
        y: y.div_euclid(step) * step,
        w: tw / step + 3,
        h: th / step + 3,
        step,
    };
    let wet = |x: i32, y: i32| game::wet(&sim.world, x, y);
    let near = |k: i32| (mid.0 + k % 40, mid.1 + k / 40);
    let stand = (0..1600)
        .map(near)
        .find(|&(x, y)| !wet(x, y) && wet(x, y + 12));
    let (lx, ly) = stand.unwrap_or(mid);
    let lamps = [light::Lamp {
        at: (lx as f32, ly as f32),
        reach: 110.0,
        power: 1.0,
        tint: light::LAMP,
    }];
    let mut f = light::field(a, &sky, &lamps, &[]);
    let plain = f.clone();
    light::water(&mut f, a, &sky, &lamps, wet, 4.0, scale);
    if !new && step > 2 {
        let mut moon = plain.clone();
        light::water(&mut moon, a, &sky, &[], wet, 4.0, scale);
        for ((to, m), p) in f.iter_mut().zip(&moon).zip(&plain) {
            for k in 0..3 {
                to[k] -= m[k] - p[k];
            }
        }
    }
    let mut c = Canvas::new(wide, high);
    for py in 0..high {
        for px in 0..wide {
            let at = |p: i32| ((p as f32 + 0.5) * TILE as f32 / scale) as i32;
            let (tx, ty) = (at(px), at(py));
            let own = ground.rgb(tx.min(tw - 1), ty.min(th - 1));
            let cell = ((ty + y - a.y) / step * a.w + (tx + x - a.x) / step) as usize;
            let on = |k: usize| f32::from(own[k]) / 255.0 * f[cell][k] + sky.haze[k];
            c.put(
                px,
                py,
                [0, 1, 2].map(|k| (on(k).clamp(0.0, 1.0) * 255.0) as u8),
            );
        }
    }
    c
}

fn glow(sim: &SimState, cfg: &SimConfig) -> Canvas {
    let mut c = Canvas::filled(1280, 720, BACK);
    for (row, new) in [false, true].into_iter().enumerate() {
        for (i, scale) in [30.0, 20.0, 13.0, 9.0].into_iter().enumerate() {
            let a = water(sim, cfg, scale, new);
            c.draw(&a, 6 + i as i32 * 319, 40 + row as i32 * 340);
        }
    }
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        for (i, says) in ["Close", "Usual", "Farther", "Far"].into_iter().enumerate() {
            name(u, 82 + i as i32 * 160, 2, says, &k);
        }
        name(u, 24, 24, "Now", &k);
        name(u, 24, 194, "New", &k);
    });
    c
}

/// People at night on snow and on grass, before and now.
fn colors(sim: &SimState, cfg: &SimConfig) -> Canvas {
    let view = |day: (u32, u32), vivid: f32| {
        let mut dark = sim.clone();
        at_hour(&mut dark, cfg, day, 23 * 60);
        let from = corner(&dark, dark.camp.tile);
        let more = [
            folk((70, 112), "gruff", 2),
            folk((44, 150), "bookish", 5),
            folk((62, 154), "cheery", 1),
            folk((104, 146), "sporty", 12),
            folk((24, 122), "gentle", 3),
        ];
        with_folk(&dark, cfg, from, false, 1, (&more, vivid)).crop(0, 220, 636, 356)
    };
    let mut c = Canvas::filled(1280, 720, BACK);
    let view = &view;
    let drawn = std::thread::scope(|t| {
        let all = [(12, 26), (7, 10)].into_iter();
        let all = all.flat_map(|day| [1.0, light::NIGHT_COLORS].map(|k| (day, k)));
        let jobs: Vec<_> = all.map(|(d, k)| t.spawn(move || view(d, k))).collect();
        let done = jobs.into_iter().map(|j| j.join().expect("drawn"));
        done.collect::<Vec<_>>()
    });
    for (i, a) in (0..).zip(&drawn) {
        c.draw(a, i % 2 * 644, i / 2 * 364);
    }
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        name(u, 160, 4, "Now", &k);
        name(u, 482, 4, "New", &k);
    });
    c
}

/// Two tiles of each job in a row near the fire, on ground that can take it.
fn asked(sim: &mut SimState, cfg: &SimConfig) -> Tile {
    let w = sim.world.width();
    for t in sim.land.marks().iter().map(|m| m.tile).collect::<Vec<_>>() {
        sim.unmark(t);
    }
    let block = |t: u32, x0: u32| (0..3).flat_map(move |y| (0..4).map(move |x| t + x0 + x + y * w));
    let mut all: Vec<u32> = (8 * w..sim.world.len() as u32 - 8 * w).collect();
    all.sort_by_key(|&t| terrarium_core::camp::chebyshev(w, t, sim.camp.tile));
    for t in all.into_iter().take(6_000) {
        let is = sim.world.level_at(t as usize);
        let level = |s: &SimState, t: u32| s.world.level_at(t as usize);
        let even = block(t, 0).all(|t| level(sim, t) == is);
        let to = level(sim, t + 5);
        let to = if to == 0 { 1 } else { to - 1 };
        if even
            && block(t, 0).all(|t| sim.can_mark(t, Job::Dig, cfg).is_ok())
            && block(t, 6).all(|t| sim.can_level(t, to, cfg).is_ok())
        {
            for t in block(t, 0) {
                let _ = sim.mark(t, Job::Dig, cfg);
            }
            for t in block(t, 6) {
                let _ = sim.mark_level(t, to, cfg);
            }
            return ((t % w) as i32, (t / w) as i32);
        }
    }
    corner(sim, sim.camp.tile)
}

fn marks_of(sim: &SimState, cfg: &SimConfig, at: Tile, new: bool) -> Canvas {
    let from = (at.0 - 5, at.1 - 6);
    let mut s: Stage = scene(sim, cfg, from, 0.0);
    if new {
        marked(&mut s, sim, cfg, from);
    } else {
        let corner = Vec2::new(from.0 as f32, from.1 as f32);
        let to = corner + Vec2::new(VIEW.0 as f32, VIEW.1 as f32);
        for lot in marks::lots(sim, corner, to) {
            // Brown and white for both, as it was.
            let solid = if lot.job == Job::Level { 0.2 } else { 0.38 };
            let (x, y) = ((lot.tile.0 - from.0) * TILE, (lot.tile.1 - from.1) * TILE);
            s.ground.rect_a(x, y, TILE, TILE, land::EARTH[0], solid);
            let lines = [
                (x, y, TILE, 1),
                (x, y + TILE, TILE, 1),
                (x, y, 1, TILE),
                (x + TILE, y, 1, TILE),
            ];
            for ((x, y, w, h), _) in lines.into_iter().zip(lot.sides).filter(|l| l.1) {
                s.ground.rect(x, y, w, h, land::STRING);
            }
        }
    }
    let mut c = s.render(Light::Day).crop(0, 0, 1280, 720);
    let season = sim.calendar(cfg).season;
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        name(u, 300, 6, if new { "New" } else { "Now" }, &k);
        if new {
            shelf(u, 200, &k);
            for (i, tool) in [Tool::Water, Tool::Raise, Tool::Lower]
                .into_iter()
                .enumerate()
            {
                let a = land::model(tool, season);
                let x = 260 + i as i32 * 60;
                stands(u, &a, x, 0);
                let says = ["Water", "Raise", "Lower"][i];
                name(u, x, SHELF - a.h - 24, says, &k);
            }
        }
    });
    c
}

/// The town at 12 units of the screen to a tile on a display at 150%, real
/// pixel by real pixel.
fn sharp(sim: &SimState, cfg: &SimConfig, from: Tile, new: bool) -> Canvas {
    let mut all = scene(sim, cfg, from, 0.0);
    all.folk.push(folk((62, 70), "gruff", 2));
    all.folk.push(folk((84, 128), "cheery", 1));
    let all = all.render(Light::Day);
    if new {
        return resized(&all, 18.0, false);
    }
    // Only the ground and the trees were blurred: what a town without homes
    // and people shows as well.
    let mut bare = sim.clone();
    bare.buildings.clear();
    bare.overseer.placed.clear();
    let mut bare = scene(&bare, cfg, from, 0.0);
    bare.folk.clear();
    let bare = bare.render(Light::Day);
    let texels = |c: &Canvas| {
        let mut out = Canvas::new(c.w / ZOOM, c.h / ZOOM);
        for y in 0..out.h {
            for x in 0..out.w {
                out.put(x, y, c.rgb(x * ZOOM, y * ZOOM));
            }
        }
        out
    };
    let small = texels(&bare);
    let half = lod::box_half(&small.rgba(), small.w as u32, small.h as u32);
    let mut blurred = Canvas::new(small.w / 2, small.h / 2);
    for (i, p) in half.chunks(4).enumerate() {
        let i = i as i32;
        blurred.put(i % blurred.w, i / blurred.w, [p[0], p[1], p[2]]);
    }
    let mut c = resized(&blurred, 18.0, true);
    let (own, land) = (resized(&all, 18.0, false), resized(&bare, 18.0, false));
    for y in 0..c.h {
        for x in 0..c.w {
            if own.rgb(x, y) != land.rgb(x, y) {
                c.put(x, y, own.rgb(x, y));
            }
        }
    }
    c
}

/// A picture of the whole view, `real` pixels to a tile.
fn resized(c: &Canvas, real: f32, smooth: bool) -> Canvas {
    let (w, h) = ((VIEW.0 as f32 * real) as i32, (VIEW.1 as f32 * real) as i32);
    let mut out = Canvas::new(w, h);
    let k = c.w as f32 / w as f32;
    for y in 0..h {
        for x in 0..w {
            let (u, v) = ((x as f32 + 0.5) * k, (y as f32 + 0.5) * k);
            let at = |x: i32, y: i32| c.rgb(x.clamp(0, c.w - 1), y.clamp(0, c.h - 1));
            if !smooth {
                out.put(x, y, at(u as i32, v as i32));
                continue;
            }
            let (u, v) = (u - 0.5, v - 0.5);
            let (x0, y0) = (u.floor() as i32, v.floor() as i32);
            let (a, b) = (u - u.floor(), v - v.floor());
            let four = [
                at(x0, y0),
                at(x0 + 1, y0),
                at(x0, y0 + 1),
                at(x0 + 1, y0 + 1),
            ];
            let mix = |i: usize| {
                let [p, q, r, s] = four.map(|c| f32::from(c[i]));
                let (top, low) = (p + (q - p) * a, r + (s - r) * a);
                (top + (low - top) * b).round() as u8
            };
            out.put(x, y, [0, 1, 2].map(mix));
        }
    }
    out
}

/// `a` beside `b`, the same part of both, twice as large.
fn beside(a: &Canvas, b: &Canvas, (x, y): Tile, large: i32) -> Canvas {
    let mut c = Canvas::filled(1280, 720, BACK);
    let part = |c: &Canvas| c.crop(x, y, 636 / large, 720 / large).scaled(large);
    c.draw(&part(a), 0, 0);
    c.draw(&part(b), 644, 0);
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        name(u, 160, 6, "Now", &k);
        name(u, 480, 6, "New", &k);
    });
    c
}

pub fn all() -> Vec<(String, Canvas)> {
    let (cfg, sim) = town();
    let fire = corner(&sim, sim.camp.tile);
    let mut to_do = sim.clone();
    let at = asked(&mut to_do, &cfg);
    let (blurred, clear) = (
        sharp(&sim, &cfg, fire, false),
        sharp(&sim, &cfg, fire, true),
    );
    vec![
        ("fixes-1-glow".into(), glow(&sim, &cfg)),
        ("fixes-2-colors".into(), colors(&sim, &cfg)),
        (
            "fixes-3-marks-now".into(),
            marks_of(&to_do, &cfg, at, false),
        ),
        ("fixes-3-marks-new".into(), marks_of(&to_do, &cfg, at, true)),
        ("fixes-4-sharp".into(), beside(&blurred, &clear, (0, 24), 3)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "a measurement, not a check"]
    fn how_long_the_woods_and_the_grass_take() {
        use crate::render::{clutter, paint};
        let (cfg, sim) = town();
        let w = sim.world.width();
        let (x, y) = ((sim.camp.tile % w) as i32, (sim.camp.tile / w) as i32);
        let season = sim.calendar(&cfg).season;
        let worn = vec![false; sim.world.len()];
        // A display of 3840 x 2160 at 150%, where full detail began and begins.
        for scale in [16.0, 10.7f32] {
            let (a, b) = ((1280.0 / scale) as i32 + 2, (720.0 / scale) as i32 + 2);
            let t = std::time::Instant::now();
            for _ in 0..20 {
                let town = Some(sim.camp.tile);
                let all = paint::stands(&sim.world, town, x - a, y - b, x + a, y + b);
                std::hint::black_box(all.len());
            }
            let trees = t.elapsed() / 20;
            let t = std::time::Instant::now();
            for _ in 0..20 {
                let town = Some(sim.camp.tile);
                let all =
                    clutter::scatter(&sim.world, &worn, town, season, x - a, y - b, x + a, y + b);
                std::hint::black_box(all.len());
            }
            println!("{scale}: trees {trees:?}, grass {:?}", t.elapsed() / 20);
        }
    }

    #[test]
    fn every_picture_of_the_fixes_draws() {
        let all = all();
        assert_eq!(all.len(), 5);
        for (name, c) in all {
            assert_eq!((c.w, c.h), (1280, 720), "{name}");
            assert!(c.rgba().chunks(4).all(|p| p[3] == 255), "{name} has holes");
        }
    }
}
