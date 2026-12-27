//! Field notes (L1): the animals nobody had seen before, the book they are
//! drawn in with its four painted pages, its stand, and the pad of whoever is
//! drawing.

use std::sync::OnceLock;

use terrarium_core::neighbors::Personality;
pub use terrarium_core::notes::{Page, Species as Wild};
use terrarium_core::time::Season;
use terrarium_core::troubles::Need;

use super::book::{self, WIDTH};
use super::canvas::{Canvas, Rgb, hex, luma};
use super::critters::{self, Pose};
use super::decor::Item;
use super::kit::{self, Critter, O, Species, Stage as Grown};
use super::preview::Light;
use super::sprigs_sample::{Stage, ZOOM};
use super::trouble;
use super::ui_kit::{self as ui, Icon, Skin};

/// Interface pixels an art pixel, on the pages of the book.
const WASH: i32 = 2;
const PENCIL: Rgb = hex(0x8d7a78);
const FAINT: Rgb = hex(0xc4b3a4);
const RED: Rgb = hex(0xd2483c);

/// The two open pages, in interface pixels.
pub const PAGE: (i32, i32) = (448, 224);
/// The whole book with its ribbons, and where the pages are on it.
pub const BOOK: (i32, i32) = (474, 273);
pub const INSIDE: (i32, i32) = (13, 36);

/// The four pages, in the order of their ribbons.
pub const PAGES: [Page; 4] = [Page::Meadow, Page::Water, Page::Woods, Page::Night];

pub fn name(w: Wild) -> &'static str {
    match w {
        Wild::RoseButterfly => "Rose butterfly",
        Wild::HoneyButterfly => "Honey butterfly",
        Wild::SkyButterfly => "Sky butterfly",
        Wild::CreamButterfly => "Cream butterfly",
        Wild::Robin => "Robin",
        Wild::Bluebird => "Bluebird",
        Wild::Goldfinch => "Goldfinch",
        Wild::BlueDragonfly => "Blue dragonfly",
        Wild::RedDragonfly => "Red dragonfly",
        Wild::Crab => "Crab",
        Wild::Carp => "Carp",
        Wild::Frog => "Frog",
        Wild::Heron => "Heron",
        Wild::Squirrel => "Squirrel",
        Wild::Hedgehog => "Hedgehog",
        Wild::Woodpecker => "Woodpecker",
        Wild::Snail => "Snail",
        Wild::Fox => "Fox",
        Wild::SnowHare => "Snow hare",
        Wild::Owl => "Owl",
        Wild::Firefly => "Firefly",
        Wild::Moth => "Moth",
        Wild::Bat => "Bat",
        Wild::NorthernLights => "Northern lights",
    }
}

/// When something is about, as small signs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Day,
    Night,
    /// With the sun low: at dawn, or at dusk.
    Low,
    /// In the months with flowers.
    Warm,
    Winter,
    Rain,
}

pub fn when(w: Wild) -> &'static [When] {
    match w {
        Wild::RoseButterfly
        | Wild::HoneyButterfly
        | Wild::SkyButterfly
        | Wild::CreamButterfly
        | Wild::BlueDragonfly
        | Wild::RedDragonfly
        | Wild::Crab => &[When::Day, When::Warm],
        Wild::Robin
        | Wild::Bluebird
        | Wild::Goldfinch
        | Wild::Carp
        | Wild::Squirrel
        | Wild::Woodpecker => &[When::Day],
        Wild::Frog | Wild::Snail => &[When::Rain, When::Warm],
        Wild::Heron | Wild::Fox => &[When::Low],
        Wild::SnowHare => &[When::Low, When::Winter],
        Wild::Owl => &[When::Night],
        Wild::Hedgehog | Wild::Firefly | Wild::Moth | Wild::Bat => &[When::Night, When::Warm],
        Wild::NorthernLights => &[When::Night, When::Winter],
    }
}

fn grid(rows: &[&str], colors: &[(char, Rgb)]) -> Canvas {
    let mut c = Canvas::new(rows[0].len() as i32, rows.len() as i32);
    for (y, row) in rows.iter().enumerate() {
        assert_eq!(row.len(), rows[0].len(), "row {y}: {row}");
        for (x, ch) in row.chars().enumerate().filter(|(_, ch)| *ch != '.') {
            let col = colors.iter().find(|(k, _)| *k == ch);
            let col = col.map_or(O, |(_, col)| *col);
            c.put(x as i32, y as i32, col);
        }
    }
    c
}

/// One of those the game had before there was a book.
fn old(c: Critter, look: u8) -> Canvas {
    let pose = match c {
        Critter::Dragonfly | Critter::Butterfly => Pose::Up,
        _ => Pose::Rest,
    };
    critters::art(c, look, pose, Season::Summer).canvas
}

#[rustfmt::skip]
pub fn picture(w: Wild) -> Canvas {
    match w {
        Wild::RoseButterfly => old(Critter::Butterfly, 0),
        Wild::HoneyButterfly => old(Critter::Butterfly, 1),
        Wild::SkyButterfly => old(Critter::Butterfly, 2),
        Wild::CreamButterfly => old(Critter::Butterfly, 3),
        Wild::Robin => old(Critter::Bird, 0),
        Wild::Bluebird => old(Critter::Bird, 1),
        Wild::Goldfinch => old(Critter::Bird, 2),
        Wild::BlueDragonfly => old(Critter::Dragonfly, 0),
        Wild::RedDragonfly => old(Critter::Dragonfly, 1),
        Wild::Crab => old(Critter::Crab, 0),
        Wild::Owl => old(Critter::Owl, 0),
        Wild::Carp => grid(&[
            "......oooo.....",
            "oo..oorrrroo...",
            "orooorrwwwrroo.",
            ".orrrrwwwwwrrko",
            ".owwrwwrrwwwrwo",
            "owwoowwrrwwwoo.",
            "oo..oowwwwoo...",
            "......oooo.....",
        ], &[('r', hex(0xee7a3c)), ('w', hex(0xfdf3e2)), ('k', O)]),
        Wild::Firefly => grid(&[
            "...o.o.....",
            "..o...o....",
            "...ooo.....",
            "..orrro....",
            ".obbobbo...",
            ".obbobbo...",
            ".obyoybo...",
            ".oyyyyyo...",
            "..oyyyo....",
            "y..ooo..y..",
            "..y...y....",
        ], &[('b', hex(0x7a5648)), ('r', hex(0xe0704c)), ('y', hex(0xffe070))]),
        Wild::Frog => grid(&[
            "..ooo...ooo..",
            ".owwko.owwko.",
            ".owkkooowkko.",
            ".oggggggggggo",
            "oglgggggggggo",
            "oggoggggggogo",
            "oggloooooolgo",
            ".ogllllllllo.",
            "oghollllloHgo",
            "ogggolllogggo",
            "ooooo.o.ooooo",
        ], &[('g', hex(0x7cc04e)), ('h', hex(0x559040)), ('H', hex(0x559040)), ('l', hex(0xe6f0b4)), ('w', hex(0xfffaee)), ('k', O)]),
        Wild::Heron => grid(&[
            "....ooo....",
            "..kkkwwo...",
            ".k.owwkwyyy",
            "....owwoo..",
            "....owo....",
            "....owo....",
            "...owwo....",
            "..oowwo....",
            ".oggwwwo...",
            "oghggwwo...",
            "oghhggwo...",
            "oghhhggo...",
            "odhhhgo....",
            ".oddoo.....",
            "..o.y.y....",
            "....y.y....",
            "....y.y....",
            "...yy.yy...",
        ], &[('g', hex(0xa9bccb)), ('h', hex(0x869cb2)), ('d', hex(0x5c6f8a)), ('w', hex(0xf4f3ec)), ('y', hex(0xe8a33c)), ('k', O)]),
        Wild::Squirrel => grid(&[
            "..ooo.......",
            ".ohhro..o.o.",
            "ohhrrro.oroo",
            "ohrorro.orro",
            "orro.ooorkro",
            "orro..orrrrk",
            "orrro.orwwo.",
            ".orrooorwro.",
            ".orrrrrrnno.",
            "..orrorrnwo.",
            "...oorrrwro.",
            "....oooooo..",
        ], &[('r', hex(0xc4703c)), ('h', hex(0xe89a5c)), ('w', hex(0xf8e6cc)), ('n', hex(0x7a4a34)), ('k', O)]),
        Wild::Hedgehog => grid(&[
            "...o.o.o.....",
            "..oqoqoqo....",
            ".oqdqdqdqo...",
            "oqdqdqdqdfo..",
            "odqdqdqdffko.",
            "oqdqdqdffffok",
            "odqdqffffffo.",
            ".ooooffoffo..",
            "...oo..oo....",
        ], &[('q', hex(0xa88468)), ('d', hex(0x6f5044)), ('f', hex(0xf0d2a8)), ('k', O)]),
        Wild::Woodpecker => grid(&[
            "..rrr....",
            ".rrrro...",
            "orrwkoggg",
            "owwkwo...",
            "okwwwo...",
            "okkwwwo..",
            "okwkwwo..",
            "okkwkwo..",
            ".okkkro..",
            ".okkrro..",
            "..oko....",
            "..oo.....",
        ], &[('r', hex(0xd8463c)), ('w', hex(0xf6efe2)), ('k', hex(0x4a3c4c)), ('g', hex(0x9a9298))]),
        Wild::Snail => grid(&[
            "...ooo..o.o",
            "..ohhso.l.l",
            ".ohssdso.l.",
            ".osdsdsolll",
            ".osddssolkl",
            ".oosssoolll",
            "olllllllllo",
            ".ooooooooo.",
        ], &[('s', hex(0xd99a5a)), ('h', hex(0xf2c88c)), ('d', hex(0x9a5f40)), ('l', hex(0xead9b8)), ('k', O)]),
        Wild::Fox => grid(&[
            "....o....o..",
            "...oro..oro.",
            "...orroorro.",
            "...orrrrrro.",
            "..orrrrrrrro",
            "..orkrrrrkro",
            "..owwrrrrwwo",
            "...owwkkwwo.",
            ".oo.oowwoo..",
            "orroorwwro..",
            "orrroorwrro.",
            "orrrorrwrro.",
            "owrrorrwrro.",
            ".owwooroorko",
            "..oooooooooo",
        ], &[('r', hex(0xe07a38)), ('w', hex(0xfbf0dc)), ('k', O)]),
        Wild::SnowHare => grid(&[
            "....oo.oo.",
            "...owoowo.",
            "...opoopo.",
            "...opoopo.",
            "...owoowo.",
            "..owwwwwwo",
            "..owkwwkwo",
            "..owwwpwwo",
            "...oswwso.",
            ".oowwwwwo.",
            "owwwwswwwo",
            "owwwwswwwo",
            "wwswwwwwso",
            "oosswoowwo",
            ".ooooooooo",
        ], &[('w', hex(0xfbfbfa)), ('s', hex(0xcdd6e4)), ('p', hex(0xf0b4b8)), ('k', O)]),
        Wild::Moth => grid(&[
            "....a...a....",
            ".....a.a.....",
            ".ooo.obo.ooo.",
            "ommmoobuommmo",
            "omdmmmbmmmdmo",
            "ommmmmbmmmmmo",
            ".oemmmbmmmeo.",
            ".oeemebemeeo.",
            "..oedeoedeo..",
            "...ooo.ooo...",
        ], &[('m', hex(0xf0e4c8)), ('d', hex(0xa8704c)), ('e', hex(0xd2b48c)), ('b', hex(0x8a6450)), ('u', O), ('a', hex(0x8a6450))]),
        Wild::Bat => grid(&[
            ".....o.o.....",
            ".oo..bobo.oo.",
            "obbo.bbbo.bbo",
            "obdbokbkobdbo",
            "obdbbbbbbbdbo",
            "obodbbtbbdobo",
            "o..odbbbdo..o",
            "....o.b.o....",
        ], &[('b', hex(0x8a6f9c)), ('d', hex(0x66507c)), ('k', hex(0xffd87a)), ('t', hex(0xfffaee))]),
        Wild::NorthernLights => aurora(46, 26),
    }
}

/// The other picture of those that come with the warm months: the frog calls,
/// the hedgehog has rolled up, the snail is in its shell, and moth and bat
/// have their wings up.
#[rustfmt::skip]
pub fn busy(w: Wild) -> Option<Canvas> {
    Some(match w {
        Wild::Frog => grid(&[
            "..ooo...ooo..",
            ".owwko.owwko.",
            ".owkkooowkko.",
            ".oggggggggggo",
            "oglgggggggggo",
            "oggoggggggogo",
            "oggloooooolgo",
            ".ogpppppppgo.",
            "ogppppppppHgo",
            "oggpppppppHgo",
            "ooooopppooooo",
        ], &[('g', hex(0x7cc04e)), ('H', hex(0x559040)), ('l', hex(0xe6f0b4)), ('p', hex(0xf6fad2)), ('w', hex(0xfffaee)), ('k', O)]),
        Wild::Hedgehog => grid(&[
            ".............",
            "...o.o.o.....",
            "..oqoqoqo....",
            ".oqdqdqdqo...",
            "oqdqdqdqdqo..",
            "odqdqdqdqdo..",
            "oqdqdfffqdo..",
            ".oqdfkffko...",
            "..ooooooo....",
        ], &[('q', hex(0xa88468)), ('d', hex(0x6f5044)), ('f', hex(0xf0d2a8)), ('k', O)]),
        Wild::Snail => grid(&[
            "...........",
            "...ooo.....",
            "..ohhso....",
            ".ohssdso...",
            ".osdsdso...",
            ".osddsso...",
            ".oosssollo.",
            "..oooooooo.",
        ], &[('s', hex(0xd99a5a)), ('h', hex(0xf2c88c)), ('d', hex(0x9a5f40)), ('l', hex(0xead9b8))]),
        Wild::Moth => grid(&[
            "....a...a....",
            ".....a.a.....",
            "...oo.b.oo...",
            "..ommobommo..",
            "..omdmbmdmo..",
            "..ommmbmmmo..",
            "...omebemo...",
            "...oeoboeo...",
            "....o.o.o....",
            ".............",
        ], &[('m', hex(0xf0e4c8)), ('d', hex(0xa8704c)), ('e', hex(0xd2b48c)), ('b', hex(0x8a6450)), ('a', hex(0x8a6450))]),
        Wild::Bat => grid(&[
            "oo...o.o...oo",
            "obo.obobo.obo",
            "obbo.bbb.obbo",
            "odbbokbkobbdo",
            ".odbbbbbbbdo.",
            "..oodbtbdoo..",
            "....odbdo....",
            ".....o.o.....",
        ], &[('b', hex(0x8a6f9c)), ('d', hex(0x66507c)), ('k', hex(0xffd87a)), ('t', hex(0xfffaee))]),
        _ => return None,
    })
}

/// What the frog sits on in the water.
#[rustfmt::skip]
pub fn lily() -> Canvas {
    grid(&[
        ".....ddddddddddddd.....",
        "..dddggggggggggllgddd..",
        ".dgggggggggggggggllggd.",
        "dggggggggggggggggggglgd",
        ".dggggggggggg...gggggd.",
        "..dddggggggg...ggdddd..",
        ".....ddddddd..ddd......",
    ], &[('d', hex(0x3f7f4c)), ('g', hex(0x62a858)), ('l', hex(0x8cc870))])
}

/// On the ribbon of a page with everything in color.
#[rustfmt::skip]
pub fn star() -> Canvas {
    grid(&[
        ".....o.....",
        "....oyo....",
        "....oyo....",
        "ooooylyoooo",
        "oyyylllyyyo",
        ".oyylllyyo.",
        "..oyyyyyo..",
        "..oyyoyyo..",
        ".oyoo.ooyo.",
        ".oo.....oo.",
    ], &[('y', hex(0xffc94a)), ('l', hex(0xffe89a))])
}

/// Curtains of green light with violet over them.
pub fn aurora(w: i32, h: i32) -> Canvas {
    let mut c = Canvas::new(w, h);
    for x in 0..w {
        let t = x as f32 / w as f32;
        let sway = (t * 9.0).sin() * 0.16 + (t * 21.0).sin() * 0.05;
        let base = ((0.72 + sway) * h as f32) as i32;
        let long = (h as f32 * (0.45 + 0.2 * (t * 14.0).cos())) as i32;
        let edge = (t * 6.0).min((1.0 - t) * 6.0).min(1.0);
        let ray = if x % 3 == 0 { 0.65 } else { 1.0 };
        for k in 0..long {
            let up = k as f32 / long as f32;
            let col = if up < 0.45 {
                hex(0x7cf0b0)
            } else {
                hex(0xa98cf0)
            };
            let a = edge * ray * (1.0 - up) * 0.85;
            let y = base - k;
            if y >= 0 && y < h && a > 0.04 {
                c.set(x, y, [col[0], col[1], col[2], (a * 255.0) as u8]);
            }
        }
    }
    c
}

/// The same in pencil: its outline, and faintly what is inside.
fn pencil(a: &Canvas, paper: Rgb) -> Canvas {
    let mut c = Canvas::new(a.w, a.h);
    let there = |x: i32, y: i32| a.get(x, y).is_some_and(|p| p[3] > 60);
    for y in 0..a.h {
        for x in 0..a.w {
            if !there(x, y) {
                continue;
            }
            let next = [(1, 0), (-1, 0), (0, 1), (0, -1)];
            let rim = next.iter().any(|(dx, dy)| !there(x + dx, y + dy));
            // Where a light patch meets a darker one.
            let patch = [(1, 0), (0, 1)].iter().any(|(dx, dy)| {
                there(x + dx, y + dy)
                    && (luma(a.rgb(x, y)) - luma(a.rgb(x + dx, y + dy))).abs() > 55.0
            });
            let dark = luma(a.rgb(x, y)) < 90.0;
            let col = if rim || dark {
                PENCIL
            } else if patch {
                FAINT
            } else {
                paper
            };
            c.put(x, y, col);
        }
    }
    c
}

/// The lights in pencil: the hem of the curtain, and strokes up from it.
fn rays(a: &Canvas) -> Canvas {
    let mut c = Canvas::new(a.w, a.h);
    for x in 0..a.w {
        let there: Vec<i32> = (0..a.h)
            .filter(|&y| a.get(x, y).is_some_and(|p| p[3] > 20))
            .collect();
        let (Some(&top), Some(&low)) = (there.first(), there.last()) else {
            continue;
        };
        c.put(x, low, PENCIL);
        if x % 3 == 1 {
            for y in top..low {
                c.put(x, y, if y < (top + low) / 2 { FAINT } else { PENCIL });
            }
        }
    }
    c
}

/// A reading stand with the open book on it.
#[rustfmt::skip]
pub fn stand() -> Canvas {
    grid(&[
        "..oooooo.oooooo..",
        ".opppppsospppppo.",
        ".obbpbbsosprrppo.",
        "opbbkbbsosrrrrppo",
        "oppbkbpsosppgpppo",
        "oppbpbpsospggpppo",
        "opppppposopppppo.",
        ".oooooowwwoooooo.",
        "owwwwwwwwwwwwwwwo",
        "ohhhhhhhhhhhhhhho",
        ".ooooooowwooooooo",
        "......ohwwho.....",
        ".......owho......",
        ".......owho......",
        ".......owho......",
        "......owwhho.....",
        "....oowwwhhhoo...",
        "....ohhhhhhhho...",
        ".....oooooooo....",
    ], &[('p', hex(0xfff6e0)), ('b', hex(0x5a96d8)), ('g', hex(0x6fae4a)), ('r', hex(0xe8745a)), ('k', O), ('s', hex(0xd9c6a8)), ('w', hex(0xc4895a)), ('h', hex(0x96603f))])
}

/// The head of somebody, for beside a name: their ways, and their soul.
pub fn head(who: Personality, soul: u32) -> Canvas {
    let b = book::embedded_book();
    let mut c = Canvas::new(WIDTH, book::HEIGHT);
    b.dressed(b.variant(who.name(), soul))
        .draw(&mut c, 0, 0, book::Pose::default());
    c.crop(0, 0, WIDTH, 14)
}

#[rustfmt::skip]
pub fn sign(w: When) -> Canvas {
    let of = |i: Icon| {
        let (w, h) = ui::icon_size(i);
        let mut c = Canvas::new(w, h);
        ui::icon(&mut c, i, 0, 0);
        c
    };
    match w {
        When::Day => of(Icon::Sun),
        When::Night => of(Icon::Moon),
        When::Winter => trouble::icon(Need::Cold),
        When::Warm => grid(&[
            "...ooo...",
            ".oopppoo.",
            "oppopoppo",
            "opppypppo",
            "ooyyyyyoo",
            "opppypppo",
            "oppopoppo",
            ".oopppoo.",
            "...ooo...",
        ], &[('p', hex(0xf49ac1)), ('y', hex(0xffd860))]),
        When::Rain => grid(&[
            "...oooo....",
            "..occcco...",
            ".occcccooo.",
            "occccccccco",
            "osssssssso.",
            ".oooooooo..",
            "...........",
            ".b..b..b...",
            "b..b..b....",
        ], &[('c', hex(0xe4e8ee)), ('s', hex(0xb4bfce)), ('b', hex(0x74b8ec))]),
        When::Low => grid(&[
            ".....y.....",
            ".y.......y.",
            "....ooo....",
            "...oyyyo...",
            "y.oyyyyyo.y",
            "..oyyyyyo..",
            "ooooooooooo",
            "...rrrrr...",
            "....rrr....",
        ], &[('y', hex(0xffc94a)), ('r', hex(0xf0905a))]),
    }
}

/// What is on a page: where its middle foot is, in art pixels.
pub fn on_page(p: Page) -> &'static [(Wild, (i32, i32))] {
    match p {
        Page::Meadow => &[
            (Wild::RoseButterfly, (84, 74)),
            (Wild::HoneyButterfly, (124, 68)),
            (Wild::SkyButterfly, (64, 98)),
            (Wild::CreamButterfly, (150, 100)),
            (Wild::Robin, (160, 50)),
            (Wild::Bluebird, (186, 92)),
            (Wild::Goldfinch, (34, 96)),
        ],
        Page::Water => &[
            (Wild::BlueDragonfly, (70, 50)),
            (Wild::RedDragonfly, (150, 44)),
            (Wild::Crab, (44, 104)),
            (Wild::Carp, (96, 72)),
            (Wild::Frog, (142, 106)),
            (Wild::Heron, (186, 88)),
        ],
        Page::Woods => &[
            (Wild::Squirrel, (76, 72)),
            (Wild::Hedgehog, (42, 96)),
            (Wild::Woodpecker, (134, 45)),
            (Wild::Snail, (134, 104)),
            (Wild::Fox, (176, 92)),
            (Wild::SnowHare, (90, 106)),
        ],
        Page::Night => &[
            (Wild::NorthernLights, (112, 58)),
            (Wild::Owl, (48, 46)),
            (Wild::Firefly, (60, 96)),
            (Wild::Moth, (178, 82)),
            (Wild::Bat, (106, 102)),
        ],
    }
}

/// The page something is on.
pub fn page_of(w: Wild) -> Page {
    let on = |p: &Page| on_page(*p).iter().any(|x| x.0 == w);
    PAGES.into_iter().find(on).unwrap_or(Page::Meadow)
}

/// Where the picture of `w` is on its page, in interface pixels: left, top,
/// width, and height.
pub fn spot(w: Wild) -> (i32, i32, i32, i32) {
    static SIZES: OnceLock<Vec<(Wild, (i32, i32))>> = OnceLock::new();
    let sizes = SIZES.get_or_init(|| {
        let all = terrarium_core::notes::SPECIES.into_iter();
        all.map(|w| {
            let a = picture(w);
            (w, (a.w * size(w), a.h * size(w)))
        })
        .collect()
    });
    let (sw, sh) = sizes.iter().find(|x| x.0 == w).map_or((0, 0), |x| x.1);
    let all = on_page(page_of(w)).iter();
    let (x, y) = all
        .filter(|x| x.0 == w)
        .map(|x| x.1)
        .next()
        .unwrap_or((0, 0));
    (x * WASH - sw / 2, y * WASH - sh, sw, sh)
}

/// Where the ribbon to page `i` is on the book, the open one longest.
pub fn ribbon(i: usize, open: bool) -> (i32, i32, i32, i32) {
    let up = if open { 26 } else { 19 };
    let (x, y) = INSIDE;
    (x + 23 + i as i32 * 36, y - 9 - up, 28, up + 9)
}

/// How wide the name of `w` is with its signs, and with who drew it.
pub fn label_w(w: Wild, by: bool) -> i32 {
    let signs: i32 = when(w).iter().map(|x| sign(*x).w + 5).sum();
    ui::width(name(w)) + 14 + signs + if by { WIDTH + 5 } else { 0 }
}

pub const LABEL_H: i32 = 19;

/// A name with the signs for when it is about, and who drew it, its corner at
/// (x, y).
pub fn label(u: &mut Canvas, (x, y): (i32, i32), w: Wild, by: Option<&Canvas>, k: &Skin) {
    ui::wood(u, x, y, label_w(w, by.is_some()), LABEL_H, k);
    ui::text(u, x + 7, y + 6, name(w), k.chalk);
    let mut at = x + 12 + ui::width(name(w));
    let signs: Vec<Canvas> = when(w).iter().map(|x| sign(*x)).collect();
    for a in signs.iter().chain(by) {
        u.draw(a, at, y + 9 - a.h / 2);
        at += a.w + 5;
    }
}

/// The small ones are drawn larger, as one would.
fn size(w: Wild) -> i32 {
    match w {
        Wild::NorthernLights => 4,
        Wild::Firefly => 2,
        _ => 3,
    }
}

/// A ring in red pencil, drawn by hand.
fn ring(u: &mut Canvas, (x, y, w, h): (i32, i32, i32, i32)) {
    let (cx, cy) = (x as f32 + w as f32 / 2.0, y as f32 + h as f32 / 2.0);
    let (rx, ry) = (w as f32 / 2.0 + 9.0, h as f32 / 2.0 + 7.0);
    for i in 0..700 {
        let t = i as f32 / 100.0 - 0.6;
        let off = 1.0 + 0.05 * (t * 1.3).sin() + 0.012 * t;
        let (px, py) = (cx + rx * off * t.cos(), cy + ry * off * t.sin());
        u.rect(px as i32, py as i32, 2, 2, RED);
    }
}

pub(super) fn tree(s: &mut Stage, what: Species, season: Season, seed: u64, at: (i32, i32)) {
    let t = kit::bake_tree(what, season, Grown::Full, seed);
    let mut c = t.trunk.clone();
    c.draw(&t.canopy, 0, 0);
    s.stand(c, t.foot, at);
}

fn water_land() -> Stage {
    let mut s = Stage::new(
        &[
            "..............",
            "...ssssss.....",
            ".sss~~~~sssss.",
            ".s~~~wwww~~~ss",
            ".s~~wwwwwww~~s",
            ".ss~~~www~~~ss",
            "..sssss~~~sss.",
            "......sssss...",
        ],
        Season::Summer,
    );
    tree(&mut s, Species::Birch, Season::Summer, 3, (18, 34));
    tree(&mut s, Species::Oak, Season::Summer, 5, (208, 32));
    s
}

fn night_land() -> Stage {
    let mut s = Stage::new(&[".............."; 8], Season::Summer);
    for (what, seed, at) in [
        (Species::Pine, 1, (20, 58)),
        (Species::Oak, 2, (46, 50)),
        (Species::Pine, 3, (206, 60)),
        (Species::Birch, 4, (182, 48)),
    ] {
        tree(&mut s, what, Season::Summer, seed, at);
    }
    s.decor(Item::Lamp, 0, (154, 100));
    s
}

fn meadow_land() -> Stage {
    let mut s = Stage::new(
        &[
            "..............",
            ",,,......,,...",
            ",,,,.....,,,..",
            "..,,..........",
            "..........,,,.",
            "...,,,...,,,,.",
            "..,,,,,...,,..",
            "..............",
        ],
        Season::Spring,
    );
    tree(&mut s, Species::Fruit, Season::Spring, 3, (32, 56));
    tree(&mut s, Species::Birch, Season::Spring, 6, (204, 50));
    s.decor(Item::FlowerBed, 0, (90, 92));
    s.decor(Item::FlowerBed, 1, (108, 92));
    s.decor(Item::RailFence, 0, (152, 60));
    s.decor(Item::RailFence, 0, (168, 60));
    s
}

fn woods_land() -> Stage {
    let mut s = Stage::new(&[".............."; 8], Season::Autumn);
    for (what, seed, at) in [
        (Species::Pine, 1, (18, 52)),
        (Species::Oak, 2, (46, 60)),
        (Species::Pine, 3, (78, 50)),
        (Species::Birch, 4, (140, 48)),
        (Species::Oak, 5, (172, 56)),
        (Species::Pine, 6, (206, 62)),
    ] {
        tree(&mut s, what, Season::Autumn, seed, at);
    }
    s
}

/// The land painted on a page, one texel an art pixel. Each is painted once.
fn land(p: Page) -> &'static Canvas {
    static LANDS: [OnceLock<Canvas>; 4] = [const { OnceLock::new() }; 4];
    let i = PAGES.iter().position(|&x| x == p).unwrap_or(0);
    LANDS[i].get_or_init(|| {
        let big = match p {
            Page::Meadow => meadow_land().render(Light::Day),
            Page::Water => water_land().render(Light::Day),
            Page::Woods => woods_land().render(Light::Day),
            Page::Night => night_land().render(Light::Night),
        };
        let mut c = Canvas::new(PAGE.0 / WASH, PAGE.1 / WASH);
        for y in 0..c.h {
            for x in 0..c.w {
                c.put(x, y, big.rgb(x * ZOOM + 1, y * ZOOM + 1));
            }
        }
        c
    })
}

/// A star on the ribbon of each page that is `done`, the book lying at `at`.
pub fn stars(u: &mut Canvas, at: (i32, i32), page: Page, done: [bool; 4]) {
    for i in (0..PAGES.len()).filter(|&i| done[i]) {
        let (x, y, w, _) = ribbon(i, PAGES[i] == page);
        u.draw(&star(), at.0 + x + w - 6, at.1 + y - 5);
    }
}

/// The open book with its top left at `at`: the painted land with who lives
/// there, in color where somebody has drawn them, in pencil where nobody has,
/// and a red ring around what is looked for.
pub fn open_book(
    u: &mut Canvas,
    at: (i32, i32),
    page: Page,
    drawn: &[Wild],
    wanted: Option<Wild>,
    k: &Skin,
) {
    let (x, y) = (at.0 + INSIDE.0, at.1 + INSIDE.1);
    let (w, h) = PAGE;
    // Ribbons to the four pictures.
    let tabs = [
        (Wild::RoseButterfly, hex(0x86b95a)),
        (Wild::Carp, hex(0x6aa8d8)),
        (Wild::Hedgehog, hex(0xc08a54)),
        (Wild::Bat, hex(0xb9c0e4)),
    ];
    for (i, (what, col)) in tabs.into_iter().enumerate() {
        let (rx, ry, rw, rh) = ribbon(i, PAGES[i] == page);
        let (rx, ry) = (at.0 + rx, at.1 + ry);
        u.rect(rx + 1, ry, rw - 2, 1, O);
        u.rect(rx, ry + 1, rw, rh - 1, O);
        u.rect(rx + 1, ry + 1, rw - 2, rh - 1, col);
        let a = picture(what);
        u.draw(&a, rx + 14 - a.w / 2, ry + 10 - a.h / 2);
    }
    // The cover, the edges of the leaves, and the two pages.
    u.rect(x - 13, y - 9, w + 26, h + 20, O);
    u.rect(x - 11, y - 11, w + 22, h + 24, O);
    u.rect(x - 12, y - 9, w + 24, h + 20, hex(0x9c4f42));
    u.rect(x - 11, y - 10, w + 22, h + 22, hex(0x9c4f42));
    u.rect(x - 11, y + h + 9, w + 22, 3, hex(0x7a3a36));
    let leaves = [k.paper_edge, k.paper, k.paper_edge];
    for (i, col) in (0..).zip(leaves) {
        u.rect(x - 8 + i, y - 6, w + 16 - 2 * i, h + 14 - 2 * i, col);
    }
    u.rect(x - 5, y - 5, w + 10, h + 9, k.paper);
    // Its land is a pale wash that runs out before the edge.
    let land = land(page);
    let strong = if page == Page::Night { 0.8 } else { 0.52 };
    for py in 0..land.h {
        for px in 0..land.w {
            let edge = px.min(land.w - 1 - px).min(py).min(land.h - 1 - py);
            let rough = ((px * 7 + py * 13) % 5) as f32 * 0.02;
            let a = (edge as f32 / 9.0 + rough).min(1.0) * strong;
            u.rect_a(
                x + px * WASH,
                y + py * WASH,
                WASH,
                WASH,
                land.rgb(px, py),
                a,
            );
        }
    }
    // The fold.
    for (d, a) in (0..).zip([0.30, 0.18, 0.12, 0.08, 0.05, 0.03]) {
        u.rect_a(x + w / 2 - d - 1, y - 5, 1, h + 9, hex(0x6b4a44), a);
        u.rect_a(x + w / 2 + d, y - 5, 1, h + 9, hex(0x6b4a44), a);
    }
    for &(what, _) in on_page(page) {
        let a = picture(what);
        let (ex, ey, ew, eh) = spot(what);
        let (ex, ey) = (x + ex, y + ey);
        let a = if drawn.contains(&what) {
            if !flies(what) {
                let ink = hex(0x283e48);
                u.oval_a(ex + ew / 2, ey + eh, ew / 3, 3, ink, 0.16);
            }
            a
        } else if what == Wild::NorthernLights {
            rays(&a)
        } else {
            pencil(&a, k.paper_lit)
        };
        u.draw(&a.scaled(size(what)), ex, ey);
        if wanted == Some(what) {
            ring(u, (ex, ey, ew, eh));
        }
    }
}

/// Is in the air, in the water, or on a trunk, and casts no shadow on the
/// ground.
fn flies(w: Wild) -> bool {
    matches!(
        w,
        Wild::RoseButterfly
            | Wild::HoneyButterfly
            | Wild::SkyButterfly
            | Wild::CreamButterfly
            | Wild::BlueDragonfly
            | Wild::RedDragonfly
            | Wild::Carp
            | Wild::Woodpecker
            | Wild::Firefly
            | Wild::Moth
            | Wild::Bat
            | Wild::NorthernLights
    )
}

/// What the mouse is on in the book, by its place on the open page.
pub fn pointed(page: Page, (x, y): (i32, i32)) -> Option<Wild> {
    let hits = on_page(page).iter().filter_map(|&(w, _)| {
        let (l, t, sw, sh) = spot(w);
        let inside = (l - 5..l + sw + 5).contains(&x) && (t - 5..t + sh + 5).contains(&y);
        let off = (x - l - sw / 2).pow(2) + (y - t - sh / 2).pow(2);
        inside.then_some((off, w))
    });
    hits.min_by_key(|h| h.0).map(|h| h.1)
}

pub fn mirrored(a: &Canvas) -> Canvas {
    let mut c = Canvas::new(a.w, a.h);
    for x in 0..a.w {
        c.draw_region(a, x, 0, 1, a.h, a.w - 1 - x, 0);
    }
    c
}

/// The pad and pencil of somebody drawing who faces left.
#[rustfmt::skip]
pub fn pad() -> Canvas {
    grid(&[
        "oooooooo..",
        "oppppppo..",
        "opbbpppo..",
        "obppbpooo.",
        "opbbpoyyyo",
        "oppppkooo.",
        "oooooooo..",
    ], &[('p', hex(0xfff6e0)), ('b', hex(0x7a88b8)), ('y', hex(0xf2b84a)), ('k', O)])
}

/// Where the pad's top left is from the feet of who holds it, in pixels of
/// their own.
pub fn pad_at(left: bool) -> (i32, i32) {
    (if left { -12 } else { 2 }, -9)
}

/// One of the two curtains of northern lights that lie over the land at
/// night, to spread over the whole screen.
pub fn curtain(i: usize) -> Canvas {
    let (w, h) = (320, 180);
    let (low, high, shift, strength) = [(82.5, 65.0, 0.0, 0.42), (47.5, 42.5, 2.1, 0.30)][i % 2];
    let mut c = Canvas::new(w, h);
    for x in 0..w {
        let t = x as f32 / w as f32;
        let base = low + 11.5 * (t * 7.0 + shift).sin() + 4.0 * (t * 17.0 + shift).sin();
        let ray = 0.75 + 0.25 * ((x * 37 % 11) as f32 / 10.0);
        for y in 0..h {
            let up = (base - y as f32) / high;
            if !(-0.12..1.0).contains(&up) {
                continue;
            }
            let fade = if up < 0.0 { 1.0 + up / 0.12 } else { 1.0 - up };
            let col = if up < 0.4 {
                hex(0x5cf0a4)
            } else {
                hex(0xa07cf0)
            };
            let a = (fade * ray * strength * 255.0) as u8;
            c.set(x, y, [col[0], col[1], col[2], a]);
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrarium_core::SimConfig;
    use terrarium_core::notes::SPECIES;

    #[test]
    fn the_book_shows_what_the_town_has_under_its_own_name() {
        let cfg = SimConfig::embedded().unwrap();
        for w in SPECIES {
            let d = cfg.notes.def(w);
            assert_eq!((name(w), page_of(w)), (d.name.as_str(), d.page));
        }
        let all: usize = PAGES.iter().map(|&p| on_page(p).len()).sum();
        assert_eq!(all, SPECIES.len());
    }

    #[test]
    fn the_signs_say_when_it_is_really_about() {
        let cfg = SimConfig::embedded().unwrap();
        for w in SPECIES {
            let d = cfg.notes.def(w);
            let says = |x: When| when(w).contains(&x);
            let winter = d.seasons.contains(&Season::Winter);
            assert_eq!(says(When::Warm), !winter, "{w:?}");
            assert_eq!(says(When::Winter), d.seasons == [Season::Winter], "{w:?}");
            let night = d.hours.0 >= 19 * 60;
            assert_eq!(says(When::Night), night, "{w:?}");
            assert_eq!(says(When::Rain), d.rain, "{w:?}");
        }
    }

    #[test]
    fn everything_is_on_its_page_and_can_be_pointed_at() {
        for p in PAGES {
            for &(w, _) in on_page(p) {
                let (x, y, sw, sh) = spot(w);
                assert!(x >= 0 && y >= 0, "{w:?} at {x}, {y}");
                assert!(x + sw <= PAGE.0 && y + sh <= PAGE.1, "{w:?}");
                assert_eq!(pointed(p, (x + sw / 2, y + sh / 2)), Some(w));
            }
            assert_eq!(pointed(p, (2, 2)), None);
        }
    }

    #[test]
    fn color_pencil_and_the_ring_can_be_told_apart() {
        let k = ui::skin(false);
        for p in PAGES {
            let paint = |drawn: &[Wild], wanted| {
                let mut c = Canvas::new(BOOK.0, BOOK.1);
                open_book(&mut c, (0, 0), p, drawn, wanted, &k);
                c
            };
            for &(w, _) in on_page(p) {
                let bare = paint(&[], None);
                assert_ne!(bare, paint(&[w], None), "{w:?} in color");
                assert_ne!(bare, paint(&[], Some(w)), "{w:?} circled");
            }
        }
    }
}
