//! Gatherings on screen: what is set out for them, who sits where and which
//! way they look, their lights, and the fireworks. Only to look at: all of
//! it follows from the sim and the time.

use std::collections::HashMap;
use std::f32::consts::TAU;
use std::hash::Hash;

use macroquad::prelude::*;
use terrarium_core::SimState;
use terrarium_core::ai::{Action, Stage};
use terrarium_core::gather::{Gathering, Kind, Part};
use terrarium_core::villager::Villager;

use crate::art::book::Seat;
use crate::art::canvas::{Canvas, Rgb, hex};
use crate::art::decor::Item;
use crate::art::gather::{self as art, Burst};
use crate::art::sheet::Sheet;
use crate::camera::Camera;
use crate::render::facing::Facing;
use crate::render::paint::TILE_PX;
use crate::shelf::Plan;

// ------------------------------------------------------------ what is there

/// Something set out for a gathering.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bit {
    Blanket,
    /// A log to sit on, so many tiles long.
    Log(u8),
    /// The tall fire of a campfire evening.
    Fire,
    /// A feast table, so many tiles long.
    Table(u8),
    Booth,
    /// Flags over a stall on market day.
    Flags,
}

/// How many pictures the tall fire goes through.
const FLICKERS: u8 = 4;
/// Seconds each of them shows.
const FLICKER_SECONDS: f64 = 0.14;

impl Bit {
    /// People sit on it, so it lies under everybody.
    pub fn flat(self) -> bool {
        self == Bit::Blanket
    }

    fn pictures(self) -> u8 {
        if self == Bit::Fire { FLICKERS } else { 1 }
    }

    /// Its picture, and how many rows of it reach below its foot.
    pub fn art(self, frame: u8) -> (Canvas, i32) {
        match self {
            Bit::Blanket => (art::blanket(), 2),
            Bit::Log(n) => (art::log_seat(i32::from(n) * 16 + 2), 0),
            Bit::Fire => (art::tall_fire(usize::from(frame)), 1),
            Bit::Table(n) => (art::feast_table(n), 0),
            Bit::Booth => (art::puppet_booth(), 0),
            Bit::Flags => (art::bunting(50), 0),
        }
    }
}

/// Something set out: the middle of its south edge, in tiles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    pub bit: Bit,
    pub foot: Vec2,
    /// Where it meets the ground, for who is before it and who behind.
    pub base: f32,
}

fn xy(tile: u32, w: u32) -> (i32, i32) {
    ((tile % w) as i32, (tile / w) as i32)
}

/// What a gathering of `kind` at `tile` sets out on `parts`.
pub fn set_out(kind: Kind, tile: u32, parts: &[Part], w: u32) -> Vec<Laid> {
    let mut out: Vec<Laid> = parts
        .iter()
        .filter_map(|p| {
            let (x, y) = xy(p.tile, w);
            let mid = x as f32 + f32::from(p.wide) * 0.5;
            let (bit, down) = match kind {
                Kind::Picnic => (Bit::Blanket, 2.0),
                Kind::Campfire => (Bit::Log(p.wide), 0.8),
                Kind::Feast => (Bit::Table(p.wide), 2.0),
                Kind::PuppetShow => (Bit::Booth, 2.0),
                Kind::Market | Kind::Fireworks => return None,
            };
            let foot = vec2(mid, y as f32 + down);
            Some(Laid {
                bit,
                foot,
                base: foot.y,
            })
        })
        .collect();
    if kind == Kind::Campfire {
        let (x, y) = xy(tile, w);
        let foot = vec2(x as f32 + 0.5, y as f32 + 0.95);
        out.push(Laid {
            bit: Bit::Fire,
            foot,
            base: foot.y,
        });
    }
    out
}

fn stalls(sim: &SimState) -> impl Iterator<Item = u32> {
    let placed = sim.overseer.placed.iter();
    let stall = |item| Item::of(item).is_some_and(Item::stall);
    placed.filter(move |p| stall(p.item)).map(|p| p.tile)
}

/// Who sells at the stall on `tile` stands here, behind its counter.
fn behind(tile: u32, w: u32) -> u32 {
    (tile + 1).saturating_sub(w)
}

/// Everything set out right now.
pub fn laid(sim: &SimState) -> Vec<Laid> {
    let Some(g) = sim.gather.now() else {
        return Vec::new();
    };
    let w = sim.world.width();
    let mut out = set_out(g.kind, g.tile, &g.parts, w);
    if g.kind == Kind::Market {
        let open = stalls(sim).filter(|&t| g.guests.iter().any(|x| x.tile == behind(t, w)));
        out.extend(open.map(|t| {
            let (x, y) = xy(t, w);
            let foot = vec2(x as f32 + 1.5, y as f32 + 1.0);
            Laid {
                bit: Bit::Flags,
                // On the stall's own posts, over its awning.
                foot: foot - vec2(0.0, 40.0 / TILE_PX as f32),
                base: foot.y - 0.01,
            }
        }));
    }
    out
}

/// The fire is stacked high tonight.
pub fn tall(sim: &SimState) -> bool {
    sim.gather.now().is_some_and(|g| g.kind == Kind::Campfire)
}

/// There are fireworks in the sky.
pub fn sky(sim: &SimState) -> bool {
    sim.gather.now().is_some_and(|g| g.kind == Kind::Fireworks)
}

/// The lights of a gathering: where, in tiles, and how far they reach.
pub fn lights(sim: &SimState) -> Vec<(Vec2, f32)> {
    let light = |l: Laid| match l.bit {
        Bit::Fire => Some((l.foot - vec2(0.0, 0.6), 7.5)),
        Bit::Table(n) => Some((l.foot - vec2(0.0, 1.2), f32::from(n) * 0.5 + 1.0)),
        Bit::Booth => Some((l.foot - vec2(0.0, 2.4), 3.5)),
        Bit::Blanket | Bit::Log(_) | Bit::Flags => None,
    };
    laid(sim).into_iter().filter_map(light).collect()
}

// ------------------------------------------------------------- who is where

/// How somebody at a gathering is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// What they sit on; nothing if they stand.
    pub seat: Option<Seat>,
    pub face: Facing,
    /// How far from the middle of their tile, in tiles.
    pub shift: Vec2,
}

impl Place {
    fn new(seat: Option<Seat>, face: Facing, down: f32) -> Place {
        Place {
            seat,
            face,
            shift: vec2(0.0, down),
        }
    }
}

/// Turned to what lies (`dx`, `dy`) tiles away.
fn toward(dx: i32, dy: i32) -> Facing {
    match (dx.abs() > dy.abs(), dx > 0, dy >= 0) {
        (true, true, _) => Facing::Right,
        (true, false, _) => Facing::Left,
        (false, _, true) => Facing::Front,
        (false, _, false) => Facing::Back,
    }
}

/// How whoever is on `at` sits or stands at a gathering of `kind`.
fn seat(kind: Kind, tile: u32, parts: &[Part], at: u32, w: u32) -> Place {
    let (x, y) = xy(at, w);
    let over = |p: &&Part| {
        let left = xy(p.tile, w).0;
        (left..left + i32::from(p.wide)).contains(&x)
    };
    let row = |p: &Part| y - xy(p.tile, w).1;
    let mut parts = parts.iter().filter(over);
    match kind {
        Kind::Picnic => {
            // Those in front sit a little apart, so the basket shows.
            let near = parts.find(|p| row(p) == 1);
            let Some(p) = near else {
                return Place::new(Some(Seat::Ground), Facing::Front, -0.1);
            };
            let left = 2 * (x - xy(p.tile, w).0) < i32::from(p.wide);
            Place {
                shift: vec2(if left { -0.4 } else { 0.4 }, 0.3),
                ..Place::new(Some(Seat::Ground), Facing::Back, 0.0)
            }
        }
        Kind::Feast => {
            if parts.any(|p| row(p) == -1) {
                Place::new(Some(Seat::Behind), Facing::Front, 0.4)
            } else {
                Place::new(Some(Seat::Behind), Facing::Back, -0.35)
            }
        }
        Kind::Campfire => {
            let (fx, fy) = xy(tile, w);
            if parts.any(|p| row(p) == 0) {
                let face = if y <= fy { Facing::Front } else { Facing::Back };
                Place::new(Some(Seat::Edge), face, 0.0)
            } else {
                Place::new(None, toward(fx - x, fy - y), 0.0)
            }
        }
        Kind::PuppetShow => Place::new(Some(Seat::Ground), Facing::Back, 0.0),
        Kind::Market | Kind::Fireworks => Place::new(None, Facing::Back, 0.0),
    }
}

/// How whoever is on `at` stands at a market with these stalls.
fn at_stalls(stalls: &[u32], at: u32, w: u32) -> Place {
    if stalls.iter().any(|&t| behind(t, w) == at) {
        Place::new(None, Facing::Front, 0.45)
    } else {
        Place::new(None, Facing::Back, 0.0)
    }
}

/// How whoever is on `at` sits or stands around the picnic table on `tile`,
/// two tiles each way.
fn at_table(tile: u32, at: u32, w: u32) -> Place {
    let ((x, y), (tx, ty)) = (xy(at, w), xy(tile, w));
    match (y - ty, (tx..tx + 2).contains(&x)) {
        (..0, true) => Place::new(Some(Seat::Behind), Facing::Front, 0.2),
        (2.., true) => Place::new(Some(Seat::Behind), Facing::Back, -0.7),
        _ if x < tx => Place::new(None, Facing::Right, 0.0),
        _ => Place::new(None, Facing::Left, 0.0),
    }
}

/// How `v` is drawn at the gathering, once they are there.
pub fn place(sim: &SimState, v: &Villager) -> Option<Place> {
    let g: &Gathering = sim.gather.now()?;
    let at = g.guest(v.id).filter(|x| x.came)?.tile;
    if v.task.action != Action::Gather || v.task.stage != Stage::Work || v.is_moving() {
        return None;
    }
    let w = sim.world.width();
    Some(match g.kind {
        Kind::Market => at_stalls(&stalls(sim).collect::<Vec<_>>(), at, w),
        Kind::Picnic if g.parts.is_empty() => at_table(g.tile, at, w),
        kind => seat(kind, g.tile, &g.parts, at, w),
    })
}

// ---------------------------------------------------------------- fireworks

const GOLD: [Rgb; 2] = [hex(0xffd866), hex(0xffa040)];
const ROSE: [Rgb; 2] = [hex(0xff7a9a), hex(0xffd0dc)];
const MINT: [Rgb; 2] = [hex(0x7ff0d0), hex(0xd8fff0)];
const VIOLET: [Rgb; 2] = [hex(0xb89aff), hex(0x7fb8ff)];

/// The fireworks there are: how each opens, how wide, and its colors.
const SHAPES: [(Burst, i32, [Rgb; 2]); 6] = [
    (Burst::Willow, 50, GOLD),
    (Burst::Bloom, 44, ROSE),
    (Burst::Bloom, 36, MINT),
    (Burst::Ring, 26, MINT),
    (Burst::Bloom, 30, VIOLET),
    (Burst::Willow, 38, ROSE),
];
/// How firework `i` opens, how wide, and its colors.
pub fn shape(i: usize) -> (Burst, i32, [Rgb; 2]) {
    SHAPES[i]
}

/// Pictures each goes through from open to gone.
const AGES: u8 = 12;
/// Seconds between one and the next, on the way up, and open.
const EVERY: f64 = 0.8;
const RISE: f64 = 0.7;
const OPEN: f64 = 2.0;

/// A firework now, its place in tiles from the fire.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shell {
    pub shape: usize,
    pub at: Vec2,
    /// None on the way up, and then 0 (just open) to 1 (gone).
    pub age: Option<f32>,
}

/// The fireworks in the sky at `t`.
pub fn shells(t: f64) -> Vec<Shell> {
    let last = (t / EVERY).floor() as i64;
    let back = ((RISE + OPEN) / EVERY).ceil() as i64;
    (last - back..=last)
        .filter_map(|n| {
            let since = t - n as f64 * EVERY;
            if since >= RISE + OPEN {
                return None;
            }
            let roll = (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let part = |shift: u32| (roll >> shift & 0xFF) as f32 / 255.0;
            // A new one never opens right over the last.
            let side = if n.rem_euclid(2) == 0 { 1.0 } else { -1.0 };
            let top = vec2(side * (0.5 + 6.5 * part(56)), -4.0 - 5.0 * part(48));
            let up = (since / RISE) as f32;
            let (at, age) = if up < 1.0 {
                (vec2(top.x, top.y * (1.0 - (1.0 - up).powi(2))), None)
            } else {
                (top, Some((((since - RISE) / OPEN) as f32).clamp(0.0, 1.0)))
            };
            let shape = (roll >> 40) as usize % SHAPES.len();
            Some(Shell { shape, at, age })
        })
        .collect()
}

// ----------------------------------------------------------------- pictures

/// Pictures on one sheet, drawn once and sent to the GPU when first needed.
pub struct Pictures<K> {
    sheet: Sheet<K>,
    texture: Option<Texture2D>,
}

impl<K: Copy + Eq + Hash> Pictures<K> {
    fn new(size: (i32, i32), all: impl Iterator<Item = (K, Canvas)>) -> Pictures<K> {
        let mut sheet = Sheet::new(size.0, size.1);
        for (key, c) in all {
            sheet.insert_with(key, c.w, c.h, |s, x, y| s.draw(&c, x, y));
        }
        Pictures {
            sheet,
            texture: None,
        }
    }

    fn upload(&mut self) {
        if self.texture.is_none() {
            let c = self.sheet.canvas();
            let t = Texture2D::from_rgba8(c.w as u16, c.h as u16, &c.rgba());
            t.set_filter(FilterMode::Nearest);
            self.texture = Some(t);
        }
    }

    /// Draw `key` with its top-left at `at` (in tiles).
    fn draw(&self, key: &K, at: Vec2, tint: Color, cam: &Camera, screen: Vec2) {
        let (Some(tex), Some(slot)) = (&self.texture, self.sheet.get(key)) else {
            return;
        };
        let size = vec2(slot.w as f32, slot.h as f32);
        let (a, b) = (at, at + size / TILE_PX as f32);
        let (a, b) = (cam.on_pixel(a, screen), cam.on_pixel(b, screen));
        // A hair inside its edges, so no neighbor shows.
        let source = Rect::new(slot.x as f32, slot.y as f32, size.x, size.y);
        let source = Rect::new(
            source.x + 0.02,
            source.y + 0.02,
            source.w - 0.04,
            source.h - 0.04,
        );
        draw_texture_ex(
            tex,
            a.x,
            a.y,
            tint,
            DrawTextureParams {
                dest_size: Some(b - a),
                source: Some(source),
                ..Default::default()
            },
        );
    }
}

/// Everything the sim sets out.
const BITS: [Bit; 9] = [
    Bit::Booth,
    Bit::Fire,
    Bit::Blanket,
    Bit::Flags,
    Bit::Table(9),
    Bit::Table(7),
    Bit::Table(5),
    Bit::Log(3),
    Bit::Log(2),
];

fn things_sheet() -> Pictures<(Bit, u8)> {
    let all = BITS
        .into_iter()
        .flat_map(|b| (0..b.pictures()).map(move |f| ((b, f), b.art(f).0)));
    Pictures::new((512, 256), all)
}

fn sparks_sheet() -> Pictures<(usize, u8)> {
    let all = SHAPES.iter().enumerate().flat_map(|(i, &(b, r, colors))| {
        (0..AGES).map(move |k| {
            let age = (f32::from(k) + 0.5) / f32::from(AGES);
            ((i, k), art::firework(b, r, colors, age))
        })
    });
    Pictures::new((1024, 1024), all)
}

/// How fast people settle where they are drawn, in tiles a second.
const SETTLE: f32 = 1.4;

/// The pictures of gatherings, and how far everybody has settled.
#[derive(Default)]
pub struct GatherSprites {
    things: Option<Pictures<(Bit, u8)>>,
    sparks: Option<Pictures<(usize, u8)>>,
    shifts: HashMap<u32, Vec2>,
}

impl GatherSprites {
    /// Draw what will be needed now, `plan` included.
    pub fn prepare(&mut self, sim: &SimState, plan: Option<&Plan>) {
        let kinds = sim.gather.now().map(|g| g.kind).into_iter();
        for kind in kinds.chain(plan.map(|p| p.kind)) {
            if kind == Kind::Fireworks {
                self.sparks.get_or_insert_with(sparks_sheet).upload();
            } else {
                self.things.get_or_insert_with(things_sheet).upload();
            }
        }
    }

    /// Everybody slides a little toward the table or the counter they are
    /// at, and back again when they get up.
    pub fn settle(&mut self, sim: &SimState, seconds: f32) {
        if sim.gather.now().is_none() && self.shifts.is_empty() {
            return;
        }
        let step = SETTLE * seconds.clamp(0.0, 0.5);
        for v in &sim.villagers {
            let to = place(sim, v).map_or(Vec2::ZERO, |p| p.shift);
            let at = self.shifts.get(&v.id).copied().unwrap_or_default();
            let left = to - at;
            let next = if left.length() <= step {
                to
            } else {
                at + left.normalize() * step
            };
            if next == Vec2::ZERO {
                self.shifts.remove(&v.id);
            } else {
                self.shifts.insert(v.id, next);
            }
        }
        let there = |id: &u32| sim.villager(*id).is_some();
        self.shifts.retain(|id, _| there(id));
    }

    /// How far villager `id` is drawn from the middle of their tile.
    pub fn shift(&self, id: u32) -> Vec2 {
        self.shifts.get(&id).copied().unwrap_or_default()
    }

    /// Draw something set out.
    pub fn draw(&self, l: &Laid, t: f64, tint: Color, cam: &Camera, screen: Vec2) {
        let Some(all) = &self.things else { return };
        let frame = (t / FLICKER_SECONDS) as i64 % i64::from(l.bit.pictures());
        let key = (l.bit, frame as u8);
        let Some(slot) = all.sheet.get(&key) else {
            return;
        };
        let down = match l.bit {
            Bit::Blanket => 2,
            Bit::Fire => 1,
            _ => 0,
        };
        let corner = vec2(slot.w as f32 * 0.5, (slot.h - down) as f32) / TILE_PX as f32;
        all.draw(&key, l.foot - corner, tint, cam, screen);
    }

    fn draw_shell(&self, s: &Shell, fire: Vec2, solid: f32, cam: &Camera, screen: Vec2) {
        let texel = cam.scale / TILE_PX as f32;
        let (_, r, colors) = SHAPES[s.shape];
        let col = |a: f32| {
            let [r, g, b] = colors[0];
            Color::new(
                f32::from(r) / 255.0,
                f32::from(g) / 255.0,
                f32::from(b) / 255.0,
                a,
            )
        };
        let at = cam.on_pixel(fire + s.at, screen);
        let Some(age) = s.age else {
            // A spark on its way up, and its tail.
            for k in 0..14 {
                let y = at.y + k as f32 * texel;
                let wave = (k as f32 * 0.7 + s.at.x * TAU).sin() * 0.4 * texel;
                let a = solid * (1.0 - k as f32 / 14.0);
                draw_rectangle(at.x + wave, y, texel, texel, col(a));
            }
            return;
        };
        // Its color falls on the roofs and the ground below.
        let far = r as f32 * 2.4 * texel;
        let shine = 0.022 * solid * (1.0 - age);
        for i in 1..=7 {
            draw_circle(at.x, at.y, far * i as f32 / 7.0, col(shine));
        }
        if let Some(all) = &self.sparks {
            let k = ((age * f32::from(AGES)) as u8).min(AGES - 1);
            let half = (r as f32 + 1.5) / TILE_PX as f32;
            let tint = Color::new(1.0, 1.0, 1.0, solid);
            let corner = fire + s.at - Vec2::splat(half);
            all.draw(&(s.shape, k), corner, tint, cam, screen);
        }
    }

    /// The fireworks, over everything and over the night.
    pub fn draw_sky(&self, sim: &SimState, t: f64, cam: &Camera, screen: Vec2) {
        if !sky(sim) {
            return;
        }
        let fire = over_fire(sim);
        for s in shells(t) {
            self.draw_shell(&s, fire, 1.0, cam, screen);
        }
    }

    /// What an event would set out, before anybody has paid for it.
    pub fn draw_plan(&self, plan: &Plan, sim: &SimState, t: f64, cam: &Camera, screen: Vec2) {
        let w = sim.world.width();
        let faint = Color::new(1.0, 1.0, 1.0, GHOST);
        for l in set_out(plan.kind, plan.tile, &plan.parts, w) {
            self.draw(&l, t, faint, cam, screen);
        }
        if plan.kind == Kind::Fireworks {
            for (shape, at) in OFFERED {
                let (at, age) = (Vec2::from(at), Some(0.35));
                let s = Shell { shape, at, age };
                self.draw_shell(&s, over_fire(sim), GHOST, cam, screen);
            }
        }
    }
}

/// How solid what is not paid for yet is.
pub const GHOST: f32 = 0.72;
/// The fireworks that stand for them all until they are paid for: which,
/// and where from the fire.
pub const OFFERED: [(usize, (f32, f32)); 2] = [(1, (-2.5, -4.5)), (3, (2.0, -6.0))];

fn over_fire(sim: &SimState) -> Vec2 {
    let (x, y) = xy(sim.camp.tile, sim.world.width());
    vec2(x as f32 + 0.5, y as f32 + 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::facing::Facing;
    use terrarium_core::gather::Kind;
    use terrarium_core::{SimConfig, SimState};

    /// A town with `kind` going on and everybody there who is coming.
    pub(crate) fn during(kind: Kind) -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.overseer.grant(5_000, &cfg.economy);
        sim.step(&cfg);
        sim.book(kind, &cfg).unwrap();
        let there = |s: &SimState| {
            let on = s.gather.now().filter(|g| g.kind == kind);
            on.is_some_and(|g| g.guests.iter().filter(|x| x.came).count() >= 6)
        };
        for _ in 0..30_000 {
            sim.step(&cfg);
            if there(&sim) {
                return (cfg, sim);
            }
        }
        unreachable!("it is held in the evening");
    }

    #[test]
    fn nothing_is_set_out_on_an_ordinary_day() {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let sim = SimState::new(42, &cfg).unwrap();
        assert_eq!((laid(&sim), lights(&sim)), (Vec::new(), Vec::new()));
        assert!(sim.villagers.iter().all(|v| place(&sim, v).is_none()));
        assert!(!tall(&sim) && !sky(&sim));
    }

    #[test]
    fn a_feast_has_tables_and_people_on_both_sides_facing_them() {
        let (_, sim) = during(Kind::Feast);
        let g = sim.gather.now().unwrap();
        let w = sim.world.width();
        let out = laid(&sim);
        assert_eq!(out.len(), g.parts.len());
        for (p, l) in g.parts.iter().zip(&out) {
            assert_eq!(l.bit, Bit::Table(p.wide));
            let (x, y) = ((p.tile % w) as f32, (p.tile / w) as f32);
            assert_eq!(l.foot, vec2(x + f32::from(p.wide) * 0.5, y + 2.0));
        }
        let mut faces = Vec::new();
        for v in &sim.villagers {
            let Some(at) = place(&sim, v) else { continue };
            assert_eq!(at.seat, Some(Seat::Behind));
            let table = g.parts.iter().map(|p| p.tile / w).find(|y| {
                let mine = v.tile / w;
                mine + 1 == *y || mine == y + 2
            });
            let behind = v.tile / w < table.unwrap();
            let face = if behind { Facing::Front } else { Facing::Back };
            assert_eq!(at.face, face);
            // Close enough to reach the food.
            assert!(if behind {
                at.shift.y > 0.0
            } else {
                at.shift.y < 0.0
            });
            faces.push(at.face);
        }
        assert!(faces.contains(&Facing::Front) && faces.contains(&Facing::Back));
        assert!(!lights(&sim).is_empty(), "candles");
    }

    #[test]
    fn everybody_at_the_puppet_show_sits_and_looks_at_the_booth() {
        let (_, sim) = during(Kind::PuppetShow);
        assert_eq!(laid(&sim)[0].bit, Bit::Booth);
        let at: Vec<Place> = sim
            .villagers
            .iter()
            .filter_map(|v| place(&sim, v))
            .collect();
        assert!(at.len() >= 6);
        assert!(
            at.iter()
                .all(|p| p.seat == Some(Seat::Ground) && p.face == Facing::Back)
        );
    }

    #[test]
    fn fireworks_are_seen_standing_and_only_while_they_last() {
        let (cfg, mut sim) = during(Kind::Fireworks);
        assert!(sky(&sim) && laid(&sim).is_empty());
        let mut at = sim.villagers.iter().filter_map(|v| place(&sim, v));
        assert!(at.all(|p| p.seat.is_none() && p.face == Facing::Back));
        while sim.gather.now().is_some() {
            sim.step(&cfg);
        }
        assert!(!sky(&sim));
    }

    #[test]
    fn who_is_on_the_way_does_not_sit() {
        let (_, mut sim) = during(Kind::Feast);
        let i = sim
            .villagers
            .iter()
            .position(|v| place(&sim, v).is_some())
            .unwrap();
        sim.villagers[i].task.stage = terrarium_core::ai::Stage::Idle;
        assert_eq!(place(&sim, &sim.villagers[i]), None);
    }

    #[test]
    fn logs_seat_two_or_three_and_the_fire_is_tall() {
        use terrarium_core::gather::Part;
        let w = 100;
        let fire = 40 * w + 40;
        let parts = [
            Part {
                tile: fire - 4,
                wide: 3,
            },
            Part {
                tile: fire + 2 * w - 3,
                wide: 2,
            },
        ];
        let out = set_out(Kind::Campfire, fire, &parts, w);
        let bits: Vec<Bit> = out.iter().map(|l| l.bit).collect();
        assert_eq!(bits, [Bit::Log(3), Bit::Log(2), Bit::Fire]);
        let at = |tile| seat(Kind::Campfire, fire, &parts, tile, w);
        let north = at(fire - 3);
        assert!(north.seat == Some(Seat::Edge) && north.face == Facing::Front);
        let south = at(fire + 2 * w - 2);
        assert!(south.seat == Some(Seat::Edge) && south.face == Facing::Back);
        // Whoever has no log stands, turned to the fire.
        let west = at(fire - 5);
        assert!(west.seat.is_none() && west.face == Facing::Right);
        assert_eq!(at(fire + 5).face, Facing::Left);
        assert_eq!(at(fire - 3 * w).face, Facing::Front);
        assert_eq!(at(fire + 4 * w).face, Facing::Back);
    }

    #[test]
    fn on_a_blanket_two_look_out_and_two_look_in() {
        use terrarium_core::gather::Part;
        let w = 100;
        let nw = 30 * w + 30;
        let parts = [Part { tile: nw, wide: 4 }];
        let at = |d: u32| seat(Kind::Picnic, nw, &parts, nw + d, w);
        for (d, face) in [
            (0, Facing::Front),
            (3, Facing::Front),
            (w + 1, Facing::Back),
        ] {
            assert!(at(d).seat == Some(Seat::Ground) && at(d).face == face);
        }
        let out = set_out(Kind::Picnic, nw, &parts, w);
        assert!(out[0].bit.flat(), "people sit on it, not behind it");
        assert_eq!(out[0].foot, vec2(32.0, 32.0));
    }

    #[test]
    fn a_seller_looks_over_the_counter_and_buyers_look_at_the_wares() {
        let stall = 20 * 100 + 20;
        let seller = at_stalls(&[stall], stall - 100 + 1, 100);
        assert_eq!(seller.face, Facing::Front);
        assert!(seller.shift.y > 0.0, "close to the counter");
        let buyer = at_stalls(&[stall], stall + 100, 100);
        assert_eq!((buyer.face, buyer.seat), (Facing::Back, None));
    }

    #[test]
    fn shells_rise_open_and_fade_all_through_the_show() {
        let mut shapes = std::collections::HashSet::new();
        let (mut most, mut rising) = (0, 0);
        for k in 0..600 {
            let all = shells(f64::from(k) * 0.1);
            most = most.max(all.len());
            for s in &all {
                assert!(s.at.x.abs() <= 8.0 && (-10.0..=0.0).contains(&s.at.y));
                match s.age {
                    Some(age) => {
                        assert!((0.0..=1.0).contains(&age));
                        shapes.insert(s.shape);
                    }
                    None => rising += 1,
                }
            }
        }
        assert_eq!(shapes.len(), SHAPES.len(), "every kind is seen in a minute");
        assert!((2..=5).contains(&most), "{most} at once");
        assert!(rising > 100);
        assert_eq!(shells(12.3), shells(12.3));
    }

    #[test]
    fn every_picture_fits_its_sheet() {
        let all = things_sheet().sheet;
        for b in BITS {
            assert!((0..b.pictures()).all(|f| all.get(&(b, f)).is_some()));
        }
        let all = sparks_sheet().sheet;
        for i in 0..SHAPES.len() {
            assert!((0..AGES).all(|k| all.get(&(i, k)).is_some()), "{i}");
        }
    }
}
