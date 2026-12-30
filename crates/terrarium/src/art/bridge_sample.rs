//! Rivers that divide the island, and bridges over them, drawn from a town
//! without a window.

use macroquad::math::vec2;
use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState};

use super::book::View;
use super::bridges::Style::{self, *};
use super::bridges::{BACK, DEEP, LAND, STYLES, UNDER, across, along};
use super::canvas::{Canvas, hex};
use super::kit::{O, TILE};
use super::land_sample::scene;
use super::light_sample::at_hour;
use super::preview::Light;
use super::sprigs_sample::{Folk, Stage, folk};
use super::turf_sample::far_of;
use super::water_sample::town;
use super::year::Look;
use crate::render::folk::FEET;
use crate::render::paths::worn_paths;
use crate::render::{decor, paint};

type Tile = (i32, i32);

/// The island from above, `across` tiles from `from`, at 4 pixels a tile.
pub(super) fn chart(sim: &SimState, look: Look, from: Tile, (tw, th): Tile) -> Canvas {
    let side = paint::map_side(&sim.world);
    let mut all = vec![0; (side * sim.world.height() * paint::MAP_PX * 4) as usize];
    paint::paint_map(&sim.world, look, &mut all);
    let px = paint::MAP_PX as i32;
    let part: Vec<u8> = (0..th * px)
        .flat_map(|y| {
            let a = ((from.1 * px + y) * side as i32 + from.0 * px) as usize * 4;
            all[a..a + (tw * px * 4) as usize].iter().copied()
        })
        .collect();
    let mut c = Canvas::from_rgba(tw * px, th * px, &part).expect("whole");
    let w = sim.world.width() as i32;
    let level = |x: i32, y: i32| sim.world.level_at((y * w + x) as usize);
    for y in 0..th - 1 {
        for x in 0..tw - 1 {
            let at = level(from.0 + x, from.1 + y);
            if at != level(from.0 + x + 1, from.1 + y) {
                c.rect_a(x * px + px - 1, y * px, 1, px, O, 0.35);
            }
            if at != level(from.0 + x, from.1 + y + 1) {
                c.rect_a(x * px, y * px + px - 1, px, 1, O, 0.35);
            }
        }
    }
    for b in &sim.buildings {
        let (x, y) = (
            (b.tile as i32 % w - from.0) * px,
            (b.tile as i32 / w - from.1) * px,
        );
        c.rect(x - 3, y - 4, 10, 9, O);
        c.rect(x - 2, y - 3, 8, 7, hex(0xe0473f));
        c.rect(x - 2, y + 1, 8, 3, hex(0xfffaf0));
    }
    let (x, y) = (
        sim.camp.tile as i32 % w - from.0,
        sim.camp.tile as i32 / w - from.1,
    );
    c.disc(x * px + 2, y * px + 2, 6, O);
    c.disc(x * px + 2, y * px + 2, 5, hex(0xffcf6a));
    c
}

/// The corner of the home island on the map of the world.
pub(super) const HOME: Tile = (256, 256);

/// Buy a bridge where it can go nearest to `goal` (on the island), and pay
/// `share` of a hundred of it.
fn buy(sim: &mut SimState, cfg: &SimConfig, style: Style, goal: Tile, share: u32) -> Option<Tile> {
    let i = STYLES.iter().position(|&s| s == style)?;
    let key = [
        "log_bridge",
        "rope_bridge",
        "stone_bridge",
        "brick_bridge",
        "covered_bridge",
    ][i];
    let thing = cfg.catalog.things.iter().find(|t| t.key == key)?.clone();
    let w = sim.world.width() as i32;
    let goal = (goal.0 + HOME.0, goal.1 + HOME.1);
    let mut all: Vec<Tile> = (-30..=30)
        .flat_map(|b| (-30..=30).map(move |a| (goal.0 + a, goal.1 + b)))
        .filter(|&(x, y)| sim.world.river_at((y * w + x) as usize))
        .collect();
    all.sort_by_key(|p| (p.0 - goal.0).pow(2) + (p.1 - goal.1).pow(2));
    for (x, y) in all {
        let Some((at, turn)) = sim.bridge_spot(thing.id, (y * w + x) as u32, 0, cfg) else {
            continue;
        };
        if let Ok(n) = sim.place(thing.id, at, turn, cfg) {
            if share > 0 {
                let paid = sim.pay_towards(n, thing.price * share / 100, cfg);
                assert_eq!(paid.map(|p| p.done), Ok(share == 100));
            }
            let at = (at as i32 % w, at as i32 / w);
            println!(
                "  {key} at {:?}, turn {turn}",
                (at.0 - HOME.0, at.1 - HOME.1)
            );
            return Some(at);
        }
    }
    println!("  nowhere for the {key}");
    None
}

/// 20 x 11 tiles from `from`, as the game draws them, with people on the
/// bridges and stairs.
pub(super) fn near(sim: &SimState, cfg: &SimConfig, from: Tile, light: Light) -> Canvas {
    view(sim, cfg, from, light, true)
}

/// The same, with nobody on the bridges and stairs unless there are `people`.
pub(super) fn view(
    sim: &SimState,
    cfg: &SimConfig,
    from: Tile,
    light: Light,
    people: bool,
) -> Canvas {
    let mut s = scene(sim, cfg, from, 0.0);
    let painter = paint::Painter::with_town(Look::today(sim, cfg), Some(sim.camp.tile));
    let built: Vec<_> = sim.buildings.iter().map(|b| (b.kind, b.tile)).collect();
    let worn = worn_paths(&sim.world, sim.camp.tile, &built, 40_000);
    let (x, y) = (from.0 * TILE, from.1 * TILE);
    painter.stamp_clutter(&mut s.ground, &sim.world, &worn, x, y, true);
    let pieces = decor::pieces(sim, cfg, None, None);
    for p in pieces.iter().filter(|p| p.item.way()) {
        super::gather_sample::lay_way(&mut s, p, Look::today(sim, cfg), from);
        if p.stage < super::decor::DONE || !people {
            continue;
        }
        let (wide, deep) = p.size();
        let nw = p.foot - vec2(wide as f32 * 0.5, deep as f32);
        // One on the deck, and one coming up to it.
        let spots = if p.item.stairs() {
            // Half way, and off to the side of its foot.
            let half = vec2(wide as f32 * 0.5, deep as f32 * 0.5 + 0.1);
            let foot = match p.turn {
                0 => vec2(1.6, 2.4),
                1 => vec2(-0.8, 1.3),
                2 => vec2(1.8, 0.2),
                _ => vec2(2.8, 1.3),
            };
            let out = [0.0, -0.45, 0.0, 0.45][usize::from(p.turn)];
            [half + vec2(out, 0.0), foot]
        } else if p.turn == 0 {
            [vec2(wide as f32 * 0.4, 1.5), vec2(wide as f32 + 1.4, 0.5)]
        } else {
            [vec2(0.5, deep as f32 * 0.5), vec2(1.5, deep as f32 + 1.5)]
        };
        for (k, spot) in spots.into_iter().enumerate() {
            let at = nw + spot;
            let foot = at + decor::on_deck(&pieces, at) + vec2(0.0, FEET);
            let at = (
                (foot.x * TILE as f32) as i32 - x,
                (foot.y * TILE as f32) as i32 - y,
            );
            let up = p.item.stairs() && p.turn % 2 == 0;
            let mut f = walks(at, "cheery", 2 + k as u32, k == 1);
            if up {
                f.view = View::Front;
            }
            s.folk.push(f);
        }
    }
    s.render(light).crop(0, 0, 1280, 704)
}

pub fn all() -> Vec<(String, Canvas)> {
    let (cfg, mut sim) = town();
    at_hour(&mut sim, &cfg, (6, 14), 11 * 60);
    sim.overseer.grant(40_000, &cfg.economy);
    let look = Look::today(&sim, &cfg);
    let mut out = sheet(Season::Summer);
    out.push(("bridge-map".into(), chart(&sim, look, HOME, (200, 210))));
    let wanted = [
        (Stone, (138, 118), 100),
        (Rope, (81, 124), 100),
        (Covered, (122, 172), 100),
        (Brick, (96, 170), 100),
        (Log, (109, 178), 100),
    ];
    let mut at = Vec::new();
    for (style, goal, share) in wanted {
        at.extend(buy(&mut sim, &cfg, style, goal, share));
    }
    // One at a time, while they are built.
    for (style, share) in [(Stone, 0), (Rope, 30), (Brick, 90), (Covered, 70)] {
        let mut s = sim.clone();
        if let Some(b) = buy(&mut s, &cfg, style, (92, 150), share) {
            let c = near(&s, &cfg, (b.0 - 8, b.1 - 5), Light::Day);
            out.push((format!("bridge-site-{share}"), c));
        }
    }
    for (k, b) in at.iter().enumerate() {
        let from = (b.0 - 8, b.1 - 5);
        out.push((
            format!("bridge-near-{k}"),
            near(&sim, &cfg, from, Light::Day),
        ));
        if k == 3 {
            out.push(("bridge-night".into(), near(&sim, &cfg, from, Light::Night)));
        }
    }
    let fire = (sim.camp.tile as i32 % 768, sim.camp.tile as i32 / 768);
    let wide = (fire.0 - 40, fire.1 - 22);
    let far = far_of(wide, |at| near(&sim, &cfg, at, Light::Day));
    out.push(("bridge-far".into(), far));
    let mut deep = sim.clone();
    at_hour(&mut deep, &cfg, (1, 14), 11 * 60);
    for (k, b) in at.iter().enumerate().take(3) {
        let from = (b.0 - 8, b.1 - 5);
        out.push((
            format!("bridge-snow-{k}"),
            near(&deep, &cfg, from, Light::Day),
        ));
    }
    let cards: Vec<Canvas> = super::decor::BRIDGES
        .map(|i| super::decor::card(i, Season::Summer))
        .into();
    let mut c = Canvas::filled(5 * 60, 56, hex(0xfffaf0));
    for (i, a) in cards.iter().enumerate() {
        c.draw(a, i as i32 * 60 + 3, 4);
    }
    out.push(("bridge-cards".into(), c.scaled(3)));
    out
}

/// Lay a bridge from west to east, its deck over the tiles of water from
/// (`x`, `y`) and the row below, on a picture of land from `from`.
fn lay_across(s: &mut Stage, style: Style, n: i32, (x, y): Tile, walkers: &[Folk]) {
    let a = across(style, n);
    let (px, py) = (x * TILE - LAND, y * TILE + 5 - BACK);
    let w = a.under.w;
    for sx in LAND..w - LAND {
        s.ground
            .rect_a(px + sx, py + BACK + DEEP, 1, 11, UNDER, 0.35);
    }
    s.ground.draw(&a.under, px, py);
    s.things.push((py + BACK + DEEP, a.over, (px, py)));
    for f in walkers {
        let mut f = *f;
        f.at.1 -= a.lift[(f.at.0 - px).clamp(0, w - 1) as usize];
        s.folk.push(f);
    }
}

fn lay_along(s: &mut Stage, style: Style, n: i32, (x, y): Tile) {
    let (under, over) = along(style, n);
    let (px, py) = (x * TILE - 3, y * TILE - LAND - 26);
    let base = py + 26 + n * TILE + 2 * LAND;
    for sy in LAND..n * TILE + LAND {
        s.ground.rect_a(px + 32, py + 26 + sy, 6, 1, UNDER, 0.35);
    }
    s.ground.draw(&under, px, py);
    s.things.push((base, over, (px, py)));
}

fn walks(at: (i32, i32), who: &'static str, id: u32, left: bool) -> Folk {
    Folk {
        view: View::Side,
        left,
        leg: 1,
        ..folk(at, who, id)
    }
}

/// All five on two straight rivers.
fn sheet(season: Season) -> Vec<(String, Canvas)> {
    let row = "........www..............";
    let mut s = Stage::new(&[row; 24], season);
    for (i, style) in STYLES.into_iter().enumerate() {
        let y = 2 + i as i32 * 4 + i32::from(i > 3);
        let who = walks(
            (8 * TILE + 20, y * TILE + 21),
            "cheery",
            i as u32 + 1,
            i % 2 == 1,
        );
        lay_across(&mut s, style, 3, (8, y), &[who]);
    }
    let a = s.render(Light::Day);
    let mut rows = vec!["............................"; 4];
    rows.extend(["wwwwwwwwwwwwwwwwwwwwwwwwwwww"; 3]);
    rows.extend(["............................"; 4]);
    let mut s = Stage::new(&rows, season);
    for (i, style) in STYLES.into_iter().enumerate() {
        lay_along(&mut s, style, 3, (2 + i as i32 * 5, 4));
    }
    let b = s.render(Light::Day);
    let mut rows = vec!["............................"; 0];
    rows.extend(["......wwwww......wwww......."; 9]);
    let mut s = Stage::new(&rows, season);
    lay_across(&mut s, Brick, 5, (6, 3), &[]);
    lay_across(&mut s, Covered, 4, (17, 4), &[]);
    vec![
        ("bridge-sheet-across".into(), a),
        ("bridge-sheet-along".into(), b),
        ("bridge-sheet-wide".into(), s.render(Light::Day)),
    ]
}
