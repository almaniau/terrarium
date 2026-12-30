//! Gatherings as the game holds them, drawn without a window: a real town,
//! run until the thing is on, with everybody where the sim put them.

use macroquad::prelude::Vec2;
use terrarium_core::ai::{Action, Stage as Doing};
use terrarium_core::camp::BuildingKind;
use terrarium_core::gather::Kind;
use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState, Terrain};

use super::acts::{self, Age};
use super::book::Seat;
use super::canvas::Canvas;
use super::decor;
use super::gather as pictures;
use super::homes;
use super::kit::TILE;
use super::preview::Light;
use super::sprigs_sample::{Folk, SCALE, Stage, ZOOM, bars, folk, mouse, over};
use super::ui_kit;
use super::year::Look;
use crate::hud::AT;
use crate::render::cart;
use crate::render::entities::villager_pos;
use crate::render::facing::{self, Facing, Facings, Want};
use crate::render::folk::FEET;
use crate::render::gather::{self, Laid};
use crate::render::{needs, paint, structures, visitors};
use crate::shelf::{self, Shelf, Spot};
use crate::shop::{self, Tab};
use crate::tend::home_look;
use crate::ui::{Layout, Mouse, Parts};

/// Tiles across and down.
pub(super) const VIEW: (i32, i32) = (22, 13);

/// A town some weeks old, with benches, lamps, and stalls by its fire.
pub fn town() -> (SimConfig, SimState) {
    let cfg = SimConfig::embedded().expect("the data is good");
    let cfg = cfg.with_fast_clock();
    let mut sim = SimState::new(42, &cfg).expect("a town");
    for _ in 0..24 {
        sim.quiet_day(&cfg);
    }
    for _ in 0..2 * cfg.time.ticks_per_day {
        sim.step(&cfg);
    }
    sim.overseer.grant(50_000, &cfg.economy);
    let w = sim.world.width();
    let fire = sim.camp.tile;
    let mut near: Vec<u32> = (0..41 * w).map(|k| fire - 20 * w - w / 2 + k).collect();
    near.sort_by_key(|&t| {
        let (dx, dy) = ((t % w).abs_diff(fire % w), (t / w).abs_diff(fire / w));
        (dx * dx + dy * dy).abs_diff(30)
    });
    let things = &cfg.catalog.things;
    let id = |key: &str| things.iter().find(|t| t.key == key).map(|t| t.id);
    for key in [
        "fruit_stall",
        "flower_stall",
        "craft_stall",
        "lamp",
        "bench",
    ] {
        let Some(id) = id(key) else { continue };
        near.iter().any(|&t| sim.place(id, t, 0, &cfg).is_ok());
    }
    (cfg, sim)
}

/// Run `sim` until `kind` is on and those who come are there.
fn wait(sim: &mut SimState, cfg: &SimConfig, kind: Kind) -> bool {
    for _ in 0..40 * cfg.time.ticks_per_day {
        sim.step(cfg);
        let on = sim.gather.now().filter(|g| g.kind == kind);
        let part = if kind == Kind::PuppetShow { 19 } else { 15 };
        if on.is_some_and(|g| sim.tick >= g.since + (g.until - g.since) * part / 20) {
            return true;
        }
    }
    false
}

/// The town around tile (`x0`, `y0`), as it is now.
fn around(sim: &SimState, cfg: &SimConfig, season: Season, at: (i32, i32)) -> Stage {
    with_cart(sim, cfg, season, at, (0.0, false, &[]))
}

/// A bridge or stairs as the game draws them, on a picture from (`x0`, `y0`).
pub(super) fn lay_way(
    s: &mut Stage,
    p: &crate::render::decor::Piece,
    look: Look,
    (x0, y0): (i32, i32),
) {
    let dress = decor::Dress {
        turn: p.turn,
        long: p.long,
        stage: p.stage,
        ..decor::Dress::new(look)
    };
    let [under, over] = decor::halves(p.item, dress).expect("a bridge or stairs");
    let t = TILE as f32;
    let foot = (
        (p.foot.x * t).round() as i32 - x0 * TILE,
        (p.foot.y * t).round() as i32 - y0 * TILE - 1,
    );
    let at = (foot.0 - under.foot.0, foot.1 - under.foot.1);
    s.ground.draw_a(&under.canvas, at.0, at.1, 1.0);
    for (x, y, r) in over.lights {
        s.lights.push((at.0 + x, at.1 + y, r));
    }
    let base = (p.over_base() * t) as i32 - y0 * TILE;
    s.things.push((base, over.canvas, at));
}

/// And with the trader's cart: how dark it is, whether its crates are in the
/// air, and the tiles that are lit up.
pub(super) fn with_cart(
    sim: &SimState,
    cfg: &SimConfig,
    season: Season,
    (x0, y0): (i32, i32),
    (dark, up, lit): (f32, bool, &[u32]),
) -> Stage {
    let w = sim.world.width();
    let ground = |x: i32, y: i32| {
        let t = (y * w as i32 + x) as usize;
        match sim.world.terrain_at(t) {
            Terrain::Farmland => ':',
            Terrain::DeepWater | Terrain::ShallowWater | Terrain::River => 'w',
            Terrain::Sand => 's',
            Terrain::Forest => ',',
            _ => '.',
        }
    };
    let rows: Vec<String> = (y0..y0 + VIEW.1)
        .map(|y| (x0..x0 + VIEW.0).map(|x| ground(x, y)).collect())
        .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let mut s = Stage::new(&rows, season);
    let at = |p: Vec2| {
        let t = TILE as f32;
        let from = |v: f32, o: i32| ((v - o as f32) * t).round() as i32;
        (from(p.x, x0), from(p.y, y0) - 1)
    };
    let look = Look::today(sim, cfg);
    let painter = paint::Painter::new(look);
    for st in paint::stands(
        &sim.world,
        Some(sim.camp.tile),
        x0 - 1,
        y0,
        x0 + VIEW.0,
        y0 + VIEW.1 + 3,
    ) {
        let a = painter.tree_art(paint::Painter::index(
            &sim.world,
            Some(sim.camp.tile),
            look,
            &st,
        ));
        let to = (st.foot.0 - x0 * TILE, st.foot.1 - y0 * TILE);
        if lit.contains(&st.tile) {
            let mut whole = a.trunk.clone();
            whole.draw(&a.canopy, 0, 0);
            let corner = (to.0 - a.foot.0 - homes::RIM, to.1 - a.foot.1 - homes::RIM);
            s.things.push((to.1, homes::rim(&whole), corner));
        }
        s.stand(a.trunk.clone(), a.foot, to);
        s.stand(a.canopy.clone(), a.foot, to);
        if super::year::lit(&sim.world, Some(sim.camp.tile), look, &st) {
            s.lights.push((
                to.0,
                to.1 - crate::render::light::STAR as i32,
                crate::render::light::FIR as i32,
            ));
        }
    }
    for b in &sim.buildings {
        let foot = at(structures::foot(b.kind, b.tile, w));
        if b.kind == BuildingKind::Hut && b.complete() {
            s.dwelling(home_look(sim, b.id), foot);
        } else {
            let a = super::assets::embedded().building(b.kind, season, b.complete());
            s.stand(a.canvas, a.foot, foot);
        }
    }
    for p in crate::render::decor::pieces(sim, cfg, None, None) {
        if p.item.way() {
            // `bridge_sample` lays those on the ground it paints.
            continue;
        }
        let d = decor::Dress {
            turn: p.turn,
            joins: p.joins,
            ..decor::Dress::new(look)
        };
        let a = decor::bake(p.item, d);
        let (x, y) = at(p.foot);
        for l in &a.lights {
            s.lights.push((x - a.foot.0 + l.0, y - a.foot.1 + l.1, l.2));
        }
        s.stand(a.canvas, a.foot, (x, y));
    }
    let (cx, cy) = (sim.camp.tile % w, sim.camp.tile / w);
    let fire = at(Vec2::new(cx as f32 + 0.5, cy as f32 + 0.95));
    if !gather::tall(sim) {
        s.stand(super::buildings::bake_campfire(1), (8, 14), fire);
    }
    if !gather::tall(sim) {
        s.lights.push((fire.0, fire.1 - 8, 60));
    }
    for (p, reach) in gather::lights(sim) {
        let (x, y) = at(p);
        s.lights.push((x, y, (reach * TILE as f32 * 0.45) as i32));
    }
    if let Some(p) = needs::ladder(sim) {
        let a = super::trouble::ladder(structures::LADDER);
        let (x, y) = at(p);
        s.things.push((y, a.clone(), (x - a.w / 2, y + 1 - a.h)));
    }
    for l in gather::laid(sim) {
        lay(&mut s, &l, at(l.foot), at(Vec2::new(0.0, l.base)).1);
    }
    if let Some(c) = cart::seen(sim, dark, up) {
        let (a, foot) = super::cart::rolling(&c.look.crates, c.look.step, c.look.lit);
        let (a, foot) = if c.east {
            (a, foot)
        } else {
            (flipped(&a), (a.w - 1 - foot.0, foot.1))
        };
        s.stand(a, foot, at(c.foot));
        if let Some((p, reach)) = cart::light(sim).filter(|_| dark > 0.0) {
            let (x, y) = at(p);
            s.lights.push((x, y, (reach * TILE as f32 * 0.8) as i32));
        }
        let t = c.trader;
        let a = super::cart::trader(t.face.view(), t.leg);
        let a = if t.face.mirrored() { flipped(&a) } else { a };
        let foot = (a.w / 2, a.h - 1);
        s.stand(a, foot, at(t.foot));
    }
    let guests = visitors::seen(sim, cfg, 0.0, season);
    for v in guests.iter().filter(|v| v.solid > 0.5) {
        let to = at(v.foot);
        if to.0 < -8 || to.1 < 0 || to.0 > VIEW.0 * TILE + 8 || to.1 > VIEW.1 * TILE + 24 {
            continue;
        }
        s.folk.push(Folk {
            view: v.face.view(),
            left: v.face.mirrored(),
            leg: v.leg,
            emote: v.happy.then_some(acts::Emote::Heart),
            child: v.child,
            guest: Some(v.guest),
            ..folk(to, v.who.0, v.who.1)
        });
    }
    for v in &sim.villagers {
        let place = gather::place(sim, v);
        let down = place.map_or(Vec2::ZERO, |p| p.shift);
        let foot = villager_pos(v, w, 1.0) + Vec2::new(0.0, FEET) + down;
        let to = at(foot);
        let far = to.0 < -8 || to.1 < 0 || to.0 > VIEW.0 * TILE + 8 || to.1 > VIEW.1 * TILE + 24;
        if far || v.sleeping {
            continue;
        }
        let want = facing::want(v, w, None);
        let sits = needs::sits(v);
        let face = place.map(|p| p.face).or(sits.then_some(Facing::Front));
        let want = face.map_or(want, Want::Face);
        let face = Facings::default().face(v.id, want, 0.0);
        let who = sim.personality(v.id);
        let working = v.task.stage == Doing::Work;
        let act = acts::act(v.task.action, working, v.is_moving(), false);
        let f = acts::frame(act, who, v.id, Age::Adult, 7.3);
        if let Some((good, _)) = v.carrying {
            let a = super::cart::load(good);
            let out = cart::reach_out(face) as i32;
            let depth = if face == Facing::Back { -1 } else { 1 };
            let corner = (to.0 - a.w / 2 + out, to.1 - 10);
            s.things.push((to.1 + depth, a, corner));
        }
        s.folk.push(Folk {
            view: face.view(),
            left: face.mirrored(),
            leg: f.pose.leg,
            seat: place.map_or(sits.then_some(Seat::Ground), |p| p.seat),
            tool: f.prop.filter(|_| {
                matches!(
                    v.task.action,
                    Action::Mend | Action::DigOut | Action::FillIn
                )
            }),
            emote: f.emote.filter(|_| needs::thought(sim, cfg, v.id).is_none()),
            child: v.is_child(sim.tick, cfg),
            ..folk(to, who.name(), sim.soul(v.id))
        });
    }
    s
}

fn flipped(a: &Canvas) -> Canvas {
    let mut c = Canvas::new(a.w, a.h);
    for x in 0..a.w {
        c.draw_region(a, x, 0, 1, a.h, a.w - 1 - x, 0);
    }
    c
}

fn lay(s: &mut Stage, l: &Laid, to: (i32, i32), base: i32) {
    let (c, down) = l.bit.art(1);
    let corner = (to.0 - c.w / 2, to.1 + 1 - (c.h - down));
    if l.bit.flat() {
        s.lay(&c, corner.0, corner.1);
    } else {
        s.things.push((base, c, corner));
    }
}

/// The corner of the view with `kind`'s place in its middle.
pub(super) fn corner(sim: &SimState, tile: u32) -> (i32, i32) {
    let w = sim.world.width();
    let (x, y) = ((tile % w) as i32, (tile / w) as i32);
    (x - VIEW.0 / 2 + 1, y - VIEW.1 / 2)
}

fn held((cfg, sim): &(SimConfig, SimState), kind: Kind) -> Canvas {
    let mut sim = sim.clone();
    if cfg.gatherings.def(kind).price > 0 {
        let _ = sim.book(kind, cfg);
    }
    assert!(wait(&mut sim, cfg, kind), "{kind:?} is held");
    let g = sim.gather.now().expect("it is on");
    let (light, season) = match kind {
        Kind::Picnic | Kind::Market => (Light::Day, Season::Summer),
        Kind::Feast => (Light::Gold, Season::Autumn),
        _ => (Light::Night, Season::Summer),
    };
    let mut from = corner(&sim, g.tile);
    if kind == Kind::Fireworks {
        // More of the sky.
        from.1 -= 3;
    }
    let mut c = around(&sim, cfg, season, from).render(light);
    if gather::sky(&sim) {
        sky(&mut c, &sim, from);
    }
    c.crop(0, 0, 1280, 768)
}

/// The fireworks a few seconds in.
fn sky(c: &mut Canvas, sim: &SimState, from: (i32, i32)) {
    let w = sim.world.width();
    let (fx, fy) = (sim.camp.tile % w, sim.camp.tile / w);
    let unit = (TILE * ZOOM) as f32;
    for s in gather::shells(41.6) {
        let x = ((fx as f32 + 0.5 + s.at.x - from.0 as f32) * unit) as i32;
        let y = ((fy as f32 + 0.5 + s.at.y - from.1 as f32) * unit) as i32;
        let (burst, r, colors) = gather::shape(s.shape);
        match s.age {
            Some(age) => {
                c.glow(x, y, r * 7, colors[0], 0.16 * (1.0 - age));
                let a = pictures::firework(burst, r, colors, age).scaled(ZOOM);
                c.draw(&a, x - a.w / 2, y - a.h / 2);
            }
            None => {
                for k in 0..14 {
                    let a = 1.0 - k as f32 / 14.0;
                    c.rect_a(x, y + k * ZOOM, ZOOM, ZOOM, colors[0], a);
                }
            }
        }
    }
}

/// The shelf with the events out: the mouse is on one of them, and the town
/// shows what it would set out.
fn offered((cfg, sim): &(SimConfig, SimState), i: usize, pays: bool) -> Canvas {
    let mut sim = sim.clone();
    let mut shelf = Shelf::default();
    shelf.press(Spot::Gather, &mut sim, cfg);
    if pays {
        shelf.press(shelf.spots()[i], &mut sim, cfg);
    }
    let plan = shelf.planned(Some(i), &sim, cfg).expect("there is room");
    let mut from = corner(&sim, plan.tile);
    from.1 += if plan.kind == Kind::Fireworks { -3 } else { 2 };
    let mut c = around(&sim, cfg, Season::Summer, from)
        .render(Light::Day)
        .crop(0, 0, 1280, 720);
    let w = sim.world.width();
    let unit = (TILE * ZOOM) as f32;
    let at = |p: Vec2| {
        let to = (p - Vec2::new(from.0 as f32, from.1 as f32)) * unit;
        (to.x as i32, to.y as i32)
    };
    for l in gather::set_out(plan.kind, plan.tile, &plan.parts, w) {
        let (a, down) = l.bit.art(1);
        let a = a.scaled(ZOOM);
        let (x, y) = at(l.foot);
        c.draw_a(&a, x - a.w / 2, y - a.h + down * ZOOM, gather::GHOST);
    }
    if plan.kind == Kind::Fireworks {
        let (fx, fy) = (plan.tile % w, plan.tile / w);
        for (i, up) in gather::OFFERED {
            let (burst, r, colors) = gather::shape(i);
            let a = pictures::firework(burst, r, colors, 0.35).scaled(ZOOM);
            let (x, y) = at(Vec2::new(fx as f32 + 0.5 + up.0, fy as f32 + 0.5 + up.1));
            c.draw_a(&a, x - a.w / 2, y - a.h / 2, gather::GHOST);
        }
    }
    let parts = Parts {
        sign: 126,
        clock: 78,
        shelf: shelf.spots().len(),
        ..Parts::default()
    };
    let s = SCALE as f32;
    let l = Layout::new(Vec2::new(1280.0, 720.0), s, &parts);
    let spot = l.slot(i).expect("the shelf is there").center();
    let on = Mouse {
        at: spot,
        down: false,
    };
    over(&mut c, 0, 0, 640, 360, |u| {
        bars(u, &ui_kit::skin(false));
        for (a, f) in shelf::picture(&shelf, &l, (&sim, cfg), on) {
            let at = (f.at / s).round();
            u.draw(&a, at.x as i32 - AT, at.y as i32 - AT);
        }
        mouse(u, (spot.x / s) as i32, (spot.y / s) as i32);
    });
    c
}

/// The shop with the stalls in it.
fn for_sale((cfg, sim): &(SimConfig, SimState)) -> Canvas {
    let from = corner(sim, sim.camp.tile);
    let mut c = around(sim, cfg, Season::Summer, from)
        .render(Light::Day)
        .crop(0, 0, 1280, 720);
    let parts = Parts {
        sign: 126,
        clock: 78,
        shop: true,
        ..Parts::default()
    };
    let s = SCALE as f32;
    let l = Layout::new(Vec2::new(1280.0, 720.0), s, &parts);
    over(&mut c, 0, 0, 640, 360, |u| {
        bars(u, &ui_kit::skin(false));
        let (a, f) = shop::panel_picture((Tab::Always, 1), Mouse::AWAY, &l, (sim, cfg));
        let at = (f.at / s).round();
        u.draw(&a, at.x as i32 - AT, at.y as i32 - AT);
    });
    c
}

/// Every gathering, by name.
pub fn all() -> Vec<(String, Canvas)> {
    let town = town();
    [
        ("held-1-picnic", Kind::Picnic),
        ("held-2-campfire", Kind::Campfire),
        ("held-3-market", Kind::Market),
        ("held-4-feast", Kind::Feast),
        ("held-5-puppet-show", Kind::PuppetShow),
        ("held-6-fireworks", Kind::Fireworks),
    ]
    .into_iter()
    .map(|(name, kind)| (name.to_string(), held(&town, kind)))
    .chain(
        [
            ("offer-1-feast", 0, false),
            ("offer-2-puppet-show", 1, true),
            ("offer-3-fireworks", 2, false),
        ]
        .into_iter()
        .map(|(name, i, pays)| (name.to_string(), offered(&town, i, pays))),
    )
    .chain([("offer-4-stalls".to_string(), for_sale(&town))])
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_real_feast_draws() {
        let c = held(&town(), Kind::Feast);
        assert_eq!((c.w, c.h), (1280, 768));
        assert!(c.rgba().chunks(4).all(|p| p[3] == 255), "it has holes");
    }
}
