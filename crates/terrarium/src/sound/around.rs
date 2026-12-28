//! What there is to hear on the screen, from the world as it is drawn.

use macroquad::prelude::{Vec2, vec2};
use terrarium_core::ai::Stage;
use terrarium_core::finds::Loot;
use terrarium_core::terrain::Terrain;
use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState};

use super::scene::{Around, Craft, Seen, Worker};
use crate::art::acts::{self, Act};
use crate::camera::{Camera, tile_at};
use crate::render::critters;
use crate::render::entities;
use crate::render::light::Source;
use crate::render::paint::TILE_PX;

/// Places looked at for water, across and down.
const LOOKS: (u32, u32) = (16, 9);
/// This dark, crickets sing.
const CRICKETS_FROM: f32 = 0.6;

/// The screen: the camera, its size, and how far between two ticks it is.
pub struct Sight<'a> {
    pub cam: &'a Camera,
    pub screen: Vec2,
    pub alpha: f32,
    pub season: Season,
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
}

/// The share of the screen that is sea or lake, as far as it is known.
fn water(sim: &SimState, s: &Sight) -> f32 {
    let world = &sim.world;
    let (from, to) = s.cam.visible_world(s.screen);
    let spot = |i: u32| {
        let part = |n: u32, of: u32| (n as f32 + 0.5) / of as f32;
        from + (to - from) * vec2(part(i % LOOKS.0, LOOKS.0), part(i / LOOKS.0, LOOKS.1))
    };
    let wet = |i: &u32| {
        tile_at(spot(*i), world.width(), world.height()).is_some_and(|t| {
            let t = t as usize;
            let kind = world.terrain_at(t);
            world.is_known(t) && matches!(kind, Terrain::DeepWater | Terrain::ShallowWater)
        })
    };
    let all = LOOKS.0 * LOOKS.1;
    (0..all).filter(wet).count() as f32 / all as f32
}

pub fn around(sim: &SimState, cfg: &SimConfig, s: &Sight) -> Around {
    // From far, small things are too small to hear.
    let near = critters::presence(s.cam.scale);
    let water = water(sim, s);
    let waves = if water > 0.0 {
        (0.35 + 1.5 * water).min(1.0)
    } else {
        0.0
    };
    let fire = |f: &&Source| f.fire && s.pan(vec2(f.at.0, f.at.1) / TILE_PX as f32).is_some();
    let burns = s.fires.iter().any(|f| fire(&f));
    let warm = s.season == Season::Summer && s.dark >= CRICKETS_FROM;
    let dry = !sim.raining(cfg) && !sim.showering(cfg);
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
        let pan = s.pan(entities::villager_pos(v, w, s.alpha))?;
        Some(Worker {
            id: v.id,
            craft,
            pan,
        })
    };
    let workers = if near > 0.5 {
        sim.villagers.iter().filter_map(worker).collect()
    } else {
        Vec::new()
    };
    Around {
        wind: 1.0 - 0.6 * waves,
        waves,
        fire: if burns {
            near * (0.5 + 0.5 * s.dark)
        } else {
            0.0
        },
        crickets: f32::from(warm && dry) * near.max(0.3),
        birds: if s.birds > 0 && dry && s.dark < 0.5 {
            near * (0.4 + 0.1 * s.birds as f32).min(1.0)
        } else {
            0.0
        },
        workers,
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
        cart: sim.trade.visit().is_some(),
        treasure: held.filter(|h| h.what == Loot::Treasure).count(),
        page,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::prelude::vec2;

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

    fn hear(at: Vec2, scale: f32, dark: f32, birds: usize) -> Around {
        let (sim, cfg) = town();
        let cam = Camera::new(at, scale);
        let fires = crate::render::light::sources(&sim, std::iter::empty(), 1.0);
        let sight = Sight {
            cam: &cam,
            screen: SCREEN,
            alpha: 0.0,
            season: Season::Summer,
            dark,
            birds,
            fires: &fires,
        };
        around(&sim, &cfg, &sight)
    }

    #[test]
    fn the_fire_is_heard_where_it_burns_and_from_close_by() {
        let at = camp(&town().0);
        assert_eq!(hear(at, 40.0, 1.0, 0).fire, 1.0);
        assert!(hear(at, 40.0, 0.0, 0).fire < 0.6, "less by day");
        assert_eq!(hear(at, 3.0, 1.0, 0).fire, 0.0, "too far");
        assert_eq!(hear(at + 120.0, 40.0, 1.0, 0).fire, 0.0, "elsewhere");
    }

    #[test]
    fn birds_by_day_and_crickets_by_night() {
        let at = camp(&town().0);
        let (day, night) = (hear(at, 40.0, 0.0, 4), hear(at, 40.0, 1.0, 4));
        assert!(day.birds > 0.5 && day.crickets == 0.0);
        assert!(night.birds == 0.0 && night.crickets > 0.5);
        assert_eq!(hear(at, 40.0, 0.0, 0).birds, 0.0, "none about");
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
            season: Season::Winter,
            dark: 1.0,
            birds: 0,
            fires: &[],
        };
        let coast = around(&sim, &cfg, &sight(&cam));
        assert!(coast.waves > 0.3 && coast.wind < 0.9, "{coast:?}");
        assert_eq!(coast.crickets, 0.0, "not in winter");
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
                season: Season::Summer,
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
