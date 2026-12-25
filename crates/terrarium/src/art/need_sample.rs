//! What the town needs (S5), drawn without a window for approval before any
//! of it goes into the game: how each need shows, and what helps.

use terrarium_core::camp::BuildingKind;
use terrarium_core::time::Season;

use super::acts::{Emote, Prop};
use super::book::View;
use super::buildings;
use super::canvas::Canvas;
use super::decor::Item;
use super::gather;
use super::homes::{self, Home, Warmth};
use super::kit::TILE;
use super::preview::Light;
use super::sprigs_sample::{
    Folk, SHELF, Stage, ZOOM, bars, folk, ghost, home, models, mouse, name, over, shelf, stands,
    tag, token,
};
use super::trouble::{self, Need};
use super::ui_kit::{self as ui, Icon, Press, Skin};

const ROWS: [&str; 12] = [
    "....................",
    "..,.................",
    "................,,..",
    "....................",
    "....................",
    "..............,.....",
    "====================",
    "====================",
    "....................",
    ".,..................",
    "....................",
    ".....,..........,...",
];

/// Fields around a barn.
const FARM: [&str; 12] = [
    "....................",
    "..,.................",
    "................,,..",
    "....::::............",
    "....::::............",
    "....::::......,.....",
    "....::::............",
    ".,..................",
    "====================",
    "====================",
    "....................",
    ".....,..........,...",
];

fn icon(n: Need) -> Canvas {
    let of = |i: Icon| {
        let (w, h) = ui::icon_size(i);
        let mut c = Canvas::new(w, h);
        ui::icon(&mut c, i, 0, 0);
        c
    };
    match n {
        Need::Cold => trouble::frost(),
        Need::Dry => trouble::wilted(),
        Need::Leak => trouble::leak(),
        Need::Crowded => of(Icon::Bed),
        Need::Low => of(Icon::Low),
    }
}

/// The town's sign, with a small picture of what the town needs.
fn sign(u: &mut Canvas, n: Option<Need>, k: &Skin) {
    bars(u, k);
    if let Some(n) = n {
        let a = icon(n);
        u.draw(&a, 96, 40 - a.h / 2);
    }
}

fn shot(s: Stage, light: Light, paint: impl FnOnce(&mut Canvas, &Skin)) -> Canvas {
    let mut c = s.render(light).crop(0, 0, 1280, 720);
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| paint(u, &k));
    c
}

fn going(f: Folk, left: bool, leg: usize) -> Folk {
    Folk {
        left,
        leg,
        view: View::Side,
        ..f
    }
}

/// `art` over somebody whose feet are at `at`, in interface pixels.
fn thinks(u: &mut Canvas, at: (i32, i32), i: Icon) {
    let a = gather::mark(i).scaled(2);
    u.draw(&a, at.0 * 2 - a.w / 2, at.1 * 2 - 48 - a.h);
}

/// The light around what was clicked.
fn lit(s: &mut Stage, h: Home, season: Season, at: (i32, i32)) {
    let a = homes::look(h, season);
    let corner = (at.0 - a.foot.0 - homes::RIM, at.1 - a.foot.1 - homes::RIM);
    s.things.push((at.1 - 1, homes::rim(&a.canvas), corner));
}

/// What stands around a home that was clicked: `on` is what the mouse is on,
/// with its name and price. A leaking roof has one button more.
fn tended(
    u: &mut Canvas,
    foot: (i32, i32),
    (beds, leaks): (i32, bool),
    (on, says, cost): (&str, &str, u32),
    k: &Skin,
) {
    let (fx, fy) = (foot.0 * 2, foot.1 * 2);
    for (what, x, y, i) in [
        ("bigger", -62, -40, Icon::Bed),
        ("hearth", -62, -6, Icon::Hearth),
        ("garden", 62, -40, Icon::Sprout),
        ("brush", 62, -6, Icon::Brush),
    ] {
        token(u, fx + x, fy + y, i, on == what, k);
        if on == what {
            name(u, fx + x - 66, fy + y - 16, says, k);
            tag(u, fx + x - 66, fy + y, cost, k);
            mouse(u, fx + x + 2, fy + y + 2);
        }
    }
    if leaks {
        let (x, y) = (fx - 62, fy - 74);
        let p = if on == "mend" {
            Press::Hover
        } else {
            Press::Normal
        };
        ui::knob(u, x - 13, y - 13, k, p);
        let a = trouble::hammer();
        u.draw(&a, x - a.w / 2, y - 1 - a.h / 2);
        if on == "mend" {
            name(u, x - 66, y - 16, says, k);
            tag(u, x - 66, y, cost, k);
            mouse(u, x + 2, y + 2);
        }
    }
    let (w, _) = ui::icon_size(Icon::Bed);
    for i in 0..beds {
        ui::icon(u, Icon::Bed, fx - beds * 9 + i * 18 + (18 - w) / 2, fy + 4);
    }
}

fn cold(warmth: Warmth) -> Home {
    Home {
        warmth,
        ..home(0, 0)
    }
}

fn winter() -> Stage {
    let mut s = Stage::new(&ROWS, Season::Winter);
    s.dwelling(
        Home {
            warmth: Warmth::Hearth,
            ..home(1, 2)
        },
        (264, 86),
    );
    s.decor(Item::Pine, 0, (36, 84));
    s.decor(Item::Pine, 0, (300, 66));
    s.stand(buildings::bake_campfire(1), (8, 14), (214, 150));
    s
}

/// A home without a fireplace, in the cold months.
fn cold_home() -> Canvas {
    let mut s = winter();
    s.home(cold(Warmth::Cold), (150, 86));
    s.folk = vec![
        folk((186, 96), "gentle", 3),
        going(folk((60, 116), "sporty", 6), false, 1),
        folk((236, 152), "gruff", 2),
    ];
    shot(s, Light::Day, |u, k| {
        sign(u, Some(Need::Cold), k);
        thinks(u, (186, 96), Icon::Hearth);
        name(u, 300, 182, Need::Cold.name(), k);
        mouse(u, 302, 148);
    })
}

/// Clicked, with the mouse on the fireplace: warm at once.
fn warmed() -> Canvas {
    let mut s = winter();
    lit(&mut s, cold(Warmth::Hearth), Season::Winter, (150, 86));
    s.home(cold(Warmth::Hearth), (150, 86));
    s.folk = vec![
        folk((214, 98), "gentle", 3),
        going(folk((60, 116), "sporty", 6), false, 1),
    ];
    shot(s, Light::Day, |u, k| {
        sign(u, Some(Need::Cold), k);
        tended(u, (150, 86), (2, false), ("hearth", "Fireplace", 90), k);
    })
}

/// The field around the barn: dry, or watered by a well that is not there yet.
fn field(s: &mut Stage, dry: bool) {
    // A little more each way for the uneven edge, but none of the road.
    let (x, y) = (3 * TILE, 2 * TILE);
    let mut a = s.ground.crop(x, y, 6 * TILE, 5 * TILE + TILE / 2);
    for i in 0..36 {
        trouble::shoots(&mut a, (i % 6 * TILE, i / 6 * TILE), dry);
    }
    s.lay(&a, x, y);
    s.built(BuildingKind::Farm, (96, 96));
}

fn summer() -> Stage {
    let mut s = Stage::new(&FARM, Season::Summer);
    s.dwelling(home(2, 1), (272, 70));
    s.decor(Item::Oak, 0, (26, 74));
    s.decor(Item::Birch, 0, (306, 118));
    s
}

/// A field far from any well, in a dry week.
fn dry_field() -> Canvas {
    let mut s = summer();
    field(&mut s, true);
    s.folk = vec![
        Folk {
            view: View::Front,
            ..folk((146, 108), "bookish", 5)
        },
        going(folk((226, 146), "cheery", 1), true, 2),
    ];
    shot(s, Light::Day, |u, k| {
        sign(u, Some(Need::Dry), k);
        thinks(u, (146, 108), Icon::Water);
        name(u, 196, 230, Need::Dry.name(), k);
        mouse(u, 196, 206);
    })
}

/// A well in hand: what it would water is green already.
fn watered() -> Canvas {
    let mut s = summer();
    field(&mut s, false);
    let a = buildings::bake(BuildingKind::Well, Season::Summer, true);
    ghost(&mut s, &a.canvas, a.foot, (176, 92), 0.85);
    s.folk = vec![going(folk((226, 146), "cheery", 1), true, 2)];
    shot(s, Light::Day, |u, k| {
        sign(u, Some(Need::Dry), k);
        models(u, 2, k);
        mouse(u, 356, 172);
    })
}

fn autumn() -> Stage {
    let mut s = Stage::new(&ROWS, Season::Autumn);
    s.dwelling(home(4, 3), (264, 86));
    s.decor(Item::Oak, 0, (36, 84));
    s.decor(Item::Birch, 0, (302, 66));
    s
}

/// The night before a roof leaks.
fn storm() -> Canvas {
    let mut s = autumn();
    s.home(home(0, 0), (150, 86));
    let mut c = s.render(Light::Night).crop(0, 0, 1280, 720);
    trouble::rain(&mut c, ZOOM);
    let k = ui::skin(true);
    over(&mut c, 0, 0, 640, 360, |u| sign(u, None, &k));
    c
}

fn leaky() -> Home {
    Home {
        leaks: true,
        ..home(0, 0)
    }
}

/// The morning after, clicked, with the mouse on the hammer.
fn leak() -> Canvas {
    let mut s = autumn();
    lit(&mut s, leaky(), Season::Autumn, (150, 86));
    s.home(leaky(), (150, 86));
    s.folk = vec![
        folk((214, 98), "gentle", 3),
        going(folk((60, 116), "sporty", 6), false, 1),
    ];
    shot(s, Light::Day, |u, k| {
        sign(u, Some(Need::Leak), k);
        tended(u, (150, 86), (2, true), ("mend", "Mend roof", 30), k);
    })
}

/// Left alone, they mend it themselves in a few days.
fn mending() -> Canvas {
    let mut s = autumn();
    s.home(leaky(), (150, 86));
    let a = trouble::ladder(30);
    s.things.push((87, a, (134, 58)));
    s.folk = vec![
        Folk {
            view: View::Side,
            tool: Some((Prop::Hammer, 0)),
            ..folk((126, 94), "gruff", 2)
        },
        going(folk((236, 118), "cheery", 1), true, 2),
    ];
    shot(s, Light::Day, |u, k| {
        sign(u, Some(Need::Leak), k);
        name(u, 78, 56, Need::Leak.name(), k);
        mouse(u, 106, 46);
    })
}

/// More people than beds: somebody sleeps by the wall.
fn crowded(bigger: bool) -> Canvas {
    let mut s = Stage::new(&ROWS, Season::Spring);
    s.dwelling(home(3, 4), (272, 86));
    s.decor(Item::Oak, 0, (30, 84));
    let h = Home {
        big: bigger,
        ..home(0, 0)
    };
    if bigger {
        lit(&mut s, h, Season::Spring, (150, 86));
    }
    s.home(h, (150, 86));
    s.folk = vec![going(folk((60, 116), "sporty", 6), false, 1)];
    if bigger {
        s.folk.push(folk((222, 98), "dreamy", 4));
    } else {
        s.folk.push(Folk {
            seated: true,
            ..folk((184, 90), "dreamy", 4)
        });
    }
    shot(s, Light::Day, |u, k| {
        sign(u, Some(Need::Crowded), k);
        if bigger {
            tended(u, (150, 86), (4, false), ("bigger", "Bigger home", 180), k);
        } else {
            thinks(u, (184, 98), Icon::Bed);
            name(u, 368, 80, Need::Crowded.name(), k);
            mouse(u, 370, 128);
        }
    })
}

/// A long quiet while: a cloud of their own over some of them.
fn low(feast: bool) -> Canvas {
    let mut s = Stage::new(&ROWS, Season::Summer);
    s.dwelling(home(2, 0), (40, 86));
    s.dwelling(home(1, 2), (286, 86));
    let up = |e| if feast { Some(e) } else { None };
    s.folk = vec![
        Folk {
            emote: up(Emote::Heart),
            ..folk((92, 100), "bookish", 5)
        },
        Folk {
            emote: up(Emote::Note),
            ..going(folk((250, 122), "gruff", 2), true, 1)
        },
        Folk {
            emote: up(Emote::Heart),
            ..folk((214, 146), "gentle", 3)
        },
        going(folk((66, 122), "sporty", 6), false, 1),
    ];
    if feast {
        let a = gather::feast_table(5);
        let foot = (a.w / 2, a.h - 1);
        ghost(&mut s, &a, foot, (160, 90), 0.8);
    }
    shot(s, Light::Day, |u, k| {
        sign(u, Some(Need::Low), k);
        if feast {
            shelf(u, 204, k);
            let table = gather::feast_table(3);
            for (i, (a, cost)) in [
                (table, 150),
                (gather::puppets().scaled(2), 250),
                (gather::rockets(), 400),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 252 + i as i32 * 68;
                stands(u, &a, x, if i == 0 { 6 } else { 0 });
                tag(u, x, SHELF + 11, cost, k);
            }
            name(u, 252, SHELF - 56, "Feast", k);
            mouse(u, 254, SHELF - 10);
        } else {
            for (x, y) in [(92, 100), (250, 122), (214, 146)] {
                let a = icon(Need::Low).scaled(2);
                u.draw(&a, x * 2 - a.w / 2, y * 2 - 50 - a.h);
            }
            name(u, 184, 116, Need::Low.name(), k);
            mouse(u, 186, 146);
        }
    })
}

/// The small pictures on the sign, large, and a hammer.
fn parts() -> Canvas {
    let k = ui::skin(false);
    let mut u = Canvas::filled(320, 180, k.wood[1]);
    let all = [Need::Cold, Need::Dry, Need::Leak, Need::Crowded, Need::Low];
    for (i, n) in all.into_iter().enumerate() {
        let x = 34 + i as i32 * 63;
        let a = icon(n).scaled(2);
        u.draw(&a, x - a.w / 2, 60 - a.h / 2);
        name(&mut u, x, 84, n.name(), &k);
    }
    let a = trouble::hammer().scaled(2);
    u.draw(&a, 160 - a.w / 2, 124);
    u.scaled(4)
}

pub fn all() -> Vec<(String, Canvas)> {
    [
        ("need-0-parts", parts()),
        ("need-1-cold", cold_home()),
        ("need-2-fireplace", warmed()),
        ("need-3-dry", dry_field()),
        ("need-4-well", watered()),
        ("need-5-storm", storm()),
        ("need-6-leak", leak()),
        ("need-7-mending", mending()),
        ("need-8-no-bed", crowded(false)),
        ("need-9-bigger", crowded(true)),
        ("need-10-low", low(false)),
        ("need-11-feast", low(true)),
    ]
    .into_iter()
    .map(|(name, c)| (name.to_string(), c))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_of_the_needs_draws() {
        for (name, c) in all() {
            assert!(c.w == 1280 && c.h == 720, "{name}: {} x {}", c.w, c.h);
            assert!(c.rgba().chunks(4).all(|p| p[3] == 255), "{name} has holes");
        }
    }
}
