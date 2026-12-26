//! What is left of the powers old saves may still hold.

use terrarium_core::hash::Fnv64;
use terrarium_core::player::{Command, PowerKind, Rejection};
use terrarium_core::save;
use terrarium_core::terrain::Resource;
use terrarium_core::{SimConfig, SimState};

const V2_FIXTURE: &[u8] = include_bytes!("fixtures/v2_seed42.sav");
const V3_FIXTURE: &[u8] = include_bytes!("fixtures/v3_seed42.sav");

fn new_sim(seed: u64) -> (SimConfig, SimState) {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let s = SimState::new(seed, &cfg).unwrap();
    (cfg, s)
}

fn steps(s: &mut SimState, cfg: &SimConfig, n: u64) {
    for _ in 0..n {
        s.step(cfg);
    }
}

#[test]
fn nobody_sends_for_travelers_any_more() {
    let (cfg, mut s) = new_sim(42);
    s.overseer.grant(1_000, &cfg.economy);
    let (had, n) = (s.overseer.sprigs(), s.villagers.len());
    s.command(Command::SendTraveler);
    s.step(&cfg);
    assert_eq!(s.take_outcomes()[0].result, Err(Rejection::Retired));
    assert_eq!((s.overseer.sprigs(), s.villagers.len()), (had, n));
}

// ---------------------------------------------------------------- saves

/// The harvest was blessed in an old save: it lasts as long as it was paid
/// for, near the camp only, and then it is over.
#[test]
fn a_blessing_in_an_old_save_runs_out() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let mut s = save::decode_unmoved(V3_FIXTURE, &cfg).unwrap().sim;
    let mut plain = s.clone();
    plain.player = terrarium_core::player::PlayerState::new();
    let grown = |s: &mut SimState| {
        s.villagers.clear();
        for i in 0..s.world.len() {
            while s.world.resource_at(i) == Resource::Berries && s.world.amount_at(i) > 0 {
                s.world.take_resource(i);
            }
        }
        steps(s, &cfg, 6_000);
        let bush = |&i: &usize| s.world.resource_at(i) == Resource::Berries;
        let all = (0..s.world.len()).filter(bush);
        all.map(|i| u32::from(s.world.amount_at(i))).sum::<u32>()
    };
    assert!(grown(&mut s) > grown(&mut plain));
    steps(&mut s, &cfg, 3 * u64::from(cfg.time.ticks_per_day));
    assert!(s.player.effects().is_empty());
}

#[test]
fn queued_command_survives_save_and_load() {
    let (cfg, mut a) = new_sim(42);
    let tile = a.camp.tile + 12;
    let serial = a.command(Command::Terraform { tile, raise: true });
    let mut b = save::decode(&save::encode(&a, 0).unwrap(), &cfg)
        .unwrap()
        .sim;
    assert_eq!(b.player.pending().count(), 1);
    b.step(&cfg);
    let said = b.take_outcomes();
    assert_eq!(
        (said[0].serial, said[0].power),
        (serial, PowerKind::Terraform)
    );
    assert_eq!(said[0].result, Err(Rejection::Retired));
    assert!(b.take_outcomes().is_empty(), "outcomes are drained");
    a.step(&cfg);
    for _ in 0..3_000 {
        a.step(&cfg);
        b.step(&cfg);
    }
    assert_eq!(a.hash(), b.hash());
    assert_eq!(a.villagers.len(), b.villagers.len());
}

#[test]
fn v2_save_loads_with_default_player_state() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let loaded = save::decode_unmoved(V2_FIXTURE, &cfg).expect("v2 fixture must still load");
    let s = &loaded.sim;
    assert_eq!(loaded.saved_at_unix, 1_765_000_000);
    assert_eq!(
        (s.seed, s.tick, s.villagers.len(), s.buildings.len()),
        (42, 2_000, 8, 4)
    );
    // Checksums printed by examples/write_fixture.rs when the fixture was made.
    assert_eq!(s.world.hash(), 0x5C71_9192_030B_8316);
    let mut v = Fnv64::new();
    for x in &s.villagers {
        v.u32(x.id);
        v.u32(x.tile);
        for n in x.needs {
            v.u32(n);
        }
    }
    assert_eq!(v.finish(), 0xB2DF_8369_57C8_D48C);
    assert_eq!(
        (s.camp.tile, s.camp.food, s.camp.wood, s.camp.stone),
        (32543, 43, 32, 20)
    );
    assert_eq!(s.overseer.sprigs(), cfg.economy.start);
    assert!(s.player.effects().is_empty());
}

#[test]
fn v3_save_keeps_player_state_exactly() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let loaded = save::decode_unmoved(V3_FIXTURE, &cfg).expect("v3 fixture must load");
    let mut s = loaded.sim;
    // Printed by examples/write_fixture.rs when the fixture was made. (The
    // whole-sim hash changed in v4, which adds lineage and the chronicle.)
    assert_eq!(s.world.hash(), 0x19F7_F420_8E3A_F940);
    assert_eq!(s.overseer.sprigs(), 36);
    assert_eq!(s.player.effects().len(), 1, "blessing still active");
    assert_eq!(
        s.player.pending().collect::<Vec<_>>(),
        vec![Command::DropCache]
    );
    s.step(&cfg);
    let out = s.take_outcomes();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].result, Err(Rejection::Retired));
    assert_eq!(s.overseer.sprigs(), 36, "and costs nothing");
}
