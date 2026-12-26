//! The look of light by the hour, drawn without a window for approval before
//! any of it goes into the game: a real town in today's night and in the new
//! one, from dusk to dawn.

use terrarium_core::camp::BuildingKind;
use terrarium_core::time::{Hemisphere, WorldClock, days_from_civil};
use terrarium_core::{SimConfig, SimState, Terrain, save};

use super::canvas::{Canvas, Rgb, hex};
use super::gather_sample::{self, VIEW, corner};
use super::homes::{self, Warmth};
use super::kit::TILE;
use super::land_sample::scene;
use super::light::{self, Lamp, Post, Sky};
use super::preview::Light;
use super::sprigs_sample::ZOOM;
use crate::render::structures;
use crate::tend::home_look;

/// Glass by day, and with a light on behind it.
const GLASS: [Rgb; 2] = [hex(0x8fd0e8), hex(0xffffff)];
const PANES: [Rgb; 2] = [hex(0xffc65c), hex(0xfff2c0)];

struct Window {
    at: (i32, i32),
    lit: bool,
    hearth: bool,
}

/// Whether window `i` of home `id` is lit at `minute`. Every home has hours
/// of its own: lights come on at dusk one by one, go out between half past
/// nine and one, and some are up early. A hearth glows on all night.
fn lit(id: u32, i: usize, minute: u32, hearth: bool) -> bool {
    let own = |salt: u32, span: u32| {
        let n = (id * 31 + i as u32 * 7 + salt).wrapping_mul(2_654_435_761);
        (n >> 16) % span
    };
    let (on, off, up) = (1050 + own(1, 60), 1290 + own(2, 210), 310 + own(3, 80));
    // Hours after noon, so that midnight is in the middle.
    let since = |m: u32| (m + 1440 - 720) % 1440;
    let now = since(minute);
    let evening = (since(on)..since(off)).contains(&now);
    let morning = (since(up)..since(480)).contains(&now);
    let glows = hearth && i == 0 && (since(on)..since(480)).contains(&now);
    evening || morning || glows
}

/// Every window in view, and whether there is light in it.
fn windows(sim: &SimState, cfg: &SimConfig, from: (i32, i32)) -> Vec<Window> {
    let now = sim.calendar(cfg);
    let (season, minute) = (now.season, now.minute_of_day);
    let mut out = Vec::new();
    for b in &sim.buildings {
        if b.kind != BuildingKind::Hut || !b.complete() {
            continue;
        }
        let h = home_look(sim, b.id);
        let foot = structures::foot(b.kind, b.tile, sim.world.width());
        let t = TILE as f32;
        let x = ((foot.x - from.0 as f32) * t).round() as i32;
        let y = ((foot.y - from.1 as f32) * t).round() as i32 - 1;
        let a = homes::look(h, season);
        for (i, (wx, wy, _)) in a.lights.iter().enumerate() {
            let hearth = h.warmth == Warmth::Hearth;
            out.push(Window {
                at: (x - a.foot.0 + wx, y - a.foot.1 + wy),
                lit: h.warmth != Warmth::Cold && lit(b.id, i, minute, hearth),
                hearth,
            });
        }
    }
    out
}

/// Move the clock to `minute` on that day of 2026, and let the town get used to it.
fn at_hour(sim: &mut SimState, cfg: &SimConfig, (month, day): (u32, u32), minute: u32) {
    let run = u64::from(cfg.time.ticks_per_day / 6);
    let then = days_from_civil(2026, month, day) * 86_400 + i64::from(minute) * 60;
    let zero = WorldClock::starting_at(0, 0, Hemisphere::North);
    let past = zero.unix_at(sim.tick + run, &cfg.time);
    sim.clock = WorldClock::starting_at(then - past, 0, Hemisphere::North);
    for _ in 0..run {
        sim.step(cfg);
    }
}

/// The town as it is now, by today's night (`old`) or in the new light.
fn view(sim: &SimState, cfg: &SimConfig, from: (i32, i32), old: bool, flame: f32) -> Canvas {
    let minute = sim.calendar(cfg).minute_of_day;
    let sky = Sky::at(minute);
    let dark = 1.0 - terrarium_core::time::daylight(minute) as f32 / 1000.0;
    let s = scene(sim, cfg, from, dark);
    let panes = windows(sim, cfg, from);
    let others: Vec<(i32, i32, i32)> = s
        .lights
        .iter()
        .copied()
        .filter(|l| !panes.iter().any(|p| p.at == (l.0, l.1)))
        .collect();
    let posts: Vec<Post> = s
        .folk
        .iter()
        .map(|f| ((f.at.0 as f32, f.at.1 as f32), 3.0))
        .collect();
    let mut c = s.render(Light::Day);
    if old {
        today(&mut c, dark, &panes, &others);
        return c.crop(0, 0, 1280, 720);
    }

    let mut lamps = Vec::new();
    for p in panes.iter().filter(|p| p.lit) {
        // Light falls out of a window onto the ground before it.
        let at = (p.at.0 as f32, p.at.1 as f32 + 7.0);
        let (reach, power) = if p.hearth { (40.0, 0.62) } else { (30.0, 0.5) };
        let tint = light::WINDOW;
        lamps.push(Lamp {
            at,
            reach,
            power,
            tint,
        });
    }
    for &(x, y, r) in &others {
        let fire = r >= 50;
        lamps.push(Lamp {
            at: (x as f32, y as f32 + if fire { 4.0 } else { 14.0 }),
            reach: r as f32 * if fire { 1.65 * flame } else { 1.25 },
            power: if fire { 1.2 * flame } else { 0.95 },
            tint: if fire { light::FIRE } else { light::LAMP },
        });
    }
    let (w, h) = (VIEW.0 * TILE, VIEW.1 * TILE);
    let mut f = light::field(
        light::Area {
            x: 0,
            y: 0,
            w,
            h,
            step: 1,
        },
        &sky,
        &lamps,
        &posts,
    );
    water(&mut f, sim, from, &sky, &lamps);
    shine(&mut c, &f, &sky, &panes);
    for &(x, y, r) in &others {
        // The flame itself, and a little of it in the air.
        let k = sky.dark();
        c.glow(x * ZOOM, y * ZOOM, r * ZOOM / 3, [255, 180, 90], 0.24 * k);
        c.glow(x * ZOOM, y * ZOOM, r * ZOOM, [255, 140, 60], 0.07 * k);
    }
    for p in panes.iter().filter(|p| p.lit) {
        let (x, y) = (p.at.0 * ZOOM, p.at.1 * ZOOM);
        c.glow(x, y, 9 * ZOOM, [255, 170, 80], 0.20 * sky.dark());
    }
    c.crop(0, 0, 1280, 720)
}

/// Deep night as the game draws it today, by its own numbers.
fn today(c: &mut Canvas, dark: f32, panes: &[Window], others: &[(i32, i32, i32)]) {
    c.rect_a(0, 0, c.w, c.h, [10, 15, 46], dark * crate::NIGHT_ALPHA);
    let mut glow = |x: i32, y: i32, wide: f32, bright: f32| {
        for i in 0..8 {
            let r = (wide * (1.0 - i as f32 / 8.0) * (TILE * ZOOM) as f32) as i32;
            c.disc_a(x * ZOOM, y * ZOOM, r, [255, 158, 61], 0.05 * bright * dark);
        }
    };
    for two in panes.chunks(2) {
        let x = (two[0].at.0 + two[two.len() - 1].at.0) / 2;
        let (wide, bright) = if two[0].hearth {
            (2.4, 1.2)
        } else {
            (1.4, 0.8)
        };
        glow(x, two[0].at.1 + 2, wide, bright);
    }
    for &(x, y, r) in others {
        let wide = if r == 60 { 5.0 } else { r as f32 / TILE as f32 };
        glow(x, y, wide, 1.0);
    }
}

/// What water does with light: lamps by it stand in it as broken streaks,
/// and at night the moon glints on it here and there.
fn water(f: &mut [light::Lit], sim: &SimState, from: (i32, i32), sky: &Sky, lamps: &[Lamp]) {
    let (w, h) = (VIEW.0 * TILE, VIEW.1 * TILE);
    let world = &sim.world;
    let wet = |x: i32, y: i32| {
        let t = (y.div_euclid(TILE) + from.1) * world.width() as i32 + x.div_euclid(TILE) + from.0;
        let t = world.terrain_at(t as usize);
        matches!(
            t,
            Terrain::DeepWater | Terrain::ShallowWater | Terrain::River
        )
    };
    let noise = |x: i32, y: i32| {
        let n = (x.wrapping_mul(374_761_393)).wrapping_add(y.wrapping_mul(668_265_263));
        ((n ^ (n >> 13)).wrapping_mul(1_274_126_177) >> 8) & 0xff
    };
    for y in 0..h {
        for x in 0..w {
            if !wet(x, y) {
                continue;
            }
            let to = &mut f[(y * w + x) as usize];
            if noise(x / 3, y) < 3 {
                for (v, m) in to.iter_mut().zip([0.55, 0.62, 0.60]) {
                    *v += m * sky.dark();
                }
            }
            for l in lamps {
                let down = y as f32 - l.at.1;
                let side = (x as f32 - l.at.0 + ((y * 5 % 7) - 3) as f32 * 0.5).abs();
                if down > 0.0 && down < l.reach * 1.5 && side < 3.5 && noise(0, y) > 90 {
                    let k = (1.0 - down / (l.reach * 1.5)) * l.power * sky.dark();
                    for (v, t) in to.iter_mut().zip(l.tint[0]) {
                        *v += t * k * 0.7;
                    }
                }
            }
        }
    }
}

/// Put the light on the picture. Lit panes shine by themselves.
fn shine(c: &mut Canvas, f: &[light::Lit], sky: &Sky, panes: &[Window]) {
    let w = VIEW.0 * TILE;
    let near = |x: i32, y: i32| {
        let mut all = panes.iter();
        all.find(|p| (p.at.0 - x).abs() <= 3 && (p.at.1 - y).abs() <= 3)
    };
    let dark = sky.dark();
    for y in 0..c.h {
        for x in 0..c.w {
            let (tx, ty) = (x / ZOOM, y / ZOOM);
            let own = c.rgb(x, y);
            let pane = near(tx, ty).filter(|p| p.lit && dark > 0.15);
            let glass = GLASS.iter().chain(&PANES).position(|g| *g == own);
            if let (Some(_), Some(i)) = (pane, glass) {
                c.put(x, y, PANES[i % 2]);
                continue;
            }
            let l = f[(ty * w + tx) as usize];
            let to = [0, 1, 2].map(|k| {
                let v = f32::from(own[k]) / 255.0 * l[k] + sky.haze[k];
                (v.clamp(0.0, 1.0) * 255.0).round() as u8
            });
            c.put(x, y, to);
        }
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
        let lit = windows(&sim, cfg, from);
        let on = lit.iter().filter(|w| w.lit).count();
        let m = sim.calendar(cfg).minute_of_day;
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
        let one = |(i, s): &(usize, SimState)| {
            let flame = 1.0 + 0.05 * (*i as f32 * 2.4).sin();
            (format!("film-{i:03}"), view(s, cfg, from, false, flame))
        };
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
    let mut hour = |name: &str, day: (u32, u32), minute: u32, old: bool| {
        let mut s = sim.clone();
        at_hour(&mut s, &cfg, day, minute);
        if old {
            out.push((
                format!("light-{name}-today"),
                view(&s, &cfg, from, true, 1.0),
            ));
        }
        out.push((format!("light-{name}"), view(&s, &cfg, from, false, 1.0)));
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
    fn windows_light_up_at_dusk_and_go_out_one_by_one() {
        let on = |minute: u32, hearth: bool| {
            let all = (0..40).flat_map(|id| [(id, 0), (id, 1)]);
            all.filter(|&(id, i)| lit(id, i, minute, hearth)).count()
        };
        assert_eq!(on(12 * 60, true), 0);
        assert_eq!(on(20 * 60, false), 80);
        assert_eq!(on(3 * 60, false), 0);
        // One window of every home with a hearth.
        assert_eq!(on(3 * 60, true), 40);
        assert_eq!(on(7 * 60, false), 80);
        for m in (21 * 60 + 30..25 * 60).step_by(5) {
            let (now, then) = (on(m % 1440, false), on((m + 5) % 1440, false));
            assert!(then <= now && now - then <= 12, "{m}: {now} to {then}");
        }
    }

    #[test]
    fn a_real_night_draws() {
        let (cfg, mut sim) = town();
        at_hour(&mut sim, &cfg, (7, 10), 22 * 60);
        let from = corner(&sim, sim.camp.tile);
        let c = view(&sim, &cfg, from, false, 1.0);
        assert_eq!((c.w, c.h), (1280, 720));
        assert!(c.rgba().chunks(4).all(|p| p[3] == 255), "it has holes");
    }
}
