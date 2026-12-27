//! Visitors (E3), drawn without a window for approval before any of it goes
//! into the game.

use macroquad::prelude::Vec2;
use terrarium_core::gather::Kind;
use terrarium_core::time::Season;
use terrarium_core::visitors::Sees;
use terrarium_core::{SimConfig, SimState};

use super::acts::Emote;
use super::book::{VIEWS, View};
use super::buildings;
use super::canvas::{Canvas, hex};
use super::decor::{self, Dress, Item};
use super::gather;
use super::gather_sample::{self, VIEW, with_cart};
use super::homes;
use super::kit::TILE;
use super::preview::Light;
use super::sprigs_sample::{Folk, Stage, ZOOM, bars, folk, home, mouse, name, over};
use super::ui_kit::{self as ui, Icon, Skin};
use super::visitor::{self, FOOT, Guest, KITS, Kit, hat_icon};
use crate::cart::paid_picture;
use crate::hud::{self, AT, Ink, Note, Part};
use crate::render::decor::{Piece, held, pieces};
use crate::render::visitors::{Seen, gifts, seen, tall};
use crate::shop;
use crate::visits::More;

/// Everybody from every side, large.
fn parts() -> Canvas {
    let mut c = Canvas::filled(320, 200, hex(0x79b862));
    for (row, legs) in [[0, 0, 0], [1, 1, 1]].into_iter().enumerate() {
        for (i, kit) in KITS.into_iter().enumerate() {
            for (j, view) in VIEWS.into_iter().enumerate() {
                let g = Guest { kit, color: i };
                let a = visitor::visitor(g, FACES[i], view, legs[j]);
                let (x, y) = (22 + i as i32 * 62 + j as i32 * 20, 46 + row as i32 * 46);
                c.oval_a(x, y, 7, 2, hex(0x283e48), 0.22);
                c.draw(&a, x - FOOT.0, y - FOOT.1);
            }
        }
    }
    for (color, face) in FACES.into_iter().enumerate() {
        let g = Guest {
            kit: Kit::Sunhat,
            color,
        };
        let a = visitor::visitor(g, face, View::Front, 0);
        c.draw(&a, 30 + color as i32 * 34 - FOOT.0, 146 - FOOT.1);
    }
    let a = hat_icon();
    c.draw(&a, 220, 134);
    c.scaled(4)
}

const FACES: [(&str, u32); 5] = [
    ("gentle", 12),
    ("bookish", 7),
    ("dreamy", 21),
    ("cheery", 9),
    ("sporty", 34),
];

/// A visitor standing with their feet at `at`.
pub(super) fn guest(at: (i32, i32), kit: Kit, color: usize, view: View) -> Folk {
    let (who, id) = FACES[color % FACES.len()];
    Folk {
        guest: Some(Guest { kit, color }),
        child: kit == Kit::Pinwheel,
        view,
        ..folk(at, who, id)
    }
}

fn going(f: Folk, left: bool, leg: usize) -> Folk {
    Folk {
        left,
        leg,
        view: View::Side,
        ..f
    }
}

pub(super) fn loves(f: Folk) -> Folk {
    Folk {
        emote: Some(Emote::Heart),
        ..f
    }
}

fn villager(at: (i32, i32), who: &'static str, id: u32, left: bool, leg: usize) -> Folk {
    going(folk(at, who, id), left, leg)
}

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

/// The same town in every picture: a fountain, a lamp, a bench, a birdbath.
fn town(season: Season) -> Stage {
    let mut s = Stage::new(&ROWS, season);
    s.dwelling(home(0, 0), (44, 58));
    s.dwelling(home(2, 2), (268, 56));
    s.decor(Item::Fountain, 0, (156, 92));
    s.decor(Item::Lamp, 0, (106, 72));
    s.decor(Item::Bench, 0, (222, 100));
    s.decor(Item::Birdbath, 0, (74, 104));
    s.decor(Item::Birch, 0, (306, 74));
    s
}

/// A label with a picture in front, its top middle at `(x, y)`.
fn pill_of(u: &mut Canvas, x: i32, y: i32, a: &Canvas, s: &str, k: &Skin) {
    let w = ui::width(s) + a.w + 11;
    ui::slab(u, x - w / 2, y, w, 17, k.paper);
    u.draw(a, x - w / 2 + 4, y + 8 - a.h / 2);
    ui::text(u, x - w / 2 + a.w + 7, y + 5, s, k.ink);
}

/// So many Sprigs.
fn pill(u: &mut Canvas, x: i32, y: i32, s: &str, k: &Skin) {
    let mut a = Canvas::new(13, 13);
    ui::icon_mid(&mut a, Icon::Sprig, 6, 6);
    pill_of(u, x, y, &a, s, k);
}

/// What a visitor leaves at something they like, over `(x, y)`.
fn left_here(u: &mut Canvas, x: i32, y: i32, n: u32, k: &Skin) {
    pill(u, x, y, &format!("+{n}"), k);
}

/// The town sign, with how many visitors are about.
pub(super) fn sign(u: &mut Canvas, visitors: u32, k: &Skin) {
    bars(u, k);
    if visitors > 0 {
        u.draw(&hat_icon(), 88, 37);
        ui::text(u, 105, 37, &visitors.to_string(), k.chalk);
    }
}

fn shot(s: Stage, light: Light, paint: impl FnOnce(&mut Canvas, &Skin)) -> Canvas {
    let mut c = s.render(light).crop(0, 0, 1280, 720);
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| paint(u, &k));
    c
}

/// In the morning they come in along the road.
fn comes() -> Canvas {
    let mut s = town(Season::Summer);
    s.folk = vec![
        going(guest((30, 146), Kit::Boater, 1, View::Side), false, 1),
        going(guest((58, 142), Kit::Pinwheel, 3, View::Side), false, 2),
        going(guest((84, 148), Kit::Sunhat, 0, View::Side), false, 1),
        villager((214, 144), "gruff", 2, true, 2),
        folk((250, 112), "gentle", 3),
    ];
    shot(s, Light::Day, |u, k| {
        sign(u, 3, k);
        name(u, 100, 56, "Visitors", k);
        mouse(u, 101, 42);
    })
}

/// They stop at what you built, and leave a little there.
fn looks() -> Canvas {
    let mut s = town(Season::Summer);
    s.folk = vec![
        loves(guest((150, 118), Kit::Boater, 1, View::Back)),
        guest((174, 116), Kit::Pinwheel, 3, View::Back),
        guest((78, 122), Kit::Sunhat, 0, View::Back),
        going(guest((254, 142), Kit::Parasol, 2, View::Side), true, 1),
        villager((30, 146), "sporty", 6, false, 1),
        folk((214, 126), "cheery", 1),
    ];
    shot(s, Light::Day, |u, k| {
        sign(u, 4, k);
        left_here(u, 312, 76, 3, k);
    })
}

/// The mouse is on one of them: what they came to see lights up.
fn asks() -> Canvas {
    let mut s = town(Season::Summer);
    for (item, at) in [(Item::Fountain, (156, 92)), (Item::Birdbath, (74, 104))] {
        let a = decor::bake(item, Dress::new(Season::Summer));
        let corner = (at.0 - a.foot.0 - homes::RIM, at.1 - a.foot.1 - homes::RIM);
        s.things.push((at.1 - 1, homes::rim(&a.canvas), corner));
    }
    s.folk = vec![
        going(guest((206, 144), Kit::Sunhat, 0, View::Side), true, 1),
        guest((226, 122), Kit::Parasol, 2, View::Front),
        villager((44, 146), "bookish", 5, false, 2),
        folk((116, 96), "gentle", 3),
    ];
    shot(s, Light::Day, |u, k| {
        sign(u, 2, k);
        name(u, 412, 216, "Visitor", k);
        mouse(u, 416, 270);
    })
}

/// Something from the shop, held over the town: what it costs, and how many
/// more would come for it. One like many others brings nobody.
fn draws(item: Item, at: (i32, i32), cost: u32, more: u32, others: &[(i32, i32)]) -> Canvas {
    let mut s = town(Season::Summer);
    for &at in others {
        s.decor(item, 0, at);
    }
    let a = decor::bake(item, Dress::new(Season::Summer));
    let corner = (at.0 - a.foot.0 - homes::RIM, at.1 - a.foot.1 - homes::RIM);
    s.things.push((at.1 - 1, homes::rim(&a.canvas), corner));
    s.decor(item, 0, at);
    let high = a.foot.1;
    s.folk = vec![
        villager((30, 146), "sporty", 6, false, 1),
        folk((132, 122), "cheery", 1),
        going(guest((284, 144), Kit::Boater, 4, View::Side), true, 1),
    ];
    shot(s, Light::Day, |u, k| {
        sign(u, 1, k);
        let (x, y) = (at.0 * 2, (at.1 - high) * 2 - 26);
        pill(u, x, y, &cost.to_string(), k);
        if more > 0 {
            pill_of(u, x, y - 20, &hat_icon(), &format!("+{more}"), k);
        }
        mouse(u, x + 6, at.1 * 2 - 18);
    })
}

/// On a market day most of them come.
fn market() -> Canvas {
    let mut s = Stage::new(&ROWS, Season::Spring);
    s.dwelling(home(3, 4), (34, 58));
    s.decor(Item::BlossomTree, 0, (300, 64));
    for x in [112, 214] {
        s.things.push((58, gather::bunting(104), (x - 52, 25)));
    }
    for (x, item) in [
        (88, Item::FruitStall),
        (162, Item::FlowerStall),
        (236, Item::CraftStall),
    ] {
        s.decor(item, 0, (x, 106));
    }
    s.folk = vec![
        folk((88, 95), "cheery", 1),
        folk((162, 95), "gentle", 3),
        folk((236, 95), "gruff", 2),
        guest((78, 126), Kit::Sunhat, 0, View::Back),
        Folk {
            view: View::Back,
            ..folk((98, 128), "sporty", 6)
        },
        guest((160, 127), Kit::Parasol, 2, View::Back),
        loves(guest((232, 127), Kit::Boater, 1, View::Back)),
        guest((250, 130), Kit::Pinwheel, 3, View::Back),
        going(guest((34, 144), Kit::Boater, 4, View::Side), false, 1),
        going(guest((290, 142), Kit::Sunhat, 3, View::Side), true, 2),
        villager((196, 150), "bookish", 5, false, 1),
    ];
    shot(s, Light::Day, |u, k| {
        sign(u, 6, k);
        left_here(u, 472, 76, 2, k);
    })
}

/// Before dark they go home.
fn goes() -> Canvas {
    let mut s = town(Season::Summer);
    s.folk = vec![
        going(guest((292, 144), Kit::Boater, 1, View::Side), false, 1),
        loves(going(
            guest((262, 148), Kit::Sunhat, 0, View::Side),
            false,
            2,
        )),
        going(guest((236, 142), Kit::Pinwheel, 3, View::Side), false, 1),
        folk((190, 122), "gentle", 3),
        villager((60, 146), "gruff", 2, true, 1),
    ];
    shot(s, Light::Gold, |u, k| sign(u, 3, k))
}

/// In winter they wrap up.
fn winter() -> Canvas {
    let mut s = town(Season::Winter);
    s.stand(buildings::bake_campfire(1), (8, 14), (222, 130));
    s.folk = vec![
        loves(guest((150, 118), Kit::Winter, 0, View::Back)),
        guest((74, 124), Kit::Winter, 2, View::Back),
        going(guest((274, 146), Kit::Winter, 4, View::Side), true, 1),
        guest((200, 132), Kit::Winter, 1, View::Front),
        folk((244, 132), "gentle", 3),
    ];
    shot(s, Light::Day, |u, k| {
        sign(u, 4, k);
        left_here(u, 312, 76, 3, k);
    })
}

/// Something in hand over a real town, or the mouse on a visitor.
enum Doing {
    Watching,
    Asking(u32),
    Holding(u16, u32),
}

/// A real town as it is now, with `mid` (in tiles) in the middle.
fn real((cfg, sim): (&SimConfig, &SimState), season: Season, mid: Vec2, doing: Doing) -> Canvas {
    let from = (mid.x as i32 - VIEW.0 / 2, mid.y as i32 - VIEW.1 / 2);
    let mut s = with_cart(sim, cfg, season, from, (0.0, false, &[]));
    let to = |p: Vec2| {
        let at = (p - Vec2::new(from.0 as f32, from.1 as f32)) * TILE as f32;
        (at.x.round() as i32, at.y.round() as i32)
    };
    let all = pieces(sim, cfg, None, None);
    let guests = seen(sim, cfg, 0.0, season);
    let art = |p: &Piece| {
        let dress = Dress {
            turn: p.turn,
            joins: p.joins,
            ..Dress::new(season)
        };
        decor::bake(p.item, dress)
    };
    // The middle of the top of something, in interface pixels.
    let half = |(x, y): (i32, i32)| (x * ZOOM / 2, y * ZOOM / 2);
    let top = |p: &Piece| {
        let (x, y) = to(p.foot);
        half((x, y - art(p).foot.1 - 1))
    };
    let head = |v: &Seen| {
        let (x, y) = to(v.foot);
        half((x, y - (tall(v.child) * TILE as f32) as i32))
    };
    let mut held_up = None;
    match doing {
        Doing::Asking(id) => {
            let v = sim.visitors.here().iter().find(|v| v.id == id);
            let sees = v.map(|v| v.sees);
            for p in all.iter().filter(|p| sees == Some(Sees::Thing(p.id))) {
                let (a, (x, y)) = (art(p), to(p.foot));
                let corner = (x - a.foot.0 - homes::RIM, y - 1 - a.foot.1 - homes::RIM);
                s.things.push((y - 2, homes::rim(&a.canvas), corner));
            }
        }
        Doing::Holding(item, tile) => {
            if let Some(p) = held(sim, cfg, (item, tile, 0), None) {
                let (a, (x, y)) = (art(&p), to(p.foot));
                s.stand(a.canvas.clone(), a.foot, (x, y - 1));
                held_up = Some((p, item, tile));
            }
        }
        Doing::Watching => {}
    }
    let mut c = s.render(Light::Day).crop(0, 0, 1280, 720);
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        let a = hud::sign_picture(sim);
        u.draw(&a, 8 - AT, 8 - AT);
        for g in gifts(sim, cfg) {
            let thing = all.iter().find(|p| g.sees == Sees::Thing(p.id));
            // Clear of the heart beside their head.
            let who = guests.iter().find(|v| v.id == g.by).map(head);
            let who = who.map(|(x, y)| (x, y - TILE * ZOOM * 3 / 10));
            if let Some((x, y)) = thing.map(top).or(who) {
                let a = paid_picture(g.n);
                u.draw(&a, x - a.w / 2, y - 20 - AT);
            }
        }
        if let Doing::Asking(id) = doing
            && let Some(v) = guests.iter().find(|v| v.id == id)
        {
            let (x, y) = head(v);
            name(u, x, y - 14, "Visitor", &k);
            mouse(u, x + 3, y + 26);
        }
        if let Some((p, item, tile)) = held_up {
            let aim = shop::Aim {
                hand: shop::Hand {
                    item,
                    turn: 0,
                    moving: None,
                },
                tile,
                can: Ok(()),
            };
            let says = shop::tag(&aim, cfg).into_iter().enumerate();
            let ink = |i: usize| if i == 0 { Ink::Plain } else { Ink::Soft };
            let n = Note::new(None, says.map(|(i, t)| (t, ink(i))).collect(), false);
            let ((x, y), a) = (top(&p), n.paint());
            let y = y - 4 - n.h();
            u.draw(&a, x - a.w / 2, y - AT);
            let more = sim.would_come_for(item, cfg);
            if more > 0 {
                let a = More::new(more, false).paint();
                u.draw(&a, x - a.w / 2, y - 19 - AT);
            }
            mouse(u, x + 6, y + n.h() + 20);
        }
    });
    c
}

/// A day of visitors in a real town.
fn day_out() -> Vec<(&'static str, Canvas)> {
    let (cfg, mut sim) = gather_sample::town();
    let w = sim.world.width();
    let at = |t: u32| Vec2::new((t % w) as f32 + 0.5, (t / w) as f32 + 0.5);
    let step = |sim: &mut SimState, until: &dyn Fn(&SimState) -> bool| {
        for _ in 0..30 * cfg.time.ticks_per_day {
            if until(sim) {
                return;
            }
            sim.step(&cfg);
        }
        panic!("it never came to that");
    };
    let mut out = Vec::new();
    let (all, green) = ((&cfg, Season::Summer), Season::Spring);
    // Somebody has just left something.
    step(&mut sim, &|s| {
        s.visitors.here().len() > 1 && !gifts(s, all.0).is_empty()
    });
    for _ in 0..12 {
        sim.step(&cfg);
    }
    let by = gifts(&sim, &cfg)[0].by;
    let of = |s: &SimState, id: u32| {
        let v = s.visitors.here().iter().find(|v| v.id == id);
        at(v.expect("they are here").tile())
    };
    out.push((
        "visit-9-looks",
        real((&cfg, &sim), all.1, of(&sim, by), Doing::Watching),
    ));
    // The mouse on somebody who is on their way through town.
    let strolls = |s: &SimState| {
        let near = |v: &&terrarium_core::visitors::Visitor| {
            let thing = s.sight_tiles(v.sees, all.0);
            let far = thing.map(|t| at(t[0]).distance(at(v.tile())));
            v.moving() && far.is_some_and(|d| (3.0..6.0).contains(&d))
        };
        s.visitors.here().iter().find(near).map(|v| v.id)
    };
    step(&mut sim, &|s| strolls(s).is_some());
    let id = strolls(&sim).expect("somebody does");
    out.push((
        "visit-10-asks",
        real((&cfg, &sim), all.1, of(&sim, id), Doing::Asking(id)),
    ));
    // Something they have not seen here, and one more lamp.
    for (name, key) in [("visit-11-more", "oak"), ("visit-12-no-more", "lamp")] {
        let item = cfg.catalog.things.iter().find(|t| t.key == key);
        let item = item.expect("it is for sale").id;
        let fire = sim.camp.tile;
        let mut near: Vec<u32> = (0..8 * w).map(|k| fire + 3 * w - w / 2 + k).collect();
        near.sort_by_key(|&t| (t % w).abs_diff(fire % w) + (t / w).abs_diff(fire / w));
        let free = near
            .into_iter()
            .find(|&t| sim.can_place(item, t, 0, None, &cfg).is_ok());
        let tile = free.expect("there is room");
        out.push((
            name,
            real((&cfg, &sim), all.1, at(tile), Doing::Holding(item, tile)),
        ));
    }
    let fair = |s: &SimState| {
        let on = s.gather.now().is_some_and(|g| g.kind == Kind::Market);
        let looks = s.visitors.here().iter();
        let here = looks
            .filter(|v| v.sees == Sees::Fair && !v.moving())
            .count();
        on && here >= 4
    };
    step(&mut sim, &fair);
    let g = sim.gather.now().expect("it is on").tile;
    out.push((
        "visit-13-market",
        real((&cfg, &sim), green, at(g), Doing::Watching),
    ));
    out
}

pub fn all() -> Vec<(String, Canvas)> {
    let lamps = [
        (24, 84),
        (46, 96),
        (128, 118),
        (196, 70),
        (240, 128),
        (296, 120),
    ];
    [
        ("visit-0-parts", parts()),
        ("visit-1-comes", comes()),
        ("visit-2-looks", looks()),
        ("visit-3-asks", asks()),
        ("visit-4-draws", draws(Item::Swing, (188, 138), 180, 1, &[])),
        (
            "visit-5-draws-nobody",
            draws(Item::Lamp, (194, 134), 90, 0, &lamps),
        ),
        ("visit-6-market", market()),
        ("visit-7-goes", goes()),
        ("visit-8-winter", winter()),
    ]
    .into_iter()
    .chain(day_out())
    .map(|(name, c)| (name.to_string(), c))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_of_the_visitors_draws() {
        for (name, c) in all() {
            assert!(c.w == 1280 && c.h >= 720, "{name}: {} x {}", c.w, c.h);
            assert!(c.rgba().chunks(4).all(|p| p[3] == 255), "{name} has holes");
        }
    }
}
