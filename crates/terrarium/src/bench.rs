//! Headless benchmark (`--bench [TICKS] [--villagers N]`): no window, no
//! GPU. Measures worldgen, the sim tick with a full population and the
//! player doing something every in-game hour, save/load, and catching up on
//! the longest absence that is not simply rested. Section 7 targets: tick
//! mean under 2 ms and p99 under 10 ms with 500 villagers; catching up
//! within about 20 s.

use std::collections::BTreeMap;
use std::time::Instant;

use terrarium_core::away::{AwayPlan, CatchUp};
use terrarium_core::land::Job;
use terrarium_core::people::GIFTS;
use terrarium_core::player::Command;
use terrarium_core::villager::NeedKind;
use terrarium_core::{SimConfig, SimState, save};

use crate::debug::{heap_bytes, process_rss_bytes};

const TARGET_MEAN_US: f64 = 2_000.0;
const TARGET_P99_US: f64 = 10_000.0;
const TARGET_CATCH_UP_S: f64 = 20.0;
/// Simulated ticks per catch-up chunk, as in the app.
const CATCH_UP_CHUNK: u64 = 64;

/// Catch a copy of `sim` up on the longest absence that is not rested
/// (every quiet day plus the full simulated window). Returns the plan and
/// the seconds it took.
fn time_catch_up(sim: &SimState, cfg: &SimConfig) -> (AwayPlan, f64) {
    let mut s = sim.clone();
    let a = &cfg.away;
    let behind = u64::from(a.max_quiet_days) * u64::from(cfg.time.ticks_per_day)
        + u64::from(a.max_simulated_hours) * cfg.time.ticks_per_hour();
    let target = s.tick + behind;
    let t = Instant::now();
    let mut c = CatchUp::begin(&mut s, target, cfg).expect("time is owed");
    let plan = c.plan();
    while !c.done() {
        c.run(&mut s, cfg, CATCH_UP_CHUNK);
    }
    c.finish(&mut s, cfg);
    (plan, t.elapsed().as_secs_f64())
}

/// A tile around the camp, another one every hour.
fn bench_tile(sim: &SimState, n: u64) -> u32 {
    let w = i64::from(sim.world.width());
    let h = i64::from(sim.world.height());
    let (cx, cy) = (i64::from(sim.camp.tile) % w, i64::from(sim.camp.tile) / w);
    let k = n as i64;
    let x = (cx + (k * 7) % 41 - 20).clamp(0, w - 1);
    let y = (cy + (k * 13) % 41 - 20).clamp(0, h - 1);
    (y * w + x) as u32
}

pub fn run(cfg: &SimConfig, seed: u64, ticks: u64, villagers: u32) {
    // Hold the population steady so the timings measure the requested size.
    let mut held = cfg.clone();
    held.life.enabled = false;
    let cfg = &held;
    let t = Instant::now();
    let mut sim = SimState::new(seed, cfg).expect("embedded config produces a valid world");
    let gen_ms = t.elapsed().as_secs_f64() * 1e3;
    let extra = villagers.saturating_sub(sim.villagers.len() as u32);
    if extra > 0 {
        sim.populate(extra, cfg);
    }

    let mut samples: Vec<u32> = Vec::with_capacity(ticks as usize);
    let mut activity: BTreeMap<&'static str, u64> = BTreeMap::new();
    let (mut applied, mut rejected) = (0u32, 0u32);
    let every = u64::from(cfg.time.ticks_per_day / 24).max(1);
    let run_start = Instant::now();
    for i in 0..ticks {
        if i % every == 0 {
            // Keep the wallet full so every power is exercised.
            sim.overseer.grant(cfg.economy.cap, &cfg.economy);
            let n = i / every;
            // What the player does every in-game hour: raise and lower land that
            // is walked on, ask for something to be done to it, give a present.
            let tile = bench_tile(&sim, n);
            match n % 4 {
                k @ (0 | 1) => drop(sim.command(Command::Terraform {
                    tile,
                    raise: k == 1,
                })),
                2 => {
                    let near = tile..tile + 8;
                    for (t, job) in near.flat_map(|t| Job::ALL.map(|j| (t, j))) {
                        match sim.mark(t, job, cfg) {
                            Ok(()) => applied += 1,
                            Err(_) => rejected += 1,
                        }
                    }
                }
                _ => {
                    let who = sim.villagers[n as usize / 4 % sim.villagers.len()].id;
                    let gift = GIFTS[n as usize / 4 % GIFTS.len()];
                    match sim.give(who, gift, cfg) {
                        Ok(_) => applied += 1,
                        Err(_) => rejected += 1,
                    }
                }
            }
        }
        let t = Instant::now();
        sim.step(cfg);
        for o in sim.take_outcomes() {
            if o.result.is_ok() {
                applied += 1;
            } else {
                rejected += 1;
            }
        }
        samples.push(t.elapsed().as_nanos().min(u128::from(u32::MAX)) as u32);
        if i % 100 == 0 {
            for v in &sim.villagers {
                *activity.entry(v.task.action.name()).or_default() += 1;
            }
        }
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
    let loaded = save::decode(&bytes, cfg).expect("decode");
    let decode_ms = t.elapsed().as_secs_f64() * 1e3;
    assert_eq!(
        loaded.sim.hash(),
        sim.hash(),
        "save round-trip changed the world"
    );

    let (away, catch_up_s) = time_catch_up(&sim, cfg);

    let tpd = f64::from(cfg.time.ticks_per_day);
    let n = sim.villagers.len().max(1);
    let avg = |k: NeedKind| {
        sim.villagers
            .iter()
            .map(|v| f64::from(v.need(k)))
            .sum::<f64>()
            / n as f64
            / 10_000.0
    };
    let weak = sim
        .villagers
        .iter()
        .filter(|v| v.need(NeedKind::Food) == 0)
        .count();
    let huts = sim.buildings.iter().filter(|b| b.complete()).count();
    println!("terrarium bench (M4: villagers, camp, huts, powers; births and deaths off)");
    println!("  seed               {seed}");
    println!(
        "  world              {}x{}",
        sim.world.width(),
        sim.world.height()
    );
    println!("  worldgen           {gen_ms:.1} ms");
    println!("  villagers          {}", sim.villagers.len());
    println!(
        "  ticks              {ticks} ({:.2} in-game days)",
        ticks as f64 / tpd
    );
    println!(
        "  tick us            mean {mean_us:.1}  p50 {:.1}  p99 {:.1}  max {:.1}",
        pct(0.5),
        pct(0.99),
        pct(1.0)
    );
    println!(
        "  throughput         {:.0} ticks/s",
        ticks as f64 / run_s.max(1e-9)
    );
    if let Some(p) = sim.path_stats() {
        println!(
            "  paths              {} searches  {} cache hits  {} failures  {} nodes",
            p.searches, p.cache_hits, p.failures, p.nodes_expanded
        );
    }
    println!(
        "  needs avg %        food {:.0}  rest {:.0}  shelter {:.0}  social {:.0}  starving {weak}",
        avg(NeedKind::Food),
        avg(NeedKind::Rest),
        avg(NeedKind::Shelter),
        avg(NeedKind::Social)
    );
    println!(
        "  camp               food {}  wood {}  stone {}  huts {huts}",
        sim.camp.food, sim.camp.wood, sim.camp.stone
    );
    let total: u64 = activity.values().sum::<u64>().max(1);
    let mut acts: Vec<_> = activity.into_iter().collect();
    acts.sort_by_key(|a| std::cmp::Reverse(a.1));
    let line: Vec<String> = acts
        .iter()
        .map(|(k, v)| format!("{k} {:.0}%", *v as f64 * 100.0 / total as f64))
        .collect();
    println!("  activity           {}", line.join(", "));
    println!("  powers             {applied} applied, {rejected} rejected");
    println!(
        "  save               {:.1} KiB  encode {encode_ms:.2} ms  decode+validate {decode_ms:.2} ms",
        bytes.len() as f64 / 1024.0
    );
    println!(
        "  catch-up           {} quiet days + {} ticks lived in {catch_up_s:.1} s",
        away.quiet_days, away.simulate
    );
    println!(
        "  memory             heap {:.1} MiB  process {:.1} MiB",
        heap_bytes() as f64 / 1_048_576.0,
        process_rss_bytes().unwrap_or(0) as f64 / 1_048_576.0
    );
    println!("  world hash         0x{:016X}", sim.hash());
    let ok = mean_us <= TARGET_MEAN_US && pct(0.99) <= TARGET_P99_US;
    println!(
        "  targets            mean <= {TARGET_MEAN_US:.0} us, p99 <= {TARGET_P99_US:.0} us: {}",
        if ok { "PASS" } else { "FAIL" }
    );
    println!(
        "  catch-up target    <= {TARGET_CATCH_UP_S:.0} s: {}",
        if catch_up_s <= TARGET_CATCH_UP_S {
            "PASS"
        } else {
            "FAIL"
        }
    );
}
