//! The look of the Sprigs rework (S0), drawn without a window for approval
//! before any of it goes into the game: homes, gatherings, needs, and the
//! panels that Sprigs are spent on.

use std::path::Path;

use terrarium_core::camp::BuildingKind;
use terrarium_core::time::Season;

use super::acts::Emote;
use super::book::{self, HEAD_ROWS, Pose, View, WIDTH};
use super::buildings;
use super::canvas::{Canvas, Rgb, hex};
use super::decor::{self, Dress, Item};
use super::gather::{self, Wares};
use super::homes::{self, DOORS, Home, ROOFS, Warmth};
use super::kit::{self, O, TILE, TileMap};
use super::preview::{self, Light};
use super::props;
use super::ui_kit::{self as ui, Icon, LINE, Press, Skin};

const SEED: u64 = 11;
/// Screen pixels an art pixel, and an interface pixel.
const ZOOM: i32 = 4;
const SCALE: i32 = 2;
const SHADOW: Rgb = hex(0x283e48);
const WARM: Rgb = [255, 190, 100];

/// Somebody in a scene: where their feet are, who, and how they stand.
#[derive(Clone, Copy)]
struct Folk {
    at: (i32, i32),
    who: (&'static str, u32),
    view: View,
    leg: usize,
    seated: bool,
    emote: Option<Emote>,
}

fn folk(at: (i32, i32), who: &'static str, id: u32) -> Folk {
    Folk {
        at,
        who: (who, id),
        view: View::Front,
        leg: 0,
        seated: false,
        emote: None,
    }
}

/// A piece of town: the ground, what stands on it, and who is about.
struct Stage {
    ground: Canvas,
    /// Depth, picture, and its top left.
    things: Vec<(i32, Canvas, (i32, i32))>,
    lights: Vec<(i32, i32, i32)>,
    folk: Vec<Folk>,
    season: Season,
}

impl Stage {
    fn new(rows: &[&str], season: Season) -> Stage {
        let flat = "0".repeat(rows[0].len());
        let levels = vec![flat.as_str(); rows.len()];
        let map = TileMap::parse(rows, &levels).expect("the maps below are checked by a test");
        Stage {
            ground: kit::bake_ground(&map, season, SEED),
            things: Vec::new(),
            lights: Vec::new(),
            folk: Vec::new(),
            season,
        }
    }

    /// Something flat on the ground, by its top left.
    fn lay(&mut self, a: &Canvas, x: i32, y: i32) {
        self.ground.draw(a, x, y);
    }

    /// Something standing with its `foot` at (x, y).
    fn stand(&mut self, a: Canvas, foot: (i32, i32), (x, y): (i32, i32)) {
        let half = (a.w / 2 - 2).min(26);
        self.ground.oval_a(x + 2, y - 2, half, 3, SHADOW, 0.22);
        self.things.push((y, a, (x - foot.0, y - foot.1)));
    }

    fn mid(&mut self, a: Canvas, at: (i32, i32)) {
        let foot = (a.w / 2, a.h - 1);
        self.stand(a, foot, at);
    }

    fn home(&mut self, h: Home, at: (i32, i32)) {
        let a = homes::bake(h, self.season);
        for (x, y, r) in a.lights {
            let bright = if h.warmth == Warmth::Hearth { r + 6 } else { r };
            if h.warmth != Warmth::Cold {
                let (x, y) = (at.0 - a.foot.0 + x, at.1 - a.foot.1 + y);
                self.lights.push((x, y, bright));
            }
        }
        self.stand(a.canvas, a.foot, at);
    }

    fn built(&mut self, kind: BuildingKind, at: (i32, i32)) {
        let a = buildings::bake(kind, self.season, true);
        self.stand(a.canvas, a.foot, at);
    }

    fn decor(&mut self, item: Item, turn: u8, at: (i32, i32)) {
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

    fn render(mut self, light: Light) -> Canvas {
        let mut c = self.ground.scaled(ZOOM);
        self.things.sort_by_key(|t| t.0);
        self.folk.sort_by_key(|f| f.at.1);
        let mut waiting = self.folk.iter().peekable();
        for (depth, a, (x, y)) in &self.things {
            while let Some(f) = waiting.next_if(|f| f.at.1 <= *depth) {
                person(&mut c, f);
            }
            c.draw(&a.scaled(ZOOM), x * ZOOM, y * ZOOM);
        }
        waiting.for_each(|f| person(&mut c, f));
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

fn person(c: &mut Canvas, f: &Folk) {
    let book = book::embedded_book();
    let look = book.dressed(book.variant(f.who.0, f.who.1));
    let mut v = Canvas::new(WIDTH, book::HEIGHT);
    let pose = Pose {
        leg: f.leg,
        seated: f.seated,
        view: f.view,
        ..Pose::default()
    };
    look.draw(&mut v, 0, 0, pose);
    let (x, y) = (f.at.0 * ZOOM, f.at.1 * ZOOM);
    c.oval_a(x, y, 24, 6, SHADOW, 0.3);
    let v = v.scaled(ZOOM + 1);
    // Somebody sitting is on the ground, not on their feet.
    let down = if f.seated {
        book::LEG_ROWS * (ZOOM + 1)
    } else {
        0
    };
    let (left, top) = (x - v.w / 2, y - v.h + down);
    c.draw(&v, left, top);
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
fn over(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, paint: impl FnOnce(&mut Canvas)) {
    let mut p = Canvas::new(w, h);
    paint(&mut p);
    c.draw(&p.scaled(SCALE), x, y);
}

/// A caption on paper: a heading, the price, and what it does.
fn caption(c: &mut Canvas, mid: i32, y: i32, head: &str, price: Option<u32>, says: &[&str]) {
    let k = ui::skin(false);
    let tag = price.map(|p| p.to_string()).unwrap_or_default();
    let cost = if price.is_some() {
        22 + ui::width(&tag)
    } else {
        0
    };
    let widest = says.iter().map(|s| ui::width(s)).max().unwrap_or(0);
    let w = (ui::width(head) + cost).max(widest) + 16;
    let h = 17 + LINE * says.len() as i32;
    over(c, mid - w * SCALE / 2, y, w + 3, h + 4, |p| {
        ui::paper(p, 0, 0, w, h, &k);
        let x = ui::text(p, 8, 5, head, k.ink);
        if price.is_some() {
            ui::icon(p, Icon::Sprig, x + 6, 2);
            ui::text(p, x + 20, 5, &tag, k.ink);
        }
        for (i, s) in says.iter().enumerate() {
            ui::text(p, 8, 5 + LINE * (i as i32 + 1), s, k.soft);
        }
    });
}

fn mark(c: &mut Canvas, i: Icon, (x, y): (i32, i32)) {
    let m = gather::mark(i).scaled(SCALE + 1);
    c.draw(&m, x * ZOOM - m.w / 2, y * ZOOM - m.h);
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
    let mut c = s.render(Light::Day);
    let at = |x: i32| x * ZOOM;
    let y = (row + 14) * ZOOM;
    caption(&mut c, at(42), y, "A home today", None, &["Sleeps 2"]);
    caption(&mut c, at(128), y, "Bigger home", Some(180), &["Sleeps 4"]);
    let says = ["Warm in winter:", "lit windows and", "stacked logs"];
    caption(&mut c, at(228), y, "Hearth", Some(90), &says);
    let says = ["A little food,", "and prettier"];
    caption(&mut c, at(326), y, "Garden", Some(60), &says);
    let says = ["Five roofs and five doors, in any mix"];
    caption(&mut c, at(192), 188 * ZOOM, "Colors", Some(20), &says);
    c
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
        seated: true,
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
        seated: true,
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

/// One need, before and after its cure.
fn need(c: &mut Canvas, col: i32, icon: Icon, text: [&str; 4], shows: [Stage; 2], top: i32) {
    let [name, trouble, cure, after] = text;
    for (i, s) in shows.into_iter().enumerate() {
        let pic = s.render(Light::Day);
        let (x, y) = (16 + col * (pic.w + 16), 16 + i as i32 * (pic.h + 108));
        c.rect(x - 4, y - 4, pic.w + 8, pic.h + 8, O);
        c.draw(&pic, x, y);
        let mid = x + pic.w / 2;
        if i == 0 {
            let side = if icon == Icon::Low { 16 } else { 0 };
            mark(c, icon, (mid / ZOOM - side, y / ZOOM + top + 4));
        }
        let (head, says) = [(name, trouble), (cure, after)][i];
        caption(c, mid, y + pic.h + 14, head, None, &[says]);
    }
}

fn needs() -> Canvas {
    const PLOT: [&str; 6] = ["......."; 6];
    let (w, h) = (7 * TILE * ZOOM, 6 * TILE * ZOOM);
    let mut c = Canvas::filled(16 + 5 * (w + 16), 16 + 2 * (h + 108), hex(0x6f8f80));
    let at = (56, 80);
    let house = |h: Home, season| {
        let mut s = Stage::new(&PLOT, season);
        s.home(h, at);
        s
    };
    let warm = |warmth| Home {
        warmth,
        ..Home::default()
    };
    need(
        &mut c,
        0,
        Icon::Cold,
        [
            "Cold home",
            "Sleeps badly, works less",
            "A hearth",
            "Warm all winter",
        ],
        [
            house(warm(Warmth::Cold), Season::Winter),
            house(warm(Warmth::Hearth), Season::Winter),
        ],
        34,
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
    need(
        &mut c,
        1,
        Icon::Dry,
        [
            "Dry field",
            "Gives half the food",
            "A well nearby",
            "Green again",
        ],
        [field(true), field(false)],
        46,
    );
    let leak = Home {
        leaks: true,
        ..Home::default()
    };
    let mended = house(Home::default(), Season::Autumn);
    need(
        &mut c,
        2,
        Icon::Leak,
        [
            "Storm damage",
            "Mended in about 3 days",
            "Mend it today",
            "Good as new",
        ],
        [house(leak, Season::Autumn), mended],
        34,
    );
    let crowd = |big: bool| {
        let mut s = Stage::new(&PLOT, Season::Spring);
        s.home(
            Home {
                big,
                ..Home::default()
            },
            (56, 68),
        );
        s.folk = vec![
            folk((36, 84), "cheery", 1),
            folk((56, 88), "dreamy", 4),
            folk((76, 84), "gentle", 3),
        ];
        s
    };
    need(
        &mut c,
        3,
        Icon::People,
        [
            "Crowded home",
            "No room for children",
            "A bigger home",
            "Room for four",
        ],
        [crowd(false), crowd(true)],
        22,
    );
    let mood = |up: bool| {
        let mut s = Stage::new(&PLOT, Season::Summer);
        s.decor(Item::Oak, 0, (24, 50));
        let e = |a| if up { Some(a) } else { None };
        s.folk = vec![
            Folk {
                emote: e(Emote::Note),
                ..folk((40, 74), "bookish", 5)
            },
            Folk {
                emote: e(Emote::Heart),
                ..folk((74, 78), "gruff", 2)
            },
        ];
        s
    };
    need(
        &mut c,
        4,
        Icon::Low,
        [
            "Low spirits",
            "Slower work",
            "A gathering",
            "Good spirits for 2 days",
        ],
        [mood(false), mood(true)],
        42,
    );
    c
}

// The panels.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Panel {
    Build,
    Place,
    Home,
    Invite,
    Present,
    Gather,
}

const PANELS: [(Panel, &str); 6] = [
    (Panel::Build, "build"),
    (Panel::Place, "place"),
    (Panel::Home, "home"),
    (Panel::Invite, "invite"),
    (Panel::Present, "present"),
    (Panel::Gather, "gather"),
];

fn portrait(c: &mut Canvas, x: i32, y: i32, who: (&str, u32), z: i32) {
    let book = book::embedded_book();
    let look = book.dressed(book.variant(who.0, who.1));
    let (w, h) = (WIDTH + 4, HEAD_ROWS + 5);
    let mut face = Canvas::filled(w, h, hex(0xa9d8ea));
    face.disc(3, h + 3, 7, hex(0x8fc46a));
    face.disc(w - 4, h + 4, 9, hex(0x7ab35a));
    look.draw(&mut face, 2, 2, Pose::default());
    let face = face.scaled(z);
    ui::slab(c, x, y, face.w + 6, face.h + 6, hex(0xfffaeb));
    c.draw(&face, x + 3, y + 3);
}

fn rule(c: &mut Canvas, x: i32, y: i32, w: i32, k: &Skin) {
    for dx in (0..w - 2).step_by(5) {
        c.rect(x + dx, y, 3, 1, k.paper_edge);
    }
}

fn close(c: &mut Canvas, x: i32, y: i32, k: &Skin) {
    ui::button(c, (x, y, 19, 19), k, Press::Normal);
    ui::icon(c, Icon::Close, x + 6, y + 5);
}

/// A button with a word and a price, `w` wide.
fn buy(c: &mut Canvas, (x, y, w): (i32, i32, i32), s: &str, price: u32, k: &Skin, p: Press) {
    ui::button(c, (x, y, w, 20), k, p);
    let tag = price.to_string();
    let wide = ui::width(s) + 21 + ui::width(&tag);
    let x = ui::text(c, x + (w - wide) / 2, y + 6, s, k.ink);
    ui::icon(c, Icon::Sprig, x + 5, y + 3);
    ui::text(c, x + 19, y + 6, &tag, k.ink);
}

fn price(c: &mut Canvas, mid: i32, y: i32, n: u32, k: &Skin) {
    let tag = n.to_string();
    let x = mid - (ui::width(&tag) + 15) / 2;
    ui::icon(c, Icon::Sprig, x, y - 3);
    ui::text(c, x + 15, y, &tag, k.ink);
}

fn bars(c: &mut Canvas, k: &Skin, night: bool, open: Panel) {
    ui::wood(c, 8, 8, 126, 44, k);
    ui::title(c, 18, 14, "Longstead", k.chalk);
    ui::icon(c, Icon::Sprig, 17, 34);
    let x = ui::text(c, 32, 37, "345", k.chalk);
    ui::icon(c, Icon::People, x + 12, 34);
    ui::text(c, x + 27, 37, "13 of 24", k.chalk);
    let mut x = c.w - 35;
    for i in [Icon::Ledger, Icon::Mail, Icon::Shop] {
        ui::knob(c, x, 8, k, Press::Normal);
        ui::icon_mid(c, i, x + 13, 20);
        x -= 33;
    }
    let x = x + 27 - 96;
    ui::wood(c, x, 9, 96, 25, k);
    let (sky, i, time) = if night {
        (hex(0x4a5a94), Icon::Moon, "9:04 PM")
    } else {
        (hex(0x9fd4ee), Icon::Sun, "11:20 AM")
    };
    ui::slab(c, x + 5, 13, 17, 17, sky);
    ui::icon_mid(c, i, x + 13, 21);
    ui::text(c, x + 28, 18, time, k.chalk);
    // The belt: three things to decide, where the five powers were.
    let (bw, gap) = (66, 6);
    let w = 3 * bw + 2 * gap + 16;
    let (x, y) = ((c.w - w) / 2, c.h - 58);
    ui::wood(c, x + w / 2 - 14, y - 10, 28, 18, k);
    ui::icon_faded(c, Icon::Fold, x + w / 2 - 3, y - 6, k.chalk, 1.0);
    ui::wood(c, x, y, w, 52, k);
    for (i, (icon, name, on)) in [
        (
            Icon::Build,
            "Build",
            matches!(open, Panel::Build | Panel::Place),
        ),
        (Icon::Invite, "Invite", open == Panel::Invite),
        (Icon::Gather, "Gather", open == Panel::Gather),
    ]
    .into_iter()
    .enumerate()
    {
        let bx = x + 8 + i as i32 * (bw + gap);
        let dip = ui::button(
            c,
            (bx, y + 6, bw, 40),
            k,
            if on { Press::Down } else { Press::Normal },
        );
        ui::icon_mid(c, icon, bx + bw / 2, y + 18 + dip / 2);
        let tx = bx + (bw - ui::width(name)) / 2;
        ui::text(c, tx, y + 30 + dip / 2, name, k.ink);
        c.rect(bx + 3, y + 3 + dip, 9, 11, O);
        c.rect(bx + 4, y + 4 + dip, 7, 9, k.paper);
        ui::text(c, bx + 6, y + 5 + dip, &(i + 4).to_string(), k.ink);
    }
}

/// A picture on a card, framed and centered at `mid`.
fn framed(c: &mut Canvas, mid: i32, y: i32, (w, h): (i32, i32), a: &Canvas, back: Rgb, k: &Skin) {
    let x = mid - w / 2;
    c.rect(x - 1, y - 1, w + 2, h + 2, k.paper_edge);
    c.rect(x, y, w, h, back);
    let dy = if a.h < h { h - a.h - 2 } else { 0 };
    // Whole when it fits; otherwise its lower middle.
    let src = (a.w.min(w), a.h.min(h));
    let (sx, sy) = ((a.w - src.0) / 2, a.h - src.1);
    c.draw(&a.crop(sx, sy, src.0, src.1), mid - src.0 / 2, y + dy);
}

fn build_menu(c: &mut Canvas, k: &Skin, season: Season) {
    let things: [(&str, u32, Canvas, &str); 5] = [
        (
            "Home",
            120,
            homes::bake(Home::default(), season).canvas,
            "Sleeps 2",
        ),
        (
            "Farm",
            150,
            buildings::bake(BuildingKind::Farm, season, true).canvas,
            "Feeds 5",
        ),
        (
            "Well",
            100,
            buildings::bake(BuildingKind::Well, season, true).canvas,
            "Waters fields",
        ),
        (
            "Storehouse",
            200,
            buildings::bake(BuildingKind::Storehouse, season, true).canvas,
            "Shorter walks",
        ),
        (
            "Move",
            40,
            homes::bake(
                Home {
                    roof: 1,
                    ..Home::default()
                },
                season,
            )
            .canvas,
            "Any building",
        ),
    ];
    let back = kit::palette(season).grass[1];
    let (cw, ch) = (78, 94);
    let w = 5 * (cw + 6) + 18;
    let (x, y) = ((c.w - w) / 2, c.h - 74 - ch - 52);
    ui::paper(c, x, y, w, ch + 48, k);
    ui::title(c, x + 14, y + 8, "What should the town build next?", k.ink);
    close(c, x + w - 25, y + 6, k);
    for (i, (name, cost, art, says)) in things.into_iter().enumerate() {
        let lift = i32::from(i == 0) * 2;
        let (cx, cy) = (x + 12 + i as i32 * (cw + 6), y + 30 - lift);
        ui::paper(c, cx, cy, cw, ch, k);
        framed(c, cx + cw / 2, cy + 6, (60, 46), &art, back, k);
        let mid = |s: &str| cx + (cw - ui::width(s)) / 2;
        ui::text(c, mid(name), cy + 57, name, k.ink);
        ui::text(c, mid(says), cy + 57 + LINE, says, k.soft);
        price(c, cx + cw / 2, cy + 82, cost, k);
    }
    let say = "Click one, then click where it goes. The villagers build it.";
    ui::text(c, x + 14, y + ch + 34, say, k.soft);
}

fn home_panel(c: &mut Canvas, k: &Skin, season: Season) {
    let (w, h) = (196, 214);
    let shown = Home {
        warmth: if season == Season::Winter {
            Warmth::Cold
        } else {
            Warmth::Plain
        },
        ..Home::default()
    };
    let (x, y) = (c.w - w - 8, 44);
    ui::paper(c, x, y, w, h, k);
    let a = homes::bake(shown, season).canvas;
    framed(
        c,
        x + 38,
        y + 10,
        (54, 48),
        &a,
        kit::palette(season).grass[1],
        k,
    );
    ui::title(c, x + 74, y + 13, "Home 3", k.ink);
    ui::text(c, x + 74, y + 34, "Wren and Alder", k.soft);
    if season == Season::Winter {
        ui::icon(c, Icon::Cold, x + 74, y + 45);
        ui::text(c, x + 88, y + 46, "Cold at night", hex(0xa83a3c));
    } else {
        ui::text(c, x + 74, y + 46, "Sleeps 2", k.soft);
    }
    close(c, x + w - 24, y + 5, k);
    rule(c, x + 10, y + 66, w - 20, k);
    for (i, (icon, name, says, cost)) in [
        (Icon::Shelter, "Bigger home", "Sleeps 4", 180),
        (Icon::Hearth, "Hearth", "Warm in winter", 90),
        (Icon::Flowers, "Garden", "A little food", 60),
    ]
    .into_iter()
    .enumerate()
    {
        let ry = y + 73 + i as i32 * 27;
        ui::icon_mid(c, icon, x + 18, ry + 10);
        ui::text(c, x + 32, ry + 1, name, k.ink);
        ui::text(c, x + 32, ry + 1 + LINE, says, k.soft);
        let p = if i == 1 { Press::Hover } else { Press::Normal };
        buy(c, (x + w - 64, ry, 54), "", cost, k, p);
    }
    rule(c, x + 10, y + 155, w - 20, k);
    let mut row = |ry: i32, name: &str, cols: [Rgb; 5]| {
        ui::text(c, x + 12, ry + 4, name, k.ink);
        for (i, col) in cols.into_iter().enumerate() {
            let sx = x + 44 + i as i32 * 19;
            if i == 0 {
                ui::slab(c, sx - 2, ry - 2, 19, 19, k.chalk);
            }
            ui::slab(c, sx, ry, 15, 15, col);
        }
    };
    row(y + 163, "Roof", ROOFS.map(|r| r[1]));
    row(y + 184, "Door", DOORS.map(|d| d[0]));
    price(c, x + w - 26, y + 178, 20, k);
}

struct Card {
    who: (&'static str, u32),
    name: &'static str,
    about: &'static str,
    likes: [(Icon, &'static str); 2],
    says: &'static str,
}

/// A postcard's stamp, with toothed edges.
fn stamp(c: &mut Canvas, x: i32, y: i32, i: Icon, k: &Skin) {
    c.rect(x, y, 24, 26, k.paper_edge);
    c.rect(x + 1, y + 1, 22, 24, hex(0xfffaeb));
    for d in (0..26).step_by(3) {
        c.put(x + d.min(23), y, k.paper);
        c.put(x + d.min(23), y + 25, k.paper);
        c.put(x, y + d, k.paper);
        c.put(x + 23, y + d, k.paper);
    }
    c.rect(x + 3, y + 3, 18, 20, hex(0x9fd4ee));
    ui::icon_mid(c, i, x + 12, y + 13);
}

fn postcards(c: &mut Canvas, k: &Skin) {
    let (cw, ch) = (238, 128);
    let w = 2 * cw + 38;
    let (x, y) = ((c.w - w) / 2, 58);
    ui::paper(c, x, y, w, ch + 60, k);
    ui::title(c, x + 14, y + 8, "Two people would like to move in", k.ink);
    close(c, x + w - 25, y + 6, k);
    for (i, p) in [
        Card {
            who: ("dreamy", 21),
            name: "Marlow",
            about: "Dreamy, night owl",
            likes: [(Icon::Book, "Books"), (Icon::Treat, "Treats")],
            says: "I draw maps of places I have only heard about. Is there a window that faces the sea?",
        },
        Card {
            who: ("sporty", 34),
            name: "Tansy",
            about: "Sporty, hard worker",
            likes: [(Icon::Flowers, "Flowers"), (Icon::Tools, "Tools")],
            says: "I can carry two logs at once, and I am always up before the birds. Need a hand?",
        },
    ]
    .into_iter()
    .enumerate()
    {
        let (cx, cy) = (x + 14 + i as i32 * (cw + 10), y + 32);
        ui::paper(c, cx, cy, cw, ch, k);
        portrait(c, cx + 8, cy + 8, p.who, 3);
        stamp(c, cx + cw - 32, cy + 8, [Icon::Forest, Icon::Land][i], k);
        ui::title(c, cx + 76, cy + 10, p.name, k.ink);
        ui::text(c, cx + 76, cy + 30, p.about, k.soft);
        ui::text(c, cx + 76, cy + 47, "Likes", k.soft);
        let mut lx = cx + 104;
        for (icon, s) in p.likes {
            ui::icon_mid(c, icon, lx + 5, cy + 51);
            lx = ui::text(c, lx + 15, cy + 47, s, k.ink) + 8;
        }
        rule(c, cx + 10, cy + 74, cw - 20, k);
        for (n, l) in ui::wrap(p.says, cw - 24).iter().enumerate() {
            ui::text(c, cx + 12, cy + 81 + n as i32 * LINE, l, k.ink);
        }
        let hover = if i == 1 { Press::Hover } else { Press::Normal };
        buy(c, (cx + cw - 90, cy + ch - 24, 82), "Invite", 80, k, hover);
    }
    let say = "1 free bed. New postcards come tomorrow, and waiting costs nothing.";
    ui::text(c, x + 14, y + ch + 45, say, k.soft);
}

fn present_panel(c: &mut Canvas, k: &Skin) {
    let (w, h) = (196, 252);
    let (x, y) = (c.w - w - 8, 44);
    ui::paper(c, x, y, w, h, k);
    portrait(c, x + 9, y + 9, ("gentle", 3), 3);
    ui::title(c, x + 77, y + 13, "Wren", k.ink);
    ui::text(c, x + 77, y + 33, "Kind, early riser", k.soft);
    for i in 0..5 {
        let icon = if i < 3 { Icon::Heart } else { Icon::NoHeart };
        ui::icon(c, icon, x + 77 + i * 10, y + 47);
    }
    close(c, x + w - 24, y + 5, k);
    rule(c, x + 10, y + 76, w - 20, k);
    ui::text(c, x + 12, y + 83, "Give a present (one a day)", k.ink);
    for (i, (icon, name, cost)) in [
        (Icon::Flowers, "Flowers", 15),
        (Icon::Treat, "Treat", 20),
        (Icon::Book, "Book", 30),
        (Icon::Toy, "Kite", 35),
        (Icon::Tools, "Tools", 45),
        (Icon::Scarf, "Scarf", 60),
    ]
    .into_iter()
    .enumerate()
    {
        let i = i as i32;
        let (bx, by) = (x + 11 + i % 3 * 59, y + 97 + i / 3 * 48);
        let p = if i == 2 { Press::Hover } else { Press::Normal };
        ui::button(c, (bx, by, 55, 44), k, p);
        ui::icon_mid(c, icon, bx + 27, by + 11);
        ui::text(c, bx + (55 - ui::width(name)) / 2, by + 20, name, k.ink);
        price(c, bx + 27, by + 32, cost, k);
        if name == "Book" || name == "Flowers" {
            ui::icon(c, Icon::Heart, bx + 43, by + 4);
        }
    }
    rule(c, x + 10, y + 198, w - 20, k);
    for (i, (n, says)) in [
        (2, "Works faster on what you ask"),
        (3, "Now and then gives you something"),
        (5, "Takes on a task for good"),
    ]
    .into_iter()
    .enumerate()
    {
        let ry = y + 205 + i as i32 * 13;
        ui::text(c, x + 12, ry, &n.to_string(), k.ink);
        ui::icon(
            c,
            if n <= 3 { Icon::Heart } else { Icon::NoHeart },
            x + 19,
            ry,
        );
        ui::text(c, x + 32, ry, says, if n <= 3 { k.ink } else { k.soft });
    }
}

fn gather_menu(c: &mut Canvas, k: &Skin) {
    let (cw, ch) = (142, 118);
    let w = 3 * (cw + 8) + 18;
    let (x, y) = ((c.w - w) / 2, c.h - 74 - ch - 52);
    ui::paper(c, x, y, w, ch + 48, k);
    ui::title(c, x + 14, y + 8, "Bring everyone together", k.ink);
    close(c, x + w - 25, y + 6, k);
    // Small pictures of the real scenes.
    let shrink = |s: Canvas, (sx, sy): (i32, i32)| {
        let mut small = Canvas::new(124, 54);
        for py in 0..54 {
            for px in 0..124 {
                small.put(px, py, s.rgb((sx + px) * ZOOM + 1, (sy + py) * ZOOM + 1));
            }
        }
        small
    };
    for (i, (name, cost, art, says)) in [
        (
            "Picnic",
            60,
            shrink(picnic(), (90, 90)),
            "Up to 8 eat outdoors",
        ),
        (
            "Campfire evening",
            100,
            shrink(campfire(), (98, 76)),
            "Everyone, after dark",
        ),
        (
            "Market day",
            200,
            shrink(market(), (100, 58)),
            "Visitors come, and part of the price comes back",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let lift = i32::from(i == 1) * 2;
        let (cx, cy) = (x + 13 + i as i32 * (cw + 8), y + 30 - lift);
        ui::paper(c, cx, cy, cw, ch, k);
        c.rect(cx + 8, cy + 7, 126, 56, k.paper_edge);
        c.draw(&art, cx + 9, cy + 8);
        ui::text(c, cx + (cw - ui::width(name)) / 2, cy + 69, name, k.ink);
        for (n, l) in ui::wrap(says, cw - 14).iter().enumerate() {
            let lx = cx + (cw - ui::width(l)) / 2;
            ui::text(c, lx, cy + 69 + LINE * (n as i32 + 1), l, k.soft);
        }
        price(c, cx + cw / 2, cy + 106, cost, k);
    }
    let say = "One a day. Afterward the town is in good spirits for 2 days and works faster.";
    ui::text(c, x + 14, y + ch + 34, say, k.soft);
}

/// The town behind the panels.
fn town(season: Season, light: Light, ghost: bool) -> Canvas {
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
    let mut s = Stage::new(&ROWS, season);
    s.home(Home::default(), (72, 62));
    s.home(
        Home {
            roof: 1,
            door: 2,
            ..Home::default()
        },
        (196, 62),
    );
    s.decor(Item::Oak, 0, (24, 60));
    s.decor(Item::Lamp, 0, (100, 62));
    s.decor(Item::Birch, 0, (240, 52));
    s.folk = vec![
        folk((132, 76), "gentle", 3),
        Folk {
            view: View::Side,
            leg: 1,
            ..folk((40, 76), "cheery", 1)
        },
    ];
    if ghost {
        for y in 0..2 {
            for x in 0..2 {
                let (px, py) = (136 + x * TILE, 32 + y * TILE);
                s.ground.rect_a(px, py, TILE, TILE, hex(0xeaffd0), 0.55);
                s.ground
                    .rect_a(px + 1, py + 1, TILE - 2, TILE - 2, hex(0x7fd06a), 0.4);
            }
        }
        let a = homes::bake(Home::default(), season);
        let mut g = Canvas::new(a.canvas.w, a.canvas.h);
        let ground = s
            .ground
            .crop(152 - a.foot.0, 63 - a.foot.1, a.canvas.w, a.canvas.h);
        for y in 0..g.h {
            for x in 0..g.w {
                if a.canvas.get(x, y).is_some_and(|p| p[3] > 0) {
                    g.put(x, y, ground.rgb(x, y));
                    g.blend(x, y, a.canvas.rgb(x, y), 0.6);
                }
            }
        }
        s.things.push((63, g, (152 - a.foot.0, 63 - a.foot.1)));
        s.folk[0].at = (120, 90);
    }
    s.render(light).crop(0, 0, 1280, 720)
}

fn panel(p: Panel, night: bool) -> Canvas {
    let k = ui::skin(night);
    let (season, light) = if night {
        (Season::Winter, Light::Night)
    } else {
        (Season::Summer, Light::Day)
    };
    let mut c = town(season, light, p == Panel::Place);
    over(&mut c, 0, 0, 640, 360, |u| {
        bars(u, &k, night, p);
        match p {
            Panel::Build => build_menu(u, &k, season),
            Panel::Place => {
                let say = "Click where the home goes. Esc puts it back.";
                let w = ui::width(say) + 34;
                let x = (640 - w) / 2;
                ui::paper(u, x, 262, w, 23, &k);
                ui::icon_mid(u, Icon::Shelter, x + 13, 273);
                ui::text(u, x + 26, 270, say, k.ink);
            }
            Panel::Home => home_panel(u, &k, season),
            Panel::Invite => postcards(u, &k),
            Panel::Present => present_panel(u, &k),
            Panel::Gather => gather_menu(u, &k),
        }
    });
    c
}

/// Every picture, by name.
fn pictures() -> Vec<(String, Canvas)> {
    let mut all = vec![
        ("homes".to_string(), home_sheet(Season::Summer)),
        ("homes-winter".to_string(), home_sheet(Season::Winter)),
        ("picnic".to_string(), picnic()),
        ("campfire".to_string(), campfire()),
        ("market".to_string(), market()),
        ("needs".to_string(), needs()),
    ];
    for (p, name) in PANELS {
        all.push((format!("panel-{name}"), panel(p, false)));
    }
    all.push(("panel-home-night".to_string(), panel(Panel::Home, true)));
    all
}

/// Writes every picture beside `path`: `<path>-<name>.png`.
pub fn shots(path: &Path) -> Result<(), String> {
    let stem = path.with_extension("");
    let stem = stem.to_str().ok_or("the path must be valid UTF-8")?;
    for (name, c) in pictures() {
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
        assert_eq!(all.len(), 13);
        for (name, c) in all {
            assert!(c.w >= 1280 && c.h >= 720, "{name}: {} x {}", c.w, c.h);
            assert!(c.rgba().chunks(4).all(|p| p[3] == 255), "{name} has holes");
        }
    }
}
