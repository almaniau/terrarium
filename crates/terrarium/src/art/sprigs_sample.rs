//! The look of the Sprigs rework (S0), drawn without a window for approval
//! before any of it goes into the game: homes, gatherings, needs, and the
//! panels that Sprigs are spent on.

use std::path::Path;

use macroquad::prelude::{Rect, Vec2, vec2};
use terrarium_core::camp::BuildingKind;
use terrarium_core::finds::{FindKind, Loot};
use terrarium_core::homes::Upgrade;
use terrarium_core::people::{Gift, Job};
use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState};

use super::acts::{Emote, Prop};
use super::book::{self, Pose, Seat, View, WIDTH};
use super::buildings;
use super::canvas::{Canvas, Rgb, hex};
use super::decor::{self, Dress, Item};
use super::gather::{self, Burst, Wares};
use super::homes::{self, DOORS, Home, HomeArt, ROOFS, Warmth};
use super::kit::{self, O, TILE, TileMap};
use super::preview::{self, Light};
use super::props;
use super::ui_kit::{self as ui, Icon, Press, Skin};
use super::visitor::{self, Guest};
use crate::cards::{self, Card, Cards, On};
use crate::friend::{self, Friend, sized};
use crate::hud::AT;
use crate::render::finds::{self, Look};
use crate::render::structures::FENCE;
use crate::shelf::{self, Shelf, Spot};
use crate::shop::{self, Tab};
use crate::tend::{self, Button, Tend, Yard, home_look, pot};
use crate::ui::{Layout, Mouse, Parts};

const SEED: u64 = 11;
/// Screen pixels an art pixel, and an interface pixel.
pub(super) const ZOOM: i32 = 4;
pub(super) const SCALE: i32 = 2;
const SHADOW: Rgb = hex(0x283e48);
const WARM: Rgb = [255, 190, 100];

/// Somebody in a scene: where their feet are, who, and how they stand.
#[derive(Clone, Copy)]
pub(super) struct Folk {
    pub at: (i32, i32),
    pub who: (&'static str, u32),
    pub view: View,
    /// Seen from the side, facing left.
    pub left: bool,
    pub leg: usize,
    pub seat: Option<Seat>,
    pub emote: Option<Emote>,
    pub child: bool,
    /// What they carry home, and the tool in hand and which of its frames.
    pub held: Option<Loot>,
    pub tool: Option<(Prop, usize)>,
    /// Somebody from elsewhere, and what they have with them.
    pub guest: Option<Guest>,
}

pub(super) fn folk(at: (i32, i32), who: &'static str, id: u32) -> Folk {
    Folk {
        at,
        who: (who, id),
        view: View::Front,
        left: false,
        leg: 0,
        seat: None,
        emote: None,
        child: false,
        held: None,
        tool: None,
        guest: None,
    }
}

/// A piece of town: the ground, what stands on it, and who is about.
pub(super) struct Stage {
    pub ground: Canvas,
    /// Depth, picture, and its top left.
    pub things: Vec<(i32, Canvas, (i32, i32))>,
    pub lights: Vec<(i32, i32, i32)>,
    pub folk: Vec<Folk>,
    /// How strong the colors of people are, 1 as they are.
    pub vivid: f32,
    season: Season,
}

impl Stage {
    pub fn new(rows: &[&str], season: Season) -> Stage {
        let flat = "0".repeat(rows[0].len());
        let levels = vec![flat.as_str(); rows.len()];
        let map = TileMap::parse(rows, &levels).expect("the maps below are checked by a test");
        Stage {
            ground: kit::bake_ground(&map, season, SEED),
            things: Vec::new(),
            lights: Vec::new(),
            folk: Vec::new(),
            vivid: 1.0,
            season,
        }
    }

    /// Something flat on the ground, by its top left.
    pub fn lay(&mut self, a: &Canvas, x: i32, y: i32) {
        self.ground.draw(a, x, y);
    }

    /// Something standing with its `foot` at (x, y).
    pub fn stand(&mut self, a: Canvas, foot: (i32, i32), (x, y): (i32, i32)) {
        let half = (a.w / 2 - 2).min(26);
        self.ground.oval_a(x + 2, y - 2, half, 3, SHADOW, 0.22);
        self.things.push((y, a, (x - foot.0, y - foot.1)));
    }

    fn mid(&mut self, a: Canvas, at: (i32, i32)) {
        let foot = (a.w / 2, a.h - 1);
        self.stand(a, foot, at);
    }

    pub fn home(&mut self, h: Home, at: (i32, i32)) {
        self.house(h, homes::bake(h, self.season), at);
    }

    /// A home as the game draws it.
    pub fn dwelling(&mut self, h: Home, at: (i32, i32)) {
        self.house(h, homes::look(h, self.season), at);
    }

    /// The home of who was clicked, as the game draws it.
    fn lit(&mut self, h: Home, at: (i32, i32)) {
        let a = homes::look(h, self.season);
        let (x, y) = (at.0 - a.foot.0, at.1 - a.foot.1);
        let corner = (x - homes::RIM, y - homes::RIM);
        self.things.push((at.1, homes::rim(&a.canvas), corner));
        self.house(h, a, at);
    }

    fn house(&mut self, h: Home, a: HomeArt, at: (i32, i32)) {
        for (x, y, r) in a.lights {
            let bright = if h.warmth == Warmth::Hearth { r + 6 } else { r };
            if h.warmth != Warmth::Cold {
                let (x, y) = (at.0 - a.foot.0 + x, at.1 - a.foot.1 + y);
                self.lights.push((x, y, bright));
            }
        }
        self.stand(a.canvas, a.foot, at);
    }

    pub fn built(&mut self, kind: BuildingKind, at: (i32, i32)) {
        let a = buildings::bake(kind, self.season, true);
        self.stand(a.canvas, a.foot, at);
    }

    pub fn decor(&mut self, item: Item, turn: u8, at: (i32, i32)) {
        let d = Dress {
            turn,
            ..Dress::new(self.season)
        };
        let a = decor::bake(item, d);
        for (x, y, r) in &a.lights {
            self.lights
                .push((at.0 - a.foot.0 + x, at.1 - a.foot.1 + y, *r));
        }
        self.stand(a.canvas, a.foot, at);
    }

    pub fn render(mut self, light: Light) -> Canvas {
        let mut c = self.ground.scaled(ZOOM);
        self.things.sort_by_key(|t| t.0);
        self.folk.sort_by_key(|f| f.at.1);
        let mut waiting = self.folk.iter().peekable();
        for (depth, a, (x, y)) in &self.things {
            while let Some(f) = waiting.next_if(|f| f.at.1 <= *depth) {
                person(&mut c, f, self.vivid);
            }
            c.draw(&a.scaled(ZOOM), x * ZOOM, y * ZOOM);
        }
        waiting.for_each(|f| person(&mut c, f, self.vivid));
        match light {
            Light::Day => {}
            Light::Gold => {
                c.multiply(hex(0xffe2c4));
                c.add([80, 30, 20], 0.10);
            }
            Light::Night => {
                c.multiply(hex(0x5f70b4));
                c.add([24, 30, 62], 0.12);
                for &(x, y, r) in &self.lights {
                    c.glow(x * ZOOM, y * ZOOM, r * ZOOM, WARM, 0.30);
                    c.glow(x * ZOOM, y * ZOOM, r * ZOOM / 2, WARM, 0.35);
                }
            }
        }
        c
    }
}

fn person(c: &mut Canvas, f: &Folk, vivid: f32) {
    let book = book::embedded_book();
    let look = book.dressed(book.variant(f.who.0, f.who.1));
    let mut v = Canvas::new(WIDTH, book::HEIGHT);
    let pose = Pose {
        leg: f.leg,
        seat: f.seat,
        view: f.view,
        ..Pose::default()
    };
    look.draw(&mut v, 0, 0, pose);
    if let Some(g) = f.guest {
        v = visitor::visitor(g, f.who, f.view, f.leg);
    }
    if f.left {
        let mut flipped = Canvas::new(v.w, v.h);
        for x in 0..v.w {
            flipped.draw_region(&v, x, 0, 1, v.h, v.w - 1 - x, 0);
        }
        v = flipped;
    }
    let (x, y) = (f.at.0 * ZOOM, f.at.1 * ZOOM);
    if !f.seat.is_some_and(|s| s.up_on_it(f.view)) {
        c.oval_a(x, y, 24, 6, SHADOW, 0.3);
    }
    let big = if f.child { ZOOM } else { ZOOM + 1 };
    for y in 0..v.h {
        for x in 0..v.w {
            if v.get(x, y).is_some_and(|p| p[3] == 255) {
                v.put(x, y, super::light::vivid(v.rgb(x, y), vivid));
            }
        }
    }
    let v = v.scaled(big);
    // Somebody sitting is on the ground or a log, not on their feet.
    let down = f.seat.map_or(0, |s| s.down(f.view)) * (ZOOM + 1);
    let (left, top) = (x - v.w / 2, y - v.h + down);
    c.draw(&v, left, top);
    // Thoughts and tools hang on somebody as big as a villager.
    let (left, top) = match f.guest {
        Some(_) => (x - WIDTH * big / 2, y - book::HEIGHT * big),
        None => (left, top),
    };
    if let Some((tool, i)) = f.tool {
        let art = props::embedded();
        let p = &art.frames(tool)[i];
        let mut b = Canvas::new(p.grid.w(), p.grid.h());
        p.grid.draw(&mut b, 0, 0, &|ch| art.color(ch));
        c.draw(&b.scaled(big), left + p.at.0 * big, top + p.at.1 * big);
    }
    if let Some(what) = f.held {
        let a = finds::art(what.into());
        let (x, y) = finds::held_at(f.view, false);
        let (x, y) = (x - a.w / 2, y - a.h / 2);
        c.draw(&a.scaled(big), left + x * big, top + y * big);
    }
    if let Some(e) = f.emote {
        let art = props::embedded();
        let mut b = Canvas::new(16, 16);
        art.emote(e).draw(&mut b, 0, 0, &|ch| art.color(ch));
        let z = ZOOM + 1;
        let at = (left + props::EMOTE_AT.0 * z, top + props::EMOTE_AT.1 * z);
        c.draw(&b.scaled(z), at.0, at.1);
    }
}

/// Interface art over a scene, its top left at screen pixel (x, y).
pub(super) fn over(
    c: &mut Canvas,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    paint: impl FnOnce(&mut Canvas),
) {
    let mut p = Canvas::new(w, h);
    paint(&mut p);
    c.draw(&p.scaled(SCALE), x, y);
}

/// Every home and what can be done to it.
fn home_sheet(season: Season) -> Canvas {
    let mut s = Stage::new(&["........................"; 14], season);
    let plain = Home::default();
    let big = Home { big: true, ..plain };
    let hearth = Home {
        warmth: Warmth::Hearth,
        ..plain
    };
    let row = 62;
    s.home(plain, (42, row));
    s.home(big, (128, row));
    s.home(hearth, (228, row));
    s.home(plain, (308, row));
    s.mid(homes::garden(season), (350, row + 9));
    for i in 0..5 {
        let h = Home {
            roof: i,
            door: i,
            big: i == 2,
            ..plain
        };
        s.home(h, (36 + i as i32 * 78, 172));
    }
    s.render(Light::Day)
}

const LAWN: [&str; 12] = [
    "....................",
    "..,,................",
    "..,,,...........,,..",
    ".................,..",
    "....................",
    "....................",
    "....................",
    ".,..................",
    ".,,.............,,..",
    "................,,,.",
    "....................",
    "....................",
];

fn picnic() -> Canvas {
    let mut s = Stage::new(&LAWN, Season::Summer);
    s.decor(Item::Oak, 0, (52, 70));
    s.decor(Item::Birch, 0, (286, 60));
    s.decor(Item::FlowerBed, 1, (250, 60));
    s.decor(Item::FlowerBed, 0, (232, 60));
    s.home(
        Home {
            roof: 1,
            ..Home::default()
        },
        (170, 56),
    );
    s.lay(&gather::blanket(), 96, 92);
    s.lay(&gather::blanket(), 180, 102);
    let sit = |at, who, id, view, emote| Folk {
        seat: Some(Seat::Ground),
        view,
        emote,
        ..folk(at, who, id)
    };
    s.folk = vec![
        sit((100, 110), "cheery", 1, View::Front, Some(Emote::Heart)),
        sit((150, 108), "gentle", 3, View::Front, None),
        sit((114, 128), "bookish", 5, View::Back, None),
        sit((138, 129), "gruff", 2, View::Back, None),
        sit((186, 120), "dreamy", 4, View::Front, Some(Emote::Note)),
        sit((233, 120), "sporty", 6, View::Front, None),
        sit((210, 140), "cheery", 8, View::Back, None),
        folk((60, 116), "gentle", 9),
    ];
    s.render(Light::Day)
}

/// A summer's day: three on their way home with what they found, and what
/// nobody has found yet.
fn finding() -> Canvas {
    let mut s = Stage::new(&LAWN, Season::Summer);
    s.decor(Item::Oak, 0, (40, 62));
    s.decor(Item::Birch, 0, (96, 48));
    s.decor(Item::FlowerBed, 0, (206, 60));
    s.dwelling(
        Home {
            roof: 1,
            ..Home::default()
        },
        (268, 66),
    );
    s.stand(buildings::bake_campfire(1), (8, 14), (262, 116));
    for (kind, at) in [
        (FindKind::Clover, (70, 154)),
        (FindKind::Pinecone, (28, 84)),
        (FindKind::Button, (150, 72)),
    ] {
        s.lay(&finds::art(Look::Find(kind)), at.0, at.1);
    }
    let home = |at, who, id, what| Folk {
        view: View::Side,
        leg: 1,
        held: Some(Loot::Find(what)),
        ..folk(at, who, id)
    };
    s.folk = vec![
        home((112, 108), "cheery", 1, FindKind::Shell),
        Folk {
            child: true,
            ..home((172, 130), "sporty", 6, FindKind::Feather)
        },
        Folk {
            view: View::Front,
            leg: 0,
            ..home((226, 120), "gentle", 3, FindKind::Geode)
        },
        folk((292, 122), "bookish", 5),
    ];
    s.render(Light::Day)
}

/// An autumn day at the edge of the woods: one digs, a child looks on, and
/// one is on the way home with the chest from somewhere else.
fn treasure() -> Canvas {
    let mut s = Stage::new(&LAWN, Season::Autumn);
    for (item, at) in [
        (Item::Pine, (30, 58)),
        (Item::Oak, (70, 74)),
        (Item::Pine, (112, 50)),
        (Item::Birch, (150, 62)),
        (Item::Pine, (24, 128)),
    ] {
        s.decor(item, 0, at);
    }
    s.dwelling(
        Home {
            roof: 4,
            door: 3,
            ..Home::default()
        },
        (270, 70),
    );
    s.lay(&finds::art(Look::Mound(3)), 94, 112);
    s.folk = vec![
        Folk {
            view: View::Side,
            tool: Some((Prop::Pick, 1)),
            ..folk((84, 118), "gruff", 2)
        },
        Folk {
            child: true,
            emote: Some(Emote::Heart),
            ..folk((128, 126), "cheery", 9)
        },
        Folk {
            view: View::Side,
            leg: 1,
            held: Some(Loot::Treasure),
            ..folk((206, 124), "gentle", 4)
        },
    ];
    s.render(Light::Gold)
}

fn campfire() -> Canvas {
    let mut s = Stage::new(&LAWN, Season::Autumn);
    s.home(
        Home {
            roof: 2,
            ..Home::default()
        },
        (52, 60),
    );
    s.home(
        Home {
            roof: 4,
            door: 3,
            big: true,
            ..Home::default()
        },
        (270, 64),
    );
    s.decor(Item::Pine, 0, (110, 50));
    s.decor(Item::PaperLanterns, 0, (214, 58));
    s.decor(Item::Lamp, 0, (18, 90));
    s.lights.push((160, 100, 74));
    let fire = gather::tall_fire(1);
    s.stand(fire, (16, 38), (160, 116));
    for (x, y, w) in [
        (97, 112, 50),
        (225, 112, 50),
        (122, 146, 34),
        (198, 146, 34),
    ] {
        s.mid(gather::log_seat(w), (x, y));
    }
    let sit = |at, who, id, view, emote| Folk {
        seat: Some(Seat::Edge),
        view,
        emote,
        ..folk(at, who, id)
    };
    s.folk = vec![
        sit((89, 113), "bookish", 5, View::Front, None),
        sit((105, 113), "dreamy", 4, View::Front, Some(Emote::Note)),
        sit((217, 113), "gentle", 3, View::Front, Some(Emote::Heart)),
        sit((233, 113), "gruff", 2, View::Front, None),
        sit((122, 147), "cheery", 1, View::Back, None),
        sit((198, 147), "sporty", 6, View::Back, None),
        folk((134, 88), "cheery", 8),
        folk((188, 90), "gentle", 9),
        Folk {
            view: View::Side,
            leg: 1,
            ..folk((44, 132), "sporty", 12)
        },
    ];
    s.render(Light::Night)
}

fn market() -> Canvas {
    let mut rows = LAWN;
    rows[7] = ".==================.";
    rows[8] = ".==================.";
    let mut s = Stage::new(&rows, Season::Spring);
    s.home(
        Home {
            roof: 3,
            door: 4,
            ..Home::default()
        },
        (34, 60),
    );
    s.decor(Item::BlossomTree, 0, (296, 62));
    for x in [112, 214] {
        let flags = gather::bunting(104);
        s.things.push((58, flags, (x - 52, 25)));
    }
    for (x, w) in [
        (88, Wares::Fruit),
        (162, Wares::Flowers),
        (236, Wares::Crafts),
    ] {
        s.mid(gather::stall(w), (x, 106));
    }
    let walk = |at, who, id, leg| Folk {
        view: View::Side,
        leg,
        ..folk(at, who, id)
    };
    let shop = |at, who, id, emote| Folk {
        view: View::Back,
        emote,
        ..folk(at, who, id)
    };
    s.folk = vec![
        folk((88, 95), "cheery", 1),
        folk((162, 95), "gentle", 3),
        folk((236, 95), "gruff", 2),
        shop((78, 124), "bookish", 5, None),
        shop((172, 124), "dreamy", 4, None),
        shop((228, 125), "sporty", 6, None),
        shop((246, 127), "cheery", 8, None),
        walk((36, 136), "gentle", 9, 1),
        walk((126, 142), "sporty", 12, 2),
        walk((290, 136), "bookish", 14, 1),
    ];
    s.render(Light::Day)
}

fn sit(at: (i32, i32), who: &'static str, id: u32, view: View, emote: Option<Emote>) -> Folk {
    Folk {
        seat: Some(Seat::Behind),
        view,
        emote,
        ..folk(at, who, id)
    }
}

/// The whole town at one table, at golden hour.
fn feast() -> Canvas {
    let mut s = Stage::new(&LAWN, Season::Autumn);
    let big = Home {
        big: true,
        roof: 1,
        ..Home::default()
    };
    s.home(big, (58, 60));
    s.home(home(4, 1), (276, 58));
    s.decor(Item::PumpkinStack, 0, (112, 66));
    s.decor(Item::Lamp, 0, (16, 92));
    s.decor(Item::Lamp, 0, (252, 92));
    let flags = gather::bunting(132);
    s.things.push((62, flags, (102, 28)));
    s.mid(gather::feast_table(9), (162, 126));
    let who = ["cheery", "gentle", "sporty", "dreamy", "bookish", "gruff"];
    let feel = |i: usize| match i {
        1 => Some(Emote::Heart),
        4 => Some(Emote::Note),
        _ => None,
    };
    for i in 0..6 {
        let x = 98 + i as i32 * 26;
        s.folk
            .push(sit((x, 98), who[i], i as u32 + 1, View::Front, feel(i)));
        let other = who[(i + 3) % 6];
        s.folk
            .push(sit((x, 134), other, i as u32 + 21, View::Back, None));
    }
    s.folk.push(Folk {
        view: View::Side,
        leg: 1,
        ..folk((62, 122), "cheery", 31)
    });
    s.render(Light::Gold)
}

/// A traveling troupe, and everybody on the grass before it.
fn puppet_show() -> Canvas {
    let mut s = Stage::new(&LAWN, Season::Summer);
    s.home(home(2, 2), (42, 58));
    s.home(home(0, 0), (284, 60));
    s.decor(Item::PaperLanterns, 0, (96, 74));
    s.decor(Item::PaperLanterns, 0, (224, 74));
    s.lights.push((160, 60, 60));
    s.mid(gather::puppet_booth(), (160, 92));
    let who = ["dreamy", "sporty", "cheery", "bookish", "gentle", "gruff"];
    for (i, (x, y)) in [
        (106, 122),
        (133, 118),
        (160, 122),
        (187, 118),
        (214, 122),
        (120, 146),
        (147, 142),
        (174, 146),
        (201, 142),
    ]
    .into_iter()
    .enumerate()
    {
        let feel = match i {
            1 => Some(Emote::Star),
            4 => Some(Emote::Heart),
            _ => None,
        };
        s.folk
            .push(sit((x, y), who[i % 6], i as u32 + 1, View::Back, feel));
    }
    s.folk.push(folk((244, 118), "cheery", 33));
    s.folk.push(folk((72, 120), "gentle", 9));
    s.render(Light::Night)
}

/// Fireworks over the roofs, with everybody out to see them.
fn fireworks() -> Canvas {
    let mut s = Stage::new(&LAWN, Season::Summer);
    s.home(home(1, 0), (44, 100));
    let big = Home {
        big: true,
        roof: 3,
        ..Home::default()
    };
    s.home(big, (264, 104));
    s.decor(Item::Pine, 0, (100, 96));
    let who = ["cheery", "gentle", "sporty", "dreamy", "bookish", "gruff"];
    for i in 0..8 {
        let at = (92 + i * 19, 138 + i % 3 * 6);
        let emote = match i {
            2 => Some(Emote::Star),
            6 => Some(Emote::Heart),
            _ => None,
        };
        s.folk.push(Folk {
            view: View::Back,
            emote,
            ..folk(at, who[i as usize % 6], i as u32 + 1)
        });
    }
    let mut c = s.render(Light::Night);
    c.rect_a(0, 0, c.w, c.h, hex(0x0e1230), 0.35);
    let gold = [hex(0xffd866), hex(0xffa040)];
    let rose = [hex(0xff7a9a), hex(0xffd0dc)];
    let mint = [hex(0x7ff0d0), hex(0xd8fff0)];
    let violet = [hex(0xb89aff), hex(0x7fb8ff)];
    for (b, r, col, age, (x, y)) in [
        (Burst::Willow, 50, gold, 0.36, (88, 46)),
        (Burst::Bloom, 44, rose, 0.3, (182, 48)),
        (Burst::Ring, 26, mint, 0.3, (258, 32)),
        (Burst::Bloom, 24, violet, 0.24, (134, 84)),
    ] {
        // Its color falls on the roofs and the ground below.
        c.glow(x * ZOOM, y * ZOOM, r * 7, col[0], 0.16);
        let a = gather::firework(b, r, col, age).scaled(ZOOM);
        c.draw(&a, x * ZOOM - a.w / 2, y * ZOOM - a.h / 2);
    }
    // One on its way up.
    for k in 0..16 {
        let a = 1.0 - k as f32 / 16.0;
        c.rect_a(218 * ZOOM, (84 + k) * ZOOM, ZOOM, ZOOM, gold[0], a);
    }
    c
}

/// One need, and below it how the town looks once it is met.
fn need(c: &mut Canvas, col: i32, shows: [Stage; 2]) {
    for (i, s) in shows.into_iter().enumerate() {
        let pic = s.render(Light::Day);
        let (x, y) = (16 + col * (pic.w + 16), 16 + i as i32 * (pic.h + 16));
        c.rect(x - 4, y - 4, pic.w + 8, pic.h + 8, O);
        c.draw(&pic, x, y);
    }
}

fn needs() -> Canvas {
    const PLOT: [&str; 6] = ["......."; 6];
    let (w, h) = (7 * TILE * ZOOM, 6 * TILE * ZOOM);
    let mut c = Canvas::filled(16 + 5 * (w + 16), 16 + 2 * (h + 16), hex(0x6f8f80));
    let house = |h: Home, season| {
        let mut s = Stage::new(&PLOT, season);
        s.home(h, (56, 72));
        s
    };
    let warm = |warmth| Home {
        warmth,
        ..Home::default()
    };
    let cold = house(warm(Warmth::Cold), Season::Winter);
    need(
        &mut c,
        0,
        [cold, house(warm(Warmth::Hearth), Season::Winter)],
    );
    let field = |dry: bool| {
        let mut s = Stage::new(&PLOT, Season::Summer);
        for y in 3..5 {
            for x in 1..6 {
                s.lay(&gather::crops(dry), x * TILE, y * TILE);
            }
        }
        if !dry {
            s.built(BuildingKind::Well, (56, 44));
        }
        s
    };
    need(&mut c, 1, [field(true), field(false)]);
    let leak = Home {
        leaks: true,
        ..Home::default()
    };
    let leaky = house(leak, Season::Autumn);
    need(&mut c, 2, [leaky, house(Home::default(), Season::Autumn)]);
    // Too few beds: somebody sleeps outside, by the wall.
    let crowd = |big: bool| {
        let mut s = Stage::new(&PLOT, Season::Spring);
        s.home(
            Home {
                big,
                ..Home::default()
            },
            (52, 68),
        );
        let e = if big { Emote::Heart } else { Emote::Sleep };
        s.folk = vec![Folk {
            seat: (!big).then_some(Seat::Ground),
            emote: Some(e),
            ..folk((if big { 94 } else { 86 }, 78), "dreamy", 4)
        }];
        s
    };
    need(&mut c, 3, [crowd(false), crowd(true)]);
    let mood = |up: bool| {
        let mut s = Stage::new(&PLOT, Season::Summer);
        s.decor(Item::Oak, 0, (24, 46));
        let e = |a| if up { Some(a) } else { None };
        s.folk = vec![
            Folk {
                emote: e(Emote::Note),
                ..folk((40, 74), "bookish", 5)
            },
            Folk {
                emote: e(Emote::Heart),
                ..folk((76, 78), "gruff", 2)
            },
        ];
        if !up {
            // A little cloud of their own.
            for (x, y) in [(40, 74), (76, 78)] {
                let mut cloud = Canvas::new(12, 9);
                ui::icon(&mut cloud, Icon::Low, 0, 0);
                s.things.push((90, cloud, (x - 6, y - 36)));
            }
        }
        s
    };
    need(&mut c, 4, [mood(false), mood(true)]);
    c
}

// Spending Sprigs, without a menu: things stand on a shelf, and everything
// else happens in the town. Names and numbers only; nothing explains itself
// in words.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Play {
    Shelf,
    Build,
    Move,
    Home,
    Paint,
    Invite,
    Present,
    Gather,
}

const PANELS: [(Play, &str); 8] = [
    (Play::Shelf, "1-shelf"),
    (Play::Build, "2-build"),
    (Play::Move, "3-move"),
    (Play::Home, "4-home"),
    (Play::Paint, "5-paint"),
    (Play::Invite, "6-invite"),
    (Play::Present, "7-present"),
    (Play::Gather, "8-gather"),
];

/// Where the shelf's boards begin, in interface pixels.
pub(super) const SHELF: i32 = 316;

/// The town's sign and the round buttons.
pub(super) fn bars(c: &mut Canvas, k: &Skin) {
    ui::wood(c, 8, 8, 126, 44, k);
    ui::title(c, 18, 14, "Longstead", k.chalk);
    ui::icon(c, Icon::Sprig, 17, 34);
    let x = ui::text(c, 32, 37, "345", k.chalk);
    ui::icon(c, Icon::People, x + 12, 34);
    ui::text(c, x + 27, 37, "13", k.chalk);
    let mut x = c.w - 35;
    for i in [Icon::Ledger, Icon::Mail, Icon::Shop] {
        ui::knob(c, x, 8, k, Press::Normal);
        ui::icon_mid(c, i, x + 13, 20);
        x -= 33;
    }
}

/// A wooden shelf on two brackets, `w` wide and centered.
pub(super) fn shelf(c: &mut Canvas, w: i32, k: &Skin) {
    let x = (c.w - w) / 2;
    let [lit, mid, dark] = k.wood;
    c.rect_a(x + 3, SHELF + 14, w - 2, 5, O, 0.25);
    for bx in [x + 14, x + w - 22] {
        c.rect(bx, SHELF + 12, 8, 16, O);
        c.rect(bx + 1, SHELF + 12, 6, 15, dark);
        c.rect(bx + 1, SHELF + 12, 2, 15, mid);
    }
    c.rect(x, SHELF, w, 15, O);
    c.rect(x + 1, SHELF + 1, w - 2, 5, lit);
    c.rect(x + 1, SHELF + 6, w - 2, 8, mid);
    c.rect(x + 1, SHELF + 12, w - 2, 2, dark);
    for i in 0..w / 23 {
        let gx = x + 6 + i * 23;
        c.rect(gx, SHELF + 8 + i % 2 * 2, 9 + i % 3 * 3, 1, dark);
        c.rect(gx + 4, SHELF + 3, 8, 1, k.button[0]);
    }
}

/// A price on a string, hung with its top middle at (x, y).
pub(super) fn tag(c: &mut Canvas, x: i32, y: i32, n: u32, k: &Skin) {
    let s = n.to_string();
    let w = ui::width(&s) + 22;
    c.rect(x, y, 1, 5, O);
    ui::slab(c, x - w / 2, y + 4, w, 17, k.paper);
    ui::icon(c, Icon::Sprig, x - w / 2 + 3, y + 6);
    ui::text(c, x - w / 2 + 18, y + 9, &s, k.ink);
}

/// The one name on screen: of what the mouse is on.
pub(super) fn name(c: &mut Canvas, mid: i32, y: i32, s: &str, k: &Skin) {
    let w = ui::width(s) + 14;
    ui::wood(c, mid - w / 2, y, w, 17, k);
    ui::text(c, mid - w / 2 + 7, y + 5, s, k.chalk);
}

/// The mouse, its tip at (x, y).
pub(super) fn mouse(c: &mut Canvas, x: i32, y: i32) {
    for (dy, half) in (0..11).zip([1, 2, 3, 4, 5, 6, 7, 8, 5, 3, 2]) {
        c.rect(x - 1, y - 1 + dy, half + 2, 2, O);
    }
    for (dy, half) in (0..10).zip([1, 2, 3, 4, 5, 6, 7, 4, 2, 1]) {
        c.rect(x, y + dy, half, 1, [255, 255, 255]);
    }
}

/// `a` standing on the shelf at `x`, lifted a little when pointed at.
pub(super) fn stands(c: &mut Canvas, a: &Canvas, x: i32, lift: i32) {
    c.oval_a(x, SHELF + 3, a.w / 2 - 3, 2, O, 0.25);
    c.draw(a, x - a.w / 2, SHELF + 4 - lift - a.h);
}

/// A round token with a picture, its middle at (x, y).
pub(super) fn token(c: &mut Canvas, x: i32, y: i32, i: Icon, on: bool, k: &Skin) {
    let p = if on { Press::Hover } else { Press::Normal };
    ui::knob(c, x - 13, y - 13, k, p);
    ui::icon_mid(c, i, x, y - 1);
}

/// See-through, for what is not there yet.
pub(super) fn ghost(s: &mut Stage, a: &Canvas, foot: (i32, i32), at: (i32, i32), solid: f32) {
    let (x0, y0) = (at.0 - foot.0, at.1 - foot.1);
    let back = s.ground.crop(x0, y0, a.w, a.h);
    let mut g = Canvas::new(a.w, a.h);
    for y in 0..a.h {
        for x in 0..a.w {
            if a.get(x, y).is_some_and(|p| p[3] > 0) {
                g.put(x, y, back.rgb(x, y));
                g.blend(x, y, a.rgb(x, y), solid);
            }
        }
    }
    s.things.push((at.1, g, (x0, y0)));
}

/// Light on the tiles where something would go.
fn spot(s: &mut Stage, (x, y): (i32, i32), (w, h): (i32, i32)) {
    for ty in 0..h {
        for tx in 0..w {
            let (px, py) = ((x + tx) * TILE, (y + ty) * TILE);
            s.ground.rect_a(px, py, TILE, TILE, hex(0xfaffd8), 0.42);
            s.ground
                .rect_a(px + 1, py + 1, TILE - 2, TILE - 2, hex(0xb8ec8c), 0.35);
        }
    }
}

/// A postcard as the game paints it.
fn postcard(who: (&str, u32), called: &str, loves: [Icon; 2], sea: bool, k: &Skin) -> Canvas {
    let card = Card {
        look: book::embedded_book().variant(who.0, who.1),
        name: called.into(),
        loves,
        sea,
        fare: 80,
        can: true,
        on: false,
    };
    cards::postcard(&card, k)
}

/// The town where it all happens.
fn town(set: impl FnOnce(&mut Stage)) -> Canvas {
    const ROWS: [&str; 12] = [
        "....................",
        "..,,................",
        "..,,,...........,,..",
        ".................,..",
        "...===============..",
        "....=...........=...",
        "....=...........=...",
        ".,..=...........=...",
        ".,,.=============...",
        "................,,,.",
        "....................",
        "....................",
    ];
    town_on(&ROWS, set)
}

fn town_on(rows: &[&str], set: impl FnOnce(&mut Stage)) -> Canvas {
    let mut s = Stage::new(rows, Season::Summer);
    s.decor(Item::Oak, 0, (24, 60));
    s.decor(Item::Birch, 0, (262, 58));
    set(&mut s);
    s.render(Light::Day).crop(0, 0, 1280, 720)
}

pub(super) fn home(roof: usize, door: usize) -> Home {
    Home {
        roof,
        door,
        ..Home::default()
    }
}

/// A villager on their way along the path.
fn passer(at: (i32, i32)) -> Folk {
    Folk {
        view: View::Side,
        leg: 1,
        ..folk(at, "cheery", 1)
    }
}

/// What can be built, as models; the one in hand is gone from the shelf.
pub(super) fn models(u: &mut Canvas, held: usize, k: &Skin) {
    let built = |kind| buildings::bake(kind, Season::Summer, true).canvas;
    let things = [
        (homes::bake(home(0, 0), Season::Summer).canvas, 120),
        (built(BuildingKind::Farm), 150),
        (built(BuildingKind::Well), 100),
        (built(BuildingKind::Storehouse), 200),
    ];
    shelf(u, 272, k);
    for (i, (a, cost)) in things.iter().enumerate() {
        let x = 220 + i as i32 * 67;
        if i == held {
            u.oval_a(x, SHELF + 3, a.w / 2 - 3, 2, O, 0.3);
        } else {
            stands(u, a, x, 0);
        }
        tag(u, x, SHELF + 11, *cost, k);
    }
}

/// The town while `p` happens in it.
fn scene(p: Play) -> Canvas {
    town(|s| match p {
        Play::Build => {
            // A well in hand: what it would water is already green.
            s.home(home(0, 0), (84, 62));
            s.home(home(1, 2), (212, 62));
            for y in 5..7 {
                for x in 5..11 {
                    s.lay(&gather::crops(x < 8), x * TILE, y * TILE);
                    if x >= 8 {
                        let (px, py) = (x * TILE, y * TILE);
                        s.ground.rect_a(px, py, TILE, TILE, hex(0xa8e4ff), 0.22);
                    }
                }
            }
            spot(s, (12, 6), (1, 1));
            let a = buildings::bake(BuildingKind::Well, Season::Summer, true);
            ghost(s, &a.canvas, a.foot, (200, 111), 0.72);
            s.folk = vec![passer((40, 76))];
        }
        Play::Move => {
            // Picked up: it hangs in the air over where it would land.
            s.home(home(1, 2), (212, 62));
            spot(s, (4, 2), (2, 2));
            spot(s, (8, 5), (2, 2));
            s.ground.oval_a(145, 108, 16, 4, SHADOW, 0.35);
            let a = homes::bake(home(0, 0), Season::Summer);
            let at = (144 - a.foot.0, 98 - a.foot.1);
            s.things.push((112, a.canvas, at));
            s.folk = vec![passer((40, 76))];
        }
        Play::Home => {
            s.home(home(1, 2), (240, 62));
            let big = Home {
                big: true,
                ..home(0, 0)
            };
            let a = homes::bake(big, Season::Summer);
            ghost(s, &a.canvas, a.foot, (152, 62), 0.82);
            s.folk = vec![passer((40, 76))];
        }
        Play::Paint => {
            s.home(home(1, 2), (240, 62));
            s.home(home(3, 0), (128, 62));
            s.folk = vec![passer((40, 76))];
        }
        Play::Present => {
            s.home(home(0, 0), (84, 62));
            s.home(home(1, 2), (240, 62));
            s.folk = vec![folk((160, 90), "gentle", 3), passer((40, 76))];
        }
        Play::Gather => {
            s.home(home(0, 0), (84, 62));
            s.home(home(1, 2), (212, 62));
            for (x, y) in [(118, 98), (202, 98)] {
                ghost(s, &gather::log_seat(34), (17, 8), (x, y), 0.6);
            }
            ghost(s, &gather::tall_fire(1), (16, 38), (160, 112), 0.72);
            s.folk = vec![passer((40, 76)), folk((262, 100), "sporty", 6)];
        }
        Play::Shelf | Play::Invite => {
            s.home(home(0, 0), (84, 62));
            s.home(home(1, 2), (212, 62));
            s.decor(Item::Lamp, 0, (112, 62));
            s.folk = vec![passer((40, 76)), folk((148, 86), "gentle", 3)];
        }
    })
}

fn play(p: Play) -> Canvas {
    let k = ui::skin(false);
    let mut c = scene(p);
    over(&mut c, 0, 0, 640, 360, |u| {
        bars(u, &k);
        match p {
            Play::Shelf => {
                shelf(u, 196, &k);
                stands(u, &homes::bake(home(0, 0), Season::Summer).canvas, 258, 0);
                u.draw(&sized(Icon::Build, 2), 276, SHELF - 19);
                u.draw(&sized(Icon::Invite, 2), 311, SHELF - 28);
                u.draw(&sized(Icon::Invite, 2), 304, SHELF - 17);
                stands(u, &gather::tall_fire(1), 383, 4);
                name(u, 383, SHELF - 62, "Gather", &k);
                mouse(u, 390, SHELF - 12);
            }
            Play::Build => {
                models(u, 2, &k);
                mouse(u, 402, 214);
            }
            Play::Move => {
                tag(u, 288, 198, 40, &k);
                mouse(u, 296, 176);
            }
            Play::Home => {
                for (x, y, i, on) in [
                    (242, 84, Icon::Bed, true),
                    (242, 118, Icon::Hearth, false),
                    (366, 84, Icon::Sprout, false),
                    (366, 118, Icon::Brush, false),
                ] {
                    token(u, x, y, i, on, &k);
                }
                tag(u, 204, 70, 180, &k);
                for i in 0..4 {
                    let bed = sized(Icon::Bed, 1);
                    u.draw(&bed, 270 + i * 18, 128);
                }
                mouse(u, 246, 86);
            }
            Play::Paint => {
                // Roofs beside the roof, and doors beside the door.
                for (row, y) in [(ROOFS.map(|r| r[1]), 58), (DOORS.map(|d| d[0]), 100)] {
                    for (i, col) in row.into_iter().enumerate() {
                        let lift = if y == 58 && i == 3 { 4 } else { 0 };
                        u.draw(&pot(col).scaled(2), 304 + i as i32 * 27, y - lift);
                    }
                }
                tag(u, 397, 79, 20, &k);
                mouse(u, 399, 68);
            }
            Play::Invite => {
                let sea = [Icon::Book, Icon::Treat];
                let hills = [Icon::Flowers, Icon::Tools];
                let a = postcard(("dreamy", 21), "Marlow", sea, true, &k);
                let b = postcard(("sporty", 34), "Tansy", hills, false, &k);
                u.draw(&a, 124, 106);
                u.draw(&b, 326, 92);
                mouse(u, 492, 126);
            }
            Play::Present => {
                shelf(u, 268, &k);
                for (i, (gift, cost)) in [
                    (Icon::Flowers, 15),
                    (Icon::Treat, 20),
                    (Icon::Book, 30),
                    (Icon::Toy, 35),
                    (Icon::Tools, 45),
                    (Icon::Scarf, 60),
                ]
                .into_iter()
                .enumerate()
                {
                    let x = 212 + i as i32 * 43;
                    let lift = if i == 2 { 7 } else { 0 };
                    stands(u, &sized(gift, 2), x, lift);
                    tag(u, x, SHELF + 11, cost, &k);
                }
                // Wren daydreams about what they would love.
                u.draw(&gather::mark(Icon::Book).scaled(2), 299, 84);
                for i in 0..5 {
                    let h = if i < 3 { Icon::Heart } else { Icon::NoHeart };
                    ui::icon(u, h, 296 + i * 10, 190);
                }
                name(u, 320, 202, "Wren", &k);
                mouse(u, 302, SHELF - 10);
            }
            Play::Gather => {
                shelf(u, 236, &k);
                stands(u, &gather::basket().scaled(2), 238, 0);
                u.oval_a(320, SHELF + 3, 14, 2, O, 0.3);
                stands(u, &gather::stall(Wares::Fruit), 402, 0);
                for (x, cost) in [(238, 60), (320, 100), (402, 200)] {
                    tag(u, x, SHELF + 11, cost, &k);
                }
                mouse(u, 322, 206);
            }
        }
    });
    c
}

/// The shelf and the shop as the game paints them, with the mouse on
/// `at` (in interface pixels).
fn real(p: Play, at: (i32, i32), show: impl Fn(&mut Shelf, &mut SimState, &SimConfig)) -> Canvas {
    let cfg = SimConfig::embedded().expect("the data is good");
    let mut sim = SimState::new(42, &cfg).expect("a town");
    let had = sim.overseer.sprigs();
    sim.overseer.grant(345 - had, &cfg.economy);
    let mut shelf = Shelf::default();
    show(&mut shelf, &mut sim, &cfg);
    let s = SCALE as f32;
    let open = matches!(p, Play::Gather);
    let parts = Parts {
        sign: 126,
        clock: 78,
        shelf: shelf.spots().len(),
        shop: open,
        ..Parts::default()
    };
    let l = Layout::new(vec2(1280.0, 720.0), s, &parts);
    let on = Mouse {
        at: vec2(at.0 as f32, at.1 as f32) * s,
        down: false,
    };
    let mut c = scene(if open { Play::Shelf } else { p });
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        bars(u, &k);
        let all = if open {
            vec![shop::panel_picture((Tab::Always, 0), on, &l, (&sim, &cfg))]
        } else {
            shelf::picture(&shelf, &l, (&sim, &cfg), on)
        };
        for (a, f) in all {
            let at = (f.at / s).round();
            u.draw(&a, at.x as i32 - AT, at.y as i32 - AT);
        }
        mouse(u, at.0, at.1);
    });
    c
}

/// A town with a finished home there is room for a garden by, and its id.
fn homestead() -> (SimConfig, SimState, u32) {
    let cfg = SimConfig::embedded().expect("the data is good");
    let cfg = cfg.with_fast_clock();
    let mut sim = SimState::new(42, &cfg).expect("a town");
    for _ in 0..100_000 {
        sim.step(&cfg);
        let ids: Vec<u32> = sim.buildings.iter().map(|b| b.id).collect();
        let fits = |id: &u32| sim.garden_site(*id, &cfg).is_some();
        if let Some(id) = ids.into_iter().find(fits) {
            for _ in 0..3_000 {
                sim.step(&cfg);
            }
            return (cfg, sim, id);
        }
    }
    unreachable!("towns build homes");
}

/// A home that was clicked, as the game shows it: what it `has` already,
/// and the mouse on `on`, or on its first bed.
fn tended(has: &[Upgrade], paint: bool, on: Option<Button>) -> Canvas {
    const ROWS: [&str; 12] = [
        "....................",
        "..,,................",
        "..,,,...........,,..",
        ".................,..",
        "....................",
        "....................",
        "...===============..",
        ".,..=...........=...",
        ".,,.=............=..",
        "....=...........,,,.",
        "....................",
        "....................",
    ];
    let (cfg, mut sim, id) = homestead();
    sim.overseer.grant(5_000, &cfg.economy);
    for &what in has {
        sim.improve(id, what, &cfg).expect("there is room");
    }
    let mut t = Tend::default();
    if paint {
        t.press(id, Button::Brush, &mut sim, &cfg);
    }
    let foot = (152, 72);
    let s = SCALE as f32;
    let screen = vec2(1280.0, 720.0);
    let facts = t.facts(id, &mut sim, &cfg).expect("it is a home");
    let at = vec2(foot.0 as f32, foot.1 as f32) * ZOOM as f32;
    let yard = Yard::new(&facts, t.painting(), (at, ZOOM as f32), screen, s);
    let mouse_at = on
        .and_then(|b| yard.spot(b))
        .unwrap_or_else(|| yard.bed(0))
        .center();
    let shown = on.and_then(|b| facts.preview(b));
    let w = sim.world.width();
    let tile = sim.buildings.iter().find(|b| b.id == id).map(|b| b.tile);
    let tile = tile.expect("it is a home");
    let mut c = town_on(&ROWS, |s| {
        s.dwelling(home(1, 2), (268, 72));
        let now = home_look(&sim, id);
        match shown {
            Some(p) if (p.home.big, p.home.warmth) != (now.big, now.warmth) => {
                let a = homes::look(p.home, Season::Summer);
                ghost(s, &a.canvas, a.foot, foot, 0.8);
            }
            _ => s.dwelling(shown.map_or(now, |p| p.home), foot),
        }
        let dug = sim.garden_tiles(id).first().map(|&t| (t, 1.0));
        let new = shown.and_then(|p| p.garden).map(|t| (t, 0.8));
        for (west, solid) in dug.into_iter().chain(new) {
            let by = |t: u32| ((t % w) as i32, (t / w) as i32);
            let ((gx, gy), (hx, hy)) = (by(west), by(tile));
            let front = foot.1 + FENCE;
            let at = (foot.0 + (gx - hx) * TILE, front + (gy - hy) * TILE);
            let a = homes::garden(Season::Summer);
            ghost(s, &a, (a.w / 2, a.h - 1), at, solid);
        }
        s.folk = vec![passer((40, 106)), folk((228, 104), "gentle", 3)];
    });
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        bars(u, &k);
        let on = Mouse {
            at: mouse_at,
            down: false,
        };
        let (a, f) = tend::picture(&yard, &facts, on);
        let at = (f.at / s).round();
        u.draw(&a, at.x as i32 - AT, at.y as i32 - AT);
        mouse(u, (mouse_at.x / s) as i32 + 2, (mouse_at.y / s) as i32 + 2);
    });
    c
}

/// A town with beds to spare, and Sprigs.
fn roomy() -> (SimConfig, SimState) {
    let (cfg, mut sim, id) = homestead();
    let had = sim.overseer.sprigs();
    sim.overseer.grant(5_000, &cfg.economy);
    let homes: Vec<u32> = sim.buildings.iter().map(|b| b.id).collect();
    for b in homes.into_iter().chain([id]) {
        let _ = sim.improve(b, Upgrade::Bigger, &cfg);
    }
    let (now, want) = (sim.overseer.sprigs(), had.max(345));
    if now < want {
        sim.overseer.grant(want - now, &cfg.economy);
    }
    (cfg, sim)
}

const SCREEN: (f32, f32) = (1280.0, 720.0);

/// Whatever is on the screen, over `c`, and the mouse at `on`.
fn with_parts(c: &mut Canvas, all: Vec<(Canvas, crate::ui::Frame)>, on: Mouse) {
    let k = ui::skin(false);
    let s = SCALE as f32;
    over(c, 0, 0, 640, 360, |u| {
        bars(u, &k);
        for (a, f) in all {
            let at = (f.at / s).round();
            u.draw(&a, at.x as i32 - AT, at.y as i32 - AT);
        }
        mouse(u, (on.at.x / s) as i32, (on.at.y / s) as i32);
    });
}

/// The day's postcards as the game shows them, with the mouse on `on` of
/// card `slot`; `full` when there is no bed free.
fn invited(slot: u8, on: On, full: bool) -> Canvas {
    let (cfg, mut sim) = roomy();
    if full {
        for b in &mut sim.buildings {
            b.capacity = b.residents.len() as u32;
        }
    }
    let parts = Parts {
        sign: 126,
        clock: 78,
        ..Parts::default()
    };
    let l = Layout::new(vec2(SCREEN.0, SCREEN.1), SCALE as f32, &parts);
    let all = Cards::new((&sim, &cfg), &l);
    let at = all.spot(slot, on).expect("two cards a day").center();
    let on = Mouse { at, down: false };
    let mut c = scene(Play::Invite);
    with_parts(&mut c, cards::picture(&all, on), on);
    c
}

/// What the mouse is on in a picture of somebody.
#[derive(Clone, Copy, PartialEq)]
enum Points {
    Gift(usize),
    Thought,
    Hearts,
    Knob(usize),
}

/// Somebody who was clicked, as the game shows them, `hearts` good a friend.
fn met(hearts: u32, wish: bool, given: Option<Gift>, on: Points) -> Canvas {
    met_at(hearts, wish, given, on, |who| {
        town(|s| {
            s.home(home(0, 0), (84, 62));
            s.home(home(1, 2), (240, 62));
            s.folk = vec![folk((160, 90), who.0, who.1), passer((40, 76))];
        })
    })
}

/// Somebody who was clicked, away from home: theirs is lit.
fn at_home(big: bool, night: bool) -> Canvas {
    const ROWS: [&str; 12] = [
        "....................",
        "....................",
        "....................",
        "....................",
        "====================",
        ".........=..........",
        ".........=..........",
        ".........=..........",
        "====================",
        "....................",
        "....................",
        "....................",
    ];
    met_at(2, true, None, Points::Thought, |who| {
        let mut s = Stage::new(&ROWS, Season::Summer);
        s.dwelling(home(0, 0), (60, 60));
        let theirs = Home {
            big,
            ..Home::default()
        };
        s.lit(theirs, (124, 60));
        s.dwelling(home(0, 0), (188, 60));
        let warm = Home {
            warmth: Warmth::Hearth,
            ..Home::default()
        };
        s.dwelling(warm, (60, 124));
        s.folk = vec![folk((160, 90), who.0, who.1), passer((250, 76))];
        let mut c = s.render(Light::Day).crop(0, 0, 1280, 720);
        // The box around who was clicked.
        let unit = ZOOM + 1;
        let (w, h) = (WIDTH * unit + 4, book::HEIGHT * unit + 4);
        let (x, y) = (160 * ZOOM - w / 2, 90 * ZOOM + 2 - h);
        for (dx, dy, w, h) in [
            (0, 0, w, 2),
            (0, h - 2, w, 2),
            (0, 0, 2, h),
            (w - 2, 0, 2, h),
        ] {
            c.rect(x + dx, y + dy, w, h, homes::PICKED);
        }
        if night {
            // Deep night, by the game's own numbers.
            c.rect_a(0, 0, c.w, c.h, [10, 15, 46], crate::NIGHT_ALPHA);
            for ((x, y), wide, bright) in [
                ((60, 60), 1.4, 0.8),
                ((124, 60), 1.4, 0.8),
                ((188, 60), 1.4, 0.8),
                ((60, 124), 2.4, 1.2),
            ] {
                let tile = (TILE * ZOOM) as f32;
                let up = (0.6 * tile) as i32;
                for i in 0..8 {
                    let r = (wide * (1.0 - i as f32 / 8.0) * tile) as i32;
                    c.disc_a(x * ZOOM, y * ZOOM - up, r, [255, 158, 61], 0.05 * bright);
                }
            }
            let a = homes::look(theirs, Season::Summer);
            let at = (124 - a.foot.0 - homes::RIM, 60 - a.foot.1 - homes::RIM);
            let rim = homes::rim(&a.canvas).scaled(ZOOM);
            c.draw(&rim, at.0 * ZOOM, at.1 * ZOOM);
        }
        c
    })
}

/// Somebody who was clicked, over a `scene` that has them at (160, 90).
fn met_at(
    hearts: u32,
    wish: bool,
    given: Option<Gift>,
    on: Points,
    scene: impl FnOnce((&'static str, u32)) -> Canvas,
) -> Canvas {
    let (cfg, mut sim) = roomy();
    let mut cfg = cfg;
    if wish {
        cfg.neighbors.request_daily_ppm = 1_000_000;
        while sim.neighbors.requests().is_empty() {
            sim.step(&cfg);
        }
    }
    let asks = sim.neighbors.requests().first().map(|r| r.villager);
    let id = asks.filter(|_| wish).unwrap_or(sim.villagers[0].id);
    let mut fond = cfg.clone();
    fond.neighbors.visit_points = hearts * cfg.neighbors.points_per_heart;
    sim.visit(id, &fond);
    if hearts == 5 {
        sim.take_on(id, Job::Waters);
    }
    let thanks = given.map(|g| sim.give(id, g, &cfg).unwrap_or(false));
    let mut shelf = Shelf::default();
    shelf.meet(Some(id));
    let parts = Parts {
        sign: 126,
        clock: 78,
        shelf: shelf.spots().len(),
        friend: true,
        ..Parts::default()
    };
    let s = SCALE as f32;
    let l = Layout::new(vec2(SCREEN.0, SCREEN.1), s, &parts);
    let who = Friend::new((&sim, &cfg), id, thanks, 0.0).expect("they live here");
    // Where the scene below has them.
    let feet = vec2(160.0, 90.0) * ZOOM as f32;
    let head = feet.y - (book::HEIGHT * ZOOM) as f32;
    let floor = l.shelf.map_or(SCREEN.1, |f| f.at.y);
    let room = Rect::new(0.0, l.top, SCREEN.0, floor - l.top);
    let at = who.places(feet, head, room, s);
    let mid = |r: Option<Rect>| r.map_or(Vec2::ZERO, |r| r.center());
    let tag = at.tag.rect();
    let on = match on {
        Points::Gift(i) => mid(l.slot(i)),
        Points::Thought => at.bubble.rect().center(),
        Points::Hearts => vec2(tag.center().x, tag.y + 5.0 * s),
        Points::Knob(i) => mid(l.friend.map(|k| k[i].rect())),
    };
    let on = Mouse {
        at: on,
        down: false,
    };
    let look = (sim.personality(id).name(), sim.soul(id));
    let mut c = scene(look);
    let mut all = shelf::picture(&shelf, &l, (&sim, &cfg), on);
    all.extend(friend::picture(&who, &at, &l, room, on));
    with_parts(&mut c, all, on);
    c
}

/// A full town: no two houses alike.
fn street(season: Season, light: Light) -> Canvas {
    const ROWS: [&str; 13] = [
        "........................",
        "........................",
        "........................",
        "........................",
        "========================",
        "...........==...........",
        "...........==...........",
        "...........==...........",
        "...........==...........",
        "...........==...........",
        "========================",
        "........................",
        "........................",
    ];
    let mut s = Stage::new(&ROWS, season);
    let warm = |h: Home| Home {
        warmth: Warmth::Hearth,
        ..h
    };
    let big = |h: Home| Home { big: true, ..h };
    s.dwelling(home(0, 0), (30, 62));
    s.dwelling(big(home(1, 1)), (94, 62));
    s.dwelling(warm(home(4, 3)), (226, 62));
    s.dwelling(big(warm(home(3, 4))), (318, 62));
    s.dwelling(big(home(2, 2)), (64, 158));
    s.dwelling(home(4, 1), (144, 158));
    s.dwelling(warm(home(1, 0)), (232, 158));
    s.dwelling(home(0, 3), (330, 158));
    for x in [146, 270] {
        s.mid(homes::garden(season), (x, 80 - 16));
    }
    s.mid(homes::garden(season), (282, 160));
    let who = ["cheery", "gentle", "sporty", "dreamy"];
    for i in 0..24 {
        let row = [80, 84, 108, 132, 176, 182][i as usize % 6];
        let x = if (100..140).contains(&row) {
            178 + i % 7 * 5
        } else {
            18 + i * 97 % 350
        };
        s.folk.push(Folk {
            view: if i % 3 == 0 { View::Front } else { View::Side },
            leg: i as usize % 2,
            ..folk((x, row), who[i as usize % 4], i as u32)
        });
    }
    s.render(light).crop(0, 0, 1536, 832)
}

fn reals() -> Vec<(String, Canvas)> {
    let well = Spot::Kind(BuildingKind::Well);
    let (bigger, garden) = (Upgrade::Bigger, Upgrade::Garden);
    let does = |what| Some(Button::Do(what));
    let front = |_: &mut Shelf, _: &mut SimState, _: &SimConfig| {};
    let stock = |h: &mut Shelf, sim: &mut SimState, cfg: &SimConfig| {
        h.press(Spot::Build, sim, cfg);
    };
    let held = move |h: &mut Shelf, sim: &mut SimState, cfg: &SimConfig| {
        stock(h, sim, cfg);
        h.press(well, sim, cfg);
    };
    vec![
        ("real-1-shelf".into(), real(Play::Shelf, (284, 312), front)),
        ("real-2-invite".into(), real(Play::Shelf, (356, 312), front)),
        ("real-3-stock".into(), real(Play::Shelf, (290, 312), stock)),
        ("real-4-well".into(), real(Play::Build, (402, 214), held)),
        ("real-5-shop".into(), real(Play::Gather, (300, 270), front)),
        ("real-6-bigger".into(), tended(&[], false, does(bigger))),
        (
            "real-7-garden".into(),
            tended(&[bigger], false, does(garden)),
        ),
        (
            "real-8-hearth".into(),
            tended(&[bigger, garden], false, does(Upgrade::Hearth)),
        ),
        (
            "real-9-paint".into(),
            tended(&[garden], true, does(Upgrade::Roof(3))),
        ),
        (
            "real-10-beds".into(),
            tended(&[garden, Upgrade::Roof(3), Upgrade::Door(2)], false, None),
        ),
        ("real-11-town".into(), street(Season::Summer, Light::Day)),
        ("real-12-night".into(), street(Season::Winter, Light::Night)),
        ("real-13-postcards".into(), invited(1, On::Stamp, false)),
        ("real-14-loves".into(), invited(0, On::Love(0), false)),
        ("real-15-no-bed".into(), invited(1, On::Stamp, true)),
        (
            "real-16-presents".into(),
            met(3, false, None, Points::Gift(2)),
        ),
        (
            "real-17-new-to-you".into(),
            met(0, false, None, Points::Thought),
        ),
        ("real-18-wish".into(), met(2, true, None, Points::Thought)),
        (
            "real-19-given".into(),
            met(5, false, Some(Gift::Book), Points::Gift(0)),
        ),
        ("real-20-hearts".into(), met(5, false, None, Points::Hearts)),
        (
            "real-21-rename".into(),
            met(3, false, None, Points::Knob(1)),
        ),
        ("real-22-their-home".into(), at_home(true, false)),
        ("real-23-their-home-night".into(), at_home(false, true)),
    ]
}

/// Every picture, by name.
fn pictures() -> Vec<(String, Canvas)> {
    let mut all = vec![
        ("homes".to_string(), home_sheet(Season::Summer)),
        ("homes-winter".to_string(), home_sheet(Season::Winter)),
        ("finding".to_string(), finding()),
        ("treasure".to_string(), treasure()),
        ("picnic".to_string(), picnic()),
        ("campfire".to_string(), campfire()),
        ("market".to_string(), market()),
        ("feast".to_string(), feast()),
        ("puppet-show".to_string(), puppet_show()),
        ("fireworks".to_string(), fireworks()),
        ("needs".to_string(), needs()),
    ];
    for (p, name) in PANELS {
        all.push((format!("play-{name}"), play(p)));
    }
    all.extend(reals());
    all
}

/// Writes every picture beside `path`: `<path>-<name>.png`.
pub fn shots(path: &Path) -> Result<(), String> {
    let stem = path.with_extension("");
    let stem = stem.to_str().ok_or("the path must be valid UTF-8")?;
    // `TERRARIUM_ART=cart`, `=visit`, `=need`, `=notes`, `=land`, `=light`, `=water`, `=clear`, `=level`, `=fixes`, `=falls`, or `=heights` draws only those.
    let only = std::env::var("TERRARIUM_ART").unwrap_or_default();
    let known = [
        "cart", "visit", "need", "notes", "land", "light", "water", "clear", "level", "fixes",
        "heights", "falls", "turf", "year", "bridges", "stairs", "sides", "swings", "rain",
        "mound", "move", "player", "steps",
    ]
    .contains(&only.as_str());
    let wants = |what: &str| !known || only == what;
    let mut all = Vec::new();
    if wants("visit") {
        all.extend(super::visit_sample::all());
    }
    if wants("cart") {
        all.extend(super::cart_sample::all());
    }
    if wants("need") {
        all.extend(super::need_sample::all());
    }
    if wants("land") {
        all.extend(super::land_sample::all());
    }
    if wants("level") {
        all.extend(super::level_sample::all());
    }
    if wants("fixes") {
        all.extend(super::fixes_sample::all());
    }
    if wants("falls") {
        all.extend(super::falls_sample::all());
    }
    if only == "year" {
        all.extend(super::year_sample::all());
    }
    if only == "stairs" {
        all.extend(super::stairs_sample::all());
    }
    if only == "swings" {
        all.extend(super::swing_sample::all());
    }
    if only == "mound" {
        all.extend(super::mound_sample::all());
    }
    if only == "move" {
        all.extend(super::move_sample::all());
    }
    if only == "steps" {
        all.extend(super::grand_sample::all());
    }
    if only == "player" {
        all.extend(super::player_sample::all());
    }
    if only == "rain" {
        all.extend(super::rain_sample::all());
    }
    if only == "sides" {
        all.extend(super::stairs_sample::sides());
    }
    if only == "bridges" {
        all.extend(super::bridge_sample::all());
    }
    if only == "turf" {
        all.extend(super::turf_sample::all());
    }
    if wants("heights") {
        all.extend(super::heights_sample::all());
    }
    if wants("clear") {
        all.extend(super::clear_sample::all());
    }
    if wants("water") {
        all.extend(super::water_sample::all());
    }
    if wants("light") {
        all.extend(super::light_sample::all());
    }
    if wants("notes") {
        all.extend(super::notes_sample::shots());
    }
    if !known {
        all.extend(super::gather_sample::all());
        all.extend(pictures());
    }
    for (name, c) in all {
        preview::save_png(Path::new(&format!("{stem}-{name}.png")), &c)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_draws() {
        let all = pictures();
        assert_eq!(all.len(), 42);
        for (name, c) in all {
            assert!(c.w >= 1280 && c.h >= 720, "{name}: {} x {}", c.w, c.h);
            assert!(c.rgba().chunks(4).all(|p| p[3] == 255), "{name} has holes");
        }
    }
}
