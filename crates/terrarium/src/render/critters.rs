//! The small animals in the world (W4): butterflies over the flowers, birds
//! that fly off when a villager comes close, dragonflies on the shore, crabs
//! on the sand, fish under the water, and at night fireflies and owls.
//!
//! Who lives where is a pure function of the land and the day; how they move
//! is a function of the time. Only birds remember anything: whether they are
//! up in the air. Drawing only: nothing here feeds the sim.

use std::f64::consts::PI;

use macroquad::prelude::*;
use terrarium_core::passage::Object;
use terrarium_core::time::{Season, daylight};
use terrarium_core::{Terrain, World};

use crate::art::canvas::Canvas;
use crate::art::critters::{self, Pose};
use crate::art::kit::{self, CRITTERS, Critter, O, Stage};
use crate::art::preview::Light;
use crate::art::year::Look;
use crate::camera::Camera;
use crate::render::clutter::{self, mix};
use crate::render::lod;
use crate::render::paint::{self, TILE_PX};

const TILE: f32 = TILE_PX as f32;

/// At most this many animals in one frame.
pub const BUDGET: usize = 200;
/// A villager this close, in tiles, sends a bird into the air...
pub const FLEE_TILES: f32 = 2.5;
/// ...and it only comes back once they are this far.
const CALM_TILES: f32 = 4.0;
/// Seconds to fly off, and to come back.
const OFF_S: f32 = 1.3;
const BACK_S: f32 = 1.8;
/// Where a bird is out of sight, in texels from its home.
const FLIGHT: (f32, f32) = (84.0, 60.0);
/// How far up its tree an owl sits, in texels.
const PERCH: f32 = 14.0;

/// The land and the hour the animals live in.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub world: &'a World,
    pub camp: u32,
    /// One flag per tile: worn paths, where no flowers grow.
    pub paths: &'a [bool],
    pub season: Season,
    /// The day, for the flowers.
    pub look: Look,
    /// Days since 1970, turning at midnight.
    pub day: i64,
    pub minute: u32,
}

/// Where one animal lives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Home {
    pub who: Critter,
    pub look: u8,
    /// Its own number: no two are alike.
    pub seed: u32,
    pub tile: u32,
    /// In world texels.
    pub at: (f32, f32),
    /// How much of it is out at this hour: 0 asleep, 1 about.
    pub out: f32,
}

/// The land is cut into areas this many tiles a side. `chance` in a
/// thousand of them have up to `flock` of a kind, if one of `tries` tiles
/// suits it (and is near town, for those that keep to it).
struct Habits {
    who: Critter,
    area: i32,
    chance: u32,
    tries: u32,
    flock: u32,
    town: bool,
}

const fn habits(who: Critter, area: i32, chance: u32, tries: u32, flock: u32) -> Habits {
    Habits {
        who,
        area,
        chance,
        tries,
        flock,
        town: false,
    }
}

/// Every kind of animal, and how thickly it lives. Birds come twice: some
/// all over the land, and more about town, where the people are.
const KINDS: [Habits; 8] = [
    habits(Critter::Butterfly, 8, 900, 16, 2),
    habits(Critter::Bird, 16, 160, 4, 2),
    Habits {
        town: true,
        ..habits(Critter::Bird, 12, 300, 6, 2)
    },
    habits(Critter::Fish, 10, 500, 3, 2),
    habits(Critter::Dragonfly, 10, 700, 8, 2),
    habits(Critter::Firefly, 12, 600, 3, 3),
    habits(Critter::Crab, 9, 700, 6, 2),
    habits(Critter::Owl, 18, 450, 12, 1),
];

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// How much of an animal is out at this hour. They come and go one by one.
fn about(who: Critter, season: Season, minute: u32, seed: u32) -> f32 {
    let day = kit::critter_awake(who, season, Light::Day);
    let night = kit::critter_awake(who, season, Light::Night);
    let lit = daylight(minute) as f32 / 1000.0;
    let own = 0.3 * (mix(seed ^ 0xd05c) % 1000) as f32 / 1000.0;
    match (day, night) {
        (true, true) => 1.0,
        (true, false) => smooth((lit - 0.3 - own) / 0.3),
        (false, true) => smooth((0.6 - own - lit) / 0.3),
        (false, false) => 0.0,
    }
}

/// Which day's homes an animal keeps: new ones every day, changed while it
/// sleeps. Fish never sleep, so they stay.
fn house_day(who: Critter, day: i64, minute: u32) -> u32 {
    match who {
        Critter::Fish => 0,
        Critter::Firefly | Critter::Owl => (day + i64::from(minute >= 12 * 60)) as u32,
        _ => day as u32,
    }
}

/// Where on tile (`x`, `y`) an animal of this kind could live, in texels.
fn spot(s: &Scene, who: Critter, x: i32, y: i32, r: u32) -> Option<(f32, f32)> {
    let w = s.world;
    let tile = |dx: i32, dy: i32| {
        let (a, b) = (x + dx, y + dy);
        let inside = a >= 0 && b >= 0 && a < w.width() as i32 && b < w.height() as i32;
        inside.then(|| w.idx(a as u32, b as u32))
    };
    let i = tile(0, 0).filter(|&i| w.is_known(i))?;
    let wet = |i: usize| {
        matches!(
            w.terrain_at(i),
            Terrain::ShallowWater | Terrain::DeepWater | Terrain::River
        )
    };
    let open = |i: usize| w.object_at(i).is_none() && !w.decor_at(i);
    let (cx, cy) = w.xy(s.camp as usize);
    let off_camp = (x - cx as i32).abs().max((y - cy as i32).abs()) > 2;
    let land = w.terrain_at(i);
    let jitter = |salt: u32| (mix(r ^ salt) % 9) as f32 - 4.0;
    let mid = (x as f32 * TILE + 8.0, y as f32 * TILE + 8.0);
    let here = (mid.0 + jitter(1), mid.1 + jitter(2));
    match who {
        Critter::Butterfly => {
            let town = Some(s.camp);
            let f = clutter::flower_at(w, s.paths, town, s.look, i as u32)?;
            Some((f.0 as f32, f.1 as f32 - 10.0))
        }
        Critter::Bird => {
            let grass = matches!(land, Terrain::Grass | Terrain::Hills | Terrain::Farmland);
            (grass && open(i) && off_camp).then_some(here)
        }
        Critter::Dragonfly => {
            let shore = wet(i) && w.neighbors4(i).any(|n| !wet(n));
            shore.then_some(here)
        }
        Critter::Crab => {
            let sand = |n: usize| w.terrain_at(n) == Terrain::Sand && open(n);
            let room = (-1..=1).all(|dx| tile(dx, 0).is_some_and(sand));
            (room && off_camp).then_some((mid.0, here.1))
        }
        Critter::Fish => {
            let deep = |dx| (-1..=1).all(|dy| tile(dx, dy).is_some_and(wet));
            (-2..=2).all(deep).then_some((mid.0, here.1))
        }
        Critter::Firefly => {
            let green = matches!(land, Terrain::Grass | Terrain::Forest);
            let built = w.object_at(i) == Some(Object::Structure);
            (green && !built).then_some(here)
        }
        Critter::Owl => {
            let tree = paint::stand_at(w, Some(s.camp), x, y)?;
            let tall = tree.stage == Stage::Full;
            tall.then_some((tree.foot.0 as f32, tree.foot.1 as f32 - PERCH))
        }
    }
}

/// Fill `out` with everyone who lives on tiles `from..=to` and is about.
/// Homes belong to the land, not to the window: they are the same whatever
/// part of it is asked for.
pub fn homes(s: &Scene, from: (i32, i32), to: (i32, i32), out: &mut Vec<Home>) {
    out.clear();
    let (ox, oy) = s.world.origin();
    let (ox, oy) = (ox as i32, oy as i32);
    let (cx, cy) = s.world.xy(s.camp as usize);
    let in_town = |x: i32, y: i32| {
        let r = clutter::TOWN_RADIUS as i32;
        (x - cx as i32).abs() <= r && (y - cy as i32).abs() <= r
    };
    for (k, h) in KINDS.iter().enumerate() {
        let who = h.who;
        // Nobody is looked for who sleeps through this hour altogether.
        if about(who, s.season, s.minute, 0) == 0.0 && !dusk(s.minute) {
            continue;
        }
        let day = house_day(who, s.day, s.minute);
        // A flock can spill two tiles over its area's edge.
        let area = |v: i32, o: i32| (v - o).div_euclid(h.area);
        for ay in area(from.1 - 2, oy)..=area(to.1 + 2, oy) {
            for ax in area(from.0 - 2, ox)..=area(to.0 + 2, ox) {
                let r = mix(mix(mix(ax as u32 ^ 0x5eed) ^ ay as u32) ^ (day << 3) ^ k as u32);
                if r % 1000 >= h.chance {
                    continue;
                }
                let first = (0..h.tries).find_map(|n| {
                    let q = mix(r ^ ((n + 1) << 8));
                    let x = ax * h.area + ox + (q % h.area as u32) as i32;
                    let y = ay * h.area + oy + ((q >> 12) % h.area as u32) as i32;
                    let near = !h.town || in_town(x, y);
                    spot(s, who, x, y, q).filter(|_| near).map(|_| (x, y))
                });
                let Some((x, y)) = first else { continue };
                for n in 0..1 + (r >> 16) % h.flock {
                    let seed = mix(r ^ 0xf10c ^ n);
                    let step = |salt: u32| (mix(seed ^ salt) % 5) as i32 - 2;
                    let (x, y) = if n == 0 {
                        (x, y)
                    } else {
                        (x + step(3), y + step(4))
                    };
                    let inside = (from.0..=to.0).contains(&x) && (from.1..=to.1).contains(&y);
                    let awake = about(who, s.season, s.minute, seed);
                    if !inside || awake <= 0.0 {
                        continue;
                    }
                    let Some(at) = spot(s, who, x, y, seed) else {
                        continue;
                    };
                    out.push(Home {
                        who,
                        look: (mix(seed ^ 5) % u32::from(critters::looks(who))) as u8,
                        seed,
                        tile: s.world.idx(x as u32, y as u32) as u32,
                        at,
                        out: awake,
                    });
                }
            }
        }
    }
}

/// Between day and night, when both the day's and the night's are about.
fn dusk(minute: u32) -> bool {
    (1..1000).contains(&daylight(minute))
}

/// An animal as it is this moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub who: Critter,
    pub look: u8,
    pub pose: Pose,
    pub seed: u32,
    /// Its foot (its middle, for what flies), in world texels.
    pub at: (f32, f32),
    /// Where it stands among the trees and the villagers, in texels.
    pub base: f32,
    pub left: bool,
    pub alpha: f32,
    /// How far above its shadow it is.
    pub lift: f32,
    /// An owl saying its word.
    pub calls: bool,
}

/// When an animal is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layer {
    Water,
    /// Among the trees and the villagers, by depth.
    Ground,
    Air,
    /// Over the night's dark.
    Light,
}

impl Shown {
    fn layer(&self) -> Layer {
        match (self.who, self.pose) {
            (Critter::Fish, _) => Layer::Water,
            (Critter::Firefly, _) => Layer::Light,
            (Critter::Crab | Critter::Owl, _) => Layer::Ground,
            (Critter::Bird, Pose::Rest | Pose::Busy) => Layer::Ground,
            _ => Layer::Air,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Wing {
    Home,
    Off,
    /// Out of sight, for this many more calm seconds.
    Gone(f32),
    Back,
}

/// What a bird remembers.
#[derive(Clone, Copy, Debug)]
struct Flight {
    seed: u32,
    wing: Wing,
    /// How far along the way out: 0 at home, 1 out of sight.
    away: f32,
    dir: (f32, f32),
    seen: bool,
}

impl Flight {
    /// `near` is the closest villager, as seen from the bird's home, in
    /// tiles.
    fn step(&mut self, near: Option<Vec2>, dt: f32) {
        let d = near.map_or(f32::MAX, |v| v.length());
        let rest = 2.0 + (self.seed % 5) as f32;
        match self.wing {
            Wing::Home if d < FLEE_TILES => {
                let v = near.unwrap_or_default();
                let own = if self.seed & 1 == 0 { 1.0 } else { -1.0 };
                let v = if d > 0.05 { -v / d } else { vec2(own, 0.0) };
                // Mostly sideways: a bird is drawn from the side.
                let x = if v.x.abs() < 0.35 { 0.35 * own } else { v.x };
                self.dir = (x, v.y * 0.5);
                self.wing = Wing::Off;
            }
            Wing::Home => {}
            Wing::Off => {
                self.away = (self.away + dt / OFF_S).min(1.0);
                if self.away >= 1.0 {
                    self.wing = Wing::Gone(rest);
                }
            }
            Wing::Gone(_) if d < CALM_TILES => self.wing = Wing::Gone(rest),
            Wing::Gone(left) if left > 0.0 => self.wing = Wing::Gone(left - dt),
            Wing::Gone(_) => self.wing = Wing::Back,
            Wing::Back if d < FLEE_TILES => self.wing = Wing::Off,
            Wing::Back => {
                self.away = (self.away - dt / BACK_S).max(0.0);
                if self.away <= 0.0 {
                    self.wing = Wing::Home;
                }
            }
        }
    }
}

/// Every way of moving repeats after this many seconds, so the time can be
/// kept small enough for an `f32` however long the game runs.
const LOOP_S: f64 = 20.0 * PI;

/// The share of a cycle that has passed, for a cycle of `rate` a second.
fn cycle(t: f64, rate: f64, seed: u32) -> f32 {
    let own = f64::from(mix(seed ^ 9) % 1000) / 1000.0;
    (t * rate + own).rem_euclid(1.0) as f32
}

/// One of the two halves of a wing beat, a step, or a stroke.
fn beat(t: f64, per_second: f64, seed: u32) -> Pose {
    if cycle(t, per_second / 2.0, seed) < 0.5 {
        Pose::Up
    } else {
        Pose::Down
    }
}

/// Whether an owl is calling: a moment every minute or so.
fn calls(seed: u32, t: f64) -> bool {
    let every = 45.0 + f64::from(mix(seed ^ 0xca11) % 30);
    f64::from(cycle(t, 1.0 / every, seed)) * every < 3.0
}

/// How bright a firefly is, 0.2 to 1: mostly lit, dark only a moment.
fn flicker(t: f64, seed: u32) -> f32 {
    0.6 + 0.4 * (cycle(t, 0.37, seed) * std::f32::consts::TAU).sin()
}

/// How much of the animals shows at this zoom: none from far, where they
/// would only be specks.
pub fn presence(scale: f32) -> f32 {
    smooth((scale - lod::CLOSE_FROM) / 3.0)
}

fn show(h: &Home, flight: Option<&Flight>, t: f64) -> Option<Shown> {
    let now = t.rem_euclid(LOOP_S);
    let pos = |later: f64| kit::critter_pos(h.who, h.at, h.seed, (now + later) as f32);
    let p = pos(0.0);
    let mut s = Shown {
        who: h.who,
        look: h.look,
        pose: Pose::Rest,
        seed: h.seed,
        at: p,
        base: p.1,
        left: pos(0.1).0 < p.0,
        alpha: h.out,
        lift: 0.0,
        calls: false,
    };
    match h.who {
        Critter::Butterfly => {
            s.pose = beat(t, 6.0, h.seed);
            s.lift = 10.0;
        }
        Critter::Dragonfly => {
            s.pose = beat(t, 14.0, h.seed);
            s.lift = 10.0;
        }
        Critter::Fish => s.pose = beat(t, 3.0, h.seed),
        Critter::Firefly => {
            s.pose = if flicker(t, h.seed) > 0.3 {
                Pose::Up
            } else {
                Pose::Down
            };
            s.left = false;
        }
        Critter::Crab => {
            let moved = (pos(0.2).0 - p.0).abs() > 0.4;
            s.pose = match (moved, h.seed % 3) {
                (true, _) => beat(t, 7.0, h.seed),
                (false, 0) => Pose::Busy,
                _ => Pose::Rest,
            };
            s.left = false;
        }
        Critter::Owl => {
            s.calls = calls(h.seed, t) && h.out > 0.9;
            s.pose = match cycle(t, 0.2, h.seed) {
                _ if s.calls => Pose::Rest,
                c if c < 0.04 => Pose::Busy,
                c if c > 0.7 => Pose::Up,
                _ => Pose::Rest,
            };
            let foot = (h.at.0, h.at.1 + PERCH);
            let (x, y) = ((foot.0 / TILE) as i32, (foot.1 / TILE) as i32);
            // It rides its tree's crown in the wind.
            s.at.0 += kit::canopy_sway(x, y, t as f32) as f32;
            s.base = foot.1 + 0.5;
            s.left = false;
        }
        Critter::Bird => {
            let f = flight?;
            if f.away >= 1.0 {
                return None;
            }
            s.left = h.seed & 1 == 1;
            if f.away > 0.0 {
                let e = smooth(f.away);
                s.at.0 += f.dir.0 * FLIGHT.0 * e;
                s.at.1 += (f.dir.1 * FLIGHT.0 - FLIGHT.1) * e;
                s.lift = FLIGHT.1 * e;
                // Beak first, out and home.
                s.left = (f.dir.0 < 0.0) == (f.wing != Wing::Back);
                s.alpha *= 1.0 - smooth((f.away - 0.5) / 0.5);
                s.pose = beat(t, 9.0, h.seed);
            } else if cycle(t, 0.7, h.seed) < 0.35 {
                s.pose = Pose::Busy;
            }
        }
    }
    Some(s)
}

/// Everyone in view.
#[derive(Default)]
pub struct Critters {
    homes: Vec<Home>,
    people: Vec<Vec2>,
    flights: Vec<Flight>,
    shown: Vec<Shown>,
    sprites: Sprites,
}

impl Critters {
    /// Everyone in `view` (its corners, in tiles) at `t` seconds, `dt` after
    /// the last time. `people` are the villagers' feet, in tiles.
    pub fn update(
        &mut self,
        s: &Scene,
        view: (Vec2, Vec2),
        people: impl IntoIterator<Item = Vec2>,
        t: f64,
        dt: f32,
    ) {
        // Fliers stray from home; none may pop in at the edge.
        const MARGIN: i32 = 6;
        let (w, h) = (s.world.width() as i32, s.world.height() as i32);
        let low = |v: f32| (v.floor() as i32 - MARGIN).max(0);
        let high = |v: f32, end: i32| (v.ceil() as i32 + MARGIN).min(end - 1);
        let from = (low(view.0.x), low(view.0.y));
        let to = (high(view.1.x, w), high(view.1.y, h));
        homes(s, from, to, &mut self.homes);
        self.people.clear();
        self.people.extend(people);
        self.shown.clear();
        for f in &mut self.flights {
            f.seen = false;
        }
        let dt = dt.clamp(0.0, 0.25);
        for h in self.homes.iter().take(BUDGET) {
            let k = (h.who == Critter::Bird).then(|| {
                let home = vec2(h.at.0, h.at.1) / TILE;
                let near = self.people.iter().map(|&p| p - home);
                let near = near.min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
                let known = self.flights.iter().position(|f| f.seed == h.seed);
                let k = known.unwrap_or_else(|| {
                    let gone = near.is_some_and(|v| v.length() < FLEE_TILES);
                    self.flights.push(Flight {
                        seed: h.seed,
                        wing: if gone { Wing::Gone(0.0) } else { Wing::Home },
                        away: if gone { 1.0 } else { 0.0 },
                        dir: (if h.seed & 1 == 0 { 1.0 } else { -1.0 }, 0.0),
                        seen: true,
                    });
                    self.flights.len() - 1
                });
                self.flights[k].seen = true;
                self.flights[k].step(near, dt);
                k
            });
            let flight = k.map(|k| &self.flights[k]);
            self.shown.extend(show(h, flight, t));
        }
        self.flights.retain(|f| f.seen);
    }

    /// Nobody, at zooms that show none.
    pub fn clear(&mut self) {
        self.shown.clear();
        self.flights.clear();
    }

    /// What stands among the trees and the villagers: its number for
    /// [`Self::draw_one`], and its foot and depth in tiles.
    pub fn standing(&self) -> impl Iterator<Item = (usize, f32, f32)> + '_ {
        let all = self.shown.iter().enumerate();
        all.filter(|(_, b)| b.layer() == Layer::Ground)
            .map(|(i, b)| (i, b.at.0 / TILE, b.base / TILE))
    }

    pub fn shown(&self) -> &[Shown] {
        &self.shown
    }

    /// The memory the lists take, to see that it settles.
    #[cfg(test)]
    fn room(&self) -> [usize; 4] {
        [
            self.homes.capacity(),
            self.people.capacity(),
            self.flights.capacity(),
            self.shown.capacity(),
        ]
    }

    /// Bake the pictures, once per season.
    pub fn prepare(&mut self, season: Season) {
        self.sprites.prepare(season);
    }

    /// The fish, right over the water.
    pub fn draw_water(&self, cam: &Camera, screen: Vec2) {
        for b in self.on(Layer::Water) {
            self.sprites.draw(b, 0.5, cam, screen);
        }
    }

    /// One of [`Self::standing`].
    pub fn draw_one(&self, i: usize, cam: &Camera, screen: Vec2) {
        let Some(b) = self.shown.get(i) else { return };
        match b.who {
            Critter::Bird => shadow(b, 4.0, 0.25, cam, screen),
            Critter::Crab => shadow(b, 6.0, 0.25, cam, screen),
            _ => {}
        }
        self.sprites.draw(b, 1.0, cam, screen);
    }

    /// Whoever is in the air.
    pub fn draw_air(&self, cam: &Camera, screen: Vec2) {
        for b in self.on(Layer::Air) {
            shadow(b, 3.0, 0.16, cam, screen);
        }
        for b in self.on(Layer::Air) {
            self.sprites.draw(b, 1.0, cam, screen);
        }
    }

    /// Fireflies, owls' eyes, and what owls say, over the night's dark.
    pub fn draw_lights(&self, cam: &Camera, screen: Vec2, t: f64) {
        let see = presence(cam.scale);
        for b in self.on(Layer::Light) {
            let on = flicker(t, b.seed);
            glow(b.at, 7.0, 0.7 * on * b.alpha * see, cam, screen);
            self.sprites.draw(b, 1.0, cam, screen);
        }
        for b in self.shown.iter().filter(|b| b.who == Critter::Owl) {
            let eyes = (b.at.0, b.at.1 - 7.0);
            glow(eyes, 5.0, 0.16 * b.alpha * see, cam, screen);
            if b.calls {
                self.sprites.draw_call(b, cam, screen);
            }
        }
    }

    fn on(&self, layer: Layer) -> impl Iterator<Item = &Shown> {
        self.shown.iter().filter(move |b| b.layer() == layer)
    }
}

fn to_screen(at: (f32, f32), cam: &Camera, screen: Vec2) -> Vec2 {
    cam.world_to_screen(vec2(at.0, at.1) / TILE, screen)
}

fn shadow(b: &Shown, half: f32, strength: f32, cam: &Camera, screen: Vec2) {
    let texel = cam.scale / TILE;
    let p = to_screen((b.at.0, b.at.1 + b.lift), cam, screen);
    let a = strength * b.alpha * presence(cam.scale);
    let ink = Color::from_rgba(O[0], O[1], O[2], (255.0 * a) as u8);
    draw_ellipse(p.x, p.y, half * texel, 1.3 * texel, 0.0, ink);
}

/// A soft yellow light, `reach` texels wide to each side.
fn glow(at: (f32, f32), reach: f32, strength: f32, cam: &Camera, screen: Vec2) {
    const RINGS: u32 = 5;
    let p = to_screen(at, cam, screen);
    let r = reach * cam.scale / TILE;
    let c = Color::new(1.0, 0.89, 0.35, strength / RINGS as f32);
    for i in 1..=RINGS {
        draw_circle(p.x, p.y, r * i as f32 / RINGS as f32, c);
    }
}

/// Where a picture is in the atlas: its left edge, size, and foot.
#[derive(Clone, Copy)]
struct Slot {
    left: f32,
    size: Vec2,
    foot: (i32, i32),
}

/// The animals' pictures in one texture.
#[derive(Default)]
struct Sprites {
    season: Option<Season>,
    atlas: Option<Texture2D>,
    slots: Vec<(Critter, u8, Pose, Slot)>,
    call: Option<Slot>,
}

impl Sprites {
    fn prepare(&mut self, season: Season) {
        if self.season == Some(season) {
            return;
        }
        let mut arts = Vec::new();
        for who in CRITTERS {
            for look in 0..critters::looks(who) {
                for &pose in critters::poses(who) {
                    arts.push((who, look, pose, critters::art(who, look, pose, season)));
                }
            }
        }
        let hoo = critters::hoo();
        let w: i32 = arts.iter().map(|a| a.3.canvas.w + 1).sum::<i32>() + hoo.w;
        let h = arts.iter().map(|a| a.3.canvas.h).max().unwrap_or(1);
        let mut sheet = Canvas::new(w, h.max(hoo.h));
        let mut x = 0;
        let slot = |c: &Canvas, x: i32, foot| Slot {
            left: x as f32,
            size: vec2(c.w as f32, c.h as f32),
            foot,
        };
        self.slots.clear();
        for (who, look, pose, a) in &arts {
            sheet.draw(&a.canvas, x, 0);
            self.slots
                .push((*who, *look, *pose, slot(&a.canvas, x, a.foot)));
            x += a.canvas.w + 1;
        }
        sheet.draw(&hoo, x, 0);
        self.call = Some(slot(&hoo, x, (hoo.w / 2, hoo.h)));
        let tex = Texture2D::from_rgba8(sheet.w as u16, sheet.h as u16, &sheet.rgba());
        tex.set_filter(FilterMode::Nearest);
        self.atlas = Some(tex);
        self.season = Some(season);
    }

    fn draw(&self, b: &Shown, strength: f32, cam: &Camera, screen: Vec2) {
        let mut all = self.slots.iter();
        if let Some((.., slot)) = all.find(|s| (s.0, s.1, s.2) == (b.who, b.look, b.pose)) {
            self.put(slot, b.at, b.left, strength * b.alpha, cam, screen);
        }
    }

    fn draw_call(&self, b: &Shown, cam: &Camera, screen: Vec2) {
        if let Some(slot) = &self.call {
            let over = (b.at.0, b.at.1 - 12.0);
            self.put(slot, over, false, b.alpha, cam, screen);
        }
    }

    fn put(&self, s: &Slot, at: (f32, f32), left: bool, a: f32, cam: &Camera, screen: Vec2) {
        let Some(atlas) = &self.atlas else { return };
        let fx = if left {
            s.size.x as i32 - 1 - s.foot.0
        } else {
            s.foot.0
        };
        let corner = (at.0 - fx as f32, at.1 - s.foot.1 as f32);
        let p = cam.on_pixel(vec2(corner.0, corner.1) / TILE, screen);
        let size = s.size * cam.scale / TILE;
        if p.x > screen.x || p.y > screen.y || p.x + size.x < 0.0 || p.y + size.y < 0.0 {
            return;
        }
        draw_texture_ex(
            atlas,
            p.x,
            p.y,
            Color::new(1.0, 1.0, 1.0, a * presence(cam.scale)),
            DrawTextureParams {
                dest_size: Some(size),
                source: Some(Rect::new(s.left, 0.0, s.size.x, s.size.y)),
                flip_x: left,
                ..Default::default()
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::critters::Pose;
    use crate::art::kit::{CRITTERS, Critter, SEASONS, Stage};
    use crate::render::{clutter, lod, paint};
    use macroquad::math::{Vec2, vec2};
    use std::collections::HashSet;
    use terrarium_core::passage::Object;
    use terrarium_core::time::Season;
    use terrarium_core::worldgen::generate;
    use terrarium_core::{SimConfig, SimState, Terrain, World};

    const NOON: u32 = 12 * 60;
    const MIDNIGHT: u32 = 0;

    fn land() -> (World, u32) {
        let w = generate(3, &SimConfig::embedded().unwrap().worldgen).unwrap();
        let camp = (0..w.len())
            .step_by(53)
            .filter(|&i| w.terrain_at(i) == Terrain::Grass)
            .max_by_key(|&i| {
                let (x, y) = w.xy(i);
                (y.saturating_sub(8)..(y + 9).min(w.height()))
                    .flat_map(|b| {
                        (x.saturating_sub(8)..(x + 9).min(w.width())).map(move |a| (a, b))
                    })
                    .filter(|&(a, b)| w.terrain(a, b) == Terrain::Grass)
                    .count()
            })
            .unwrap() as u32;
        (w, camp)
    }

    fn scene(world: &World, camp: u32, season: Season, minute: u32) -> Scene<'_> {
        Scene {
            world,
            camp,
            paths: &[],
            season,
            look: season.into(),
            day: 20_000,
            minute,
        }
    }

    fn within(s: &Scene, from: (i32, i32), to: (i32, i32)) -> Vec<Home> {
        let mut v = Vec::new();
        homes(s, from, to, &mut v);
        v
    }

    fn everyone(s: &Scene) -> Vec<Home> {
        let to = (s.world.width() as i32 - 1, s.world.height() as i32 - 1);
        within(s, (0, 0), to)
    }

    fn who(v: &[Home]) -> Vec<Critter> {
        CRITTERS
            .into_iter()
            .filter(|&c| v.iter().any(|h| h.who == c))
            .collect()
    }

    fn view(s: &Scene) -> (Vec2, Vec2) {
        let (x, y) = s.world.xy(s.camp as usize);
        let mid = vec2(x as f32, y as f32);
        (mid - vec2(48.0, 27.0), mid + vec2(48.0, 27.0))
    }

    #[test]
    fn who_is_about_follows_the_season_and_the_hour() {
        use Critter::*;
        let (w, camp) = land();
        let at = |season, minute| who(&everyone(&scene(&w, camp, season, minute)));
        for warm in [Season::Spring, Season::Summer] {
            assert_eq!(at(warm, NOON), [Butterfly, Bird, Fish, Dragonfly, Crab]);
        }
        assert_eq!(at(Season::Summer, MIDNIGHT), [Fish, Firefly, Owl]);
        assert_eq!(at(Season::Autumn, NOON), [Bird, Fish, Crab]);
        assert_eq!(at(Season::Winter, NOON), [Bird, Fish]);
        assert_eq!(at(Season::Winter, MIDNIGHT), [Fish, Owl]);
    }

    #[test]
    fn everyone_lives_where_they_belong() {
        let (w, camp) = land();
        let wet = |i: usize| {
            matches!(
                w.terrain_at(i),
                Terrain::ShallowWater | Terrain::DeepWater | Terrain::River
            )
        };
        for (season, minute) in [(Season::Summer, NOON), (Season::Summer, MIDNIGHT)] {
            for h in everyone(&scene(&w, camp, season, minute)) {
                let i = h.tile as usize;
                let (x, y) = w.xy(i);
                let near = |dx: i32, dy: i32| {
                    let (a, b) = (x as i32 + dx, y as i32 + dy);
                    w.idx(a as u32, b as u32)
                };
                let t = w.terrain_at(i);
                match h.who {
                    Critter::Butterfly => {
                        let f = clutter::flower_at(&w, &[], Some(camp), season, h.tile);
                        assert!(f.is_some(), "{h:?} without a flower");
                    }
                    Critter::Bird => {
                        let ground = [Terrain::Grass, Terrain::Hills, Terrain::Farmland];
                        assert!(ground.contains(&t), "{h:?} {t:?}");
                        assert_eq!(w.object_at(i), None, "{h:?}");
                    }
                    Critter::Dragonfly => {
                        assert!(wet(i) && w.neighbors4(i).any(|n| !wet(n)), "{h:?}");
                    }
                    Critter::Crab => {
                        for dx in -1..=1 {
                            let n = near(dx, 0);
                            assert_eq!(w.terrain_at(n), Terrain::Sand, "{h:?}");
                            assert_eq!(w.object_at(n), None, "{h:?}");
                        }
                    }
                    Critter::Fish => {
                        for (dx, dy) in (-2..=2).flat_map(|a| (-1..=1).map(move |b| (a, b))) {
                            assert!(wet(near(dx, dy)), "{h:?} swims ashore");
                        }
                    }
                    Critter::Firefly => {
                        assert!(matches!(t, Terrain::Grass | Terrain::Forest), "{h:?} {t:?}");
                    }
                    Critter::Owl => {
                        assert_eq!(w.object_at(i), Some(Object::Tree), "{h:?}");
                        let tree = paint::stand_at(&w, Some(camp), x as i32, y as i32).unwrap();
                        assert_eq!(tree.stage, Stage::Full, "{h:?} on a stump");
                    }
                }
            }
        }
    }

    /// Looking elsewhere, or at less, moves nobody.
    #[test]
    fn homes_stay_put_whatever_is_in_view() {
        let (w, camp) = land();
        for minute in [NOON, MIDNIGHT] {
            let s = scene(&w, camp, Season::Summer, minute);
            let all = everyone(&s);
            let (cx, cy) = w.xy(camp as usize);
            for k in 0..12 {
                let from = (cx as i32 - 20 + k * 3, cy as i32 - 12 + k);
                let to = (from.0 + 40, from.1 + 22);
                let inside = |h: &&Home| {
                    let (x, y) = w.xy(h.tile as usize);
                    let (x, y) = (x as i32, y as i32);
                    (from.0..=to.0).contains(&x) && (from.1..=to.1).contains(&y)
                };
                let due: HashSet<u32> = all.iter().filter(inside).map(|h| h.seed).collect();
                let got = within(&s, from, to);
                assert_eq!(got.len(), due.len());
                assert!(got.iter().all(|h| due.contains(&h.seed)));
            }
        }
    }

    /// New places every day, changed while they are asleep.
    #[test]
    fn the_animals_move_house_overnight_and_never_while_they_are_out() {
        let (w, camp) = land();
        let at = |day, minute, c| -> HashSet<u32> {
            let mut s = scene(&w, camp, Season::Summer, minute);
            s.day = day;
            let all = everyone(&s);
            all.iter().filter(|h| h.who == c).map(|h| h.seed).collect()
        };
        assert_ne!(at(7, NOON, Critter::Bird), at(8, NOON, Critter::Bird));
        assert_ne!(at(7, 1400, Critter::Owl), at(8, 1400, Critter::Owl));
        let late = at(7, 1439, Critter::Owl);
        assert!(!late.is_empty());
        assert_eq!(late, at(8, 0, Critter::Owl), "midnight moves no owl");
        assert_eq!(at(7, 1439, Critter::Fish), at(8, 0, Critter::Fish));
    }

    #[test]
    fn nobody_is_seen_in_the_fog() {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        assert!(sim.world.has_unknown(), "no fog to test with");
        let mut seen = 0;
        for minute in [NOON, MIDNIGHT] {
            for h in everyone(&scene(&sim.world, sim.camp.tile, Season::Summer, minute)) {
                assert!(sim.world.is_known(h.tile as usize), "{h:?}");
                seen += 1;
            }
        }
        assert!(seen > 10, "{seen}");
    }

    /// The player found them everywhere: a few on the screen is enough.
    #[test]
    fn birds_never_crowd_the_screen() {
        let (w, camp) = land();
        let (cx, cy) = w.xy(camp as usize);
        let (cx, cy) = (cx as i32, cy as i32);
        for (scale, most) in [(12, 16), (24, 9), (48, 6)] {
            let (hw, hh) = (960 / scale, 540 / scale);
            let mut all = 0;
            for day in 20_000..20_020 {
                let s = Scene {
                    day,
                    ..scene(&w, camp, Season::Winter, NOON)
                };
                let seen = within(&s, (cx - hw, cy - hh), (cx + hw, cy + hh));
                all += seen.iter().filter(|h| h.who == Critter::Bird).count();
            }
            assert!(all <= 20 * most, "{} a day at {scale}", all / 20);
            assert!(all >= 20, "hardly any at {scale}");
        }
    }

    /// Like the flowers, the birds keep close to the people.
    #[test]
    fn birds_are_thickest_around_town() {
        let (w, camp) = land();
        let (cx, cy) = w.xy(camp as usize);
        let near = |h: &Home| {
            let (x, y) = w.xy(h.tile as usize);
            x.abs_diff(cx).max(y.abs_diff(cy)) <= clutter::TOWN_RADIUS
        };
        const DAYS: i64 = 40;
        let (mut close, mut rest) = (0.0, 0.0);
        for day in 0..DAYS {
            let s = Scene {
                day,
                ..scene(&w, camp, Season::Winter, NOON)
            };
            for h in everyone(&s).iter().filter(|h| h.who == Critter::Bird) {
                *(if near(h) { &mut close } else { &mut rest }) += 1.0 / DAYS as f64;
            }
        }
        let side = f64::from(2 * clutter::TOWN_RADIUS + 1);
        let (town, land) = (side * side, w.len() as f64 - side * side);
        assert!((1.0..=6.0).contains(&close), "{close} birds about town");
        assert!(
            close / town > 3.0 * rest / land,
            "{close} near, {rest} elsewhere"
        );
    }

    #[test]
    fn there_is_life_in_view_but_never_a_crowd() {
        let (w, camp) = land();
        let (cx, cy) = w.xy(camp as usize);
        let window = |scale: i32| {
            let (hw, hh) = (960 / scale, 540 / scale);
            let (cx, cy) = (cx as i32, cy as i32);
            ((cx - hw, cy - hh), (cx + hw, cy + hh))
        };
        for season in SEASONS {
            for minute in [NOON, MIDNIGHT] {
                let s = scene(&w, camp, season, minute);
                let (from, to) = window(12);
                let n = within(&s, from, to).len();
                assert!(n <= BUDGET / 2, "{season:?} {minute}: {n} from far");
                let (from, to) = window(40);
                let n = within(&s, from, to).len();
                assert!(n <= 30, "{season:?} {minute}: {n} close up");
                if season == Season::Summer {
                    assert!(n >= 4, "{season:?} {minute}: {n} close up");
                }
            }
        }
        let mut c = Critters::default();
        let s = scene(&w, camp, Season::Summer, NOON);
        c.update(&s, (Vec2::ZERO, vec2(1e4, 1e4)), [], 1.0, 0.02);
        assert!(c.shown().len() <= BUDGET);
    }

    /// The animals of one kind, after running for `secs` with someone at
    /// `person`.
    fn run(c: &mut Critters, s: &Scene, person: Vec2, from: f64, secs: f64) {
        let mut t = from;
        while t < from + secs {
            c.update(s, view(s), [person], t, 1.0 / 60.0);
            t += 1.0 / 60.0;
        }
    }

    fn bird(c: &Critters, seed: u32) -> Option<Shown> {
        c.shown().iter().copied().find(|b| b.seed == seed)
    }

    #[test]
    fn birds_fly_off_when_a_villager_comes_close_and_come_back_later() {
        let (w, camp) = land();
        let s = scene(&w, camp, Season::Summer, NOON);
        let mut c = Critters::default();
        let away = vec2(-100.0, -100.0);
        run(&mut c, &s, away, 0.0, 0.1);
        let b = *c.shown().iter().find(|b| b.who == Critter::Bird).unwrap();
        assert!(matches!(b.pose, Pose::Rest | Pose::Busy));
        let home = vec2(b.at.0, b.at.1) / 16.0;

        run(&mut c, &s, home + vec2(FLEE_TILES + 1.0, 0.0), 0.1, 1.0);
        let calm = bird(&c, b.seed).unwrap();
        assert!(matches!(calm.pose, Pose::Rest | Pose::Busy), "{calm:?}");

        run(&mut c, &s, home + vec2(FLEE_TILES - 1.0, 0.0), 1.1, 0.4);
        let off = bird(&c, b.seed).unwrap();
        assert!(matches!(off.pose, Pose::Up | Pose::Down), "{off:?}");
        assert!(
            off.at.0 < b.at.0 - 8.0 && off.at.1 < b.at.1 - 8.0,
            "{off:?}"
        );
        assert!(off.left, "beak first");

        run(&mut c, &s, home, 1.5, 20.0);
        assert_eq!(bird(&c, b.seed), None, "it waits out of sight");

        run(&mut c, &s, away, 21.5, 12.0);
        let back = bird(&c, b.seed).expect("it comes back");
        assert!(matches!(back.pose, Pose::Rest | Pose::Busy), "{back:?}");
        assert!((back.at.0 - b.at.0).abs() < 9.0 && (back.at.1 - b.at.1).abs() < 3.0);
    }

    /// Nobody pops into a picture that has someone standing in it.
    #[test]
    fn a_bird_already_scared_when_it_comes_into_view_is_not_there() {
        let (w, camp) = land();
        let s = scene(&w, camp, Season::Summer, NOON);
        let mut c = Critters::default();
        run(&mut c, &s, vec2(-100.0, -100.0), 0.0, 0.1);
        let b = *c.shown().iter().find(|b| b.who == Critter::Bird).unwrap();
        let mut c = Critters::default();
        run(&mut c, &s, vec2(b.at.0, b.at.1) / 16.0, 0.0, 0.5);
        assert_eq!(bird(&c, b.seed), None);
    }

    #[test]
    fn nobody_jumps_or_blinks_out() {
        let (w, camp) = land();
        // Around a bird that is in view all the while.
        let noon = scene(&w, camp, Season::Summer, NOON);
        let (cx, cy) = w.xy(camp as usize);
        let far = |h: &&Home| {
            let (x, y) = w.xy(h.tile as usize);
            x.abs_diff(cx).max(y.abs_diff(cy))
        };
        let all = everyone(&noon);
        let birds = all.iter().filter(|h| h.who == Critter::Bird);
        let home = birds.min_by_key(far).unwrap().at;
        let home = vec2(home.0, home.1) / TILE;
        for minute in [NOON, MIDNIGHT] {
            let s = scene(&w, camp, Season::Summer, minute);
            let mut c = Critters::default();
            let mut last: Vec<Shown> = Vec::new();
            let (mut flew, dt) = (false, 1.0 / 60.0);
            for k in 0..3600 {
                let t = f64::from(k) * dt;
                // Someone striding across the meadow.
                let a = t as f32 * 0.4;
                let walker = home + vec2(14.0 * a.cos(), 9.0 * (1.7 * a).sin());
                c.update(&s, view(&s), [walker], t, dt as f32);
                for b in c.shown() {
                    let Some(p) = last.iter().find(|p| p.seed == b.seed) else {
                        assert!(k == 0 || b.alpha < 0.2, "{b:?} out of nowhere at {t}");
                        continue;
                    };
                    let step = (b.at.0 - p.at.0).hypot(b.at.1 - p.at.1);
                    assert!(step < 4.0, "{b:?} jumped {step} at {t}");
                    assert!((b.alpha - p.alpha).abs() < 0.2, "{b:?} at {t}");
                    flew |= b.who == Critter::Bird && b.alpha < 1.0;
                }
                for p in &last {
                    let still = c.shown().iter().any(|b| b.seed == p.seed);
                    assert!(still || p.alpha < 0.2, "{p:?} vanished at {t}");
                }
                last.clear();
                last.extend_from_slice(c.shown());
            }
            assert_eq!(flew, minute == NOON, "nobody took off");
        }
    }

    #[test]
    fn they_come_and_go_softly_at_dusk() {
        let (w, camp) = land();
        let mut seen: Vec<(u32, f32)> = Vec::new();
        let (mut half, mut mixed) = (0, false);
        for minute in 17 * 60..21 * 60 {
            let all = everyone(&scene(&w, camp, Season::Summer, minute));
            for h in &all {
                let before = seen.iter().find(|p| p.0 == h.seed).map_or(0.0, |p| p.1);
                if minute > 17 * 60 {
                    assert!((h.out - before).abs() < 0.15, "{h:?} at {minute}");
                }
                half += usize::from(h.out > 0.2 && h.out < 0.8);
            }
            let birds = || all.iter().filter(|h| h.who == Critter::Bird);
            mixed |= birds().any(|h| h.out > 0.9) && birds().any(|h| h.out < 0.3);
            seen = all.iter().map(|h| (h.seed, h.out)).collect();
        }
        assert!(half > 0, "nobody fades");
        assert!(mixed, "they all leave at the same moment");
    }

    /// The game runs for weeks: time must not wear out.
    #[test]
    fn they_still_move_smoothly_after_a_month() {
        let (w, camp) = land();
        let s = scene(&w, camp, Season::Summer, NOON);
        let month = 30.0 * 86_400.0;
        let (mut c, mut last) = (Critters::default(), Vec::new());
        let mut moved = 0;
        for k in 0..240 {
            c.update(&s, view(&s), [], month + f64::from(k) / 60.0, 1.0 / 60.0);
            for (b, p) in c.shown().iter().zip(&last) {
                let p: &Shown = p;
                assert_eq!(b.seed, p.seed);
                let step = (b.at.0 - p.at.0).hypot(b.at.1 - p.at.1);
                assert!(step < 1.5, "{b:?} stutters: {step}");
                moved += usize::from(b.who == Critter::Butterfly && step > 0.01);
            }
            last = c.shown().to_vec();
        }
        assert!(moved > 200, "{moved}");
    }

    #[test]
    fn an_owl_calls_now_and_then() {
        let (w, camp) = land();
        let owl = |minute| {
            let s = scene(&w, camp, Season::Winter, minute);
            let h = everyone(&s).into_iter().find(|h| h.who == Critter::Owl);
            h.map(|h| h.seed)
        };
        assert_eq!(owl(NOON), None);
        let seed = owl(MIDNIGHT).unwrap();
        for seed in [seed, seed ^ 1, seed ^ 77] {
            let on: Vec<bool> = (0..6000).map(|k| calls(seed, f64::from(k) * 0.1)).collect();
            let share = on.iter().filter(|&&b| b).count() as f64 / 6000.0;
            assert!((0.02..0.12).contains(&share), "{share}");
            let times = on.windows(2).filter(|p| !p[0] && p[1]).count();
            assert!((5..=15).contains(&times), "{times} calls in ten minutes");
        }
        assert!((0..600).any(|k| calls(seed, f64::from(k)) != calls(seed ^ 1, f64::from(k))));
    }

    #[test]
    fn they_fade_out_before_the_picture_gets_too_small() {
        assert_eq!(presence(lod::FAR_BELOW), 0.0);
        assert_eq!(presence(lod::CLOSE_FROM), 0.0);
        assert_eq!(presence(20.0), 1.0, "the zoom the game starts with");
        let mut last = 0.0;
        for k in 0..400 {
            let p = presence(10.0 + k as f32 * 0.02);
            assert!(p >= last && p - last < 0.05);
            last = p;
        }
    }

    #[test]
    fn a_frame_needs_no_new_memory() {
        let (w, camp) = land();
        let s = scene(&w, camp, Season::Summer, NOON);
        let mut c = Critters::default();
        run(&mut c, &s, vec2(-9.0, -9.0), 0.0, 1.0);
        let before = c.room();
        let made = crate::debug::allocations_here();
        run(&mut c, &s, vec2(-9.0, -9.0), 1.0, 5.0);
        assert_eq!(
            crate::debug::allocations_here() - made,
            0,
            "allocations in 5 s"
        );
        assert_eq!(c.room(), before);
    }

    #[test]
    fn an_owl_sits_in_front_of_its_own_tree() {
        let (w, camp) = land();
        let s = scene(&w, camp, Season::Winter, MIDNIGHT);
        let h = everyone(&s);
        let h = h.iter().find(|h| h.who == Critter::Owl).unwrap();
        let (x, y) = w.xy(h.tile as usize);
        let mid = vec2(x as f32, y as f32);
        let mut c = Critters::default();
        c.update(&s, (mid - 9.0, mid + 9.0), [], 0.0, 0.02);
        let owl = c.shown().iter().find(|b| b.seed == h.seed).unwrap();
        let tree = paint::stand_at(&w, Some(camp), x as i32, y as i32).unwrap();
        let base = tree.foot.1 as f32;
        assert!(owl.base > base && owl.base < base + 1.0, "{owl:?}");
        let up = base - owl.at.1;
        assert!((8.0..24.0).contains(&up), "in the crown, not {up} up");
    }
}
