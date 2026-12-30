//! The look of the interface (U1): a soft pixel font with letters of their
//! own widths, a bigger one for titles, frames that stretch without
//! blurring, buttons, and icons. All drawn here, in code.

use crate::art::canvas::{Canvas, hex};
use crate::art::kit::O;

type Rgb = [u8; 3];

/// From the top of a capital to the foot of a `g`, in font pixels.
pub const GLYPH_H: i32 = 9;
/// From one line of text to the next.
pub const LINE: i32 = 11;

/// ' ' to '~'. Rows top down, '/' between them; the seventh stands on the
/// line, the eighth and ninth hang below it.
#[rustfmt::skip]
const GLYPHS: [&str; 95] = [
    "..", // space
    "#/#/#/#/#/./#",
    "#.#/#.#",
    ".#.#./.#.#./#####/.#.#./#####/.#.#./.#.#.",
    "..#../.####/#.#../.###./..#.#/####./..#..",
    "##..#/##.#./...#./..#../.#.../.#.##/#..##",
    ".##../#..#./#.#../.#.../#.#.#/#..#./.##.#",
    "#/#",
    ".#/#./#./#./#./#./.#",
    "#./.#/.#/.#/.#/.#/#.",
    "./#.#/.#./#.#",
    "././..#../..#../#####/..#../..#..",
    "./././././.#/.#/#.",
    "././././###",
    "././././././#",
    "...#/...#/..#./..#./.#../.#../#...",
    ".##./#..#/#..#/#..#/#..#/#..#/.##.",
    "..#./.##./..#./..#./..#./..#./.###",
    ".##./#..#/...#/..#./.#../#.../####",
    ".##./#..#/...#/.##./...#/#..#/.##.",
    "..#./.##./#.#./#.#./####/..#./..#.",
    "####/#.../###./...#/...#/#..#/.##.",
    ".##./#.../#.../###./#..#/#..#/.##.",
    "####/...#/...#/..#./..#./.#../.#..",
    ".##./#..#/#..#/.##./#..#/#..#/.##.",
    ".##./#..#/#..#/.###/...#/...#/.##.",
    "./././#/././#",
    "./././.#/./.#/.#/#.",
    "././..#/.#./#../.#./..#",
    "./././###/./###",
    "././#../.#./..#/.#./#..",
    ".##./#..#/...#/..#./.#.././.#..",
    ".####./#....#/#.##.#/#.##.#/#.###./#...../.####.",
    ".###./#...#/#...#/#####/#...#/#...#/#...#",
    "####./#...#/#...#/####./#...#/#...#/####.",
    ".###./#...#/#..../#..../#..../#...#/.###.",
    "####./#...#/#...#/#...#/#...#/#...#/####.",
    "####/#.../#.../###./#.../#.../####",
    "####/#.../#.../###./#.../#.../#...",
    ".###./#...#/#..../#.###/#...#/#...#/.###.",
    "#...#/#...#/#...#/#####/#...#/#...#/#...#",
    "###/.#./.#./.#./.#./.#./###",
    "..##/...#/...#/...#/...#/#..#/.##.",
    "#..#/#..#/#.#./##../#.#./#..#/#..#",
    "#.../#.../#.../#.../#.../#.../####",
    "#...#/##.##/#.#.#/#.#.#/#...#/#...#/#...#",
    "#...#/##..#/##..#/#.#.#/#..##/#..##/#...#",
    ".###./#...#/#...#/#...#/#...#/#...#/.###.",
    "####./#...#/#...#/####./#..../#..../#....",
    ".###./#...#/#...#/#...#/#.#.#/#..#./.##.#",
    "####./#...#/#...#/####./#.#../#..#./#...#",
    ".###./#...#/#..../.###./....#/#...#/.###.",
    "#####/..#../..#../..#../..#../..#../..#..",
    "#...#/#...#/#...#/#...#/#...#/#...#/.###.",
    "#...#/#...#/#...#/#...#/.#.#./.#.#./..#..",
    "#...#/#...#/#...#/#.#.#/#.#.#/#.#.#/.#.#.",
    "#...#/.#.#./.#.#./..#../.#.#./.#.#./#...#",
    "#...#/#...#/.#.#./..#../..#../..#../..#..",
    "#####/....#/...#./..#../.#.../#..../#####",
    "##/#./#./#./#./#./##",
    "#.../#.../.#../.#../..#./..#./...#",
    "##/.#/.#/.#/.#/.#/##",
    ".#./#.#",
    "./././././././####",
    "#./.#",
    "././.###/#..#/#..#/#..#/.###",
    "#.../#.../###./#..#/#..#/#..#/###.",
    "././.##/#../#../#../.##",
    "...#/...#/.###/#..#/#..#/#..#/.###",
    "././.##./#..#/####/#.../.###",
    ".##/.#./###/.#./.#./.#./.#.",
    "././.###/#..#/#..#/#..#/.###/...#/###.",
    "#.../#.../###./#..#/#..#/#..#/#..#",
    "#/./#/#/#/#/#",
    ".#/./.#/.#/.#/.#/.#/.#/#.",
    "#.../#.../#..#/#.#./##../#.#./#..#",
    "#./#./#./#./#./#./.#",
    "././####./#.#.#/#.#.#/#.#.#/#.#.#",
    "././###./#..#/#..#/#..#/#..#",
    "././.##./#..#/#..#/#..#/.##.",
    "././###./#..#/#..#/#..#/###./#.../#...",
    "././.###/#..#/#..#/#..#/.###/...#/...#",
    "././#.#/##./#../#../#..",
    "././.###/#.../.##./...#/###.",
    ".#./.#./###/.#./.#./.#./..#",
    "././#..#/#..#/#..#/#..#/.###",
    "././#...#/#...#/.#.#./.#.#./..#..",
    "././#.#.#/#.#.#/#.#.#/#.#.#/.#.#.",
    "././#..#/#..#/.##./#..#/#..#",
    "././#..#/#..#/#..#/#..#/.###/...#/###.",
    "././####/...#/.##./#.../####",
    ".##/.#./.#./#../.#./.#./.##",
    "#/#/#/#/#/#/#/#",
    "##./.#./.#./..#/.#./.#./##.",
    "./././.#.#/#.#.",
];

/// The inked pixels of `ch` and its width. What the font lacks is a '?'.
fn glyph(ch: char) -> (Vec<(i32, i32)>, i32) {
    let i = (ch as usize).wrapping_sub(' ' as usize);
    let rows = GLYPHS
        .get(i)
        .unwrap_or(&GLYPHS['?' as usize - ' ' as usize]);
    let mut ink = Vec::new();
    let mut w = 0;
    for (y, row) in rows.split('/').enumerate() {
        w = w.max(row.len() as i32);
        let on = row.bytes().enumerate().filter(|(_, b)| *b == b'#');
        ink.extend(on.map(|(x, _)| (x as i32, y as i32)));
    }
    (ink, w)
}

/// `glyph` at twice the size, its steps rounded off.
fn big_glyph(ch: char) -> (Vec<(i32, i32)>, i32) {
    let (ink, w) = glyph(ch);
    let on = |x: i32, y: i32| ink.contains(&(x, y));
    let mut out = Vec::new();
    for y in -1..=GLYPH_H {
        for x in -1..=w {
            let (up, left) = (on(x, y - 1), on(x - 1, y));
            let (right, down) = (on(x + 1, y), on(x, y + 1));
            let here = on(x, y);
            let corner = |a: bool, b: bool, c: bool, d: bool| {
                if a == b && a != c && b != d { a } else { here }
            };
            for (dx, dy, lit) in [
                (0, 0, corner(left, up, down, right)),
                (1, 0, corner(up, right, left, down)),
                (0, 1, corner(down, left, right, up)),
                (1, 1, corner(right, down, up, left)),
            ] {
                if lit {
                    out.push((2 * x + dx, 2 * y + dy));
                }
            }
        }
    }
    (out, 2 * w)
}

/// Writes `s` with the top of its capitals at `y`. Returns where it ends.
pub fn text(c: &mut Canvas, x: i32, y: i32, s: &str, col: Rgb) -> i32 {
    let mut x = x;
    for ch in s.chars() {
        let (ink, w) = glyph(ch);
        for (dx, dy) in ink {
            c.put(x + dx, y + dy, col);
        }
        x += w + 1;
    }
    x - 1
}

/// `text` in the title font, twice as big.
pub fn title(c: &mut Canvas, x: i32, y: i32, s: &str, col: Rgb) -> i32 {
    let mut x = x;
    for ch in s.chars() {
        let (ink, w) = big_glyph(ch);
        for (dx, dy) in ink {
            c.put(x + dx, y + dy, col);
        }
        x += w + 2;
    }
    x - 2
}

pub fn width(s: &str) -> i32 {
    (s.chars().map(|ch| glyph(ch).1 + 1).sum::<i32>() - 1).max(0)
}

pub fn title_width(s: &str) -> i32 {
    2 * width(s)
}

/// `s` cut to at most `w` wide, ending in "..." when cut.
pub fn fit(s: &str, w: i32) -> String {
    if width(s) <= w {
        return s.to_string();
    }
    let mut out = s.to_string();
    while !out.is_empty() && width(&out) + 1 + width("...") > w {
        out.pop();
    }
    format!("{}...", out.trim_end())
}

/// `s` in lines at most `w` wide, broken between words. A word wider than a
/// line is cut into pieces.
pub fn wrap(s: &str, w: i32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in s.split_whitespace() {
        let mut word = word;
        while width(word) > w {
            let cuts = word.char_indices().map(|(i, _)| i).skip(1);
            let most = cuts.take_while(|&i| width(&word[..i]) <= w).last();
            let Some(i) = most else { break };
            lines.push(word[..i].to_string());
            word = &word[i..];
        }
        match lines.last_mut() {
            Some(l) if width(l) + 4 + width(word) <= w => {
                l.push(' ');
                l.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

/// The colors of the interface, by day or by night.
#[derive(Clone, Copy)]
pub struct Skin {
    pub paper: Rgb,
    pub paper_lit: Rgb,
    pub paper_edge: Rgb,
    /// Text on paper, and quieter text on paper.
    pub ink: Rgb,
    pub soft: Rgb,
    pub wood: [Rgb; 3],
    /// Text on wood.
    pub chalk: Rgb,
    pub button: [Rgb; 3],
}

pub fn skin(night: bool) -> Skin {
    if night {
        Skin {
            paper: hex(0xd9cbb8),
            paper_lit: hex(0xe8dcc8),
            paper_edge: hex(0xb39f8b),
            ink: hex(0x3a2a33),
            soft: hex(0x66505a),
            wood: [hex(0x8d6350), hex(0x70493f), hex(0x553634)],
            chalk: hex(0xfff0d2),
            button: [hex(0xf0c878), hex(0xd49f58), hex(0x9c6a45)],
        }
    } else {
        Skin {
            paper: hex(0xf8edd3),
            paper_lit: hex(0xfffaeb),
            paper_edge: hex(0xd8bf98),
            ink: hex(0x4a3236),
            soft: hex(0x7a5a50),
            wood: [hex(0xb07a50), hex(0x8f5c40), hex(0x6f4436)],
            chalk: hex(0xfff6e0),
            button: [hex(0xffe19a), hex(0xf0bc68), hex(0xb97c48)],
        }
    }
}

/// How far a round corner cuts into each of its rows.
const CORNER: [i32; 4] = [4, 2, 1, 1];

fn round(x: i32, y: i32, w: i32, h: i32) -> impl Iterator<Item = (i32, i32, i32)> {
    (0..h).map(move |dy| {
        let k = dy.min(h - 1 - dy) as usize;
        let cut = CORNER.get(k).copied().unwrap_or(0);
        (x + cut, y + dy, w - 2 * cut)
    })
}

/// A rounded box, outlined.
pub fn slab(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, fill: Rgb) {
    for (rx, ry, rw) in round(x, y, w, h) {
        c.rect(rx, ry, rw, 1, O);
    }
    for (rx, ry, rw) in round(x + 1, y + 1, w - 2, h - 2) {
        c.rect(rx, ry, rw, 1, fill);
    }
}

fn shadow(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
    for (rx, ry, rw) in round(x + 1, y + 3, w, h) {
        c.rect_a(rx, ry, rw, 1, O, 0.28);
    }
}

/// A sheet of paper: panels, letters, and notes.
pub fn paper(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, k: &Skin) {
    shadow(c, x, y, w, h);
    slab(c, x, y, w, h, k.paper);
    c.rect(x + 4, y + 1, w - 8, 1, k.paper_lit);
    c.rect(x + 1, y + 4, 1, h - 8, k.paper_lit);
    c.rect(x + 4, y + h - 2, w - 8, 1, k.paper_edge);
    c.rect(x + 3, y + h - 3, w - 6, 1, k.paper_edge);
    c.rect(x + w - 2, y + 4, 1, h - 8, k.paper_edge);
}

/// A plank: bars and signs.
pub fn wood(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, k: &Skin) {
    shadow(c, x, y, w, h);
    slab(c, x, y, w, h, k.wood[1]);
    c.rect(x + 4, y + 1, w - 8, 2, k.wood[0]);
    c.rect(x + 4, y + h - 3, w - 8, 2, k.wood[2]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Normal,
    Hover,
    Down,
    /// Can't be used now: faded, not gray.
    Off,
}

fn toward(a: Rgb, b: Rgb, f: f32) -> Rgb {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * f).round() as u8)
}

/// A button. Returns how far what is on it sinks.
pub fn button(c: &mut Canvas, r: (i32, i32, i32, i32), k: &Skin, p: Press) -> i32 {
    let (x, y, w, h) = r;
    let [lit, mid, dark] = match p {
        Press::Hover => k.button.map(|b| toward(b, [255, 255, 255], 0.35)),
        Press::Off => k.button.map(|b| toward(b, k.wood[1], 0.55)),
        _ => k.button,
    };
    let dip = i32::from(p == Press::Down) * 2;
    slab(c, x, y + dip, w, h - dip, mid);
    c.rect(x + 4, y + dip + 1, w - 8, 1, lit);
    c.rect(x + 2, y + dip + 2, w - 4, 1, lit);
    if dip == 0 {
        c.rect(x + 2, y + h - 4, w - 4, 2, dark);
        c.rect(x + 4, y + h - 2, w - 8, 1, dark);
    }
    dip
}

/// A round button 27 across, for one icon. Pressed, its light goes.
pub fn knob(c: &mut Canvas, x: i32, y: i32, k: &Skin, p: Press) {
    let [lit, mid, dark] = match p {
        Press::Hover => k.button.map(|b| toward(b, [255, 255, 255], 0.35)),
        _ => k.button,
    };
    let down = p == Press::Down;
    c.disc_a(x + 14, y + 16, 13, O, 0.28);
    c.disc(x + 13, y + 13, 13, O);
    c.disc(x + 13, y + 13, 12, if down { mid } else { dark });
    c.disc(x + 13, y + 12, 11, if down { dark } else { lit });
    c.disc(x + 13, y + 13, 10, mid);
}

/// A painted bar, `frac` full.
pub fn bar(c: &mut Canvas, x: i32, y: i32, w: i32, frac: f32, k: &Skin) {
    let full = if frac < 0.25 {
        [hex(0xf08a72), hex(0xd85a4c)]
    } else if frac < 0.55 {
        [hex(0xffd577), hex(0xe8a53e)]
    } else {
        [hex(0xa2d873), hex(0x6cb04e)]
    };
    let edge = |c: &mut Canvas, y: i32, h: i32, cut: i32, w: i32, col: Rgb| {
        c.rect(x + cut, y, w - 2 * cut, h, col);
    };
    edge(c, y, 8, 1, w, O);
    edge(c, y + 1, 6, 0, w, O);
    c.rect(x + 1, y + 1, w - 2, 6, k.paper_edge);
    let n = ((w - 2) as f32 * frac.clamp(0.0, 1.0)).round() as i32;
    c.rect(x + 1, y + 1, n, 2, full[0]);
    c.rect(x + 1, y + 3, n, 4, full[1]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Sprig,
    People,
    Shop,
    Mail,
    Ledger,
    Land,
    Forest,
    Close,
    Left,
    Right,
    Heart,
    NoHeart,
    Food,
    Rest,
    Shelter,
    Company,
    Sun,
    Moon,
    Pause,
    Play,
    Before,
    Next,
    // What Sprigs decide.
    Build,
    Invite,
    Hearth,
    Bed,
    Brush,
    Sprout,
    // What a home or a villager is short of.
    Low,
    // Presents.
    Flowers,
    Book,
    Treat,
    Tools,
    Toy,
    Scarf,
    // What somebody has in mind, and what is done with them.
    Dots,
    Bench,
    Water,
    Eye,
    Pen,
    // What a building offers.
    Move,
}

#[rustfmt::skip]
fn rows(i: Icon) -> &'static [&'static str] {
    match i {
        Icon::Sprig => &[
            ".......ooo..", "......olllo.", ".ooo.ollgGo.", "olllooggGo..",
            "olggGobGo...", ".oGGobooooo.", "..ooobolllgo", "....obolgGGo",
            "...oboooooo.", "...obo......", "..obo.......", "..oo........",
        ],
        Icon::People => &[
            "...oooooo...", "..obbbbbbo..", ".obbbbbbbbo.", ".obppppppbo.",
            ".oppoppoppo.", ".oppoppoppo.", "..oppppppo..", "..oouuuuoo..",
            ".ouuuuuuuuo.", ".ouuuuuuuuo.", ".oooooooooo.",
        ],
        Icon::Shop => &[
            "oooooooooooooo", "orrkkrrkkrrkko", "orrkkrrkkrrkko", "orrkkrrkkrrkko",
            "oRRssRRssRRsso", "oooooooooooooo", ".obkkkkkkkkbo.", ".obkyykkggkbo.",
            ".obkyykkggkbo.", ".obbbbbbbbbbo.", ".obBBBBBBBBbo.", ".oooooooooooo.",
        ],
        Icon::Mail => &[
            "oooooooooooooo", "okkkkkkkkkkkko", "oskkkkkkkkkkso", "okskkkkkkkksko",
            "okkskkkkkkskko", "okkkskrrkskkko", "okkkkkrrkkkkko", "okkkkkkkkkkkko",
            "osssssssssssso", "oooooooooooooo",
        ],
        Icon::Ledger => &[
            ".oooooooooo.", "oRrrrrrrrrro", "oRrrrrrrrrro", "oRrkkkkkkrro",
            "oRrkoookkrro", "oRrkkkkkkrro", "oRrrrrrrrrro", "oRrrrrrrrrro",
            "ookkkkkkkkko", "oRRRRRRRRRRo", ".oooooooooo.",
        ],
        Icon::Land => &[
            "......oo......", ".....oyyo.....", "....oyyyyo....", "...oyyyyyyo...",
            "...oooyyooo...", ".....oyyo.....", ".oooooooooooo.", "olllllllllllgo",
            "oGgGggGgGggGgo", "obbbbbbbbbbbbo", "obBbbbbBbbbBbo", "oBBBBBBBBBBBBo",
            ".oooooooooooo.",
        ],
        Icon::Forest => &[
            "....oooo....", "..oollggoo..", ".ollggggggo.", ".olgggggGgo.",
            "ollgggggGGGo", "olgggggGgGGo", "ogggGggggGGo", ".oGggggGGGo.",
            ".ooGGGGGGoo.", "...oobboo...", "....obBo....", "....obBo....",
            "...oooooo...",
        ],
        Icon::Close => &[
            "oo...oo", "ooo.ooo", ".ooooo.", "..ooo..", ".ooooo.", "ooo.ooo", "oo...oo",
        ],
        Icon::Left => &["...oo", "..ooo", ".ooo.", "ooo..", ".ooo.", "..ooo", "...oo"],
        Icon::Right => &["oo...", "ooo..", ".ooo.", "..ooo", ".ooo.", "ooo..", "oo..."],
        Icon::Heart => &[
            ".ooo.ooo.", "orrrorrro", "orkrrrrRo", "orrrrrrRo", ".orrrrRo.",
            "..orrRo..", "...oRo...", "....o....",
        ],
        Icon::NoHeart => &[
            ".ooo.ooo.", "ossssssso", "ossssssso", "ossssssso", ".ossssso.",
            "..ossso..", "...oso...", "....o....",
        ],
        Icon::Food => &[
            "....oo...", "...oboo..", ".oorrroo.", "orrrrrrro", "orkrrrrRo",
            "orrrrrrRo", "orrrrrRRo", ".orrrRRo.", "..oo.oo..",
        ],
        Icon::Rest => &[
            "...oooo..", "..oyyo...", ".oykyo...", ".oyyyo...", ".oyyyyooo",
            ".oyyyyyyo", "..oyyyYo.", "...oooo..",
        ],
        Icon::Shelter => &[
            "....o....", "...oro...", "..orrro..", ".orrrrro.", "oRRRRRRRo",
            ".okkkkko.", ".okbBkko.", ".okbBkko.", ".ooooooo.",
        ],
        Icon::Company => &[
            ".ooooooo.", "okkkkkkko", "okokokoko", "okkkkkkko", "osssskkso",
            ".oooskoo.", "...oso...", "....o....",
        ],
        Icon::Sun => &[
            "....y....", ".y.....y.", "...yyy...", "..ykyyy..", "y.yyyyy.y",
            "..yyyYY..", "...YYY...", ".y.....y.", "....y....",
        ],
        Icon::Moon => &[
            "..kkk....", ".kkk...y.", "kkk......", "kkk....y.", "kkkk.....",
            "kkkkk..kk", ".kkkkkkk.", "..kkkkk..",
        ],
        Icon::Pause => &["oo.oo", "oo.oo", "oo.oo", "oo.oo", "oo.oo", "oo.oo", "oo.oo"],
        Icon::Play => &["oo...", "ooo..", "oooo.", "ooooo", "oooo.", "ooo..", "oo..."],
        Icon::Before => &["oo...oo", "oo..ooo", "oo.oooo", "ooooooo", "oo.oooo", "oo..ooo", "oo...oo"],
        Icon::Next => &["oo...oo", "ooo..oo", "oooo.oo", "ooooooo", "oooo.oo", "ooo..oo", "oo...oo"],
        Icon::Build => &[
            "ooooooooo...", "occccccccoo.", "occcccccccco", "oCCCCCCooCCo", "ooooobbo.oo.", "....obBo....", "....obBo....", "....obBo....", "....obBo....", "....obBo....", "....oBBo....", ".....oo.....",
        ],
        Icon::Invite => &[
            "oooooooooooooo", "okkkkkkkkrrrko", "okuuuuukkrkrko", "okuuyuukkrrrko", "okuuuuukkkkkko", "oklggggkssskso", "okllgggkkkkkko", "okgggggkssssso", "okkkkkkkkkkkko", "oooooooooooooo",
        ],
        Icon::Hearth => &[
            "....o....", "...oro...", "..orrro..", "..orYrro.", ".orYYYro.",
            ".orYyYro.", ".orYyyro.", "..orYro..", "...ooo...",
        ],
        Icon::Bed => &[
            "oo............", "obo...........", "obo.ooo.......", "oboockkooooo..", "obockkkorrrroo", "obookkkorrrrRo", "obrrrrrrrrrrRo", "obbbbbbbbbbbbo", "oBBBBBBBBBBBBo", "oBooooooooooBo", "oo..........oo",
        ],
        Icon::Brush => &[
            ".........oo.", ".......ooybo", "......oyybo.", ".....oyybo..", "....ooybo...", "...occoo....", "..oCcCo.....", ".oruCo......", ".orrRo......", "orrRo.......", "oRRo........", ".oo.........",
        ],
        Icon::Sprout => &[
            "..oo....oo..", ".oggo..oggo.", "oglggoogglgo", ".oggggggggo.", "..oooggooo..", "....oggo....", "...oyYYyo...", "...oYyyYo...", "....oYYo....", "....oYYo....", ".....oo.....",
        ],
        Icon::Low => &[
            "....oooo....", "..ooccccoo..", ".occcccccco.", "occcccccccCo", "oCcccccCCCCo", ".oCCCCCCCCo.", "..oooooooo..", ".u..u..u..u.", "u..u..u..u..",
        ],
        Icon::Flowers => &[
            "...ooo.ooo..", "..oryrorkro.", "..orrrorrro.", ".ooooroooo..", "orkro.g.oyyo", "orrroogooyyo", ".ooo.og.ooo.", "...ogogog...", "....osso....", "....osso....", "....oooo....",
        ],
        Icon::Book => &[
            ".oooooooooo.", "ouuuuuuuuuko", "ouyyyyyyuuko", "ouuuuuuuuuko", "ouuyyyyuuuko", "ouuuuuuuuuko", "ouuuuuuuuuko", "okkkkkkkkkko", ".oooooooooo.",
        ],
        Icon::Treat => &[
            "......oo....", ".....orro...", ".....oRo....", "..oooooooo..", ".okkkkkkkko.", "okkskkkskkko", "oYyyyyyyyyYo", "orrrrrrrrrro", "oYyyyyyyyyYo", ".oooooooooo.",
        ],
        Icon::Tools => &[
            "..........oo", "...oo....oco", "..oCo...oco.", "..oCco.oco..", "oo.occoco...", "oCocccco....", ".oCCccco....", "..ooocCco...", ".....occCo..", "......occCo.", ".......oCCo.", "........oo..",
        ],
        Icon::Toy => &[
            "......oo....", ".....orro...", "....orryyo..", "...orryyyyo.", "..ouuuGGGGo.", "...ouuGGGo..", "....ouGGo...", ".....oGo....", "......o.....", ".....b......", "....rb......", "...b.r......",
        ],
        Icon::Dots => &["ooo.ooo.ooo", "ooo.ooo.ooo", "ooo.ooo.ooo"],
        Icon::Bench => &[
            "ooooooooooooo", "obbbbbbbbbbbo", "ooooooooooooo", "..obo...obo..", "ooooooooooooo", "obbbbbbbbbbbo", "oBBBBBBBBBBBo", "ooooooooooooo", ".obo.....obo.", ".obo.....obo.", ".ooo.....ooo.",
        ],
        Icon::Water => &[
            "....o....", "...ouo...", "...ouo...", "..ouuuo..", ".oukuuuo.", ".oukuuuo.", "oukuuuuuo", "oukuuuuuo", "ouuuuuuuo", ".ouuuuuo.", "..ooooo..",
        ],
        Icon::Eye => &[
            "....oooooo....", "..ookkkkkkoo..", ".okkkouuokkko.", "okkkouoouokkko", "okkkouoouokkko", ".okkkouuokkko.", "..ookkkkkkoo..", "....oooooo....",
        ],
        Icon::Pen => &[
            "........oo.", ".......orro", "......oyrro", ".....oyyyo.", "....oyyyo..", "...oyyyo...", "..oyyyo....", ".okyyo.....", ".okko......", "ooko.......", "ooo........",
        ],
        Icon::Move => &[
            "......o......", ".....oro.....", "....orrro....", "...ooorooo...",
            "..oo.oro.oo..", ".oroooroooro.", "orrrrrrrrrrro", ".oRoooRoooRo.",
            "..oo.oRo.oo..", "...oooRooo...", "....oRRRo....", ".....oRo.....",
            "......o......",
        ],
        Icon::Scarf => &[
            "..ooooooo...", ".orrkkrrkko.", "orrooooorro.", "okko...okko.", "orro...orro.", ".okkooorro..", "..orrkkrro..", "...ookrrko..", ".....orrko..", ".....okkro..", ".....orrko..", ".....oroko..",
        ],
    }
}

pub fn icon_size(i: Icon) -> (i32, i32) {
    (rows(i)[0].len() as i32, rows(i).len() as i32)
}

/// Draws `i` with its top-left at (x, y), a `fade` of the way to `back`.
pub fn icon_faded(c: &mut Canvas, i: Icon, x: i32, y: i32, back: Rgb, fade: f32) {
    for (dy, row) in rows(i).iter().enumerate() {
        for (dx, ch) in row.chars().enumerate() {
            let col = match ch {
                'o' => O,
                'k' => hex(0xfff6e4),
                's' => hex(0xdcc4a0),
                'r' => hex(0xe8665a),
                'R' => hex(0xb8424a),
                'g' => hex(0x6fbf5a),
                'l' => hex(0xb4e07c),
                'G' => hex(0x438a4a),
                'b' => hex(0xb07a4c),
                'B' => hex(0x83553c),
                'y' => hex(0xffd45e),
                'Y' => hex(0xe8a53e),
                'p' => hex(0xf6cfa8),
                'u' => hex(0x5f9fd0),
                'c' => hex(0xc4cdd8),
                'C' => hex(0x8e9aac),
                _ => continue,
            };
            c.put(x + dx as i32, y + dy as i32, toward(col, back, fade));
        }
    }
}

pub fn icon(c: &mut Canvas, i: Icon, x: i32, y: i32) {
    icon_faded(c, i, x, y, O, 0.0);
}

/// `icon` with its middle at (x, y).
pub fn icon_mid(c: &mut Canvas, i: Icon, x: i32, y: i32) {
    let (w, h) = icon_size(i);
    icon(c, i, x - w / 2, y - h / 2);
}

/// WCAG contrast between two colors.
#[cfg(test)]
pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let light = |c: Rgb| {
        let [r, g, b] = c.map(|v| {
            let v = f32::from(v) / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (light(a) + 0.05, light(b) + 0.05);
    a.max(b) / a.min(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_printable_letter_has_its_own_picture() {
        let mut seen = Vec::new();
        for ch in ' '..='~' {
            let (ink, w) = glyph(ch);
            assert_eq!(ink.is_empty(), ch == ' ', "{ch:?}");
            assert!((1..=7).contains(&w), "{ch:?} is {w} wide");
            assert!(ink.iter().all(|&(x, y)| x < w && y < GLYPH_H), "{ch:?}");
            assert!(
                !seen.contains(&(ink.clone(), w)),
                "{ch:?} looks like another"
            );
            seen.push((ink, w));
        }
        assert_eq!(glyph('\u{e9}'), glyph('?'), "what it lacks is a '?'");
    }

    #[test]
    fn the_width_of_a_text_is_what_it_paints() {
        for s in ["Wren", "Longstead 0123", "jumpy fox, (7:45 AM)", "i", ""] {
            let mut c = Canvas::new(300, 24);
            text(&mut c, 0, 0, s, O);
            let mut big = Canvas::new(300, 24);
            title(&mut big, 0, 0, s, O);
            for (c, w) in [(c, width(s)), (big, title_width(s))] {
                let inked = |x: i32| (0..24).any(|y| c.get(x, y).is_some_and(|p| p[3] > 0));
                let last = (0..300).rfind(|&x| inked(x));
                assert_eq!(last.map_or(0, |x| x + 1), w, "{s:?}");
            }
        }
    }

    #[test]
    fn text_is_cut_and_broken_by_what_it_measures() {
        assert_eq!(fit("Wren", 100), "Wren");
        let cut = fit("A very long line of words", 60);
        assert!(cut.ends_with("...") && width(&cut) <= 60, "{cut}");
        let lines = wrap("Isn't Fernley looking lovely this spring?", 70);
        assert!(lines.len() > 2 && lines.iter().all(|l| width(l) <= 70));
        assert_eq!(lines.join(" "), "Isn't Fernley looking lovely this spring?");
        let long = wrap("Abcdefghijklmnopqrstuvwxyz", 40);
        assert!(long.len() > 2 && long.iter().all(|l| width(l) <= 40));
        assert_eq!(long.concat(), "Abcdefghijklmnopqrstuvwxyz");
        assert!(wrap("", 10).is_empty());
    }

    #[test]
    fn text_stands_out_by_day_and_by_night() {
        for night in [false, true] {
            let k = skin(night);
            for (name, ink, back) in [
                ("ink on paper", k.ink, k.paper),
                ("quiet ink on paper", k.soft, k.paper),
                ("chalk on wood", k.chalk, k.wood[1]),
                ("ink on a button", k.ink, k.button[1]),
            ] {
                let c = contrast(ink, back);
                assert!(c >= 4.5, "{name}, night {night}: {c:.2}");
            }
        }
    }

    #[test]
    fn frames_keep_their_corners_at_any_size() {
        let k = skin(false);
        let small = {
            let mut c = Canvas::new(70, 50);
            paper(&mut c, 0, 0, 60, 40, &k);
            c
        };
        let mut large = Canvas::new(330, 210);
        paper(&mut large, 0, 0, 320, 200, &k);
        for (x, y) in (0..8).flat_map(|y| (0..8).map(move |x| (x, y))) {
            assert_eq!(small.get(x, y), large.get(x, y));
            assert_eq!(small.get(59 - x, 39 - y), large.get(319 - x, 199 - y));
        }
    }

    #[test]
    fn each_state_of_a_button_looks_different() {
        let k = skin(false);
        let paint = |p: Press| {
            let (mut c, mut d) = (Canvas::new(44, 24), Canvas::new(32, 32));
            button(&mut c, (0, 0, 40, 20), &k, p);
            knob(&mut d, 0, 0, &k, p);
            (c.rgba(), d.rgba())
        };
        let all = [Press::Normal, Press::Hover, Press::Down].map(paint);
        for i in 0..3 {
            for j in 0..i {
                assert!(all[i].0 != all[j].0 && all[i].1 != all[j].1, "{i} {j}");
            }
        }
        assert!(all.iter().all(|a| a.0 != paint(Press::Off).0));
    }
}
