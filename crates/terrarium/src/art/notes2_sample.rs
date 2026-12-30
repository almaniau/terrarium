//! Field notes, step N2, drawn without a window for approval: the five of the
//! warm months, a shower, a summer night, and what a finished page brings.

use terrarium_core::time::Season;

use super::book::View;
use super::canvas::{Canvas, hex};
use super::decor::Item;
use super::kit::Species;
use super::light::{self, Area, Sky};
use super::notes::{self, Page, Wild, busy, mirrored, picture, tree};
use super::notes_sample::{DAY, LAWN, SHORE, book_stand, draws, page, put};
use super::preview::Light;
use super::sprigs_sample::{Folk, Stage, ZOOM, bars, folk, home, mouse, name, over};
use super::trouble;
use super::ui_kit::{self as ui};
use super::visit_sample::{guest, loves, sign};
use super::visitor::Kit;
use crate::render::light::{self as game, Source};

const NEW: [(Wild, &str); 5] = [
    (Wild::Frog, "Frog"),
    (Wild::Hedgehog, "Hedgehog"),
    (Wild::Snail, "Snail"),
    (Wild::Moth, "Moth"),
    (Wild::Bat, "Bat"),
];

fn second(w: Wild) -> Canvas {
    busy(w).unwrap_or_else(|| picture(w))
}

/// Each at rest, and below it the other thing it does.
fn parts() -> Canvas {
    let k = ui::skin(false);
    let mut u = Canvas::filled(320, 180, hex(0x86b96a));
    for (i, (w, s)) in (0..).zip(NEW) {
        let x = 34 + i * 63;
        for (a, foot) in [(picture(w), 58), (second(w), 118)] {
            let a = a.scaled(3);
            u.oval_a(x, foot, a.w / 3, 3, hex(0x283e48), 0.2);
            u.draw(&a, x - a.w / 2, foot - a.h);
        }
        name(&mut u, x, 136, s, &k);
    }
    u.scaled(4)
}

fn hold_pad(c: &mut Canvas, at: (i32, i32), left: bool) {
    let a = if left {
        notes::pad()
    } else {
        mirrored(&notes::pad())
    };
    let (z, (x, y)) = (ZOOM + 1, notes::pad_at(left));
    c.draw(&a.scaled(z), at.0 * ZOOM + x * z, at.1 * ZOOM + y * z);
}

/// A shower in spring: the frog calls from its leaf, the snail is out by the
/// trees, and whoever came across the frog draws it.
fn shower() -> Canvas {
    let mut s = Stage::new(&SHORE, Season::Spring);
    for (what, seed, at) in [
        (Species::Birch, 4, (30, 66)),
        (Species::Oak, 8, (62, 52)),
        (Species::Pine, 2, (292, 30)),
        (Species::Oak, 9, (262, 172)),
    ] {
        tree(&mut s, what, Season::Spring, seed, at);
    }
    let leaf = notes::lily();
    s.ground.draw(&leaf, 206 - leaf.w / 2, 115);
    let a = second(Wild::Frog);
    s.things.push((120, a.clone(), (206 - a.w / 2, 120 - a.h)));
    s.ground.oval_a(84, 84, 4, 1, hex(0x283e48), 0.25);
    put(&mut s, Wild::Snail, (84, 85));
    s.folk = vec![
        draws((160, 146), "bookish", 5, false),
        Folk {
            view: View::Side,
            leg: 1,
            ..folk((60, 122), "sporty", 6)
        },
    ];
    let mut c = s.render(Light::Day).crop(0, 0, 1280, 720);
    hold_pad(&mut c, (160, 146), false);
    c.multiply(hex(0xc4cfe0));
    trouble::rain(&mut c, ZOOM, 0.3, (0, 0), |_, _| false);
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        bars(u, &k);
        name(u, 412, 180, "Frog", &k);
        mouse(u, 424, 226);
    });
    c
}

/// Moths around a lamp, bats over the grass, and a hedgehog by the trees.
fn summer_night() -> Canvas {
    let mut s = Stage::new(&LAWN, Season::Summer);
    s.dwelling(home(0, 0), (52, 58));
    s.decor(Item::Lamp, 0, (170, 104));
    s.decor(Item::Bench, 0, (206, 104));
    book_stand(&mut s, (120, 88));
    for (what, seed, at) in [
        (Species::Oak, 2, (286, 92)),
        (Species::Pine, 1, (308, 120)),
        (Species::Birch, 4, (262, 70)),
    ] {
        tree(&mut s, what, Season::Summer, seed, at);
    }
    s.ground.oval_a(244, 126, 5, 1, hex(0x283e48), 0.25);
    let flying = [
        (picture(Wild::Moth), (160, 66)),
        (second(Wild::Moth), (184, 74)),
        (picture(Wild::Bat), (216, 40)),
        (second(Wild::Bat), (112, 34)),
    ];
    let at = (214, 138);
    s.folk = vec![
        draws(at, "gentle", 3, false),
        folk((148, 128), "dreamy", 21),
    ];
    let sources: Vec<Source> = s
        .lights
        .iter()
        .map(|&(x, y, r)| Source {
            at: (x as f32, y as f32),
            size: r as f32,
            fire: false,
            on: 1.0,
        })
        .collect();
    let feet = s.folk.iter();
    let posts: Vec<light::Post> = feet
        .map(|f| ((f.at.0 as f32, f.at.1 as f32), 3.0))
        .collect();
    let mut c = s.render(Light::Day).crop(0, 0, 1280, 720);
    hold_pad(&mut c, at, false);
    // The light of the game at half past ten.
    let (sky, lamps) = (Sky::at(1350), game::lamps(&[], &sources, 1.0));
    let area = Area {
        x: 0,
        y: 0,
        w: 320,
        h: 180,
        step: 1,
    };
    let f = light::field(area, &sky, &lamps, &posts);
    for y in 0..c.h {
        for x in 0..c.w {
            let l = f[(y / ZOOM * area.w + x / ZOOM) as usize];
            let own = c.rgb(x, y);
            let lit = |k: usize| f32::from(own[k]) / 255.0 * l[k] + sky.haze[k];
            c.put(
                x,
                y,
                [0, 1, 2].map(|k| (lit(k).clamp(0.0, 1.0) * 255.0).round() as u8),
            );
        }
    }
    for ((x, y), reach, color, strong) in game::shine(&[], &sources) {
        let z = ZOOM as f32;
        c.glow(
            (x * z) as i32,
            (y * z) as i32,
            (reach * z) as i32,
            color,
            strong,
        );
    }
    // What is about at night is a little brighter than the land, to be seen.
    let mut wild = flying.to_vec();
    wild.push((picture(Wild::Hedgehog), (244, 127)));
    for (mut a, (x, y)) in wild {
        a.multiply(hex(0xb4b0d0));
        let (x, y) = ((x - a.w / 2) * ZOOM, (y - a.h) * ZOOM);
        c.draw(&a.scaled(ZOOM), x, y);
    }
    let k = ui::skin(true);
    over(&mut c, 0, 0, 640, 360, |u| {
        bars(u, &k);
        name(u, 488, 206, "Hedgehog", &k);
        mouse(u, 502, 252);
    });
    c
}

/// Everything on the page is in color, and its ribbon has a star.
fn finished() -> Canvas {
    let all: Vec<Wild> = notes::on_page(Page::Water).iter().map(|x| x.0).collect();
    let mut c = page(DAY, Page::Water, &all, None, Some(Wild::Frog));
    let book = ((640 - notes::BOOK.0) / 2, 38);
    let done = [false, true, false, false];
    over(&mut c, 0, 0, 640, 360, |u| {
        notes::stars(u, book, Page::Water, done);
    });
    c
}

/// People come over to see the book, one more for each finished page.
fn admired() -> Canvas {
    let mut s = Stage::new(&LAWN, Season::Summer);
    s.dwelling(home(0, 0), (52, 58));
    s.dwelling(home(2, 2), (262, 56));
    s.decor(Item::Birch, 0, (304, 78));
    s.decor(Item::FlowerBed, 0, (96, 88));
    s.decor(Item::FlowerBed, 1, (218, 88));
    book_stand(&mut s, (158, 96));
    s.folk = vec![
        loves(guest((132, 106), Kit::Boater, 1, View::Side)),
        guest((158, 134), Kit::Sunhat, 0, View::Back),
        Folk {
            left: true,
            ..guest((180, 110), Kit::Pinwheel, 3, View::Side)
        },
        Folk {
            view: View::Side,
            left: true,
            leg: 1,
            ..guest((240, 138), Kit::Parasol, 2, View::Side)
        },
        folk((84, 142), "bookish", 5),
    ];
    let mut c = s.render(Light::Day).crop(0, 0, 1280, 720);
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| sign(u, 4, &k));
    c
}

pub fn all() -> Vec<(String, Canvas)> {
    [
        ("notes2-1-parts", parts()),
        ("notes2-2-shower", shower()),
        ("notes2-3-night", summer_night()),
        ("notes2-4-page", finished()),
        ("notes2-5-visitors", admired()),
    ]
    .into_iter()
    .map(|(name, c)| (name.to_string(), c))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_of_the_warm_months_draws() {
        for (name, c) in all() {
            assert!(c.w == 1280 && c.h == 720, "{name}: {} x {}", c.w, c.h);
            assert!(c.rgba().chunks(4).all(|p| p[3] == 255), "{name} has holes");
        }
    }

    #[test]
    fn both_pictures_of_an_animal_are_as_big() {
        for (w, _) in NEW {
            let (a, b) = (picture(w), second(w));
            assert_eq!((a.w, a.h), (b.w, b.h), "{w:?}");
            assert_ne!(a, b, "{w:?}");
        }
    }
}
