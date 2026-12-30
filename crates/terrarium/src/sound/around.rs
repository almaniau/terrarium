//! What there is to hear close by, from the world as it is drawn. The ear is
//! over the middle of the screen, and the farther out, the higher up.

use macroquad::prelude::{Vec2, vec2};
use terrarium_core::ai::Stage;
use terrarium_core::finds::Loot;
use terrarium_core::terrain::Terrain;
use terrarium_core::{SimConfig, SimState};

use super::scene::{Around, Craft, Seen, Worker};
use crate::art::acts::{self, Act};
use crate::camera::{Camera, tile_at};
use crate::render::entities;
use crate::render::light::Source;
use crate::render::needs;
use crate::render::paint::TILE_PX;

/// As far off as this things are as loud as they get, and from here on they
/// are not heard at all (tiles).
const HERE: f32 = 7.0;
const GONE: f32 = 32.0;
/// How high up the ear is, as a share of half the screen.
const HIGH: f32 = 0.7;
/// The least that is worth hearing.
const FAINT: f32 = 0.03;
/// The cart is heard this many ticks before it stands: that long its hooves
/// take to come to a stop.
const CLOP: u64 = 12;
/// Places looked at for water and trees, across and down.
const LOOKS: (u32, u32) = (16, 9);

/// The screen: the camera, its size, and how far between two ticks it is.
pub struct Sight<'a> {
    pub cam: &'a Camera,
    pub screen: Vec2,
    pub alpha: f32,
    /// 0 by day, 1 at night.
    pub dark: f32,
    /// How many birds are about.
    pub birds: usize,
    pub fires: &'a [Source],
}

impl Sight<'_> {
    /// How far to the left or right `p` is, if it is on the screen at all.
    fn pan(&self, p: Vec2) -> Option<f32> {
        let s = self.cam.world_to_screen(p, self.screen);
        let on = (0.0..=self.screen.x).contains(&s.x) && (0.0..=self.screen.y).contains(&s.y);
        on.then_some((s.x / self.screen.x * 2.0 - 1.0) * 0.6)
    }

    /// How close `p` is: 1 right here, 0 too far to hear.
    fn near(&self, p: Vec2) -> f32 {
        let up = HIGH * self.screen.y / 2.0 / self.cam.scale;
        let far = vec2(p.distance(self.cam.center), up).length();
        let near = ((GONE - far) / (GONE - HERE)).clamp(0.0, 1.0).powi(2);
        if near < FAINT { 0.0 } else { near }
    }
}

/// Known places all over the screen: where, and which tile.
fn looks<'a>(sim: &'a SimState, s: &Sight) -> impl Iterator<Item = (Vec2, usize)> + 'a {
    let world = &sim.world;
    let (from, to) = s.cam.visible_world(s.screen);
    (0..LOOKS.0 * LOOKS.1).filter_map(move |i| {
        let part = |n: u32, of: u32| (n as f32 + 0.5) / of as f32;
        let p = from + (to - from) * vec2(part(i % LOOKS.0, LOOKS.0), part(i / LOOKS.0, LOOKS.1));
        let t = tile_at(p, world.width(), world.height())? as usize;
        world.is_known(t).then_some((p, t))
    })
}

/// The share of the screen that is sea or lake, as far as it is known.
fn water(sim: &SimState, s: &Sight) -> f32 {
    let kind = |t: usize| sim.world.terrain_at(t);
    let wet =
        |&(_, t): &(Vec2, usize)| matches!(kind(t), Terrain::DeepWater | Terrain::ShallowWater);
    looks(sim, s).filter(wet).count() as f32 / (LOOKS.0 * LOOKS.1) as f32
}

/// How much there is of trees close by, and to which side they are.
fn trees(sim: &SimState, s: &Sight) -> (f32, f32) {
    let world = &sim.world;
    let (mut much, mut side) = (0.0, 0.0);
    for (p, t) in looks(sim, s) {
        if world.terrain_at(t) == Terrain::Forest {
            let near = s.near(p);
            much += near;
            side += near * s.pan(p).unwrap_or(0.0);
        }
    }
    let share = much / (LOOKS.0 * LOOKS.1) as f32;
    // A wood does not have to fill the screen.
    let wind = (6.0 * share).min(1.0);
    if wind < FAINT {
        (0.0, 0.0)
    } else {
        (wind, side / much)
    }
}

pub fn around(sim: &SimState, cfg: &SimConfig, s: &Sight) -> Around {
    let middle = s.near(s.cam.center);
    let (wind, trees) = trees(sim, s);
    let water = water(sim, s);
    let waves = if water > 0.0 {
        (0.35 + 1.5 * water).min(1.0) * (0.4 + 0.6 * middle)
    } else {
        0.0
    };
    let fire = |f: &Source| {
        let at = vec2(f.at.0, f.at.1) / TILE_PX as f32;
        if f.fire && s.pan(at).is_some() {
            s.near(at)
        } else {
            0.0
        }
    };
    let storm = sim.raining(cfg);
    let rain = if storm { 1.0 } else { needs::shower(sim, cfg) };
    let dry = rain == 0.0;
    let fire = s.fires.iter().map(fire).fold(0.0, f32::max);
    let w = sim.world.width();
    let worker = |v: &terrarium_core::villager::Villager| {
        let working = matches!(v.task.stage, Stage::Work) && !v.is_child(sim.tick, cfg);
        let act = acts::act(entities::doing(sim, v), working, v.is_moving(), v.sleeping);
        let craft = match act {
            Act::Chop => Craft::Chop,
            Act::Hammer => Craft::Hammer,
            Act::Mine => Craft::Mine,
            Act::Dig => Craft::Dig,
            _ => return None,
        };
        let at = entities::villager_pos(v, w, s.alpha);
        let (pan, near) = (s.pan(at)?, s.near(at));
        (near > 0.0).then_some(Worker {
            id: v.id,
            craft,
            pan,
            near,
        })
    };
    Around {
        // Rain is all there is: no wind in it, and little sea or fire.
        wind: if dry { wind * (1.0 - 0.6 * waves) } else { 0.0 },
        trees,
        waves: waves * (1.0 - 0.6 * rain),
        fire: fire * (0.5 + 0.5 * s.dark) * (1.0 - 0.7 * rain),
        rain: rain * (0.5 + 0.5 * middle),
        storm,
        birds: if s.birds > 0 && dry && s.dark < 0.5 {
            middle * (0.4 + 0.1 * s.birds as f32).min(1.0)
        } else {
            0.0
        },
        workers: sim.villagers.iter().filter_map(worker).collect(),
    }
}

/// What the player might hear about. `page` is what they are reading.
pub fn seen(sim: &SimState, page: u64) -> Seen {
    let mix = |h: u64, x: u32| (h ^ u64::from(x)).wrapping_mul(0x0100_0000_01B3);
    let mut laid = 0xCBF2_9CE4_8422_2325;
    for p in &sim.overseer.placed {
        laid = [p.id, p.tile, u32::from(p.turn)]
            .into_iter()
            .fold(laid, mix);
    }
    // The town builds too, but only what the player had a hand in counts.
    for l in &sim.estate.lots {
        if let Some(b) = sim.buildings.iter().find(|b| b.id == l.building) {
            laid = [b.id, b.tile].into_iter().fold(laid, mix);
        }
    }
    let held = sim.finds.held().iter();
    Seen {
        sprigs: sim.overseer.sprigs(),
        marks: sim.land.marks().len(),
        laid,
        cart: sim.trade.visit().is_some_and(|v| v.parked(sim.tick + CLOP)),
        treasure: held.filter(|h| h.what == Loot::Treasure).count(),
        page,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::prelude::vec2;
    use terrarium_core::time::{Hemisphere, WorldClock, days_from_civil};

    const SCREEN: Vec2 = vec2(1280.0, 720.0);

    fn town() -> (SimState, SimConfig) {
        let cfg = SimConfig::embedded().unwrap();
        let mut sim = SimState::new(42, &cfg).unwrap();
        for _ in 0..200 {
            sim.step(&cfg);
        }
        (sim, cfg)
    }

    fn camp(sim: &SimState) -> Vec2 {
        let w = sim.world.width();
        vec2((sim.camp.tile % w) as f32, (sim.camp.tile / w) as f32) + 0.5
    }

    fn hear(at: Vec2, scale: f32, dark: f32) -> Around {
        let (sim, cfg) = town();
        let cam = Camera::new(at, scale);
        let fires = crate::render::light::sources(&sim, std::iter::empty(), 1.0);
        let sight = Sight {
            cam: &cam,
            screen: SCREEN,
            alpha: 0.0,
            dark,
            birds: 0,
            fires: &fires,
        };
        around(&sim, &cfg, &sight)
    }

    #[test]
    fn the_fire_is_heard_where_it_burns_and_from_close_by() {
        let at = camp(&town().0);
        assert_eq!(hear(at, 40.0, 1.0).fire, 1.0);
        assert!(hear(at, 40.0, 0.0).fire < 0.6, "less by day");
        assert_eq!(hear(at, 3.0, 1.0).fire, 0.0, "too far");
        assert_eq!(hear(at + 120.0, 40.0, 1.0).fire, 0.0, "elsewhere");
    }

    #[test]
    fn the_closer_the_louder() {
        let at = camp(&town().0);
        let fire = |off: f32, scale| hear(at + vec2(off, 0.0), scale, 1.0).fire;
        let zooms = [48.0, 30.0, 20.0, 12.0].map(|z| fire(0.0, z));
        assert!(zooms[0] > 0.9 && zooms[3] < 0.35, "{zooms:?}");
        assert!(zooms.is_sorted_by(|a, b| a > b), "{zooms:?}");
        let ways = [0.0, 6.0, 12.0, 24.0].map(|x| fire(x, 25.0));
        assert!(ways.is_sorted_by(|a, b| a > b), "{ways:?}");
        assert!(ways[3] < 0.3 * ways[0], "{ways:?}");
    }

    #[test]
    fn birds_are_heard_by_day_and_where_there_are_some() {
        let (sim, cfg) = town();
        let cam = Camera::new(camp(&sim), 40.0);
        let hear = |dark, birds| {
            let sight = Sight {
                cam: &cam,
                screen: SCREEN,
                alpha: 0.0,
                dark,
                birds,
                fires: &[],
            };
            around(&sim, &cfg, &sight).birds
        };
        assert!(hear(0.0, 4) > 0.5);
        assert_eq!((hear(1.0, 4), hear(0.0, 0)), (0.0, 0.0));
    }

    #[test]
    fn rain_that_is_drawn_is_heard_and_no_wind_howls_in_it() {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        let spring = days_from_civil(2026, 4, 2) * 86_400;
        sim.clock = WorldClock::starting_at(spring, 0, Hemisphere::North);
        for _ in 0..200_000 {
            sim.step(&cfg);
            if needs::shower(&sim, &cfg) > 0.9 {
                break;
            }
        }
        let cam = Camera::new(camp(&sim), 40.0);
        let sight = Sight {
            cam: &cam,
            screen: SCREEN,
            alpha: 0.0,
            dark: 0.0,
            birds: 0,
            fires: &[],
        };
        let wet = around(&sim, &cfg, &sight);
        assert!(wet.rain > 0.5 && wet.wind == 0.0, "{wet:?}");
        assert_eq!(wet.storm, sim.raining(&cfg));
    }

    #[test]
    fn the_cart_is_heard_as_it_stops_and_not_as_it_sets_out() {
        let (cfg, mut sim) = crate::art::gather_sample::town();
        while sim.trade.visit().is_some() {
            sim.step(&cfg);
        }
        let (mut came, mut stopped) = (None, None);
        for _ in 0..400_000 {
            sim.step(&cfg);
            came = came.or(sim.trade.visit().map(|_| sim.tick));
            if came.is_some() && seen(&sim, 0).cart {
                stopped = Some(sim.tick);
                break;
            }
        }
        let (came, stopped) = (came.unwrap(), stopped.unwrap());
        assert!(stopped > came, "it rolls in first");
        let visit = sim.trade.visit().unwrap();
        assert!(!visit.parked(stopped));
        assert!(visit.parked(stopped + CLOP), "and stops with the last hoof");
    }

    #[test]
    fn wind_is_heard_in_the_trees_and_nowhere_else() {
        let (sim, _) = town();
        let w = sim.world.width();
        let kind = |t: u32| sim.world.terrain_at(t as usize);
        let all = w * sim.world.height();
        let known = |t: &u32| sim.world.is_known(*t as usize);
        let woods = |t: u32| {
            let at = |x: u32, y: u32| (t + x).checked_sub(4).map(|t| t + y * w);
            let near = (0..9).flat_map(|x| (0..5).map(move |y| (x, y)));
            near.filter_map(|(x, y)| at(x, y).filter(|&t| t < all))
                .filter(|&t| kind(t) == Terrain::Forest)
                .count()
        };
        let ear = |t: u32| hear(vec2((t % w) as f32, (t / w) as f32 + 2.0), 40.0, 1.0).wind;
        let deep = (0..all).filter(known).max_by_key(|&t| woods(t)).unwrap();
        assert!(ear(deep) > 0.5, "{} in the woods", ear(deep));
        let bare = |&t: &u32| {
            let (x, y) = (t % w, t / w);
            (0..all)
                .filter(|&o| (o % w).abs_diff(x) < 26 && (o / w).abs_diff(y) < 18)
                .all(|o| kind(o) != Terrain::Forest)
        };
        let bare = (0..all).step_by(37).find(bare).unwrap();
        assert_eq!(ear(bare), 0.0, "no tree, no wind");
    }

    #[test]
    fn the_sea_drowns_the_wind() {
        let (sim, cfg) = town();
        let w = sim.world.width();
        let sea = |&t: &u32| {
            let t = t as usize;
            let kind = sim.world.terrain_at(t);
            sim.world.is_known(t) && matches!(kind, Terrain::DeepWater | Terrain::ShallowWater)
        };
        let all = (0..w * sim.world.height()).filter(sea);
        let sea = all
            .min_by_key(|t| (t % w).abs_diff(sim.camp.tile % w))
            .unwrap();
        let cam = Camera::new(vec2((sea % w) as f32, (sea / w) as f32), 20.0);
        let sight = |cam| Sight {
            cam,
            screen: SCREEN,
            alpha: 0.0,
            dark: 1.0,
            birds: 0,
            fires: &[],
        };
        let coast = around(&sim, &cfg, &sight(&cam));
        assert!(coast.waves > 0.3 && coast.wind < 0.9, "{coast:?}");
    }

    #[test]
    fn who_is_drawn_at_work_is_heard_at_work() {
        let (mut sim, cfg) = town();
        let mut heard = 0;
        for _ in 0..60 {
            for _ in 0..100 {
                sim.step(&cfg);
            }
            let cam = Camera::new(camp(&sim), 14.0);
            let sight = Sight {
                cam: &cam,
                screen: SCREEN,
                alpha: 0.0,
                dark: 0.0,
                birds: 0,
                fires: &[],
            };
            for w in around(&sim, &cfg, &sight).workers {
                let v = sim.villager(w.id).unwrap();
                assert!(matches!(v.task.stage, Stage::Work) && !v.sleeping);
                assert!((-0.6..=0.6).contains(&w.pan));
                heard += 1;
            }
        }
        assert!(heard > 0, "nobody was heard");
    }

    #[test]
    fn what_the_player_puts_down_changes_what_is_seen() {
        let (mut sim, _) = town();
        let was = seen(&sim, 0);
        assert_eq!(was, seen(&sim, 0));
        sim.overseer.placed.push(terrarium_core::overseer::Placed {
            id: 900,
            item: 1,
            tile: 5,
            turn: 0,
            paid: 3,
        });
        let now = seen(&sim, 0);
        assert_ne!(now.laid, was.laid);
        sim.overseer.placed.last_mut().unwrap().turn = 1;
        assert_ne!(seen(&sim, 0).laid, now.laid, "turned");
    }
}
