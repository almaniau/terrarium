//! The trader's cart (E2), drawn without a window for approval before any of
//! it goes into the game.

use macroquad::prelude::Vec2;
use terrarium_core::time::Season;
use terrarium_core::villager::{Good, STEP};
use terrarium_core::{SimConfig, SimState};

use super::acts::Emote;
use super::book::{VIEWS, View};
use super::buildings;
use super::canvas::{Canvas, hex};
use super::cart::{self, FULL, GOODS};
use super::decor::{self, Dress, Item};
use super::gather_sample::{self, VIEW, with_cart};
use super::homes;
use super::kit::TILE;
use super::preview::Light;
use super::sprigs_sample::{Folk, SCALE, Stage, ZOOM, bars, folk, home, mouse, name, over, tag};
use super::ui_kit::{self as ui, Icon, Skin};
use crate::cart::{self as cart_ui, Stand};
use crate::hud::AT;

/// Everything there is of it, large.
fn parts() -> Canvas {
    let mut c = Canvas::filled(320, 200, hex(0x79b862));
    let put = |c: &mut Canvas, a: &Canvas, x: i32, foot: i32| {
        c.oval_a(x + a.w / 2, foot - 1, a.w / 2 - 2, 2, hex(0x283e48), 0.22);
        c.draw(a, x, foot - a.h);
    };
    let all = GOODS.map(|g| (g, FULL));
    put(&mut c, &cart::team(&all, 0, false).0, 10, 60);
    put(&mut c, &cart::team(&[(Good::Wood, 2)], 1, true).0, 120, 60);
    for (i, v) in VIEWS.into_iter().enumerate() {
        put(&mut c, &cart::trader(v, 0), 236 + i as i32 * 26, 60);
    }
    for (row, good) in GOODS.into_iter().enumerate() {
        for level in 0..=FULL {
            let x = 12 + i32::from(level) * 24 + row as i32 * 104;
            put(&mut c, &cart::crate_of(good, level), x, 100);
        }
        put(&mut c, &cart::load(good), 20 + row as i32 * 30, 130);
    }
    for step in 0..3 {
        put(&mut c, &cart::donkey(step), 130 + step as i32 * 44, 134);
    }
    c.scaled(4)
}

/// The middle of town: a road past the fire.
const ROWS: [&str; 12] = [
    "....................",
    "..,.................",
    "................,,..",
    "....................",
    "....................",
    "..............,.....",
    "....................",
    ".,..................",
    "====================",
    "====================",
    "....................",
    ".....,..........,...",
];

fn town(season: Season) -> Stage {
    let mut s = Stage::new(&ROWS, season);
    s.dwelling(home(0, 0), (60, 60));
    s.dwelling(home(2, 2), (222, 56));
    s.decor(Item::Lamp, 0, (100, 64));
    s.decor(Item::Bench, 0, (252, 114));
    s.stand(buildings::bake_campfire(1), (8, 14), (204, 112));
    s.lights.push((204, 104, 44));
    s
}

/// The cart with its foot at `at`, and its light if the lantern is lit.
fn drive(s: &mut Stage, crates: &[(Good, u8)], step: usize, lit: bool, at: (i32, i32)) {
    let (a, foot) = cart::team(crates, step, lit);
    if lit {
        let (x, y) = cart::LANTERN;
        s.lights.push((at.0 - foot.0 + x, at.1 - foot.1 + y, 34));
    }
    s.stand(a, foot, at);
}

fn lead(s: &mut Stage, view: View, leg: usize, at: (i32, i32)) {
    let a = cart::trader(view, leg);
    s.stand(a, (10, 21), at);
}

/// Somebody on the way with a load in their arms.
fn brings(s: &mut Stage, good: Good, f: Folk) {
    let a = cart::load(good);
    let out = match (f.view, f.left) {
        (View::Side, false) => 8,
        (View::Side, true) => -8,
        _ => 0,
    };
    let at = (f.at.0 - a.w / 2 + out, f.at.1 - 10);
    // From behind, their back hides it.
    let depth = if f.view == View::Back { -1 } else { 1 };
    s.things.push((f.at.1 + depth, a, at));
    s.folk.push(f);
}

fn walks(at: (i32, i32), who: &'static str, id: u32, left: bool, leg: usize) -> Folk {
    Folk {
        view: View::Side,
        left,
        leg,
        ..folk(at, who, id)
    }
}

fn child(f: Folk, emote: Option<Emote>) -> Folk {
    Folk {
        child: true,
        emote,
        ..f
    }
}

fn arrives() -> Canvas {
    let mut s = town(Season::Summer);
    s.decor(Item::Oak, 0, (26, 58));
    s.decor(Item::Birch, 0, (300, 60));
    drive(&mut s, &GOODS.map(|g| (g, 0)), 1, false, (88, 150));
    lead(&mut s, View::Side, 1, (152, 150));
    s.folk = vec![
        child(walks((192, 144), "cheery", 8, true, 1), Some(Emote::Heart)),
        folk((236, 100), "gentle", 3),
        walks((284, 140), "bookish", 5, true, 2),
    ];
    s.render(Light::Day).crop(0, 0, 1280, 720)
}

/// The crates in the air over the cart: `shown` is what each says on its
/// front, and `on` the one the mouse is on.
fn offers(u: &mut Canvas, mid: i32, y: i32, shown: &[(Good, u8, &str, u32)], on: usize, k: &Skin) {
    let n = shown.len() as i32;
    for (i, &(good, level, says, pays)) in shown.iter().enumerate() {
        let x = mid + (2 * i as i32 - n + 1) * 25;
        let up = if i == on { 5 } else { 0 };
        let a = cart::crate_of(good, level).scaled(2);
        u.draw(&a, x - a.w / 2, y - a.h - up);
        // How many, on a board across its front.
        let w = ui::width(says) + 8;
        ui::slab(u, x - w / 2, y - 18 - up, w, 14, k.paper);
        ui::text(u, x - ui::width(says) / 2, y - 15 - up, says, k.ink);
        tag(u, x, y - up, pays, k);
        if i == on {
            let what = match good {
                Good::Food => "Food",
                Good::Wood => "Wood",
                Good::Stone => "Stone",
            };
            name(u, x, y - a.h - 24, what, k);
        }
    }
}

const PARKED: (i32, i32) = (136, 124);

/// The mouse is on the wood: the trees it would come from light up.
fn picks() -> Canvas {
    let mut s = town(Season::Summer);
    for (item, at) in [
        (Item::Oak, (22, 66)),
        (Item::Pine, (20, 108)),
        (Item::Birch, (292, 62)),
        (Item::Oak, (304, 118)),
    ] {
        let a = decor::bake(item, Dress::new(Season::Summer));
        let corner = (at.0 - a.foot.0 - homes::RIM, at.1 - a.foot.1 - homes::RIM);
        s.things.push((at.1, homes::rim(&a.canvas), corner));
        s.decor(item, 0, at);
    }
    drive(&mut s, &[], 0, false, PARKED);
    lead(&mut s, View::Front, 0, (78, 128));
    s.folk = vec![
        folk((236, 134), "gentle", 3),
        walks((52, 146), "sporty", 6, false, 1),
    ];
    let mut c = s.render(Light::Day).crop(0, 0, 1280, 720);
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        bars(u, &k);
        let shown = [
            (Good::Food, FULL, "15", 45),
            (Good::Wood, FULL, "20", 40),
            (Good::Stone, FULL, "12", 60),
        ];
        offers(u, 246, 138, &shown, 1, &k);
        mouse(u, 261, 124);
    });
    c
}

/// Those with time to spare bring it over, and the crate fills up.
fn loads() -> Canvas {
    let mut s = town(Season::Summer);
    s.decor(Item::Oak, 0, (22, 66));
    s.decor(Item::Birch, 0, (292, 62));
    drive(&mut s, &[(Good::Wood, 2)], 0, false, PARKED);
    lead(&mut s, View::Front, 0, (78, 128));
    brings(&mut s, Good::Wood, walks((40, 142), "sporty", 6, false, 1));
    brings(&mut s, Good::Wood, walks((250, 146), "gruff", 2, true, 2));
    brings(
        &mut s,
        Good::Wood,
        Folk {
            view: View::Back,
            ..folk((118, 140), "cheery", 1)
        },
    );
    s.folk.push(child(folk((216, 134), "dreamy", 4), None));
    let mut c = s.render(Light::Day).crop(0, 0, 1280, 720);
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        bars(u, &k);
        // Over the crate, where it stands on the cart.
        name(u, 206, 104, "Wood", &k);
        let w = ui::width("12/20") + 10;
        ui::slab(u, 206 - w / 2, 123, w, 17, k.paper);
        ui::text(u, 206 - w / 2 + 5, 128, "12/20", k.ink);
        tag(u, 206, 139, 40, &k);
        mouse(u, 214, 176);
    });
    c
}

/// The next evening it rolls on, and pays.
fn leaves() -> Canvas {
    let mut s = town(Season::Summer);
    s.decor(Item::Oak, 0, (26, 58));
    s.decor(Item::Birch, 0, (300, 60));
    drive(&mut s, &[(Good::Wood, FULL)], 2, true, (176, 150));
    lead(&mut s, View::Side, 2, (240, 150));
    s.folk = vec![
        Folk {
            emote: Some(Emote::Heart),
            ..folk((96, 128), "sporty", 6)
        },
        child(walks((70, 146), "cheery", 8, false, 1), None),
        folk((52, 122), "gruff", 2),
    ];
    let mut c = s.render(Light::Gold).crop(0, 0, 1280, 720);
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        bars(u, &k);
        let w = ui::width("+40") + 24;
        ui::slab(u, 278, 170, w, 17, k.paper);
        ui::icon(u, Icon::Sprig, 281, 172);
        ui::text(u, 297, 175, "+40", k.ink);
    });
    c
}

/// It stays the night by the fire.
fn stays() -> Canvas {
    let mut s = town(Season::Winter);
    s.decor(Item::Pine, 0, (26, 58));
    s.decor(Item::Pine, 0, (300, 60));
    let crates = [(Good::Food, FULL), (Good::Wood, FULL), (Good::Stone, FULL)];
    drive(&mut s, &crates, 0, true, PARKED);
    lead(&mut s, View::Front, 0, (186, 98));
    s.folk = vec![
        folk((226, 100), "gentle", 3),
        Folk {
            view: View::Back,
            emote: Some(Emote::Note),
            ..folk((210, 136), "cheery", 1)
        },
    ];
    s.render(Light::Night).crop(0, 0, 1280, 720)
}

/// A real town with the cart in it, and the crates `shown` over it: which one
/// the mouse is on, or none for the cart itself.
fn real(
    (cfg, sim): &(SimConfig, SimState),
    season: Season,
    (dark, light): (f32, Light),
    shown: Option<Option<usize>>,
) -> Canvas {
    let v = sim.trade.visit().expect("the cart is there");
    let up = matches!(shown, Some(Some(_)));
    let asked = shown.flatten().map(|i| v.crates[i]);
    let lit = asked.map_or(Vec::new(), |o| sim.comes_from(o, cfg));
    let foot = crate::render::cart::top(sim).expect("it is there");
    let from = (foot.x as i32 - VIEW.0 / 2, foot.y as i32 - VIEW.1 / 2 + 2);
    let stage = with_cart(sim, cfg, season, from, (dark, up, &lit));
    let mut c = stage.render(light).crop(0, 0, 1280, 720);
    let unit = (TILE * ZOOM) as f32;
    let top = (foot - Vec2::new(from.0 as f32, from.1 as f32)) * unit;
    let s = SCALE as f32;
    let k = ui::skin(false);
    let stand = Stand::new(v, up, top, Vec2::new(1280.0, 720.0), s);
    let on = shown.flatten().map(|i| stand.spot(i).center() + 14.0);
    over(&mut c, 0, 0, 640, 360, |u| {
        bars(u, &k);
        if shown.is_some() {
            let (a, f) = cart_ui::picture(&stand, v, on);
            let at = (f.at / s).round();
            u.draw(&a, at.x as i32 - AT, at.y as i32 - AT);
            let on = on.unwrap_or(top + Vec2::new(20.0, 110.0)) / s;
            mouse(u, on.x as i32, on.y as i32);
        }
        if let Some(n) = cart_ui::paying(sim) {
            let a = cart_ui::paid_picture(n);
            let at = top / s;
            u.draw(&a, at.x as i32 - a.w / 2, at.y as i32 - 20 - AT);
        }
    });
    c
}

/// A visit from its arrival to its leaving, in a real town.
fn visit() -> Vec<(&'static str, Canvas)> {
    let (cfg, mut sim) = gather_sample::town();
    // Not the one that was there while things were set down around it.
    while sim.trade.visit().is_some() {
        sim.step(&cfg);
    }
    let day = (0.0, Light::Day);
    while !sim.trade.visit().is_some_and(|v| {
        let (now, whole) = (v.roll(sim.tick).off.unsigned_abs(), v.run * STEP);
        now * 2 < whole
    }) {
        sim.step(&cfg);
    }
    let mut out = vec![(
        "cart-6-comes",
        real(&(cfg.clone(), sim.clone()), Season::Summer, day, None),
    )];
    let step = |sim: &mut SimState, until: &dyn Fn(&SimState) -> bool| {
        while !until(sim) {
            sim.step(&cfg);
        }
    };
    let there = |sim: &SimState| sim.trade.visit().is_some_and(|v| v.parked(sim.tick));
    step(&mut sim, &there);
    let wood = |sim: &SimState| {
        let v = sim.trade.visit().expect("it is there");
        v.crates.iter().position(|o| o.good == Good::Wood)
    };
    let i = wood(&sim).expect("there are trees");
    let shot = |sim: &SimState, season, light, shown| {
        real(&(cfg.clone(), sim.clone()), season, light, shown)
    };
    out.push((
        "cart-7-asks",
        shot(&sim, Season::Summer, day, Some(Some(i))),
    ));
    sim.pick_crate(i);
    step(&mut sim, &|s| {
        let v = s.trade.visit().expect("it is there");
        v.order().is_some_and(|o| v.loaded() * 2 >= o.count)
    });
    out.push(("cart-8-fills", shot(&sim, Season::Summer, day, Some(None))));
    step(&mut sim, &|s| {
        s.trade.visit().is_some_and(|v| v.by_the_fire(s.tick))
    });
    let night = (1.0, Light::Night);
    out.push(("cart-9-waits", shot(&sim, Season::Summer, night, None)));
    step(&mut sim, &|s| {
        let far = |v: &terrarium_core::trade::Visit| v.roll(s.tick).off.unsigned_abs();
        s.trade
            .visit()
            .is_some_and(|v| v.paid().is_some() && far(v) > 2 * STEP)
    });
    out.push((
        "cart-10-goes",
        shot(&sim, Season::Summer, (0.4, Light::Gold), None),
    ));
    out
}

pub fn all() -> Vec<(String, Canvas)> {
    [
        ("cart-0-parts", parts()),
        ("cart-1-arrives", arrives()),
        ("cart-2-pick", picks()),
        ("cart-3-load", loads()),
        ("cart-4-leaves", leaves()),
        ("cart-5-night", stays()),
    ]
    .into_iter()
    .chain(visit())
    .map(|(name, c)| (name.to_string(), c))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_of_the_cart_draws() {
        for (name, c) in all() {
            assert!(c.w == 1280 && c.h >= 720, "{name}: {} x {}", c.w, c.h);
            assert!(c.rgba().chunks(4).all(|p| p[3] == 255), "{name} has holes");
        }
    }
}
