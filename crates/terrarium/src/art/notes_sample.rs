//! Field notes (L1), drawn without a window, as they were approved: the new animals, the book and its stand, and
//! somebody drawing what they came across.

use macroquad::math::vec2;
use terrarium_core::neighbors::Personality;
use terrarium_core::notes::Sight;
use terrarium_core::time::{Hemisphere, Season, WorldClock, days_from_civil};
use terrarium_core::{SimConfig, SimState};

use super::acts::Emote;
use super::book::View;
use super::canvas::{Canvas, hex};
use super::decor::{self, Dress, Item};
use super::kit::Species;
use super::notes::{self, Page, Wild, label, label_w, mirrored, picture, stand, tree};
use super::preview::Light;
use super::sprigs_sample::{Folk, Stage, ZOOM, bars, folk, home, mouse, name, over};
use super::ui_kit::{self as ui, Skin};
use crate::fieldbook;
use crate::hud::AT;
use crate::render::paint::Painter;
use crate::render::sights;

pub(super) fn put(s: &mut Stage, what: Wild, at: (i32, i32)) {
    let a = picture(what);
    s.things
        .push((at.1, a.clone(), (at.0 - a.w / 2, at.1 - a.h)));
}

pub(super) fn book_stand(s: &mut Stage, at: (i32, i32)) {
    let a = stand();
    s.stand(a.clone(), (a.w / 2, a.h - 1), at);
}

/// Somebody seen from the side, looking at what they draw.
pub(super) fn draws(at: (i32, i32), who: &'static str, id: u32, left: bool) -> Folk {
    Folk {
        view: View::Side,
        left,
        ..folk(at, who, id)
    }
}

pub(super) const LAWN: [&str; 12] = [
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

pub(super) const SHORE: [&str; 12] = [
    "....................",
    "...........ssssss...",
    "........ssss~~~~sss.",
    ".......ss~~~~~~~~~ss",
    ".......s~~~wwwww~~~~",
    ".......s~~wwwwwwww~~",
    ".......ss~~wwwwwww~~",
    "........sss~~~~~~~~~",
    "..........ssss~~~~ss",
    ".,...........sssss..",
    ".,,.................",
    "....................",
];

fn shot(
    s: Stage,
    light: Light,
    hand: Option<((i32, i32), bool)>,
    paint: impl FnOnce(&mut Canvas, &Skin),
) -> Canvas {
    let mut c = s.render(light).crop(0, 0, 1280, 720);
    if let Some((at, left)) = hand {
        let a = if left {
            notes::pad()
        } else {
            mirrored(&notes::pad())
        };
        let (z, (x, y)) = (ZOOM + 1, notes::pad_at(left));
        c.draw(&a.scaled(z), at.0 * ZOOM + x * z, at.1 * ZOOM + y * z);
    }
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| paint(u, &k));
    c
}

/// The new ones and the stand, large.
fn parts() -> Canvas {
    let k = ui::skin(false);
    let mut u = Canvas::filled(320, 180, hex(0x86b96a));
    let row = [
        (Wild::Frog, "Frog"),
        (Wild::Heron, "Heron"),
        (Wild::Squirrel, "Squirrel"),
        (Wild::Hedgehog, "Hedgehog"),
        (Wild::Woodpecker, "Woodpecker"),
        (Wild::Snail, "Snail"),
        (Wild::Fox, "Fox"),
        (Wild::SnowHare, "Snow hare"),
        (Wild::Moth, "Moth"),
        (Wild::Bat, "Bat"),
    ];
    for (i, (w, s)) in row.into_iter().enumerate() {
        let (x, y) = (34 + (i as i32 % 5) * 63, 52 + (i as i32 / 5) * 70);
        let a = picture(w).scaled(2);
        u.oval_a(x, y, a.w / 3, 3, hex(0x283e48), 0.2);
        u.draw(&a, x - a.w / 2, y - a.h);
        name(&mut u, x, y + 5, s, &k);
    }
    let a = stand();
    u.draw(&a, 160 - a.w / 2, 152);
    u.scaled(4)
}

/// Somebody comes across a butterfly by the flowers, and draws it.
fn comes_across() -> Canvas {
    let mut s = Stage::new(&LAWN, Season::Summer);
    s.dwelling(home(0, 0), (52, 58));
    s.dwelling(home(2, 2), (262, 56));
    s.decor(Item::Birch, 0, (304, 78));
    s.decor(Item::FlowerBed, 0, (126, 96));
    s.decor(Item::FlowerBed, 1, (144, 96));
    book_stand(&mut s, (212, 98));
    let a = picture(Wild::SkyButterfly);
    s.things.push((97, a, (128, 74)));
    s.folk = vec![
        draws((100, 106), "bookish", 5, false),
        Folk {
            child: true,
            view: View::Back,
            ..folk((214, 116), "cheery", 9)
        },
        Folk {
            left: true,
            view: View::Side,
            leg: 1,
            ..folk((282, 140), "gruff", 2)
        },
    ];
    shot(s, Light::Day, Some(((100, 106), false)), |u, k| {
        bars(u, k);
        name(u, 266, 122, "Sky butterfly", k);
        mouse(u, 276, 158);
    })
}

/// The town behind the open book, in shade.
fn behind(season: Season, light: Light) -> Canvas {
    let mut s = Stage::new(&LAWN, season);
    s.dwelling(home(0, 0), (52, 58));
    s.dwelling(home(2, 2), (262, 56));
    s.decor(Item::Birch, 0, (304, 78));
    book_stand(&mut s, (212, 98));
    let mut c = s.render(light).crop(0, 0, 1280, 720);
    c.rect_a(0, 0, 1280, 720, hex(0x2c2030), 0.38);
    c
}

/// The book on a page over the town, and what the mouse is on.
pub(super) fn page(
    (season, light): (Season, Light),
    at: Page,
    drawn: &[Wild],
    wanted: Option<Wild>,
    on: Option<Wild>,
) -> Canvas {
    let mut c = behind(season, light);
    let k = ui::skin(false);
    let book = ((640 - notes::BOOK.0) / 2, 38);
    over(&mut c, 0, 0, 640, 360, |u| {
        notes::open_book(u, book, at, drawn, wanted, &k);
        let Some(w) = on else { return };
        let (x, y, ww, h) = notes::spot(w);
        let (x, y) = (book.0 + notes::INSIDE.0 + x, book.1 + notes::INSIDE.1 + y);
        let by = drawn.contains(&w);
        let by = by.then(|| notes::head(Personality::Bookish, 5));
        let left = x + ww / 2 - label_w(w, by.is_some()) / 2;
        label(u, (left, y - 26), w, by.as_ref(), &k);
        mouse(u, x + ww - 8, y + h - 8);
    });
    c
}

const WATER: [Wild; 4] = [Wild::BlueDragonfly, Wild::Crab, Wild::Carp, Wild::Frog];

/// At dawn it stands in the water, and whoever was asked is there.
fn dawn() -> Canvas {
    let mut s = Stage::new(&SHORE, Season::Spring);
    tree(&mut s, Species::Birch, Season::Spring, 4, (30, 66));
    tree(&mut s, Species::Oak, Season::Spring, 8, (62, 52));
    tree(&mut s, Species::Pine, Season::Spring, 2, (292, 30));
    tree(&mut s, Species::Birch, Season::Spring, 9, (262, 172));
    let a = mirrored(&picture(Wild::Heron));
    s.things.push((96, a, (152, 80)));
    s.ground.oval_a(159, 98, 8, 2, hex(0xe8f4ff), 0.5);
    s.folk = vec![Folk {
        emote: Some(Emote::Heart),
        ..draws((112, 126), "dreamy", 21, false)
    }];
    shot(s, Light::Gold, Some(((112, 126), false)), bars)
}

fn snowy(rows: &[&str]) -> Stage {
    let mut s = Stage::new(rows, Season::Winter);
    s.dwelling(home(0, 0), (60, 66));
    s.dwelling(home(0, 0), (252, 60));
    s.decor(Item::Lamp, 0, (110, 84));
    for (what, seed, at) in [
        (Species::Pine, 1, (300, 92)),
        (Species::Oak, 2, (22, 128)),
        (Species::Pine, 5, (44, 150)),
        (Species::Pine, 7, (286, 160)),
    ] {
        tree(&mut s, what, Season::Winter, seed, at);
    }
    s
}

/// A winter morning, with somebody new at the edge of the woods.
fn hare() -> Canvas {
    let mut s = snowy(&LAWN);
    book_stand(&mut s, (206, 92));
    put(&mut s, Wild::SnowHare, (132, 132));
    s.folk = vec![
        draws((172, 142), "gentle", 3, true),
        Folk {
            view: View::Back,
            ..folk((206, 112), "sporty", 6)
        },
    ];
    shot(s, Light::Day, Some(((172, 142), true)), |u, k| {
        bars(u, k);
        name(u, 264, 206, "Snow hare", k);
        mouse(u, 274, 256);
    })
}

/// The lights lie over the snow, and those still up look at them.
fn lights() -> Canvas {
    let mut s = snowy(&LAWN);
    book_stand(&mut s, (206, 92));
    s.folk = vec![
        Folk {
            view: View::Back,
            emote: Some(Emote::Star),
            ..folk((150, 134), "dreamy", 21)
        },
        Folk {
            view: View::Back,
            child: true,
            ..folk((170, 136), "cheery", 9)
        },
        folk((198, 138), "bookish", 5),
    ];
    let mut c = s.render(Light::Night).crop(0, 0, 1280, 720);
    for i in 0..2 {
        c.draw(&notes::curtain(i).scaled(4), 0, 0);
    }
    let k = ui::skin(true);
    over(&mut c, 0, 0, 640, 360, |u| bars(u, &k));
    c
}

pub(super) const DAY: (Season, Light) = (Season::Summer, Light::Day);
const SPRING: (Season, Light) = (Season::Spring, Light::Day);
const AUTUMN: (Season, Light) = (Season::Autumn, Light::Day);
const NIGHT: (Season, Light) = (Season::Winter, Light::Night);

/// The first of each animal that comes in a town in `months`, where it is.
fn met(months: &[u32]) -> Vec<(SimState, Sight, Season)> {
    let cfg = SimConfig::embedded().expect("the data is embedded");
    let cfg = cfg.with_fast_clock();
    let mut out: Vec<(SimState, Sight, Season)> = Vec::new();
    for &month in months {
        let Ok(mut sim) = SimState::new(42, &cfg) else {
            continue;
        };
        let unix = days_from_civil(2026, month, 2) * 86_400 + 8 * 3600;
        sim.clock = WorldClock::starting_at(unix, 0, Hemisphere::North);
        // Something for the moths.
        sim.overseer.grant(5_000, &cfg.economy);
        let lamp = cfg.catalog.things.iter().find(|t| t.key == cfg.notes.lamp);
        let (w, camp) = (sim.world.width(), sim.camp.tile);
        let mut near = (0..12 * w).map(|i| camp + 4 * w + i);
        let _ = lamp.and_then(|l| near.find(|&t| sim.place(l.id, t, 0, &cfg).is_ok()));
        for _ in 0..12_000 * 6 {
            sim.step(&cfg);
            let new = sim.notes.about().iter();
            let new = new.filter(|s| !out.iter().any(|o| o.1.species == s.species));
            let new: Vec<Sight> = new.copied().collect();
            let season = sim.calendar(&cfg).season;
            out.extend(new.into_iter().map(|s| (sim.clone(), s, season)));
        }
    }
    out.retain(|o| o.1.species != Wild::NorthernLights);
    out.sort_by_key(|o| o.1.species);
    out
}

/// Pieces of a real town with what is really there, nine to a picture.
fn in_town() -> Vec<(String, Canvas)> {
    const PIECE: (i32, i32) = (212, 120);
    let cfg = &SimConfig::embedded().expect("the data is embedded");
    let cfg = &cfg.clone().with_fast_clock();
    let k = ui::skin(false);
    let all = met(&[1, 5, 7, 10]);
    let mut out = Vec::new();
    for (n, nine) in all.chunks(9).enumerate() {
        let mut c = Canvas::filled(1280, 720, hex(0x2c2030));
        for (i, (sim, s, season)) in (0..).zip(nine) {
            let paths = vec![false; sim.world.len()];
            let painter = Painter::with_town(*season, Some(sim.camp.tile));
            let foot = sights::place(sim, s).foot * 16.0;
            let (x0, y0) = (foot.x as i32 - PIECE.0 / 2, foot.y as i32 - 70);
            let mut p = painter.paint_window(&sim.world, &paths, x0, y0, PIECE.0, PIECE.1);
            painter.stamp_trees(&mut p, &sim.world, x0, y0);
            let lamp = decor::bake(Item::Lamp, Dress::new(*season));
            let ww = sim.world.width();
            for l in &sim.overseer.placed {
                let (lx, ly) = (
                    (l.tile % ww) as i32 * 16 + 8,
                    (l.tile / ww) as i32 * 16 + 16,
                );
                p.draw(&lamp.canvas, lx - lamp.foot.0 - x0, ly - lamp.foot.1 - y0);
            }
            let (mut a, (x, y)) = sights::picture(sim, s, 3.0, *season);
            if sim.showering(cfg) {
                p.draw(&a, x - x0, y - y0);
                p.multiply(hex(0xc4cfe0));
                super::trouble::rain(&mut p, 1, 0.3, (0, 0), |_, _| false);
            } else if matches!(s.species, Wild::Moth | Wild::Bat | Wild::Hedgehog) {
                p.multiply(hex(0x5a5c94));
                a.multiply(hex(0xb4b0d0));
                p.draw(&a, x - x0, y - y0);
            } else {
                p.draw(&a, x - x0, y - y0);
            }
            name(&mut p, PIECE.0 / 2, 98, notes::name(s.species), &k);
            let at = (i % 3 * 426, i / 3 * 240);
            c.draw(&p.scaled(2), at.0 + 1, at.1);
        }
        out.push((format!("notes-game-{n}"), c));
    }
    out
}

/// The book as the game opens it, after a month with somebody looking for
/// each in turn.
fn in_book() -> Vec<(String, Canvas)> {
    let cfg = SimConfig::embedded().expect("the data is embedded");
    let cfg = cfg.with_fast_clock();
    let Ok(mut sim) = SimState::new(42, &cfg) else {
        return Vec::new();
    };
    sim.step(&cfg);
    sim.overseer.grant(5_000, &cfg.economy);
    let mut things = cfg.catalog.things.iter();
    let stand = things
        .find(|t| t.key == cfg.notes.stand)
        .map_or(0, |t| t.id);
    let (w, camp) = (sim.world.width(), sim.camp.tile);
    let spot = (0..20 * w).map(|i| camp - 10 * w + i);
    let _ = spot
        .into_iter()
        .find_map(|t| sim.place(stand, t, 0, &cfg).ok());
    for _ in 0..30 {
        let mut all = terrarium_core::notes::SPECIES.into_iter();
        let season = sim.calendar(&cfg).season;
        let here = |x: Wild| cfg.notes.def(x).seasons.contains(&season);
        let next = all.find(|&x| sim.notes.entry(x).is_none() && here(x));
        sim.circle(next, &cfg);
        for _ in 0..12_000 {
            sim.step(&cfg);
        }
    }
    sim.circle(Some(Wild::Fox), &cfg);
    let screen = vec2(1280.0, 720.0);
    let shows = [
        (Page::Meadow, Wild::Robin, "a"),
        (Page::Water, Wild::Heron, "b"),
        (Page::Woods, Wild::Fox, "c"),
        (Page::Night, Wild::NorthernLights, "d"),
    ];
    shows
        .into_iter()
        .map(|(page, on, n)| {
            let mut c = behind(Season::Summer, Light::Day);
            let at = fieldbook::middle(on, screen, 2.0);
            over(&mut c, 0, 0, 640, 360, |u| {
                for (a, f) in fieldbook::picture(&sim, page, at, screen, 2.0) {
                    let p = (f.at / 2.0).round();
                    u.draw(&a, p.x as i32 - AT, p.y as i32 - AT);
                }
                mouse(u, (at.x / 2.0) as i32, (at.y / 2.0) as i32);
            });
            (format!("notes-game-book-{n}"), c)
        })
        .collect()
}

/// All of them, and what the game itself makes of a town.
pub fn shots() -> Vec<(String, Canvas)> {
    let mut out = all();
    out.extend(super::notes2_sample::all());
    if std::env::var("TERRARIUM_QUICK").is_err() {
        out.extend(in_town());
        out.extend(in_book());
    }
    out
}

fn all() -> Vec<(String, Canvas)> {
    let ask = Some(Wild::Heron);
    let meadow: Vec<Wild> = notes::on_page(Page::Meadow).iter().map(|x| x.0).collect();
    let woods = [Wild::Squirrel, Wild::Hedgehog, Wild::Snail];
    let night = [Wild::Owl, Wild::Firefly, Wild::Moth, Wild::Bat];
    [
        ("notes-0-parts", parts()),
        ("notes-1-draws", comes_across()),
        (
            "notes-2-book",
            page(DAY, Page::Water, &WATER, None, Some(Wild::Frog)),
        ),
        ("notes-3-circle", page(DAY, Page::Water, &WATER, ask, ask)),
        ("notes-4-dawn", dawn()),
        (
            "notes-5-meadow",
            page(SPRING, Page::Meadow, &meadow, None, Some(Wild::Bluebird)),
        ),
        (
            "notes-6-woods",
            page(AUTUMN, Page::Woods, &woods, Some(Wild::Fox), None),
        ),
        (
            "notes-7-night",
            page(NIGHT, Page::Night, &night, None, Some(Wild::NorthernLights)),
        ),
        ("notes-8-hare", hare()),
        ("notes-9-lights", lights()),
    ]
    .into_iter()
    .map(|(name, c)| (name.to_string(), c))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_of_the_field_notes_draws() {
        for (name, c) in all() {
            assert!(c.w == 1280 && c.h == 720, "{name}: {} x {}", c.w, c.h);
            assert!(c.rgba().chunks(4).all(|p| p[3] == 255), "{name} has holes");
        }
    }
}
