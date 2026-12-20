//! Top bar (the wallet, population, settlement, date, stockpile, shop, mail,
//! speed buttons), the power bar along the bottom, the villager and building
//! inspect panel, the chronicle, the rename box, and the centered panel for
//! catching up, letters, and the daily card. Layout is computed from
//! the screen size alone, so
//! the same rectangles serve hit-testing (before the camera sees the mouse)
//! and drawing.

use std::fmt::Write as _;

use macroquad::prelude::*;
use terrarium_core::camp::Building;
use terrarium_core::player::{POWERS, PowerKind};
use terrarium_core::villager::{NEED_MAX, NEEDS, NeedKind, Villager};
use terrarium_core::{SimConfig, SimState};

use crate::font::{ADVANCE, Font, LINE};
use crate::naming::NameEntry;
use crate::render::entities::{good_color, shirt};
use crate::story::{
    building_lines, chronicle_line, fit_chars, lineage_lines, neighbor_lines, settlement_text,
    top_date_text,
};

/// Speed multipliers for the 1, 2, 3 keys and the speed buttons.
pub const SPEEDS: [u32; 3] = [1, 2, 4];
const BUTTON_LABELS: [&str; 4] = ["||", "1x", "2x", "4x"];
const PANEL_CHARS: f32 = 34.0;
/// Name, traits, neighbor lines (personality and hearts, chatter, a wish),
/// doing, holding, home, and lineage.
const PANEL_TEXT_LINES: f32 = 17.0;
/// Widest chronicle line, in characters, when the screen allows.
const CHRONICLE_CHARS: f32 = 52.0;
/// Keys for the powers, in `POWERS` order.
pub const POWER_KEYS: [&str; 5] = ["4", "5", "6", "7", "8"];
/// Widest power button label, in characters ("8 Travel").
const POWER_CHARS: f32 = 8.0;
/// The mail button is sized for its widest label.
const MAIL_WIDEST: &str = "Mail 99";
const SHOP_LABEL: &str = "Shop";
/// The wallet is sized for the most it can hold.
const WALLET_WIDEST: &str = "99999";
/// Between the sprig and its amount, in font pixels.
const SPRIG_GAP: f32 = 3.0;
/// Widest centered panel line, in characters, when the screen allows.
const MODAL_CHARS: f32 = 56.0;

const BAR_BG: Color = Color::new(0.08, 0.09, 0.11, 0.82);
const HEART: Color = Color::new(0.96, 0.62, 0.70, 1.0);
const PANEL_BG: Color = Color::new(0.08, 0.09, 0.11, 0.88);
pub const BUTTON_BG: Color = Color::new(0.22, 0.24, 0.28, 1.0);
pub const BUTTON_ON: Color = Color::new(0.86, 0.72, 0.32, 1.0);
pub const TEXT: Color = Color::new(0.94, 0.94, 0.92, 1.0);
pub const DIM: Color = Color::new(0.66, 0.68, 0.70, 1.0);
const BUTTON_OFF: Color = Color::new(0.14, 0.15, 0.18, 1.0);
const TEXT_OFF: Color = Color::new(0.48, 0.50, 0.52, 1.0);

/// Short label for a power button.
pub fn power_label(kind: PowerKind) -> &'static str {
    match kind {
        PowerKind::Terraform => "Land",
        PowerKind::Forest => "Forest",
        PowerKind::Cache => "Gift",
        PowerKind::Bless => "Bless",
        PowerKind::Traveler => "Travel",
    }
}

/// How to use a power, shown while it is hovered or armed.
pub fn power_hint(kind: PowerKind) -> &'static str {
    match kind {
        PowerKind::Terraform => "click raises land, Shift+click lowers it",
        PowerKind::Forest => "click to plant trees on bare grass",
        PowerKind::Cache => "food, wood, and stone appear at the camp",
        PowerKind::Bless => "berries near the camp regrow faster",
        PowerKind::Traveler => "a newcomer arrives on the coast",
    }
}

/// The top bar's first segment; it is always shown.
pub fn status_text(villagers: usize) -> String {
    format!("Pop {villagers}")
}

/// A power's name, how to use it, and its price.
pub fn hint_text(kind: PowerKind, cfg: &SimConfig) -> String {
    format!(
        "{}: {} ({} {})",
        kind.name(),
        power_hint(kind),
        cfg.powers.cost(kind),
        cfg.economy.name
    )
}

/// The sprig drawn beside amounts, one font pixel a cell: `l` leaf, `d` the
/// leaf's shaded side, `s` stem.
#[rustfmt::skip]
const SPRIG: [&str; 7] = [
    "....ll.",
    "ll.lld.",
    "lldsd..",
    ".dds.ll",
    "...slld",
    "...sdd.",
    "..s....",
];
/// Cells across and down the sprig.
const SPRIG_SIZE: f32 = 7.0;

fn sprig_color(cell: char) -> Option<Color> {
    match cell {
        'l' => Some(Color::new(0.62, 0.86, 0.42, 1.0)),
        'd' => Some(Color::new(0.36, 0.64, 0.32, 1.0)),
        's' => Some(Color::new(0.66, 0.52, 0.34, 1.0)),
        _ => None,
    }
}

/// The sprig's cells as (across, down, color), for pictures made without a
/// window.
pub fn sprig_cells() -> Vec<(i32, i32, [u8; 3])> {
    let mut cells = Vec::new();
    for (row, line) in SPRIG.iter().enumerate() {
        for (col, cell) in line.chars().enumerate() {
            if let Some(c) = sprig_color(cell) {
                let rgb = [c.r, c.g, c.b].map(|v| (v * 255.0).round() as u8);
                cells.push((col as i32, row as i32, rgb));
            }
        }
    }
    cells
}

fn draw_sprig(x: f32, y: f32, s: f32) {
    for (row, cells) in SPRIG.iter().enumerate() {
        for (col, cell) in cells.chars().enumerate() {
            if let Some(c) = sprig_color(cell) {
                draw_rectangle(x + col as f32 * s, y + row as f32 * s, s, s, c);
            }
        }
    }
}

/// The sprig and an amount. `price_width` says how wide.
pub fn draw_price(font: &Font, x: f32, y: f32, s: f32, n: u32, ink: Color) {
    draw_sprig(x, y, s);
    font.draw(&n.to_string(), x + (SPRIG_SIZE + SPRIG_GAP) * s, y, s, ink);
}

pub fn price_width(n: u32, s: f32) -> f32 {
    (SPRIG_SIZE + SPRIG_GAP) * s + Font::width(&n.to_string(), s)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAction {
    TogglePause,
    SetSpeed(usize),
    CloseInspect,
    Power(PowerKind),
    /// Open or close the mailbox.
    Mail,
    /// Open or close the ledger.
    Wallet,
    /// Open or close the shop.
    Shop,
    SkipCatchUp,
    ClaimGift,
    /// Plant Sprigs in the open hole.
    Plant,
    OlderLetter,
    NewerLetter,
    /// Close the letter, or put the daily card off until tomorrow.
    CloseModal,
    /// Swallowed click on a panel background.
    Nothing,
}

/// What the centered panel shows. While it is open it takes every click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modal {
    CatchingUp,
    Letter,
    Ledger,
    /// The open hole: plant in it, or leave it.
    Hole,
    Card,
}

impl Modal {
    fn buttons(self) -> &'static [(&'static str, UiAction)] {
        match self {
            Modal::CatchingUp => &[("Skip", UiAction::SkipCatchUp)],
            Modal::Letter => &[
                ("Older", UiAction::OlderLetter),
                ("Newer", UiAction::NewerLetter),
                ("Close", UiAction::CloseModal),
            ],
            Modal::Ledger => &[("Close", UiAction::CloseModal)],
            Modal::Hole => &[
                ("Plant", UiAction::Plant),
                ("Leave it", UiAction::CloseModal),
            ],
            Modal::Card => &[
                ("Claim gift", UiAction::ClaimGift),
                ("Later", UiAction::CloseModal),
            ],
        }
    }
}

/// The daily card shows while today's gift waits, unless the player put it
/// off today.
pub fn card_due(gift_ready: bool, today: i64, put_off: Option<i64>) -> bool {
    gift_ready && put_off != Some(today)
}

/// The letter to show after Older (`older`) or Newer from `index`, staying
/// within a mailbox of `len` letters (oldest first).
pub fn browse(index: usize, older: bool, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    let i = index.min(len - 1);
    if older {
        i.saturating_sub(1)
    } else {
        (i + 1).min(len - 1)
    }
}

/// Largest scroll (entries skipped from the newest) that still fills `rows`.
pub fn max_scroll(len: usize, rows: usize) -> usize {
    len.saturating_sub(rows)
}

/// Chronicle entry indices to show, newest first, after skipping `scroll`
/// of the newest (clamped so the panel stays full).
pub fn chronicle_window(len: usize, scroll: usize, rows: usize) -> Vec<usize> {
    let scroll = scroll.min(max_scroll(len, rows));
    (0..rows)
        .filter_map(|i| len.checked_sub(1 + scroll + i))
        .collect()
}

/// UI scale in screen pixels per font pixel: 2 at 100% display scaling.
pub fn ui_scale(dpi: f32) -> f32 {
    (2.0 * dpi).round().max(2.0)
}

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub s: f32,
    pad: f32,
    /// Smaller scale for the inspect panel, so it does not bury the map.
    ps: f32,
    pub bar: Rect,
    buttons: [Rect; 4],
    /// Power buttons along the bottom, in `POWERS` order.
    powers: [Rect; 5],
    power_bar: Rect,
    panel: Option<Rect>,
    close: Option<Rect>,
    /// The chronicle (C), down the right side.
    chronicle: Option<Rect>,
    /// Mail button (M), in the top bar before the speed buttons.
    pub mail: Rect,
    /// The wallet (L), first in the top bar.
    pub wallet: Rect,
    /// Shop button (B), before the mail.
    pub shop: Rect,
    /// Centered panel for catching up, a letter, or the daily card.
    pub modal: Option<Rect>,
    modal_kind: Option<Modal>,
    modal_buttons: [Rect; 3],
    screen_h: f32,
}

impl Layout {
    pub fn new(screen: Vec2, s: f32, inspecting: bool) -> Self {
        let pad = 3.0 * s;
        let bar_h = (LINE * s + 2.0 * pad).round();
        let bar = Rect::new(0.0, 0.0, screen.x, bar_h);

        let mut buttons = [Rect::default(); 4];
        let mut x = screen.x - pad;
        for (i, label) in BUTTON_LABELS.iter().enumerate().rev() {
            let w = Font::width(label, s) + 2.0 * pad;
            x -= w;
            buttons[i] = Rect::new(x, pad * 0.5, w, bar_h - pad);
            x -= pad * 0.5;
        }

        let mut powers = [Rect::default(); 5];
        let bw = POWER_CHARS * ADVANCE * s + 2.0 * pad;
        let bh = (2.0 * LINE * s + 2.0 * pad).round();
        let gap = pad;
        let total = POWERS.len() as f32 * (bw + gap) - gap;
        let x0 = ((screen.x - total) * 0.5).max(0.0).round();
        let by = screen.y - bh - pad;
        for (i, r) in powers.iter_mut().enumerate() {
            *r = Rect::new(x0 + i as f32 * (bw + gap), by, bw, bh);
        }
        let power_bar = Rect::new(x0 - pad, by - pad, total + 2.0 * pad, bh + 2.0 * pad);

        let ps = (s * 2.0 / 3.0).round().max(2.0);
        let (panel, close) = if inspecting {
            let pp = 3.0 * ps;
            let w = PANEL_CHARS * ADVANCE * ps + 2.0 * pp;
            let want = (PANEL_TEXT_LINES + NEEDS.len() as f32) * LINE * ps + 3.0 * pp;
            // Bottom-left, above the power bar and clear of the top bar. In a
            // small window it is shorter, and the rows that do not fit are
            // left out (`draw_panel`).
            let room = (power_bar.y - pad - (bar_h + pad)).max(0.0);
            let h = want.min(room);
            let y = power_bar.y - h - pad;
            let p = Rect::new(pad, y, w, h);
            let cw = Font::width("x", ps) + 2.0 * pp;
            let c = Rect::new(p.x + p.w - cw, p.y, cw, LINE * ps + pp);
            (Some(p), Some(c))
        } else {
            (None, None)
        };
        let mut l = Self {
            s,
            pad,
            ps,
            bar,
            buttons,
            powers,
            power_bar,
            panel,
            close,
            chronicle: None,
            mail: Rect::default(),
            shop: Rect::default(),
            wallet: Rect::new(
                pad * 0.5,
                pad * 0.5,
                (SPRIG_SIZE + SPRIG_GAP) * s + Font::width(WALLET_WIDEST, s) + 2.0 * pad,
                bar_h - pad,
            ),
            modal: None,
            modal_kind: None,
            modal_buttons: [Rect::default(); 3],
            screen_h: screen.y,
        };
        l.place_mail();
        l
    }

    /// The mail button sits just before the speed buttons (or at the bar's
    /// right edge when they are hidden), and the Shop button before it.
    fn place_mail(&mut self) {
        let pad = self.pad;
        let w = Font::width(MAIL_WIDEST, self.s) + 2.0 * pad;
        let right = if self.buttons[0].w > 0.0 {
            self.buttons[0].x - pad * 0.5
        } else {
            self.bar.w - pad
        };
        self.mail = Rect::new(right - w, pad * 0.5, w, self.bar.h - pad);
        let w = Font::width(SHOP_LABEL, self.s) + 2.0 * pad;
        self.shop = Rect::new(self.mail.x - pad * 0.5 - w, pad * 0.5, w, self.mail.h);
    }

    /// Add the centered panel for `kind`, tall enough for `lines` lines of
    /// text and its buttons when the screen allows.
    pub fn with_modal(mut self, kind: Option<Modal>, lines: usize) -> Self {
        self.modal_kind = kind;
        let Some(kind) = kind else {
            self.modal = None;
            return self;
        };
        let (s, pad) = (self.s, self.pad);
        let line = LINE * s;
        let button_h = line + pad;
        let w = (MODAL_CHARS * ADVANCE * s + 2.0 * pad).min(self.bar.w - 2.0 * pad);
        let (top, bottom) = (self.bar.h + pad, self.screen_h - pad);
        let want = lines as f32 * line + button_h + 3.0 * pad;
        let h = want.min(bottom - top);
        let x = ((self.bar.w - w) * 0.5).round();
        let y = (top + (bottom - top - h) * 0.5).round();
        self.modal = Some(Rect::new(x, y, w, h));
        let mut bx = x + w - pad;
        for (i, (label, _)) in kind.buttons().iter().enumerate().rev() {
            let bw = Font::width(label, s) + 2.0 * pad;
            bx -= bw;
            self.modal_buttons[i] = Rect::new(bx, y + h - pad - button_h, bw, button_h);
            bx -= pad;
        }
        self
    }

    /// Text lines that fit in the centered panel above its buttons.
    pub fn modal_rows(&self) -> usize {
        self.modal.map_or(0, |m| {
            let line = LINE * self.s;
            ((m.h - line - 4.0 * self.pad) / line).floor().max(0.0) as usize
        })
    }

    /// Characters that fit on one line of the centered panel.
    pub fn modal_chars(&self) -> usize {
        self.modal.map_or(0, |m| {
            ((m.w - 2.0 * self.pad) / (ADVANCE * self.s))
                .floor()
                .max(0.0) as usize
        })
    }

    /// The centered panel's buttons: where, label, and action.
    pub fn modal_buttons(&self) -> impl Iterator<Item = (Rect, &'static str, UiAction)> + '_ {
        let labels: &[(&str, UiAction)] = self.modal_kind.map_or(&[], Modal::buttons);
        labels
            .iter()
            .zip(self.modal_buttons)
            .map(|(&(label, action), r)| (r, label, action))
    }

    /// Add the chronicle panel: right of the inspect panel, between the top
    /// bar and the power hint line, as wide as `CHRONICLE_CHARS` allows.
    pub fn with_chronicle(mut self, open: bool) -> Self {
        if !open {
            self.chronicle = None;
            return self;
        }
        let pp = 3.0 * self.ps;
        let screen_w = self.bar.w;
        let want = CHRONICLE_CHARS * ADVANCE * self.ps + 2.0 * pp;
        let left = self.panel.map_or(self.pad, |p| p.x + p.w + self.pad);
        let x = (screen_w - self.pad - want).max(left);
        let y = self.bar.h + self.pad;
        let bottom = self.power_bar.y - LINE * self.s - 2.0 * self.pad;
        self.chronicle = Some(Rect::new(x, y, screen_w - self.pad - x, bottom - y));
        self
    }

    /// Entry lines that fit in the chronicle panel under its header.
    pub fn chronicle_rows(&self) -> usize {
        self.chronicle.map_or(0, |c| {
            let pp = 3.0 * self.ps;
            let line = LINE * self.ps;
            ((c.h - 2.0 * pp - 1.5 * line) / line).floor().max(0.0) as usize
        })
    }

    /// Characters that fit on one chronicle line.
    pub fn chronicle_chars(&self) -> usize {
        self.chronicle.map_or(0, |c| {
            ((c.w - 6.0 * self.ps) / (ADVANCE * self.ps))
                .floor()
                .max(0.0) as usize
        })
    }

    pub fn over_chronicle(&self, p: Vec2) -> bool {
        self.chronicle.is_some_and(|c| c.contains(p))
    }

    /// True if `p` is over any UI element (the camera must ignore it).
    pub fn contains(&self, p: Vec2) -> bool {
        self.modal.is_some()
            || self.bar.contains(p)
            || self.power_bar.contains(p)
            || self.panel.is_some_and(|r| r.contains(p))
            || self.over_chronicle(p)
    }

    /// Show the pause and speed buttons (developers only: the world keeps
    /// the player's time). Hidden, they take no room and no clicks.
    pub fn with_speed_controls(mut self, shown: bool) -> Self {
        if !shown {
            let edge = Rect::new(self.bar.w, 0.0, 0.0, 0.0);
            self.buttons = [edge; 4];
        }
        self.place_mail();
        self
    }

    /// Left edge for top bar text (after the wallet).
    pub fn text_start(&self) -> f32 {
        self.wallet.x + self.wallet.w + 2.0 * self.pad
    }

    /// Right edge for top bar text (the Shop button starts after it).
    pub fn text_limit(&self) -> f32 {
        self.shop.x - self.pad
    }

    /// The power whose button is under `p`.
    pub fn power_at(&self, p: Vec2) -> Option<PowerKind> {
        self.powers
            .iter()
            .position(|b| b.contains(p))
            .map(|i| POWERS[i])
    }

    /// The top of the power bar.
    pub fn power_top(&self) -> f32 {
        self.power_bar.y
    }

    /// Where the line of hints just above the power bar goes.
    pub fn hint_y(&self) -> f32 {
        self.power_bar.y - LINE * self.s - self.pad
    }

    /// Lowest y for centered notices, so they stay above the hint line and
    /// the power bar.
    pub fn notice_bottom(&self) -> f32 {
        self.power_bar.y - LINE * self.s - 3.0 * self.pad
    }

    pub fn click(&self, p: Vec2) -> Option<UiAction> {
        if self.modal.is_some() {
            let hit = self.modal_buttons().find(|(r, _, _)| r.contains(p));
            return Some(hit.map_or(UiAction::Nothing, |(_, _, a)| a));
        }
        if self.mail.contains(p) {
            return Some(UiAction::Mail);
        }
        if self.shop.contains(p) {
            return Some(UiAction::Shop);
        }
        if self.wallet.contains(p) {
            return Some(UiAction::Wallet);
        }
        if let Some(k) = self.power_at(p) {
            return Some(UiAction::Power(k));
        }
        if let Some(i) = self.buttons.iter().position(|b| b.contains(p)) {
            return Some(if i == 0 {
                UiAction::TogglePause
            } else {
                UiAction::SetSpeed(i - 1)
            });
        }
        if self.close.is_some_and(|c| c.contains(p)) {
            return Some(UiAction::CloseInspect);
        }
        self.contains(p).then_some(UiAction::Nothing)
    }
}

pub struct Ui {
    text: String,
}

/// Interaction state the HUD reflects.
pub struct HudState<'a> {
    /// Index into `SPEEDS`, or None while paused.
    pub speed: Option<usize>,
    pub selected: Option<&'a Villager>,
    pub building: Option<&'a Building>,
    pub following: bool,
    /// Newest chronicle entries skipped (scrolled past).
    pub chronicle_scroll: usize,
    pub naming: Option<&'a NameEntry>,
    pub armed: Option<PowerKind>,
    pub shop_open: bool,
    pub mouse: Vec2,
    /// The centered panel's lines and (catching up) progress; the layout
    /// says which panel it is.
    pub modal_lines: &'a [String],
    pub progress: Option<f32>,
}

impl Ui {
    pub fn new() -> Self {
        Self {
            text: String::with_capacity(256),
        }
    }

    pub fn draw(
        &mut self,
        l: &Layout,
        font: &Font,
        sim: &SimState,
        cfg: &SimConfig,
        st: &HudState,
    ) {
        let (s, pad) = (l.s, l.pad);
        let speed = st.speed;
        draw_rectangle(l.bar.x, l.bar.y, l.bar.w, l.bar.h, BAR_BG);

        // Segments in priority order; those that do not fit before the
        // buttons are dropped rather than drawn underneath them.
        let cal = sim.calendar(cfg);
        let housed = sim.villagers.iter().filter(|v| v.home.is_some()).count();
        let limit = l.text_limit();
        let gap = 3.0 * ADVANCE * s;
        let mut x = l.text_start();
        for seg in 0..4 {
            self.text.clear();
            let _ = match seg {
                0 => {
                    self.text.push_str(&status_text(sim.villagers.len()));
                    Ok(())
                }
                1 => {
                    self.text.push_str(&settlement_text(&sim.settlement));
                    Ok(())
                }
                2 => {
                    self.text.push_str(&top_date_text(&cal));
                    Ok(())
                }
                _ => write!(
                    self.text,
                    "Food {}  Wood {}  Stone {}  Housed {housed}",
                    sim.camp.food, sim.camp.wood, sim.camp.stone
                ),
            };
            let w = Font::width(&self.text, s);
            if x + w > limit {
                break;
            }
            // Level with the text in the wallet and the buttons.
            font.draw(&self.text, x, (l.bar.h - 7.0 * s) * 0.5, s, TEXT);
            x += w + gap;
        }

        for (i, (b, label)) in l.buttons.iter().zip(BUTTON_LABELS).enumerate() {
            if b.w <= 0.0 {
                continue;
            }
            let on = if i == 0 {
                speed.is_none()
            } else {
                speed == Some(i - 1)
            };
            draw_rectangle(b.x, b.y, b.w, b.h, if on { BUTTON_ON } else { BUTTON_BG });
            let tc = if on { BLACK } else { TEXT };
            let ty = b.y + (b.h - 7.0 * s) * 0.5;
            font.draw(label, b.x + pad, ty, s, tc);
        }

        let unread = sim.mailbox.unread();
        let m = l.mail;
        draw_rectangle(
            m.x,
            m.y,
            m.w,
            m.h,
            if unread > 0 { BUTTON_ON } else { BUTTON_BG },
        );
        self.text.clear();
        if unread > 0 {
            let _ = write!(self.text, "Mail {}", unread.min(99));
        } else {
            self.text.push_str("Mail");
        }
        let tc = if unread > 0 { BLACK } else { TEXT };
        font.draw(&self.text, m.x + pad, m.y + (m.h - 7.0 * s) * 0.5, s, tc);

        let b = l.shop;
        let (bg, tc) = if st.shop_open {
            (BUTTON_ON, BLACK)
        } else {
            (BUTTON_BG, TEXT)
        };
        draw_rectangle(b.x, b.y, b.w, b.h, bg);
        font.draw(SHOP_LABEL, b.x + pad, b.y + (b.h - 7.0 * s) * 0.5, s, tc);

        let w = l.wallet;
        draw_rectangle(w.x, w.y, w.w, w.h, BUTTON_BG);
        let y = w.y + (w.h - 7.0 * s) * 0.5;
        draw_sprig(w.x + pad, y, s);
        self.text.clear();
        let _ = write!(self.text, "{}", sim.overseer.sprigs());
        let tx = w.x + pad + (SPRIG_SIZE + SPRIG_GAP) * s;
        font.draw(&self.text, tx, y, s, TEXT);
        if l.modal.is_none() && w.contains(st.mouse) {
            let tip = format!("{}: see what the village earned (L)", cfg.economy.name);
            let (tw, ty) = (Font::width(&tip, s) + 2.0 * pad, l.bar.h + pad * 0.5);
            draw_rectangle(w.x, ty, tw, LINE * s + pad, PANEL_BG);
            font.draw(&tip, w.x + pad, ty + pad * 0.5, s, TEXT);
        }

        self.draw_powers(l, font, sim, cfg, st);

        if let Some(v) = st.selected {
            self.draw_panel(l, font, sim, cfg, v, st.following);
        } else if let Some(b) = st.building {
            draw_building_panel(l, font, sim, cfg, b);
        }
        draw_chronicle(l, font, sim, cfg, st.chronicle_scroll);
        if let Some(n) = st.naming {
            draw_name_entry(l, font, n);
        }
        draw_modal(l, font, st);
    }

    fn draw_powers(
        &mut self,
        l: &Layout,
        font: &Font,
        sim: &SimState,
        cfg: &SimConfig,
        st: &HudState,
    ) {
        let (s, pad) = (l.s, l.pad);
        let r = l.power_bar;
        draw_rectangle(r.x, r.y, r.w, r.h, BAR_BG);
        let sprigs = sim.overseer.sprigs();
        let ticks_per_hour = u64::from(cfg.time.ticks_per_day / 24).max(1);
        for ((b, kind), key) in l.powers.iter().zip(POWERS).zip(POWER_KEYS) {
            let cost = cfg.powers.cost(kind);
            let wait = sim.player.cooldown_left(kind, sim.tick);
            let usable = wait == 0 && sprigs >= cost;
            let on = st.armed == Some(kind);
            let bg = if on {
                BUTTON_ON
            } else if usable {
                BUTTON_BG
            } else {
                BUTTON_OFF
            };
            draw_rectangle(b.x, b.y, b.w, b.h, bg);
            let tc = if on {
                BLACK
            } else if usable {
                TEXT
            } else {
                TEXT_OFF
            };
            self.text.clear();
            let _ = write!(self.text, "{key} {}", power_label(kind));
            font.draw(&self.text, b.x + pad, b.y + pad, s, tc);
            self.text.clear();
            if wait > 0 {
                let _ = write!(self.text, "{}h", wait.div_ceil(ticks_per_hour));
            } else {
                let _ = write!(self.text, "{cost}");
            }
            let (mut tx, ty) = (b.x + pad, b.y + pad + LINE * s);
            if wait == 0 {
                draw_sprig(tx, ty, s);
                tx += (SPRIG_SIZE + SPRIG_GAP) * s;
            }
            font.draw(&self.text, tx, ty, s, if on { BLACK } else { DIM });
        }

        // Usage hint for the hovered power, else the armed one.
        let Some(kind) = l.power_at(st.mouse).or(st.armed) else {
            return;
        };
        self.text.clear();
        self.text.push_str(&hint_text(kind, cfg));
        if st.armed == Some(kind) {
            self.text.push_str(". Right-click or Esc to stop");
        }
        let mut hs = s;
        while hs > 1.0 && Font::width(&self.text, hs) + 2.0 * pad > l.bar.w {
            hs -= 1.0;
        }
        let w = Font::width(&self.text, hs);
        let (x, y) = (((l.bar.w - w) * 0.5).max(pad), r.y - LINE * hs - pad);
        draw_rectangle(
            x - pad,
            y - pad * 0.5,
            w + 2.0 * pad,
            LINE * hs + pad,
            PANEL_BG,
        );
        font.draw(&self.text, x, y, hs, TEXT);
    }

    fn draw_panel(
        &mut self,
        l: &Layout,
        font: &Font,
        sim: &SimState,
        cfg: &SimConfig,
        v: &Villager,
        following: bool,
    ) {
        let Some(p) = l.panel else {
            return;
        };
        let (s, pad) = (l.ps, 3.0 * l.ps);
        draw_rectangle(p.x, p.y, p.w, p.h, PANEL_BG);
        draw_rectangle(p.x, p.y, 2.0 * s, p.h, shirt(v.id));
        if let Some(c) = l.close {
            font.draw("x", c.x + pad, c.y + pad, s, DIM);
        }

        let line = LINE * s;
        let bottom = p.y + p.h - pad;
        let fits = |y: f32| y + line <= bottom;
        let (x, mut y) = (p.x + pad + 2.0 * s, p.y + pad);
        let age = v.age_years(sim.tick, &cfg.time);
        self.text.clear();
        let _ = write!(self.text, "{}, age {age}", v.name);
        font.draw(&self.text, x, y, s, TEXT);
        y += line;

        self.text.clear();
        for (i, t) in v.traits.iter().enumerate() {
            if i > 0 {
                self.text.push_str(", ");
            }
            self.text.push_str(t.name());
        }
        font.draw(&self.text, x, y, s, DIM);
        y += line;

        let chars = ((p.w - (x - p.x) - pad) / (ADVANCE * s)).floor().max(0.0) as usize;
        // At most six neighbor lines, so the panel never overflows.
        for (i, text) in neighbor_lines(sim, v, cfg, chars)
            .into_iter()
            .take(6)
            .enumerate()
        {
            if fits(y) {
                let color = if i == 0 { HEART } else { DIM };
                font.draw(&text, x, y, s, color);
            }
            y += line;
        }
        y += line * 0.5;
        if !fits(y) {
            return;
        }

        let doing = if v.sleeping {
            "Sleeping"
        } else {
            v.task.action.name()
        };
        self.text.clear();
        let _ = write!(self.text, "Doing:  {doing}");
        font.draw(&self.text, x, y, s, TEXT);
        y += line;
        if !fits(y) {
            return;
        }

        self.text.clear();
        match v.carrying {
            Some((g, n)) => {
                let _ = write!(self.text, "Holds:  {n} {}", g.name());
                draw_rectangle(
                    x + Font::width(&self.text, s) + 2.0 * s,
                    y + s,
                    5.0 * s,
                    5.0 * s,
                    good_color(g),
                );
            }
            None => self.text.push_str("Holds:  nothing"),
        }
        font.draw(&self.text, x, y, s, TEXT);
        y += line;
        if !fits(y) {
            return;
        }

        self.text.clear();
        match v.home {
            Some(id) => {
                let _ = write!(self.text, "Home:   hut {}", id + 1);
            }
            None => self.text.push_str("Home:   none yet"),
        }
        font.draw(&self.text, x, y, s, TEXT);
        y += line;

        for text in lineage_lines(sim, v, cfg) {
            if fits(y) {
                font.draw(&fit_chars(&text, chars), x, y, s, TEXT);
            }
            y += line;
        }
        y += line * 0.5;

        let label_w = 8.0 * ADVANCE * s;
        let bar_w = p.w - (x - p.x) - label_w - pad;
        for n in NEEDS {
            if !fits(y) {
                return;
            }
            font.draw(need_name(n), x, y, s, DIM);
            let frac = v.need(n) as f32 / NEED_MAX as f32;
            let (bx, by, bh) = (x + label_w, y + s, 5.0 * s);
            draw_rectangle(bx, by, bar_w, bh, Color::new(1.0, 1.0, 1.0, 0.12));
            draw_rectangle(bx, by, bar_w * frac, bh, need_color(frac));
            y += line;
        }
        let follow = if following {
            "F: stop following  N: rename"
        } else {
            "F: follow  N: rename"
        };
        if fits(y + line * 0.5) {
            font.draw(follow, x, y + line * 0.5, s, DIM);
        }
    }
}

/// Inspect panel for a building: what it is and how it is doing.
fn draw_building_panel(l: &Layout, font: &Font, sim: &SimState, cfg: &SimConfig, b: &Building) {
    let Some(p) = l.panel else {
        return;
    };
    let (s, pad) = (l.ps, 3.0 * l.ps);
    draw_rectangle(p.x, p.y, p.w, p.h, PANEL_BG);
    if let Some(c) = l.close {
        font.draw("x", c.x + pad, c.y + pad, s, DIM);
    }
    let chars = ((p.w - 2.0 * pad) / (ADVANCE * s)).floor().max(0.0) as usize;
    let (x, mut y) = (p.x + pad, p.y + pad);
    for (i, text) in building_lines(sim, b, cfg).iter().enumerate() {
        font.draw(
            &fit_chars(text, chars),
            x,
            y,
            s,
            if i == 0 { TEXT } else { DIM },
        );
        y += LINE * s * if i == 0 { 1.5 } else { 1.0 };
    }
}

/// The chronicle (C): newest first, scrolled by the mouse wheel.
fn draw_chronicle(l: &Layout, font: &Font, sim: &SimState, cfg: &SimConfig, scroll: usize) {
    let Some(c) = l.chronicle else {
        return;
    };
    let (s, pad) = (l.ps, 3.0 * l.ps);
    draw_rectangle(c.x, c.y, c.w, c.h, PANEL_BG);
    let chars = l.chronicle_chars();
    let line = LINE * s;
    let (x, mut y) = (c.x + pad, c.y + pad);
    let title = format!("Chronicle of {} (C closes)", sim.settlement.name);
    font.draw(&fit_chars(&title, chars), x, y, s, TEXT);
    y += line * 1.5;
    let entries: Vec<_> = sim.chronicle.entries().collect();
    for (row, i) in chronicle_window(entries.len(), scroll, l.chronicle_rows())
        .into_iter()
        .enumerate()
    {
        let text = chronicle_line(entries[i], &sim.clock, &cfg.time);
        let color = if row == 0 && scroll == 0 { TEXT } else { DIM };
        font.draw(&fit_chars(&text, chars), x, y, s, color);
        y += line;
    }
}

/// The rename box (N), centered over the map.
/// The centered panel: a dimmed world behind it, its lines (the first as a
/// heading), a progress bar while catching up, and its buttons.
fn draw_modal(l: &Layout, font: &Font, st: &HudState) {
    let Some(m) = l.modal else {
        return;
    };
    let (s, pad) = (l.s, l.pad);
    let line = LINE * s;
    draw_rectangle(
        0.0,
        0.0,
        l.bar.w,
        l.screen_h,
        Color::new(0.0, 0.0, 0.0, 0.35),
    );
    draw_rectangle(m.x, m.y, m.w, m.h, PANEL_BG);
    let chars = l.modal_chars();
    let mut y = m.y + pad;
    for (i, text) in st.modal_lines.iter().take(l.modal_rows()).enumerate() {
        font.draw(
            &fit_chars(text, chars),
            m.x + pad,
            y,
            s,
            if i == 0 { TEXT } else { DIM },
        );
        y += if i == 0 { line * 1.5 } else { line };
        if i == 0
            && let Some(p) = st.progress
        {
            let w = m.w - 2.0 * pad;
            draw_rectangle(m.x + pad, y, w, 5.0 * s, Color::new(1.0, 1.0, 1.0, 0.12));
            draw_rectangle(m.x + pad, y, w * p.clamp(0.0, 1.0), 5.0 * s, BUTTON_ON);
            y += line;
        }
    }
    for (r, label, _) in l.modal_buttons() {
        draw_rectangle(r.x, r.y, r.w, r.h, BUTTON_BG);
        font.draw(label, r.x + pad, r.y + (r.h - 7.0 * s) * 0.5, s, TEXT);
    }
}

fn draw_name_entry(l: &Layout, font: &Font, n: &NameEntry) {
    let (s, pad) = (l.s, l.pad);
    let first = format!("{}: {}_", n.prompt(), n.text());
    let second = "Enter saves, Esc cancels";
    let w = Font::width(&first, s).max(Font::width(second, s)) + 2.0 * pad;
    let h = 2.0 * LINE * s + 2.0 * pad;
    let x = ((l.bar.w - w) * 0.5).max(0.0);
    let y = ((l.bar.h + l.power_bar.y - h) * 0.5).max(l.bar.h);
    draw_rectangle(x, y, w, h, PANEL_BG);
    font.draw(&first, x + pad, y + pad, s, TEXT);
    font.draw(second, x + pad, y + pad + LINE * s, s, DIM);
}

fn need_name(n: NeedKind) -> &'static str {
    match n {
        NeedKind::Food => "Food",
        NeedKind::Rest => "Rest",
        NeedKind::Shelter => "Shelter",
        NeedKind::Social => "Company",
    }
}

/// Red when low, amber in the middle, green when satisfied.
fn need_color(frac: f32) -> Color {
    if frac < 0.25 {
        Color::new(0.86, 0.30, 0.26, 1.0)
    } else if frac < 0.55 {
        Color::new(0.90, 0.70, 0.26, 1.0)
    } else {
        Color::new(0.46, 0.80, 0.38, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Vec2 = Vec2::new(1280.0, 720.0);

    #[test]
    fn buttons_sit_inside_the_bar_without_overlap() {
        let l = Layout::new(SCREEN, 2.0, false);
        for w in l.buttons.windows(2) {
            assert!(w[0].x + w[0].w <= w[1].x);
        }
        for b in l.buttons {
            assert!(l.bar.contains(b.point()));
            assert!(b.x + b.w <= SCREEN.x);
        }
    }

    #[test]
    fn clicks_map_to_actions() {
        let l = Layout::new(SCREEN, 2.0, true);
        let center = |r: Rect| r.point() + r.size() * 0.5;
        assert_eq!(l.click(center(l.buttons[0])), Some(UiAction::TogglePause));
        assert_eq!(l.click(center(l.buttons[3])), Some(UiAction::SetSpeed(2)));
        assert_eq!(l.click(center(l.buttons[2])), Some(UiAction::SetSpeed(1)));
        assert_eq!(
            l.click(center(l.close.unwrap())),
            Some(UiAction::CloseInspect)
        );
        assert_eq!(l.click(center(l.panel.unwrap())), Some(UiAction::Nothing));
        assert_eq!(l.click(vec2(640.0, 500.0)), None);
    }

    #[test]
    fn world_is_reachable_when_not_inspecting() {
        let l = Layout::new(SCREEN, 2.0, false);
        assert!(!l.contains(vec2(20.0, l.bar.h + 40.0)));
        assert!(l.contains(vec2(20.0, 4.0)));
    }

    const SMALL: Vec2 = Vec2::new(640.0, 360.0);

    #[test]
    fn speed_controls_are_for_developers_only() {
        let full = Layout::new(SCREEN, 2.0, false);
        let l = Layout::new(SCREEN, 2.0, false).with_speed_controls(false);
        for b in full.buttons {
            let c = b.point() + b.size() * 0.5;
            assert!(!matches!(
                l.click(c),
                Some(UiAction::SetSpeed(_) | UiAction::TogglePause)
            ));
        }
        assert!(l.text_limit() > full.text_limit(), "the date gets the room");
        assert!(l.text_limit() <= SCREEN.x);
        let dev = Layout::new(SCREEN, 2.0, false).with_speed_controls(true);
        assert_eq!(dev.buttons, full.buttons);
    }

    #[test]
    fn speeds_are_one_two_and_four_times() {
        assert_eq!(SPEEDS, [1, 2, 4]);
    }

    #[test]
    fn power_buttons_fit_a_small_window_without_overlap() {
        let l = Layout::new(SMALL, 2.0, false);
        for w in l.powers.windows(2) {
            assert!(w[0].x + w[0].w <= w[1].x);
        }
        for b in l.powers {
            assert!(b.x >= 0.0 && b.x + b.w <= SMALL.x);
            assert!(b.y > SMALL.y / 2.0 && b.y + b.h <= SMALL.y);
            assert!(l.contains(b.point()));
        }
    }

    #[test]
    fn power_clicks_map_to_powers() {
        let l = Layout::new(SCREEN, 2.0, false);
        let center = |r: Rect| r.point() + r.size() * 0.5;
        for (b, kind) in l.powers.iter().zip(POWERS) {
            assert_eq!(l.click(center(*b)), Some(UiAction::Power(kind)));
        }
    }

    #[test]
    fn inspect_panel_sits_above_the_power_bar() {
        for screen in [SMALL, SCREEN] {
            let l = Layout::new(screen, 2.0, true);
            let p = l.panel.unwrap();
            let top = l.powers.iter().map(|b| b.y).fold(f32::MAX, f32::min);
            assert!(p.y + p.h <= top, "panel overlaps the power bar at {screen}");
        }
    }

    #[test]
    fn the_population_always_fits_beside_a_full_wallet() {
        let l = Layout::new(SMALL, 2.0, false);
        let worst = status_text(9_999);
        assert!(worst.contains("9999"));
        assert!(l.text_start() + Font::width(&worst, l.s) <= l.text_limit());
    }

    #[test]
    fn the_wallet_is_first_in_the_bar_and_opens_the_ledger() {
        let center = |r: Rect| r.point() + r.size() * 0.5;
        for screen in [SMALL, SCREEN] {
            for dev in [false, true] {
                let l = Layout::new(screen, 2.0, false).with_speed_controls(dev);
                let w = l.wallet;
                assert!(w.x >= 0.0 && w.y >= 0.0);
                assert!(w.y + w.h <= l.bar.h, "inside the bar at {screen}");
                // Room for the sprig and the fullest wallet.
                assert!(w.w >= 7.0 * l.s + Font::width("99999", l.s));
                assert!(l.text_start() > w.x + w.w, "text starts after it");
                assert!(w.x + w.w < l.mail.x);
                assert_eq!(l.click(center(w)), Some(UiAction::Wallet));
            }
        }
    }

    #[test]
    fn power_hints_name_their_price() {
        let cfg = SimConfig::embedded().unwrap();
        for kind in POWERS {
            let text = hint_text(kind, &cfg);
            assert!(text.starts_with(kind.name()), "{text}");
            let price = format!("({} Sprigs)", cfg.powers.cost(kind));
            assert!(text.ends_with(&price), "{text}");
        }
    }

    #[test]
    fn the_sprig_is_a_small_drawing_that_reads_on_the_bar() {
        let cells: Vec<char> = SPRIG.iter().flat_map(|r| r.chars()).collect();
        assert_eq!(cells.len(), 49, "7 by 7, as tall as a letter");
        for c in &cells {
            assert!(*c == '.' || sprig_color(*c).is_some(), "unknown cell {c}");
        }
        let inked = cells.iter().filter(|&&c| c != '.').count();
        assert!((12..=32).contains(&inked), "{inked} cells");
        for c in ['l', 'd', 's'] {
            assert!(cells.contains(&c), "leaf, shade, and stem: no {c}");
            let k = sprig_color(c).unwrap();
            let light = |k: Color| 0.30 * k.r + 0.59 * k.g + 0.11 * k.b;
            assert!(light(k) > light(BUTTON_BG) + 0.12, "{c} stands out");
        }
    }

    #[test]
    fn the_ledger_fits_a_small_window() {
        let cfg = SimConfig::embedded().unwrap();
        let sim = SimState::new(42, &cfg).unwrap();
        let lines = crate::story::ledger_lines(&sim, &cfg);
        assert!(!lines.is_empty());
        let l = Layout::new(SMALL, 2.0, false).with_modal(Some(Modal::Ledger), lines.len() + 2);
        assert!(l.modal_rows() >= lines.len());
        assert!(lines.iter().all(|t| t.chars().count() <= l.modal_chars()));
    }

    #[test]
    fn the_hole_and_the_card_fit_a_small_window() {
        let cfg = SimConfig::embedded().unwrap();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        for (kind, lines) in [
            (Modal::Hole, crate::render::finds::hole_lines(&cfg)),
            (Modal::Card, crate::story::daily_card_lines(&sim, &cfg)),
        ] {
            assert!(lines.len() >= 4, "{kind:?}: {lines:?}");
            let l = Layout::new(SMALL, 2.0, false).with_modal(Some(kind), lines.len() + 2);
            assert!(l.modal_rows() >= lines.len(), "{kind:?}");
            assert!(lines.iter().all(|t| t.chars().count() <= l.modal_chars()));
        }
    }

    #[test]
    fn ui_scale_tracks_display_scaling() {
        assert_eq!(ui_scale(1.0), 2.0);
        assert_eq!(ui_scale(1.5), 3.0);
        assert_eq!(ui_scale(0.5), 2.0);
    }

    #[test]
    fn chronicle_panel_fits_beside_the_inspect_panel() {
        for screen in [SMALL, SCREEN] {
            for inspecting in [false, true] {
                let l = Layout::new(screen, 2.0, inspecting).with_chronicle(true);
                let c = l.chronicle.unwrap();
                let top = l.powers.iter().map(|b| b.y).fold(f32::MAX, f32::min);
                if let Some(p) = l.panel {
                    assert!(c.x >= p.x + p.w, "overlaps the inspect panel at {screen}");
                }
                assert!(c.x + c.w <= screen.x, "off screen at {screen}");
                assert!(c.y >= l.bar.h, "under the top bar at {screen}");
                assert!(c.y + c.h <= top, "over the power bar at {screen}");
                assert!(l.chronicle_rows() >= 3, "too short at {screen}");
            }
        }
        assert!(Layout::new(SCREEN, 2.0, false).chronicle.is_none());
    }

    #[test]
    fn the_chronicle_panel_takes_its_clicks() {
        let l = Layout::new(SCREEN, 2.0, false).with_chronicle(true);
        let c = l.chronicle.unwrap();
        let center = c.point() + c.size() * 0.5;
        assert_eq!(l.click(center), Some(UiAction::Nothing));
        assert!(l.contains(center));
        assert!(l.over_chronicle(center));
        assert!(!l.over_chronicle(vec2(4.0, SCREEN.y / 2.0)));
    }

    #[test]
    fn chronicle_scroll_shows_newest_first_and_clamps() {
        assert_eq!(chronicle_window(10, 0, 3), vec![9, 8, 7]);
        assert_eq!(chronicle_window(10, 2, 3), vec![7, 6, 5]);
        assert_eq!(chronicle_window(10, 50, 3), vec![2, 1, 0]);
        assert_eq!(chronicle_window(2, 0, 5), vec![1, 0]);
        assert_eq!(chronicle_window(0, 4, 5), Vec::<usize>::new());
        assert_eq!(max_scroll(10, 3), 7);
        assert_eq!(max_scroll(2, 5), 0);
    }

    #[test]
    fn the_mail_button_sits_in_the_bar_before_the_speed_buttons() {
        let center = |r: Rect| r.point() + r.size() * 0.5;
        for screen in [SMALL, SCREEN] {
            for dev in [false, true] {
                let l = Layout::new(screen, 2.0, false).with_speed_controls(dev);
                let m = l.mail;
                assert!(m.w > 0.0 && m.x >= 0.0 && m.y >= 0.0);
                assert!(m.y + m.h <= l.bar.h, "inside the bar at {screen}");
                let right = if dev { l.buttons[0].x } else { screen.x };
                assert!(m.x + m.w <= right, "before the speed buttons at {screen}");
                assert!(l.text_limit() <= m.x, "text stops before the mail button");
                assert_eq!(l.click(center(m)), Some(UiAction::Mail));
            }
        }
    }

    #[test]
    fn the_shop_button_sits_before_the_mail() {
        for screen in [SMALL, SCREEN] {
            for dev in [false, true] {
                let l = Layout::new(screen, 2.0, false).with_speed_controls(dev);
                let b = l.shop;
                assert!(b.w >= Font::width("Shop", l.s), "room for its name");
                assert!(b.y >= 0.0 && b.bottom() <= l.bar.h, "inside the bar");
                assert!(b.right() < l.mail.x, "before the mail at {screen}");
                assert!(l.text_limit() <= b.x, "text stops before it");
                assert_eq!(l.click(b.center()), Some(UiAction::Shop));
            }
        }
    }

    #[test]
    fn a_modal_sits_mid_screen_and_takes_every_click() {
        for screen in [SMALL, SCREEN] {
            for kind in [
                Modal::CatchingUp,
                Modal::Letter,
                Modal::Ledger,
                Modal::Hole,
                Modal::Card,
            ] {
                let l = Layout::new(screen, 2.0, true)
                    .with_chronicle(true)
                    .with_modal(Some(kind), 12);
                let m = l.modal.unwrap();
                assert!(m.x >= 0.0 && m.x + m.w <= screen.x, "{kind:?} at {screen}");
                assert!(m.y >= l.bar.h, "{kind:?} under the top bar at {screen}");
                assert!(m.y + m.h <= screen.y, "{kind:?} off screen at {screen}");
                assert!(l.modal_rows() >= 4, "{kind:?} too short at {screen}");
                // Everything outside the modal's buttons is swallowed.
                for p in [
                    vec2(1.0, screen.y / 2.0),
                    vec2(screen.x - 2.0, screen.y - 2.0),
                ] {
                    assert!(l.contains(p));
                    assert_eq!(l.click(p), Some(UiAction::Nothing), "{kind:?}");
                }
            }
        }
        let none = Layout::new(SCREEN, 2.0, false).with_modal(None, 12);
        assert!(none.modal.is_none());
        assert!(!none.contains(vec2(SCREEN.x / 2.0, SCREEN.y / 2.0)));
    }

    #[test]
    fn modal_buttons_do_what_they_say() {
        let center = |r: Rect| r.point() + r.size() * 0.5;
        let cases = [
            (Modal::CatchingUp, vec![("Skip", UiAction::SkipCatchUp)]),
            (
                Modal::Letter,
                vec![
                    ("Older", UiAction::OlderLetter),
                    ("Newer", UiAction::NewerLetter),
                    ("Close", UiAction::CloseModal),
                ],
            ),
            (Modal::Ledger, vec![("Close", UiAction::CloseModal)]),
            (
                Modal::Hole,
                vec![
                    ("Plant", UiAction::Plant),
                    ("Leave it", UiAction::CloseModal),
                ],
            ),
            (
                Modal::Card,
                vec![
                    ("Claim gift", UiAction::ClaimGift),
                    ("Later", UiAction::CloseModal),
                ],
            ),
        ];
        for (kind, want) in cases {
            let l = Layout::new(SCREEN, 2.0, false).with_modal(Some(kind), 8);
            let got: Vec<(&str, UiAction)> = l.modal_buttons().map(|(_, t, a)| (t, a)).collect();
            assert_eq!(got, want, "{kind:?}");
            let m = l.modal.unwrap();
            let rects: Vec<Rect> = l.modal_buttons().map(|(r, _, _)| r).collect();
            for (i, r) in rects.iter().enumerate() {
                assert!(m.contains(r.point()) && m.contains(r.point() + r.size()));
                assert_eq!(l.click(center(*r)), Some(want[i].1));
                if let Some(next) = rects.get(i + 1) {
                    assert!(r.x + r.w <= next.x, "buttons overlap");
                }
            }
        }
    }

    #[test]
    fn the_daily_card_shows_once_a_day_until_claimed_or_put_off() {
        assert!(card_due(true, 100, None));
        assert!(!card_due(false, 100, None), "already claimed today");
        assert!(!card_due(true, 100, Some(100)), "put off until tomorrow");
        assert!(card_due(true, 101, Some(100)), "a new day, a new card");
    }

    #[test]
    fn browsing_letters_stays_in_the_mailbox() {
        assert_eq!(browse(3, true, 5), 2);
        assert_eq!(browse(0, true, 5), 0, "nothing older");
        assert_eq!(browse(3, false, 5), 4);
        assert_eq!(browse(4, false, 5), 4, "nothing newer");
        assert_eq!(browse(9, false, 5), 4, "clamped");
        assert_eq!(browse(0, false, 0), 0, "empty mailbox");
    }
}
