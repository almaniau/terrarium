//! The trader's cart in the world: where it is and how it looks, the trader,
//! the lantern, what villagers carry, and the light on what a crate would be
//! filled from. Only to look at: all of it follows from the sim.

use std::collections::HashMap;

use macroquad::prelude::*;
use terrarium_core::SimState;
use terrarium_core::trade::{Visit, WIDE};
use terrarium_core::villager::{Good, STEP};

use crate::art::book::{HEIGHT, View};
use crate::art::canvas::Canvas;
use crate::art::cart::{self as art, FULL};
use crate::art::light;
use crate::camera::Camera;
use crate::render::facing::Facing;
use crate::render::folk::FEET;
use crate::render::lod;
use crate::render::paint::TILE_PX;

/// Tiles over which it comes into sight, and goes out of it.
const FADE: f32 = 2.0;
/// Pictures of rolling wheels and walking hooves, and how many of them go by
/// in a tile.
const STEPS: u8 = 8;
const STEPS_A_TILE: i32 = 4;
/// How far the cart's picture reaches either way from its foot, and up.
const REACH: (f32, f32) = (3.2, 3.1);

/// How the cart looks: the crates on it, how full each is, which picture of
/// its rolling, and whether the lantern is lit.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Look {
    pub crates: Vec<(Good, u8)>,
    pub step: u8,
    pub lit: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trader {
    pub foot: Vec2,
    pub face: Facing,
    pub leg: usize,
    pub walking: bool,
}

/// The cart as it is to be drawn, in tiles.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub look: Look,
    /// The middle of the ground it stands on.
    pub foot: Vec2,
    pub east: bool,
    pub solid: f32,
    pub trader: Trader,
}

/// How full a crate looks with `loaded` of `count` in it.
fn fill(loaded: u32, count: u32) -> u8 {
    (loaded * u32::from(FULL))
        .div_ceil(count.max(1))
        .min(FULL.into()) as u8
}

/// The middle of the cart and donkey, in tiles: the trader has the tile before
/// them, on whichever side that is.
fn foot(sim: &SimState, v: &Visit) -> Vec2 {
    let w = sim.world.width();
    let roll = v.roll(sim.tick);
    let front = if v.roll(0).east { 0.0 } else { 1.0 };
    let mid = (WIDE - 1) as f32 * 0.5 + front;
    let x = (v.stop % w) as f32 + mid + roll.off as f32 / STEP as f32;
    vec2(x, (v.stop / w) as f32 + 0.5 + FEET)
}

/// The cart now. `darkness` lights its lantern, and with `up` its crates are
/// in the air to be picked from.
pub fn seen(sim: &SimState, darkness: f32, up: bool) -> Option<Seen> {
    let v = sim.trade.visit()?;
    let w = sim.world.width();
    let roll = v.roll(sim.tick);
    let crates = match v.order() {
        Some(o) => vec![(o.good, fill(v.loaded(), o.count))],
        None if up => Vec::new(),
        None => v.crates.iter().map(|o| (o.good, 0)).collect(),
    };
    let off = roll.off as f32 / STEP as f32;
    // How far it still has to go before it is out of sight, or came from.
    let left = v.road(sim.tick) as f32 - off.abs();
    let solid = if roll.moving {
        (left / FADE).clamp(0.05, 1.0)
    } else {
        1.0
    };
    let gone = roll.off * STEPS_A_TILE / STEP as i32;
    let step = if roll.moving {
        gone.rem_euclid(i32::from(STEPS)) as u8
    } else {
        0
    };
    Some(Seen {
        look: Look {
            crates,
            step,
            lit: darkness > 0.05,
        },
        foot: foot(sim, v),
        east: roll.east,
        solid,
        trader: trader(sim, v, w),
    })
}

fn trader(sim: &SimState, v: &Visit, w: u32) -> Trader {
    let at = |tick: u64| {
        let (x, y) = v.trader(tick);
        vec2(x as f32, y as f32) / STEP as f32 + vec2(0.5, 0.5 + FEET)
    };
    let foot = at(sim.tick);
    let next = at(sim.tick + 1) - foot;
    let roll = v.roll(sim.tick);
    let walking = roll.moving || next != Vec2::ZERO;
    let toward = |d: Vec2| match (d.x.abs() > d.y.abs(), d.x > 0.0, d.y > 0.0) {
        (true, true, _) => Facing::Right,
        (true, false, _) => Facing::Left,
        (_, _, true) => Facing::Front,
        _ => Facing::Back,
    };
    let face = if roll.moving {
        if roll.east {
            Facing::Right
        } else {
            Facing::Left
        }
    } else if walking {
        toward(next)
    } else if v.by_the_fire(sim.tick) {
        let fire = vec2((sim.camp.tile % w) as f32, (sim.camp.tile / w) as f32);
        toward(fire + vec2(0.5, 0.5 + FEET) - foot)
    } else {
        Facing::Front
    };
    // Two steps a tile.
    let gone = ((foot.x + foot.y) * 4.0).floor() as i64;
    let leg = if walking {
        [1, 0, 2, 0][gone.rem_euclid(4) as usize]
    } else {
        0
    };
    Trader {
        foot,
        face,
        leg,
        walking,
    }
}

/// Whether `at` (in tiles) is on the cart.
pub fn over(sim: &SimState, at: Vec2) -> bool {
    let Some(v) = sim.trade.visit() else {
        return false;
    };
    let d = at - foot(sim, v);
    d.x.abs() <= REACH.0 && (-REACH.1..=0.1).contains(&d.y)
}

/// The top middle of the cart, in tiles: where its crates go up.
pub fn top(sim: &SimState) -> Option<Vec2> {
    let v = sim.trade.visit()?;
    Some(foot(sim, v) - vec2(0.0, REACH.1))
}

/// The lantern: where, and how far it reaches.
pub fn light(sim: &SimState) -> Option<(Vec2, f32)> {
    let c = seen(sim, 1.0, false)?;
    let ((_, h), (x, y)) = (art::CART, art::LANTERN);
    let back = (art::TEAM.1.0 - x) as f32 / TILE_PX as f32;
    let side = if c.east { -back } else { back };
    let up = (h - y) as f32 / TILE_PX as f32;
    Some((c.foot + vec2(side, -up), 2.4 * c.solid))
}

// ----------------------------------------------------------------- pictures

pub(crate) struct Pic {
    texture: Texture2D,
    size: Vec2,
    foot: Vec2,
}

impl Pic {
    pub fn new(c: &Canvas, foot: (i32, i32)) -> Pic {
        let texture = Texture2D::from_rgba8(c.w as u16, c.h as u16, &c.rgba());
        texture.set_filter(FilterMode::Nearest);
        Pic {
            texture,
            size: vec2(c.w as f32, c.h as f32),
            foot: vec2(foot.0 as f32, foot.1 as f32 + 1.0),
        }
    }

    /// As sharp or as smooth as the ground it is on.
    pub fn soften(&self, cam: &Camera) {
        self.texture.set_filter(lod::filter(cam.real_scale()));
    }

    /// With its foot at `at` on the screen, `unit` pixels to one of its own.
    pub fn draw(&self, at: Vec2, unit: f32, mirrored: bool, tint: Color) {
        let from = if mirrored {
            vec2(self.size.x - self.foot.x, self.foot.y)
        } else {
            self.foot
        };
        let a = at - from * unit;
        draw_texture_ex(
            &self.texture,
            a.x,
            a.y,
            tint,
            DrawTextureParams {
                dest_size: Some(self.size * unit),
                flip_x: mirrored,
                ..Default::default()
            },
        );
    }
}

/// Somebody by day and by night.
pub(crate) struct Person {
    own: Pic,
    night: Pic,
}

impl Person {
    pub fn new(c: &Canvas, foot: (i32, i32)) -> Person {
        Person {
            own: Pic::new(c, foot),
            night: Pic::new(&light::by_night(c), foot),
        }
    }

    /// As [`Pic::draw`], `solid` as they are, when it is `dark` (0 to 1).
    pub fn draw(
        &self,
        at: Vec2,
        unit: f32,
        mirrored: bool,
        (solid, dark): (f32, f32),
        cam: &Camera,
    ) {
        let (own, k) = light::coats(dark);
        for (p, shown) in [(&self.own, f32::from(own)), (&self.night, k)] {
            if shown > 0.0 {
                p.soften(cam);
                let tint = Color::new(1.0, 1.0, 1.0, solid * shown);
                p.draw(at, unit, mirrored, tint);
            }
        }
    }
}

/// Every picture of the cart that was needed so far.
#[derive(Default)]
pub struct CartSprites {
    carts: HashMap<Look, Pic>,
    traders: HashMap<(View, usize), Person>,
    loads: HashMap<Good, Pic>,
}

/// How far before them a load is, facing `face`, in art pixels.
pub fn reach_out(face: Facing) -> f32 {
    match face {
        Facing::Right => 6.0,
        Facing::Left => -6.0,
        Facing::Front | Facing::Back => 0.0,
    }
}

/// More looks than one visit goes through; then they start over.
const MOST_LOOKS: usize = 64;

impl CartSprites {
    /// Paint what is needed now: `cart`, and what villagers carry.
    pub fn prepare(&mut self, sim: &SimState, cart: Option<&Seen>) {
        for v in &sim.villagers {
            if let Some((good, _)) = v.carrying {
                self.loads.entry(good).or_insert_with(|| {
                    let c = art::load(good);
                    Pic::new(&c, (c.w / 2, c.h / 2))
                });
            }
        }
        let Some(c) = cart else {
            self.carts.clear();
            return;
        };
        if self.carts.len() > MOST_LOOKS {
            self.carts.clear();
        }
        if !self.carts.contains_key(&c.look) {
            let (a, foot) = art::rolling(&c.look.crates, c.look.step, c.look.lit);
            self.carts.insert(c.look.clone(), Pic::new(&a, foot));
        }
        let key = (c.trader.face.view(), c.trader.leg);
        self.traders.entry(key).or_insert_with(|| {
            let a = art::trader(key.0, key.1);
            Person::new(&a, (a.w / 2, a.h - 1))
        });
    }

    pub fn draw(&self, c: &Seen, cam: &Camera, screen: Vec2) {
        let unit = cam.scale / TILE_PX as f32;
        let at = cam.on_pixel(c.foot, screen);
        let ink = Color::new(0.157, 0.243, 0.282, 0.22 * c.solid);
        draw_ellipse(at.x, at.y - unit, 46.0 * unit, 3.0 * unit, 0.0, ink);
        if let Some(p) = self.carts.get(&c.look) {
            let tint = Color::new(1.0, 1.0, 1.0, c.solid);
            p.soften(cam);
            p.draw(at, unit, !c.east, tint);
        }
    }

    /// The trader, `unit` pixels of the screen to one of theirs, when it is
    /// `dark` (0 to 1).
    pub fn draw_trader(&self, c: &Seen, (unit, dark): (f32, f32), cam: &Camera, screen: Vec2) {
        let t = &c.trader;
        let at = cam.on_pixel(t.foot, screen);
        let ink = Color::new(0.231, 0.165, 0.208, 0.25 * c.solid);
        draw_ellipse(at.x, at.y, 6.0 * unit, 1.8 * unit, 0.0, ink);
        if let Some(p) = self.traders.get(&(t.face.view(), t.leg)) {
            p.draw(at, unit, t.face.mirrored(), (c.solid, dark), cam);
        }
    }

    /// What somebody has in their arms, whose feet are at `feet`.
    pub fn draw_load(&self, good: Good, feet: Vec2, unit: f32, face: Facing) {
        let out = reach_out(face);
        if let Some(p) = self.loads.get(&good) {
            // At the height of their hands.
            let up = (HEIGHT - 13) as f32;
            p.draw(feet + vec2(out, -up) * unit, unit, face.mirrored(), WHITE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrarium_core::SimConfig;

    pub(crate) fn parked() -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        while !sim.trade.visit().is_some_and(|v| v.parked(sim.tick)) {
            sim.step(&cfg);
        }
        (cfg, sim)
    }

    #[test]
    fn there_is_nothing_to_draw_without_a_cart() {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let sim = SimState::new(42, &cfg).unwrap();
        assert_eq!(seen(&sim, 0.0, false), None);
        assert_eq!(light(&sim), None);
        assert!(!over(&sim, Vec2::ZERO));
    }

    #[test]
    fn it_stands_on_its_ground_and_the_crates_are_on_it_until_they_are_shown() {
        let (_, sim) = parked();
        let v = sim.trade.visit().unwrap();
        let c = seen(&sim, 0.0, false).unwrap();
        assert_eq!(c.look.crates.len(), v.crates.len());
        assert!(c.look.crates.iter().all(|c| c.1 == 0), "empty");
        assert_eq!((c.look.step, c.solid), (0, 1.0));
        let w = sim.world.width();
        let left = (v.stop % w) as f32;
        assert!(c.foot.x > left + 3.0 && c.foot.x < left + 5.0);
        assert_eq!(c.foot.y.floor(), (v.stop / w) as f32);
        assert!(over(&sim, c.foot - vec2(0.0, 1.0)));
        assert!(!over(&sim, c.foot + vec2(0.0, 1.0)));
        let up = seen(&sim, 0.0, true).unwrap();
        assert!(up.look.crates.is_empty(), "they are in the air");
    }

    #[test]
    fn the_picked_crate_stays_and_fills_up() {
        let (cfg, mut sim) = parked();
        assert!(sim.pick_crate(1));
        let good = sim.trade.visit().unwrap().crates[1].good;
        let level = |sim: &SimState| seen(sim, 0.0, false).unwrap().look.crates.clone();
        assert_eq!(level(&sim), [(good, 0)]);
        let mut all = Vec::new();
        while sim.trade.visit().is_some_and(|v| v.parked(sim.tick)) {
            let now = level(&sim)[0].1;
            if all.last() != Some(&now) {
                all.push(now);
            }
            sim.step(&cfg);
        }
        assert_eq!(all, [0, 1, 2, 3]);
        assert_eq!(
            [1, 9, 10, 11, 20, 21, 30].map(|n| fill(n, 30)),
            [1, 1, 1, 2, 2, 3, 3]
        );
    }

    #[test]
    fn it_fades_in_and_out_and_its_wheels_turn_on_the_way() {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        while sim.trade.visit().is_none() {
            sim.step(&cfg);
        }
        let first = seen(&sim, 0.0, false).unwrap();
        assert!(first.solid < 0.2);
        let mut steps = std::collections::HashSet::new();
        while !sim.trade.visit().unwrap().parked(sim.tick) {
            sim.step(&cfg);
            let c = seen(&sim, 0.0, false).unwrap();
            assert!((0.0..=1.0).contains(&c.solid));
            steps.insert(c.look.step);
        }
        assert!(steps.len() >= 4, "{steps:?}");
        while sim.trade.visit().is_some() {
            let c = seen(&sim, 0.0, false).unwrap();
            sim.step(&cfg);
            if sim.trade.visit().is_none() {
                assert!(c.solid < 0.2, "gone at {}", c.solid);
            }
        }
    }

    #[test]
    fn the_trader_leads_waits_and_sits_by_the_fire() {
        let (cfg, mut sim) = parked();
        let t = seen(&sim, 0.0, false).unwrap().trader;
        assert_eq!((t.face, t.leg), (Facing::Front, 0));
        let mut walked = false;
        while !sim.trade.visit().unwrap().by_the_fire(sim.tick) {
            sim.step(&cfg);
            let t = seen(&sim, 0.0, false).unwrap().trader;
            walked |= t.walking;
        }
        assert!(walked);
        let w = sim.world.width();
        let t = seen(&sim, 0.0, false).unwrap().trader;
        let fire = vec2((sim.camp.tile % w) as f32, (sim.camp.tile / w) as f32);
        let to = fire + vec2(0.5, 0.85) - t.foot;
        let want = match (to.x.abs() > to.y.abs(), to.x > 0.0, to.y > 0.0) {
            (true, true, _) => Facing::Right,
            (true, false, _) => Facing::Left,
            (_, _, true) => Facing::Front,
            _ => Facing::Back,
        };
        assert_eq!(t.face, want, "turned to the fire");
        assert!(!t.walking);
    }

    #[test]
    fn a_carried_load_is_held_out_in_front() {
        let all = [Facing::Right, Facing::Left, Facing::Front].map(reach_out);
        assert_eq!(all, [6.0, -6.0, 0.0]);
    }

    #[test]
    fn the_lantern_hangs_from_the_cart_whichever_way_it_faces() {
        let (_, sim) = parked();
        let c = seen(&sim, 0.0, false).unwrap();
        let (at, reach) = light(&sim).unwrap();
        let back = if c.east { -1.0 } else { 1.0 };
        assert!((at.x - c.foot.x) * back > 2.5, "at its back");
        assert!(at.y < c.foot.y - 1.5 && reach > 1.0);
    }
}
