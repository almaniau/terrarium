//! Field notes (L1), drawn without a window for approval before any of it
//! goes into the game: the new animals, the book and its stand, and
//! somebody drawing what they came across.

use terrarium_core::time::Season;
use terrarium_core::troubles::Need;

use super::acts::Emote;
use super::book::{self, View, WIDTH};
use super::canvas::{Canvas, Rgb, hex, luma};
use super::critters::{self, Pose};
use super::decor::Item;
use super::kit::{self, Critter, O, Species, Stage as Grown};
use super::preview::Light;
use super::sprigs_sample::{Folk, Stage, ZOOM, bars, folk, home, mouse, name, over};
use super::trouble;
use super::ui_kit::{self as ui, Icon, Skin};

/// Interface pixels an art pixel, in the pictures of the book.
const WASH: i32 = 2;
const PENCIL: Rgb = hex(0x8d7a78);
const FAINT: Rgb = hex(0xc4b3a4);
const RED: Rgb = hex(0xd2483c);

/// Everything that lives around the town.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wild {
    Old(Critter, u8),
    Carp,
    Firefly,
    Frog,
    Heron,
    Squirrel,
    Hedgehog,
    Woodpecker,
    Snail,
    Fox,
    Hare,
    Moth,
    Bat,
    Lights,
}

/// When something is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum When {
    Day,
    Night,
    Dawn,
    Winter,
    Rain,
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

#[rustfmt::skip]
fn picture(w: Wild) -> Canvas {
    match w {
        Wild::Old(c, look) => {
            let pose = match c { Critter::Dragonfly | Critter::Butterfly => Pose::Up, _ => Pose::Rest };
            critters::art(c, look, pose, Season::Summer).canvas
        }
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
        Wild::Hare => grid(&[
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
        Wild::Lights => aurora(46, 26),
    }
}

/// Curtains of green light with violet over them.
fn aurora(w: i32, h: i32) -> Canvas {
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
fn stand() -> Canvas {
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

/// The head of somebody, for beside a name.
fn head(who: &str, id: u32) -> Canvas {
    let b = book::embedded_book();
    let mut c = Canvas::new(WIDTH, book::HEIGHT);
    b.dressed(b.variant(who, id))
        .draw(&mut c, 0, 0, book::Pose::default());
    c.crop(0, 0, WIDTH, 14)
}

#[rustfmt::skip]
fn sign(w: When) -> Canvas {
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
        When::Dawn => grid(&[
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

/// A name with the signs for when it is about, and who drew it.
fn plate(u: &mut Canvas, mid: i32, y: i32, s: &str, when: &[When], by: Option<Canvas>, k: &Skin) {
    let signs: Vec<Canvas> = when.iter().map(|w| sign(*w)).collect();
    let more: i32 = signs.iter().chain(by.iter()).map(|a| a.w + 5).sum();
    let w = ui::width(s) + 14 + more;
    let x = (mid - w / 2).clamp(4, u.w - w - 4);
    ui::wood(u, x, y, w, 19, k);
    let mut at = ui::text(u, x + 7, y + 6, s, k.chalk).max(x + 7 + ui::width(s)) + 5;
    for a in signs.iter().chain(by.iter()) {
        u.draw(a, at, y + 9 - a.h / 2);
        at += a.w + 5;
    }
}

/// Something in the book: where its middle foot is on the page in art
/// pixels, and whether anybody has seen it.
struct Entry {
    what: Wild,
    at: (i32, i32),
    seen: bool,
}

fn seen(what: Wild, x: i32, y: i32) -> Entry {
    let at = (x, y);
    Entry {
        what,
        at,
        seen: true,
    }
}

fn unseen(what: Wild, x: i32, y: i32) -> Entry {
    let at = (x, y);
    Entry {
        what,
        at,
        seen: false,
    }
}

const PAGE: (i32, i32, i32, i32) = (96, 74, 448, 224);

/// Where on the screen an entry's box is, in interface pixels.
fn spot(e: &Entry) -> (i32, i32, i32, i32) {
    let a = picture(e.what);
    let (x, y) = (PAGE.0 + e.at.0 * WASH, PAGE.1 + e.at.1 * WASH);
    let z = size(e.what);
    (x - a.w * z / 2, y - a.h * z, a.w * z, a.h * z)
}

/// The small ones are drawn larger, as one would.
fn size(w: Wild) -> i32 {
    match w {
        Wild::Lights => 4,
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

/// The open book over the town: the painted land with who lives there.
fn spread(u: &mut Canvas, land: Stage, light: Light, page: usize, all: &[Entry], k: &Skin) {
    let (x, y, w, h) = PAGE;
    // Ribbons to the four pictures, with the open one longest.
    let tabs = [
        (Wild::Old(Critter::Butterfly, 0), hex(0x86b95a)),
        (Wild::Carp, hex(0x6aa8d8)),
        (Wild::Hedgehog, hex(0xc08a54)),
        (Wild::Bat, hex(0xb9c0e4)),
    ];
    for (i, (what, col)) in tabs.into_iter().enumerate() {
        let up = if i == page { 26 } else { 19 };
        let tx = x + 24 + i as i32 * 36;
        u.rect(tx - 1, y - 8 - up, 28, up + 8, O);
        u.rect(tx, y - 9 - up, 26, 1, O);
        u.rect(tx, y - 8 - up, 26, up + 8, col);
        let a = picture(what);
        u.draw(&a, tx + 13 - a.w / 2, y - up + 1 - a.h / 2);
    }
    // The cover, the edges of the leaves, and the two pages.
    u.rect(x - 13, y - 9, w + 26, h + 20, O);
    u.rect(x - 11, y - 11, w + 22, h + 24, O);
    u.rect(x - 12, y - 9, w + 24, h + 20, hex(0x9c4f42));
    u.rect(x - 11, y - 10, w + 22, h + 22, hex(0x9c4f42));
    u.rect(x - 11, y + h + 9, w + 22, 3, hex(0x7a3a36));
    for (i, col) in [k.paper_edge, k.paper, k.paper_edge]
        .into_iter()
        .enumerate()
    {
        let i = i as i32;
        u.rect(x - 8 + i, y - 6, w + 16 - 2 * i, h + 14 - 2 * i, col);
    }
    u.rect(x - 5, y - 5, w + 10, h + 9, k.paper);
    // Its land is a pale wash that runs out before the edge.
    let big = land.render(light);
    for py in 0..h / WASH {
        for px in 0..w / WASH {
            let edge = px.min(w / WASH - 1 - px).min(py).min(h / WASH - 1 - py);
            let rough = ((px * 7 + py * 13) % 5) as f32 * 0.02;
            let a = (edge as f32 / 9.0 + rough).min(1.0)
                * if light == Light::Night { 0.8 } else { 0.52 };
            let c = big.rgb(px * ZOOM + 1, py * ZOOM + 1);
            for d in 0..WASH * WASH {
                u.blend(x + px * WASH + d % WASH, y + py * WASH + d / WASH, c, a);
            }
        }
    }
    // The fold.
    for (d, a) in [
        (0, 0.30),
        (1, 0.18),
        (2, 0.12),
        (3, 0.08),
        (4, 0.05),
        (5, 0.03),
    ] {
        u.rect_a(x + w / 2 - d - 1, y - 5, 1, h + 9, hex(0x6b4a44), a);
        u.rect_a(x + w / 2 + d, y - 5, 1, h + 9, hex(0x6b4a44), a);
    }
    for e in all {
        let a = picture(e.what);
        let (ex, ey, ew, _) = spot(e);
        let z = size(e.what);
        let flies = matches!(
            e.what,
            Wild::Carp | Wild::Bat | Wild::Moth | Wild::Lights | Wild::Firefly
        ) || matches!(
            e.what,
            Wild::Old(Critter::Butterfly | Critter::Dragonfly, _)
        );
        let a = if e.seen {
            if !flies {
                u.oval_a(
                    ex + ew / 2,
                    y + e.at.1 * WASH,
                    ew / 3,
                    3,
                    hex(0x283e48),
                    0.16,
                );
            }
            a
        } else if e.what == Wild::Lights {
            rays(&a)
        } else {
            pencil(&a, k.paper_lit)
        };
        u.draw(&a.scaled(z), ex, ey);
    }
}

fn tree(s: &mut Stage, what: Species, season: Season, seed: u64, at: (i32, i32)) {
    let t = kit::bake_tree(what, season, Grown::Full, seed);
    let mut c = t.trunk.clone();
    c.draw(&t.canopy, 0, 0);
    s.stand(c, t.foot, at);
}

fn put(s: &mut Stage, what: Wild, at: (i32, i32)) {
    let a = picture(what);
    s.things
        .push((at.1, a.clone(), (at.0 - a.w / 2, at.1 - a.h)));
}

fn mirrored(a: &Canvas) -> Canvas {
    let mut c = Canvas::new(a.w, a.h);
    for x in 0..a.w {
        c.draw_region(a, x, 0, 1, a.h, a.w - 1 - x, 0);
    }
    c
}

fn book_stand(s: &mut Stage, at: (i32, i32)) {
    let a = stand();
    s.stand(a.clone(), (a.w / 2, a.h - 1), at);
}

/// The pad and pencil of somebody drawing who faces the way they draw, at
/// their feet's place, as large as they are.
fn pad(c: &mut Canvas, at: (i32, i32), left: bool) {
    let a = grid(
        &[
            "oooooooo..",
            "oppppppo..",
            "opbbpppo..",
            "obppbpooo.",
            "opbbpoyyyo",
            "oppppkooo.",
            "oooooooo..",
        ],
        &[
            ('p', hex(0xfff6e0)),
            ('b', hex(0x7a88b8)),
            ('y', hex(0xf2b84a)),
            ('k', O),
        ],
    );
    let a = if left { a } else { mirrored(&a) };
    let z = ZOOM + 1;
    let x = if left { -a.w - 2 } else { 2 };
    c.draw(&a.scaled(z), at.0 * ZOOM + x * z, at.1 * ZOOM - 9 * z);
}

/// Somebody seen from the side, looking at what they draw.
fn draws(at: (i32, i32), who: &'static str, id: u32, left: bool) -> Folk {
    Folk {
        view: View::Side,
        left,
        ..folk(at, who, id)
    }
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

const SHORE: [&str; 12] = [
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
        pad(&mut c, at, left);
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
        (Wild::Hare, "Snow hare"),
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
    let a = critters::art(Critter::Butterfly, 2, Pose::Up, Season::Summer).canvas;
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
        plate(u, 266, 122, "Sky butterfly", &[], None, k);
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

fn water(mark: bool, on: bool) -> Canvas {
    let all = [
        seen(Wild::Old(Critter::Dragonfly, 0), 70, 50),
        unseen(Wild::Old(Critter::Dragonfly, 1), 150, 44),
        seen(Wild::Old(Critter::Crab, 0), 44, 104),
        seen(Wild::Carp, 96, 72),
        seen(Wild::Frog, 142, 106),
        unseen(Wild::Heron, 186, 88),
    ];
    let mut c = behind(Season::Summer, Light::Day);
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        spread(u, water_land(), Light::Day, 1, &all, &k);
        let heron = spot(&all[5]);
        if mark {
            ring(u, heron);
        }
        let (e, s, when, by) = if on {
            (&all[5], "Heron", vec![When::Dawn], None)
        } else {
            (
                &all[4],
                "Frog",
                vec![When::Day, When::Rain],
                Some(head("gentle", 3)),
            )
        };
        let (x, y, w, h) = spot(e);
        plate(u, x + w / 2, y - 26, s, &when, by, &k);
        mouse(u, x + w - 8, y + h - 8);
    });
    c
}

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

fn meadow() -> Canvas {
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
    let old = |c, look, x, y| seen(Wild::Old(c, look), x, y);
    let all = [
        old(Critter::Butterfly, 0, 84, 74),
        old(Critter::Butterfly, 1, 124, 68),
        old(Critter::Butterfly, 2, 64, 98),
        old(Critter::Butterfly, 3, 150, 100),
        old(Critter::Bird, 0, 160, 50),
        old(Critter::Bird, 1, 186, 92),
        old(Critter::Bird, 2, 34, 96),
    ];
    let mut c = behind(Season::Spring, Light::Day);
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        spread(u, s, Light::Day, 0, &all, &k);
        let (x, y, w, h) = spot(&all[5]);
        let by = Some(head("bookish", 5));
        plate(u, x + w / 2, y - 26, "Bluebird", &[When::Day], by, &k);
        mouse(u, x + w - 8, y + h - 8);
    });
    c
}

fn woods() -> Canvas {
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
    let all = [
        seen(Wild::Squirrel, 76, 72),
        seen(Wild::Hedgehog, 42, 96),
        unseen(Wild::Woodpecker, 150, 46),
        seen(Wild::Snail, 134, 104),
        unseen(Wild::Fox, 176, 92),
        unseen(Wild::Hare, 90, 106),
    ];
    let mut c = behind(Season::Autumn, Light::Day);
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        spread(u, s, Light::Day, 2, &all, &k);
        ring(u, spot(&all[4]));
    });
    c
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

fn night() -> Canvas {
    let all = [
        unseen(Wild::Lights, 112, 58),
        seen(Wild::Old(Critter::Owl, 0), 48, 46),
        seen(Wild::Firefly, 60, 96),
        seen(Wild::Moth, 178, 82),
        seen(Wild::Bat, 106, 102),
    ];
    let mut c = behind(Season::Winter, Light::Night);
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        spread(u, night_land(), Light::Night, 3, &all, &k);
        let (x, y, w, h) = spot(&all[0]);
        plate(
            u,
            x + w / 2,
            y + h + 6,
            "Northern lights",
            &[When::Night, When::Winter],
            None,
            &k,
        );
        mouse(u, x + w / 2 + 34, y + h - 24);
    });
    c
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
    put(&mut s, Wild::Hare, (132, 132));
    s.folk = vec![
        draws((172, 142), "gentle", 3, true),
        Folk {
            view: View::Back,
            ..folk((206, 112), "sporty", 6)
        },
    ];
    shot(s, Light::Day, Some(((172, 142), true)), |u, k| {
        bars(u, k);
        plate(u, 264, 206, "Snow hare", &[], None, k);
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
    for (y0, high, shift, strength) in [(330.0, 260.0, 0.0, 0.42), (190.0, 170.0, 2.1, 0.30)] {
        for x in 0..320 {
            let t = x as f32 / 320.0;
            let base = y0 + 46.0 * (t * 7.0 + shift).sin() + 16.0 * (t * 17.0 + shift).sin();
            let ray = 0.75 + 0.25 * ((x * 37 % 11) as f32 / 10.0);
            for y in 0..180 {
                let up = (base - y as f32 * 4.0) / high;
                if !(-0.12..1.0).contains(&up) {
                    continue;
                }
                let fade = if up < 0.0 { 1.0 + up / 0.12 } else { 1.0 - up };
                let col = if up < 0.4 {
                    hex(0x5cf0a4)
                } else {
                    hex(0xa07cf0)
                };
                c.rect_a(x * 4, y * 4, 4, 4, col, fade * ray * strength);
            }
        }
    }
    let k = ui::skin(true);
    over(&mut c, 0, 0, 640, 360, |u| bars(u, &k));
    c
}

pub fn all() -> Vec<(String, Canvas)> {
    [
        ("notes-0-parts", parts()),
        ("notes-1-draws", comes_across()),
        ("notes-2-book", water(false, false)),
        ("notes-3-circle", water(true, true)),
        ("notes-4-dawn", dawn()),
        ("notes-5-meadow", meadow()),
        ("notes-6-woods", woods()),
        ("notes-7-night", night()),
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
