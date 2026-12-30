//! Five flights of stairs, drawn without a window: side by side, while they
//! are built, on their cards, and bought and paid for in a town.

use macroquad::prelude::Vec2;
use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState};

use super::book::View;
use super::bridge_sample::{HOME, chart, near, view};
use super::canvas::{Canvas, hex};
use super::decor::{self, DONE, STAIRS};
use super::kit::{self, TILE, TileMap};
use super::light_sample::at_hour;
use super::preview::Light;
use super::sprigs_sample::{Folk, Stage, folk};
use super::stairs::{AT, STYLES, Style, lift, parts};
use super::turf_sample::far_of;
use super::water_sample::town;
use super::year::Look;
use crate::shop::{self, Tab};
use crate::ui::{Layout, Mouse, Parts};

type Tile = (i32, i32);

/// Lay a flight on a picture, the tile at the foot of its ledge at `at`.
fn lay(s: &mut Stage, style: Style, (turn, stage): (u8, u8), at: Tile, season: Season) {
    let [under, over] = parts(style, turn, stage, season);
    let at = (at.0 * TILE - AT.0, at.1 * TILE - AT.1);
    s.ground.draw_a(&under.canvas, at.0, at.1, 1.0);
    for (x, y, r) in over.lights {
        s.lights.push((at.0 + x, at.1 + y, r));
    }
    s.things.push((at.1 + AT.1 + TILE, over.canvas, at));
}

fn walker(at: Tile, k: u32) -> Folk {
    let view = if k.is_multiple_of(2) {
        View::Front
    } else {
        View::Side
    };
    Folk {
        view,
        leg: 1,
        ..folk(at, "cheery", k + 1)
    }
}

fn stage(rows: &[&str], levels: &[&str], season: Season) -> Stage {
    let mut s = Stage::new(rows, season);
    let map = TileMap::parse(rows, levels).expect("a map");
    s.ground = kit::bake_ground(&map, season, 42);
    s
}

/// All five going all four ways, `built` as far as that.
fn sheets(season: Season, built: u8, tag: &str) -> Vec<(String, Canvas)> {
    // Up and down: from behind at the north edge, and from the front.
    let mut rows = vec!["...................."; 12];
    let mut levels = vec!["00000000000000000000"; 3];
    levels.extend(["11111111111111111111"; 5]);
    levels.extend(["00000000000000000000"; 4]);
    let mut s = stage(&rows, &levels, season);
    for (i, style) in STYLES.into_iter().enumerate() {
        let x = 1 + i as i32 * 4;
        lay(&mut s, style, (2, built), (x, 2), season);
        lay(&mut s, style, (0, built), (x, 8), season);
        // One on every other flight, so that the rest can be seen.
        if i % 2 == 1 && built == DONE {
            s.folk
                .push(walker((x * TILE + 8, 8 * TILE + 10), 2 * i as u32));
        }
    }
    let a = s.render(Light::Day);
    rows.extend(["...................."; 6]);
    let levels = vec!["00000111111111100000"; 18];
    let mut s = stage(&rows, &levels, season);
    for (i, style) in STYLES.into_iter().enumerate() {
        let y = 2 + i as i32 * 3 + i as i32 / 3;
        lay(&mut s, style, (1, built), (4, y), season);
        lay(&mut s, style, (3, built), (15, y), season);
        if i % 2 == 1 && built == DONE {
            let at = (15 * TILE + 8, y * TILE + 13 - lift(8.0) as i32);
            s.folk.push(walker(at, 2 * i as u32 + 1));
        }
    }
    vec![
        (format!("stairs-{tag}-updown"), a),
        (format!("stairs-{tag}-sides"), s.render(Light::Day)),
    ]
}

/// Buy the `i`th flight where it can go nearest to the fire but not near
/// another, held as `turn`, and pay `share` of a hundred of it.
fn buy(sim: &mut SimState, cfg: &SimConfig, (i, turn): (usize, u8), share: u32) -> Option<Tile> {
    let all = cfg.catalog.things.iter().filter(|t| t.climbs > 0);
    let thing = all.clone().nth(i)?.clone();
    let w = sim.world.width() as i32;
    let xy = |t: u32| (t as i32 % w, t as i32 / w);
    let fire = xy(sim.camp.tile);
    let mut spots: Vec<Tile> = (-44..=44)
        .flat_map(|b| (-44..=44).map(move |a| (fire.0 + a, fire.1 + b)))
        .collect();
    spots.sort_by_key(|p| (p.0 - fire.0).pow(2) + (p.1 - fire.1).pow(2));
    let there: Vec<Tile> = sim.overseer.placed.iter().map(|p| xy(p.tile)).collect();
    let apart = |p: &Tile| {
        let far = |o: &Tile| (o.0 - p.0).abs().max((o.1 - p.1).abs()) > 7;
        there.iter().all(far)
    };
    // As wished, or else whichever way it fits.
    for wished in [true, false] {
        for &(x, y) in spots.iter().filter(|p| apart(p)) {
            let spot = sim.stairs_spot(thing.id, (y * w + x) as u32, turn, cfg);
            let Some((at, way)) = spot.filter(|s| s.1 == turn || !wished) else {
                continue;
            };
            if let Ok(n) = sim.place(thing.id, at, way, cfg) {
                if share > 0 {
                    let paid = sim.pay_towards(n, thing.price * share / 100, cfg);
                    assert_eq!(paid.map(|p| p.done), Ok(share == 100));
                }
                println!("  {} at {:?}, turn {way}", thing.key, xy(at));
                return Some(xy(at));
            }
        }
    }
    println!("  nowhere for the {}", thing.key);
    None
}

/// Somebody on their way down each flight, a little farther on every one.
fn climbers() -> (String, Canvas) {
    let mut s = stage(&["............"; 16], &["111110000000"; 16], Season::Summer);
    for (i, style) in STYLES.into_iter().enumerate() {
        let y = 1 + 3 * i as i32;
        lay(&mut s, style, (3, DONE), (5, y), Season::Summer);
        for k in [-24, 5 * i as i32 - 2, 34] {
            let at = (5 * TILE + k, y * TILE + 13 - lift(k as f32) as i32);
            s.folk.push(walker(at, 2 * i as u32 + 1));
        }
    }
    ("stairs-climb".into(), s.render(Light::Day))
}

/// Those that go east or west, and any flight there is in the town already.
pub fn sides() -> Vec<(String, Canvas)> {
    let (cfg, mut sim) = town();
    at_hour(&mut sim, &cfg, (12, 29), 13 * 60);
    let w = sim.world.width() as i32;
    let mut out = vec![sheets(Season::Summer, DONE, "sheet").remove(1)];
    out.push(sheets(Season::Winter, DONE, "snow").remove(1));
    out.push(sheets(Season::Summer, 1, "site").remove(1));
    for (k, p) in sim.overseer.placed.clone().iter().enumerate() {
        let climbs = cfg.catalog.thing(p.item).is_some_and(|t| t.climbs > 0);
        if climbs {
            // As it will be once it is paid for.
            sim.overseer.grant(9_000, &cfg.economy);
            let _ = sim.pay_towards(p.id, cfg.catalog.missing(p), &cfg);
            let at = (p.tile as i32 % w - 9, p.tile as i32 / w - 5);
            out.push((
                format!("stairs-own-{k}"),
                view(&sim, &cfg, at, Light::Day, false),
            ));
        }
    }
    out.push(climbers());
    out
}

pub fn all() -> Vec<(String, Canvas)> {
    let (cfg, mut sim) = town();
    at_hour(&mut sim, &cfg, (6, 14), 11 * 60);
    sim.overseer.grant(40_000, &cfg.economy);
    let look = Look::today(&sim, &cfg);
    let mut out = sheets(Season::Summer, DONE, "sheet");
    out.extend(sheets(Season::Winter, DONE, "snow"));
    for built in 0..DONE {
        out.extend(sheets(Season::Summer, built, &format!("site{built}")));
    }
    let mut at = Vec::new();
    for flight in [(2, 0), (4, 0), (3, 3), (1, 1), (0, 2)] {
        at.extend(buy(&mut sim, &cfg, flight, 100));
    }
    out.push(("stairs-map".into(), chart(&sim, look, HOME, (200, 210))));
    for (k, b) in at.iter().enumerate() {
        let from = (b.0 - 9, b.1 - 5);
        let c = near(&sim, &cfg, from, Light::Day);
        out.push((format!("stairs-near-{k}"), c));
        if k == 2 {
            let c = near(&sim, &cfg, from, Light::Night);
            out.push(("stairs-night".into(), c));
        }
    }
    let fire = (sim.camp.tile as i32 % 768, sim.camp.tile as i32 / 768);
    let far = far_of((fire.0 - 40, fire.1 - 22), |at| {
        near(&sim, &cfg, at, Light::Day)
    });
    out.push(("stairs-far".into(), far));
    let shown = Parts {
        sign: 126,
        clock: 78,
        shop: true,
        ..Parts::default()
    };
    let l = Layout::new(Vec2::new(1280.0, 720.0), 2.0, &shown);
    for page in 0..2 {
        let (c, _) = shop::panel_picture((Tab::Town, page), Mouse::AWAY, &l, (&sim, &cfg));
        out.push((format!("stairs-shop-{page}"), c.scaled(2)));
    }
    for (name, season) in [("cards", Season::Summer), ("cards-snow", Season::Winter)] {
        let mut c = Canvas::filled(5 * 60, 56, hex(0xfffaf0));
        for (i, item) in STAIRS.into_iter().enumerate() {
            c.draw(&decor::card(item, season), i as i32 * 60 + 3, 4);
        }
        out.push((format!("stairs-{name}"), c.scaled(3)));
    }
    out
}
