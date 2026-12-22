//! Where everything in the interface is, and what a click on it does. All of
//! it is worked out from the screen's size and a few sizes of text, so the
//! same rectangles serve the mouse (before the camera sees it) and the
//! painter, and are tested without a window. `hud` paints it.

use macroquad::prelude::*;
use terrarium_core::SimConfig;
use terrarium_core::player::{POWERS, PowerKind};

use crate::art::ui_kit::Press;

/// Speed multipliers for the 1, 2, 3 keys and the speed buttons.
pub const SPEEDS: [u32; 3] = [1, 2, 4];
/// Keys for the powers, in `POWERS` order.
pub const POWER_KEYS: [&str; 5] = ["4", "5", "6", "7", "8"];

/// The fewest font pixels a screen has across and down: with fewer, the
/// interface is drawn smaller.
const LEAST: (i32, i32) = (480, 270);
/// Between the interface and the edge of the screen, in font pixels.
pub const EDGE: i32 = 8;
const GAP: i32 = 6;
pub const SIGN_H: i32 = 44;
pub const KNOB: i32 = 27;
const CLOCK_H: i32 = 25;
/// Where a panel under the sign starts.
const UNDER_SIGN: i32 = EDGE + SIGN_H + 8;
/// The panel for a villager or a building.
pub const DOCK_W: i32 = 174;
const CHRONICLE_W: i32 = 300;
/// The chronicle's heading, and from one of its lines to the next.
pub const CHRONICLE_HEAD: i32 = 36;
pub const CHRONICLE_LINE: i32 = 12;
/// One power on the belt.
pub const POWER: (i32, i32) = (48, 40);
const BELT_W: i32 = 5 * POWER.0 + 4 * 4 + 16;
const BELT_H: i32 = 52;
const TAB: (i32, i32) = (28, 18);
/// How much of the folded belt's tab shows.
const FOLDED: i32 = 14;
/// The most a line of hints above the belt takes: two lines, and room.
pub const HINT_W: i32 = BELT_W;
pub const HINT_H: i32 = 34;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAction {
    TogglePause,
    SetSpeed(usize),
    CloseInspect,
    /// Follow the villager shown, or stop.
    Follow,
    /// Rename the villager shown.
    Rename,
    Power(PowerKind),
    /// Fold the powers away, or back out.
    Fold,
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

/// A box inside a frame, in font pixels: x, y, width, height.
pub type Area = (i32, i32, i32, i32);

/// The height of a button with a word on it.
pub const BUTTON_H: i32 = 20;
/// The arrows of a letter, and the room between them for "12 of 40".
const ARROW: i32 = 20;
const COUNT_W: i32 = 58;

impl Modal {
    fn labels(self) -> &'static [(&'static str, UiAction)] {
        match self {
            Modal::CatchingUp => &[("Skip", UiAction::SkipCatchUp)],
            Modal::Letter | Modal::Ledger => &[("Close", UiAction::CloseModal)],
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

    /// The buttons of a panel `w` by `h`: where, what they say, and what they
    /// do. A letter's arrows say nothing.
    pub fn buttons(self, w: i32, h: i32) -> Vec<(Area, &'static str, UiAction)> {
        let y = h - BUTTON_H - 9;
        let mut out = Vec::new();
        if self == Modal::Letter {
            out.push(((12, y, ARROW, BUTTON_H), "", UiAction::OlderLetter));
            let x = 12 + ARROW + COUNT_W;
            out.push(((x, y, ARROW, BUTTON_H), "", UiAction::NewerLetter));
        }
        let mut x = w - 12;
        let first = out.len();
        for &(label, action) in self.labels().iter().rev() {
            let bw = button_w(label);
            x -= bw;
            out.insert(first, ((x, y, bw, BUTTON_H), label, action));
            x -= GAP;
        }
        out
    }
}

/// How wide a button that says `label` is.
pub fn button_w(label: &str) -> i32 {
    crate::art::ui_kit::width(label) + 18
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

/// The mouse, and whether its button is down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mouse {
    pub at: Vec2,
    pub down: bool,
}

impl Mouse {
    /// Nowhere: for what lies under a panel that takes every click.
    pub const AWAY: Mouse = Mouse {
        at: Vec2::new(-1e6, -1e6),
        down: false,
    };

    /// How a button at `r` looks under this mouse.
    pub fn on(&self, r: Rect) -> Press {
        match (r.contains(self.at), self.down) {
            (false, _) => Press::Normal,
            (true, false) => Press::Hover,
            (true, true) => Press::Down,
        }
    }
}

/// A painted part of the interface: its corner on the screen, its size in
/// font pixels, and how many screen pixels one of those is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub at: Vec2,
    pub w: i32,
    pub h: i32,
    pub s: f32,
}

impl Frame {
    pub fn rect(&self) -> Rect {
        self.sub((0, 0, self.w, self.h))
    }

    /// Where a box inside it is on the screen.
    pub fn sub(&self, (x, y, w, h): Area) -> Rect {
        Rect::new(
            self.at.x + x as f32 * self.s,
            self.at.y + y as f32 * self.s,
            w as f32 * self.s,
            h as f32 * self.s,
        )
    }

    pub fn contains(&self, p: Vec2) -> bool {
        self.rect().contains(p)
    }
}

/// The largest whole scale up to `s` at which `w` by `h` font pixels fit in
/// `room` screen pixels, or 1.
pub fn fitting(s: f32, w: i32, h: i32, room: Vec2) -> f32 {
    let fits = |k: &i32| (vec2(w as f32, h as f32) * *k as f32).cmple(room).all();
    (1..=s as i32).rev().find(fits).unwrap_or(1) as f32
}

/// How large the interface is drawn on this screen when `want` is asked for,
/// and how many font pixels that leaves across and down.
fn grid(screen: Vec2, want: f32) -> (f32, i32, i32) {
    let room = |s: f32| ((screen.x / s) as i32, (screen.y / s) as i32);
    let fits = |s: &i32| {
        let (w, h) = room(*s as f32);
        w >= LEAST.0 && h >= LEAST.1
    };
    let s = (1..=want as i32).rev().find(fits).unwrap_or(1) as f32;
    let (w, h) = room(s);
    (s, w, h)
}

/// Whether the panels at the sides pass the belt in the middle.
fn clear_of_belt(w: i32) -> bool {
    w >= 2 * (EDGE + DOCK_W) + BELT_W
}

/// How tall a panel at the side can be without being drawn smaller.
pub fn dock_room(screen: Vec2, want: f32) -> i32 {
    let (_, w, h) = grid(screen, want);
    if clear_of_belt(w) {
        h - EDGE - UNDER_SIGN
    } else {
        h - BELT_H - 10 - (UNDER_SIGN + 12)
    }
}

/// How tall the centered panel can be without being drawn smaller.
pub fn modal_room(screen: Vec2, want: f32) -> i32 {
    grid(screen, want).2 - UNDER_SIGN - EDGE
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    Left,
    #[default]
    Right,
}

/// What is in the panel at the side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dock {
    Villager,
    Building,
}

/// The side for the panel about something at `who` on the screen: where it
/// was, unless it would cover them there and not on the other side.
pub fn dock_side(was: Side, who: Vec2, screen: Vec2, want: f32) -> Side {
    let (s, _, _) = grid(screen, want);
    // With room for the whole figure.
    let w = (EDGE + DOCK_W + 16) as f32 * s;
    let covered = |side: Side| match side {
        Side::Left => who.x < w,
        Side::Right => who.x > screen.x - w,
    };
    let other = match was {
        Side::Left => Side::Right,
        Side::Right => Side::Left,
    };
    if covered(was) && !covered(other) {
        other
    } else {
        was
    }
}

/// What is on the screen, and how large its texts make it (font pixels).
#[derive(Clone, Copy, Debug, Default)]
pub struct Parts {
    /// Widths of the sign and the clock.
    pub sign: i32,
    pub clock: i32,
    /// The panel at the side, how tall it is, and which side.
    pub dock: Option<(Dock, i32, Side)>,
    pub chronicle: bool,
    pub modal: Option<(Modal, i32, i32)>,
    /// The belt is folded away.
    pub folded: bool,
    /// The shop is open, in the belt's place.
    pub shop: bool,
    /// The clock has pause and speed buttons.
    pub dev: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub s: f32,
    pub screen: Vec2,
    pub sign: Frame,
    pub clock: Frame,
    pub shop: Frame,
    pub mail: Frame,
    pub ledger: Frame,
    pub belt: Option<Frame>,
    /// Folds the belt away and back.
    pub tab: Option<Frame>,
    pub dock: Option<(Dock, Frame)>,
    pub chronicle: Option<Frame>,
    pub modal: Option<(Modal, Frame)>,
    /// The highest a box about something in the world goes.
    pub top: f32,
    /// Where a panel at the right starts.
    pub right_top: f32,
    dev: bool,
}

/// The clock's buttons: pause, and the speeds.
pub fn speed_areas(clock_w: i32) -> [Area; 4] {
    std::array::from_fn(|i| {
        let x = clock_w - 6 - 18 * (4 - i as i32);
        (x, 4, 17, 17)
    })
}

/// How much wider the clock is with them.
pub const SPEED_W: i32 = 76;

pub fn power_area(i: usize) -> Area {
    (8 + i as i32 * (POWER.0 + 4), 6, POWER.0, POWER.1)
}

/// The close button of a panel `w` wide.
pub fn close_area(w: i32) -> Area {
    (w - 24, 5, 19, 19)
}

/// Follow and Rename, at the foot of a panel this large.
pub fn villager_areas(w: i32, h: i32) -> [Area; 2] {
    let each = (w - 20 - GAP) / 2;
    [0, 1].map(|i| (10 + i * (each + GAP), h - BUTTON_H - 9, each, BUTTON_H))
}

impl Layout {
    pub fn new(screen: Vec2, want: f32, p: &Parts) -> Self {
        let (s, w, h) = grid(screen, want);
        let frame = |x: i32, y: i32, w: i32, h: i32| Frame {
            at: vec2(x as f32, y as f32) * s,
            w,
            h,
            s,
        };
        let sign = frame(EDGE, EDGE, p.sign, SIGN_H);
        let knob = |i: i32| frame(w - EDGE - KNOB - i * (KNOB + GAP), EDGE, KNOB, KNOB);
        let (ledger, mail, shop) = (knob(0), knob(1), knob(2));
        // Beside the buttons, or under them where the sign is in the way.
        let left = w - EDGE - 3 * (KNOB + GAP) - p.clock;
        let beside = left >= EDGE + p.sign + GAP;
        let (clock, right_top) = if beside {
            (frame(left, EDGE + 1, p.clock, CLOCK_H), 44)
        } else {
            (frame(w - EDGE - p.clock, 41, p.clock, CLOCK_H), 72)
        };

        let x = (w - BELT_W) / 2;
        let y = h - BELT_H - 6;
        let shown = !p.shop && !p.folded;
        let tab_y = if p.folded { h - FOLDED } else { y - 10 };
        let tab_h = if p.folded { FOLDED } else { TAB.1 };
        let tab = frame((w - TAB.0) / 2, tab_y, TAB.0, tab_h);

        let top_at = |side: Side| match side {
            Side::Left => UNDER_SIGN,
            Side::Right => right_top,
        };
        let bottom = if clear_of_belt(w) { h - EDGE } else { y - 4 };
        let dock = p.dock.map(|(what, tall, side)| {
            let room = (bottom - UNDER_SIGN.max(right_top)) as f32 * s;
            let k = fitting(s, DOCK_W, tall, vec2(screen.x, room));
            let tall = tall.min((room / k) as i32);
            let x = match side {
                Side::Left => EDGE as f32 * s,
                Side::Right => (w - EDGE) as f32 * s - DOCK_W as f32 * k,
            };
            let at = vec2(x, top_at(side) as f32 * s);
            let f = Frame {
                at,
                w: DOCK_W,
                h: tall,
                s: k,
            };
            (what, f)
        });
        let chronicle = p.chronicle.then(|| {
            let docked = p.dock.map(|(_, _, side)| side);
            let taken = if docked.is_some() { DOCK_W + EDGE } else { 0 };
            let cw = CHRONICLE_W.min(w - 2 * EDGE - taken);
            let side = match docked {
                Some(Side::Right) => Side::Left,
                _ => Side::Right,
            };
            let x = match side {
                Side::Left => EDGE,
                Side::Right => w - EDGE - cw,
            };
            let top = top_at(side);
            frame(x, top, cw, y - 10 - HINT_H - 6 - top)
        });
        let modal = p.modal.map(|(kind, mw, mh)| {
            let room = vec2(
                screen.x - 2.0 * EDGE as f32 * s,
                (h - UNDER_SIGN - EDGE) as f32 * s,
            );
            let k = fitting(s, mw, mh, room);
            let mh = mh.min((room.y / k) as i32);
            let size = vec2(mw as f32, mh as f32) * k;
            let mid = ((screen - size) * 0.5 - vec2(0.0, 16.0 * s)).round();
            let at = vec2(mid.x, mid.y.max(UNDER_SIGN as f32 * s));
            let f = Frame {
                at,
                w: mw,
                h: mh,
                s: k,
            };
            (kind, f)
        });
        Self {
            s,
            screen,
            sign,
            clock,
            shop,
            mail,
            ledger,
            belt: shown.then(|| frame(x, y, BELT_W, BELT_H)),
            tab: (!p.shop).then_some(tab),
            dock,
            chronicle,
            modal,
            top: (UNDER_SIGN - 4) as f32 * s,
            right_top: right_top as f32 * s,
            dev: p.dev,
        }
    }

    /// Entry lines that fit in the chronicle under its heading.
    pub fn chronicle_rows(&self) -> usize {
        self.chronicle.map_or(0, |c| {
            ((c.h - CHRONICLE_HEAD - 8) / CHRONICLE_LINE).max(0) as usize
        })
    }

    pub fn over_chronicle(&self, p: Vec2) -> bool {
        self.chronicle.is_some_and(|c| c.contains(p))
    }

    /// Every part that is always there, or open now.
    pub fn frames(&self) -> Vec<Frame> {
        let mut all = vec![self.sign, self.clock, self.shop, self.mail, self.ledger];
        all.extend(self.belt);
        all.extend(self.tab);
        all.extend(self.dock.map(|(_, f)| f));
        all.extend(self.chronicle);
        all
    }

    /// True if `p` is over any UI element (the camera must ignore it).
    pub fn contains(&self, p: Vec2) -> bool {
        self.modal.is_some() || self.frames().iter().any(|f| f.contains(p))
    }

    /// Where `power` is on the belt.
    pub fn power(&self, i: usize) -> Option<Rect> {
        self.belt.map(|b| b.sub(power_area(i)))
    }

    /// The power whose button is under `p`.
    pub fn power_at(&self, p: Vec2) -> Option<PowerKind> {
        if self.modal.is_some() {
            return None;
        }
        let hit = |&i: &usize| self.power(i).is_some_and(|r| r.contains(p));
        (0..POWERS.len()).find(hit).map(|i| POWERS[i])
    }

    /// The bottom of the hint above the belt.
    pub fn hint_bottom(&self) -> f32 {
        let tab = self.tab.map_or(self.screen.y, |t| t.at.y);
        tab - 2.0 * self.s
    }

    /// Where a note slides in and how wide it can be, in font pixels: under
    /// the sign, or beside it while something is open there.
    pub fn note(&self) -> (Vec2, i32) {
        let s = self.s;
        let edge = EDGE as f32 * s;
        let open = [self.chronicle, self.dock.map(|(_, f)| f)];
        let open = open.into_iter().flatten().map(|f| f.at.x);
        let (at, end) = if self.modal.is_some() || open.clone().any(|x| x <= edge) {
            let x = self.sign.rect().right() + GAP as f32 * s;
            let beside = self.clock.at.y < self.sign.rect().center().y;
            let next = if beside { self.clock } else { self.shop };
            (vec2(x, edge), next.at.x)
        } else {
            let end = open.fold(self.screen.x, f32::min);
            (vec2(edge, UNDER_SIGN as f32 * s), end)
        };
        (at, ((end - at.x) / s) as i32 - GAP)
    }

    pub fn click(&self, p: Vec2) -> Option<UiAction> {
        if let Some((kind, f)) = self.modal {
            let all = kind.buttons(f.w, f.h);
            let hit = all.iter().find(|(a, _, _)| f.sub(*a).contains(p));
            return Some(hit.map_or(UiAction::Nothing, |b| b.2));
        }
        let round = [
            (self.shop, UiAction::Shop),
            (self.mail, UiAction::Mail),
            (self.ledger, UiAction::Wallet),
            (self.sign, UiAction::Wallet),
        ];
        if let Some((_, a)) = round.iter().find(|(f, _)| f.contains(p)) {
            return Some(*a);
        }
        if self.dev {
            let all = speed_areas(self.clock.w);
            if let Some(i) = all.iter().position(|a| self.clock.sub(*a).contains(p)) {
                return Some(if i == 0 {
                    UiAction::TogglePause
                } else {
                    UiAction::SetSpeed(i - 1)
                });
            }
        }
        if let Some(k) = self.power_at(p) {
            return Some(UiAction::Power(k));
        }
        if let Some((what, f)) = self.dock {
            if f.sub(close_area(f.w)).contains(p) {
                return Some(UiAction::CloseInspect);
            }
            let [follow, rename] = villager_areas(f.w, f.h).map(|a| f.sub(a));
            if what == Dock::Villager && follow.contains(p) {
                return Some(UiAction::Follow);
            }
            if what == Dock::Villager && rename.contains(p) {
                return Some(UiAction::Rename);
            }
        }
        // The belt lies over the lower half of its tab.
        let on_belt = self.belt.is_some_and(|b| b.contains(p));
        if !on_belt && self.tab.is_some_and(|t| t.contains(p)) {
            return Some(UiAction::Fold);
        }
        self.contains(p).then_some(UiAction::Nothing)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Window sizes and how large the interface is: 3 at 150% display scaling.
    pub const WINDOWS: [(Vec2, f32); 6] = [
        (Vec2::new(640.0, 360.0), 2.0),
        (Vec2::new(1280.0, 720.0), 2.0),
        (Vec2::new(2560.0, 1440.0), 2.0),
        (Vec2::new(640.0, 360.0), 3.0),
        (Vec2::new(853.0, 480.0), 3.0),
        (Vec2::new(1280.0, 720.0), 3.0),
    ];
    const SCREEN: Vec2 = Vec2::new(1280.0, 720.0);

    pub fn parts() -> Parts {
        Parts {
            sign: 126,
            clock: 78,
            ..Parts::default()
        }
    }

    pub fn inside(a: &Rect, b: &Rect) -> bool {
        a.x >= b.x && a.y >= b.y && a.right() <= b.right() && a.bottom() <= b.bottom()
    }

    /// Everything that can be open together, with the longest names.
    fn every_state() -> Vec<Parts> {
        let mut all = Vec::new();
        for (sign, dev) in [(126, false), (240, true)] {
            let clock = 78 + if dev { SPEED_W } else { 0 };
            for dock in [
                None,
                Some((Dock::Villager, 292, Side::Right)),
                Some((Dock::Villager, 180, Side::Left)),
                Some((Dock::Building, 80, Side::Right)),
            ] {
                for (chronicle, folded, shop) in [
                    (false, false, false),
                    (true, false, false),
                    (true, true, false),
                    (false, false, true),
                ] {
                    all.push(Parts {
                        sign,
                        clock,
                        dock,
                        chronicle,
                        modal: None,
                        folded,
                        shop,
                        dev,
                    });
                }
            }
        }
        all
    }

    #[test]
    fn nothing_overlaps_or_leaves_the_screen_in_six_windows() {
        for (screen, s) in WINDOWS {
            let whole = Rect::new(0.0, 0.0, screen.x, screen.y);
            for p in every_state() {
                let l = Layout::new(screen, s, &p);
                let all = l.frames();
                for (i, a) in all.iter().enumerate() {
                    assert!(a.w > 0 && a.h > 0, "{screen} {p:?}");
                    assert!(inside(&a.rect(), &whole), "{screen} {a:?} {p:?}");
                    for b in &all[..i] {
                        // The tab is tucked behind the belt on purpose.
                        let tucked = Some(*b) == l.belt && Some(*a) == l.tab;
                        let apart = tucked || !a.rect().overlaps(&b.rect());
                        assert!(apart, "{screen} {a:?} over {b:?} {p:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_interface_is_as_large_as_asked_where_there_is_room() {
        let s = |w: f32, h: f32, want: f32| Layout::new(vec2(w, h), want, &parts()).s;
        assert_eq!(s(1280.0, 720.0, 2.0), 2.0);
        assert_eq!(s(1920.0, 1080.0, 3.0), 3.0);
        assert_eq!(s(2560.0, 1440.0, 2.0), 2.0);
        assert_eq!(s(1280.0, 720.0, 3.0), 2.0, "smaller in a small window");
        assert_eq!(s(640.0, 360.0, 2.0), 1.0);
        assert_eq!(s(200.0, 100.0, 2.0), 1.0, "never less than one");
    }

    #[test]
    fn every_button_is_clicked_where_it_is_drawn() {
        for (screen, s) in WINDOWS {
            for p in every_state() {
                let l = Layout::new(screen, s, &p);
                for (f, a) in [
                    (l.shop, UiAction::Shop),
                    (l.mail, UiAction::Mail),
                    (l.ledger, UiAction::Wallet),
                    (l.sign, UiAction::Wallet),
                ] {
                    assert_eq!(l.click(f.rect().center()), Some(a), "{screen}");
                }
                for (i, kind) in POWERS.into_iter().enumerate() {
                    let r = l.power(i);
                    assert_eq!(r.is_some(), !p.folded && !p.shop);
                    if let Some(r) = r {
                        assert_eq!(l.click(r.center()), Some(UiAction::Power(kind)));
                        assert!(inside(&r, &l.belt.unwrap().rect()));
                    }
                }
                if let Some(t) = l.tab {
                    let top = vec2(t.rect().center().x, t.at.y + 2.0 * t.s);
                    assert_eq!(l.click(top), Some(UiAction::Fold), "{screen}");
                }
                if let Some((what, f)) = l.dock {
                    let close = f.sub(close_area(f.w)).center();
                    assert_eq!(l.click(close), Some(UiAction::CloseInspect));
                    assert_eq!(l.click(f.at + 1.0), Some(UiAction::Nothing));
                    let [follow, rename] = villager_areas(f.w, f.h).map(|a| f.sub(a).center());
                    let who = what == Dock::Villager;
                    assert_eq!(l.click(follow) == Some(UiAction::Follow), who);
                    assert_eq!(l.click(rename) == Some(UiAction::Rename), who);
                }
            }
        }
        let l = Layout::new(SCREEN, 2.0, &parts());
        assert_eq!(l.click(SCREEN * 0.5), None, "the world is in reach");
        assert!(!l.contains(SCREEN * 0.5));
    }

    #[test]
    fn speed_controls_are_for_developers_only() {
        let dev = Parts {
            clock: 78 + SPEED_W,
            dev: true,
            ..parts()
        };
        let l = Layout::new(SCREEN, 2.0, &dev);
        let at = speed_areas(l.clock.w).map(|a| l.clock.sub(a));
        assert_eq!(l.click(at[0].center()), Some(UiAction::TogglePause));
        for i in 0..3 {
            let got = l.click(at[i + 1].center());
            assert_eq!(got, Some(UiAction::SetSpeed(i)));
            assert!(at[i].right() <= at[i + 1].x);
        }
        assert!(at.iter().all(|r| inside(r, &l.clock.rect())));
        let plain = Layout::new(SCREEN, 2.0, &parts());
        for a in speed_areas(plain.clock.w) {
            let got = plain.click(plain.clock.sub(a).center());
            assert_eq!(got, Some(UiAction::Nothing));
        }
    }

    #[test]
    fn speeds_are_one_two_and_four_times() {
        assert_eq!(SPEEDS, [1, 2, 4]);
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
    fn the_panel_never_covers_who_it_shows() {
        for (screen, s) in WINDOWS {
            let mut side = Side::Right;
            // Somebody walks across the screen and back.
            for i in (0..=100).chain((0..100).rev()) {
                let who = vec2(screen.x * i as f32 / 100.0, screen.y * 0.5);
                side = dock_side(side, who, screen, s);
                let p = Parts {
                    dock: Some((Dock::Villager, 292, side)),
                    ..parts()
                };
                let r = Layout::new(screen, s, &p).dock.unwrap().1.rect();
                assert!(!r.contains(who), "{screen} {who} under {side:?}");
            }
        }
        // It stays put for somebody in the middle.
        let mid = SCREEN * 0.5;
        assert_eq!(dock_side(Side::Left, mid, SCREEN, 2.0), Side::Left);
        assert_eq!(dock_side(Side::Right, mid, SCREEN, 2.0), Side::Right);
    }

    #[test]
    fn ui_scale_tracks_display_scaling() {
        assert_eq!(ui_scale(1.0), 2.0);
        assert_eq!(ui_scale(1.5), 3.0);
        assert_eq!(ui_scale(0.5), 2.0);
    }

    #[test]
    fn the_chronicle_has_rows_and_takes_its_clicks() {
        for (screen, s) in WINDOWS {
            for dock in [None, Some((Dock::Villager, 292, Side::Right))] {
                let p = Parts {
                    chronicle: true,
                    dock,
                    ..parts()
                };
                let l = Layout::new(screen, s, &p);
                assert!(l.chronicle_rows() >= 6, "too short at {screen}");
                let center = l.chronicle.unwrap().rect().center();
                assert_eq!(l.click(center), Some(UiAction::Nothing));
                assert!(l.contains(center) && l.over_chronicle(center));
                assert!(!l.over_chronicle(vec2(4.0, screen.y / 2.0)));
            }
        }
        assert!(Layout::new(SCREEN, 2.0, &parts()).chronicle.is_none());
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
    fn notes_keep_clear_of_what_is_open() {
        for (screen, s) in WINDOWS {
            let letter = Some((Modal::Letter, 420, 500));
            let covered = every_state()
                .into_iter()
                .map(|p| Parts { modal: letter, ..p });
            for p in every_state().into_iter().chain(covered) {
                let l = Layout::new(screen, s, &p);
                let (at, w) = l.note();
                assert!(w >= 90, "{screen}: only {w}");
                // As tall as the longest thing it says, wrapped to fit.
                let long = "Ctrl+Alt+T is taken by another program; set another in settings.ron";
                let h = crate::art::ui_kit::wrap(long, w - 20).len() as i32
                    * crate::art::ui_kit::LINE
                    + 12;
                let note = Rect::new(at.x, at.y, w as f32 * l.s, h as f32 * l.s);
                assert!(note.right() <= screen.x, "{screen}");
                // The developer's speed buttons leave too little room in the
                // smallest window with two panels open; notes lie on top.
                let tight = p.dev && p.chronicle && screen.x / s < 700.0;
                for f in l.frames().into_iter().filter(|_| !tight) {
                    assert!(!f.rect().overlaps(&note), "{screen} {f:?} {p:?}");
                }
                let page = l.modal.map(|(_, f)| f.rect());
                assert!(!page.is_some_and(|r| r.overlaps(&note)), "{screen}");
            }
        }
    }

    #[test]
    fn a_modal_sits_mid_screen_and_takes_every_click() {
        for (screen, s) in WINDOWS {
            for kind in KINDS {
                for h in [90, 200, 500] {
                    let p = Parts {
                        modal: Some((kind, 268, h)),
                        ..parts()
                    };
                    let l = Layout::new(screen, s, &p);
                    let r = l.modal.unwrap().1.rect();
                    assert!(r.x >= 0.0 && r.right() <= screen.x, "{kind:?} {screen}");
                    assert!(r.y >= l.sign.rect().bottom(), "{kind:?} at {screen}");
                    assert!(r.bottom() <= screen.y, "{kind:?} off screen at {screen}");
                    for q in [
                        vec2(1.0, screen.y / 2.0),
                        l.shop.rect().center(),
                        screen - 2.0,
                    ] {
                        assert!(l.contains(q));
                        assert_eq!(l.click(q), Some(UiAction::Nothing), "{kind:?}");
                    }
                }
            }
        }
    }

    const KINDS: [Modal; 5] = [
        Modal::CatchingUp,
        Modal::Letter,
        Modal::Ledger,
        Modal::Hole,
        Modal::Card,
    ];

    #[test]
    fn modal_buttons_do_what_they_say() {
        let cases = [
            (Modal::CatchingUp, vec![("Skip", UiAction::SkipCatchUp)]),
            (
                Modal::Letter,
                vec![
                    ("", UiAction::OlderLetter),
                    ("", UiAction::NewerLetter),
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
            let p = Parts {
                modal: Some((kind, 230, 120)),
                ..parts()
            };
            let l = Layout::new(SCREEN, 2.0, &p);
            let (_, f) = l.modal.unwrap();
            let all = kind.buttons(f.w, f.h);
            let got: Vec<(&str, UiAction)> = all.iter().map(|&(_, t, a)| (t, a)).collect();
            assert_eq!(got, want, "{kind:?}");
            for (i, (a, _, does)) in all.iter().enumerate() {
                let r = f.sub(*a);
                assert!(inside(&r, &f.rect()));
                assert_eq!(l.click(r.center()), Some(*does));
                for (b, _, _) in &all[..i] {
                    assert!(!f.sub(*b).overlaps(&r), "buttons overlap");
                }
            }
        }
    }

    #[test]
    fn a_button_shows_the_mouse_on_it() {
        let r = Rect::new(10.0, 10.0, 20.0, 20.0);
        let mouse = |x: f32, down: bool| Mouse {
            at: vec2(x, 15.0),
            down,
        };
        assert_eq!(mouse(5.0, true).on(r), Press::Normal);
        assert_eq!(mouse(15.0, false).on(r), Press::Hover);
        assert_eq!(mouse(15.0, true).on(r), Press::Down);
        assert_eq!(Mouse::AWAY.on(r), Press::Normal);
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
