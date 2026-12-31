//! With the Dig or the Level tool in hand: the ground it is no use on, the line where
//! the land steps, and in a few words why not here. Plain data, so it is
//! tested without a window.

use macroquad::prelude::*;
use terrarium_core::camp::{self, BuildingKind};
use terrarium_core::level::TOP;
use terrarium_core::passage::Object;
use terrarium_core::place::Refusal;
use terrarium_core::{SimConfig, SimState, Terrain};

use crate::art::canvas::{Rgb, hex};
use crate::art::land::Way;
use crate::camera::Camera;
use crate::render::decor::ground_tint;
use crate::render::lod;
use crate::render::paint::TILE_PX;

/// How solid the red over the ground is.
pub const RED: f32 = 0.16;
/// The line along a step, on its upper left and its lower right.
pub const LINE: [Rgb; 2] = [hex(0xffe9c8), hex(0x7a4a3c)];
/// Seconds until the ground is looked at again.
const FRESH: f64 = 0.5;

/// The land steps between tile (`x`, `y`) and the one south of it
/// (`across`) or east of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub x: i32,
    pub y: i32,
    pub across: bool,
}

/// What somebody is about to do with a spade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spade {
    Dig,
    /// Bring ground a step up or down.
    Step(Way),
    /// Bring ground to this height.
    Level(u8),
}

/// Some ground, as somebody with a spade sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ground {
    /// Where it is no use: runs of tiles from west to east, each its first
    /// tile and how many.
    pub red: Vec<(i32, i32, i32)>,
    pub steps: Vec<Step>,
}

impl Ground {
    /// The ground between `from` and `to` (in tiles). Whether a hole would
    /// block somebody's way takes a search, so that is told under the mouse
    /// only (`why`).
    pub fn of(sim: &SimState, cfg: &SimConfig, spade: Spade, from: Vec2, to: Vec2) -> Ground {
        Self::within(&sim.lands(cfg), sim, cfg, spade, (from, to))
    }

    /// The same, with the land people can get to (`SimState::lands`).
    fn within(
        lands: &[bool],
        sim: &SimState,
        cfg: &SimConfig,
        spade: Spade,
        (from, to): (Vec2, Vec2),
    ) -> Ground {
        let world = &sim.world;
        let (w, h) = (world.width() as i32, world.height() as i32);
        let (x0, y0) = ((from.x as i32).max(0), (from.y as i32).max(0));
        let (x1, y1) = ((to.x as i32 + 1).min(w), (to.y as i32 + 1).min(h));
        let at = |x: i32, y: i32| (y * w + x) as usize;
        let land = |x: i32, y: i32| {
            x < w && y < h && world.is_known(at(x, y)) && !world.terrain_at(at(x, y)).is_water()
        };
        let refused = |i: usize| match spade {
            Spade::Dig => !lands[i] || sim.ground_for_digging(i as u32, cfg).is_err(),
            // The lowest ground is not in the way of anybody.
            Spade::Step(Way::Down) if world.level_at(i) == 0 => false,
            Spade::Step(Way::Up) if world.level_at(i) == TOP => true,
            Spade::Step(_) => !lands[i] || sim.ground_for_leveling(i as u32, cfg).is_err(),
            // What is that high already is as it should be.
            Spade::Level(to) => {
                to != world.level_at(i)
                    && (!lands[i] || sim.ground_for_leveling(i as u32, cfg).is_err())
            }
        };
        let mut out = Ground::default();
        for y in y0..y1 {
            let mut run = 0;
            for x in x0..x1 {
                let i = at(x, y);
                let asked = || sim.land.mark_at(i as u32).is_some() || world.dug_at(i);
                let no = land(x, y) && refused(i) && !asked();
                if no {
                    run += 1;
                } else if run > 0 {
                    out.red.push((x - run, y, run));
                    run = 0;
                }
                if !land(x, y) {
                    continue;
                }
                for (nx, ny, across) in [(x, y + 1, true), (x + 1, y, false)] {
                    if land(nx, ny) && world.level_at(i) != world.level_at(at(nx, ny)) {
                        out.steps.push(Step { x, y, across });
                    }
                }
            }
            if run > 0 {
                out.red.push((x1 - run, y, run));
            }
        }
        out
    }
}

impl Step {
    /// What to paint along it: dashes, or from farther out, where those
    /// would only flicker, one thin line.
    fn line(&self, close: bool) -> Vec<((i32, i32, i32, i32), Rgb)> {
        if close {
            return self.dashes().collect();
        }
        let n = TILE_PX as i32;
        let (x, y) = (self.x * n, self.y * n);
        let r = if self.across {
            (x, y + n, n, 0)
        } else {
            (x + n, y, 0, n)
        };
        vec![(r, LINE[1])]
    }

    /// The dashes along it, in texels of the world: the light side, then the
    /// dark one.
    pub fn dashes(&self) -> impl Iterator<Item = ((i32, i32, i32, i32), Rgb)> + use<> {
        let n = TILE_PX as i32;
        let Step { x, y, across } = *self;
        [0, 1].into_iter().flat_map(move |k| {
            let along = k * n / 2 + 1;
            [0, 1].map(|side| {
                let to = n - 1 + side;
                let r = if across {
                    (x * n + along, y * n + to, 6, 1)
                } else {
                    (x * n + to, y * n + along, 1, 6)
                };
                (r, LINE[side as usize])
            })
        })
    }
}

/// Why it cannot be done on `tile`, in a few words.
pub fn why(sim: &SimState, tile: u32, refusal: Refusal, spade: Spade) -> &'static str {
    let world = &sim.world;
    let i = tile as usize;
    match refusal {
        Refusal::Ground if world.terrain_at(i) == Terrain::Mountain => "Solid rock",
        Refusal::Ground => {
            if world.deck_at(i) || world.neighbors4(i).any(|n| world.deck_at(n)) {
                "Too close to a bridge"
            } else {
                "Not open ground"
            }
        }
        Refusal::Taken => beside(sim, tile),
        Refusal::Water if spade == Spade::Dig => "Already water",
        Refusal::Water => "Water is here",
        Refusal::Field => "Food grows here",
        Refusal::Wild => match world.object_at(i) {
            Some(Object::Tree) => "A tree is here",
            Some(Object::Boulder) => "A rock is here",
            _ => "Something grows here",
        },
        Refusal::Unseen => "Not explored yet",
        Refusal::OffTheMap => "Edge of the world",
        Refusal::TooFar => "Too far away",
        Refusal::CutsOff => "Blocks the way",
        Refusal::TownNeedsIt => "The town needs this",
        Refusal::TooMany => "Too much asked for",
        Refusal::Nothing if spade == Spade::Step(Way::Up) => "As high as it goes",
        Refusal::Nothing if spade == Spade::Step(Way::Down) => "As low as it goes",
        other => other.message(),
    }
}

/// What is on `tile` or right beside it.
fn beside(sim: &SimState, tile: u32) -> &'static str {
    let world = &sim.world;
    let i = tile as usize;
    if world.structure_at(i) || world.decor_at(i) {
        return "Something is here";
    }
    let near = camp::neighbors8(world, tile);
    let by = |b: &&camp::Building| near.iter().any(|&t| camp::covers(world, b.kind, b.tile, t));
    match sim.buildings.iter().find(by).map(|b| b.kind) {
        Some(BuildingKind::Hut) => "Too close to a house",
        Some(_) => "Too close to a building",
        None if near.contains(&sim.camp.tile) => "Too close to the fire",
        None if near.iter().any(|&t| world.structure_at(t as usize)) => "Too close to something",
        None => "In the way",
    }
}

/// The ground on the screen, looked at again only now and then.
#[derive(Default)]
pub struct Digging {
    kept: Option<([i32; 4], Spade, f64)>,
    ground: Ground,
    /// The land people can get to, for as long as the ways are the same.
    lands: Option<(u64, Vec<bool>)>,
}

impl Digging {
    /// Look at the ground of `view` (in tiles) at time `t`, if it is not the
    /// ground last seen or that was a while ago. True if it was looked at.
    fn look(
        &mut self,
        sim: &SimState,
        cfg: &SimConfig,
        spade: Spade,
        view: (Vec2, Vec2),
        t: f64,
    ) -> bool {
        let (from, to) = (view.0.floor(), view.1.floor());
        let tiles = [from.x, from.y, to.x, to.y].map(|v| v as i32);
        if self
            .kept
            .is_some_and(|(k, s, at)| (k, s) == (tiles, spade) && (0.0..FRESH).contains(&(t - at)))
        {
            return false;
        }
        self.kept = Some((tiles, spade, t));
        let rev = sim.world.passage_rev();
        let lands = match self.lands.take() {
            Some(l) if l.0 == rev => l.1,
            _ => sim.lands(cfg),
        };
        self.ground = Ground::within(&lands, sim, cfg, spade, (from, to));
        self.lands = Some((rev, lands));
        true
    }

    /// Red over where it is no use, and a line where the land steps.
    pub fn draw(
        &mut self,
        (sim, cfg, spade): (&SimState, &SimConfig, Spade),
        cam: &Camera,
        screen: Vec2,
        t: f64,
    ) {
        self.look(sim, cfg, spade, cam.visible_world(screen), t);
        let rect = |(x, y, w, h): (f32, f32, f32, f32), color| {
            let a = cam.on_pixel(vec2(x, y), screen);
            let b = cam.on_pixel(vec2(x + w, y + h), screen);
            let size = (b - a).max(Vec2::splat(1.0 / cam.dpi));
            draw_rectangle(a.x, a.y, size.x, size.y, color);
        };
        let red = Color {
            a: RED,
            ..ground_tint(false)
        };
        for &(x, y, n) in &self.ground.red {
            rect((x as f32, y as f32, n as f32, 1.0), red);
        }
        let close = lod::tier(cam.scale) == lod::Tier::Close;
        for ((x, y, w, h), [r, g, b]) in self.ground.steps.iter().flat_map(|s| s.line(close)) {
            let [x, y, w, h] = [x, y, w, h].map(|v| v as f32 / TILE_PX as f32);
            rect((x, y, w, h), Color::from_rgba(r, g, b, 255));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrarium_core::camp::chebyshev;
    use terrarium_core::land::Job;

    fn town() -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        for _ in 0..3 * cfg.time.ticks_per_day {
            sim.step(&cfg);
        }
        (cfg, sim)
    }

    fn around(sim: &SimState, r: u32) -> (Vec2, Vec2) {
        let (x, y) = sim.world.xy(sim.camp.tile as usize);
        let mid = vec2(x as f32, y as f32);
        (mid - r as f32, mid + r as f32)
    }

    #[test]
    fn what_is_red_cannot_be_dug_and_the_rest_of_the_ground_mostly_can() {
        let (cfg, mut sim) = town();
        let (from, to) = around(&sim, 30);
        let g = Ground::of(&sim, &cfg, Spade::Dig, from, to);
        let w = sim.world.width();
        let red = |t: u32| {
            let (x, y) = ((t % w) as i32, (t / w) as i32);
            let on = |r: &(i32, i32, i32)| r.1 == y && (r.0..r.0 + r.2).contains(&x);
            g.red.iter().any(on)
        };
        let near = (0..sim.world.len() as u32).filter(|&t| chebyshev(w, t, sim.camp.tile) <= 28);
        let (mut open, mut no, mut late) = (0, 0, 0);
        for t in near.collect::<Vec<_>>() {
            let i = t as usize;
            if !sim.world.is_known(i) || sim.world.terrain_at(i).is_water() {
                assert!(!red(t), "nobody would dig there");
                continue;
            }
            let can = sim.can_mark(t, Job::Dig, &cfg);
            match (red(t), can) {
                (true, can) => {
                    assert!(can.is_err(), "{t} is red and can be dug");
                    no += 1;
                }
                (false, Ok(())) => open += 1,
                // Only what takes a search is found out under the mouse.
                (false, Err(why)) => {
                    let slow = [Refusal::CutsOff, Refusal::TownNeedsIt];
                    assert!(slow.contains(&why), "{t}: {why:?}");
                    late += 1;
                }
            }
        }
        assert!(open > 100 && no > 100, "{open} open, {no} red, {late} late");
    }

    #[test]
    fn a_line_runs_wherever_the_land_steps_and_nowhere_else() {
        let (cfg, sim) = town();
        let (from, to) = around(&sim, 40);
        let g = Ground::of(&sim, &cfg, Spade::Dig, from, to);
        assert!(g.steps.len() > 20, "{}", g.steps.len());
        let level = |x: i32, y: i32| {
            let i = sim.world.idx(x as u32, y as u32);
            assert!(!sim.world.terrain_at(i).is_water() && sim.world.is_known(i));
            sim.world.level_at(i)
        };
        for &Step { x, y, across } in &g.steps {
            let (nx, ny) = if across { (x, y + 1) } else { (x + 1, y) };
            assert_ne!(level(x, y), level(nx, ny));
        }
        // Close up in dashes, from farther out one line, in the same place.
        let s = Step {
            x: 3,
            y: 5,
            across: true,
        };
        let n = TILE_PX as i32;
        assert_eq!(s.line(false), [((3 * n, 6 * n, n, 0), LINE[1])]);
        let on = |r: &(i32, i32, i32, i32)| r.0 >= 3 * n && r.0 + r.2 <= 4 * n && r.1 / n <= 6;
        let close = s.line(true);
        assert!(close.len() == 4 && close.iter().all(|(r, _)| on(r)));
        // On the high side of such a line one can dig, on the low one not.
        let red = |x: i32, y: i32| {
            let on = |r: &(i32, i32, i32)| r.1 == y && (r.0..r.0 + r.2).contains(&x);
            g.red.iter().any(on)
        };
        let south = g.steps.iter().filter(|s| s.across);
        let south = south.filter(|s| level(s.x, s.y) > level(s.x, s.y + 1));
        let (high, all) = south.fold((0, 0), |(n, all), s| {
            (n + usize::from(!red(s.x, s.y)), all + 1)
        });
        assert!(high * 3 > all && all > 3, "{high} of {all}");
    }

    #[test]
    fn why_not_is_said_in_a_few_words_and_fits_the_place() {
        let (cfg, mut sim) = town();
        let w = sim.world.width();
        let mut said: std::collections::BTreeMap<&str, u32> = Default::default();
        let near = |t: &u32| chebyshev(w, *t, sim.camp.tile) <= 40;
        for t in (0..sim.world.len() as u32).filter(near).collect::<Vec<_>>() {
            if let Err(r) = sim.can_mark(t, Job::Dig, &cfg) {
                said.entry(why(&sim, t, r, Spade::Dig)).or_insert(t);
            }
        }
        for words in said.keys() {
            assert!(words.split(' ').count() <= 5, "{words}");
            assert!(!words.ends_with('.'), "{words}");
        }
        for expected in ["A tree is here", "Too close to a house", "Already water"] {
            assert!(said.contains_key(expected), "{expected}: {said:?}");
        }
        let house = said["Too close to a house"];
        let beside = sim
            .buildings
            .iter()
            .any(|b| chebyshev(w, b.tile, house) <= 2);
        assert!(beside);
        // The rest of them, wherever they are.
        for r in [
            Refusal::TooFar,
            Refusal::CutsOff,
            Refusal::TownNeedsIt,
            Refusal::TooMany,
        ] {
            assert!(!why(&sim, 0, r, Spade::Dig).is_empty());
        }
    }

    #[test]
    fn it_is_only_worked_out_again_when_it_may_have_changed() {
        let (cfg, sim) = town();
        let (from, to) = around(&sim, 20);
        let mut kept = Digging::default();
        let dig = Spade::Dig;
        assert!(kept.look(&sim, &cfg, dig, (from, to), 1.0));
        assert!(!kept.look(&sim, &cfg, dig, (from, to), 1.1));
        assert!(
            !kept.look(&sim, &cfg, dig, (from + 0.2, to + 0.2), 1.2),
            "within a tile"
        );
        assert!(
            kept.look(&sim, &cfg, dig, (from + 3.0, to + 3.0), 1.3),
            "the view moved"
        );
        assert!(
            kept.look(&sim, &cfg, dig, (from + 3.0, to + 3.0), 2.5),
            "time went by"
        );
        let other = Spade::Step(Way::Up);
        assert!(kept.look(&sim, &cfg, other, (from + 3.0, to + 3.0), 2.6));
    }

    #[test]
    fn with_level_only_what_cannot_be_leveled_is_red_and_says_why() {
        let (cfg, mut sim) = town();
        let (from, to) = around(&sim, 30);
        let w = sim.world.width();
        let mut said = std::collections::BTreeSet::new();
        let mut open = 0;
        for height in [None, Some(0), Some(1)] {
            let spade = height.map_or(Spade::Step(Way::Up), Spade::Level);
            let g = Ground::of(&sim, &cfg, spade, from, to);
            let near = |t: &u32| chebyshev(w, *t, sim.camp.tile) <= 28;
            for t in (0..sim.world.len() as u32).filter(near).collect::<Vec<_>>() {
                let i = t as usize;
                if !sim.world.is_known(i) || sim.world.terrain_at(i).is_water() {
                    continue;
                }
                let (x, y) = ((t % w) as i32, (t / w) as i32);
                let on = |r: &(i32, i32, i32)| r.1 == y && (r.0..r.0 + r.2).contains(&x);
                let red = g.red.iter().any(on);
                let Some(height) = height else {
                    open += u32::from(!red);
                    continue;
                };
                if sim.world.level_at(i) == height {
                    assert!(!red, "{t} is as it should be");
                    continue;
                }
                let can = sim.can_level(t, height, &cfg);
                if let Err(r) = can {
                    said.insert(why(&sim, t, r, spade));
                }
                assert_eq!(red, can.is_err(), "{t}: {can:?}");
            }
        }
        assert!(open > 100, "{open}");
        for words in &said {
            assert!(words.split(' ').count() <= 5, "{words}");
        }
        for expected in ["A tree is here", "Too close to a house"] {
            assert!(said.contains(expected), "{expected}: {said:?}");
        }
    }
}
