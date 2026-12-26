//! M2: villagers, the camp, huts, and migration of M1 (v1) saves.

use terrarium_core::ai;
use terrarium_core::chronicle::{Entry, Event};
use terrarium_core::hash::Fnv64;
use terrarium_core::save;
use terrarium_core::time::{Hemisphere, WorldClock, days_from_civil};
use terrarium_core::villager::NeedKind;
use terrarium_core::{SimConfig, SimState, World};

const V1_FIXTURE: &[u8] = include_bytes!("fixtures/v1_seed42.sav");

fn layer_hash(w: &World, f: impl Fn(usize) -> u8) -> u64 {
    let mut h = Fnv64::new();
    for i in 0..w.len() {
        h.bytes(&[f(i)]);
    }
    h.finish()
}

#[test]
fn v1_save_migrates_with_terrain_intact_and_a_band() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let loaded = save::decode(V1_FIXTURE, &cfg).expect("v1 fixture must still load");
    let s = &loaded.sim;
    assert_eq!(loaded.saved_at_unix, 1_765_000_000);
    assert_eq!((s.seed, s.tick), (42, 100));

    // Checksums recorded from the M1 binary when the fixture was written.
    // They hold for the save as written, before it moves into the grid.
    let unmoved = save::decode_unmoved(V1_FIXTURE, &cfg).unwrap().sim;
    let w = &unmoved.world;
    assert_eq!(
        layer_hash(w, |i| w.terrain_at(i) as u8),
        0xBD58_F178_327D_C736
    );
    assert_eq!(layer_hash(w, |i| w.elevation_at(i)), 0x740B_1D76_5D6F_89A5);
    assert_eq!(
        layer_hash(w, |i| w.resource_at(i) as u8),
        0x682B_3140_D289_FCE7
    );

    assert_eq!(s.villagers.len() as u32, cfg.villagers.band_size);
    assert!(s.buildings.is_empty());

    // Deterministic, and it re-saves as the current format.
    let again = save::decode(V1_FIXTURE, &cfg).unwrap().sim;
    assert_eq!(again.hash(), s.hash());
    let resaved = save::decode(&save::encode(s, 1).unwrap(), &cfg)
        .unwrap()
        .sim;
    assert_eq!(resaved.hash(), s.hash());
}

fn run(seed: u64, ticks: u64) -> (SimConfig, SimState) {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let mut s = SimState::new(seed, &cfg).unwrap();
    for _ in 0..ticks {
        s.step(&cfg);
    }
    (cfg, s)
}

#[test]
fn starting_band_thrives_for_three_days() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let days = 3 * u64::from(cfg.time.ticks_per_day);
    for seed in [1, 42, 9001] {
        let (_, s) = run(seed, days);
        let starving = s
            .villagers
            .iter()
            .filter(|v| v.need(NeedKind::Food) == 0)
            .count();
        assert_eq!(starving, 0, "seed {seed}: starving villagers");
        assert!(
            s.buildings.iter().any(|b| b.complete()),
            "seed {seed}: no hut built in three days"
        );
        assert!(
            s.villagers.iter().all(|v| v.home.is_some()),
            "seed {seed}: someone is still homeless"
        );
        let avg_food = s
            .villagers
            .iter()
            .map(|v| u64::from(v.need(NeedKind::Food)))
            .sum::<u64>()
            / s.villagers.len() as u64;
        assert!(
            avg_food > 500_000,
            "seed {seed}: band is hungry ({avg_food})"
        );
    }
}

#[test]
fn gather_targets_are_never_shared() {
    let (cfg, mut s) = run(7, 0);
    s.populate(40, &cfg);
    for _ in 0..6_000 {
        s.step(&cfg);
        let mut targets: Vec<u32> = s.villagers.iter().filter_map(ai::claimed_tile).collect();
        let n = targets.len();
        targets.sort_unstable();
        targets.dedup();
        assert_eq!(
            targets.len(),
            n,
            "two villagers gathering one tile at tick {}",
            s.tick
        );
    }
}

/// Towns in which a child was born, or somebody stood while a house went up,
/// or who stood on open ground, where bushes, walls, and ledges closed every
/// way out: they starved beside a full store, and left.
#[test]
fn nobody_goes_hungry_for_long_beside_a_full_store() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let day = cfg.time.ticks_per_day;
    std::thread::scope(|sc| {
        let towns = [
            (132, 9, 14),
            (208, 9, 18),
            (202, 7, 19),
            (5048, 1, 3),
            (5064, 5, 21),
            (5075, 4, 9),
            (5108, 1, 3),
            (6090, 7, 13),
        ];
        for (seed, month, days) in towns {
            let cfg = &cfg;
            sc.spawn(move || {
                let mut s = SimState::new(seed, cfg).unwrap();
                let from = days_from_civil(2026, month, 2) * 86_400 + 8 * 3600;
                s.clock = WorldClock::starting_at(from, 0, Hemisphere::North);
                let mut hungry = 0;
                for t in 0..days * day {
                    s.step(cfg);
                    if t % 100 != 0 {
                        continue;
                    }
                    let full = s.camp.food as usize >= 2 * s.villagers.len();
                    let some = s.villagers.iter().any(|v| v.need(NeedKind::Food) == 0);
                    hungry = if full && some { hungry + 100 } else { 0 };
                    assert!(hungry < day / 2, "seed {seed}, day {}", t / day);
                }
            });
        }
    });
}

/// Towns that never got a house, or a farm: planned from a side of the fire
/// nobody can walk to, or with no stone anywhere near.
#[test]
fn every_town_gets_its_houses_built() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    std::thread::scope(|sc| {
        for (seed, buildings) in [(19, 4), (84, 5), (147, 4), (152, 4)] {
            let cfg = &cfg;
            sc.spawn(move || {
                let mut s = SimState::new(seed, cfg).unwrap();
                let from = days_from_civil(2026, 1, 2) * 86_400 + 8 * 3600;
                s.clock = WorldClock::starting_at(from, 0, Hemisphere::North);
                for _ in 0..100_000 {
                    s.step(cfg);
                }
                let built = s.buildings.iter().filter(|b| b.complete()).count();
                let homeless = s.villagers.iter().filter(|v| v.home.is_none()).count();
                assert!(
                    built >= buildings && homeless == 0,
                    "seed {seed}: {built} buildings, {homeless} without a home"
                );
            });
        }
    });
}

/// Towns with more ripe bushes nearby on ledges and deep in the woods than
/// anybody remembers failing at, and plenty they can walk to a little farther
/// off: everybody went for the near ones again and again, starved, and left.
#[test]
fn nobody_leaves_while_there_is_food_they_can_walk_to() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    std::thread::scope(|sc| {
        let towns = [
            (5012, 1, 5),
            (5098, 3, 6),
            (6035, 12, 6),
            (6038, 3, 20),
            (5113, 6, 16),
            (6108, 1, 20),
        ];
        for (seed, month, days) in towns {
            let cfg = &cfg;
            sc.spawn(move || {
                let mut s = SimState::new(seed, cfg).unwrap();
                let from = days_from_civil(2026, month, 2) * 86_400 + 8 * 3600;
                s.clock = WorldClock::starting_at(from, 0, Hemisphere::North);
                for _ in 0..days * cfg.time.ticks_per_day {
                    s.step(cfg);
                }
                let left = |e: &&Entry| matches!(e.event, Event::Left { .. });
                assert_eq!(s.chronicle.entries().filter(left).count(), 0, "seed {seed}");
            });
        }
    });
}

// `villagers_stay_on_passable_tiles` moved to tests/passage.rs as
// `villagers_never_walk_onto_objects_cliffs_or_rivers`: a building can now
// rise under someone's feet, so the check is on every step taken instead.

/// Saving mid-task (queued paths, claims, half-walked steps) and loading
/// must not change the future: runtime caches are rebuilt, not saved.
#[test]
fn save_mid_day_then_continue_is_identical() {
    let (cfg, mut a) = run(11, 0);
    a.populate(30, &cfg);
    for _ in 0..3_217 {
        a.step(&cfg);
    }
    let mut b = save::decode(&save::encode(&a, 0).unwrap(), &cfg)
        .unwrap()
        .sim;
    let mut c = a.clone();
    for _ in 0..9_000 {
        a.step(&cfg);
        b.step(&cfg);
        c.step(&cfg);
    }
    assert_eq!(a.hash(), b.hash());
    assert_eq!(a.hash(), c.hash());
}

/// Load must rebuild the runtime claims layer exactly. Save at many points
/// (catching villagers mid-gather, mid-delivery, and asleep) and check each
/// loaded copy tracks the original, which keeps its live runtime throughout.
#[test]
fn save_anywhere_then_continue_is_identical() {
    let (cfg, mut a) = run(23, 0);
    a.populate(40, &cfg);
    for _ in 0..12 {
        for _ in 0..733 {
            a.step(&cfg);
        }
        let mut b = save::decode(&save::encode(&a, 0).unwrap(), &cfg)
            .unwrap()
            .sim;
        let at = a.tick;
        for _ in 0..1_500 {
            a.step(&cfg);
            b.step(&cfg);
        }
        assert_eq!(a.hash(), b.hash(), "diverged after a save at tick {at}");
    }
}
