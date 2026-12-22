//! Mockups of the new interface (U1), for approval before any of it goes
//! into the game: the bars, the inspect panel, a letter, and the shop, at
//! three window sizes, by day and by night. Clear where the world shows.

use std::path::Path;

use terrarium_core::time::Season;

use crate::art::book::{self, HEAD_ROWS, Pose, WIDTH};
use crate::art::canvas::{Canvas, hex};
use crate::art::decor::{self, Item};
use crate::art::decor_sample::label;
use crate::art::kit::O;
use crate::art::preview;
use crate::art::ui_kit::{self as ui, Icon, LINE, Press, Skin};

/// Screen pixels per font pixel.
const SCALE: i32 = 2;
/// The windows pictured, in screen pixels.
const WINDOWS: [(i32, i32); 3] = [(1280, 720), (1920, 1080), (2560, 1440)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Bars,
    Inspect,
    Letter,
    Shop,
}

const VIEWS: [(View, &str); 4] = [
    (View::Bars, "bars"),
    (View::Inspect, "inspect"),
    (View::Letter, "letter"),
    (View::Shop, "shop"),
];

/// The town's name, its Sprigs, and its people, on one sign.
fn sign(c: &mut Canvas, k: &Skin, sprigs: u32) {
    let name = "Longstead";
    let w = (ui::title_width(name) + 20).max(126);
    ui::wood(c, 8, 8, w, 44, k);
    ui::title(c, 18, 14, name, k.chalk);
    ui::icon(c, Icon::Sprig, 17, 34);
    let x = ui::text(c, 32, 37, &sprigs.to_string(), k.chalk);
    ui::icon(c, Icon::People, x + 12, 34);
    let x = ui::text(c, x + 27, 37, "10", k.chalk);
    ui::text(c, x + 12, 37, "Hamlet", k.button[0]);
}

/// The clock and the round buttons.
fn corner(c: &mut Canvas, k: &Skin, night: bool, open: Option<Icon>) {
    let mut x = c.w - 8 - 27;
    for i in [Icon::Ledger, Icon::Mail, Icon::Shop] {
        let p = if open == Some(i) {
            Press::Hover
        } else {
            Press::Normal
        };
        ui::knob(c, x, 8, k, p);
        ui::icon_mid(c, i, x + 13, 20);
        if i == Icon::Mail {
            c.disc(x + 24, 11, 6, O);
            c.disc(x + 24, 11, 5, hex(0xe0564e));
            ui::text(c, x + 23, 8, "3", hex(0xffffff));
        }
        x -= 33;
    }
    let (time, w) = (if night { "9:04 PM" } else { "11:20 AM" }, 96);
    let x = x + 27 - w;
    ui::wood(c, x, 9, w, 25, k);
    ui::slab(
        c,
        x + 5,
        13,
        17,
        17,
        if night { hex(0x4a5a94) } else { hex(0x9fd4ee) },
    );
    ui::icon_mid(c, if night { Icon::Moon } else { Icon::Sun }, x + 13, 21);
    ui::text(c, x + 28, 18, time, k.chalk);
    ui::icon_faded(c, Icon::Pause, x + w - 15, 18, k.chalk, 1.0);
}

/// The powers, on a belt that folds away.
fn belt(c: &mut Canvas, k: &Skin, sprigs: u32) {
    let powers = [
        (Icon::Land, "Land", 10),
        (Icon::Forest, "Forest", 15),
        (Icon::Gift, "Gift", 20),
        (Icon::Bless, "Bless", 30),
        (Icon::Travel, "Travel", 50),
    ];
    let (bw, gap) = (52, 5);
    let w = 5 * bw + 4 * gap + 16;
    let (x, y) = ((c.w - w) / 2, c.h - 58);
    // The fold tab.
    ui::wood(c, x + w / 2 - 14, y - 10, 28, 18, k);
    ui::icon_faded(c, Icon::Fold, x + w / 2 - 3, y - 6, k.chalk, 1.0);
    ui::wood(c, x, y, w, 52, k);
    for (i, (icon, name, price)) in powers.into_iter().enumerate() {
        let bx = x + 8 + i as i32 * (bw + gap);
        let p = match i {
            _ if price > sprigs => Press::Off,
            1 => Press::Hover,
            _ => Press::Normal,
        };
        ui::button(c, (bx, y + 6, bw, 40), k, p);
        let off = p == Press::Off;
        let fade = if off { 0.45 } else { 0.0 };
        let ink = if off { hex(0x4f3230) } else { k.ink };
        let (iw, ih) = ui::icon_size(icon);
        let at = (bx + 21 - iw / 2, y + 18 - ih / 2);
        ui::icon_faded(c, icon, at.0, at.1, k.wood[1], fade);
        let tag = price.to_string();
        let tx = bx + bw - 5 - ui::width(&tag);
        ui::text(c, tx, y + 15, &tag, ink);
        ui::text(c, bx + (bw - ui::width(name)) / 2, y + 30, name, ink);
        // The key that picks it.
        c.rect(bx + 3, y + 3, 9, 11, O);
        c.rect(bx + 4, y + 4, 7, 9, k.paper);
        ui::text(c, bx + 6, y + 5, &(i + 4).to_string(), k.ink);
    }
}

/// A small note that slides in and out.
fn note(c: &mut Canvas, k: &Skin, icon: Icon, s: &str) {
    let w = ui::width(s) + 34;
    ui::paper(c, 8, 60, w, 23, k);
    ui::icon_mid(c, icon, 19, 71);
    ui::text(c, 31, 68, s, k.ink);
}

/// A face in a frame, `z` times its size in the world.
fn portrait(c: &mut Canvas, x: i32, y: i32, who: &str, id: u32, z: i32) {
    let book = book::embedded_book();
    let look = book.dressed(book.variant(who, id));
    let (w, h) = (WIDTH + 4, HEAD_ROWS + 5);
    let mut face = Canvas::filled(w, h, hex(0xa9d8ea));
    face.disc(3, h + 3, 7, hex(0x8fc46a));
    face.disc(w - 4, h + 4, 9, hex(0x7ab35a));
    look.draw(&mut face, 2, 2, Pose::default());
    let face = face.scaled(z);
    ui::slab(c, x, y, face.w + 6, face.h + 6, hex(0xfffaeb));
    c.draw(&face, x + 3, y + 3);
}

fn hearts(c: &mut Canvas, x: i32, y: i32, n: i32) {
    for i in 0..5 {
        let h = if i < n { Icon::Heart } else { Icon::NoHeart };
        ui::icon(c, h, x + i * 10, y);
    }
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

/// A labeled button; returns its right edge.
fn press(c: &mut Canvas, x: i32, y: i32, s: &str, k: &Skin, p: Press) -> i32 {
    let w = ui::width(s) + 18;
    let dip = ui::button(c, (x, y, w, 20), k, p);
    ui::text(c, x + 9, y + 6 + dip / 2, s, k.ink);
    x + w
}

/// Who a villager is and how they are, docked at the right.
fn inspect(c: &mut Canvas, k: &Skin) {
    let (w, h) = (178, 246);
    let (x, y) = (c.w - w - 8, 44);
    ui::paper(c, x, y, w, h, k);
    portrait(c, x + 9, y + 9, "gentle", 3, 3);
    let tx = x + 77;
    ui::title(c, tx, y + 13, "Wren", k.ink);
    ui::text(c, tx, y + 34, "Age 34", k.soft);
    ui::text(c, tx, y + 34 + LINE, "Kind, early riser", k.soft);
    close(c, x + w - 24, y + 5, k);

    let (x, w) = (x + 10, w - 20);
    let mut y = y + 76;
    rule(c, x, y, w, k);
    y += 6;
    let friends = [("Alder", 5, "Partner"), ("Juniper", 3, "Friend")];
    for (name, n, what) in friends {
        ui::text(c, x, y, name, k.ink);
        hearts(c, x + 62, y, n);
        ui::text(c, x + w - ui::width(what), y, what, k.soft);
        y += 12;
    }
    y += 2;
    rule(c, x, y, w, k);
    y += 6;
    for (l, s) in [
        ("Doing", "Picking berries"),
        ("Holds", "2 berries"),
        ("Home", "Hut 3, with Alder"),
    ] {
        ui::text(c, x, y, l, k.soft);
        ui::text(c, x + 62, y, s, k.ink);
        y += LINE;
    }
    y += 3;
    rule(c, x, y, w, k);
    y += 6;
    for (i, l, f) in [
        (Icon::Food, "Food", 0.82),
        (Icon::Rest, "Rest", 0.44),
        (Icon::Shelter, "Shelter", 0.95),
        (Icon::Company, "Company", 0.18),
    ] {
        ui::icon(c, i, x, y);
        ui::text(c, x + 14, y + 1, l, k.ink);
        ui::bar(c, x + 62, y, w - 62, f, k);
        y += 13;
    }
    let bx = press(c, x, y + 3, "Follow", k, Press::Normal);
    press(c, bx + 6, y + 3, "Rename", k, Press::Hover);
}

/// The stamp of a letter: a tree in a field, with toothed edges and half a
/// postmark.
fn stamp(c: &mut Canvas, x: i32, y: i32, k: &Skin) {
    c.rect(x, y, 34, 40, hex(0xfffaeb));
    for d in (0..34).step_by(4) {
        c.rect(x + d, y, 2, 1, k.paper);
        c.rect(x + d, y + 39, 2, 1, k.paper);
    }
    for d in (0..40).step_by(4) {
        c.rect(x, y + d, 1, 2, k.paper);
        c.rect(x + 33, y + d, 1, 2, k.paper);
    }
    c.rect(x + 4, y + 4, 26, 32, hex(0x9fd4ee));
    c.rect(x + 4, y + 26, 26, 10, hex(0x8fc46a));
    ui::icon(c, Icon::Forest, x + 11, y + 15);
    for r in [6.0_f32, 9.0] {
        for a in 0..48 {
            let t = a as f32 * std::f32::consts::TAU / 48.0;
            let px = x as f32 + 1.0 + r * t.cos();
            let py = (y + 28) as f32 + r * t.sin();
            c.blend(px.round() as i32, py.round() as i32, k.soft, 0.6);
        }
    }
}

/// A letter on ruled paper.
fn letter(c: &mut Canvas, k: &Skin) {
    let (w, h) = (268, 200);
    let (x, y) = ((c.w - w) / 2, (c.h - h) / 2 - 16);
    ui::paper(c, x, y, w, h, k);
    stamp(c, x + w - 48, y + 12, k);
    ui::title(c, x + 16, y + 14, "From Wren", k.ink);
    ui::text(c, x + 16, y + 36, "December 21, 2026", k.soft);
    let body = "Hello, friend. The snow came down all night, and this morning the \
                whole of Longstead was white. Alder and I walked out past the old \
                stones and found a robin sitting on the biggest one, as if it owned \
                the place. I thought you would like to know.";
    let ruled: [u8; 3] = std::array::from_fn(|i| {
        ((u16::from(k.paper[i]) * 2 + u16::from(k.paper_edge[i])) / 3) as u8
    });
    let mut ty = y + 64;
    for l in ui::wrap(body, w - 34) {
        c.rect(x + 14, ty + 10, w - 28, 1, ruled);
        ui::text(c, x + 16, ty, &l, k.ink);
        ty += 13;
    }
    let sign = "Your friend, Wren";
    ui::text(c, x + w - 18 - ui::width(sign), ty + 5, sign, k.ink);

    let by = y + h - 29;
    let count = "3 of 12";
    ui::button(c, (x + 12, by, 20, 20), k, Press::Normal);
    ui::icon(c, Icon::Left, x + 19, by + 6);
    let nx = ui::text(c, x + 38, by + 6, count, k.soft) + 7;
    ui::button(c, (nx, by, 20, 20), k, Press::Normal);
    ui::icon(c, Icon::Right, nx + 8, by + 6);
    let cw = ui::width("Close") + 18;
    press(c, x + w - 12 - cw, by, "Close", k, Press::Normal);
}

/// The shop: tabs like a card file, and its things on cards.
fn shop(c: &mut Canvas, k: &Skin, season: Season) {
    // As many cards across as the window has room for.
    let (cw, ch) = (74, 86);
    let across = ((c.w - 60) / (cw + 7)).clamp(4, 8);
    let w = across * (cw + 7) + 17;
    let h = ch + 62;
    let (x, y) = ((c.w - w) / 2, c.h - h - 8);
    let tabs = ["Always", "Today", "Town", "Yours"];
    let mut tx = x + 12;
    for (i, t) in tabs.into_iter().enumerate() {
        let tw = ui::width(t) + 20;
        let (up, ink, fill) = if i == 0 {
            (17, k.ink, k.paper)
        } else {
            (16, k.ink, k.paper_edge)
        };
        ui::slab(c, tx, y - up, tw, 30, fill);
        ui::text(c, tx + 10, y - up + 5, t, ink);
        tx += tw + 4;
    }
    ui::paper(c, x, y, w, h, k);
    // The front tab opens onto the page.
    c.rect(x + 13, y - 1, ui::width(tabs[0]) + 18, 4, k.paper);

    ui::title(c, x + 14, y + 9, "Shop", k.ink);
    let sx = x + 14 + ui::title_width("Shop") + 12;
    ui::icon(c, Icon::Sprig, sx, y + 11);
    ui::text(c, sx + 15, y + 14, "567 to spend", k.soft);
    close(c, x + w - 25, y + 7, k);
    for i in 0..across {
        let item: Item = decor::ALWAYS[i as usize + 2];
        let lift = i32::from(i == 1) * 2;
        let (cx, cy) = (x + 12 + i * (cw + 7), y + 32 - lift);
        ui::paper(c, cx, cy, cw, ch, k);
        let art = decor::card(item, season);
        let ax = cx + (cw - art.w) / 2;
        c.rect(ax - 1, cy + 6, art.w + 2, art.h + 2, k.paper_edge);
        c.draw(&art, ax, cy + 7);
        let (name, price) = label(item);
        ui::text(c, cx + (cw - ui::width(&name)) / 2, cy + 59, &name, k.ink);
        let tag = price.to_string();
        let px = cx + (cw - ui::width(&tag) - 15) / 2;
        ui::icon(c, Icon::Sprig, px, cy + 69);
        ui::text(c, px + 15, cy + 72, &tag, k.ink);
    }
    let fy = y + h - 18;
    let say = "Click a thing, then click where it goes";
    ui::text(c, x + 14, fy, say, k.soft);
    let page = "Page 1 of 2";
    ui::text(c, x + w - 34 - ui::width(page), fy, page, k.soft);
    ui::icon(c, Icon::Right, x + w - 26, fy);
}

fn render(view: View, window: (i32, i32), night: bool) -> Canvas {
    let k = ui::skin(night);
    let season = if night {
        Season::Winter
    } else {
        Season::Summer
    };
    let mut c = Canvas::new(window.0 / SCALE, window.1 / SCALE);
    // Enough for every power but the last, to show one that is out of reach.
    let sprigs = if view == View::Shop { 567 } else { 45 };
    sign(&mut c, &k, sprigs);
    let open = match view {
        View::Shop => Some(Icon::Shop),
        View::Letter => Some(Icon::Mail),
        _ => None,
    };
    corner(&mut c, &k, night, open);
    if view != View::Shop {
        belt(&mut c, &k, sprigs);
    }
    match view {
        View::Bars => note(&mut c, &k, Icon::Shelter, "A new hut is finished"),
        View::Inspect => inspect(&mut c, &k),
        View::Letter => letter(&mut c, &k),
        View::Shop => shop(&mut c, &k, season),
    }
    c.scaled(SCALE)
}

/// Every letter in both sizes, every button state, and every icon.
fn kit_sheet(night: bool) -> Canvas {
    let k = ui::skin(night);
    let back = if night { hex(0x4d5676) } else { hex(0x93c572) };
    let mut c = Canvas::filled(420, 214, back);
    ui::paper(&mut c, 8, 8, 404, 118, &k);
    ui::title(&mut c, 20, 16, "Longstead, Hamlet 0123456789", k.ink);
    let all: String = ('!'..='~').collect();
    ui::text(&mut c, 20, 42, &all[..47], k.ink);
    ui::text(&mut c, 20, 55, &all[47..], k.ink);
    let words = "The quick brown fox jumps over the lazy dog. Wren, age 34, at 7:45 AM.";
    ui::text(&mut c, 20, 71, words, k.ink);
    ui::text(&mut c, 20, 84, words, k.soft);
    ui::title(&mut c, 20, 100, "abcdefghijklmnopqrstuvwxyz", k.ink);
    ui::wood(&mut c, 8, 134, 404, 72, &k);
    let mut x = 18;
    for (s, p) in [
        ("Normal", Press::Normal),
        ("Pointed at", Press::Hover),
        ("Pressed", Press::Down),
        ("Can't afford", Press::Off),
    ] {
        x = press(&mut c, x, 142, s, &k, p) + 8;
    }
    let icons = [
        Icon::Sprig,
        Icon::People,
        Icon::Shop,
        Icon::Mail,
        Icon::Ledger,
        Icon::Land,
        Icon::Forest,
        Icon::Gift,
        Icon::Bless,
        Icon::Travel,
        Icon::Heart,
        Icon::NoHeart,
        Icon::Food,
        Icon::Rest,
        Icon::Shelter,
        Icon::Company,
        Icon::Left,
        Icon::Right,
        Icon::Close,
        Icon::Pause,
        Icon::Play,
    ];
    c.rect(16, 169, 388, 28, k.paper);
    for (i, icon) in icons.into_iter().enumerate() {
        ui::icon_mid(&mut c, icon, 28 + i as i32 * 18, 183);
    }
    c.scaled(3)
}

/// Writes every mockup beside `path`: `<path>-<view>-<width>-<light>.png`.
pub fn shots(path: &Path) -> Result<(), String> {
    let stem = path.with_extension("");
    let stem = stem.to_str().ok_or("the path must be valid UTF-8")?;
    for (night, light) in [(false, "day"), (true, "night")] {
        for (view, name) in VIEWS {
            for window in WINDOWS {
                let file = format!("{stem}-{name}-{}-{light}.png", window.0);
                preview::save_png(Path::new(&file), &render(view, window, night))?;
            }
        }
        let file = format!("{stem}-kit-{light}.png");
        preview::save_png(Path::new(&file), &kit_sheet(night))?;
    }
    Ok(())
}
