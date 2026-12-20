//! The look of the shop plan (S1), drawn without a window: every item on one
//! sheet, and a decorated corner of a town. Written by `--art-shot PATH --scene NAME`.

use std::path::Path;

use terrarium_core::SimConfig;
use terrarium_core::camp::BuildingKind;
use terrarium_core::time::Season;

use super::book::{self, Pose};
use super::buildings;
use super::canvas::{Canvas, Rgb, hex};
use super::decor::{
    self, ALWAYS, DONE, DecorArt, Dress, E, Item, N, PROJECTS, S, SEASONAL, SPECIALS, W,
};
use super::kit::{self, O, TILE, TileMap};
use super::preview::{self, Light};
use crate::font::glyph;
use crate::ui::sprig_cells;

const SEED: u64 = 7;
/// Screen pixels an art pixel (or a font pixel) in the scenes.
const ZOOM: i32 = 4;
const SHADOW: Rgb = hex(0x283e48);
const WARM: Rgb = [255, 190, 100];
const TEXT: Rgb = hex(0xf0f0eb);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    /// Every item, with its name and price.
    Sheet,
    /// A corner of a town with most of them in it.
    Corner,
    /// Town projects: their page in the shop, a site, the finish, and motion.
    Projects,
}

impl Scene {
    pub fn parse(s: &str) -> Option<Scene> {
        Some(match s {
            "decor" => Scene::Sheet,
            "corner" => Scene::Corner,
            "projects" => Scene::Projects,
            _ => return None,
        })
    }
}

/// Names and prices: the shop's from its file, and the projects' as the plan
/// has them.
fn label(item: Item) -> (String, u32) {
    let project = |name: &str, cost| (name.to_string(), cost);
    match item {
        Item::Fountain => project("Fountain", 500),
        Item::Pavilion => project("Pavilion", 1200),
        Item::Windmill => project("Windmill", 2500),
        Item::ClockTower => project("Clock tower", 5000),
        _ => {
            let cfg = SimConfig::embedded().expect("the embedded files are valid");
            let things = cfg.catalog.things.into_iter();
            let mut found = things.filter(|t| Item::of(t.id) == Some(item));
            let t = found.next().expect("everything else is for sale");
            (t.name, t.price)
        }
    }
}

fn text(c: &mut Canvas, x: i32, y: i32, s: &str, col: Rgb) {
    for (i, ch) in s.chars().enumerate() {
        for (row, bits) in glyph(ch).into_iter().enumerate() {
            for k in 0..5 {
                if bits & (0x10 >> k) != 0 {
                    c.put(x + i as i32 * 6 + k, y + row as i32, col);
                }
            }
        }
    }
}

fn width(s: &str) -> i32 {
    s.chars().count() as i32 * 6 - 1
}

/// The sprig and an amount, as the HUD writes prices. Returns its width.
fn price(c: &mut Canvas, x: i32, y: i32, n: u32, col: Rgb) -> i32 {
    for (dx, dy, rgb) in sprig_cells() {
        c.put(x + dx, y + dy, rgb);
    }
    let s = n.to_string();
    text(c, x + 10, y, &s, col);
    10 + width(&s)
}

/// Draw `a` with its foot at (x, y).
fn stand(c: &mut Canvas, a: &DecorArt, x: i32, y: i32) {
    c.draw(&a.canvas, x - a.foot.0, y - a.foot.1);
}

fn dressed(season: Season, turn: u8, joins: u8) -> Dress {
    Dress {
        turn,
        joins,
        ..Dress::new(season)
    }
}

fn centered(c: &mut Canvas, mid: i32, y: i32, s: &str, col: Rgb) {
    text(c, mid - width(s) / 2, y, s, col);
}

/// Every item with its name and price, and each project's four stages.
fn sheet(season: Season) -> Canvas {
    const CELL: (i32, i32) = (68, 82);
    const TALL: i32 = 106;
    let shop: Vec<Item> = ALWAYS.into_iter().chain(SPECIALS).chain(SEASONAL).collect();
    let rows = (shop.len() as i32 + 7) / 8;
    let ground = kit::palette(season).grass[1];
    let mut c = Canvas::filled(CELL.0 * 8, CELL.1 * rows + TALL * 2, ground);
    let ink = if season == Season::Winter { O } else { TEXT };
    for (i, &item) in shop.iter().enumerate() {
        let (x, y) = (i as i32 % 8 * CELL.0, i as i32 / 8 * CELL.1);
        let mid = x + CELL.0 / 2;
        decor::show(&mut c, item, season, mid, y + 53);
        let (name, cost) = label(item);
        let lines: Vec<&str> = if name.len() > 11 {
            name.split(' ').collect()
        } else {
            vec![&name]
        };
        for (k, line) in lines.iter().enumerate() {
            centered(&mut c, mid, y + 56 + k as i32 * 8, line, ink);
        }
        let wide = 10 + width(&cost.to_string());
        let py = y + 57 + lines.len() as i32 * 8;
        price(&mut c, mid - wide / 2, py, cost, ink);
    }
    for (i, item) in PROJECTS.into_iter().enumerate() {
        let (x0, y) = (
            i as i32 % 2 * CELL.0 * 4,
            CELL.1 * rows + i as i32 / 2 * TALL,
        );
        for stage in 0..=DONE {
            let d = Dress {
                stage,
                ..Dress::new(season)
            };
            let mid = x0 + CELL.0 * i32::from(stage) + CELL.0 / 2;
            stand(&mut c, &decor::bake(item, d), mid, y + 86);
        }
        let (name, cost) = label(item);
        text(&mut c, x0 + 12, y + 92, &name, ink);
        price(&mut c, x0 + 12 + width(&name) + 10, y + 92, cost, ink);
    }
    c
}

#[rustfmt::skip]
const MAP: [&str; 14] = [
    "......,,,...............",
    ".......,................",
    "........................",
    "........................",
    "..................,,....",
    ".................,,,,...",
    "........................",
    "........................",
    ",,......................",
    ",,,.....................",
    "........................",
    "..............,,........",
    ".............,,,........",
    "........................",
];
const FLAT: [&str; 14] = ["000000000000000000000000"; 14];
const HIGH: i32 = 14 * TILE;

/// Something placed: its item, its top left tile, and its turn.
type Put = (Item, i32, i32, u8);

fn layout(season: Season) -> Vec<Put> {
    use Item::*;
    let mut v: Vec<Put> = Vec::new();
    let mut run = |item: Item, x0: i32, y0: i32, x1: i32, y1: i32| {
        for y in y0..=y1 {
            for x in x0..=x1 {
                v.push((item, x, y, 0));
            }
        }
    };
    // A stone square around the fountain, with paths leading off it.
    run(StonePath, 10, 4, 13, 4);
    run(StonePath, 10, 5, 10, 6);
    run(StonePath, 13, 5, 13, 6);
    run(StonePath, 10, 7, 13, 7);
    run(GravelPath, 0, 7, 9, 7);
    run(BrickPath, 14, 7, 23, 7);
    run(DirtPath, 12, 8, 12, 13);
    run(SteppingStones, 20, 8, 20, 9);
    // The front garden of the house on the left, and a hedge at the top.
    run(PicketFence, 1, 6, 3, 6);
    run(PicketFence, 5, 6, 7, 6);
    run(PicketFence, 7, 3, 7, 5);
    run(Hedge, 10, 1, 14, 1);
    run(Hedge, 14, 2, 14, 3);
    run(RailFence, 1, 10, 6, 10);
    run(RailFence, 6, 11, 6, 12);
    v.extend([
        (Fountain, 11, 5, 0),
        (FlowerBed, 1, 5, 0),
        (FlowerBed, 2, 5, 1),
        (FlowerBed, 5, 5, 2),
        (FlowerBed, 6, 5, 3),
        (FlowerBed, 11, 3, 1),
        (FlowerBed, 12, 3, 0),
        (Bench, 8, 5, 1),
        (Bench, 14, 5, 0),
        (Bench, 13, 9, 0),
        (Lamp, 9, 3, 0),
        (Lamp, 14, 8, 0),
        (Lamp, 9, 8, 0),
        (Lamp, 21, 6, 0),
        (Signpost, 11, 9, 0),
        (Birdbath, 6, 4, 0),
        (Oak, 0, 2, 0),
        (Birch, 22, 2, 0),
        (Pine, 16, 2, 0),
        (Pine, 17, 3, 0),
        (FruitTree, 2, 12, 0),
        (FruitTree, 4, 12, 0),
        (BlossomTree, 16, 11, 0),
        (BlossomTree, 8, 11, 0),
        (Swing, 9, 11, 0),
        (PicnicTable, 19, 10, 0),
    ]);
    match season {
        Season::Autumn => v.extend([(PumpkinStack, 4, 5, 0), (PumpkinStack, 22, 8, 0)]),
        Season::Winter => v.push((CandleArch, 17, 8, 0)),
        _ => v.push((PaperLanterns, 17, 9, 0)),
    }
    v
}

/// The middle of a footprint's south edge, in art pixels.
fn foot(item: Item, x: i32, y: i32, turn: u8) -> (i32, i32) {
    let (w, h) = item.size(turn);
    (x * TILE + w * TILE / 2, (y + h) * TILE - 1)
}

fn joins(all: &[Put], &(item, x, y, _): &Put) -> u8 {
    if !item.joins() {
        return 0;
    }
    [(N, 0, -1), (E, 1, 0), (S, 0, 1), (W, -1, 0)]
        .into_iter()
        .filter(|&(_, dx, dy)| {
            let at = (x + dx, y + dy);
            // Paths run on past the edge of the picture.
            let off = !(0..24).contains(&at.0) || !(0..14).contains(&at.1);
            let met = |p: &Put| (p.1, p.2) == at && item.meets(p.0);
            (off && item.flat()) || all.iter().any(met)
        })
        .fold(0, |bits, (bit, ..)| bits | bit)
}

/// The corner at `ZOOM`, so villagers can be their own size.
fn corner(season: Season, light: Light) -> Canvas {
    let map = TileMap::parse(&MAP, &FLAT).expect("the map below is checked by a test");
    let mut ground = kit::bake_ground(&map, season, SEED);
    let puts = layout(season);
    // (depth, picture, where its foot goes)
    let mut things: Vec<(i32, DecorArt, (i32, i32))> = Vec::new();
    for p in &puts {
        let a = decor::bake(p.0, dressed(season, p.3, joins(&puts, p)));
        let at = foot(p.0, p.1, p.2, p.3);
        if p.0.flat() {
            stand(&mut ground, &a, at.0, at.1);
        } else {
            things.push((at.1, a, at));
        }
    }
    for (x, y) in [(3, 3), (19, 5)] {
        let b = buildings::bake(BuildingKind::Hut, season, true);
        let at = ((x + 1) * TILE, (y + 2) * TILE - 1);
        let a = DecorArt {
            canvas: b.canvas,
            foot: b.foot,
            lights: vec![(8, 32, 18), (25, 32, 18)],
        };
        things.push((at.1, a, at));
    }
    for (_, a, (x, y)) in &things {
        let half = (a.canvas.w / 2 - 2).min(14);
        ground.oval_a(x + 2, y - 3, half, 3, SHADOW, 0.2);
    }
    let mut c = ground.scaled(ZOOM);
    let looks = book::embedded();
    let folk = [
        (201, 196, 0, 1),
        (262, 140, 1, 0),
        (96, 126, 2, 2),
        (358, 127, 3, 0),
    ];
    things.sort_by_key(|t| t.0);
    let mut waiting: Vec<_> = folk.into_iter().collect();
    waiting.sort_by_key(|f| f.1);
    let mut folk = waiting.into_iter().peekable();
    let mut walk = |c: &mut Canvas, until: i32| {
        while let Some((x, y, who, leg)) = folk.next_if(|f| f.1 <= until) {
            let mut v = Canvas::new(book::WIDTH, book::HEIGHT);
            let pose = Pose {
                leg,
                ..Pose::default()
            };
            looks[who % looks.len()].draw(&mut v, 0, 0, pose);
            c.oval_a(x * ZOOM, y * ZOOM, 24, 6, SHADOW, 0.3);
            let v = v.scaled(ZOOM + 1);
            c.draw(&v, x * ZOOM - v.w / 2, y * ZOOM - v.h);
        }
    };
    for (depth, a, (x, y)) in &things {
        walk(&mut c, *depth);
        let big = a.canvas.scaled(ZOOM);
        c.draw(&big, (x - a.foot.0) * ZOOM, (y - a.foot.1) * ZOOM);
    }
    walk(&mut c, HIGH);
    match light {
        Light::Day => {}
        Light::Gold => {
            c.multiply(hex(0xffe2c4));
            c.add([80, 30, 20], 0.10);
        }
        Light::Night => {
            c.multiply(hex(0x5f70b4));
            c.add([24, 30, 62], 0.12);
            for (_, a, (x, y)) in &things {
                for &(lx, ly, r) in &a.lights {
                    let (px, py) = (x - a.foot.0 + lx, y - a.foot.1 + ly);
                    let (px, py) = (px * ZOOM, py * ZOOM);
                    // Lights close together share their strength.
                    let k = (a.lights.len() as f32).sqrt();
                    c.glow(px, py, r * ZOOM, WARM, 0.34 / k);
                    c.glow(px, py, 9 * ZOOM, WARM, 0.5 / k);
                }
            }
        }
    }
    c
}

pub fn render(scene: Scene, season: Season, light: Light) -> Canvas {
    match scene {
        Scene::Sheet => sheet(season).scaled(3),
        Scene::Corner => corner(season, light),
        Scene::Projects => Canvas::new(1, 1),
    }
}

pub fn shot(path: &Path, scene: Scene, season: Season, light: Light) -> Result<(), String> {
    preview::save_png(path, &render(scene, season, light))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The corner obeys the plan's own rules: nothing stands on anything.
    #[test]
    fn nothing_in_the_corner_overlaps() {
        for season in kit::SEASONS {
            let mut taken = std::collections::HashMap::new();
            for (x, y) in [(3, 3), (19, 5)] {
                for k in 0..4 {
                    taken.insert((x + k % 2, y + k / 2), Item::Oak);
                }
            }
            for (item, x, y, turn) in layout(season) {
                let (w, h) = item.size(turn);
                for k in 0..w * h {
                    let t = (x + k % w, y + k / w);
                    assert!((0..24).contains(&t.0) && (0..14).contains(&t.1), "{item:?}");
                    let was = taken.insert(t, item);
                    assert_eq!(was, None, "{item:?} at {t:?} in {season:?}");
                }
            }
        }
    }

    #[test]
    fn every_scene_draws_and_night_is_darker_but_lit() {
        for name in ["decor", "corner", "projects"] {
            let scene = Scene::parse(name).unwrap();
            let c = render(scene, Season::Winter, Light::Day);
            assert!(c.w > 1000 && c.h > 600, "{name}");
        }
        assert_eq!(Scene::parse("cottage"), None);
        let day = corner(Season::Summer, Light::Day);
        let night = corner(Season::Summer, Light::Night);
        let at = |c: &Canvas, x: i32, y: i32| super::super::canvas::luma(c.rgb(x, y));
        assert!(at(&night, 1500, 860) < at(&day, 1500, 860) * 0.8);
        // Just beside the lamp by the square.
        let (lx, ly) = (9 * TILE * ZOOM - 20, 2 * TILE * ZOOM);
        assert!(at(&night, lx, ly) > at(&night, 1500, 860) * 1.3);
    }
}
