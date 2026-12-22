//! The parts the interface is made of, on one sheet, by day and by night:
//! every letter in both sizes, every state of a button, and every icon.

use std::path::Path;

use crate::art::canvas::{Canvas, hex};
use crate::art::preview;
use crate::art::ui_kit::{self as ui, Icon, Press};
use crate::hud;
use crate::ui::{BUTTON_H, button_w};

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
        hud::press(&mut c, (x, 142), (0, 0, button_w(s), BUTTON_H), s, &k, p);
        x += button_w(s) + 8;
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

/// Writes both sheets beside `path`: `<path>-day.png` and `<path>-night.png`.
pub fn shots(path: &Path) -> Result<(), String> {
    let stem = path.with_extension("");
    let stem = stem.to_str().ok_or("the path must be valid UTF-8")?;
    for (night, light) in [(false, "day"), (true, "night")] {
        let file = format!("{stem}-{light}.png");
        preview::save_png(Path::new(&file), &kit_sheet(night))?;
    }
    Ok(())
}
