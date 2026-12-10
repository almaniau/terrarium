//! M2: villagers, the camp, huts, and migration of M1 (v1) saves.

use terrarium_core::ai;
use terrarium_core::hash::Fnv64;
use terrarium_core::save;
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
    let w = &s.world;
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

#[test]
fn villagers_stay_on_passable_tiles() {
    let (cfg, mut s) = run(3, 0);
    s.populate(24, &cfg);
    for _ in 0..12_000 {
        s.step(&cfg);
        for v in &s.villagers {
            assert!(
                terrarium_core::path::passable(&s.world, v.tile),
                "villager {} on impassable tile at tick {}",
                v.id,
                s.tick
            );
        }
    }
}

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
