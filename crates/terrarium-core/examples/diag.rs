use std::collections::BTreeMap;
use terrarium_core::villager::NeedKind;
use terrarium_core::{SimConfig, SimState};
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let extra: u32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let days: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(6);
    // Real-time clock by default; a 4th argument "fast" runs 20-minute days.
    let mut cfg = SimConfig::embedded().unwrap();
    if args.get(4).is_some_and(|a| a == "fast") {
        cfg = cfg.with_fast_clock();
    }
    let seed: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(42);
    let mut s = SimState::new(seed, &cfg).unwrap();
    // A 5th argument starts the world on the 1st of that month (2026), 08:00.
    if let Some(m) = args.get(5).and_then(|a| a.parse::<u32>().ok()) {
        s.clock.epoch_unix = terrarium_core::time::days_from_civil(2026, m, 1) * 86_400 + 8 * 3600;
    }
    println!(
        "camp {} terrain {:?}",
        s.camp.tile,
        s.world.terrain_at(s.camp.tile as usize)
    );
    if extra > 0 {
        s.populate(extra, &cfg);
    }
    let tpd = u64::from(cfg.time.ticks_per_day);
    let mut acts: BTreeMap<&str, u64> = BTreeMap::new();
    let t0 = std::time::Instant::now();
    for t in 1..=days * tpd {
        s.step(&cfg);
        if t % 50 == 0 {
            for v in &s.villagers {
                *acts.entry(v.task.action.name()).or_default() += 1;
            }
        }
        if t % (tpd / 4) == 0 {
            let c = s.calendar(&cfg);
            let n = s.villagers.len() as u64;
            let avg = |k: NeedKind| {
                s.villagers.iter().map(|v| v.need(k) as u64).sum::<u64>() / n / 10_000
            };
            let weak = s
                .villagers
                .iter()
                .filter(|v| v.need(NeedKind::Food) == 0)
                .count();
            let homes = s.villagers.iter().filter(|v| v.home.is_some()).count();
            println!(
                "{} {:>2} {:02}:{:02} {:?}  pop {:>3} kids {:>2} pairs {:>2}  food {:>3} rest {:>3} shelter {:>3} social {:>3} weak {weak:>3} | stock f{} w{} s{} | huts {}/{} housed {homes} | queue {}",
                c.date.month_name(),
                c.date.day,
                c.minute_of_day / 60,
                c.minute_of_day % 60,
                c.season,
                n,
                s.villagers
                    .iter()
                    .filter(|v| v.is_child(s.tick, &cfg))
                    .count(),
                s.villagers.iter().filter(|v| v.partner.is_some()).count() / 2,
                avg(NeedKind::Food),
                avg(NeedKind::Rest),
                avg(NeedKind::Shelter),
                avg(NeedKind::Social),
                s.camp.food,
                s.camp.wood,
                s.camp.stone,
                s.buildings.iter().filter(|b| b.complete()).count(),
                s.buildings.len(),
                s.path_queue_len()
            );
        }
    }
    let mut kinds: BTreeMap<&str, u32> = BTreeMap::new();
    for e in s.chronicle.entries() {
        let k = match e.event {
            terrarium_core::chronicle::Event::Founded { .. } => "founded",
            terrarium_core::chronicle::Event::RecordsBegin => "records begin",
            terrarium_core::chronicle::Event::NewYear { .. } => "new year",
            terrarium_core::chronicle::Event::Born { .. } => "born",
            terrarium_core::chronicle::Event::Partnered { .. } => "partnered",
            terrarium_core::chronicle::Event::Died { .. } => "died",
            terrarium_core::chronicle::Event::Left { .. } => "left",
            terrarium_core::chronicle::Event::Arrived { .. } => "arrived",
            terrarium_core::chronicle::Event::Gathered { .. } => "gathered",
            terrarium_core::chronicle::Event::Traded { .. } => "traded",
            terrarium_core::chronicle::Event::Drew { .. } => "drew",
            terrarium_core::chronicle::Event::TierReached { .. } => "tier",
            terrarium_core::chronicle::Event::Built { .. } => "built",
            terrarium_core::chronicle::Event::Renamed { .. }
            | terrarium_core::chronicle::Event::SettlementRenamed { .. } => "renamed",
            terrarium_core::chronicle::Event::CameOfAge { .. } => "came of age",
            terrarium_core::chronicle::Event::BecameElder { .. } => "became elder",
            terrarium_core::chronicle::Event::Retired { .. } => "retired",
            terrarium_core::chronicle::Event::Helped { .. } => "helped",
            terrarium_core::chronicle::Event::Sighted { .. } => "sighted",
        };
        *kinds.entry(k).or_default() += 1;
    }
    println!("chronicle {kinds:?}");
    let mut built: BTreeMap<&str, u32> = BTreeMap::new();
    for b in s.buildings.iter().filter(|b| b.complete()) {
        *built.entry(b.kind.name()).or_default() += 1;
    }
    println!(
        "settlement {} ({}) buildings {built:?}",
        s.settlement.name,
        s.settlement.tier.name()
    );
    let el = t0.elapsed().as_secs_f64();
    let total: u64 = acts.values().sum();
    for (k, v) in &acts {
        println!("  {k:<14} {:>5.1}%", *v as f64 * 100.0 / total as f64);
    }
    println!(
        "ticks {} in {:.2}s = {:.1} us/tick; path {:?}",
        days * tpd,
        el,
        el * 1e6 / (days * tpd) as f64,
        s.path_stats()
    );
}
