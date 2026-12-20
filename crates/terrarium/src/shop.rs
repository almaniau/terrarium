//! The shop (B): a panel of things to buy, the thing in hand, and the small
//! bubble over a placed thing. What a click or a drag does is decided here,
//! so it is tested without a window.

use macroquad::prelude::*;
use terrarium_core::catalog::{Sale, Thing};
use terrarium_core::overseer::Placed;
use terrarium_core::place::{Refusal, Undone};
use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState};

use crate::art::decor::Item;
use crate::camera::Camera;
use crate::font::{ADVANCE, Font, LINE};
use crate::render::decor::{BAD, DecorSprites, Piece};
use crate::ui::{BUTTON_BG, BUTTON_ON, DIM, Layout, TEXT, draw_price, price_width};

/// A card with the gap after it, in font pixels.
const CARD: Vec2 = Vec2::new(60.0, 66.0);
const CARD_GAP: f32 = 3.0;
/// Above the cards (tabs and page buttons), and below them (two lines and
/// Close).
const HEAD: f32 = 22.0;
const FOOT: f32 = 26.0;
const EDGE: f32 = 5.0;
/// Fewer cards side by side leave no room for the text under them.
const LEAST_COLS: f32 = 5.0;
const MOST_COLS: f32 = 6.0;
const MOST_ROWS: f32 = 2.0;
const BUTTON_H: f32 = 13.0;
/// The bar that fills up as a project is paid for.
const BAR_H: f32 = 4.0;
/// What can be paid at once, besides all that is missing.
const PAYS: [u32; 2] = [50, 250];
/// Characters on a line of the tag by the thing in hand.
const TAG_CHARS: usize = 18;
/// How long what is known about a spot holds, in ticks: somebody may walk
/// onto it.
const FRESH_TICKS: u64 = 20;

const PANEL_BG: Color = Color::new(0.08, 0.09, 0.11, 0.9);
const CARD_BG: Color = Color::new(0.165, 0.18, 0.212, 1.0);
const HELP: &str = "R turns   Ctrl+Z undoes   Esc puts it away";
const HELP_LINES: &str = "Drag to draw   Ctrl+Z undoes   Esc puts it away";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Always,
    Today,
    /// The town's projects.
    Town,
    Yours,
}

const TABS: [(Tab, &str); 4] = [
    (Tab::Always, "Always"),
    (Tab::Today, "Today"),
    (Tab::Town, "Town"),
    (Tab::Yours, "Yours"),
];

/// What is in hand, waiting for a spot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hand {
    pub item: u16,
    pub turn: u8,
    /// The placed thing being moved; none for a new one.
    pub moving: Option<u32>,
}

/// The thing in hand over the map: where it would go, and whether it can.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aim {
    pub hand: Hand,
    pub tile: u32,
    pub can: Result<(), Refusal>,
}

/// What can be clicked in the shop's panel and bubble.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Tab(Tab),
    Card(u16),
    Earlier,
    Later,
    Close,
    Move,
    TakeAway,
    /// Towards the picked project.
    Pay(u32),
    /// The panel itself.
    Nothing,
}

#[derive(Debug, Default)]
pub struct Shop {
    pub open: bool,
    pub tab: Tab,
    page: usize,
    hand: Option<Hand>,
    /// The placed thing whose bubble is open.
    picked: Option<u32>,
    /// The last of the picked project was paid just now.
    finished: bool,
    /// The placed thing to bring into view.
    go: Option<u32>,
    /// The last tile of the line being drawn.
    line: Option<u32>,
    /// What is known about the spot under the mouse, and since when.
    known: Option<(Aim, u64)>,
}

/// What `tab` offers, in the shop's order.
pub fn goods(tab: Tab, sim: &SimState, cfg: &SimConfig) -> Vec<u16> {
    let specials = sim.specials(cfg);
    let season = sim.calendar(cfg).season;
    let shown = |t: &&Thing| match tab {
        Tab::Always => t.sale == Sale::Always,
        Tab::Today => t.sale == Sale::Season(season) || specials.contains(&t.id),
        Tab::Town => t.sale == Sale::Project,
        Tab::Yours => sim.overseer.owned.contains(&t.id),
    };
    let things = cfg.catalog.things.iter();
    things.filter(shown).map(|t| t.id).collect()
}

/// What putting down a new one takes at once: nothing for a project's site.
fn due(t: &Thing) -> u32 {
    if t.sale == Sale::Project { 0 } else { t.price }
}

/// Where a town project is in the order of things.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Done,
    /// Being built: the placed thing's id, and what is paid.
    UnderWay(u32, u32),
    Next,
    /// After this one.
    After(u16),
}

fn turn_of(item: u16, sim: &SimState, cfg: &SimConfig) -> Turn {
    if let Some(p) = sim.overseer.placed.iter().find(|p| p.item == item) {
        return if cfg.catalog.missing(p) > 0 {
            Turn::UnderWay(p.id, p.paid)
        } else {
            Turn::Done
        };
    }
    if sim.for_sale(item, cfg) {
        return Turn::Next;
    }
    let things = cfg.catalog.things.iter();
    let projects = things.filter(|t| t.sale == Sale::Project);
    let before = projects.take_while(|t| t.id != item).last();
    Turn::After(before.map_or(item, |t| t.id))
}

/// Things that make lines: drawn by dragging.
fn lines(item: u16) -> bool {
    Item::of(item).is_some_and(|i| i.flat() || i.joins())
}

/// The north-west tile of something `size` tiles wide and deep held over
/// `at` (in tiles), centered on it, if all of it is on the map.
pub fn corner(at: Vec2, size: (u32, u32), map: (u32, u32)) -> Option<u32> {
    let half = vec2(size.0 as f32 - 1.0, size.1 as f32 - 1.0) * 0.5;
    let nw = (at - half).floor();
    if nw.x < 0.0 || nw.y < 0.0 {
        return None;
    }
    let (x, y) = (nw.x as u32, nw.y as u32);
    (x + size.0 <= map.0 && y + size.1 <= map.1).then(|| y * map.0 + x)
}

/// The tiles after `a` on the way to `b`, one straight step at a time, so a
/// path drawn with a quick hand has no gaps.
pub fn steps(a: u32, b: u32, w: u32) -> Vec<u32> {
    let (mut x, mut y) = (a % w, a / w);
    let (bx, by) = (b % w, b / w);
    let mut out = Vec::new();
    while (x, y) != (bx, by) {
        if x.abs_diff(bx) >= y.abs_diff(by) {
            x = if x < bx { x + 1 } else { x - 1 };
        } else {
            y = if y < by { y + 1 } else { y - 1 };
        }
        out.push(y * w + x);
    }
    out
}

impl Shop {
    pub fn hand(&self) -> Option<Hand> {
        self.hand
    }

    pub fn picked(&self) -> Option<u32> {
        self.picked
    }

    /// The picked project was finished just now.
    #[cfg(test)]
    fn finished(&self) -> bool {
        self.finished
    }

    /// The middle of what should be brought into view, once.
    pub fn visit(&mut self, sim: &SimState, cfg: &SimConfig) -> Option<Vec2> {
        let id = self.go.take()?;
        let p = sim.overseer.placed.iter().find(|p| p.id == id)?;
        let (wide, deep) = cfg.catalog.thing(p.item)?.size(p.turn);
        let w = sim.world.width();
        let nw = vec2((p.tile % w) as f32, (p.tile / w) as f32);
        Some(nw + vec2(wide as f32, deep as f32) * 0.5)
    }

    /// The mouse draws lines now: it does not move the view.
    pub fn drawing(&self) -> bool {
        self.hand
            .is_some_and(|h| h.moving.is_none() && lines(h.item))
    }

    pub fn toggle(&mut self) {
        self.put_away();
        self.open = !self.open;
    }

    /// Nothing in hand, no line, and no bubble.
    pub fn put_away(&mut self) {
        self.hand = None;
        self.picked = None;
        self.finished = false;
        self.line = None;
        self.known = None;
    }

    /// Esc or a right click: close the last thing opened. False if there was
    /// nothing to close.
    pub fn back(&mut self) -> bool {
        if self.hand.is_some() || self.picked.is_some() {
            self.put_away();
            return true;
        }
        std::mem::take(&mut self.open)
    }

    pub fn show(&mut self, tab: Tab) {
        self.tab = tab;
        self.page = 0;
    }

    /// Take a new thing in hand, or say why not.
    pub fn take(&mut self, item: u16, sim: &SimState, cfg: &SimConfig) -> Option<String> {
        let thing = cfg.catalog.thing(item)?;
        if thing.sale == Sale::Project {
            match turn_of(item, sim, cfg) {
                Turn::Done => return Some(format!("The {} is done", name(item, cfg))),
                Turn::UnderWay(id, _) => {
                    self.pick(id);
                    self.go = Some(id);
                    self.open = false;
                    return None;
                }
                Turn::After(_) => {
                    let first = sim.next_project(cfg).unwrap_or(item);
                    return Some(format!("First the town needs a {}", name(first, cfg)));
                }
                Turn::Next => {}
            }
        } else if !sim.for_sale(item, cfg) {
            return Some(Refusal::NotForSale.message().into());
        }
        if let Some(says) = short(due(thing), sim, cfg) {
            return Some(says);
        }
        self.put_away();
        self.open = false;
        self.hand = Some(Hand {
            item,
            turn: 0,
            moving: None,
        });
        None
    }

    pub fn turn(&mut self, cfg: &SimConfig) {
        if let Some(h) = self.hand.as_mut() {
            let turns = cfg.catalog.thing(h.item).map_or(1, |t| t.turns.max(1));
            h.turn = (h.turn + 1) % turns;
        }
    }

    /// Open the bubble over a placed thing.
    pub fn pick(&mut self, id: u32) {
        self.put_away();
        self.picked = Some(id);
    }

    fn under(&self, at: Vec2, sim: &SimState, cfg: &SimConfig) -> Option<(Hand, u32)> {
        let hand = self.hand?;
        let size = cfg.catalog.thing(hand.item)?.size(hand.turn);
        let map = (sim.world.width(), sim.world.height());
        Some((hand, corner(at, size, map)?))
    }

    /// Where the thing in hand would go with the mouse at `at` (in tiles).
    pub fn aim(&mut self, at: Vec2, sim: &mut SimState, cfg: &SimConfig) -> Option<Aim> {
        let (hand, tile) = self.under(at, sim, cfg)?;
        if let Some((aim, since)) = self.known
            && (aim.hand, aim.tile) == (hand, tile)
            && sim.tick.abs_diff(since) < FRESH_TICKS
        {
            return Some(aim);
        }
        let mut can = sim.can_place(hand.item, tile, hand.turn, hand.moving, cfg);
        let price = cfg.catalog.thing(hand.item).map_or(0, due);
        if can.is_ok() && hand.moving.is_none() && price > sim.overseer.sprigs() {
            can = Err(Refusal::NotEnoughSprigs);
        }
        let aim = Aim { hand, tile, can };
        self.known = Some((aim, sim.tick));
        Some(aim)
    }

    /// A click on the map with something in hand. Returns what to say.
    pub fn put(&mut self, at: Vec2, sim: &mut SimState, cfg: &SimConfig) -> Option<String> {
        let (hand, tile) = self.under(at, sim, cfg)?;
        self.known = None;
        if let Some(id) = hand.moving {
            return match sim.move_placed(id, tile, hand.turn, cfg) {
                Ok(()) => {
                    self.put_away();
                    None
                }
                Err(why) => Some(why.message().into()),
            };
        }
        let done = sim.place(hand.item, tile, hand.turn, cfg);
        // There is only one of it, and the next thing to do is pay.
        if let Ok(id) = done
            && cfg.catalog.thing(hand.item)?.sale == Sale::Project
        {
            self.pick(id);
            return None;
        }
        // A line can start on one that is there, or where nothing can go.
        if self.drawing() {
            self.line = Some(tile);
            if done == Err(Refusal::Taken) {
                return None;
            }
        }
        done.err().map(|why| why.message().into())
    }

    /// The mouse moved with the button down, drawing a line.
    pub fn draw_to(&mut self, at: Vec2, sim: &mut SimState, cfg: &SimConfig) -> Option<String> {
        let from = self.line?;
        let (hand, to) = self.under(at, sim, cfg)?;
        for t in steps(from, to, sim.world.width()) {
            self.known = None;
            self.line = Some(t);
            if let Err(why @ (Refusal::NotEnoughSprigs | Refusal::TooMany)) =
                sim.place(hand.item, t, hand.turn, cfg)
            {
                self.line = None;
                return Some(why.message().into());
            }
        }
        None
    }

    /// Draw a line with the mouse at `at`: it was pressed just now (`begun`),
    /// and is it still down? Returns what to say.
    pub fn mouse(
        &mut self,
        at: Vec2,
        begun: bool,
        down: bool,
        sim: &mut SimState,
        cfg: &SimConfig,
    ) -> Option<String> {
        if !self.drawing() {
            self.line = None;
            return None;
        }
        let says = if begun {
            self.put(at, sim, cfg)
        } else {
            self.draw_to(at, sim, cfg)
        };
        if !down {
            self.line = None;
        }
        says
    }

    /// Do what was clicked in the panel or the bubble. Returns what to say.
    pub fn press(&mut self, p: Press, sim: &mut SimState, cfg: &SimConfig) -> Option<String> {
        match p {
            Press::Tab(tab) => self.show(tab),
            Press::Card(item) => return self.take(item, sim, cfg),
            Press::Earlier => self.page = self.page.saturating_sub(1),
            Press::Later => self.page += 1,
            Press::Close => {
                self.open = false;
                self.put_away();
            }
            Press::Pay(n) => {
                let id = self.picked?;
                if let Some(says) = short(n, sim, cfg) {
                    return Some(says);
                }
                match sim.pay_towards(id, n, cfg) {
                    Ok(paid) => self.finished = paid.done,
                    Err(why) => return Some(why.message().into()),
                }
            }
            Press::Move => {
                let id = self.picked.take()?;
                let p = sim.overseer.placed.iter().find(|p| p.id == id)?;
                self.hand = Some(Hand {
                    item: p.item,
                    turn: p.turn,
                    moving: Some(id),
                });
            }
            Press::TakeAway => {
                let id = self.picked.take()?;
                let p = sim.overseer.placed.iter().find(|p| p.id == id)?;
                let what = name(p.item, cfg);
                let back = sim.take_away(id, cfg)?;
                let sprigs = &cfg.economy.name;
                return Some(format!("Took away the {what}: {back} {sprigs} returned"));
            }
            Press::Nothing => {}
        }
        None
    }

    /// Undo, and say what was done.
    pub fn undo(&mut self, sim: &mut SimState, cfg: &SimConfig) -> String {
        self.known = None;
        undo(sim, cfg)
    }

    /// Forget a picked thing that is gone.
    pub fn tidy(&mut self, sim: &SimState) {
        let gone = |id: u32| !sim.overseer.placed.iter().any(|p| p.id == id);
        let held = self.hand.and_then(|h| h.moving);
        if self.picked.is_some_and(gone) || held.is_some_and(gone) {
            self.put_away();
        }
    }
}

/// What to say when there are not enough Sprigs to pay `price`.
fn short(price: u32, sim: &SimState, cfg: &SimConfig) -> Option<String> {
    let short = price.saturating_sub(sim.overseer.sprigs());
    let name = &cfg.economy.name;
    (short > 0).then(|| format!("You need {short} more {name} for that"))
}

/// Undo, and what to say about it.
fn undo(sim: &mut SimState, cfg: &SimConfig) -> String {
    let sprigs = &cfg.economy.name;
    match sim.undo(cfg) {
        Ok(Undone::Placed { item, back }) => {
            format!(
                "Took back the {}: {back} {sprigs} returned",
                name(item, cfg)
            )
        }
        Ok(Undone::Moved { item }) => {
            format!("Put the {} back where it was", name(item, cfg))
        }
        Ok(Undone::Removed { item, cost }) => {
            format!("Put back the {} for {cost} {sprigs}", name(item, cfg))
        }
        Err(why) => why.message().into(),
    }
}

fn name(item: u16, cfg: &SimConfig) -> String {
    let thing = cfg.catalog.thing(item);
    thing.map_or("thing".into(), |t| t.name.to_lowercase())
}

fn after(s: Season) -> Season {
    match s {
        Season::Spring => Season::Summer,
        Season::Summer => Season::Autumn,
        Season::Autumn => Season::Winter,
        Season::Winter => Season::Spring,
    }
}

const PICK_HINT: &str = "Click a thing, then click where it goes";

/// The two lines under the town's projects.
fn town_says(sim: &SimState, cfg: &SimConfig) -> (&'static str, &'static str) {
    let pay = "Pay a little whenever you like";
    if sim.under_way(cfg).is_some() {
        ("Click the one being built to pay towards it", pay)
    } else if sim.next_project(cfg).is_some() {
        (PICK_HINT, pay)
    } else {
        (
            "The town has built them all",
            "Taking one away pays it all back",
        )
    }
}

/// What the line under the cards says about `t`.
pub fn about(t: &Thing, sim: &SimState, cfg: &SimConfig) -> String {
    if t.sale == Sale::Project {
        return match turn_of(t.id, sim, cfg) {
            Turn::Done => "Finished".into(),
            Turn::UnderWay(_, paid) => format!("{paid} of {} paid", t.price),
            Turn::Next => "The site is free, pay as you go".into(),
            Turn::After(id) => format!("Comes after the {}", name(id, cfg)),
        };
    }
    let owned = sim.overseer.owned.contains(&t.id);
    if let Sale::Season(s) = t.sale
        && !owned
    {
        return format!("In season until {}", after(s).name().to_lowercase());
    }
    let (w, h) = t.size(0);
    let how = if lines(t.id) {
        "Drag to draw a line".into()
    } else if Item::of(t.id) == Some(Item::FlowerBed) {
        "R changes its color".into()
    } else {
        let tiles = if w * h == 1 { "tile" } else { "tiles" };
        let turns = if t.turns > 1 { ", R turns it" } else { "" };
        format!("{w} by {h} {tiles}{turns}")
    };
    if t.sale == Sale::Special && !owned {
        format!("{how}, today only")
    } else {
        how
    }
}

/// Cut `s` into lines of at most `most` characters, between words.
fn wrap(s: &str, most: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in s.split(' ') {
        match out.last_mut() {
            Some(l) if l.len() + 1 + word.len() <= most => {
                l.push(' ');
                l.push_str(word);
            }
            _ => out.push(word.into()),
        }
    }
    out
}

/// What the tag by the thing in hand says.
pub fn tag(aim: &Aim, sim: &SimState, cfg: &SimConfig) -> Vec<String> {
    let Some(t) = cfg.catalog.thing(aim.hand.item) else {
        return Vec::new();
    };
    match aim.can {
        Err(why) => wrap(why.message(), TAG_CHARS),
        Ok(()) if aim.hand.moving.is_some() => vec![t.name.clone(), "Moving is free".into()],
        Ok(()) if t.sale == Sale::Project => vec![t.name.clone(), "The site is free".into()],
        Ok(()) => vec![
            format!("{} {}", t.name, t.price),
            format!("{} left", sim.overseer.sprigs().saturating_sub(t.price)),
        ],
    }
}

/// A button's width: its label and a little room, in font pixels.
fn wide(label: &str) -> f32 {
    label.len() as f32 * ADVANCE + 7.0
}

fn button(font: &Font, r: Rect, label: &str, s: f32, on: bool) {
    draw_rectangle(r.x, r.y, r.w, r.h, if on { BUTTON_ON } else { BUTTON_BG });
    let ink = if on { BLACK } else { TEXT };
    font.draw(label, r.x + 4.0 * s, r.y + 3.0 * s, s, ink);
}

/// A bar filled up to `share`.
fn draw_bar(r: Rect, share: f32) {
    draw_rectangle(r.x, r.y, r.w, r.h, BUTTON_BG);
    draw_rectangle(r.x, r.y, (r.w * share).round(), r.h, BUTTON_ON);
}

/// Where everything in the shop's panel is.
#[derive(Clone, Debug)]
pub struct Panel {
    s: f32,
    pub rect: Rect,
    tabs: [Rect; 4],
    cards: Vec<(u16, Rect)>,
    earlier: Option<Rect>,
    later: Option<Rect>,
    close: Rect,
}

impl Panel {
    pub fn new(shop: &Shop, l: &Layout, screen: Vec2, sim: &SimState, cfg: &SimConfig) -> Panel {
        let gap = 3.0;
        // All in font pixels until the end.
        let room = |s: f32, bottom: f32| vec2(screen.x, bottom - l.bar.h) / s - 2.0 * gap;
        // As large as the rest of the interface and above the powers; in a
        // small window over them, and then smaller.
        let least = vec2(
            LEAST_COLS * CARD.x - CARD_GAP + 2.0 * EDGE,
            HEAD + CARD.y + FOOT,
        );
        let mut tries = (1..=l.s as u32)
            .rev()
            .flat_map(|s| [l.power_top(), screen.y].map(|bottom| (s as f32, bottom)));
        let (s, bottom) = tries
            .find(|&(s, bottom)| room(s, bottom).cmpge(least).all())
            .unwrap_or((1.0, screen.y));
        let room = room(s, bottom);
        let fit = |room: f32, card: f32, most: f32| (room / card).floor().clamp(1.0, most);
        let cols = fit(room.x - 2.0 * EDGE + CARD_GAP, CARD.x, MOST_COLS);
        let rows = fit(room.y - HEAD - FOOT, CARD.y, MOST_ROWS);
        let size = vec2(
            cols * CARD.x - CARD_GAP + 2.0 * EDGE,
            HEAD + rows * CARD.y + FOOT,
        );
        let at = (vec2(0.0, l.bar.h / s) + gap + (room - size) * 0.5).round();
        let put = |x: f32, y: f32, w: f32, h: f32| {
            Rect::new((at.x + x) * s, (at.y + y) * s, w * s, h * s)
        };

        let mut x = EDGE;
        let tabs = TABS.map(|(_, label)| {
            let r = put(x, 4.0, wide(label), BUTTON_H);
            x += wide(label) + 4.0;
            r
        });
        let goods = goods(shop.tab, sim, cfg);
        let each = (cols * rows) as usize;
        let last = goods.len().saturating_sub(1) / each;
        let page = shop.page.min(last);
        let shown = goods.iter().skip(page * each).take(each).enumerate();
        let cards = shown.map(|(i, &item)| {
            let (col, row) = (i % cols as usize, i / cols as usize);
            let x = EDGE + col as f32 * CARD.x;
            let y = HEAD + row as f32 * CARD.y;
            (item, put(x, y, CARD.x - CARD_GAP, CARD.y - CARD_GAP))
        });
        let cards = cards.collect();
        let later_x = size.x - EDGE - wide("Later");
        let later = (page < last).then(|| put(later_x, 4.0, wide("Later"), BUTTON_H));
        let earlier_x = later_x - 4.0 - wide("Earlier");
        let earlier = (page > 0).then(|| put(earlier_x, 4.0, wide("Earlier"), BUTTON_H));
        let close = wide("Close");
        Panel {
            s,
            rect: put(0.0, 0.0, size.x, size.y),
            tabs,
            cards,
            earlier,
            later,
            close: put(
                size.x - EDGE - close,
                size.y - 2.0 - BUTTON_H,
                close,
                BUTTON_H,
            ),
        }
    }

    pub fn press(&self, p: Vec2) -> Option<Press> {
        if let Some(i) = self.tabs.iter().position(|r| r.contains(p)) {
            return Some(Press::Tab(TABS[i].0));
        }
        let on = |r: &Option<Rect>| r.is_some_and(|r| r.contains(p));
        if on(&self.earlier) {
            return Some(Press::Earlier);
        }
        if on(&self.later) {
            return Some(Press::Later);
        }
        if self.close.contains(p) {
            return Some(Press::Close);
        }
        if let Some(item) = self.over(p) {
            return Some(Press::Card(item));
        }
        self.rect.contains(p).then_some(Press::Nothing)
    }

    /// The thing whose card is under `p`.
    fn over(&self, p: Vec2) -> Option<u16> {
        let hit = self.cards.iter().find(|(_, r)| r.contains(p));
        hit.map(|&(item, _)| item)
    }

    /// The things on the cards.
    pub fn items(&self) -> Vec<Item> {
        let ids = self.cards.iter();
        ids.filter_map(|&(id, _)| Item::of(id)).collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        shop: &Shop,
        font: &Font,
        pictures: &DecorSprites,
        sim: &SimState,
        cfg: &SimConfig,
        mouse: Vec2,
    ) {
        let (s, r) = (self.s, self.rect);
        draw_rectangle(r.x, r.y, r.w, r.h, PANEL_BG);
        for (b, (tab, label)) in self.tabs.iter().zip(TABS) {
            button(font, *b, label, s, shop.tab == tab);
        }
        for (b, label) in [(self.earlier, "Earlier"), (self.later, "Later")] {
            if let Some(b) = b {
                button(font, b, label, s, false);
            }
        }
        button(font, self.close, "Close", s, false);

        let over = self.over(mouse);
        for &(id, c) in &self.cards {
            let (Some(t), Some(item)) = (cfg.catalog.thing(id), Item::of(id)) else {
                continue;
            };
            let ring = if over == Some(id) { BUTTON_ON } else { CARD_BG };
            draw_rectangle(c.x, c.y, c.w, c.h, ring);
            let (x, y) = (c.x + s, c.y + s);
            draw_rectangle(x, y, c.w - 2.0 * s, c.h - 2.0 * s, CARD_BG);
            let turn = (t.sale == Sale::Project).then(|| turn_of(id, sim, cfg));
            let dear = due(t) > sim.overseer.sprigs() || matches!(turn, Some(Turn::After(_)));
            let tint = if dear {
                Color::new(0.6, 0.6, 0.64, 1.0)
            } else {
                WHITE
            };
            pictures.draw_card(item, vec2(x + s, y + s), s, tint);
            let ink = if dear { DIM } else { TEXT };
            let y = c.y + 53.0 * s;
            let mid = |w: f32| c.x + ((c.w - w) * 0.5).round();
            match turn {
                Some(Turn::Done) => {
                    font.draw("Done", mid(Font::width("Done", s)), y, s, BUTTON_ON);
                }
                Some(Turn::UnderWay(_, paid)) => {
                    let bar = Rect::new(c.x + 2.0 * s, y - 7.0 * s, c.w - 4.0 * s, BAR_H * s);
                    draw_bar(bar, paid as f32 / t.price as f32);
                    let x = mid(price_width(paid, s));
                    draw_price(font, x, y, s, paid, TEXT);
                }
                _ => {
                    let x = mid(price_width(t.price, s));
                    draw_price(font, x, y, s, t.price, ink);
                }
            }
        }

        let (x, y) = (r.x + 6.0 * s, r.bottom() - 24.0 * s);
        if let Some(t) = over.and_then(|id| cfg.catalog.thing(id)) {
            font.draw(&t.name, x, y, s, TEXT);
            let x = x + (t.name.len() as f32 + 1.0) * ADVANCE * s;
            font.draw(&about(t, sim, cfg), x, y, s, DIM);
        } else {
            let hint = match (shop.tab, self.cards.is_empty()) {
                (Tab::Yours, true) => "What you buy once stays here for good",
                (Tab::Town, _) => town_says(sim, cfg).0,
                _ => PICK_HINT,
            };
            font.draw(hint, x, y, s, TEXT);
        }
        let hour = cfg.time.rollover_hour;
        let note = match shop.tab {
            Tab::Always => "You pay when you put it down".into(),
            Tab::Today => format!("Today's things change at {hour}:00 AM"),
            Tab::Town => town_says(sim, cfg).1.into(),
            Tab::Yours => "Taking a thing away pays it all back".to_string(),
        };
        font.draw(&note, x, y + 11.0 * s, s, DIM);
    }
}

/// What the bubble over a picked thing says and offers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Talk {
    /// Its name, and after it how much of a project is paid.
    title: (String, String),
    /// How much of a project is paid, from 0 to 1.
    bar: Option<f32>,
    /// Once a project is finished: what the town builds next, and its price.
    next: Option<(String, Option<u32>)>,
    /// Rows of buttons: what each does, its label, and whether you can pay.
    rows: Vec<Vec<(Press, String, bool)>>,
}

fn thing_talk(name: &str) -> Talk {
    Talk {
        title: (name.into(), String::new()),
        rows: vec![vec![
            (Press::Move, "Move".into(), true),
            (Press::TakeAway, "Take away".into(), true),
        ]],
        ..Talk::default()
    }
}

/// The bubble over `p`; `finished` when the last of it was paid just now.
pub fn talk(p: &Placed, finished: bool, sim: &SimState, cfg: &SimConfig) -> Talk {
    let Some(t) = cfg.catalog.thing(p.item) else {
        return Talk::default();
    };
    let mut say = thing_talk(&t.name);
    let missing = cfg.catalog.missing(p);
    if finished {
        say.title.0 = format!("The {} is done!", name(p.item, cfg));
        let next = sim.next_project(cfg).and_then(|id| cfg.catalog.thing(id));
        say.next = Some(match next {
            Some(n) => (format!("Next: a {}", name(n.id, cfg)), Some(n.price)),
            None => ("That was the last one".into(), None),
        });
        say.rows = vec![vec![(Press::Close, "Close".into(), true)]];
    } else if missing > 0 {
        say.title.1 = format!("{} of {}", p.paid, t.price);
        say.bar = Some(p.paid as f32 / t.price as f32);
        let some = PAYS.into_iter().filter(|&n| n < missing);
        let pay = |n: u32| {
            let can = n <= sim.overseer.sprigs();
            (Press::Pay(n), format!("Pay {n}"), can)
        };
        say.rows.insert(0, some.chain([missing]).map(pay).collect());
    }
    say
}

#[derive(Clone, Debug)]
struct Button {
    press: Press,
    label: String,
    can: bool,
    rect: Rect,
}

/// The bubble over a picked thing.
#[derive(Clone, Debug)]
pub struct Bubble {
    s: f32,
    talk: Talk,
    pub rect: Rect,
    buttons: Vec<Button>,
}

/// The top-left corner of a box of this size just above the point `top` on
/// the screen.
fn above(top: Vec2, size: Vec2, l: &Layout, screen: Vec2) -> Vec2 {
    (top - vec2(size.x * 0.5, size.y))
        .min(screen - size)
        .max(vec2(0.0, l.bar.h))
        .round()
}

impl Bubble {
    /// The bubble for what `shop` has picked, over its picture.
    pub fn over(
        shop: &Shop,
        (pictures, placed): (&DecorSprites, &[Piece]),
        (sim, cfg): (&SimState, &SimConfig),
        cam: &Camera,
        l: &Layout,
        screen: Vec2,
    ) -> Option<Bubble> {
        let id = shop.picked?;
        let piece = placed.iter().find(|p| p.id == id)?;
        let p = sim.overseer.placed.iter().find(|p| p.id == id)?;
        let top = cam.world_to_screen(pictures.top(piece), screen);
        let foot = cam.world_to_screen(piece.foot, screen);
        let talk = talk(p, shop.finished, sim, cfg);
        Some(Bubble::new(talk, (top, foot), l, screen))
    }

    /// Above `top`, or else below `foot` (points on the screen), so it hides
    /// nothing of what it is about; but never off the screen.
    pub fn new(talk: Talk, (top, foot): (Vec2, Vec2), l: &Layout, screen: Vec2) -> Bubble {
        let s = l.s;
        // All in font pixels until the end.
        let row = |r: &Vec<(Press, String, bool)>| {
            let all: f32 = r.iter().map(|(_, label, _)| wide(label) + 4.0).sum();
            all - 4.0
        };
        let title = (talk.title.0.len() + talk.title.1.len() + 1) as f32 * ADVANCE;
        let next = talk.next.as_ref();
        let next = next.map_or(0.0, |(text, _)| text.len() as f32 * ADVANCE);
        let w = talk.rows.iter().map(row).fold(title.max(next), f32::max) + 8.0;
        let mut y = LINE + 6.0;
        y += if talk.bar.is_some() { BAR_H + 4.0 } else { 0.0 };
        y += match &talk.next {
            Some((_, price)) => LINE * if price.is_some() { 2.0 } else { 1.0 } + 3.0,
            None => 0.0,
        };
        let rows = talk.rows.len() as f32 * (BUTTON_H + 4.0);
        let size = vec2(w, y + rows) * s;
        let gap = 4.0 * s;
        let mut at = above(top - vec2(0.0, gap), size, l, screen);
        let under = (foot.y + gap).round();
        if top.y - gap - size.y < l.bar.h && under > l.bar.h && under + size.y <= screen.y {
            at.y = under;
        }
        let mut buttons = Vec::new();
        for row in &talk.rows {
            let mut x = 4.0;
            for (press, label, can) in row {
                let (p, w) = (at + vec2(x, y) * s, wide(label));
                buttons.push(Button {
                    press: *press,
                    label: label.clone(),
                    can: *can,
                    rect: Rect::new(p.x, p.y, w * s, BUTTON_H * s),
                });
                x += w + 4.0;
            }
            y += BUTTON_H + 4.0;
        }
        Bubble {
            s,
            talk,
            rect: Rect::new(at.x, at.y, size.x, size.y),
            buttons,
        }
    }

    pub fn press(&self, p: Vec2) -> Option<Press> {
        let hit = self.buttons.iter().find(|b| b.rect.contains(p));
        let on = || self.rect.contains(p).then_some(Press::Nothing);
        hit.map(|b| b.press).or_else(on)
    }

    pub fn draw(&self, font: &Font) {
        let (s, r) = (self.s, self.rect);
        draw_rectangle(r.x, r.y, r.w, r.h, PANEL_BG);
        let (x, y) = (r.x + 4.0 * s, r.y + 4.0 * s);
        let (title, paid) = &self.talk.title;
        let ink = if self.talk.next.is_some() {
            BUTTON_ON
        } else {
            TEXT
        };
        font.draw(title, x, y, s, ink);
        let after = (title.len() as f32 + 1.0) * ADVANCE * s;
        font.draw(paid, x + after, y, s, DIM);
        let y = y + (LINE + 2.0) * s;
        if let Some(share) = self.talk.bar {
            draw_bar(Rect::new(x, y, r.w - 8.0 * s, BAR_H * s), share);
        }
        if let Some((text, price)) = &self.talk.next {
            font.draw(text, x, y, s, TEXT);
            if let Some(n) = price {
                draw_price(font, x, y + LINE * s, s, *n, TEXT);
            }
        }
        for b in &self.buttons {
            if b.can {
                button(font, b.rect, &b.label, s, false);
            } else {
                let q = b.rect;
                draw_rectangle(q.x, q.y, q.w, q.h, CARD_BG);
                font.draw(&b.label, q.x + 4.0 * s, q.y + 3.0 * s, s, DIM);
            }
        }
    }
}

/// The tag over the thing in hand, whose picture has its top at `top`.
pub fn draw_tag(
    aim: &Aim,
    font: &Font,
    (l, screen): (&Layout, Vec2),
    top: Vec2,
    sim: &SimState,
    cfg: &SimConfig,
) {
    let (s, lines) = (l.s, tag(aim, sim, cfg));
    let chars = lines.iter().map(String::len).max().unwrap_or(0) as f32;
    let size = vec2(chars * ADVANCE + 7.0, lines.len() as f32 * LINE + 4.0) * s;
    let at = above(top - vec2(0.0, 2.0 * s), size, l, screen);
    draw_rectangle(at.x, at.y, size.x, size.y, PANEL_BG);
    for (k, line) in lines.iter().enumerate() {
        let ink = match (aim.can, k) {
            (Err(_), _) => BAD,
            (Ok(()), 0) => TEXT,
            _ => DIM,
        };
        let y = at.y + (3.0 + k as f32 * LINE) * s;
        font.draw(line, at.x + 4.0 * s, y, s, ink);
    }
}

/// How large the help line is: as large as the rest where there is room.
fn help_scale(text: &str, s: f32, screen: Vec2) -> f32 {
    let w = Font::width(text, 1.0) + 8.0;
    (screen.x / w).floor().clamp(1.0, s)
}

/// What the keys do while something is in hand, just above the power bar.
pub fn draw_help(shop: &Shop, font: &Font, l: &Layout, screen: Vec2) {
    let text = if shop.drawing() { HELP_LINES } else { HELP };
    let s = help_scale(text, l.s, screen);
    let w = Font::width(text, s);
    let (x, y) = ((screen.x - w) * 0.5, l.hint_y());
    draw_rectangle(
        x - 4.0 * s,
        y - 2.0 * s,
        w + 8.0 * s,
        (LINE + 2.0) * s,
        PANEL_BG,
    );
    font.draw(text, x, y, s, TEXT);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Window sizes and how large the interface is: 3 at 150% display scaling.
    const WINDOWS: [(Vec2, f32); 6] = [
        (Vec2::new(640.0, 360.0), 2.0),
        (Vec2::new(1280.0, 720.0), 2.0),
        (Vec2::new(2560.0, 1440.0), 2.0),
        (Vec2::new(640.0, 360.0), 3.0),
        (Vec2::new(853.0, 480.0), 3.0),
        (Vec2::new(1280.0, 720.0), 3.0),
    ];

    const SIZES: [Vec2; 3] = [
        Vec2::new(640.0, 360.0),
        Vec2::new(1280.0, 720.0),
        Vec2::new(2560.0, 1440.0),
    ];

    fn town() -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        sim.overseer.grant(5_000, &cfg.economy);
        (cfg, sim)
    }

    fn id(cfg: &SimConfig, key: &str) -> u16 {
        cfg.catalog.things.iter().find(|t| t.key == key).unwrap().id
    }

    /// The middle of `tile`.
    fn over(sim: &SimState, tile: u32) -> Vec2 {
        let w = sim.world.width();
        vec2((tile % w) as f32 + 0.5, (tile / w) as f32 + 0.5)
    }

    /// The first of `n` tiles in a row where `item` can go.
    fn row(sim: &mut SimState, cfg: &SimConfig, item: u16, n: u32) -> u32 {
        let (camp, w) = (sim.camp.tile, sim.world.width());
        (0..40 * w)
            .map(|k| camp - 20 * w + k)
            .find(|&t| (0..n).all(|d| sim.can_place(item, t + d, 0, None, cfg).is_ok()))
            .unwrap()
    }

    #[test]
    fn the_tabs_show_what_is_for_sale() {
        let (cfg, mut sim) = town();
        assert_eq!(goods(Tab::Always, &sim, &cfg).len(), 11);
        let today = goods(Tab::Today, &sim, &cfg);
        assert_eq!(today.len(), 4, "three specials and the season's");
        assert!(today.iter().all(|&i| sim.for_sale(i, &cfg)));
        assert!(goods(Tab::Yours, &sim, &cfg).is_empty());
        assert_eq!(goods(Tab::Town, &sim, &cfg), [24, 25, 26, 27]);
        let (swing, bench) = (id(&cfg, "swing"), id(&cfg, "bench"));
        sim.overseer.owned = vec![swing, bench];
        assert_eq!(goods(Tab::Yours, &sim, &cfg), [bench, swing]);
    }

    #[test]
    fn the_panel_fits_a_small_window_and_every_card_can_be_reached() {
        let (cfg, mut sim) = town();
        sim.overseer.owned = cfg.catalog.things.iter().map(|t| t.id).collect();
        let inside = |a: &Rect, b: &Rect| {
            a.x >= b.x && a.y >= b.y && a.right() <= b.right() && a.bottom() <= b.bottom()
        };
        for (screen, s) in WINDOWS {
            let l = Layout::new(screen, s, false);
            let whole = Rect::new(0.0, l.bar.h, screen.x, screen.y - l.bar.h);
            for (tab, _) in TABS {
                let mut shop = Shop::default();
                shop.show(tab);
                let mut seen = Vec::new();
                for _ in 0..20 {
                    let p = Panel::new(&shop, &l, screen, &sim, &cfg);
                    assert!(inside(&p.rect, &whole), "{screen} {tab:?}");
                    // Only where there is no room otherwise does it cover
                    // the powers.
                    let tiny = s > 2.0 && screen.x < 900.0;
                    assert!(tiny || p.rect.bottom() <= l.power_top(), "{screen}");
                    assert!(p.rect.w >= (48.0 * ADVANCE + 12.0) * p.s, "text {screen}");
                    let note = p.rect.x + (6.0 + 36.0 * ADVANCE) * p.s;
                    assert!(note <= p.close.x, "under Close {screen}");
                    let mut parts: Vec<Rect> = p.cards.iter().map(|c| c.1).collect();
                    parts.extend(p.tabs);
                    parts.extend(p.earlier);
                    parts.extend(p.later);
                    parts.push(p.close);
                    for (i, a) in parts.iter().enumerate() {
                        assert!(a.w > 0.0 && inside(a, &p.rect), "{screen} {tab:?} {i}");
                        assert!(parts[..i].iter().all(|b| !a.overlaps(b)), "{tab:?} {i}");
                    }
                    seen.extend(p.cards.iter().map(|c| c.0));
                    let Some(later) = p.later else {
                        break;
                    };
                    assert_eq!(p.press(later.center()), Some(Press::Later));
                    shop.press(Press::Later, &mut sim, &cfg);
                }
                assert_eq!(seen, goods(tab, &sim, &cfg), "{screen} {tab:?}");
            }
        }
    }

    #[test]
    fn the_panel_takes_its_clicks_and_leaves_the_rest() {
        let (cfg, sim) = town();
        let screen = SIZES[1];
        let l = Layout::new(screen, 2.0, false);
        let p = Panel::new(&Shop::default(), &l, screen, &sim, &cfg);
        assert_eq!(p.press(p.tabs[1].center()), Some(Press::Tab(Tab::Today)));
        let (item, r) = p.cards[6];
        assert_eq!(p.press(r.center()), Some(Press::Card(item)));
        assert_eq!(p.press(p.close.center()), Some(Press::Close));
        let edge = p.rect.point() + 1.0;
        assert_eq!(p.press(edge), Some(Press::Nothing), "not the world");
        assert_eq!(p.press(p.rect.point() - 2.0), None);
    }

    #[test]
    fn the_help_line_fits_every_window() {
        for (screen, s) in WINDOWS {
            for text in [HELP, HELP_LINES] {
                let s = help_scale(text, s, screen);
                assert!(s >= 1.0 && Font::width(text, s) + 8.0 * s <= screen.x);
            }
        }
        assert_eq!(help_scale(HELP, 3.0, vec2(1280.0, 720.0)), 3.0);
    }

    #[test]
    fn what_is_said_about_a_thing_fits_under_the_cards() {
        let (cfg, sim) = town();
        for t in &cfg.catalog.things {
            let s = about(t, &sim, &cfg);
            assert!(!s.is_empty());
            assert!(t.name.len() + 1 + s.len() <= 48, "{}: {s}", t.name);
        }
        let says = |key: &str| about(cfg.catalog.thing(id(&cfg, key)).unwrap(), &sim, &cfg);
        assert_eq!(says("bench"), "2 by 1 tiles, R turns it");
        assert_eq!(says("flower_bed"), "R changes its color");
        assert_eq!(says("dirt_path"), "Drag to draw a line");
        assert_eq!(says("swing"), "2 by 1 tiles, today only");
        assert_eq!(says("paper_lanterns"), "In season until autumn");
        assert_eq!(says("candle_arch"), "In season until spring");
    }

    #[test]
    fn a_card_puts_the_thing_in_hand_if_you_can_pay() {
        let (cfg, mut sim) = town();
        let bench = id(&cfg, "bench");
        let mut shop = Shop {
            open: true,
            ..Shop::default()
        };
        assert_eq!(shop.press(Press::Card(bench), &mut sim, &cfg), None);
        assert_eq!(shop.hand().map(|h| h.item), Some(bench));
        assert!(!shop.open, "out of the way");
        shop.turn(&cfg);
        assert_eq!(shop.hand().map(|h| h.turn), Some(1));
        shop.turn(&cfg);
        assert_eq!(shop.hand().map(|h| h.turn), Some(0));

        let mut cfg = cfg;
        cfg.catalog.things[0].price = sim.overseer.sprigs() + 7;
        let mut shop = Shop::default();
        let says = shop.press(Press::Card(1), &mut sim, &cfg);
        assert_eq!(says.as_deref(), Some("You need 7 more Sprigs for that"));
        assert_eq!(shop.hand(), None);
    }

    #[test]
    fn the_thing_in_hand_is_centered_on_the_mouse() {
        let map = (100, 100);
        assert_eq!(corner(vec2(5.2, 3.9), (1, 1), map), Some(305));
        assert_eq!(corner(vec2(5.2, 3.9), (2, 1), map), Some(304));
        assert_eq!(corner(vec2(5.8, 3.9), (2, 1), map), Some(305));
        assert_eq!(corner(vec2(5.8, 3.2), (2, 2), map), Some(205));
        assert_eq!(corner(vec2(-0.1, 3.0), (1, 1), map), None);
        assert_eq!(corner(vec2(99.9, 3.0), (2, 1), map), None);
        assert_eq!(corner(vec2(3.0, 100.0), (1, 1), map), None);
    }

    #[test]
    fn a_click_buys_and_the_thing_stays_in_hand() {
        let (cfg, mut sim) = town();
        let (bench, had) = (id(&cfg, "bench"), sim.overseer.sprigs());
        let mut shop = Shop::default();
        shop.take(bench, &sim, &cfg);
        let t = row(&mut sim, &cfg, bench, 1);
        let at = over(&sim, t) + vec2(0.5, 0.0);
        let aim = shop.aim(at, &mut sim, &cfg).unwrap();
        assert_eq!((aim.tile, aim.can), (t, Ok(())));
        let left = format!("{} left", had - 60);
        assert_eq!(tag(&aim, &sim, &cfg), ["Bench 60", &left]);
        assert_eq!(sim.overseer.sprigs(), had, "looking is free");
        assert_eq!(shop.put(at, &mut sim, &cfg), None);
        assert_eq!(sim.overseer.sprigs(), had - 60);
        assert_eq!(shop.hand().map(|h| h.item), Some(bench), "for the next one");
        // A spot that is taken says why, and nothing is paid.
        let aim = shop.aim(at, &mut sim, &cfg).unwrap();
        assert_eq!(aim.can, Err(Refusal::Taken));
        assert_eq!(tag(&aim, &sim, &cfg).join(" "), Refusal::Taken.message());
        let says = shop.put(at, &mut sim, &cfg);
        assert_eq!(says.as_deref(), Some(Refusal::Taken.message()));
        assert_eq!(sim.overseer.sprigs(), had - 60);
        assert_eq!(
            undo(&mut sim, &cfg),
            "Took back the bench: 60 Sprigs returned"
        );
        assert_eq!(sim.overseer.sprigs(), had);
        assert_eq!(undo(&mut sim, &cfg), Refusal::NothingToUndo.message());
    }

    #[test]
    fn dragging_draws_a_line_without_gaps() {
        let w = 10;
        assert_eq!(steps(11, 11, w), Vec::<u32>::new());
        assert_eq!(steps(11, 14, w), [12, 13, 14]);
        assert_eq!(steps(14, 11, w), [13, 12, 11]);
        let bent = steps(11, 33, w);
        assert_eq!(bent.last(), Some(&33));
        let mut last = 11_u32;
        for t in bent {
            let (dx, dy) = ((t % w).abs_diff(last % w), (t / w).abs_diff(last / w));
            assert_eq!(dx + dy, 1, "one straight step at a time");
            last = t;
        }

        let (cfg, mut sim) = town();
        let path = id(&cfg, "dirt_path");
        let had = sim.overseer.sprigs();
        let t = row(&mut sim, &cfg, path, 5);
        let mut shop = Shop::default();
        assert!(!shop.drawing());
        shop.take(path, &sim, &cfg);
        assert!(shop.drawing());
        assert_eq!(shop.put(over(&sim, t), &mut sim, &cfg), None);
        assert_eq!(shop.draw_to(over(&sim, t + 4), &mut sim, &cfg), None);
        assert_eq!(sim.overseer.placed.len(), 5);
        // Going back over it costs nothing and says nothing.
        assert_eq!(shop.draw_to(over(&sim, t), &mut sim, &cfg), None);
        assert_eq!(sim.overseer.sprigs(), had - 20);
        shop.mouse(over(&sim, t), false, false, &mut sim, &cfg);
        shop.draw_to(over(&sim, t) - vec2(0.0, 1.0), &mut sim, &cfg);
        assert_eq!(sim.overseer.placed.len(), 5, "the button is up");
        // A line can carry on from one that is there.
        assert_eq!(shop.put(over(&sim, t), &mut sim, &cfg), None);
        assert_eq!(shop.draw_to(over(&sim, t + 1), &mut sim, &cfg), None);
        assert_eq!(sim.overseer.placed.len(), 5);
        shop.mouse(over(&sim, t), false, false, &mut sim, &cfg);

        // It can start where nothing can go: it begins at the first spot
        // that will have it.
        let blocked = (t - 8 * sim.world.width()..t)
            .rev()
            .find(|&x| {
                sim.can_place(path, x, 0, None, &cfg).is_err()
                    && sim.can_place(path, x + 1, 0, None, &cfg).is_ok()
            })
            .unwrap();
        assert!(shop.put(over(&sim, blocked), &mut sim, &cfg).is_some());
        assert_eq!(shop.draw_to(over(&sim, blocked + 1), &mut sim, &cfg), None);
        assert_eq!(sim.overseer.placed.len(), 6);
    }

    #[test]
    fn a_box_over_a_thing_never_leaves_the_screen() {
        for screen in SIZES {
            let l = Layout::new(screen, 2.0, false);
            let size = vec2(200.0, 60.0);
            let mid = screen * 0.5;
            let at = above(mid, size, &l, screen);
            assert_eq!(at + vec2(size.x * 0.5, size.y), mid);
            for x in [-40.0, 3.0, screen.x - 3.0, screen.x + 90.0] {
                for y in [-50.0, 10.0, screen.y + 300.0] {
                    let at = above(vec2(x, y), size, &l, screen);
                    assert!(at.x >= 0.0 && at.x + size.x <= screen.x, "{at}");
                    assert!(at.y >= l.bar.h && at.y + size.y <= screen.y, "{at}");
                }
            }
        }
    }

    /// Even a quick flick or tap, all between two frames, is drawn in full.
    #[test]
    fn a_quick_line_reaches_where_the_button_came_up() {
        let (cfg, mut sim) = town();
        let path = id(&cfg, "dirt_path");
        let t = row(&mut sim, &cfg, path, 6);
        let mut shop = Shop::default();
        shop.take(path, &sim, &cfg);
        shop.mouse(over(&sim, t), true, true, &mut sim, &cfg);
        shop.mouse(over(&sim, t + 4), false, false, &mut sim, &cfg);
        assert_eq!(sim.overseer.placed.len(), 5);
        shop.mouse(over(&sim, t), false, false, &mut sim, &cfg);
        shop.mouse(over(&sim, t + 5), true, false, &mut sim, &cfg);
        assert_eq!(sim.overseer.placed.len(), 6, "a tap");
        let below = over(&sim, t) + vec2(0.0, 1.0);
        shop.mouse(below, false, true, &mut sim, &cfg);
        assert_eq!(sim.overseer.placed.len(), 6, "pressed somewhere else");
    }

    #[test]
    fn a_line_stops_when_the_sprigs_run_out() {
        let (mut cfg, mut sim) = town();
        let path = id(&cfg, "dirt_path");
        cfg.catalog.things[0].price = sim.overseer.sprigs() / 3;
        let t = row(&mut sim, &cfg, path, 6);
        let mut shop = Shop::default();
        shop.take(path, &sim, &cfg);
        shop.put(over(&sim, t), &mut sim, &cfg);
        let says = shop.draw_to(over(&sim, t + 5), &mut sim, &cfg);
        assert_eq!(says.as_deref(), Some(Refusal::NotEnoughSprigs.message()));
        assert_eq!(sim.overseer.placed.len(), 3);
        assert_eq!(shop.draw_to(over(&sim, t), &mut sim, &cfg), None, "once");
    }

    #[test]
    fn a_placed_thing_can_be_moved_or_taken_away() {
        let (cfg, mut sim) = town();
        let (lamp, had) = (id(&cfg, "lamp"), sim.overseer.sprigs());
        let t = row(&mut sim, &cfg, lamp, 1);
        let n = sim.place(lamp, t, 0, &cfg).unwrap();
        let mut shop = Shop::default();
        shop.pick(n);
        assert_eq!(shop.picked(), Some(n));
        shop.press(Press::Move, &mut sim, &cfg);
        assert_eq!(shop.hand().and_then(|h| h.moving), Some(n));
        assert!(sim.placed_at(t, &cfg).is_some(), "there until put down");
        let to = row(&mut sim, &cfg, lamp, 1);
        let aim = shop.aim(over(&sim, to), &mut sim, &cfg).unwrap();
        assert_eq!(tag(&aim, &sim, &cfg), ["Lamp", "Moving is free"]);
        assert_eq!(shop.put(over(&sim, to), &mut sim, &cfg), None);
        assert_eq!(shop.hand(), None, "put down");
        assert_eq!(sim.placed_at(to, &cfg).map(|p| p.id), Some(n));
        assert_eq!(undo(&mut sim, &cfg), "Put the lamp back where it was");
        shop.pick(n);
        let says = shop.press(Press::TakeAway, &mut sim, &cfg);
        let want = "Took away the lamp: 90 Sprigs returned";
        assert_eq!(says.as_deref(), Some(want));
        assert_eq!((shop.picked(), sim.overseer.sprigs()), (None, had));
        assert_eq!(undo(&mut sim, &cfg), "Put back the lamp for 90 Sprigs");
        let n = sim.overseer.placed[0].id;
        sim.take_away(n, &cfg);
        shop.pick(n);
        shop.tidy(&sim);
        assert_eq!(shop.picked(), None);
    }

    #[test]
    fn esc_closes_one_thing_at_a_time() {
        let (cfg, sim) = town();
        let mut shop = Shop::default();
        assert!(!shop.back(), "nothing to close");
        shop.toggle();
        shop.take(id(&cfg, "oak"), &sim, &cfg);
        assert!(shop.hand().is_some());
        assert!(shop.back());
        assert_eq!((shop.hand(), shop.open), (None, false));
        assert!(!shop.back());
        shop.pick(4);
        assert!(shop.back());
        assert_eq!(shop.picked(), None);
        shop.toggle();
        assert!(shop.open && shop.back());
        assert!(!shop.open);
    }

    #[test]
    fn the_tag_and_the_bubble_fit() {
        use Refusal::*;
        for r in [
            NotForSale,
            OneAtATime,
            NotEnoughSprigs,
            OffTheMap,
            Unseen,
            Water,
            Ground,
            Field,
            Wild,
            Taken,
            Dug,
            Somebody,
            CutsOff,
            TownNeedsIt,
            Crowded,
            TooMany,
        ] {
            let lines = wrap(r.message(), TAG_CHARS);
            assert!(lines.len() <= 3, "{r:?}: {lines:?}");
            assert!(lines.iter().all(|l| l.len() <= TAG_CHARS), "{lines:?}");
        }
        for screen in SIZES {
            let l = Layout::new(screen, 2.0, false);
            for top in [Vec2::ZERO, screen, screen * 0.5, vec2(screen.x, 0.0)] {
                let b = Bubble::new(thing_talk("Stepping stones"), (top, top), &l, screen);
                let (r, go, away) = (b.rect, b.buttons[0].rect, b.buttons[1].rect);
                assert!(r.x >= 0.0 && r.y >= l.bar.h && r.right() <= screen.x);
                assert!(r.bottom() <= screen.y, "{screen} {top}");
                assert!(!go.overlaps(&away));
                assert_eq!(b.press(go.center()), Some(Press::Move));
                assert_eq!(b.press(away.center()), Some(Press::TakeAway));
                assert_eq!(b.press(r.point() + 1.0), Some(Press::Nothing));
            }
        }
    }

    /// Take the next project from its card and mark out its site.
    fn start(shop: &mut Shop, sim: &mut SimState, cfg: &SimConfig, key: &str) -> u32 {
        let item = id(cfg, key);
        assert_eq!(shop.press(Press::Card(item), sim, cfg), None);
        assert_eq!(shop.hand().map(|h| h.item), Some(item), "{key}");
        let t = row(sim, cfg, item, 1);
        // Its four tiles meet in the middle.
        let at = over(sim, t) + 0.5;
        assert_eq!(shop.put(at, sim, cfg), None);
        sim.placed_at(t, cfg).unwrap().id
    }

    fn pays(sim: &SimState, cfg: &SimConfig) -> Vec<u32> {
        let p = sim.overseer.placed.last().unwrap();
        let rows = talk(p, false, sim, cfg).rows;
        let all = rows.iter().flatten();
        all.filter_map(|(p, ..)| match p {
            Press::Pay(n) => Some(*n),
            _ => None,
        })
        .collect()
    }

    #[test]
    fn a_site_is_free_and_opens_its_pay_panel() {
        let (cfg, mut sim) = town();
        // It can start with an empty wallet.
        let all = sim.overseer.sprigs();
        let mut dear = cfg.clone();
        dear.catalog.things[0].price = all;
        let t = row(&mut sim, &dear, 1, 1);
        sim.place(1, t, 0, &dear).unwrap();
        assert_eq!(sim.overseer.sprigs(), 0);
        let mut shop = Shop::default();
        let fountain = id(&cfg, "fountain");
        shop.take(fountain, &sim, &cfg);
        let t = row(&mut sim, &cfg, fountain, 1);
        let aim = shop.aim(over(&sim, t) + 0.5, &mut sim, &cfg).unwrap();
        assert_eq!((aim.tile, aim.can), (t, Ok(())));
        assert_eq!(tag(&aim, &sim, &cfg), ["Fountain", "The site is free"]);
        shop.put_away();
        let n = start(&mut shop, &mut sim, &cfg, "fountain");
        assert_eq!((shop.hand(), shop.picked()), (None, Some(n)));
        let says = shop.press(Press::Pay(50), &mut sim, &cfg);
        assert_eq!(says.as_deref(), Some("You need 50 more Sprigs for that"));
        assert_eq!(shop.picked(), Some(n), "still open");
    }

    #[test]
    fn the_pay_panel_offers_fifty_two_fifty_and_the_rest() {
        let (cfg, mut sim) = town();
        let mut shop = Shop::default();
        let had = sim.overseer.sprigs();
        let n = start(&mut shop, &mut sim, &cfg, "fountain");
        assert_eq!(pays(&sim, &cfg), [50, 250, 500]);
        assert_eq!(shop.press(Press::Pay(250), &mut sim, &cfg), None);
        assert_eq!(sim.overseer.sprigs(), had - 250);
        assert_eq!(pays(&sim, &cfg), [50, 250], "the rest is 250");
        shop.press(Press::Pay(50), &mut sim, &cfg);
        let p = sim.overseer.placed[0].clone();
        let say = talk(&p, false, &sim, &cfg);
        assert_eq!(say.title, ("Fountain".into(), "300 of 500".into()));
        assert_eq!(say.bar, Some(0.6));
        assert_eq!(pays(&sim, &cfg), [50, 200]);
        for _ in 0..3 {
            shop.press(Press::Pay(50), &mut sim, &cfg);
        }
        assert_eq!(pays(&sim, &cfg), [50]);
        assert_eq!(shop.picked(), Some(n));
        // The last of it finishes it, and the panel says so.
        assert_eq!(shop.press(Press::Pay(50), &mut sim, &cfg), None);
        assert!(shop.finished() && shop.picked() == Some(n));
        let p = sim.overseer.placed[0].clone();
        let say = talk(&p, true, &sim, &cfg);
        assert_eq!(say.title.0, "The fountain is done!");
        assert_eq!(say.next, Some(("Next: a pavilion".into(), Some(1_200))));
        shop.press(Press::Close, &mut sim, &cfg);
        assert_eq!((shop.finished(), shop.picked()), (false, None));
        // From then on it is like any other thing.
        shop.pick(n);
        let say = talk(&p, shop.finished(), &sim, &cfg);
        assert_eq!((say.title.0.as_str(), say.bar), ("Fountain", None));
        let says = shop.press(Press::TakeAway, &mut sim, &cfg);
        let want = "Took away the fountain: 500 Sprigs returned";
        assert_eq!(says.as_deref(), Some(want));
        assert_eq!(sim.overseer.sprigs(), had);
    }

    #[test]
    fn the_towns_cards_go_one_after_another() {
        let (cfg, mut sim) = town();
        sim.overseer.grant(20_000, &cfg.economy);
        let mut shop = Shop::default();
        let keys = ["fountain", "pavilion", "windmill", "clock_tower"];
        let says = |sim: &SimState| {
            keys.map(|k| about(cfg.catalog.thing(id(&cfg, k)).unwrap(), sim, &cfg))
        };
        assert_eq!(
            says(&sim),
            [
                "The site is free, pay as you go",
                "Comes after the fountain",
                "Comes after the pavilion",
                "Comes after the windmill"
            ]
        );
        for (i, key) in keys.into_iter().enumerate() {
            // One that comes later says what comes first.
            if let Some(later) = keys.get(i + 1) {
                let no = shop.press(Press::Card(id(&cfg, later)), &mut sim, &cfg);
                assert_eq!(
                    no,
                    Some(format!(
                        "First the town needs a {}",
                        name(id(&cfg, key), &cfg)
                    ))
                );
                assert_eq!(shop.hand(), None);
            }
            let n = start(&mut shop, &mut sim, &cfg, key);
            shop.press(Press::Pay(50), &mut sim, &cfg);
            assert!(says(&sim)[i].starts_with("50 of "), "{:?}", says(&sim));
            // Its card opens the pay panel again, from anywhere.
            shop.put_away();
            shop.open = true;
            shop.press(Press::Card(id(&cfg, key)), &mut sim, &cfg);
            assert_eq!(
                (shop.picked(), shop.open, shop.hand()),
                (Some(n), false, None)
            );
            let rest = *pays(&sim, &cfg).last().unwrap();
            shop.press(Press::Pay(rest), &mut sim, &cfg);
            assert!(shop.finished());
            assert_eq!(says(&sim)[i], "Finished");
            let no = shop.press(Press::Card(id(&cfg, key)), &mut sim, &cfg);
            assert_eq!(
                no,
                Some(format!("The {} is done", name(id(&cfg, key), &cfg)))
            );
        }
        let last = sim.overseer.placed.last().unwrap();
        let say = talk(last, true, &sim, &cfg);
        assert_eq!(say.next, Some(("That was the last one".into(), None)));
    }

    #[test]
    fn the_pay_panel_fits_every_window() {
        let (cfg, mut sim) = town();
        sim.overseer.placed = vec![terrarium_core::overseer::Placed {
            id: 1,
            item: id(&cfg, "clock_tower"),
            tile: 4_050,
            turn: 0,
            paid: 1_234,
        }];
        for (screen, s) in WINDOWS {
            let l = Layout::new(screen, s, false);
            for fresh in [false, true] {
                for top in [
                    Vec2::ZERO,
                    screen,
                    screen * 0.5,
                    vec2(screen.x + 900.0, 0.0),
                ] {
                    let say = talk(&sim.overseer.placed[0], fresh, &sim, &cfg);
                    let b = Bubble::new(say, (top, top), &l, screen);
                    let r = b.rect;
                    assert!(r.x >= 0.0 && r.right() <= screen.x, "{screen} {s}");
                    assert!(r.y >= l.bar.h && r.bottom() <= screen.y, "{screen} {s}");
                    assert!(!b.buttons.is_empty());
                    for (i, x) in b.buttons.iter().enumerate() {
                        let q = x.rect;
                        assert!(q.x > r.x && q.right() < r.right() && q.bottom() < r.bottom());
                        assert!(b.buttons[..i].iter().all(|o| !o.rect.overlaps(&q)));
                        assert_eq!(b.press(q.center()), Some(x.press));
                    }
                }
            }
        }
    }

    /// Near the top of the screen there is no room over a tall thing: its
    /// bubble goes under it and does not hide it.
    #[test]
    fn the_bubble_does_not_hide_what_it_is_about() {
        for (screen, s) in WINDOWS {
            let l = Layout::new(screen, s, false);
            let x = screen.x * 0.5;
            let talk = || thing_talk("Windmill");
            // Room above: it sits there.
            let (top, foot) = (vec2(x, screen.y * 0.6), vec2(x, screen.y * 0.7));
            let r = Bubble::new(talk(), (top, foot), &l, screen).rect;
            assert!(r.bottom() <= top.y, "{screen} {s}");
            // None: under it.
            let (top, foot) = (vec2(x, l.bar.h + 10.0), vec2(x, l.bar.h + 60.0));
            let r = Bubble::new(talk(), (top, foot), &l, screen).rect;
            assert!(r.y >= foot.y && r.bottom() <= screen.y, "{screen} {s}");
            // It fills the screen: anywhere in sight.
            let (top, foot) = (vec2(x, -50.0), vec2(x, screen.y + 50.0));
            let r = Bubble::new(talk(), (top, foot), &l, screen).rect;
            assert!(r.y >= l.bar.h && r.bottom() <= screen.y, "{screen} {s}");
        }
    }

    /// The card of a project being built leads to it, once.
    #[test]
    fn a_projects_card_shows_the_way_to_its_site() {
        let (cfg, mut sim) = town();
        let mut shop = Shop::default();
        let n = start(&mut shop, &mut sim, &cfg, "fountain");
        assert_eq!(shop.visit(&sim, &cfg), None, "you are there already");
        shop.put_away();
        shop.press(Press::Card(id(&cfg, "fountain")), &mut sim, &cfg);
        let p = sim.overseer.placed.iter().find(|p| p.id == n).unwrap();
        // The middle of its four tiles.
        assert_eq!(shop.visit(&sim, &cfg), Some(over(&sim, p.tile) + 0.5));
        assert_eq!(shop.visit(&sim, &cfg), None);
    }

    #[test]
    fn the_towns_page_says_what_fits_how_far_it_is() {
        let (cfg, mut sim) = town();
        sim.overseer.grant(20_000, &cfg.economy);
        let mut shop = Shop::default();
        let says = |sim: &SimState| town_says(sim, &cfg);
        assert_eq!(says(&sim).0, "Click a thing, then click where it goes");
        for key in ["fountain", "pavilion", "windmill", "clock_tower"] {
            start(&mut shop, &mut sim, &cfg, key);
            let (hint, note) = says(&sim);
            assert_eq!(hint, "Click the one being built to pay towards it");
            assert_eq!(note, "Pay a little whenever you like");
            let rest = *pays(&sim, &cfg).last().unwrap();
            shop.press(Press::Pay(rest), &mut sim, &cfg);
            shop.put_away();
        }
        let (hint, note) = says(&sim);
        assert_eq!(hint, "The town has built them all");
        assert_eq!(note, "Taking one away pays it all back");
        assert!(note.len() <= 36);
    }

    /// Clicking Pay 50 again and again never hits anything else.
    #[test]
    fn the_pay_buttons_stay_under_the_mouse() {
        let (cfg, mut sim) = town();
        sim.overseer.grant(20_000, &cfg.economy);
        let mut shop = Shop::default();
        for key in ["fountain", "pavilion", "windmill", "clock_tower"] {
            let n = start(&mut shop, &mut sim, &cfg, key);
            for (screen, s) in WINDOWS {
                let l = Layout::new(screen, s, false);
                let at = screen * 0.5;
                let bubble = |sim: &SimState| {
                    let p = sim.overseer.placed.last().unwrap();
                    Bubble::new(talk(p, false, sim, &cfg), (at, at), &l, screen)
                };
                let mut sim = sim.clone();
                let mouse = bubble(&sim).buttons[0].rect.center();
                while sim.under_way(&cfg).is_some() {
                    assert_eq!(
                        bubble(&sim).press(mouse),
                        Some(Press::Pay(50)),
                        "{key} {screen}"
                    );
                    sim.pay_towards(n, 50, &cfg).unwrap();
                }
            }
            let rest = *pays(&sim, &cfg).last().unwrap();
            shop.press(Press::Pay(rest), &mut sim, &cfg);
        }
    }
}
