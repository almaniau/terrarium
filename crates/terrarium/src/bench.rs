//! Headless benchmark (`--bench [TICKS]`): no window, no GPU.
//! M1 has no villagers yet, so this measures worldgen, the base sim tick, and
//! save/load. The 500-villager run in Section 7 starts with M2.

use std::time::Instant;

use terrarium_core::{SimConfig, SimState, save};

use crate::debug::{heap_bytes, process_rss_bytes};

pub fn run(cfg: &SimConfig, seed: u64, ticks: u64) {
    let t = Instant::now();
    let mut sim = SimState::new(seed, cfg).expect("embedded config produces a valid world");
    let gen_ms = t.elapsed().as_secs_f64() * 1e3;

    let mut samples: Vec<u32> = Vec::with_capacity(ticks as usize);
    let run_start = Instant::now();
    for _ in 0..ticks {
        let t = Instant::now();
        sim.step(cfg);
        samples.push(t.elapsed().as_nanos().min(u128::from(u32::MAX)) as u32);
    }
    let run_s = run_start.elapsed().as_secs_f64();
    samples.sort_unstable();
    let pct = |q: f64| {
        let i = ((samples.len() as f64 - 1.0) * q).round() as usize;
        f64::from(samples.get(i).copied().unwrap_or(0)) / 1e3
    };
    let mean_us =
        samples.iter().map(|&s| f64::from(s)).sum::<f64>() / samples.len().max(1) as f64 / 1e3;

    let t = Instant::now();
    let bytes = save::encode(&sim, 0).expect("encode");
    let encode_ms = t.elapsed().as_secs_f64() * 1e3;
    let t = Instant::now();
    let loaded = save::decode(&bytes).expect("decode");
    let decode_ms = t.elapsed().as_secs_f64() * 1e3;
    assert_eq!(
        loaded.sim.hash(),
        sim.hash(),
        "save round-trip changed the world"
    );

    let in_game_days =
        ticks as f64 / f64::from(terrarium_core::sim::TICKS_PER_SECOND) / (20.0 * 60.0);
    println!("terrarium bench (M1: terrain + ecology, 0 villagers)");
    println!("  seed               {seed}");
    println!(
        "  world              {}x{}",
        sim.world.width(),
        sim.world.height()
    );
    println!("  worldgen           {gen_ms:.1} ms");
    println!("  ticks              {ticks} ({in_game_days:.2} in-game days at 20 min/day)");
    println!(
        "  tick us            mean {mean_us:.2}  p50 {:.2}  p99 {:.2}  max {:.2}",
        pct(0.5),
        pct(0.99),
        pct(1.0)
    );
    println!(
        "  throughput         {:.0} ticks/s",
        ticks as f64 / run_s.max(1e-9)
    );
    println!(
        "  save               {:.1} KiB  encode {encode_ms:.2} ms  decode+validate {decode_ms:.2} ms",
        bytes.len() as f64 / 1024.0
    );
    println!(
        "  memory             heap {:.1} MiB  process {:.1} MiB",
        heap_bytes() as f64 / 1_048_576.0,
        process_rss_bytes().unwrap_or(0) as f64 / 1_048_576.0
    );
    println!("  world hash         0x{:016X}", sim.hash());
}
