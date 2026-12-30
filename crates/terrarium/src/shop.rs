//! The shop (B): a panel of things to buy, the thing in hand, and the small
//! bubble over a placed thing. What a click or a drag does is decided here,
//! so it is tested without a window.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use macroquad::prelude::*;
use terrarium_core::catalog::{Sale, Thing};
use terrarium_core::overseer::Placed;
use terrarium_core::place::{Refusal, Undone};
use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState};

use crate::art::canvas::Canvas;
use crate::art::decor::{self, Item};
use crate::art::ui_kit::{self as kit, Icon, LINE, Press as Look, Skin};
use crate::camera::Camera;
use crate::hud::{
    self, AT, Ink, Note, POP, Painted, Part, Since, arrow, close, settle, sheet, shown,
};
use crate::render::decor::{DecorSprites, Piece};
use crate::ui::{Area, BUTTON_H, Frame, Layout, Mouse, button_w};
use crate::visits::More;

/// A card in the panel, in font pixels, and the gap after it.
const CARD: (i32, i32) = (74, 86);
const CARD_GAP: i32 = 7;
const LEAST_ACROSS: i32 = 4;
const MOST_ACROSS: i32 = 8;
/// How far the tabs stand up from the paper.
const STRIP: i32 = 17;
/// Above the cards, and below them.
const HEAD: i32 = STRIP + 32;
const FOOT: i32 = 32;
const EDGE: i32 = 12;
/// The page buttons, and the room between them for "2 of 3".
const ARROW: i32 = 19;
const COUNT_W: i32 = 46;
/// What can be paid at once, besides all that is missing.
const PAYS: [u32; 2] = [50, 250];
/// How wide the bubble over a project is: room for every way to pay.
const PAY_W: i32 = 190;
/// How wide a line of the tag by the thing in hand can be.
/// How long what is known about a spot holds, in ticks: somebody may walk
/// onto it.
const FRESH_TICKS: u64 = 20;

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
        Tab::Town => t.in_parts(),
        Tab::Yours => sim.overseer.owned.contains(&t.id),
    };
    let things = cfg.catalog.things.iter();
    things.filter(shown).map(|t| t.id).collect()
}

/// What putting down a new one takes at once: nothing for the site of a
/// project, a bridge, or stairs.
fn due(t: &Thing) -> u32 {
    if t.in_parts() { 0 } else { t.price }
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
    Item::of(item).is_some_and(|i| (i.flat() && !i.way()) || i.joins())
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

    /// Take a new thing in hand, if it can be had.
    pub fn take(&mut self, item: u16, sim: &SimState, cfg: &SimConfig) -> Option<()> {
        let thing = cfg.catalog.thing(item)?;
        if thing.sale == Sale::Project {
            match turn_of(item, sim, cfg) {
                Turn::Done | Turn::After(_) => return None,
                Turn::UnderWay(id, _) => {
                    self.pick(id);
                    self.go = Some(id);
                    self.open = false;
                    return None;
                }
                Turn::Next => {}
            }
        } else if !sim.for_sale(item, cfg) {
            return None;
        }
        if due(thing) > sim.overseer.sprigs() {
            return None;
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

    /// What is in hand, and the tile it would go on. A bridge finds the bank
    /// of the water under the mouse, and turns to go over it; stairs find the
    /// ledge, and turn to go up it.
    fn under(&self, at: Vec2, sim: &mut SimState, cfg: &SimConfig) -> Option<(Hand, u32)> {
        let hand = self.hand?;
        let thing = cfg.catalog.thing(hand.item)?;
        let map = (sim.world.width(), sim.world.height());
        if thing.is_way() {
            let on = corner(at, (1, 1), map)?;
            let spot = if thing.span > 0 {
                sim.bridge_spot(hand.item, on, hand.turn, cfg)
            } else {
                sim.stairs_spot(hand.item, on, hand.turn, cfg)
            };
            let (tile, turn) = spot.unwrap_or((on, hand.turn));
            return Some((Hand { turn, ..hand }, tile));
        }
        Some((hand, corner(at, thing.size(hand.turn), map)?))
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

    /// A click on the map with something in hand. Where it does not fit it
    /// stays there.
    pub fn put(&mut self, at: Vec2, sim: &mut SimState, cfg: &SimConfig) {
        let Some((hand, tile)) = self.under(at, sim, cfg) else {
            return;
        };
        self.known = None;
        if let Some(id) = hand.moving {
            if sim.move_placed(id, tile, hand.turn, cfg).is_ok() {
                self.put_away();
            }
            return;
        }
        let thing = cfg.catalog.thing(hand.item);
        let done = sim.place(hand.item, tile, hand.turn, cfg);
        // The next thing to do is pay.
        if let Ok(id) = done
            && thing.is_some_and(|t| t.in_parts())
        {
            self.pick(id);
            return;
        }
        // A line can start on one that is there, or where nothing can go.
        if self.drawing() {
            self.line = Some(tile);
        }
    }

    /// The mouse moved with the button down, drawing a line.
    pub fn draw_to(&mut self, at: Vec2, sim: &mut SimState, cfg: &SimConfig) {
        let Some(from) = self.line else {
            return;
        };
        let Some((hand, to)) = self.under(at, sim, cfg) else {
            return;
        };
        for t in steps(from, to, sim.world.width()) {
            self.known = None;
            self.line = Some(t);
            let done = sim.place(hand.item, t, hand.turn, cfg);
            if let Err(Refusal::NotEnoughSprigs | Refusal::TooMany) = done {
                self.line = None;
                return;
            }
        }
    }

    /// Draw a line with the mouse at `at`: it was pressed just now (`begun`),
    /// and is it still down?
    pub fn mouse(
        &mut self,
        at: Vec2,
        begun: bool,
        down: bool,
        sim: &mut SimState,
        cfg: &SimConfig,
    ) {
        if !self.drawing() {
            self.line = None;
            return;
        }
        if begun {
            self.put(at, sim, cfg);
        } else {
            self.draw_to(at, sim, cfg);
        }
        if !down {
            self.line = None;
        }
    }

    /// Do what was clicked in the panel or the bubble. Returns what to say.
    pub fn press(&mut self, p: Press, sim: &mut SimState, cfg: &SimConfig) -> Option<String> {
        match p {
            Press::Tab(tab) => self.show(tab),
            Press::Card(item) => {
                self.take(item, sim, cfg);
            }
            Press::Earlier => self.page = self.page.saturating_sub(1),
            Press::Later => self.page += 1,
            Press::Close => {
                self.open = false;
                self.put_away();
            }
            Press::Pay(n) => {
                let id = self.picked?;
                if let Ok(paid) = sim.pay_towards(id, n, cfg) {
                    self.finished = paid.done;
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
                let id = self.picked?;
                if let Err(why) = sim.may_take_away(id, cfg) {
                    return Some(why.message().into());
                }
                self.picked = None;
                return returned(sim.take_away(id, cfg)?, cfg);
            }
            Press::Nothing => {}
        }
        None
    }

    /// Undo, and say what came back.
    pub fn undo(&mut self, sim: &mut SimState, cfg: &SimConfig) -> Option<String> {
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

/// Sprigs that came back.
fn returned(back: u32, cfg: &SimConfig) -> Option<String> {
    (back > 0).then(|| format!("+{back} {}", cfg.economy.name))
}

/// Undo, and what to say about it.
fn undo(sim: &mut SimState, cfg: &SimConfig) -> Option<String> {
    match sim.undo(cfg).ok()? {
        Undone::Placed { back, .. }
        | Undone::Built { back, .. }
        | Undone::Shifted { back, .. }
        | Undone::Improved { back }
        | Undone::Land { back } => returned(back, cfg),
        Undone::Removed { cost, .. } if cost > 0 => Some(format!("-{cost} {}", cfg.economy.name)),
        Undone::Moved { .. } | Undone::Removed { .. } => None,
    }
}

/// What the tag by the thing in hand says: its name, and its price if it
/// is still to be paid.
pub fn tag(aim: &Aim, cfg: &SimConfig) -> Vec<String> {
    let Some(t) = cfg.catalog.thing(aim.hand.item) else {
        return Vec::new();
    };
    let mut says = vec![t.name.clone()];
    if aim.hand.moving.is_none() && due(t) > 0 {
        says.push(t.price.to_string());
    }
    says
}

/// Where everything in the shop's panel is. Its tabs stand up from the
/// paper like those of a card file.
#[derive(Clone, Debug)]
pub struct Panel {
    pub f: Frame,
    tabs: [Area; 4],
    cards: Vec<(u16, Area)>,
    earlier: Option<Area>,
    later: Option<Area>,
    close: Area,
    /// Which page of how many.
    page: (usize, usize),
}

impl Panel {
    pub fn new(shop: &Shop, l: &Layout, sim: &SimState, cfg: &SimConfig) -> Panel {
        let s = l.s;
        let room = ((l.screen.x / s) as i32, (l.screen.y / s) as i32);
        let step = CARD.0 + CARD_GAP;
        let across = ((room.0 - 60) / step).clamp(LEAST_ACROSS, MOST_ACROSS);
        let (w, h) = (across * step + 2 * EDGE - CARD_GAP, HEAD + CARD.1 + FOOT);
        let f = Frame {
            at: vec2(((room.0 - w) / 2) as f32, (room.1 - h - 8) as f32) * s,
            w,
            h,
            s,
        };
        let mut x = EDGE;
        let tabs = TABS.map(|(tab, label)| {
            let w = kit::width(label) + 20;
            let up = if tab == shop.tab { 0 } else { 1 };
            let a = (x, up, w, STRIP - up);
            x += w + 4;
            a
        });
        let goods = goods(shop.tab, sim, cfg);
        let each = across as usize;
        let last = goods.len().saturating_sub(1) / each;
        let page = shop.page.min(last);
        let shown = goods.iter().skip(page * each).take(each).enumerate();
        let cards = shown.map(|(i, &item)| {
            let x = EDGE + i as i32 * step;
            (item, (x, HEAD, CARD.0, CARD.1))
        });
        let cards = cards.collect();
        let y = h - ARROW - 8;
        let later = w - EDGE - ARROW;
        let earlier = later - COUNT_W - ARROW;
        Panel {
            f,
            tabs,
            cards,
            earlier: (page > 0).then_some((earlier, y, ARROW, ARROW)),
            later: (page < last).then_some((later, y, ARROW, ARROW)),
            close: (w - 25, STRIP + 7, 19, 19),
            page: (page, last + 1),
        }
    }

    /// Is `p` on the paper or a tab, and not between the tabs?
    pub fn contains(&self, p: Vec2) -> bool {
        let paper = (0, STRIP, self.f.w, self.f.h - STRIP);
        self.on(paper, p) || self.tabs.iter().any(|&a| self.on(a, p))
    }

    fn on(&self, a: Area, p: Vec2) -> bool {
        self.f.sub(a).contains(p)
    }

    pub fn press(&self, p: Vec2) -> Option<Press> {
        if let Some(i) = self.tabs.iter().position(|&a| self.on(a, p)) {
            return Some(Press::Tab(TABS[i].0));
        }
        let on = |a: Option<Area>| a.is_some_and(|a| self.on(a, p));
        if on(self.earlier) {
            return Some(Press::Earlier);
        }
        if on(self.later) {
            return Some(Press::Later);
        }
        if on(Some(self.close)) {
            return Some(Press::Close);
        }
        if let Some(item) = self.over(p) {
            return Some(Press::Card(item));
        }
        self.contains(p).then_some(Press::Nothing)
    }

    /// The thing whose card is under `p`.
    fn over(&self, p: Vec2) -> Option<u16> {
        let hit = self.cards.iter().find(|&&(_, a)| self.on(a, p));
        hit.map(|&(item, _)| item)
    }
}

/// How a card says what its thing costs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cost {
    Price(u32),
    /// Paid so far, and how much of its bar that fills, in pixels.
    Paid(u32, i32),
    Done,
}

/// One thing's card.
#[derive(Clone, Debug, PartialEq)]
struct Card {
    item: Item,
    at: Area,
    name: String,
    cost: Cost,
    /// Out of reach for now.
    dear: bool,
    lifted: bool,
}

/// The shop's panel as it is now.
#[derive(Clone, Debug, PartialEq)]
struct Shelf {
    size: (i32, i32),
    tabs: [(Area, Look); 4],
    open: usize,
    cards: Vec<Card>,
    sprigs: String,
    earlier: Option<(Area, Look)>,
    later: Option<(Area, Look)>,
    close: (Area, Look),
    page: String,
    season: Season,
    night: bool,
}

/// How far a card's bar fills when all is paid.
const PAID_W: i32 = CARD.0 - 16;

impl Shelf {
    fn new(
        p: &Panel,
        shop: &Shop,
        (sim, cfg): (&SimState, &SimConfig),
        mouse: Mouse,
        night: bool,
    ) -> Shelf {
        let look = |a: Area| (a, mouse.on(p.f.sub(a)));
        let over = p.over(mouse.at);
        let cards = p.cards.iter().filter_map(|&(id, at)| {
            let (t, item) = (cfg.catalog.thing(id)?, Item::of(id)?);
            let turn = (t.sale == Sale::Project).then(|| turn_of(id, sim, cfg));
            let cost = match turn {
                Some(Turn::Done) => Cost::Done,
                Some(Turn::UnderWay(_, paid)) => {
                    Cost::Paid(paid, (PAID_W as u32 * paid / t.price.max(1)) as i32)
                }
                _ => Cost::Price(t.price),
            };
            Some(Card {
                item,
                at,
                name: kit::fit(&t.name, CARD.0 - 6),
                cost,
                dear: due(t) > sim.overseer.sprigs() || matches!(turn, Some(Turn::After(_))),
                lifted: over == Some(id),
            })
        });
        Shelf {
            size: (p.f.w, p.f.h),
            tabs: p.tabs.map(look),
            open: TABS.iter().position(|t| t.0 == shop.tab).unwrap_or(0),
            cards: cards.collect(),
            sprigs: sim.overseer.sprigs().to_string(),
            earlier: p.earlier.map(look),
            later: p.later.map(look),
            close: look(p.close),
            page: match p.page {
                (_, 1) => String::new(),
                (i, n) => format!("{} of {n}", i + 1),
            },
            season: sim.calendar(cfg).season,
            night,
        }
    }
}

/// The picture of `item` on its card. Drawn once a season.
fn picture(item: Item, season: Season) -> Rc<Canvas> {
    type Kept = (Option<Season>, HashMap<Item, Rc<Canvas>>);
    thread_local! {
        static KEPT: RefCell<Kept> = RefCell::default();
    }
    KEPT.with_borrow_mut(|(of, all)| {
        if *of != Some(season) {
            all.clear();
            *of = Some(season);
        }
        let new = || Rc::new(decor::card(item, season));
        all.entry(item).or_insert_with(new).clone()
    })
}

impl Card {
    fn paint(&self, c: &mut Canvas, season: Season, k: &Skin) {
        let (x, y, w, h) = self.at;
        let (x, y) = (AT + x, AT + y - if self.lifted { 2 } else { 0 });
        kit::paper(c, x, y, w, h, k);
        let art = picture(self.item, season);
        let ax = x + (w - art.w) / 2;
        c.rect(ax - 1, y + 6, art.w + 2, art.h + 2, k.paper_edge);
        c.draw(&art, ax, y + 7);
        if self.dear {
            c.rect_a(ax, y + 7, art.w, art.h, k.paper, 0.5);
        }
        let ink = if self.dear { k.soft } else { k.ink };
        let mid = |w: i32| x + (CARD.0 - w) / 2;
        kit::text(c, mid(kit::width(&self.name)), y + 59, &self.name, ink);
        let price = |c: &mut Canvas, y: i32, n: u32| {
            let tag = n.to_string();
            let px = mid(kit::width(&tag) + 15);
            kit::icon(c, Icon::Sprig, px, y - 3);
            kit::text(c, px + 15, y, &tag, ink);
        };
        match self.cost {
            Cost::Price(n) => price(c, y + 72, n),
            Cost::Paid(n, full) => {
                paid_bar(c, (x + 7, y + 49, PAID_W + 2), full, k);
                price(c, y + 72, n);
            }
            Cost::Done => {
                kit::text(c, mid(kit::width("Done")), y + 72, "Done", k.soft);
            }
        }
    }
}

/// A bar with `full` pixels of it filled. Always green: paying is never late.
fn paid_bar(c: &mut Canvas, (x, y, w): (i32, i32, i32), full: i32, k: &Skin) {
    kit::bar(c, x, y, w, 1.0, k);
    c.rect(x + 1 + full, y + 1, (w - 2 - full).max(0), 6, k.paper_edge);
}

impl Part for Shelf {
    fn paint(&self) -> Canvas {
        let k = kit::skin(self.night);
        let (w, h) = self.size;
        let mut c = sheet(w, h);
        for (i, &(a, look)) in self.tabs.iter().enumerate() {
            let fill = match (i == self.open, look) {
                (true, _) => k.paper,
                (false, Look::Normal) => k.paper_edge,
                (false, _) => k.paper_lit,
            };
            kit::slab(&mut c, AT + a.0, AT + a.1, a.2, 30, fill);
            kit::text(&mut c, AT + a.0 + 10, AT + a.1 + 5, TABS[i].1, k.ink);
        }
        let top = AT + STRIP;
        kit::paper(&mut c, AT, top, w, h - STRIP, &k);
        // The front tab opens onto the page.
        let front = self.tabs[self.open].0;
        c.rect(AT + front.0 + 1, top - 1, front.2 - 2, 4, k.paper);

        let end = kit::title(&mut c, AT + 14, top + 9, "Shop", k.ink);
        kit::icon(&mut c, Icon::Sprig, end + 12, top + 11);
        kit::text(&mut c, end + 27, top + 14, &self.sprigs, k.soft);
        close(&mut c, (AT, AT), self.close.0, &k, self.close.1);
        for card in &self.cards {
            card.paint(&mut c, self.season, &k);
        }
        for (b, i) in [(self.earlier, Icon::Left), (self.later, Icon::Right)] {
            if let Some((a, look)) = b {
                arrow(&mut c, (AT, AT), a, i, &k, look);
            }
        }
        let from = AT + w - EDGE - ARROW - COUNT_W;
        let x = from + (COUNT_W - kit::width(&self.page)) / 2;
        kit::text(&mut c, x, AT + h - ARROW - 2, &self.page, k.soft);
        c
    }
}

/// The panel open at `tab`, and where it goes, for a picture of it.
pub fn panel_picture(
    (tab, page): (Tab, usize),
    mouse: Mouse,
    l: &Layout,
    all: (&SimState, &SimConfig),
) -> (Canvas, Frame) {
    let mut shop = Shop::default();
    shop.show(tab);
    shop.page = page;
    let p = Panel::new(&shop, l, all.0, all.1);
    (Shelf::new(&p, &shop, all, mouse, false).paint(), p.f)
}

/// What the bubble over a picked thing says and offers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Talk {
    /// Its name, and after it how much of a project is paid.
    title: (String, String),
    /// How much of a project is paid, from 0 to 1.
    bar: Option<f32>,
    /// Once a project is finished: what the town builds next, and its price.
    next: Option<(String, u32)>,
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
        let next = sim.next_project(cfg).and_then(|id| cfg.catalog.thing(id));
        let next = next.filter(|_| t.sale == Sale::Project);
        say.next = next.map(|n| (n.name.clone(), n.price));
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
    area: Area,
}

/// The bubble over a picked thing.
#[derive(Clone, Debug)]
pub struct Bubble {
    pub f: Frame,
    talk: Talk,
    buttons: Vec<Button>,
}

/// The top-left corner of a box of this size just above the point `top` on
/// the screen.
fn above(top: Vec2, size: Vec2, l: &Layout) -> Vec2 {
    (top - vec2(size.x * 0.5, size.y))
        .min(l.screen - size)
        .max(vec2(0.0, l.top))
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
    ) -> Option<Bubble> {
        let id = shop.picked?;
        let piece = placed.iter().find(|p| p.id == id)?;
        let p = sim.overseer.placed.iter().find(|p| p.id == id)?;
        let top = cam.world_to_screen(pictures.top(piece), l.screen);
        let foot = cam.world_to_screen(piece.foot, l.screen);
        let talk = talk(p, shop.finished, sim, cfg);
        Some(Bubble::new(talk, (top, foot), l))
    }

    /// Above `top`, or else below `foot` (points on the screen), so it hides
    /// nothing of what it is about; but never off the screen.
    pub fn new(talk: Talk, (top, foot): (Vec2, Vec2), l: &Layout) -> Bubble {
        let s = l.s;
        // All in font pixels until the end.
        let row = |r: &Vec<(Press, String, bool)>| {
            let all: i32 = r.iter().map(|(_, label, _)| button_w(label) + 5).sum();
            all - 5
        };
        let title = kit::width(&talk.title.0) + 8 + kit::width(&talk.title.1);
        let next = talk.next.as_ref().map_or(0, |(text, _)| kit::width(text));
        // Paying changes the buttons, and must not move them.
        let least = if talk.bar.is_some() { PAY_W } else { 0 };
        let widest = talk.rows.iter().map(row).fold(title.max(next), i32::max);
        let w = (widest + 20).max(least);
        let mut y = 8 + LINE + 3;
        y += if talk.bar.is_some() { 13 } else { 0 };
        y += match &talk.next {
            Some(_) => 2 * LINE + 5,
            None => 0,
        };
        let h = y + talk.rows.len() as i32 * (BUTTON_H + 5) + 5;
        let size = vec2(w as f32, h as f32) * s;
        let gap = 6.0 * s;
        let mut at = above(top - vec2(0.0, gap), size, l);
        let under = (foot.y + gap).round();
        if top.y - gap - size.y < l.top && under > l.top && under + size.y <= l.screen.y {
            at.y = under;
        }
        let mut buttons = Vec::new();
        for row in &talk.rows {
            let mut x = 10;
            for (press, label, can) in row {
                let w = button_w(label);
                buttons.push(Button {
                    press: *press,
                    label: label.clone(),
                    can: *can,
                    area: (x, y, w, BUTTON_H),
                });
                x += w + 5;
            }
            y += BUTTON_H + 5;
        }
        Bubble {
            f: Frame { at, w, h, s },
            talk,
            buttons,
        }
    }

    pub fn press(&self, p: Vec2) -> Option<Press> {
        let hit = self.buttons.iter().find(|b| self.f.sub(b.area).contains(p));
        let on = || self.f.contains(p).then_some(Press::Nothing);
        hit.map(|b| b.press).or_else(on)
    }
}

/// The bubble as it is now.
#[derive(Clone, Debug, PartialEq)]
struct Say {
    talk: Talk,
    size: (i32, i32),
    buttons: Vec<(Area, String, Look)>,
    night: bool,
}

impl Say {
    fn new(b: &Bubble, mouse: Mouse, night: bool) -> Say {
        let look = |x: &Button| {
            let look = if x.can {
                mouse.on(b.f.sub(x.area))
            } else {
                Look::Off
            };
            (x.area, x.label.clone(), look)
        };
        Say {
            talk: b.talk.clone(),
            size: (b.f.w, b.f.h),
            buttons: b.buttons.iter().map(look).collect(),
            night,
        }
    }
}

impl Part for Say {
    fn paint(&self) -> Canvas {
        let k = kit::skin(self.night);
        let (w, h) = self.size;
        let mut c = sheet(w, h);
        kit::paper(&mut c, AT, AT, w, h, &k);
        let (x, y) = (AT + 10, AT + 8);
        let (title, paid) = &self.talk.title;
        let end = kit::text(&mut c, x, y, title, k.ink);
        kit::text(&mut c, end + 8, y, paid, k.soft);
        let y = y + LINE + 3;
        if let Some(share) = self.talk.bar {
            let full = (share * (w - 22) as f32) as i32;
            paid_bar(&mut c, (x, y, w - 20), full, &k);
        }
        if let Some((text, price)) = &self.talk.next {
            kit::text(&mut c, x, y, text, k.ink);
            kit::icon(&mut c, Icon::Sprig, x, y + LINE - 2);
            kit::text(&mut c, x + 15, y + LINE + 1, &price.to_string(), k.ink);
        }
        for (a, label, look) in &self.buttons {
            hud::press(&mut c, (AT, AT), *a, label, &k, *look);
        }
        c
    }
}

/// The shop as it was last painted, and when it opened.
#[derive(Default)]
pub struct Counter {
    shelf: Painted<Shelf>,
    say: Painted<Say>,
    tag: Painted<Note>,
    more: Painted<More>,
    opened: Since<bool>,
    picked: Since<u32>,
}

impl Counter {
    /// The panel, the bubble, and the tag over the thing in hand, whose
    /// picture has its top at the given point.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        shop: &Shop,
        (panel, bubble, aim): (Option<&Panel>, Option<&Bubble>, Option<(&Aim, Vec2)>),
        l: &Layout,
        (sim, cfg): (&SimState, &SimConfig),
        mouse: Mouse,
        night: bool,
        now: f64,
    ) {
        if let Some((aim, top)) = aim {
            let bad = aim.can.is_err();
            let lines = tag(aim, cfg).into_iter().enumerate();
            let lines = lines.map(|(i, t)| {
                let ink = match (bad, i) {
                    (true, _) => Ink::Bad,
                    (false, 0) => Ink::Plain,
                    _ => Ink::Soft,
                };
                (t, ink)
            });
            let n = Note::new(None, lines.collect(), night);
            let size = vec2(n.w() as f32, n.h() as f32) * l.s;
            let f = n.frame(above(top - vec2(0.0, 4.0 * l.s), size, l), l.s);
            self.tag.draw(n, f, Vec2::ZERO, 1.0);
            // How many more visitors would come to see it.
            let new = !bad && aim.hand.moving.is_none();
            let more = sim.would_come_for(aim.hand.item, cfg);
            if new && more > 0 {
                let more = More::new(more, night);
                let f = more.frame(f.rect(), l.screen, l.s);
                self.more.draw(more, f, Vec2::ZERO, 1.0);
            }
        }
        let age = self.picked.age(bubble.and(shop.picked), now);
        if let Some(b) = bubble {
            let by = vec2(0.0, settle(age, POP) * 8.0 * l.s);
            self.say
                .draw(Say::new(b, mouse, night), b.f, by, shown(age));
        }
        let age = self.opened.age(panel.map(|_| true), now);
        if let Some(p) = panel {
            let by = vec2(0.0, settle(age, POP) * 24.0 * l.s);
            let shelf = Shelf::new(p, shop, (sim, cfg), mouse, night);
            self.shelf.draw(shelf, p.f, by, shown(age));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::ui::Parts;
    use crate::ui::tests::{WINDOWS, inside, parts};

    fn layout((screen, s): (Vec2, f32)) -> Layout {
        Layout::new(screen, s, &parts())
    }

    /// With the shop open, in the belt's place.
    fn shopping((screen, s): (Vec2, f32)) -> Layout {
        let shop = Parts {
            shop: true,
            ..parts()
        };
        Layout::new(screen, s, &shop)
    }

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
        assert_eq!(goods(Tab::Always, &sim, &cfg).len(), 15);
        let today = goods(Tab::Today, &sim, &cfg);
        assert_eq!(today.len(), 4, "three specials and the season's");
        assert!(today.iter().all(|&i| sim.for_sale(i, &cfg)));
        assert!(goods(Tab::Yours, &sim, &cfg).is_empty());
        let of_the_town: Vec<u16> = (24..=27).chain(32..=41).collect();
        assert_eq!(goods(Tab::Town, &sim, &cfg), of_the_town);
        let (swing, bench) = (id(&cfg, "swing"), id(&cfg, "bench"));
        sim.overseer.owned = vec![swing, bench];
        assert_eq!(goods(Tab::Yours, &sim, &cfg), [bench, swing]);
    }

    #[test]
    fn the_panel_fits_a_small_window_and_every_card_can_be_reached() {
        let (cfg, mut sim) = town();
        sim.overseer.owned = cfg.catalog.things.iter().map(|t| t.id).collect();
        for window in WINDOWS {
            let (screen, l) = (window.0, shopping(window));
            let whole = Rect::new(0.0, l.top, screen.x, screen.y - l.top);
            for (tab, _) in TABS {
                let mut shop = Shop::default();
                shop.show(tab);
                let mut seen = Vec::new();
                for _ in 0..20 {
                    let p = Panel::new(&shop, &l, &sim, &cfg);
                    assert!(inside(&p.f.rect(), &whole), "{screen} {tab:?}");
                    for f in l.frames() {
                        assert!(!f.rect().overlaps(&p.f.rect()), "{screen} {f:?}");
                    }
                    let mut parts: Vec<Area> = p.cards.iter().map(|c| c.1).collect();
                    parts.extend(p.tabs);
                    parts.extend(p.earlier);
                    parts.extend(p.later);
                    parts.push(p.close);
                    let parts: Vec<Rect> = parts.iter().map(|&a| p.f.sub(a)).collect();
                    for (i, a) in parts.iter().enumerate() {
                        assert!(inside(a, &p.f.rect()), "{screen} {tab:?} {i}");
                        assert!(parts[..i].iter().all(|b| !a.overlaps(b)), "{tab:?} {i}");
                    }
                    seen.extend(p.cards.iter().map(|c| c.0));
                    let Some(later) = p.later else {
                        break;
                    };
                    assert_eq!(p.press(p.f.sub(later).center()), Some(Press::Later));
                    shop.press(Press::Later, &mut sim, &cfg);
                }
                assert_eq!(seen, goods(tab, &sim, &cfg), "{screen} {tab:?}");
            }
        }
    }

    #[test]
    fn the_panel_takes_its_clicks_and_leaves_the_rest() {
        let (cfg, sim) = town();
        let l = shopping(WINDOWS[1]);
        let p = Panel::new(&Shop::default(), &l, &sim, &cfg);
        let on = |a: Area| p.press(p.f.sub(a).center());
        assert_eq!(on(p.tabs[1]), Some(Press::Tab(Tab::Today)));
        let (item, a) = p.cards[4];
        assert_eq!(on(a), Some(Press::Card(item)));
        assert_eq!(on(p.close), Some(Press::Close));
        let corner = p.f.sub((6, STRIP + 6, 1, 1)).point();
        assert_eq!(p.press(corner), Some(Press::Nothing), "not the world");
        assert_eq!(p.press(p.f.at - 2.0), None);
        let beside_the_tabs = p.f.sub((p.f.w - 10, 4, 1, 1)).point();
        assert_eq!(p.press(beside_the_tabs), None, "the world shows there");
    }

    #[test]
    fn names_fit_their_cards() {
        let (cfg, _) = town();
        for t in &cfg.catalog.things {
            assert!(kit::width(&t.name) <= CARD.0 - 6, "{}", t.name);
        }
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
        assert_eq!(says, None);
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
        assert_eq!(tag(&aim, &cfg), ["Bench", "60"]);
        assert_eq!(sim.overseer.sprigs(), had, "looking is free");
        shop.put(at, &mut sim, &cfg);
        assert_eq!(sim.overseer.sprigs(), had - 60);
        assert_eq!(shop.hand().map(|h| h.item), Some(bench), "for the next one");
        // Where it does not fit it stays in hand, and nothing is paid.
        let aim = shop.aim(at, &mut sim, &cfg).unwrap();
        assert_eq!(aim.can, Err(Refusal::Taken));
        shop.put(at, &mut sim, &cfg);
        assert_eq!(shop.hand().map(|h| h.item), Some(bench));
        assert_eq!(sim.overseer.sprigs(), had - 60);
        assert_eq!(undo(&mut sim, &cfg).as_deref(), Some("+60 Sprigs"));
        assert_eq!(sim.overseer.sprigs(), had);
        assert_eq!(undo(&mut sim, &cfg), None, "nothing left");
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
        shop.put(over(&sim, t), &mut sim, &cfg);
        shop.draw_to(over(&sim, t + 4), &mut sim, &cfg);
        assert_eq!(sim.overseer.placed.len(), 5);
        // Going back over it costs nothing and says nothing.
        shop.draw_to(over(&sim, t), &mut sim, &cfg);
        assert_eq!(sim.overseer.sprigs(), had - 20);
        shop.mouse(over(&sim, t), false, false, &mut sim, &cfg);
        shop.draw_to(over(&sim, t) - vec2(0.0, 1.0), &mut sim, &cfg);
        assert_eq!(sim.overseer.placed.len(), 5, "the button is up");
        // A line can carry on from one that is there.
        shop.put(over(&sim, t), &mut sim, &cfg);
        shop.draw_to(over(&sim, t + 1), &mut sim, &cfg);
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
        shop.put(over(&sim, blocked), &mut sim, &cfg);
        shop.draw_to(over(&sim, blocked + 1), &mut sim, &cfg);
        assert_eq!(sim.overseer.placed.len(), 6);
    }

    #[test]
    fn a_box_over_a_thing_never_leaves_the_screen() {
        for window in WINDOWS {
            let (screen, l) = (window.0, layout(window));
            let size = vec2(200.0, 60.0);
            let mid = screen * 0.5;
            let at = above(mid, size, &l);
            assert_eq!(at, (mid - vec2(size.x * 0.5, size.y)).round());
            for x in [-40.0, 3.0, screen.x - 3.0, screen.x + 90.0] {
                for y in [-50.0, 10.0, screen.y + 300.0] {
                    let at = above(vec2(x, y), size, &l);
                    assert!(at.x >= 0.0 && at.x + size.x <= screen.x, "{at}");
                    assert!(at.y >= l.top && at.y + size.y <= screen.y, "{at}");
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
        shop.draw_to(over(&sim, t + 5), &mut sim, &cfg);
        assert_eq!(sim.overseer.placed.len(), 3);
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
        assert_eq!(tag(&aim, &cfg), ["Lamp"], "moving is free");
        shop.put(over(&sim, to), &mut sim, &cfg);
        assert_eq!(shop.hand(), None, "put down");
        assert_eq!(sim.placed_at(to, &cfg).map(|p| p.id), Some(n));
        assert_eq!(undo(&mut sim, &cfg), None, "back, for free");
        assert_eq!(sim.placed_at(t, &cfg).map(|p| p.id), Some(n));
        shop.pick(n);
        let says = shop.press(Press::TakeAway, &mut sim, &cfg);
        assert_eq!(says.as_deref(), Some("+90 Sprigs"));
        assert_eq!((shop.picked(), sim.overseer.sprigs()), (None, had));
        assert_eq!(undo(&mut sim, &cfg).as_deref(), Some("-90 Sprigs"));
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
        for window in WINDOWS {
            let (screen, l) = (window.0, layout(window));
            for top in [Vec2::ZERO, screen, screen * 0.5, vec2(screen.x, 0.0)] {
                let b = Bubble::new(thing_talk("Stepping stones"), (top, top), &l);
                let [go, away] = [0, 1].map(|i| b.f.sub(b.buttons[i].area));
                let r = b.f.rect();
                assert!(r.x >= 0.0 && r.y >= l.top && r.right() <= screen.x);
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
        shop.put(at, sim, cfg);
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
        assert_eq!(tag(&aim, &cfg), ["Fountain"], "the site is free");
        shop.put_away();
        let n = start(&mut shop, &mut sim, &cfg, "fountain");
        assert_eq!((shop.hand(), shop.picked()), (None, Some(n)));
        let says = shop.press(Press::Pay(50), &mut sim, &cfg);
        assert_eq!(says, None);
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
        assert_eq!(say.title.0, "Fountain");
        assert_eq!(say.next, Some(("Pavilion".into(), 1_200)));
        shop.press(Press::Close, &mut sim, &cfg);
        assert_eq!((shop.finished(), shop.picked()), (false, None));
        // From then on it is like any other thing.
        shop.pick(n);
        let say = talk(&p, shop.finished(), &sim, &cfg);
        assert_eq!((say.title.0.as_str(), say.bar), ("Fountain", None));
        let says = shop.press(Press::TakeAway, &mut sim, &cfg);
        assert_eq!(says.as_deref(), Some("+500 Sprigs"));
        assert_eq!(sim.overseer.sprigs(), had);
    }

    /// Water near the fire that `item` can go over from here.
    fn water(sim: &mut SimState, cfg: &SimConfig, item: u16) -> u32 {
        let (w, fire) = (sim.world.width(), sim.camp.tile);
        let mut near: Vec<u32> = (0..sim.world.len() as u32)
            .filter(|&t| sim.world.river_at(t as usize))
            .collect();
        near.sort_by_key(|&t| (t % w).abs_diff(fire % w) + (t / w).abs_diff(fire / w));
        let fits = |t: &u32| {
            let spot = sim.bridge_spot(item, *t, 0, cfg);
            spot.is_some_and(|(at, turn)| sim.can_place(item, at, turn, None, cfg).is_ok())
        };
        near.into_iter().find(fits).unwrap()
    }

    #[test]
    fn a_bridge_finds_the_water_and_is_paid_for_bit_by_bit() {
        let (cfg, mut sim) = town();
        let (log, had) = (id(&cfg, "log_bridge"), sim.overseer.sprigs());
        let wet = water(&mut sim, &cfg, log);
        let mut shop = Shop::default();
        shop.press(Press::Card(log), &mut sim, &cfg);
        assert!(!shop.drawing(), "one at a time");
        // Over dry land it says why not.
        let dry = sim.villagers[0].tile;
        let aim = shop.aim(over(&sim, dry), &mut sim, &cfg).unwrap();
        assert_eq!((aim.tile, aim.can), (dry, Err(Refusal::Dry)));
        // Whichever way it is held, it goes from bank to bank.
        let mut at = Vec::new();
        for _ in 0..2 {
            let aim = shop.aim(over(&sim, wet), &mut sim, &cfg).unwrap();
            assert_eq!(aim.can, Ok(()));
            at.push((aim.tile, aim.hand.turn));
            shop.turn(&cfg);
        }
        shop.put(over(&sim, wet), &mut sim, &cfg);
        let n = shop.picked().expect("the next thing to do is pay");
        assert_eq!(sim.overseer.sprigs(), had, "its site is free");
        let p = sim.overseer.placed[0].clone();
        assert!(at.contains(&(p.tile, p.turn)));
        let say = talk(&p, false, &sim, &cfg);
        assert_eq!(say.title, ("Log bridge".into(), "0 of 900".into()));
        assert!(!sim.world.bridge_at(p.tile as usize), "not yet");
        shop.press(Press::Pay(250), &mut sim, &cfg);
        assert!(!shop.finished());
        shop.press(Press::Pay(650), &mut sim, &cfg);
        assert!(shop.finished() && sim.world.bridge_at(p.tile as usize));
        assert_eq!(sim.overseer.sprigs(), had - 900);
        let p = sim.overseer.placed[0].clone();
        assert_eq!(talk(&p, true, &sim, &cfg).next, None, "no order to them");
        // There can be more than one, and another kind at any time.
        assert!(sim.for_sale(log, &cfg) && sim.for_sale(id(&cfg, "stone_bridge"), &cfg));
        // Somebody on it: it stays, and says why.
        let home = sim.villagers[0].tile;
        sim.villagers[0].tile = p.tile;
        shop.pick(n);
        let says = shop.press(Press::TakeAway, &mut sim, &cfg);
        assert_eq!(says.as_deref(), Some(Refusal::Somebody.message()));
        assert_eq!((shop.picked(), sim.overseer.placed.len()), (Some(n), 1));
        sim.villagers[0].tile = home;
        let says = shop.press(Press::TakeAway, &mut sim, &cfg);
        assert_eq!(says.as_deref(), Some("+900 Sprigs"));
        assert_eq!(sim.overseer.sprigs(), had);
    }

    /// A ledge near the fire that `item` can go up.
    fn ledge(sim: &mut SimState, cfg: &SimConfig, item: u16) -> u32 {
        let (w, fire) = (sim.world.width(), sim.camp.tile);
        let far = |t: u32| (t % w).abs_diff(fire % w) + (t / w).abs_diff(fire / w);
        let mut near: Vec<u32> = (0..sim.world.len() as u32)
            .filter(|&t| far(t) < 60)
            .collect();
        near.sort_by_key(|&t| far(t));
        let fits = |t: &u32| {
            let spot = sim.stairs_spot(item, *t, 0, cfg);
            spot.is_some_and(|(at, turn)| sim.can_place(item, at, turn, None, cfg).is_ok())
        };
        near.into_iter().find(fits).unwrap()
    }

    #[test]
    fn stairs_find_the_ledge_and_are_paid_for_bit_by_bit() {
        let (cfg, mut sim) = town();
        let (log, had) = (id(&cfg, "log_steps"), sim.overseer.sprigs());
        let at = ledge(&mut sim, &cfg, log);
        let mut shop = Shop::default();
        shop.press(Press::Card(log), &mut sim, &cfg);
        assert!(!shop.drawing(), "one at a time");
        // Away from any ledge it says why not.
        let mut lawn = (0..sim.world.len() as u32).filter(|&t| sim.world.is_known(t as usize));
        let away = |t: &u32| (0..4).all(|k| sim.stairs_spot(log, *t, k, &cfg).is_none());
        let flat = lawn.find(away).unwrap();
        let aim = shop.aim(over(&sim, flat), &mut sim, &cfg).unwrap();
        assert_eq!(aim.tile, flat);
        assert!(aim.can.is_err());
        let aim = shop.aim(over(&sim, at), &mut sim, &cfg).unwrap();
        assert_eq!(aim.can, Ok(()));
        shop.put(over(&sim, at), &mut sim, &cfg);
        let n = shop.picked().expect("the next thing to do is pay");
        assert_eq!(sim.overseer.sprigs(), had, "its site is free");
        let p = sim.overseer.placed[0].clone();
        assert_eq!((p.tile, p.turn), (aim.tile, aim.hand.turn));
        let say = talk(&p, false, &sim, &cfg);
        assert_eq!(say.title, ("Log steps".into(), "0 of 800".into()));
        shop.press(Press::Pay(250), &mut sim, &cfg);
        assert!(!shop.finished());
        shop.press(Press::Pay(550), &mut sim, &cfg);
        assert!(shop.finished());
        assert_eq!(sim.overseer.sprigs(), had - 800);
        let p = sim.overseer.placed[0].clone();
        assert_eq!(talk(&p, true, &sim, &cfg).next, None, "no order to them");
        // There can be more than one, and another kind at any time.
        assert!(sim.for_sale(log, &cfg) && sim.for_sale(id(&cfg, "stone_stairs"), &cfg));
        shop.pick(n);
        let says = shop.press(Press::TakeAway, &mut sim, &cfg);
        assert_eq!(says.as_deref(), Some("+800 Sprigs"));
        assert_eq!(sim.overseer.sprigs(), had);
    }

    #[test]
    fn the_towns_cards_go_one_after_another() {
        let (cfg, mut sim) = town();
        sim.overseer.grant(20_000, &cfg.economy);
        let mut shop = Shop::default();
        let keys = ["fountain", "pavilion", "windmill", "clock_tower"];
        for (i, key) in keys.into_iter().enumerate() {
            // One that comes later cannot be taken yet.
            if let Some(later) = keys.get(i + 1) {
                let no = shop.press(Press::Card(id(&cfg, later)), &mut sim, &cfg);
                assert_eq!(no, None);
                assert_eq!(shop.hand(), None);
            }
            let n = start(&mut shop, &mut sim, &cfg, key);
            shop.press(Press::Pay(50), &mut sim, &cfg);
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
            let no = shop.press(Press::Card(id(&cfg, key)), &mut sim, &cfg);
            assert_eq!((no, shop.hand()), (None, None), "done");
        }
        let last = sim.overseer.placed.last().unwrap();
        let say = talk(last, true, &sim, &cfg);
        assert_eq!(say.next, None, "that was the last one");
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
            let l = layout((screen, s));
            for fresh in [false, true] {
                for top in [
                    Vec2::ZERO,
                    screen,
                    screen * 0.5,
                    vec2(screen.x + 900.0, 0.0),
                ] {
                    let say = talk(&sim.overseer.placed[0], fresh, &sim, &cfg);
                    let b = Bubble::new(say, (top, top), &l);
                    let r = b.f.rect();
                    assert!(r.x >= 0.0 && r.right() <= screen.x, "{screen} {s}");
                    assert!(r.y >= l.top && r.bottom() <= screen.y, "{screen} {s}");
                    assert!(!b.buttons.is_empty());
                    for (i, x) in b.buttons.iter().enumerate() {
                        let q = b.f.sub(x.area);
                        assert!(q.x > r.x && q.right() < r.right() && q.bottom() < r.bottom());
                        assert!(b.buttons[..i].iter().all(|o| !b.f.sub(o.area).overlaps(&q)));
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
            let l = layout((screen, s));
            let x = screen.x * 0.5;
            let talk = || thing_talk("Windmill");
            // Room above: it sits there.
            let (top, foot) = (vec2(x, screen.y * 0.6), vec2(x, screen.y * 0.7));
            let r = Bubble::new(talk(), (top, foot), &l).f.rect();
            assert!(r.bottom() <= top.y, "{screen} {s}");
            // None: under it.
            let (top, foot) = (vec2(x, l.top + 10.0), vec2(x, l.top + 60.0));
            let r = Bubble::new(talk(), (top, foot), &l).f.rect();
            assert!(r.y >= foot.y && r.bottom() <= screen.y, "{screen} {s}");
            // It fills the screen: anywhere in sight.
            let (top, foot) = (vec2(x, -50.0), vec2(x, screen.y + 50.0));
            let r = Bubble::new(talk(), (top, foot), &l).f.rect();
            assert!(r.y >= l.top && r.bottom() <= screen.y, "{screen} {s}");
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

    /// Clicking Pay 50 again and again never hits anything else.
    #[test]
    fn the_pay_buttons_stay_under_the_mouse() {
        let (cfg, mut sim) = town();
        sim.overseer.grant(20_000, &cfg.economy);
        let mut shop = Shop::default();
        for key in ["fountain", "pavilion", "windmill", "clock_tower"] {
            let n = start(&mut shop, &mut sim, &cfg, key);
            for (screen, s) in WINDOWS {
                let l = layout((screen, s));
                let at = screen * 0.5;
                let bubble = |sim: &SimState| {
                    let p = sim.overseer.placed.last().unwrap();
                    Bubble::new(talk(p, false, sim, &cfg), (at, at), &l)
                };
                let mut sim = sim.clone();
                let b = bubble(&sim);
                let mouse = b.f.sub(b.buttons[0].area).center();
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
