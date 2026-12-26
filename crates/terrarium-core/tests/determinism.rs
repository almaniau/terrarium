//! Section 10 gate: same seed + same inputs = identical world hash after N ticks.

use terrarium_core::{SimConfig, SimState};

fn run(seed: u64, ticks: u64) -> SimState {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let mut s = SimState::new(seed, &cfg).unwrap();
    for _ in 0..ticks {
        s.step(&cfg);
    }
    s
}

#[test]
fn same_seed_same_hash_after_ticks() {
    assert_eq!(run(7, 2_000).hash(), run(7, 2_000).hash());
}

#[test]
fn different_seeds_diverge() {
    assert_ne!(run(7, 100).hash(), run(8, 100).hash());
}

#[test]
fn ticking_changes_state() {
    assert_ne!(run(7, 0).hash(), run(7, 1).hash());
}

/// Pinned hash. CI runs this on Windows, macOS, and Linux, so it fails if
/// worldgen or the sim stops being bit-identical across platforms.
/// If you change worldgen, the sim, or data/*.ron on purpose, update the
/// constant and say so in the commit message: existing saves are unaffected
/// (they store tiles), but new worlds from a given seed will differ.
#[test]
fn golden_hash_seed_42_after_1000_ticks() {
    let mut s = run(42, 1_000);
    let h = s.hash();
    assert_eq!(h, 0x25CD_23A0_1110_9B7D, "got 0x{h:016X}");
    // What is about around the town (v21) changes nothing else in it.
    s.notes = Default::default();
    assert_eq!(s.hash(), 0xC931_6C0A_251F_CCCC, "as before the field notes");
}
