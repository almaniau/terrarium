//! Choosing what the trader takes: a click on the cart puts its crates up
//! over it, each with how many it holds and what that pays, and a click on
//! one has the town fill it. What the mouse is on has a name, and the town
//! shows the rest. What a click does is decided here, without a window.

use macroquad::prelude::*;
use terrarium_core::trade::{Order, Visit};
use terrarium_core::villager::{Good, STEP};
use terrarium_core::{SimConfig, SimState};

use crate::art::canvas::Canvas;
use crate::art::cart as art;
use crate::art::ui_kit::{self as kit, Icon};
use crate::hud::{AT, Painted, Part, sheet};
use crate::shelf::{NAME_H, TAG_H, hang, plate, plate_w, tag_w};
use crate::ui::{Area, Frame};

/// Room for a crate, and from one to the next.
const CRATE: (i32, i32) = (40, 48);
const NEXT: i32 = 50;
/// Room for a name over them, for the price below, and at the sides.
const PAD: (i32, i32) = (30, NAME_H + 8);
/// How far the cart has rolled while what it paid still shows, in tiles.
const SHOWN: u32 = 8;

pub fn good_name(good: Good) -> &'static str {
    match good {
        Good::Food => "Food",
        Good::Wood => "Wood",
        Good::Stone => "Stone",
    }
}

/// Whether the crates are out.
#[derive(Debug, Default)]
pub struct Offer {
    open: bool,
}

impl Offer {
    pub fn open(&self) -> bool {
        self.open
    }

    /// A click on the cart.
    pub fn click(&mut self, sim: &SimState) {
        self.open = !self.open && can_pick(sim);
    }

    /// A click on crate `i`.
    pub fn press(&mut self, i: usize, sim: &mut SimState) {
        let picked = sim.trade.visit().and_then(|v| v.picked());
        // The one picked already is only set down again.
        if picked == Some(i) || sim.pick_crate(i) {
            self.open = false;
        }
    }

    pub fn put_away(&mut self) {
        self.open = false;
    }

    /// Esc or a right click. False if there was nothing to put back.
    pub fn back(&mut self) -> bool {
        std::mem::take(&mut self.open)
    }

    /// Put them back once there is nothing left to choose.
    pub fn tidy(&mut self, sim: &SimState) {
        self.open &= can_pick(sim);
    }
}

fn can_pick(sim: &SimState) -> bool {
    let visit = sim.trade.visit();
    visit.is_some_and(|v| v.parked(sim.tick) && v.loaded() == 0)
}

/// What a crate would be filled from, as it was found out last.
#[derive(Debug, Default)]
pub struct Sources(Option<(Order, u64, Vec<u32>)>);

/// How long that holds, in ticks.
const FRESH_TICKS: u64 = 50;

impl Sources {
    pub fn of(&mut self, o: Order, sim: &SimState, cfg: &SimConfig) -> Vec<u32> {
        let fresh = |k: &&(Order, u64, Vec<u32>)| k.0 == o && sim.tick.abs_diff(k.1) < FRESH_TICKS;
        if self.0.as_ref().filter(fresh).is_none() {
            self.0 = Some((o, sim.tick, sim.comes_from(o, cfg)));
        }
        self.0.as_ref().map_or(Vec::new(), |k| k.2.clone())
    }
}

/// How far along the picked crate is.
pub fn progress(v: &Visit) -> Option<String> {
    let o = v.order()?;
    Some(format!("{}/{}", v.loaded(), o.count))
}

/// What the cart has just paid, while it sets off.
pub fn paying(sim: &SimState) -> Option<u32> {
    let v = sim.trade.visit()?;
    let far = v.roll(sim.tick).off.unsigned_abs();
    v.paid().filter(|&n| n > 0 && far < SHOWN * STEP)
}

/// The crates over the cart, where they are on the screen.
#[derive(Clone, Debug)]
pub struct Stand {
    f: Frame,
    pub crates: Vec<Area>,
}

impl Stand {
    /// Over a cart whose top is at `top` of the screen. Without `open`, only
    /// room for what it says about itself.
    pub fn new(v: &Visit, open: bool, top: Vec2, screen: Vec2, s: f32) -> Stand {
        let n = if open { v.crates.len() as i32 } else { 0 };
        let wide = ((n - 1) * NEXT + CRATE.0).max(CRATE.0);
        let (w, h) = (wide + 2 * PAD.0, PAD.1 + CRATE.1 + TAG_H);
        let crates = (0..n).map(|i| (PAD.0 + i * NEXT, PAD.1, CRATE.0, CRATE.1));
        let size = vec2(w as f32, h as f32) * s;
        let at = top - vec2(size.x * 0.5, size.y + 2.0 * s);
        let at = at.min(screen - size).max(Vec2::ZERO).floor();
        Stand {
            f: Frame { at, w, h, s },
            crates: crates.collect(),
        }
    }

    /// Where crate `i` is on the screen.
    pub fn spot(&self, i: usize) -> Rect {
        self.f.sub(self.crates[i])
    }

    /// The crate the mouse is on.
    pub fn pointed(&self, p: Vec2) -> Option<usize> {
        (0..self.crates.len()).find(|&i| self.spot(i).contains(p))
    }

    /// Whether a click there is for the crates, and not for the map.
    pub fn contains(&self, p: Vec2) -> bool {
        self.pointed(p).is_some()
    }

    fn show(&self, v: &Visit, mouse: Option<Vec2>, night: bool) -> Show {
        let on = mouse.and_then(|p| self.pointed(p));
        let crates = self.crates.iter().zip(&v.crates).enumerate();
        Show {
            size: (self.f.w, self.f.h),
            crates: crates.map(|(i, (a, o))| (*o, *a, on == Some(i))).collect(),
            name: on.map(|i| good_name(v.crates[i].good)),
            note: None,
            night,
        }
    }

    /// What the cart says with the mouse on it: whose it is, or what it is
    /// being filled with and how far along that is.
    fn about(&self, v: &Visit, night: bool) -> Show {
        let note = v.order().zip(progress(v)).map(|(o, n)| (n, o.pays));
        Show {
            size: (self.f.w, self.f.h),
            crates: Vec::new(),
            name: Some(v.order().map_or("Trader", |o| good_name(o.good))),
            note,
            night,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Show {
    size: (i32, i32),
    /// Each, where it is, and whether the mouse is on it.
    crates: Vec<(Order, Area, bool)>,
    name: Option<&'static str>,
    /// How far along the picked one is, and what it pays.
    note: Option<(String, u32)>,
    night: bool,
}

impl Part for Show {
    fn paint(&self) -> Canvas {
        let k = kit::skin(self.night);
        let mut c = sheet(self.size.0, self.size.1);
        let floor = AT + PAD.1 + CRATE.1;
        for (o, a, on) in &self.crates {
            let mid = AT + a.0 + a.2 / 2;
            let up = if *on { 4 } else { 0 };
            let full = art::crate_of(o.good, art::FULL).scaled(2);
            c.draw(&full, mid - full.w / 2, floor - full.h - up);
            // How many, on a board across its front.
            let says = o.count.to_string();
            board(&mut c, &says, mid, floor - 18 - up, 14, &k);
            hang(&mut c, mid, floor - up, o.pays, false, &k);
        }
        let on = self.crates.iter().find(|c| c.2);
        let mid = on.map_or(AT + self.size.0 / 2, |c| AT + c.1.0 + c.1.2 / 2);
        if let Some(name) = self.name {
            // Never off the sheet's sides.
            let half = plate_w(name) / 2;
            let mid = mid.clamp(AT + half, AT + self.size.0 - half);
            let y = if self.crates.is_empty() {
                floor + if self.note.is_some() { -NAME_H - 19 } else { 2 }
            } else {
                AT
            };
            plate(&mut c, mid, y, name, &k);
        }
        if let Some((says, pays)) = &self.note {
            board(&mut c, says, mid, floor - 18, 17, &k);
            hang(&mut c, mid, floor - 1, *pays, false, &k);
        }
        c
    }
}

/// Numbers on a slip of paper, its top middle at (x, y).
fn board(c: &mut Canvas, says: &str, x: i32, y: i32, h: i32, k: &kit::Skin) {
    let w = kit::width(says) + 8;
    kit::slab(c, x - w / 2, y, w, h, k.paper);
    kit::text(
        c,
        x - kit::width(says) / 2,
        y + (h - 9) / 2 + 1,
        says,
        k.ink,
    );
}

/// What it paid, over it as it sets off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paid {
    n: u32,
    night: bool,
}

impl Paid {
    pub fn new(n: u32, night: bool) -> Paid {
        Paid { n, night }
    }

    fn w(self) -> i32 {
        tag_w(self.n) + 6
    }

    /// Over something whose top is at `top` of the screen.
    pub fn frame(self, top: Vec2, s: f32) -> Frame {
        let at = top - vec2(self.w() as f32 * 0.5, 20.0) * s;
        Frame {
            at: at.round(),
            w: self.w(),
            h: 17,
            s,
        }
    }
}

impl Part for Paid {
    fn paint(&self) -> Canvas {
        let k = kit::skin(self.night);
        let mut c = sheet(self.w(), 17);
        kit::slab(&mut c, AT, AT, self.w(), 17, k.paper);
        kit::icon(&mut c, Icon::Sprig, AT + 3, AT + 2);
        kit::text(&mut c, AT + 18, AT + 5, &format!("+{}", self.n), k.ink);
        c
    }
}

/// What is over the cart as it was last painted.
#[derive(Default)]
pub struct Rack {
    stand: Painted<Show>,
    paid: Painted<Paid>,
}

impl Rack {
    pub fn draw(&mut self, all: &Stand, v: &Visit, mouse: Option<Vec2>, on: bool, night: bool) {
        let show = if !all.crates.is_empty() {
            all.show(v, mouse, night)
        } else if on {
            all.about(v, night)
        } else {
            return;
        };
        self.stand.draw(show, all.f, Vec2::ZERO, 1.0);
    }

    /// `n` Sprigs over the cart, whose top is at `top` of the screen.
    pub fn draw_paid(&mut self, n: u32, top: Vec2, s: f32, night: bool) {
        let paid = Paid::new(n, night);
        self.paid.draw(paid, paid.frame(top, s), Vec2::ZERO, 1.0);
    }
}

/// The crates and where they go, for a picture: with the mouse on one of
/// them, or on the cart.
pub fn picture(all: &Stand, v: &Visit, mouse: Option<Vec2>) -> (Canvas, Frame) {
    let show = if all.crates.is_empty() {
        all.about(v, false)
    } else {
        all.show(v, mouse, false)
    };
    (show.paint(), all.f)
}

/// What it paid and where that goes, for a picture.
pub fn paid_picture(n: u32) -> Canvas {
    Paid { n, night: false }.paint()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{WINDOWS, inside};

    fn parked() -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        while !sim.trade.visit().is_some_and(|v| v.parked(sim.tick)) {
            sim.step(&cfg);
        }
        (cfg, sim)
    }

    #[test]
    fn a_click_on_the_cart_shows_its_crates_and_another_puts_them_back() {
        let (cfg, mut sim) = parked();
        let mut offer = Offer::default();
        offer.click(&sim);
        assert!(offer.open());
        offer.click(&sim);
        assert!(!offer.open());
        offer.click(&sim);
        assert!(offer.back() && !offer.open() && !offer.back());
        // The cart leaves with them.
        offer.click(&sim);
        while sim.trade.visit().is_some_and(|v| v.parked(sim.tick)) {
            sim.step(&cfg);
        }
        offer.tidy(&sim);
        assert!(!offer.open());
        offer.click(&sim);
        assert!(!offer.open(), "it is on its way");
    }

    #[test]
    fn a_click_on_a_crate_picks_it_and_once_something_is_in_it_that_is_that() {
        let (cfg, mut sim) = parked();
        let mut offer = Offer::default();
        offer.click(&sim);
        offer.press(0, &mut sim);
        assert_eq!(sim.trade.visit().unwrap().picked(), Some(0));
        assert!(!offer.open(), "it is down on the cart");
        offer.click(&sim);
        assert!(offer.open(), "still time to change your mind");
        offer.press(1, &mut sim);
        assert_eq!(sim.trade.visit().unwrap().picked(), Some(1));
        while sim.trade.visit().unwrap().loaded() == 0 {
            sim.step(&cfg);
        }
        offer.click(&sim);
        assert!(!offer.open());
    }

    #[test]
    fn every_crate_can_be_reached_in_every_window() {
        let (_, sim) = parked();
        let v = sim.trade.visit().unwrap();
        for (screen, s) in WINDOWS {
            let whole = Rect::new(0.0, 0.0, screen.x, screen.y);
            for at in [vec2(0.0, 0.0), screen * 0.5, screen, vec2(screen.x, 0.0)] {
                let all = Stand::new(v, true, at, screen, s);
                assert_eq!(all.crates.len(), v.crates.len());
                for i in 0..v.crates.len() {
                    let r = all.spot(i);
                    assert!(inside(&r, &whole), "{screen} {at} crate {i}");
                    assert!((0..i).all(|j| !all.spot(j).overlaps(&r)));
                    assert_eq!(all.pointed(r.center()), Some(i));
                    assert!(all.contains(r.center()));
                }
            }
        }
    }

    #[test]
    fn what_the_mouse_is_on_has_a_name_and_the_rest_only_numbers() {
        let (_, sim) = parked();
        let v = sim.trade.visit().unwrap();
        let screen = vec2(1280.0, 720.0);
        let all = Stand::new(v, true, screen * 0.5, screen, 2.0);
        let show = all.show(v, Some(all.spot(1).center()), false);
        assert_eq!(show.name, Some(good_name(v.crates[1].good)));
        assert_eq!(all.show(v, None, false).name, None);
        for o in &v.crates {
            assert!(!good_name(o.good).contains(' '));
        }
    }

    #[test]
    fn the_cart_says_how_far_along_the_crate_is() {
        let (cfg, mut sim) = parked();
        assert_eq!(progress(sim.trade.visit().unwrap()), None);
        sim.pick_crate(0);
        let count = sim.trade.visit().unwrap().crates[0].count;
        let says = |sim: &SimState| progress(sim.trade.visit().unwrap()).unwrap();
        assert_eq!(says(&sim), format!("0/{count}"));
        while sim.trade.visit().unwrap().loaded() < 4 {
            sim.step(&cfg);
        }
        let n = sim.trade.visit().unwrap().loaded();
        assert_eq!(says(&sim), format!("{n}/{count}"));
    }

    #[test]
    fn what_it_paid_shows_only_as_it_sets_off() {
        let (cfg, mut sim) = parked();
        sim.pick_crate(0);
        assert_eq!(paying(&sim), None);
        let mut shown = 0;
        while sim.trade.visit().is_some() {
            sim.step(&cfg);
            if let Some(n) = paying(&sim) {
                assert_eq!(Some(n), sim.trade.visit().unwrap().paid());
                assert!(n > 0);
                shown += 1;
            }
        }
        assert!((10..=40).contains(&shown), "for {shown} ticks");
    }
}
