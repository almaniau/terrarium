//! Visitors in the world: where each is, how they look, and what they just
//! left. Only to look at: all of it follows from the sim.

use std::collections::HashMap;

use macroquad::prelude::*;
use terrarium_core::time::Season;
use terrarium_core::villager::STEP;
use terrarium_core::visitors::{Sees, Visitor};
use terrarium_core::{SimConfig, SimState};

use crate::art::acts::Emote;
use crate::art::book::{HEIGHT, View, WIDTH};
use crate::art::canvas::Canvas;
use crate::art::homes;
use crate::art::props::{self, EMOTE_AT};
use crate::art::visitor::{self as art, FOOT, Guest, Kit};
use crate::camera::Camera;
use crate::render::cart::{Person, Pic};
use crate::render::facing::Facing;
use crate::render::folk::{self, ART_PER_TILE, FEET};
use crate::render::gather::{Bit, Laid};
use crate::render::paint::TILE_PX;

/// Tiles over which they come into sight, and go out of it.
const FADE: f32 = 2.0;
/// Ticks that what somebody left shows.
const SHOWN: u64 = 45;
/// Who they could be, in the look book.
const FACES: [&str; 6] = ["gentle", "bookish", "dreamy", "cheery", "sporty", "gruff"];
const HATS: [Kit; 3] = [Kit::Sunhat, Kit::Boater, Kit::Parasol];

/// Somebody from elsewhere, as they are to be drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub id: u32,
    pub guest: Guest,
    pub who: (&'static str, u32),
    /// Where their feet are, in tiles.
    pub foot: Vec2,
    pub face: Facing,
    pub leg: usize,
    pub child: bool,
    pub solid: f32,
    /// They have just left something.
    pub happy: bool,
}

/// What visitor `id` has with them. Two in a row never look alike.
pub fn guest(id: u32, child: bool, season: Season) -> Guest {
    let kit = match (season, child) {
        (Season::Winter, _) => Kit::Winter,
        (_, true) => Kit::Pinwheel,
        _ => HATS[id as usize % HATS.len()],
    };
    Guest {
        kit,
        color: id as usize % art::COLORS.len(),
    }
}

fn middle(tile: u32, w: u32) -> Vec2 {
    vec2((tile % w) as f32 + 0.5, (tile / w) as f32 + 0.5)
}

/// Where `v` is, in tiles, `alpha` of the way to the next tick.
fn place(v: &Visitor, w: u32, tick: u64, alpha: f32) -> Vec2 {
    let at = |tick: u64| {
        let (x, y) = v.fp(w, tick);
        vec2(x as f32, y as f32) / STEP as f32
    };
    at(tick).lerp(at(tick + 1), alpha.clamp(0.0, 1.0)) + 0.5
}

fn just_left(v: &Visitor, tick: u64) -> bool {
    v.left().is_some_and(|t| tick < t + SHOWN)
}

fn toward(d: Vec2) -> Facing {
    match (d.x.abs() > d.y.abs(), d.x > 0.0, d.y > 0.0) {
        (true, true, _) => Facing::Right,
        (true, false, _) => Facing::Left,
        (_, _, true) => Facing::Front,
        _ => Facing::Back,
    }
}

/// Everybody who is over for the day.
pub fn seen(sim: &SimState, cfg: &SimConfig, alpha: f32, season: Season) -> Vec<Seen> {
    let w = sim.world.width();
    let one = |v: &Visitor| {
        let at = place(v, w, sim.tick, alpha);
        let face = match (v.next(), v.looks_at(sim, cfg)) {
            (Some(n), _) => toward(middle(n, w) - middle(v.tile(), w)),
            (None, Some(t)) => toward(middle(t, w) - middle(v.tile(), w)),
            _ => Facing::Front,
        };
        // Two steps a tile.
        let gone = ((at.x + at.y) * 4.0).floor() as i64;
        let leg = if v.moving() {
            [1, 0, 2, 0][gone.rem_euclid(4) as usize]
        } else {
            0
        };
        // Out of town they fade: where they came from, or where they go.
        let end = if v.going_home() {
            v.way().first().copied().or(Some(v.tile()))
        } else {
            sim.visitors.gate()
        };
        let far = end.map_or(FADE, |t| at.distance(middle(t, w)));
        Seen {
            id: v.id,
            guest: guest(v.id, v.child, season),
            who: (FACES[v.id as usize % FACES.len()], v.id),
            foot: at + vec2(0.0, FEET),
            face,
            leg,
            child: v.child,
            solid: (far / FADE).clamp(0.0, 1.0),
            happy: just_left(v, sim.tick),
        }
    };
    sim.visitors.here().iter().map(one).collect()
}

/// What somebody just left, and where.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gift {
    pub by: u32,
    pub sees: Sees,
    pub n: u32,
}

pub fn gifts(sim: &SimState, cfg: &SimConfig) -> Vec<Gift> {
    let all = sim.visitors.here().iter();
    let gift = |v: &Visitor| Gift {
        by: v.id,
        sees: v.sees,
        n: cfg.visitors.leaves,
    };
    all.filter(|v| just_left(v, sim.tick)).map(gift).collect()
}

/// How tall somebody is, in tiles.
pub fn tall(child: bool) -> f32 {
    (HEIGHT + 3) as f32 * folk::size(child) / ART_PER_TILE
}

/// Who is at `at` (in tiles): whoever stands in front.
pub fn over(all: &[Seen], at: Vec2) -> Option<&Seen> {
    let on = |v: &&Seen| {
        let (wide, d) = (0.5 * folk::size(v.child), at - v.foot);
        d.x.abs() <= wide && (-tall(v.child)..=0.1).contains(&d.y)
    };
    let all = all.iter().filter(on);
    all.max_by(|a, b| a.foot.y.total_cmp(&b.foot.y))
}

/// What visitors look like, and the light around what was set out for an
/// event they came to.
#[derive(Default)]
pub struct VisitorSprites {
    looks: HashMap<(u32, Kit, View, usize), Person>,
    heart: Option<Pic>,
    rims: HashMap<Bit, Pic>,
}

impl VisitorSprites {
    /// Paint who is here now, and with `lit` the light around `laid`.
    pub fn prepare(&mut self, all: &[Seen], laid: &[Laid], lit: bool) {
        self.looks.retain(|k, _| all.iter().any(|v| v.id == k.0));
        for v in all {
            let key = (v.id, v.guest.kit, v.face.view(), v.leg);
            self.looks
                .entry(key)
                .or_insert_with(|| Person::new(&art::visitor(v.guest, v.who, key.2, v.leg), FOOT));
        }
        if all.iter().any(|v| v.happy) {
            self.heart.get_or_insert_with(|| {
                let kit = props::embedded();
                let mut c = Canvas::new(16, 16);
                let ink = |ch| kit.color(ch);
                kit.emote(Emote::Heart).draw(&mut c, 0, 0, &ink);
                Pic::new(&c, (0, -1))
            });
        }
        for l in laid.iter().filter(|_| lit) {
            self.rims.entry(l.bit).or_insert_with(|| {
                let (c, down) = l.bit.art(0);
                let foot = (c.w / 2 + homes::RIM, c.h - down - 1 + homes::RIM);
                Pic::new(&homes::rim(&c), foot)
            });
        }
    }

    /// `v` when it is `dark` (0 to 1), and with `bubbles` what they think.
    pub fn draw(&self, v: &Seen, (dark, bubbles): (f32, bool), cam: &Camera, screen: Vec2) {
        let unit = cam.scale * folk::size(v.child) / ART_PER_TILE;
        let at = cam.on_pixel(v.foot, screen);
        let sh = folk::shadow(unit, false);
        let ink = Color::new(0.231, 0.165, 0.208, sh.alpha * v.solid);
        draw_ellipse(at.x, at.y, sh.radii.x, sh.radii.y, 0.0, ink);
        let tint = Color::new(1.0, 1.0, 1.0, v.solid);
        let key = (v.id, v.guest.kit, v.face.view(), v.leg);
        if let Some(p) = self.looks.get(&key) {
            p.draw(at, unit, v.face.mirrored(), (v.solid, dark), cam);
        }
        if let Some(p) = self.heart.as_ref().filter(|_| v.happy && bubbles) {
            let corner = (EMOTE_AT.0 - WIDTH / 2, EMOTE_AT.1 - HEIGHT);
            let corner = vec2(corner.0 as f32, corner.1 as f32);
            p.draw(at + corner * unit, unit, false, tint);
        }
    }

    /// Light around something set out for an event.
    pub fn draw_rim(&self, l: &Laid, cam: &Camera, screen: Vec2) {
        if let Some(p) = self.rims.get(&l.bit) {
            let unit = cam.scale / TILE_PX as f32;
            p.draw(cam.on_pixel(l.foot, screen), unit, false, WHITE);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use terrarium_core::catalog::Sale;
    use terrarium_core::overseer::Source;
    use terrarium_core::time::Season;
    use terrarium_core::visitors::Sees;
    use terrarium_core::{SimConfig, SimState};

    use crate::art::visitor::Kit;
    use crate::render::facing::Facing;

    /// A town with `keys` in it, on the morning after.
    pub(crate) fn town(keys: &[&str]) -> (SimConfig, SimState) {
        let mut cfg = SimConfig::embedded().unwrap().with_fast_clock();
        cfg.trade.every_days = 10_000;
        for k in &mut cfg.gatherings.kinds {
            k.daily_pct = 0;
        }
        for t in &mut cfg.catalog.things {
            if t.sale != Sale::Project {
                t.sale = Sale::Always;
            }
        }
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.overseer.grant(5_000, &cfg.economy);
        let (w, fire) = (sim.world.width(), sim.camp.tile);
        for key in keys {
            let id = cfg.catalog.things.iter().find(|t| t.key == *key);
            let id = id.unwrap().id;
            let all = (3..12).flat_map(|y| (0..20).map(move |x| fire + y * w + x - 10));
            let ok = all.into_iter().any(|t| sim.place(id, t, 0, &cfg).is_ok());
            assert!(ok, "no room for {key}");
        }
        let day = sim.calendar(&cfg).day;
        while sim.calendar(&cfg).day == day {
            sim.step(&cfg);
        }
        (cfg, sim)
    }

    #[test]
    fn they_walk_without_a_jump_and_fade_in_and_out_out_of_town() {
        let (cfg, mut sim) = town(&["lamp", "bench"]);
        let day = sim.calendar(&cfg).day;
        let mut was: Vec<Seen> = Vec::new();
        let (mut ends, mut walked) = (0, false);
        while sim.calendar(&cfg).day == day {
            sim.step(&cfg);
            for alpha in [0.0, 0.5] {
                let now = seen(&sim, &cfg, alpha, Season::Summer);
                for v in &now {
                    assert!((0.0..=1.0).contains(&v.solid));
                    match was.iter().find(|x| x.id == v.id) {
                        Some(x) => {
                            let gone = x.foot.distance(v.foot);
                            assert!(gone <= 0.19, "a jump of {gone}");
                            walked |= gone > 0.0 && v.leg != x.leg;
                        }
                        None => {
                            assert!(v.solid < 0.2, "there at once: {}", v.solid);
                            ends += 1;
                        }
                    }
                }
                for x in &was {
                    if now.iter().all(|v| v.id != x.id) {
                        assert!(x.solid < 0.2, "gone at once: {}", x.solid);
                        ends += 1;
                    }
                }
                was = now;
            }
        }
        assert!(walked);
        assert_eq!(ends, 4, "two came, and two went");
    }

    #[test]
    fn they_turn_to_what_they_look_at() {
        let (cfg, mut sim) = town(&["lamp"]);
        let w = sim.world.width();
        let mut looked = 0;
        for _ in 0..cfg.time.ticks_per_day {
            sim.step(&cfg);
            let all = seen(&sim, &cfg, 0.0, Season::Summer);
            for (v, s) in sim.visitors.here().iter().zip(&all) {
                let Some(t) = v.looks_at(&sim, &cfg) else {
                    continue;
                };
                let (dx, dy) = (
                    (t % w) as i32 - (v.tile() % w) as i32,
                    (t / w) as i32 - (v.tile() / w) as i32,
                );
                let want = match (dx.abs() > dy.abs(), dx > 0, dy > 0) {
                    (true, true, _) => Facing::Right,
                    (true, false, _) => Facing::Left,
                    (_, _, true) => Facing::Front,
                    _ => Facing::Back,
                };
                assert_eq!((s.face, s.leg), (want, 0));
                looked += 1;
            }
        }
        assert!(looked > 0);
    }

    #[test]
    fn what_they_leave_shows_for_a_moment_and_is_all_there_is_in_the_ledger() {
        let (cfg, mut sim) = town(&["lamp", "bench", "birdbath"]);
        let day = sim.calendar(&cfg).day;
        let (mut shown, mut total, mut paid) = (Vec::new(), 0, 0);
        let mut ticks = 0;
        while sim.calendar(&cfg).day == day {
            let people = sim.villagers.len() as u32;
            let today = sim.overseer.today(people, &cfg.economy);
            paid = today.amount(Source::Guests);
            sim.step(&cfg);
            let now = gifts(&sim, &cfg);
            for g in &now {
                assert!(matches!(g.sees, Sees::Thing(_)) && g.n > 0);
                if !shown.contains(&g.by) {
                    shown.push(g.by);
                    total += g.n;
                }
                let all = seen(&sim, &cfg, 0.0, Season::Summer);
                assert!(all.iter().any(|v| v.id == g.by && v.happy));
            }
            ticks += now.len();
        }
        assert_eq!((shown.len(), total), (3, paid));
        assert!((60..=200).contains(&ticks), "for {ticks} ticks");
    }

    #[test]
    fn one_after_another_they_look_different_and_wrap_up_in_winter() {
        let summer: Vec<_> = (0..30).map(|id| guest(id, false, Season::Summer)).collect();
        for two in summer.windows(2) {
            assert!(two[0].kit != two[1].kit && two[0].color != two[1].color);
        }
        let none = |k: Kit| summer.iter().all(|g| g.kit != k);
        assert!(none(Kit::Winter) && none(Kit::Pinwheel));
        assert_eq!(guest(3, true, Season::Spring).kit, Kit::Pinwheel);
        for child in [false, true] {
            assert_eq!(guest(3, child, Season::Winter).kit, Kit::Winter);
        }
    }

    #[test]
    fn the_mouse_finds_who_stands_in_front() {
        let (cfg, mut sim) = town(&["lamp"]);
        while sim.visitors.here().is_empty() {
            sim.step(&cfg);
        }
        let mut all = seen(&sim, &cfg, 0.0, Season::Summer);
        let one = all[0].clone();
        all.push(Seen {
            id: 99,
            foot: one.foot + vec2(0.0, 0.5),
            ..one.clone()
        });
        let at = |up: f32| over(&all, one.foot - vec2(0.0, up)).map(|v| v.id);
        assert_eq!(at(0.5), Some(99));
        assert_eq!(at(1.4), Some(one.id));
        assert_eq!(at(3.0), None);
        assert!(over(&all, one.foot + vec2(1.0, 0.0)).is_none());
    }
}
