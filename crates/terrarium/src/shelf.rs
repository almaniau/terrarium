//! The shelf at the bottom of the screen: what the town can get for Sprigs,
//! standing there to be picked up. Nothing on it explains itself in words:
//! a name shows over what the mouse is on, and the town shows the rest.
//! What a click does is decided here, so it is tested without a window.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use macroquad::prelude::*;
use terrarium_core::camp::{self, BuildingKind};
use terrarium_core::gather::{Kind, Part as SetOut};
use terrarium_core::land::Job;
use terrarium_core::passage::Object;
use terrarium_core::people::Gift;
use terrarium_core::place::Refusal;
use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState, Terrain};

use crate::art::assets;
use crate::art::canvas::Canvas;
use crate::art::gather;
use crate::art::kit::O;
use crate::art::land;
use crate::art::ui_kit::{self as kit, Icon, Skin};
use crate::camera::Camera;
use crate::camera::tile_at;
use crate::friend::{gift_icon, gift_name};
use crate::hud::{AT, Painted, Part, sheet};
use crate::render::decor::ground_tint;
use crate::render::digging::Spade;
use crate::render::structures::{self, StructureSprites};
use crate::shop::corner;
use crate::story::gathering_name;
use crate::tend::home_look;
use crate::ui::{Frame, Layout, Mouse, PLANK, SHELF_H, slot_area};

/// How long what is known about a spot holds, in ticks.
const FRESH_TICKS: u64 = 20;
/// How high a house hangs over the ground it would go on, in tiles.
const LIFT: f32 = 0.45;
pub const NAME_H: i32 = 17;
const WATER: Color = Color::new(0.45, 0.80, 0.98, 0.40);

/// Something standing on the shelf.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spot {
    Build,
    Invite,
    Gather,
    Kind(BuildingKind),
    /// An event the town pays for.
    Hold(Kind),
    /// A present for who was clicked.
    Give(Gift),
    Land,
    /// Something the town may do to the land.
    Shape(Job),
}

const FRONT: [Spot; 4] = [Spot::Build, Spot::Land, Spot::Invite, Spot::Gather];
#[cfg(test)]
const BUILDINGS: [BuildingKind; 4] = structures::KINDS;
const STOCK: [Spot; 4] = [
    Spot::Kind(BuildingKind::Hut),
    Spot::Kind(BuildingKind::Farm),
    Spot::Kind(BuildingKind::Well),
    Spot::Kind(BuildingKind::Storehouse),
];

const EVENTS: [Spot; 3] = [
    Spot::Hold(Kind::Feast),
    Spot::Hold(Kind::PuppetShow),
    Spot::Hold(Kind::Fireworks),
];

const LAND: [Spot; 6] = [
    Spot::Shape(Job::Fell),
    Spot::Shape(Job::Clear),
    Spot::Shape(Job::Plant),
    Spot::Shape(Job::Dig),
    Spot::Shape(Job::Fill),
    Spot::Shape(Job::Level),
];

const GIVES: [Spot; 6] = [
    Spot::Give(Gift::Flowers),
    Spot::Give(Gift::Cake),
    Spot::Give(Gift::Book),
    Spot::Give(Gift::Kite),
    Spot::Give(Gift::Tools),
    Spot::Give(Gift::Scarf),
];

/// What `s` is called now: what has to wait for the morning says so, and
/// what is paid for says when it is.
fn called(s: Spot, shelf: &Shelf, sim: &SimState, cfg: &SimConfig) -> &'static str {
    if let Spot::Hold(kind) = s {
        return match (sim.gather.booked() == Some(kind), sim.tonight(kind, cfg)) {
            (true, true) => "Tonight",
            (true, false) => "Tomorrow",
            _ if shelf.no_room(kind) => "No room",
            _ => spot_name(s),
        };
    }
    let waits = match s {
        Spot::Give(_) => shelf
            .whom
            .is_some_and(|id| sim.can_give(id, cfg) == Err(Refusal::Today)),
        Spot::Invite => sim.postcards(cfg).is_empty(),
        _ => false,
    };
    if waits { "Tomorrow" } else { spot_name(s) }
}

fn spot_name(s: Spot) -> &'static str {
    match s {
        Spot::Build => "Build",
        Spot::Invite => "Invite",
        Spot::Kind(BuildingKind::Hut) => "Home",
        Spot::Kind(BuildingKind::Farm) => "Farm",
        Spot::Kind(BuildingKind::Well) => "Well",
        Spot::Kind(BuildingKind::Storehouse) => "Storehouse",
        Spot::Give(g) => gift_name(g),
        Spot::Gather => "Gather",
        Spot::Hold(kind) => gathering_name(kind),
        Spot::Land => "Land",
        Spot::Shape(Job::Fell) => "Fell",
        Spot::Shape(Job::Clear) => "Clear",
        Spot::Shape(Job::Plant) => "Plant",
        Spot::Shape(Job::Dig) => "Dig",
        Spot::Shape(Job::Fill) => "Fill in",
        Spot::Shape(Job::Level) => "Level",
    }
}

fn price(s: Spot, cfg: &SimConfig) -> Option<u32> {
    match s {
        // The land is people's time.
        Spot::Build | Spot::Gather | Spot::Land | Spot::Shape(_) => None,
        Spot::Hold(kind) => Some(cfg.gatherings.def(kind).price),
        Spot::Invite => Some(cfg.people.invite),
        Spot::Kind(k) => Some(k.cost(&cfg.buildings).price),
        Spot::Give(g) => Some(cfg.people.present(g).price),
    }
}

/// There are Sprigs for it.
fn paid(s: Spot, sim: &SimState, cfg: &SimConfig) -> bool {
    price(s, cfg).is_none_or(|n| n <= sim.overseer.sprigs())
}

/// Whether a click on it does something now. Looking at postcards is free.
fn ready(s: Spot, whom: Option<u32>, sim: &SimState, cfg: &SimConfig) -> bool {
    match s {
        Spot::Invite => !sim.postcards(cfg).is_empty(),
        Spot::Give(_) => paid(s, sim, cfg) && whom.is_some_and(|id| sim.can_give(id, cfg).is_ok()),
        Spot::Hold(kind) => {
            let def = |k| cfg.gatherings.def(k);
            let on = sim.gather.now().is_some_and(|g| def(g.kind).price > 0);
            match sim.gather.booked() {
                Some(b) => b == kind,
                None => !on && paid(s, sim, cfg),
            }
        }
        _ => paid(s, sim, cfg),
    }
}

/// Where an event would be, and what it would set out.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub kind: Kind,
    pub tile: u32,
    pub parts: Vec<SetOut>,
}

/// What is in hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    New(BuildingKind),
    /// A building of the town, lifted off its ground.
    Moving(u32),
}

/// The building in hand over the map: where it would go, and whether it can.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aim {
    pub held: Held,
    pub kind: BuildingKind,
    pub tile: u32,
    pub can: Result<(), Refusal>,
}

/// What a click would ask for on the land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub job: Job,
    pub tile: u32,
    /// The height it would be brought to: with Level, and with Dig on raised
    /// ground, which goes down a step.
    pub to: Option<u8>,
    pub can: Result<(), Refusal>,
    /// It is asked for already, and a click takes that back.
    pub marked: bool,
}

/// One drag over the land.
#[derive(Clone, Debug)]
struct Stroke {
    last: u32,
    /// It takes marks away.
    takes: bool,
    /// The height all of it is to be brought to: the one it started on, or
    /// for Dig on raised ground a step below that. None for a pond.
    height: Option<u8>,
    put: Vec<u32>,
}

#[derive(Debug, Default)]
pub struct Shelf {
    /// The buildings are out.
    stock: bool,
    held: Option<Held>,
    /// The day's postcards are out.
    cards: bool,
    /// The events are out.
    events: bool,
    /// Where one of them would be, as of when.
    plan: Option<(Kind, u64, Option<Plan>)>,
    /// What can be done to the land is out.
    land: bool,
    job: Option<Job>,
    stroke: Option<Stroke>,
    /// What a click would do under the mouse, and since when.
    shape: Option<(Shape, u64)>,
    /// Who was clicked: the presents are out for them.
    whom: Option<u32>,
    /// What is known about the spot under the mouse, and since when.
    known: Option<(Aim, u64)>,
}

impl Shelf {
    pub fn spots(&self) -> &'static [Spot] {
        match (self.stock, self.whom) {
            (true, _) => &STOCK,
            _ if self.land => &LAND,
            (false, Some(_)) => &GIVES,
            (false, None) if self.events => &EVENTS,
            (false, None) => &FRONT,
        }
    }

    /// Who was clicked, if anybody.
    pub fn meet(&mut self, whom: Option<u32>) {
        self.whom = whom;
        self.events &= whom.is_none();
        if whom.is_some() {
            (self.land, self.job) = (false, None);
        }
    }

    /// There is nowhere to hold it, as far as is known.
    fn no_room(&self, kind: Kind) -> bool {
        matches!(&self.plan, Some((k, _, None)) if *k == kind)
    }

    /// The event to show in the town with the mouse on spot `on`: the one
    /// paid for, or else the one pointed at.
    pub fn planned(&mut self, on: Option<usize>, sim: &SimState, cfg: &SimConfig) -> Option<Plan> {
        if self.spots() != EVENTS {
            self.plan = None;
            return None;
        }
        let pointed = match on.map(|i| EVENTS[i]) {
            Some(Spot::Hold(kind)) => Some(kind),
            _ => None,
        };
        let kind = sim.gather.booked().or(pointed)?;
        let fresh = |p: &&(Kind, u64, Option<Plan>)| {
            p.0 == kind && sim.tick.abs_diff(p.1) < 10 * FRESH_TICKS
        };
        if self.plan.as_ref().filter(fresh).is_none() {
            let plan = sim.planned(kind, cfg);
            let plan = plan.map(|(tile, parts)| Plan { kind, tile, parts });
            self.plan = Some((kind, sim.tick, plan));
        }
        self.plan.as_ref()?.2.clone()
    }

    pub fn cards(&self) -> bool {
        self.cards
    }

    pub fn held(&self) -> Option<Held> {
        self.held
    }

    /// The buildings are out, and those of the town can be picked up.
    pub fn building(&self) -> bool {
        self.stock
    }

    /// The mouse draws on the land.
    pub fn shaping(&self) -> bool {
        self.job.is_some()
    }

    /// What the ground is to be looked at for, with a spade in hand.
    pub fn spade(&self) -> Option<Spade> {
        match self.job? {
            Job::Dig => Some(
                self.height()
                    .map_or(Spade::Dig, |to| Spade::Level(Some(to))),
            ),
            Job::Level => Some(Spade::Level(self.height())),
            _ => None,
        }
    }

    /// The height a drag is bringing ground to.
    fn height(&self) -> Option<u8> {
        let stroke = self.stroke.as_ref().filter(|s| !s.takes)?;
        stroke.height
    }

    /// A click on the map is for what is out on the shelf.
    pub fn busy(&self) -> bool {
        self.building() || self.shaping()
    }

    /// The building that hangs in the air and not where it stood.
    pub fn lifted(&self) -> Option<u32> {
        match self.held {
            Some(Held::Moving(id)) => Some(id),
            _ => None,
        }
    }

    pub fn put_away(&mut self) {
        *self = Shelf::default();
    }

    /// Esc or a right click. False if there was nothing to put back.
    pub fn back(&mut self) -> bool {
        (self.known, self.stroke) = (None, None);
        std::mem::take(&mut self.cards)
            || self.job.take().is_some()
            || self.held.take().is_some()
            || std::mem::take(&mut self.stock)
            || std::mem::take(&mut self.events)
            || std::mem::take(&mut self.land)
    }

    /// A click on something that stands on the shelf. Says whether whoever
    /// was given a present likes it.
    pub fn press(&mut self, spot: Spot, sim: &mut SimState, cfg: &SimConfig) -> Option<bool> {
        if !ready(spot, self.whom, sim, cfg) {
            return None;
        }
        self.known = None;
        match spot {
            Spot::Build => self.stock = true,
            Spot::Invite => self.cards = true,
            Spot::Gather => self.events = true,
            Spot::Land => self.land = true,
            Spot::Shape(job) => {
                (self.stroke, self.shape) = (None, None);
                self.job = (self.job != Some(job)).then_some(job);
            }
            // A second click calls it off.
            Spot::Hold(kind) => {
                if sim.gather.booked() == Some(kind) {
                    sim.call_off(cfg);
                } else if sim.book(kind, cfg).is_err() {
                    self.plan = None;
                }
            }
            Spot::Give(g) => return sim.give(self.whom?, g, cfg).ok(),
            // A second click puts it back.
            Spot::Kind(k) => {
                let new = Some(Held::New(k));
                self.held = if self.held == new { None } else { new };
            }
        }
        None
    }

    /// Pick up a building that stands, if the Sprigs to move it are there.
    pub fn lift(&mut self, id: u32, sim: &SimState, cfg: &SimConfig) -> bool {
        let stands = sim.buildings.iter().any(|b| b.id == id && b.complete());
        let can = self.stock && stands && cfg.buildings.move_price <= sim.overseer.sprigs();
        if can {
            self.known = None;
            self.held = Some(Held::Moving(id));
        }
        can
    }

    fn under(&self, at: Vec2, sim: &SimState) -> Option<(Held, BuildingKind, u32)> {
        let held = self.held?;
        let kind = match held {
            Held::New(k) => k,
            Held::Moving(id) => sim.buildings.iter().find(|b| b.id == id)?.kind,
        };
        let (wide, tall) = camp::size(kind);
        let map = (sim.world.width(), sim.world.height());
        // A building's own tile is the south-west one.
        let tile = corner(at, (wide, tall), map)? + (tall - 1) * map.0;
        Some((held, kind, tile))
    }

    /// Where the building in hand would go with the mouse at `at` (in tiles).
    pub fn aim(&mut self, at: Vec2, sim: &mut SimState, cfg: &SimConfig) -> Option<Aim> {
        let (held, kind, tile) = self.under(at, sim)?;
        if let Some((aim, since)) = self.known
            && (aim.held, aim.tile) == (held, tile)
            && sim.tick.abs_diff(since) < FRESH_TICKS
        {
            return Some(aim);
        }
        let can = sim.can_build(kind, tile, self.lifted(), cfg);
        let aim = Aim {
            held,
            kind,
            tile,
            can,
        };
        self.known = Some((aim, sim.tick));
        Some(aim)
    }

    /// A click on the map with a building in hand: down it goes, or it stays
    /// in hand where it does not fit.
    pub fn put(&mut self, at: Vec2, sim: &mut SimState, cfg: &SimConfig) {
        let Some((held, kind, tile)) = self.under(at, sim) else {
            return;
        };
        self.known = None;
        let done = match held {
            Held::New(_) => sim.build(kind, tile, cfg).is_ok(),
            Held::Moving(id) => sim.move_building(id, tile, cfg).is_ok(),
        };
        if done {
            self.held = None;
        }
    }

    /// Ask for the job in hand with the mouse at `at` (in tiles): it was
    /// pressed just now (`begun`), and is it still down? A drag that starts
    /// on a mark takes marks away.
    pub fn shape(
        &mut self,
        at: Vec2,
        begun: bool,
        down: bool,
        sim: &mut SimState,
        cfg: &SimConfig,
    ) {
        let Some(job) = self.job else {
            self.stroke = None;
            return;
        };
        let w = sim.world.width();
        let Some(tile) = tile_at(at, w, sim.world.height()) else {
            if !down {
                self.stroke = None;
            }
            return;
        };
        if begun {
            let takes = sim.land.mark_at(meant(job, tile, sim)).is_some();
            let mut stroke = Stroke {
                last: tile,
                takes,
                height: match job {
                    Job::Level => Some(sim.world.level_at(tile as usize)),
                    Job::Dig => sim.digs_down(tile),
                    _ => None,
                },
                put: Vec::new(),
            };
            stroke.touch(job, tile, sim, cfg);
            (self.stroke, self.shape) = (Some(stroke), None);
        } else if let Some(stroke) = self.stroke.as_mut().filter(|s| s.last != tile) {
            for t in line(stroke.last, tile, w) {
                stroke.touch(job, t, sim, cfg);
            }
            stroke.last = tile;
            self.shape = None;
        }
        if !down && self.stroke.take().is_some() {
            self.shape = None;
        }
    }

    /// What a click would ask for with the mouse at `at` (in tiles).
    pub fn aim_shape(&mut self, at: Vec2, sim: &mut SimState, cfg: &SimConfig) -> Option<Shape> {
        let job = self.job?;
        let tile = tile_at(at, sim.world.width(), sim.world.height())?;
        let tile = meant(job, tile, sim);
        if let Some((s, since)) = self.shape
            && (s.job, s.tile) == (job, tile)
            && sim.tick.abs_diff(since) < FRESH_TICKS
        {
            return Some(s);
        }
        let is = sim.world.level_at(tile as usize);
        let drags = self.stroke.as_ref().is_some_and(|s| !s.takes);
        let to = match job {
            Job::Dig if !drags => sim.digs_down(tile),
            _ => self.height(),
        };
        let can = match (job, to) {
            (Job::Level, None) => sim.ground_for_leveling(tile, None, cfg),
            // It is as it should be.
            (Job::Level, Some(to)) if to == is => Ok(()),
            (Job::Dig, Some(to)) if to >= is => Ok(()),
            (Job::Level | Job::Dig, Some(to)) => sim.can_level(tile, to, cfg),
            _ => sim.can_mark(tile, job, cfg),
        };
        let shape = Shape {
            job,
            tile,
            to,
            can,
            marked: sim.land.mark_at(tile).is_some(),
        };
        self.shape = Some((shape, sim.tick));
        Some(shape)
    }

    /// Forget a lifted building that is gone.
    pub fn tidy(&mut self, sim: &SimState) {
        let gone = |id| !sim.buildings.iter().any(|b| b.id == id);
        if self.lifted().is_some_and(gone) {
            self.held = None;
        }
    }
}

impl Stroke {
    fn touch(&mut self, job: Job, tile: u32, sim: &mut SimState, cfg: &SimConfig) {
        let w = sim.world.width();
        let t = meant(job, tile, sim);
        if self.takes {
            sim.unmark(t);
            return;
        }
        // A row of trees leaves room to walk through; a click fills a gap.
        let close = |&p: &u32| camp::chebyshev(w, p, t) < 2;
        if job == Job::Plant && self.put.iter().any(close) {
            return;
        }
        let is = sim.world.level_at(t as usize);
        let done = match self.height {
            // Digging never raises anything.
            Some(to) if job == Job::Dig && to >= is => return,
            Some(to) => sim.mark_level(t, to, cfg),
            None => sim.mark(t, job, cfg),
        };
        if done.is_ok() {
            self.put.push(t);
        }
    }
}

/// The tile somebody means who points at `tile`: a tree or a rock reaches
/// over the one north of it.
fn meant(job: Job, tile: u32, sim: &SimState) -> u32 {
    let what = match job {
        Job::Fell => Object::Tree,
        Job::Clear => Object::Boulder,
        Job::Plant | Job::Dig | Job::Fill | Job::Level => return tile,
    };
    let there = |t: u32| {
        let i = t as usize;
        sim.land.mark_at(t).is_some() || i < sim.world.len() && sim.world.object_at(i) == Some(what)
    };
    let south = tile + sim.world.width();
    if there(tile) {
        return tile;
    }
    let heap = |t: u32| job == Job::Clear && sim.digs.earth_at(t) > 0;
    // A heap is wider than its tile as well.
    let near = [tile, south, tile.wrapping_sub(1), tile + 1];
    match near.into_iter().find(|&t| heap(t)) {
        _ if there(south) => south,
        Some(t) => t,
        None => tile,
    }
}

/// The tiles on the way from `a` to `b`, without `a`.
fn line(a: u32, b: u32, w: u32) -> impl Iterator<Item = u32> {
    let xy = |t: u32| (i64::from(t % w), i64::from(t / w));
    let ((x0, y0), (x1, y1)) = (xy(a), xy(b));
    let (dx, dy) = (x1 - x0, y1 - y0);
    let n = dx.abs().max(dy.abs()).max(1);
    let part = move |d: i64, k: i64| (2 * d * k + n).div_euclid(2 * n);
    (1..=n).map(move |k| ((y0 + part(dy, k)) * i64::from(w) + x0 + part(dx, k)) as u32)
}

/// The fields a well on `tile` would water, and no well does yet.
fn waters(tile: u32, sim: &SimState, cfg: &SimConfig) -> Vec<u32> {
    let w = sim.world.width();
    let near = |t: u32, farm: u32| camp::chebyshev(w, t, farm) <= cfg.buildings.crops.well_radius;
    let of = |k| {
        let all = sim.buildings.iter();
        all.filter(move |b| b.kind == k && b.complete())
    };
    let dry = |farm: u32| !of(BuildingKind::Well).any(|b| near(b.tile, farm));
    let farms = of(BuildingKind::Farm).map(|b| b.tile);
    let mut out: Vec<u32> = farms
        .filter(|&f| near(tile, f) && dry(f))
        .flat_map(|f| camp::around(&sim.world, BuildingKind::Farm, f))
        .filter(|&t| sim.world.terrain_at(t as usize) == Terrain::Farmland)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

// ---------------------------------------------------------------- pictures

/// A building or a tool as it stands on the shelf. Drawn once a season.
fn model(s: Spot, season: Season) -> Rc<Canvas> {
    type Kept = (Option<Season>, HashMap<Spot, Rc<Canvas>>);
    thread_local! {
        static KEPT: RefCell<Kept> = RefCell::default();
    }
    KEPT.with_borrow_mut(|(of, all)| {
        if *of != Some(season) {
            all.clear();
            *of = Some(season);
        }
        let new = || Rc::new(paint_model(s, season));
        all.entry(s).or_insert_with(new).clone()
    })
}

fn paint_model(s: Spot, season: Season) -> Canvas {
    let house = |k| trimmed(&assets::embedded().building(k, season, true).canvas);
    let big = |i: Icon| {
        let (w, h) = kit::icon_size(i);
        let mut c = Canvas::new(w, h);
        kit::icon(&mut c, i, 0, 0);
        c.scaled(2)
    };
    match s {
        Spot::Gather => trimmed(&gather::tall_fire(1)),
        Spot::Hold(Kind::PuppetShow) => gather::puppets().scaled(2),
        Spot::Hold(Kind::Fireworks) => gather::rockets(),
        Spot::Hold(_) => gather::feast_table(3),
        Spot::Kind(k) => house(k),
        Spot::Give(g) => big(gift_icon(g)),
        Spot::Land => trimmed(&land::all(season)),
        Spot::Shape(job) => trimmed(&land::model(job, season)),
        Spot::Build => {
            let (home, hammer) = (house(BuildingKind::Hut), big(Icon::Build));
            let mut c = Canvas::new(home.w + hammer.w - 4, home.h);
            c.draw(&home, 0, 0);
            c.draw(&hammer, home.w - 4, home.h - hammer.h);
            // Two pictures side by side can be wider than a spot.
            trimmed(&c)
        }
        Spot::Invite => {
            let card = big(Icon::Invite);
            let mut c = Canvas::new(card.w + 7, card.h + 10);
            c.draw(&card, 7, 0);
            c.draw(&card, 0, 10);
            c
        }
    }
}

/// `c` without the clear rows and columns around it.
fn trimmed(c: &Canvas) -> Canvas {
    let inked = |x: i32, y: i32| c.get(x, y).is_some_and(|p| p[3] > 127);
    let column = |x: &i32| (0..c.h).any(|y| inked(*x, y));
    let row = |y: &i32| (0..c.w).any(|x| inked(x, *y));
    let (Some(x0), Some(x1)) = ((0..c.w).find(column), (0..c.w).rfind(column)) else {
        return c.clone();
    };
    let (Some(y0), Some(y1)) = ((0..c.h).find(row), (0..c.h).rfind(row)) else {
        return c.clone();
    };
    c.crop(x0, y0, x1 - x0 + 1, y1 - y0 + 1)
}

/// A price on a string, hung with its top middle at (x, y).
pub fn hang(c: &mut Canvas, x: i32, y: i32, n: u32, short: bool, k: &Skin) {
    let s = n.to_string();
    let w = tag_w(n);
    c.rect(x, y, 1, 5, O);
    kit::slab(c, x - w / 2, y + 4, w, 17, k.paper);
    kit::icon(c, Icon::Sprig, x - w / 2 + 3, y + 6);
    let ink = if short { k.soft } else { k.ink };
    kit::text(c, x - w / 2 + 18, y + 9, &s, ink);
}

/// How tall a price is, with its string.
pub const TAG_H: i32 = 21;

pub fn tag_w(n: u32) -> i32 {
    kit::width(&n.to_string()) + 22
}

/// The shelf as it is now.
#[derive(Clone, Debug, PartialEq)]
struct Board {
    things: Vec<Thing>,
    season: Season,
    night: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Thing {
    spot: Spot,
    price: Option<u32>,
    ready: bool,
    /// Its price is out of reach.
    short: bool,
    pointed: bool,
    /// In hand, and so not on the shelf.
    away: bool,
}

impl Board {
    fn new(
        shelf: &Shelf,
        f: &Frame,
        (sim, cfg): (&SimState, &SimConfig),
        mouse: Mouse,
        night: bool,
    ) -> Board {
        let spots = shelf.spots();
        let things = spots.iter().enumerate().map(|(i, &spot)| {
            let pointed = f.sub(slot_area(i, spots.len())).contains(mouse.at);
            Thing {
                spot,
                // In front, a price shows once it is asked for.
                price: price(spot, cfg).filter(|_| spots != FRONT || pointed),
                ready: ready(spot, shelf.whom, sim, cfg),
                short: !paid(spot, sim, cfg),
                pointed,
                away: match spot {
                    Spot::Kind(k) => shelf.held == Some(Held::New(k)),
                    Spot::Hold(kind) => sim.gather.booked() == Some(kind),
                    Spot::Shape(job) => shelf.job == Some(job),
                    _ => false,
                },
            }
        });
        Board {
            things: things.collect(),
            season: sim.calendar(cfg).season,
            night,
        }
    }
}

impl Part for Board {
    fn paint(&self) -> Canvas {
        let k = kit::skin(self.night);
        let w = crate::ui::shelf_w(self.things.len());
        let mut c = sheet(w, SHELF_H);
        plank(&mut c, AT, AT + PLANK, w, &k);
        for (i, t) in self.things.iter().enumerate() {
            let (x, _, wide, _) = slot_area(i, self.things.len());
            let mid = AT + x + wide / 2;
            let a = model(t.spot, self.season);
            let half = a.w / 2 - 3;
            c.oval_a(
                mid,
                AT + PLANK + 3,
                half,
                2,
                O,
                if t.away { 0.3 } else { 0.25 },
            );
            if !t.away {
                let up = if t.pointed && t.ready { 3 } else { 0 };
                let (ax, ay) = (mid - a.w / 2, AT + PLANK + 4 - up - a.h);
                if t.ready {
                    c.draw(&a, ax, ay);
                } else {
                    c.draw_a(&a, ax, ay, 0.45);
                }
            }
            if let Some(n) = t.price {
                hang(&mut c, mid, AT + PLANK + 11, n, t.short, &k);
            }
        }
        c
    }
}

/// The board itself, on its two legs.
fn plank(c: &mut Canvas, x: i32, y: i32, w: i32, k: &Skin) {
    let [lit, mid, dark] = k.wood;
    c.rect_a(x + 3, y + 14, w - 2, 5, O, 0.25);
    for bx in [x + 14, x + w - 22] {
        c.rect(bx, y + 12, 8, 16, O);
        c.rect(bx + 1, y + 12, 6, 15, dark);
        c.rect(bx + 1, y + 12, 2, 15, mid);
    }
    c.rect(x, y, w, 15, O);
    c.rect(x + 1, y + 1, w - 2, 5, lit);
    c.rect(x + 1, y + 6, w - 2, 8, mid);
    c.rect(x + 1, y + 12, w - 2, 2, dark);
    for i in 0..w / 23 {
        let gx = x + 6 + i * 23;
        c.rect(gx, y + 8 + i % 2 * 2, 9 + i % 3 * 3, 1, dark);
        c.rect(gx + 4, y + 3, 8, 1, k.button[0]);
    }
}

/// A name on a board, its top middle at (x, y).
pub fn plate(c: &mut Canvas, x: i32, y: i32, name: &str, k: &Skin) {
    let w = plate_w(name);
    kit::wood(c, x - w / 2, y, w, NAME_H, k);
    kit::text(c, x - w / 2 + 7, y + 5, name, k.chalk);
}

pub fn plate_w(name: &str) -> i32 {
    kit::width(name) + 14
}

/// The name of what the mouse is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate {
    name: &'static str,
    night: bool,
}

impl Plate {
    pub fn new(name: &'static str, night: bool) -> Plate {
        Plate { name, night }
    }

    pub fn w(&self) -> i32 {
        plate_w(self.name)
    }

    /// Over spot `i` of the shelf.
    fn over(&self, l: &Layout, i: usize) -> Option<Frame> {
        let r = l.slot(i)?;
        let size = vec2(self.w() as f32, NAME_H as f32) * l.s;
        let at = vec2(r.center().x - size.x * 0.5, r.y - size.y - 4.0 * l.s);
        Some(Frame {
            at: at.round(),
            w: self.w(),
            h: NAME_H,
            s: l.s,
        })
    }
}

impl Part for Plate {
    fn paint(&self) -> Canvas {
        let k = kit::skin(self.night);
        let mut c = sheet(self.w(), NAME_H);
        plate(&mut c, AT + self.w() / 2, AT, self.name, &k);
        c
    }
}

/// What moving a house costs, hung under it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tag {
    n: u32,
    night: bool,
}

impl Part for Tag {
    fn paint(&self) -> Canvas {
        let k = kit::skin(self.night);
        let w = tag_w(self.n);
        let mut c = sheet(w, TAG_H);
        hang(&mut c, AT + w / 2, AT, self.n, false, &k);
        c
    }
}

/// The shelf and the name over it, and where they go, for a picture.
pub fn picture(
    shelf: &Shelf,
    l: &Layout,
    all: (&SimState, &SimConfig),
    mouse: Mouse,
) -> Vec<(Canvas, Frame)> {
    let Some(f) = l.shelf else {
        return Vec::new();
    };
    let board = Board::new(shelf, &f, all, mouse, false);
    let pointed = board.things.iter().position(|t| t.pointed);
    let mut out = vec![(board.paint(), f)];
    if let Some(i) = pointed {
        let plate = Plate::new(called(shelf.spots()[i], shelf, all.0, all.1), false);
        out.extend(plate.over(l, i).map(|f| (plate.paint(), f)));
    }
    out
}

/// The shelf as it was last painted.
#[derive(Default)]
pub struct Rack {
    board: Painted<Board>,
    plate: Painted<Plate>,
    tag: Painted<Tag>,
}

impl Rack {
    pub fn draw(
        &mut self,
        shelf: &Shelf,
        l: &Layout,
        (sim, cfg): (&SimState, &SimConfig),
        mouse: Mouse,
        night: bool,
    ) {
        let Some(f) = l.shelf else {
            return;
        };
        let board = Board::new(shelf, &f, (sim, cfg), mouse, night);
        let pointed = board.things.iter().position(|t| t.pointed);
        self.board.draw(board, f, Vec2::ZERO, 1.0);
        if let Some(i) = pointed {
            let plate = Plate::new(called(shelf.spots()[i], shelf, sim, cfg), night);
            if let Some(f) = plate.over(l, i) {
                self.plate.draw(plate, f, Vec2::ZERO, 1.0);
            }
        }
    }

    /// The price of moving the house whose foot is at `foot` (on the screen).
    pub fn hang_price(&mut self, foot: Vec2, s: f32, cfg: &SimConfig, night: bool) {
        let n = cfg.buildings.move_price;
        let w = tag_w(n);
        let at = foot - vec2(w as f32 * 0.5 * s, 0.0);
        let f = Frame {
            at: at.round(),
            w,
            h: TAG_H,
            s,
        };
        self.tag.draw(Tag { n, night }, f, Vec2::ZERO, 1.0);
    }
}

/// Light up the tiles a building of `kind` covers on `tile`.
fn ground(kind: BuildingKind, tile: u32, w: u32, tint: Color, cam: &Camera, screen: Vec2) {
    let (wide, tall) = camp::size(kind);
    let nw = vec2((tile % w) as f32, (tile / w + 1) as f32 - tall as f32);
    let a = cam.world_to_screen(nw, screen);
    let size = vec2(wide as f32, tall as f32) * cam.scale;
    draw_rectangle(a.x, a.y, size.x, size.y, tint);
}

/// The building in hand over the ground it would go on, and what it would
/// do there. Returns its foot on the screen.
pub fn draw_held(
    aim: &Aim,
    houses: &mut StructureSprites,
    (sim, cfg): (&SimState, &SimConfig),
    cam: &Camera,
    screen: Vec2,
) -> Vec2 {
    let w = sim.world.width();
    let ok = aim.can.is_ok();
    if let Held::Moving(id) = aim.held
        && let Some(b) = sim.buildings.iter().find(|b| b.id == id)
    {
        let faint = Color::new(1.0, 1.0, 1.0, 0.25);
        ground(b.kind, b.tile, w, faint, cam, screen);
    }
    if ok && aim.kind == BuildingKind::Well {
        for t in waters(aim.tile, sim, cfg) {
            let nw = vec2((t % w) as f32, (t / w) as f32);
            let a = cam.world_to_screen(nw, screen);
            draw_rectangle(a.x, a.y, cam.scale, cam.scale, WATER);
        }
    }
    let tint = ground_tint(ok);
    ground(
        aim.kind,
        aim.tile,
        w,
        Color { a: 0.45, ..tint },
        cam,
        screen,
    );
    let foot = structures::foot(aim.kind, aim.tile, w);
    let up = if aim.held == Held::New(aim.kind) {
        0.0
    } else {
        LIFT
    };
    let ink = |c: f32| if ok { 0.85 + 0.15 * c } else { 0.6 + 0.4 * c };
    let solid = if up > 0.0 && ok { 1.0 } else { 0.8 };
    let tint = Color::new(ink(tint.r), ink(tint.g), ink(tint.b), solid);
    houses.prepare(sim.calendar(cfg).season);
    let at = foot - vec2(0.0, up);
    match aim.held {
        Held::Moving(id) if aim.kind == BuildingKind::Hut => {
            let home = home_look(sim, id);
            houses.prepare_home(home);
            houses.draw_home(home, at, tint, cam, screen);
        }
        _ => houses.draw_tinted(aim.kind, at, tint, cam, screen),
    }
    cam.world_to_screen(foot, screen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Parts;
    use crate::ui::tests::{WINDOWS, inside, parts};
    use terrarium_core::camp;
    use terrarium_core::people::GIFTS;

    fn town() -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        sim.overseer.grant(5_000, &cfg.economy);
        (cfg, sim)
    }

    /// Where to point to put a `kind` on `tile`.
    fn over(sim: &SimState, kind: BuildingKind, tile: u32) -> Vec2 {
        let w = sim.world.width();
        let (wide, tall) = camp::size(kind);
        let (x, y) = ((tile % w) as f32, (tile / w) as f32 + 1.0);
        vec2(x + wide as f32 * 0.5, y - tall as f32 * 0.5)
    }

    fn site(sim: &mut SimState, kind: BuildingKind, cfg: &SimConfig) -> u32 {
        let (camp, w) = (sim.camp.tile, sim.world.width());
        let near = (0..40 * w).map(|k| camp - 20 * w + k);
        let mut near = near.filter(|&t| camp::chebyshev(w, t, camp) < 20);
        near.find(|&t| sim.can_build(kind, t, None, cfg).is_ok())
            .unwrap()
    }

    /// A town with a finished well, and its id.
    fn with_well() -> (SimConfig, SimState, u32) {
        let (cfg, mut sim) = town();
        let tile = site(&mut sim, BuildingKind::Well, &cfg);
        let id = sim.build(BuildingKind::Well, tile, &cfg).unwrap();
        while !sim.buildings.iter().any(|b| b.id == id && b.complete()) {
            sim.step(&cfg);
        }
        (cfg, sim, id)
    }

    #[test]
    fn a_building_is_taken_from_the_shelf_and_put_down_once() {
        for kind in BUILDINGS {
            let (cfg, mut sim) = town();
            let mut shelf = Shelf::default();
            assert_eq!(shelf.spots(), FRONT);
            shelf.press(Spot::Build, &mut sim, &cfg);
            assert_eq!(shelf.spots().len(), 4);
            shelf.press(Spot::Kind(kind), &mut sim, &cfg);
            assert_eq!(shelf.held(), Some(Held::New(kind)));
            let tile = site(&mut sim, kind, &cfg);
            let at = over(&sim, kind, tile);
            let aim = shelf.aim(at, &mut sim, &cfg).unwrap();
            assert_eq!((aim.kind, aim.tile, aim.can), (kind, tile, Ok(())));
            let (had, n) = (sim.overseer.sprigs(), sim.buildings.len());
            shelf.put(at, &mut sim, &cfg);
            assert_eq!(sim.buildings.len(), n + 1);
            let price = kind.cost(&cfg.buildings).price;
            assert_eq!(sim.overseer.sprigs(), had - price);
            assert_eq!(shelf.held(), None);
            assert!(shelf.building(), "the shelf stays open");
        }
    }

    #[test]
    fn where_it_does_not_fit_it_stays_in_hand() {
        let (cfg, mut sim) = town();
        let mut shelf = Shelf::default();
        shelf.press(Spot::Build, &mut sim, &cfg);
        shelf.press(Spot::Kind(BuildingKind::Well), &mut sim, &cfg);
        let fire = over(&sim, BuildingKind::Well, sim.camp.tile);
        assert!(shelf.aim(fire, &mut sim, &cfg).unwrap().can.is_err());
        let (had, n) = (sim.overseer.sprigs(), sim.buildings.len());
        shelf.put(fire, &mut sim, &cfg);
        assert_eq!((sim.overseer.sprigs(), sim.buildings.len()), (had, n));
        assert_eq!(shelf.held(), Some(Held::New(BuildingKind::Well)));
        assert_eq!(shelf.aim(vec2(-3.0, 4.0), &mut sim, &cfg), None);
    }

    #[test]
    fn what_cannot_be_paid_stays_on_the_shelf() {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        let mut shelf = Shelf::default();
        shelf.press(Spot::Build, &mut sim, &cfg);
        let dear = BuildingKind::Storehouse;
        assert!(!ready(Spot::Kind(dear), None, &sim, &cfg));
        shelf.press(Spot::Kind(dear), &mut sim, &cfg);
        assert_eq!(shelf.held(), None);
    }

    #[test]
    fn an_event_is_paid_for_and_a_second_click_calls_it_off() {
        for (kind, name) in [
            (Kind::Feast, "Feast"),
            (Kind::PuppetShow, "Puppet show"),
            (Kind::Fireworks, "Fireworks"),
        ] {
            let (cfg, mut sim) = town();
            let mut shelf = Shelf::default();
            shelf.press(Spot::Gather, &mut sim, &cfg);
            assert_eq!(shelf.spots().len(), 3);
            let spot = Spot::Hold(kind);
            assert!(shelf.spots().contains(&spot));
            assert_eq!(called(spot, &shelf, &sim, &cfg), name);
            let had = sim.overseer.sprigs();
            shelf.press(spot, &mut sim, &cfg);
            assert_eq!(sim.gather.booked(), Some(kind));
            assert_eq!(sim.overseer.sprigs(), had - price(spot, &cfg).unwrap());
            assert_eq!(called(spot, &shelf, &sim, &cfg), "Tonight");
            for other in shelf.spots().iter().filter(|s| **s != spot) {
                assert!(!ready(*other, None, &sim, &cfg), "one at a time");
            }
            shelf.press(spot, &mut sim, &cfg);
            assert_eq!((sim.gather.booked(), sim.overseer.sprigs()), (None, had));
            assert!(shelf.back() && shelf.spots() == FRONT);
        }
    }

    #[test]
    fn what_is_paid_after_the_evening_is_for_tomorrow() {
        let (cfg, mut sim) = town();
        while sim.tonight(Kind::Feast, &cfg) {
            sim.step(&cfg);
        }
        let mut shelf = Shelf::default();
        shelf.press(Spot::Gather, &mut sim, &cfg);
        shelf.press(Spot::Hold(Kind::Feast), &mut sim, &cfg);
        let name = called(Spot::Hold(Kind::Feast), &shelf, &sim, &cfg);
        assert_eq!(name, "Tomorrow");
    }

    #[test]
    fn the_town_shows_what_an_event_sets_out_before_it_is_paid() {
        let (cfg, mut sim) = town();
        let mut shelf = Shelf::default();
        assert_eq!(shelf.planned(Some(0), &sim, &cfg), None);
        shelf.press(Spot::Gather, &mut sim, &cfg);
        assert_eq!(shelf.planned(None, &sim, &cfg), None);
        let plan = shelf.planned(Some(0), &sim, &cfg).unwrap();
        assert_eq!(plan.kind, Kind::Feast);
        assert!(!plan.parts.is_empty());
        // What is paid for stays in sight while the events are out.
        shelf.press(Spot::Hold(Kind::Feast), &mut sim, &cfg);
        assert_eq!(shelf.planned(None, &sim, &cfg), Some(plan));
    }

    #[test]
    fn clicking_somebody_puts_the_events_away() {
        let (cfg, mut sim) = town();
        let mut shelf = Shelf::default();
        shelf.press(Spot::Gather, &mut sim, &cfg);
        shelf.meet(Some(sim.villagers[0].id));
        assert_eq!(shelf.spots(), GIVES);
        shelf.meet(None);
        assert_eq!(shelf.spots(), FRONT);
    }

    #[test]
    fn a_house_is_picked_up_and_set_down_somewhere_else() {
        let (cfg, mut sim, id) = with_well();
        let well = BuildingKind::Well;
        let mut shelf = Shelf::default();
        assert!(!shelf.lift(id, &sim, &cfg), "only while building");
        shelf.press(Spot::Build, &mut sim, &cfg);
        assert!(shelf.lift(id, &sim, &cfg));
        assert_eq!(shelf.held(), Some(Held::Moving(id)));
        assert_eq!(shelf.lifted(), Some(id));
        let to = site(&mut sim, well, &cfg);
        let had = sim.overseer.sprigs();
        shelf.put(over(&sim, well, to), &mut sim, &cfg);
        assert_eq!(shelf.held(), None);
        assert_eq!(sim.buildings.iter().find(|b| b.id == id).unwrap().tile, to);
        assert_eq!(sim.overseer.sprigs(), had - cfg.buildings.move_price);
    }

    #[test]
    fn a_site_cannot_be_picked_up() {
        let (cfg, mut sim) = town();
        let tile = site(&mut sim, BuildingKind::Well, &cfg);
        let id = sim.build(BuildingKind::Well, tile, &cfg).unwrap();
        let mut shelf = Shelf::default();
        shelf.press(Spot::Build, &mut sim, &cfg);
        assert!(!shelf.lift(id, &sim, &cfg));
    }

    #[test]
    fn esc_puts_back_one_thing_at_a_time() {
        let (cfg, mut sim) = town();
        let mut shelf = Shelf::default();
        shelf.press(Spot::Build, &mut sim, &cfg);
        shelf.press(Spot::Kind(BuildingKind::Hut), &mut sim, &cfg);
        assert!(shelf.back());
        assert_eq!(shelf.held(), None);
        assert!(shelf.building());
        assert!(shelf.back());
        assert!(!shelf.building());
        assert!(!shelf.back());
    }

    /// The middle of `tile`, in tiles.
    fn mid(sim: &SimState, tile: u32) -> Vec2 {
        let w = sim.world.width();
        vec2((tile % w) as f32 + 0.5, (tile / w) as f32 + 0.5)
    }

    fn with_job(job: Job) -> (SimConfig, SimState, Shelf) {
        let (cfg, mut sim) = town();
        let mut shelf = Shelf::default();
        shelf.press(Spot::Land, &mut sim, &cfg);
        assert_eq!(shelf.spots(), LAND);
        assert!(!shelf.busy());
        shelf.press(Spot::Shape(job), &mut sim, &cfg);
        assert!(shelf.shaping() && shelf.busy());
        (cfg, sim, shelf)
    }

    fn click(shelf: &mut Shelf, at: Vec2, sim: &mut SimState, cfg: &SimConfig) {
        shelf.shape(at, true, true, sim, cfg);
        shelf.shape(at, false, false, sim, cfg);
    }

    #[test]
    fn a_click_asks_for_it_and_another_takes_that_back() {
        for job in Job::ALL {
            let (cfg, mut sim, mut shelf) = with_job(job);
            let near = camp_ground(&sim, 30);
            if job == Job::Fill {
                // There has to be a pit first.
                let dig = |t: &&u32| sim.mark(**t, Job::Dig, &cfg).is_ok();
                near.iter().find(dig).unwrap();
                for _ in 0..cfg.time.ticks_per_day {
                    sim.step(&cfg);
                }
            }
            if job == Job::Level {
                // It takes a height, which a drag brings with it.
                continue;
            }
            let pond = |t: &u32| job != Job::Dig || sim.digs_down(*t).is_none();
            let near: Vec<u32> = near.into_iter().filter(pond).collect();
            let can = |t: &u32| sim.can_mark(*t, job, &cfg).is_ok();
            let tile = near.into_iter().find(can).unwrap();
            let had = sim.overseer.sprigs();
            let at = mid(&sim, tile);
            let aim = shelf.aim_shape(at, &mut sim, &cfg).unwrap();
            assert_eq!((aim.tile, aim.can, aim.marked), (tile, Ok(()), false));
            click(&mut shelf, at, &mut sim, &cfg);
            assert_eq!(sim.land.mark_at(tile), Some(job));
            assert!(shelf.aim_shape(at, &mut sim, &cfg).unwrap().marked);
            click(&mut shelf, at, &mut sim, &cfg);
            assert_eq!(sim.land.marks(), []);
            assert_eq!(sim.overseer.sprigs(), had, "it is only time");
            assert!(shelf.shaping(), "it stays in hand");
        }
    }

    /// The tiles around the fire, nearest first.
    fn camp_ground(sim: &SimState, r: u32) -> Vec<u32> {
        let (camp, w) = (sim.camp.tile, sim.world.width());
        let far = |t: &u32| camp::chebyshev(w, *t, camp);
        let all = 0..sim.world.len() as u32;
        let mut near: Vec<u32> = all.filter(|t| far(t) <= r).collect();
        near.sort_by_key(|t| (far(t), *t));
        near
    }

    #[test]
    fn a_drag_marks_all_it_goes_over_and_the_same_drag_takes_it_away() {
        let (cfg, mut sim, mut shelf) = with_job(Job::Fell);
        let w = sim.world.width();
        // Where the woods are thick enough for a line of trees.
        let trees = |s: &SimState, t: u32| {
            let on = |x: &u32| s.world.object_at(*x as usize) == Some(Object::Tree);
            (t..t + 8).filter(on).count()
        };
        let near = camp_ground(&sim, 36);
        let from = near.into_iter().max_by_key(|&t| trees(&sim, t)).unwrap();
        let n = trees(&sim, from);
        assert!(n >= 4);
        let drag = |shelf: &mut Shelf, sim: &mut SimState| {
            // Two events far apart: the mouse moves fast.
            shelf.shape(mid(sim, from), true, true, sim, &cfg);
            shelf.shape(mid(sim, from + 7), false, true, sim, &cfg);
            shelf.shape(mid(sim, from + 7), false, false, sim, &cfg);
        };
        drag(&mut shelf, &mut sim);
        let marked = sim.land.marks().len();
        assert!(marked >= n, "{marked} of {n}");
        assert!(sim.land.marks().iter().all(|m| m.job == Job::Fell));
        // Moving on with the button up asks for nothing.
        shelf.shape(mid(&sim, from + 3 * w), false, false, &mut sim, &cfg);
        assert_eq!(sim.land.marks().len(), marked);
        drag(&mut shelf, &mut sim);
        assert!(sim.land.marks().is_empty() || !sim.land.marks().iter().any(|m| m.tile == from));
    }

    #[test]
    fn a_row_of_trees_leaves_room_between_them() {
        let (cfg, mut sim, mut shelf) = with_job(Job::Plant);
        let near = camp_ground(&sim, 30);
        let mut open = |t: &u32| (*t..t + 9).all(|x| sim.can_mark(x, Job::Plant, &cfg).is_ok());
        let from = near.into_iter().find(&mut open).unwrap();
        shelf.shape(mid(&sim, from), true, true, &mut sim, &cfg);
        for k in 1..9 {
            shelf.shape(mid(&sim, from + k), false, true, &mut sim, &cfg);
        }
        let tiles: Vec<u32> = sim.land.marks().iter().map(|m| m.tile).collect();
        assert_eq!(tiles, [0, 2, 4, 6, 8].map(|k| from + k));
    }

    #[test]
    fn a_pond_is_dug_with_a_drag_and_costs_nothing() {
        let (cfg, mut sim, mut shelf) = with_job(Job::Dig);
        let had = sim.overseer.sprigs();
        let near = camp_ground(&sim, 30);
        let flat = |s: &SimState, t: u32| (t..t + 5).all(|x| s.digs_down(x).is_none());
        let mut open = |t: &u32| {
            flat(&sim, *t) && (*t..t + 5).all(|x| sim.can_mark(x, Job::Dig, &cfg).is_ok())
        };
        let from = near.into_iter().find(&mut open).unwrap();
        let drag = |shelf: &mut Shelf, sim: &mut SimState| {
            shelf.shape(mid(sim, from), true, true, sim, &cfg);
            shelf.shape(mid(sim, from + 4), false, true, sim, &cfg);
            shelf.shape(mid(sim, from + 4), false, false, sim, &cfg);
        };
        drag(&mut shelf, &mut sim);
        let marks = sim.land.marks().iter().map(|m| (m.tile, m.job));
        let want: Vec<_> = (from..from + 5).map(|t| (t, Job::Dig)).collect();
        assert_eq!(marks.collect::<Vec<_>>(), want);
        assert_eq!(sim.overseer.sprigs(), had);
        assert_eq!(shelf.spade(), Some(Spade::Dig));
        assert_eq!(with_job(Job::Fill).2.spade(), None);
        // The tile pointed at is the one that is meant, not the one below.
        let aim = shelf.aim_shape(mid(&sim, from), &mut sim, &cfg).unwrap();
        assert!(aim.tile == from && aim.marked);
        // The same drag again takes them away.
        drag(&mut shelf, &mut sim);
        assert!(sim.land.marks().is_empty());
    }

    #[test]
    fn dig_takes_raised_ground_down_and_a_drag_stays_with_what_it_began() {
        let (cfg, mut sim, mut shelf) = with_job(Job::Dig);
        let near = camp_ground(&sim, 40);
        let w = sim.world.width();
        // From low ground up over a step to the south of it, and wide land
        // behind, where a pond would fit.
        let level = |s: &SimState, t: u32| s.world.level_at(t as usize);
        let from = near.into_iter().find(|&t| {
            let to = level(&sim, t);
            (1..5).all(|k| sim.can_level(t + k * w, to, &cfg).is_ok())
                && level(&sim, t + w) == to + 1
                && sim.digs_down(t + 4 * w).is_none()
        });
        let from = from.unwrap();
        let to = level(&sim, from);
        let aim = shelf
            .aim_shape(mid(&sim, from + w), &mut sim, &cfg)
            .unwrap();
        assert_eq!(
            (aim.to, aim.can),
            (Some(to), Ok(())),
            "it says so before a click"
        );
        let drag = |shelf: &mut Shelf, sim: &mut SimState, from: u32, to: u32| {
            shelf.shape(mid(sim, from), true, true, sim, &cfg);
            shelf.shape(mid(sim, to), false, true, sim, &cfg);
        };
        drag(&mut shelf, &mut sim, from + w, from + 4 * w);
        assert_eq!(shelf.spade(), Some(Spade::Level(Some(to))));
        shelf.shape(mid(&sim, from + 4 * w), false, false, &mut sim, &cfg);
        for k in 1..5 {
            assert_eq!(sim.land.mark_at(from + k * w), Some(Job::Level));
            assert_eq!(sim.land.height_at(from + k * w), Some(to));
        }
        // On over the edge: the low ground stays as it is.
        for k in 1..5 {
            sim.unmark(from + k * w);
        }
        drag(&mut shelf, &mut sim, from + w, from);
        shelf.shape(mid(&sim, from), false, false, &mut sim, &cfg);
        assert_eq!(sim.land.marks().len(), 1);
        // And one that begins with a pond is water all the way, over the
        // edge and down.
        sim.unmark(from + w);
        drag(&mut shelf, &mut sim, from + 4 * w, from);
        shelf.shape(mid(&sim, from), false, false, &mut sim, &cfg);
        for k in 0..5 {
            assert_eq!(sim.land.mark_at(from + k * w), Some(Job::Dig));
        }
    }

    #[test]
    fn a_drag_with_level_brings_all_of_it_to_the_height_it_started_on() {
        let (cfg, mut sim, mut shelf) = with_job(Job::Level);
        let near = camp_ground(&sim, 40);
        let w = sim.world.width();
        // From low ground up over a step to the south of it.
        let level = |s: &SimState, t: u32| s.world.level_at(t as usize);
        let from = near.into_iter().find(|&t| {
            let to = level(&sim, t);
            (1..4).all(|k| {
                let t = t + k * w;
                level(&sim, t) > to && sim.can_level(t, to, &cfg).is_ok()
            })
        });
        let from = from.unwrap();
        let to = level(&sim, from);
        assert_eq!(shelf.spade(), Some(Spade::Level(None)));
        let aim = shelf.aim_shape(mid(&sim, from), &mut sim, &cfg);
        assert_eq!(aim.unwrap().can, Ok(()), "a drag can start here");
        let drag = |shelf: &mut Shelf, sim: &mut SimState, from: u32, to: u32| {
            shelf.shape(mid(sim, from), true, true, sim, &cfg);
            shelf.shape(mid(sim, to), false, true, sim, &cfg);
        };
        drag(&mut shelf, &mut sim, from, from + 3 * w);
        assert_eq!(shelf.spade(), Some(Spade::Level(Some(to))));
        // What is that high already is left as it is, and is no mistake.
        assert_eq!(sim.land.mark_at(from), None);
        let aim = shelf.aim_shape(mid(&sim, from), &mut sim, &cfg).unwrap();
        assert!(aim.can.is_ok() && !aim.marked);
        for k in 1..4 {
            assert_eq!(sim.land.height_at(from + k * w), Some(to));
        }
        shelf.shape(mid(&sim, from), false, false, &mut sim, &cfg);
        assert_eq!(shelf.spade(), Some(Spade::Level(None)), "the next is new");
        // The other way it goes up, and takes nothing but time.
        sim.land.marks().to_vec().iter().for_each(|m| {
            sim.unmark(m.tile);
        });
        drag(&mut shelf, &mut sim, from + w, from);
        assert_eq!(sim.land.height_at(from), Some(level(&sim, from + w)));
        shelf.shape(mid(&sim, from), false, false, &mut sim, &cfg);
        sim.unmark(from);
        // A drag that starts on a mark takes marks away.
        drag(&mut shelf, &mut sim, from, from + 3 * w);
        shelf.shape(mid(&sim, from), false, false, &mut sim, &cfg);
        assert_eq!(sim.land.marks().len(), 3);
        drag(&mut shelf, &mut sim, from + 3 * w, from);
        assert!(sim.land.marks().is_empty());
    }

    #[test]
    fn everything_the_land_can_be_asked_for_stands_on_the_shelf() {
        assert_eq!(LAND, Job::ALL.map(Spot::Shape));
        let names = LAND.map(spot_name);
        assert_eq!(names, ["Fell", "Clear", "Plant", "Dig", "Fill in", "Level"]);
        let cfg = SimConfig::embedded().unwrap();
        assert!(LAND.iter().all(|&s| price(s, &cfg).is_none()));
        let looks = LAND.map(|s| paint_model(s, Season::Summer).rgba());
        for (i, a) in looks.iter().enumerate() {
            assert!(looks[..i].iter().all(|b| a != b), "{:?}", names[i]);
        }
    }

    #[test]
    fn whoever_points_at_a_crown_means_the_tree_under_it() {
        let (cfg, mut sim, mut shelf) = with_job(Job::Fell);
        let w = sim.world.width();
        let is = |s: &SimState, t: u32| s.world.object_at(t as usize) == Some(Object::Tree);
        let near = camp_ground(&sim, 40).into_iter();
        let tree = |t: &u32| {
            is(&sim, *t) && !is(&sim, t - w) && sim.world.object_at((t - w) as usize).is_none()
        };
        let tree = near.clone().find(tree).unwrap();
        let aim = shelf.aim_shape(mid(&sim, tree - w), &mut sim, &cfg);
        assert_eq!(aim.unwrap().tile, tree);
        // Nothing there and nothing below: it cannot be.
        let bare = |t: &u32| !is(&sim, *t) && !is(&sim, t + w);
        let bare = near.clone().find(bare).unwrap();
        let aim = shelf.aim_shape(mid(&sim, bare), &mut sim, &cfg).unwrap();
        assert!(aim.can.is_err() && !aim.marked);
    }

    #[test]
    fn clear_takes_a_heap_of_earth_wherever_one_points_at_it() {
        let (cfg, mut sim, mut shelf) = with_job(Job::Clear);
        let near = camp_ground(&sim, 30);
        let w = sim.world.width();
        let bare = |t: u32| sim.world.object_at(t as usize).is_none();
        let heap = near.into_iter().find(|&t| t > w && bare(t) && bare(t + w));
        let heap = heap.unwrap();
        sim.pile_earth(heap, 8);
        let free = |sim: &SimState, t: u32| {
            sim.world.object_at(t as usize).is_none() && sim.digs.earth_at(t) == 0
        };
        for t in [heap, heap - w, heap - 1, heap + 1] {
            if t == heap || free(&sim, t) && free(&sim, t + w) {
                let aim = shelf.aim_shape(mid(&sim, t), &mut sim, &cfg).unwrap();
                assert_eq!((aim.tile, aim.can), (heap, Ok(())), "from {t}");
            }
        }
        let at = mid(&sim, heap);
        click(&mut shelf, at, &mut sim, &cfg);
        assert_eq!(sim.land.mark_at(heap), Some(Job::Clear));
        click(&mut shelf, at, &mut sim, &cfg);
        assert_eq!(sim.land.mark_at(heap), None);
    }

    #[test]
    fn going_back_from_the_land_goes_one_step_at_a_time() {
        let (cfg, mut sim, mut shelf) = with_job(Job::Clear);
        assert!(shelf.back());
        assert!(!shelf.shaping() && shelf.spots() == LAND);
        assert!(shelf.back() && shelf.spots() == FRONT);
        assert!(!shelf.back());
        // A second click puts it back, too.
        shelf.press(Spot::Land, &mut sim, &cfg);
        for on in [true, false] {
            shelf.press(Spot::Shape(Job::Plant), &mut sim, &cfg);
            assert_eq!(shelf.shaping(), on);
        }
        // Somebody was clicked: this is about them now.
        let id = sim.villagers[0].id;
        shelf.meet(Some(id));
        assert_eq!(shelf.spots(), GIVES);
    }

    #[test]
    fn a_line_leaves_no_gap() {
        for (a, b) in [(505, 509), (505, 1905), (505, 1212), (1905, 503), (7, 7)] {
            let t: Vec<u32> = line(a, b, 100).collect();
            assert_eq!(t.last(), Some(&b));
            let mut last = a;
            for t in t {
                assert!(camp::chebyshev(100, last, t) <= 1);
                last = t;
            }
        }
    }

    #[test]
    fn inviting_opens_the_days_postcards() {
        let (cfg, mut sim) = town();
        let mut shelf = Shelf::default();
        let n = sim.villagers.len();
        assert_eq!(shelf.press(Spot::Invite, &mut sim, &cfg), None);
        assert!(shelf.cards());
        assert_eq!(sim.villagers.len(), n, "nobody comes before the stamp");
        assert!(shelf.back());
        assert!(!shelf.cards() && !shelf.back());
        // Looking costs nothing, so there is no need for Sprigs.
        sim.overseer = SimState::new(42, &cfg).unwrap().overseer;
        shelf.press(Spot::Invite, &mut sim, &cfg);
        assert!(shelf.cards());
    }

    #[test]
    fn presents_are_out_for_whoever_is_chosen() {
        let (cfg, mut sim) = town();
        let mut shelf = Shelf::default();
        let id = sim.villagers[0].id;
        shelf.meet(Some(id));
        assert_eq!(shelf.spots(), GIFTS.map(Spot::Give));
        let gift = sim.likes(id)[0];
        let had = sim.overseer.sprigs();
        assert_eq!(
            called(Spot::Give(gift), &shelf, &sim, &cfg),
            gift_name(gift)
        );
        assert_eq!(shelf.press(Spot::Give(gift), &mut sim, &cfg), Some(true));
        let price = cfg.people.present(gift).price;
        assert_eq!(sim.overseer.sprigs(), had - price);
        // One a day.
        for g in GIFTS {
            assert_eq!(called(Spot::Give(g), &shelf, &sim, &cfg), "Tomorrow");
            assert_eq!(shelf.press(Spot::Give(g), &mut sim, &cfg), None);
        }
        assert_eq!(sim.overseer.sprigs(), had - price);
        shelf.meet(None);
        assert_eq!(shelf.spots(), FRONT);
        // What is being built stays out.
        shelf.press(Spot::Build, &mut sim, &cfg);
        shelf.meet(Some(id));
        assert_eq!(shelf.spots(), STOCK);
    }

    #[test]
    fn a_present_that_cannot_be_paid_is_not_given() {
        let (cfg, mut sim) = town();
        sim.overseer = SimState::new(42, &cfg).unwrap().overseer;
        let mut dear = cfg.clone();
        dear.people.presents[5].price = sim.overseer.sprigs() + 1;
        let mut shelf = Shelf::default();
        shelf.meet(Some(sim.villagers[0].id));
        let had = sim.overseer.sprigs();
        assert_eq!(shelf.press(Spot::Give(Gift::Scarf), &mut sim, &dear), None);
        assert_eq!(sim.overseer.sprigs(), had);
    }

    #[test]
    fn a_well_in_hand_shows_the_fields_it_would_water() {
        let (cfg, mut sim) = town();
        let farm = site(&mut sim, BuildingKind::Farm, &cfg);
        let id = sim.build(BuildingKind::Farm, farm, &cfg).unwrap();
        while !sim.buildings.iter().any(|b| b.id == id && b.complete()) {
            sim.step(&cfg);
        }
        let near = waters(farm, &sim, &cfg);
        assert!(near.len() as u32 >= cfg.buildings.farm_min_fields);
        let w = sim.world.width();
        let far = farm - w * (cfg.buildings.crops.well_radius + 5);
        assert!(!near.iter().any(|t| waters(far, &sim, &cfg).contains(t)));
    }

    #[test]
    fn everything_on_the_shelf_fits_and_is_told_apart() {
        for season in [Season::Summer, Season::Winter] {
            let mut seen: Vec<Canvas> = Vec::new();
            for spot in [&FRONT[..], &STOCK[..], &GIVES[..], &EVENTS[..], &LAND[..]].concat() {
                let c = model(spot, season);
                let give = matches!(spot, Spot::Give(_));
                let w = crate::ui::spot_w(if give { 6 } else { 4 });
                let h = crate::ui::PLANK;
                assert!(c.w <= w - 4 && c.h <= h + 2, "{spot:?} {}x{}", c.w, c.h);
                assert!(seen.iter().all(|o| o.rgba() != c.rgba()), "{spot:?}");
                seen.push((*c).clone());
            }
        }
    }

    #[test]
    fn a_name_is_a_name_and_stays_on_the_screen() {
        for (screen, s) in WINDOWS {
            for spots in [&FRONT[..], &STOCK[..], &GIVES[..], &EVENTS[..], &LAND[..]] {
                let n = spots.len();
                let p = Parts {
                    shelf: n,
                    ..parts()
                };
                let l = Layout::new(screen, s, &p);
                let whole = Rect::new(0.0, 0.0, screen.x, screen.y);
                for (i, &spot) in spots.iter().enumerate() {
                    let plate = Plate::new(spot_name(spot), false);
                    let f = plate.over(&l, i).unwrap();
                    assert!(inside(&f.rect(), &whole), "{screen} {spot:?}");
                    let words = spot_name(spot).split(' ').count();
                    assert!(words <= 2, "a name, not a sentence");
                }
            }
        }
    }
}
