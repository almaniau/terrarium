//! The look of light by the hour, drawn without a window for approval before
//! any of it goes into the game: a real town in today's night and in the new
//! one, from dusk to dawn.

use std::collections::HashMap;

use terrarium_core::time::{Hemisphere, WorldClock, days_from_civil};
use terrarium_core::{SimConfig, SimState, save};

use super::canvas::{Canvas, Rgb};
use super::gather_sample::{self, VIEW, corner};
use super::homes;
use super::kit::TILE;
use super::land_sample::scene;
use super::light::{self, Post, Sky};
use super::preview::Light;
use super::sprigs_sample::{Folk, ZOOM};
use crate::render::light::{self as game, Panes, Source, Window};

/// Move the clock to `minute` on that day of 2026, and let the town get used to it.
pub(super) fn at_hour(sim: &mut SimState, cfg: &SimConfig, (month, day): (u32, u32), minute: u32) {
    let run = u64::from(cfg.time.ticks_per_day / 6);
    let then = days_from_civil(2026, month, day) * 86_400 + i64::from(minute) * 60;
    let zero = WorldClock::starting_at(0, 0, Hemisphere::North);
    let past = zero.unix_at(sim.tick + run, &cfg.time);
    sim.clock = WorldClock::starting_at(then - past, 0, Hemisphere::North);
    for _ in 0..run {
        sim.step(cfg);
    }
}

/// The town as it is now, by the plain night (`old`) or in the light of the
/// hour, worked out in cells of `step` texels.
pub(super) fn view(
    sim: &SimState,
    cfg: &SimConfig,
    from: (i32, i32),
    old: bool,
    step: i32,
) -> Canvas {
    let dark = Sky::at(sim.calendar(cfg).minute_of_day).dark();
    let vivid = if old {
        1.0
    } else {
        1.0 + (light::NIGHT_COLORS - 1.0) * dark
    };
    with_folk(sim, cfg, from, old, step, (&[], vivid))
}

/// The same with `more` people, and the colors of all of them `vivid`.
pub(super) fn with_folk(
    sim: &SimState,
    cfg: &SimConfig,
    from: (i32, i32),
    old: bool,
    step: i32,
    (more, vivid): (&[Folk], f32),
) -> Canvas {
    let now = sim.calendar(cfg);
    let sky = Sky::at(now.minute_of_day);
    let dark = 1.0 - terrarium_core::time::daylight(now.minute_of_day) as f32 / 1000.0;
    let mut s = scene(sim, cfg, from, dark);
    s.folk.extend(more.iter().copied());
    s.vivid = vivid;
    // A picture stands a texel higher than in the game.
    let (ox, oy) = (from.0 * TILE, from.1 * TILE + 1);
    let mut panes = Panes::default();
    let windows = panes.windows(sim, now.season, now.minute_of_day);
    let middle = |w: &Window| {
        let foot = w.foot * TILE as f32;
        (foot.x as i32 + w.at.0 - ox, foot.y as i32 + w.at.1 - oy)
    };
    let is_window = |l: &(i32, i32, i32)| windows.iter().any(|w| middle(w) == (l.0, l.1));
    let sources: Vec<Source> = s
        .lights
        .iter()
        .filter(|l| !is_window(l))
        .map(|&(x, y, r)| {
            let at = ((x + ox) as f32, (y + oy) as f32);
            if r == game::FIR as i32 {
                return game::fir(at, 1.0);
            }
            Source {
                at,
                size: r as f32,
                fire: r >= 50,
                on: 1.0,
            }
        })
        .collect();
    let posts: Vec<Post> = s
        .folk
        .iter()
        .map(|f| (((f.at.0 + ox) as f32, (f.at.1 + oy) as f32), 3.0))
        .collect();
    let mut c = s.render(Light::Day);
    if old {
        let at: Vec<_> = windows.iter().map(|w| (middle(w), w.hearth)).collect();
        let others = sources.iter();
        let others = others.map(|s| (s.at.0 as i32 - ox, s.at.1 as i32 - oy, s.size as i32));
        today(&mut c, dark, &at, &others.collect::<Vec<_>>());
        return c.crop(0, 0, 1280, 720);
    }
    let lamps = game::lamps(&windows, &sources, game::flame(sim.tick as f64 * 0.37));
    let area = light::Area {
        x: ox - 2 * step,
        y: oy - 2 * step,
        w: VIEW.0 * TILE / step + 5,
        h: VIEW.1 * TILE / step + 5,
        step,
    };
    let mut f = light::field(area, &sky, &lamps, &posts);
    let wet = |x: i32, y: i32| game::wet(&sim.world, x, y);
    let t = sim.tick as f64 * 0.11;
    light::water(&mut f, area, &sky, &lamps, wet, t, 48.0 / step as f32);

    // The glass by its color, so that nothing shines through what stands
    // before it.
    let mut glass = HashMap::new();
    for w in windows.iter().filter(|_| sky.dark() > 0.15) {
        let (mx, my) = middle(w);
        let corner = (mx - w.at.0, my - w.at.1);
        for &((x, y), glint) in &w.glass {
            glass.insert((corner.0 + x, corner.1 + y), (w.lit, w.hearth, glint));
        }
    }
    let day = [homes::DARK, homes::BRIGHT, homes::HEARTH].concat();
    for y in 0..c.h {
        for x in 0..c.w {
            let (tx, ty) = (x / ZOOM, y / ZOOM);
            let mut own = c.rgb(x, y);
            let pane = glass.get(&(tx, ty)).filter(|_| day.contains(&own));
            if let Some(&(lit, hearth, glint)) = pane {
                if lit {
                    c.put(x, y, homes::BRIGHT[usize::from(glint)]);
                    continue;
                }
                if hearth {
                    own = homes::DARK[usize::from(glint)];
                }
            }
            let l = at(
                &f,
                area,
                (x as f32 + 0.5) / ZOOM as f32 + ox as f32,
                (y as f32 + 0.5) / ZOOM as f32 + oy as f32,
            );
            let to = [0, 1, 2].map(|k| {
                let v = f32::from(own[k]) / 255.0 * l[k] + sky.haze[k];
                (v.clamp(0.0, 1.0) * 255.0).round() as u8
            });
            c.put(x, y, to);
        }
    }
    for ((x, y), reach, color, strong) in game::shine(&windows, &sources) {
        let on = |v: f32, o: i32| ((v - o as f32) * ZOOM as f32) as i32;
        let r = (reach * ZOOM as f32) as i32;
        shine(
            &mut c,
            (on(x, ox), on(y, oy)),
            r,
            color,
            strong * sky.dark(),
        );
    }
    c.crop(0, 0, 1280, 720)
}

/// A soft round shine on top of what is there.
fn shine(c: &mut Canvas, (mx, my): (i32, i32), r: i32, color: Rgb, strong: f32) {
    for y in (my - r).max(0)..(my + r).min(c.h) {
        for x in (mx - r).max(0)..(mx + r).min(c.w) {
            let (dx, dy) = ((x - mx) as f32, (y - my) as f32);
            let k = light::spot((dx * dx + dy * dy).sqrt() / r as f32) * strong;
            let own = c.rgb(x, y);
            let part = |i: usize| f32::from(own[i]) + f32::from(color[i]) * k;
            c.put(x, y, [0, 1, 2].map(|i| part(i).round().min(255.0) as u8));
        }
    }
}

/// The light at texel (x, y): as it is close up, or blended between the
/// middles of the cells as the graphics card does it.
fn at(f: &[light::Lit], a: light::Area, x: f32, y: f32) -> light::Lit {
    let cell = |cx: i32, cy: i32| {
        let (cx, cy) = (cx.clamp(0, a.w - 1), cy.clamp(0, a.h - 1));
        f[(cy * a.w + cx) as usize]
    };
    let (x, y) = (
        (x - a.x as f32) / a.step as f32,
        (y - a.y as f32) / a.step as f32,
    );
    if a.step == 1 {
        return cell(x.floor() as i32, y.floor() as i32);
    }
    let (x, y) = (x - 0.5, y - 0.5);
    let (cx, cy) = (x.floor(), y.floor());
    let (kx, ky) = (x - cx, y - cy);
    let (cx, cy) = (cx as i32, cy as i32);
    [0, 1, 2].map(|k| {
        let row = |cy: i32| cell(cx, cy)[k] * (1.0 - kx) + cell(cx + 1, cy)[k] * kx;
        row(cy) * (1.0 - ky) + row(cy + 1) * ky
    })
}

/// The plain night, by the game's own numbers.
fn today(c: &mut Canvas, dark: f32, panes: &[((i32, i32), bool)], others: &[(i32, i32, i32)]) {
    c.rect_a(0, 0, c.w, c.h, [10, 15, 46], dark * crate::NIGHT_ALPHA);
    let mut glow = |x: i32, y: i32, wide: f32, bright: f32| {
        for i in 0..8 {
            let r = (wide * (1.0 - i as f32 / 8.0) * (TILE * ZOOM) as f32) as i32;
            c.disc_a(x * ZOOM, y * ZOOM, r, [255, 158, 61], 0.05 * bright * dark);
        }
    };
    for two in panes.chunks(2) {
        let ((x0, y), hearth) = two[0];
        let x = (x0 + two[two.len() - 1].0.0) / 2;
        let (wide, bright) = if hearth { (2.4, 1.2) } else { (1.4, 0.8) };
        glow(x, y + 2, wide, bright);
    }
    for &(x, y, r) in others {
        let wide = if r == 60 { 5.0 } else { r as f32 / TILE as f32 };
        glow(x, y, wide, 1.0);
    }
}

/// A town some weeks old, with a few more lamps than most.
fn town() -> (SimConfig, SimState) {
    let (cfg, mut sim) = gather_sample::town();
    let w = sim.world.width();
    let fire = sim.camp.tile;
    let lamp = cfg.catalog.things.iter().find(|t| t.key == "lamp");
    let lamp = lamp.expect("lamps are sold").id;
    for (dx, dy) in [(-8, 0), (7, -3), (9, 4)] {
        let near = |r: i32| (-r..=r).flat_map(move |y| (-r..=r).map(move |x| (x, y)));
        for (x, y) in near(2) {
            let t = (fire / w) as i32 + dy + y;
            let t = t * w as i32 + (fire % w) as i32 + dx + x;
            if sim.place(lamp, t as u32, 0, &cfg).is_ok() {
                break;
            }
        }
    }
    (cfg, sim)
}

/// One night from half past five to eight, a picture every ten minutes.
fn film(sim: &SimState, cfg: &SimConfig, from: (i32, i32)) -> Vec<(String, Canvas)> {
    let mut sim = sim.clone();
    at_hour(&mut sim, cfg, (12, 26), 17 * 60 + 30);
    let mut nights = Vec::new();
    for i in 0..87 {
        let (lit, m) = (Panes::default(), sim.calendar(cfg));
        let (season, m) = (m.season, m.minute_of_day);
        let mut lit = lit;
        let lit = lit.windows(&sim, season, m);
        let on = lit.iter().filter(|w| w.lit).count();
        println!(
            "{:02}:{:02} {on} of {} windows lit",
            m / 60,
            m % 60,
            lit.len()
        );
        nights.push((i, sim.clone()));
        for _ in 0..cfg.time.ticks_per_day / 144 {
            sim.step(cfg);
        }
    }
    let part = |all: &[(usize, SimState)]| -> Vec<(String, Canvas)> {
        let one =
            |(i, s): &(usize, SimState)| (format!("film-{i:03}"), view(s, cfg, from, false, 1));
        all.iter().map(one).collect()
    };
    std::thread::scope(|t| {
        let parts = nights.chunks(22).map(|c| t.spawn(move || part(c)));
        let parts: Vec<_> = parts.collect();
        let done = parts.into_iter().map(|p| p.join().expect("drawn"));
        done.flatten().collect()
    })
}

pub fn all() -> Vec<(String, Canvas)> {
    let mut out = Vec::new();
    // `TERRARIUM_TOWN` is a copy of a save to draw instead.
    let (cfg, sim) = match std::env::var("TERRARIUM_TOWN") {
        Ok(p) => {
            let cfg = SimConfig::embedded().expect("the data is good");
            let bytes = std::fs::read(p).expect("a copy of a save");
            let sim = save::decode(&bytes, &cfg).expect("it opens").sim;
            (cfg.with_fast_clock(), sim)
        }
        Err(_) => town(),
    };
    let from = corner(&sim, sim.camp.tile);
    if std::env::var("TERRARIUM_FILM").is_ok() {
        return film(&sim, &cfg, from);
    }
    // `TERRARIUM_STEP` texels to a cell, as further out.
    let step = std::env::var("TERRARIUM_STEP").ok();
    let step = step.and_then(|s| s.parse().ok()).unwrap_or(1);
    let mut hour = |name: &str, day: (u32, u32), minute: u32, old: bool| {
        let mut s = sim.clone();
        at_hour(&mut s, &cfg, day, minute);
        if old {
            out.push((format!("light-{name}-today"), view(&s, &cfg, from, true, 1)));
        }
        out.push((format!("light-{name}"), view(&s, &cfg, from, false, step)));
    };
    let (summer, winter) = ((7, 10), (12, 26));
    hour("1-dusk", summer, 19 * 60 + 20, true);
    hour("2-evening", summer, 21 * 60 + 30, true);
    hour("3-late", summer, 60, false);
    hour("4-dawn", summer, 6 * 60 + 15, true);
    hour("5-gold", summer, 18 * 60 + 10, false);
    hour("6-winter", winter, 21 * 60, true);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_real_night_draws() {
        let (cfg, mut sim) = town();
        at_hour(&mut sim, &cfg, (7, 10), 22 * 60);
        let from = corner(&sim, sim.camp.tile);
        let c = view(&sim, &cfg, from, false, 1);
        assert_eq!((c.w, c.h), (1280, 720));
        assert!(c.rgba().chunks(4).all(|p| p[3] == 255), "it has holes");
    }
}
