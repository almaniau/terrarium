//! P2 of the explore-and-fog plan: villagers make trips past the edge of the
//! known land, more of them as the town grows, and tell of new islands.

use std::collections::BTreeMap;

use terrarium_core::ai::Action;
use terrarium_core::away::LetterBody;
use terrarium_core::chronicle::Event;
use terrarium_core::explore::trips_per_day;
use terrarium_core::path::passable;
use terrarium_core::player::{Command, Rejection};
use terrarium_core::regions::{GRID, Side};
use terrarium_core::{SimConfig, SimState, Terrain, World, save};

fn fast() -> SimConfig {
    let mut c = SimConfig::embedded().unwrap().with_fast_clock();
    // Nobody comes or goes, so the runs are about exploring only.
    c.life.enabled = false;
    c
}

fn known(w: &World) -> usize {
    (0..w.len()).filter(|&i| w.is_known(i)).count()
}

/// The islands (but home) where someone has seen more than sea and sand.
fn seen_islands(w: &World) -> Vec<Side> {
    let side = w.width() / GRID;
    let mut out: Vec<Side> = (0..w.len())
        .filter(|&i| w.is_known(i))
        .filter(|&i| {
            let t = w.terrain_at(i);
            !t.is_water() && t != Terrain::Sand
        })
        .filter_map(|i| {
            let (x, y) = w.xy(i);
            Side::of((x / side, y / side))
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn sightings(s: &SimState) -> Vec<Side> {
    let mut v: Vec<Side> = s
        .chronicle
        .entries()
        .filter_map(|e| match &e.event {
            Event::Sighted { side, .. } => Some(*side),
            _ => None,
        })
        .collect();
    v.sort_unstable();
    v
}

#[test]
fn trips_come_more_often_as_the_town_grows() {
    let e = SimConfig::embedded().unwrap().explore;
    assert_eq!(trips_per_day(1, 0, &e), 1, "even the smallest town looks");
    let mut last = 0;
    for town in (4..=80).step_by(4) {
        let n = trips_per_day(town / 2, town / 2, &e);
        assert!(n >= last, "{town}: {n} after {last}");
        last = n;
    }
    assert!(trips_per_day(16, 12, &e) > trips_per_day(8, 0, &e));
    assert!(
        trips_per_day(9, 7, &e) > trips_per_day(9, 0, &e),
        "buildings count"
    );
    assert_eq!(trips_per_day(500, 500, &e), e.max_trips_per_day);
}

#[test]
fn explorers_uncover_land_and_it_stays_known() {
    let c = fast();
    let mut s = SimState::new(42, &c).unwrap();
    let start = known(&s.world);
    let mut before = s.world.clone();
    let mut explored = false;
    for _ in 0..40 {
        for _ in 0..1_000 {
            s.step(&c);
            explored |= s.villagers.iter().any(|v| v.task.action == Action::Explore);
            assert!(
                s.villagers
                    .iter()
                    .all(|v| s.world.is_known(v.tile as usize)),
                "everyone stands on land someone has seen"
            );
        }
        assert!(
            (0..s.world.len()).all(|i| !before.is_known(i) || s.world.is_known(i)),
            "known land stays known"
        );
        before = s.world.clone();
    }
    assert!(explored, "nobody went exploring");
    let found = known(&s.world) - start;
    assert!(found > 1_000, "{found} tiles found");
    assert!(s.world.availability_consistent());
}

#[test]
fn the_first_sight_of_each_island_brings_one_letter_and_one_line() {
    let c = fast();
    let mut s = SimState::new(42, &c).unwrap();
    for _ in 0..80_000 {
        s.step(&c);
    }
    let seen = seen_islands(&s.world);
    assert!(!seen.is_empty(), "no island seen yet");
    assert_eq!(sightings(&s), seen, "one line for each island seen");
    let mut letters: BTreeMap<Side, usize> = BTreeMap::new();
    for l in s.mailbox.letters() {
        if let LetterBody::Sighted { side, name, .. } = &l.body {
            assert!(!name.is_empty());
            *letters.entry(*side).or_default() += 1;
        }
    }
    assert_eq!(letters.keys().copied().collect::<Vec<_>>(), seen);
    assert!(letters.values().all(|&n| n == 1), "{letters:?}");
}

#[test]
fn explorers_come_home() {
    let c = fast();
    let mut s = SimState::new(42, &c).unwrap();
    let w = s.world.width();
    let far = |s: &SimState, t: u32| {
        let c = s.camp.tile;
        (t % w).abs_diff(c % w).max((t / w).abs_diff(c / w))
    };
    let mut furthest = 0;
    let mut out: Option<u32> = None;
    let mut home = 0;
    for _ in 0..40_000 {
        s.step(&c);
        match out {
            None => {
                out = s
                    .villagers
                    .iter()
                    .find(|v| v.task.action == Action::Explore)
                    .map(|v| v.id);
            }
            Some(id) => {
                let v = s.villager(id).unwrap();
                furthest = furthest.max(far(&s, v.tile));
                if v.task.action != Action::Explore && far(&s, v.tile) <= 4 {
                    home += 1;
                    out = None;
                }
            }
        }
    }
    assert!(home >= 2, "{home} trips ended at home");
    assert!(furthest > 40, "went only {furthest} tiles out");
}

#[test]
fn exploring_is_the_same_after_a_save_in_the_middle_of_a_trip() {
    let c = fast();
    let mut s = SimState::new(42, &c).unwrap();
    let mut t = 0;
    while !s.villagers.iter().any(|v| v.task.action == Action::Explore) {
        s.step(&c);
        t += 1;
        assert!(t < 30_000, "nobody went exploring");
    }
    for _ in 0..300 {
        s.step(&c);
    }
    let mut loaded = save::decode(&save::encode(&s, 0).unwrap(), &c).unwrap().sim;
    assert_eq!(loaded.hash(), s.hash());
    for _ in 0..10_000 {
        s.step(&c);
        loaded.step(&c);
    }
    assert_eq!(loaded.hash(), s.hash());
}

#[test]
fn quiet_days_explore_too() {
    let c = fast();
    let mut s = SimState::new(42, &c).unwrap();
    s.step(&c);
    let before = known(&s.world);
    let tiles: Vec<u32> = s.villagers.iter().map(|v| v.tile).collect();
    for _ in 0..10 {
        s.quiet_day(&c);
    }
    let found = known(&s.world) - before;
    assert!(found > 1_000, "{found} tiles found in ten quiet days");
    assert_eq!(sightings(&s), seen_islands(&s.world));
    let after: Vec<u32> = s.villagers.iter().map(|v| v.tile).collect();
    assert_eq!(tiles, after, "nobody really walks on a quiet day");
}

#[test]
fn a_moved_save_starts_exploring() {
    let c = fast();
    let bytes = include_bytes!("fixtures/v9_seed42.sav");
    let mut s = save::decode(bytes, &c).unwrap().sim;
    let before = known(&s.world);
    for _ in 0..20_000 {
        s.step(&c);
    }
    assert!(known(&s.world) > before, "nobody went exploring");
}

#[test]
fn no_power_reaches_land_nobody_has_seen() {
    let c = fast();
    let mut s = SimState::new(42, &c).unwrap();
    s.step(&c);
    let w = &s.world;
    let unseen = (0..w.len() as u32)
        .find(|&t| !w.is_known(t as usize) && passable(w, t))
        .unwrap();
    // On the border, half the brush lies over unseen land.
    let border = (0..w.len())
        .find(|&t| {
            let g = |i: usize| w.terrain_at(i) == Terrain::Grass;
            w.is_known(t) && g(t) && w.neighbors4(t).any(|n| !w.is_known(n))
        })
        .map(|t| t as u32);
    let before = s.world.clone();
    for (tile, refused) in [(Some(unseen), true), (border, false)] {
        let Some(tile) = tile else { continue };
        for cmd in [
            Command::Terraform { tile, raise: true },
            Command::Terraform { tile, raise: false },
        ] {
            s.overseer.grant(1_000, &c.economy);
            s.command(cmd);
            s.step(&c);
            for o in s.take_outcomes() {
                if refused {
                    assert_eq!(o.result, Err(Rejection::Unseen), "{cmd:?}");
                }
            }
        }
    }
    let same = |i: usize| {
        before.terrain_at(i) == s.world.terrain_at(i)
            && before.elevation_at(i) == s.world.elevation_at(i)
    };
    assert!((0..before.len()).all(|i| before.is_known(i) || same(i)));
}
