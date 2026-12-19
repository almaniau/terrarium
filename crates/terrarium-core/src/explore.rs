//! Exploring (explore and fog, P2): the known land grows as villagers make
//! trips to its edge, more of them as the town grows.
//!
//! An explorer only ever walks on known land: they walk to the edge, see
//! what lies within `sight`, and go on from there to the next edge, until
//! the trip is long enough and they walk home. One explorer is out at a
//! time. On quiet days (time away) the same trips are made, but nobody
//! really walks.

use serde::Deserialize;

use crate::ai::{self, Action, Leg, PathRequest, Stage};
use crate::away::LetterBody;
use crate::chronicle::Event;
use crate::config::SimConfig;
use crate::neighbors;
use crate::path::{Pathfinder, passable};
use crate::regions::{GRID, Side};
use crate::sim::SimState;
use crate::terrain::Terrain;
use crate::villager::{NEED_MAX, NeedKind, Trait, Villager};
use crate::world::World;

/// Tunables from `data/explore.ron`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ExploreConfig {
    /// How far an explorer sees, in tiles.
    pub sight: u32,
    /// Tiles walked past the first edge before turning home.
    pub trip_tiles: u32,
    /// Villagers and finished buildings per daily trip.
    pub town_per_trip: u32,
    pub max_trips_per_day: u32,
}

/// What a trip is worth against other work: an urgent need (hunger, sleep)
/// still turns an explorer around.
const TRIP_SCORE: u32 = 400;

/// Walking cost of a tile of open grass, as the path finder counts it.
const STEP: u32 = 10;

/// Trips a day for a town of this size.
pub fn trips_per_day(population: u32, buildings: u32, cfg: &ExploreConfig) -> u32 {
    ((population + buildings) / cfg.town_per_trip).clamp(1, cfg.max_trips_per_day)
}

fn trips(s: &SimState, cfg: &SimConfig) -> u32 {
    let built = s.buildings.iter().filter(|b| b.complete()).count() as u32;
    trips_per_day(s.villagers.len() as u32, built, &cfg.explore)
}

/// Ticks from one trip to the next.
pub(crate) fn pause(s: &SimState, cfg: &SimConfig) -> u64 {
    u64::from(cfg.time.ticks_per_day / trips(s, cfg)).max(1)
}

/// The way to the next edge of the known land, last step first, for a trip
/// with `left` tiles to go. More land to see is worth a detour of all that
/// is left; the sea is for when there is none.
fn next_edge(world: &World, pf: &mut Pathfinder, from: u32, left: u32) -> Option<Vec<u32>> {
    pf.find_edge(world, from, left * STEP)
}

/// One tick of exploring: the explorer out there looks around and goes on,
/// or somebody sets out when a trip is due.
pub(crate) fn step(s: &mut SimState, cfg: &SimConfig) {
    if !s.world.has_unknown() {
        return;
    }
    let mut out = false;
    for i in 0..s.villagers.len() {
        if s.villagers[i].task.action == Action::Explore {
            out = true;
            let at = s.villagers[i].tile;
            look(s, i, at, cfg);
            if s.villagers[i].task.stage == Stage::Work {
                go_on(s, i);
            }
        }
    }
    if !out && s.tick >= s.next_trip {
        set_out(s, cfg);
    }
}

/// Villager `i` sees the land around `tile`. The first to see more of an
/// island than its sea and sand writes home about it.
fn look(s: &mut SimState, i: usize, tile: u32, cfg: &SimConfig) {
    let found = s.world.unknown_near(tile, cfg.explore.sight);
    if found.is_empty() {
        return;
    }
    let side = s.world.width() / GRID;
    let inland = |w: &World, t: u32| {
        let land = w.terrain_at(t as usize);
        !land.is_water() && land != Terrain::Sand
    };
    let mut islands: Vec<(u32, u32)> = found
        .iter()
        .filter(|&&t| inland(&s.world, t))
        .map(|&t| {
            let (x, y) = s.world.xy(t as usize);
            (x / side, y / side)
        })
        .collect();
    islands.sort_unstable();
    islands.dedup();
    islands.retain(|&(gx, gy)| {
        let w = &s.world;
        !(gy * side..(gy + 1) * side)
            .flat_map(|y| (gx * side..(gx + 1) * side).map(move |x| (x, y)))
            .map(|(x, y)| w.idx(x, y))
            .any(|t| w.is_known(t) && inland(w, t as u32))
    });
    let pf = s.rt.pf.as_mut().expect("runtime initialized");
    pf.reveal(&mut s.world, &found);
    let (id, name) = (s.villagers[i].id, s.villagers[i].name.clone());
    for side in islands.into_iter().filter_map(Side::of) {
        s.chronicle.push(
            s.tick,
            Event::Sighted {
                id,
                name: name.clone(),
                side,
            },
        );
        let body = LetterBody::Sighted {
            id,
            name: name.clone(),
            side,
        };
        neighbors::deliver(s, body, cfg);
    }
}

/// Explorer `i` stands at an edge and has looked around: on to the next one
/// while the trip lasts, else home. `task.timer` counts the tiles left.
fn go_on(s: &mut SimState, i: usize) {
    let pf = s.rt.pf.as_mut().expect("runtime initialized");
    let v = &mut s.villagers[i];
    if let Some(path) = next_edge(&s.world, pf, v.tile, v.task.timer)
        && path.len() as u32 <= v.task.timer
    {
        v.task.timer -= path.len() as u32;
        v.task.target = path.first().copied();
        v.path = path;
        v.task.stage = Stage::Walk(Leg::Target);
        return;
    }
    v.task.target = Some(s.camp.tile);
    v.task.stage = Stage::AwaitPath(Leg::Camp);
    s.path_queue.push_back(PathRequest {
        villager: v.id,
        serial: v.task.serial,
        from: v.tile,
        to: s.camp.tile,
    });
}

/// How keen a villager is on a trip: the curious first, then whoever is
/// best fed and rested. None for children and anyone hungry, tired, or
/// carrying something.
fn keen(v: &Villager, tick: u64, cfg: &SimConfig) -> Option<(bool, u32, std::cmp::Reverse<u32>)> {
    let fit = v.need(NeedKind::Food).min(v.need(NeedKind::Rest));
    let ready = !v.is_child(tick, cfg) && v.carrying.is_none() && fit >= NEED_MAX / 2;
    ready.then(|| (v.has_trait(Trait::Curious), fit, std::cmp::Reverse(v.id)))
}

/// Somebody with time on their hands sets out for the nearest edge. With
/// nobody free it is tried again next tick; with no edge left to reach, not
/// until the next trip is due.
fn set_out(s: &mut SimState, cfg: &SimConfig) {
    let free = |v: &Villager| matches!(v.task.action, Action::Idle | Action::Wander) && !v.sleeping;
    let Some(i) = (0..s.villagers.len())
        .filter(|&i| free(&s.villagers[i]))
        .filter_map(|i| Some((keen(&s.villagers[i], s.tick, cfg)?, i)))
        .max()
        .map(|(_, i)| i)
    else {
        return;
    };
    s.next_trip = s.tick + pause(s, cfg);
    let pf = s.rt.pf.as_mut().expect("runtime initialized");
    let v = &mut s.villagers[i];
    let Some(path) = next_edge(&s.world, pf, v.path_origin(), cfg.explore.trip_tiles) else {
        return;
    };
    ai::end_task(v, &mut s.rt.claims);
    ai::begin(v, Action::Explore, TRIP_SCORE, path.first().copied());
    v.task.timer = cfg.explore.trip_tiles;
    v.task.stage = Stage::Walk(Leg::Target);
    v.path = path;
}

/// A quiet day's trips, made from beside the camp without anybody walking.
pub(crate) fn quiet_day(s: &mut SimState, cfg: &SimConfig) {
    if !s.world.has_unknown() {
        return;
    }
    s.sync_structures();
    s.world.refresh_passage();
    let w = &s.world;
    let Some(start) = (0..w.len() as u32)
        .filter(|&t| crate::path::beside(w, t, s.camp.tile))
        .find(|&t| passable(w, t))
    else {
        return;
    };
    for _ in 0..trips(s, cfg) {
        let Some(i) = (0..s.villagers.len())
            .filter_map(|i| Some((keen(&s.villagers[i], s.tick, cfg)?, i)))
            .max()
            .map(|(_, i)| i)
        else {
            return;
        };
        let mut at = start;
        let mut left = None;
        loop {
            let pf = s.rt.pf.as_mut().expect("runtime initialized");
            let Some(path) = next_edge(&s.world, pf, at, left.unwrap_or(cfg.explore.trip_tiles))
            else {
                break;
            };
            let long = path.len() as u32;
            // The walk out to the first edge is free, as on a real trip.
            left = match left {
                None => Some(cfg.explore.trip_tiles),
                Some(n) if long <= n => Some(n - long),
                Some(_) => break,
            };
            for &t in path.iter().rev() {
                look(s, i, t, cfg);
                at = t;
            }
        }
        if left.is_none() {
            break;
        }
    }
    s.next_trip = s.tick + pause(s, cfg);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camp;

    /// A town whose known land ends `r` tiles from camp.
    fn hemmed_in(r: u32) -> (SimConfig, SimState) {
        let mut cfg = SimConfig::embedded().unwrap().with_fast_clock();
        cfg.life.enabled = false;
        // Nobody goes exploring, so the land stays as small as it is.
        let mut s = SimState::new(42, &cfg).unwrap();
        s.next_trip = u64::MAX;
        let (w, c) = (s.world.width(), s.camp.tile);
        s.world.know_only(|t| camp::chebyshev(w, t, c) <= r);
        (cfg, s)
    }

    #[test]
    fn nobody_builds_works_or_wanders_past_the_known_land() {
        let (cfg, mut s) = hemmed_in(8);
        s.camp.wood = 5_000;
        s.camp.stone = 5_000;
        for _ in 0..30_000 {
            s.camp.food = 500;
            s.step(&cfg);
            for v in &s.villagers {
                assert!(s.world.is_known(v.tile as usize), "{} strayed", v.name);
                if matches!(
                    v.task.action,
                    Action::Wander | Action::Forage | Action::Chop
                ) {
                    let t = v.task.target.unwrap();
                    assert!(s.world.is_known(t as usize), "{:?}", v.task.action);
                }
            }
        }
        assert!(!s.buildings.is_empty(), "there is room for something");
        for b in &s.buildings {
            for t in camp::footprint(&s.world, b.kind, b.tile) {
                assert!(s.world.is_known(t as usize), "a {}", b.kind.name());
            }
        }
    }

    /// Grass, with unknown sea close by to the west and unknown land further
    /// off to the east.
    #[test]
    fn land_is_worth_a_detour_but_not_any_detour() {
        let n = 64 * 64;
        let sea = |i: usize| i % 64 < 10;
        let mut w = World::new(
            64,
            64,
            crate::world::Layers {
                elevation: vec![128; n],
                moisture: vec![128; n],
                terrain: (0..n)
                    .map(|i| {
                        if sea(i) {
                            Terrain::ShallowWater
                        } else {
                            Terrain::Grass
                        }
                    })
                    .collect(),
                resource: vec![crate::terrain::Resource::None; n],
                amount: vec![0; n],
                wood: vec![0; n],
            },
        )
        .unwrap();
        w.know_only(|t| (10..40).contains(&(t % 64)));
        let mut pf = Pathfinder::new(n, 0);
        let from = w.idx(20, 32) as u32;
        let end = |p: Option<Vec<u32>>| p.unwrap()[0] % 64;
        assert_eq!(end(pf.find_edge(&w, from, 10 * STEP)), 39, "the land");
        assert_eq!(end(pf.find_edge(&w, from, 5 * STEP)), 10, "the sea");
        w.know_only(|_| true);
        assert_eq!(pf.find_edge(&w, from, 5 * STEP), None, "all is known");
    }

    /// Labels extended find by find lead to the same answers as labels made
    /// afresh from the land known now.
    #[test]
    fn found_land_joins_the_walkable_land_as_if_labeled_afresh() {
        let (_, mut s) = hemmed_in(4);
        let n = s.world.len() as u32;
        let mut pf = Pathfinder::new(n as usize, 0);
        let mut rng = crate::rng::SplitMix64::new(7);
        let (w, home) = (s.world.width(), s.camp.tile);
        let start =
            (0..n).find(|&t| crate::path::beside(&s.world, t, home) && passable(&s.world, t));
        let start = start.unwrap();
        pf.components(&s.world);
        let (mut near, mut far) = (0, 0);
        for round in 0..150 {
            // Patches all around home, often apart from each other at first.
            let (dx, dy) = (rng.below(81) as i32 - 40, rng.below(81) as i32 - 40);
            let spot = (home as i32 + dy * w as i32 + dx) as u32;
            let found = s.world.unknown_near(spot, 4);
            pf.reveal(&mut s.world, &found);
            let mut afresh = Pathfinder::new(n as usize, 0);
            for _ in 0..4 {
                let (dx, dy) = (rng.below(51) as i32 - 25, rng.below(51) as i32 - 25);
                let to = (home as i32 + dy * w as i32 + dx) as u32;
                let a = pf.find(&s.world, start, to, u32::MAX);
                assert_eq!(
                    a,
                    afresh.find(&s.world, start, to, u32::MAX),
                    "round {round}"
                );
                if a.is_some() { near += 1 } else { far += 1 }
            }
            assert!(
                pf.components(&s.world) == afresh.components(&s.world),
                "round {round}"
            );
        }
        assert!(near > 50 && far > 50, "{near} in reach, {far} not");
    }

    #[test]
    fn every_building_site_lies_wholly_on_known_land() {
        use crate::camp::BuildingKind;
        let mut sites = 0;
        for r in 3..=12 {
            let (cfg, s) = hemmed_in(r);
            let mut pf = Pathfinder::new(s.world.len(), 0);
            for kind in [BuildingKind::Hut, BuildingKind::Farm, BuildingKind::Well] {
                let Some(t) =
                    camp::find_site(&s.world, &s.camp, &[], kind, &cfg.buildings, &mut pf)
                else {
                    continue;
                };
                sites += 1;
                for f in camp::footprint(&s.world, kind, t) {
                    assert!(s.world.is_known(f as usize), "{} at edge {r}", kind.name());
                }
                if kind == BuildingKind::Farm {
                    let fields = camp::around(&s.world, kind, t)
                        .into_iter()
                        .filter(|&f| camp::fieldable(&s.world, f))
                        .filter(|&f| s.world.is_known(f as usize))
                        .count() as u32;
                    assert!(
                        fields >= cfg.buildings.farm_min_fields,
                        "edge {r}: {fields}"
                    );
                }
            }
        }
        assert!(sites > 10, "only {sites} sites to look at");
    }

    #[test]
    fn the_curious_go_first_and_the_hungry_stay_home() {
        let (cfg, s) = hemmed_in(8);
        let mut v = s.villagers[0].clone();
        v.spawn_tick = 0;
        v.needs = [NEED_MAX; 4];
        v.carrying = None;
        v.traits = vec![Trait::Curious];
        let mut other = v.clone();
        other.id += 1;
        other.traits = vec![Trait::Lazy];
        v.needs[NeedKind::Rest as usize] = NEED_MAX * 6 / 10;
        assert!(keen(&v, 0, &cfg) > keen(&other, 0, &cfg));
        v.needs[NeedKind::Food as usize] = NEED_MAX / 3;
        assert_eq!(keen(&v, 0, &cfg), None);
    }
}
