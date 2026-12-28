//! Writes tests/fixtures/v<FORMAT>_seed42.sav with the current format and
//! prints the checksums its migration test pins. Run once per format bump,
//! before changing the format.
use terrarium_core::away::{AwayReport, Letter, LetterBody};
use terrarium_core::camp::{BuildingKind, chebyshev};
use terrarium_core::catalog::Sale;
use terrarium_core::hash::Fnv64;
use terrarium_core::land::Job;
use terrarium_core::player::Command;
use terrarium_core::save::{self, FORMAT_VERSION};
use terrarium_core::time::{Hemisphere, WorldClock, days_from_civil};
use terrarium_core::villager::DAYS_PER_YEAR_DEFAULT;
use terrarium_core::{SimConfig, SimState, Terrain};

/// Tiles along one side of the fixture's islands.
const SIDE: u32 = 128;

fn main() {
    let mut cfg = SimConfig::embedded().unwrap().with_fast_clock();
    // Lineage worth saving (v4+): one couple, made at tick 1000, has a child
    // at the next day change (births forced on).
    cfg.life.birth_daily_ppm = 1_000_000;
    // Nine islands are nine times the bytes (v10+): small ones keep the file
    // small. A save carries its own size, so it loads like any other.
    (cfg.worldgen.width, cfg.worldgen.height) = (SIDE, SIDE);
    // Neighbors worth saving (v8+): a request asked every day.
    cfg.neighbors.request_daily_ppm = 1_000_000;
    let mut s = SimState::new(42, &cfg).unwrap();
    // A clock worth saving (v6+): southern hemisphere, eight hours west.
    s.clock = WorldClock::starting_at(
        days_from_civil(2026, 11, 30) * 86_400 + 18 * 3600,
        -8 * 3600,
        Hemisphere::South,
    );
    // Fields worth saving (v5+): run until the first farm has crops.
    for t in 0..30_000 {
        // Player state worth saving (v3+): an active blessing, a cooldown,
        // spent Sprigs, and a command still queued at save time.
        if t == 1_000 {
            s.command(Command::BlessHarvest);
            let housed: Vec<usize> = (0..s.villagers.len())
                .filter(|&i| s.villagers[i].home.is_some())
                .take(2)
                .collect();
            let (i, j) = (housed[0], housed[1]);
            let (a, b) = (s.villagers[i].id, s.villagers[j].id);
            for (k, mate) in [(i, b), (j, a)] {
                let v = &mut s.villagers[k];
                v.partner = Some(mate);
                v.spawn_tick = s.tick;
                v.age_days_at_spawn = 25 * DAYS_PER_YEAR_DEFAULT;
            }
            s.camp.food = s.camp.food.max(100);
        }
        s.step(&cfg);
        if t >= 9_000 && farmland(&s).is_some_and(|i| s.world.amount_at(i as usize) > 0) {
            break;
        }
    }
    s.command(Command::DropCache);
    // Mail worth saving (v7+): one unread letter
    // about the last half day, quoting the latest chronicle entries.
    // The v15 file also has Sprigs planted by hand, which ended with v16.
    let pop = s.villagers.len() as u32;
    let highlights = s.chronicle.entries().rev().take(2).rev().cloned().collect();
    let report = AwayReport {
        from_tick: s.tick - 6_000,
        to_tick: s.tick,
        rested_ticks: 0,
        quiet_days: 0,
        simulated_ticks: 6_000,
        population_before: pop,
        population_after: pop,
        food_before: s.camp.food,
        food_after: s.camp.food,
        tier_before: s.settlement.tier,
        tier_after: s.settlement.tier,
        born: 1,
        died: 0,
        left: 0,
        arrived: 0,
        partnered: 0,
        built: 1,
        birthdays: 0,
        highlights,
    };
    let letter = Letter {
        tick: s.tick,
        read: false,
        body: LetterBody::Away(report),
    };
    s.mailbox.deliver(letter, cfg.away.mailbox_cap);
    // A friendship worth saving (v8+): the player drops by the first villager.
    let first = s.villagers[0].id;
    s.visit(first, &cfg);
    // A chosen building worth saving (v13+): a site just marked out.
    s.overseer.grant(500, &cfg.economy);
    let near = |&t: &u32| chebyshev(s.world.width(), t, s.camp.tile) <= 22;
    let spots: Vec<u32> = (0..s.world.len() as u32).filter(near).collect();
    let chosen = spots
        .into_iter()
        .find_map(|t| s.build(BuildingKind::Well, t, &cfg).ok());
    println!("chosen {chosen:?}  lots {:?}", s.estate.lots);
    // Things to see worth saving (v19+), and somebody over to see them.
    s.overseer.grant(5_000, &cfg.economy);
    for t in &mut cfg.catalog.things {
        if t.sale != Sale::Project {
            t.sale = Sale::Always;
        }
    }
    for key in ["lamp", "bench", "birdbath"] {
        let item = cfg.catalog.things.iter().find(|t| t.key == key).unwrap().id;
        let near = |&t: &u32| (3..20).contains(&chebyshev(s.world.width(), t, s.camp.tile));
        let spots: Vec<u32> = (0..s.world.len() as u32).filter(near).collect();
        let put = spots.into_iter().any(|t| s.place(item, t, 0, &cfg).is_ok());
        assert!(put, "no room for {key}");
    }
    while s.visitors.here().is_empty() {
        s.step(&cfg);
    }
    s.step(&cfg);
    println!("visitors {:?}", s.visitors.here());
    // Something the town needs worth saving (v20+).
    for d in &mut cfg.troubles.needs {
        d.daily_pct = 100;
    }
    while s.troubles.now().is_none() {
        s.step(&cfg);
    }
    println!("needs {:?}", s.troubles.now());
    // Land worth saving (v22+): some of it shaped, and more marked.
    s.camp.food = 400;
    let w = s.world.width();
    let mut near: Vec<u32> = (0..s.world.len() as u32).collect();
    near.retain(|&t| chebyshev(w, t, s.camp.tile) <= 20);
    near.sort_by_key(|&t| (chebyshev(w, t, s.camp.tile), t));
    for (job, n) in [(Job::Fell, 6), (Job::Plant, 6), (Job::Clear, 1)] {
        let ok = |t: &&u32| s.mark(**t, job, &cfg).is_ok();
        let n = near.iter().filter(ok).take(n).count();
        println!("marked {n} to {job:?}");
    }
    while s.land.planted().count() < 2 {
        s.step(&cfg);
    }
    println!(
        "land: {} marked, {} planted",
        s.land.marks().len(),
        s.land.planted().count()
    );
    // Water and leveled ground worth saving (v23+, v24+).
    s.land = Default::default();
    let some = near.iter().filter(|t| *t % 3 > 0);
    for (k, &t) in some.enumerate() {
        let i = t as usize;
        let marks = s.land.marks().len();
        if marks < 8 {
            let _ = s.mark(t, Job::Dig, &cfg);
        } else if marks < 12 && k % 2 == 0 && s.world.level_at(i) < 3 {
            let _ = s.mark_level(t, s.world.level_at(i) + 1, &cfg);
        }
    }
    while s.digs.dug().filter(|d| d.1).count() < 4 || s.world.leveled().len() < 2 {
        s.camp.food = 400;
        s.step(&cfg);
    }
    println!(
        "dug {}, leveled {}, marked {}",
        s.digs.dug().count(),
        s.world.leveled().len(),
        s.land.marks().len()
    );
    let saved_at = s.clock.unix_at(s.tick, &cfg.time) as u64;
    let bytes = save::encode(&s, saved_at).unwrap();
    let path = format!(
        "{}/tests/fixtures/v{FORMAT_VERSION}_seed42.sav",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::write(&path, &bytes).unwrap();
    let mut v = Fnv64::new();
    for x in &s.villagers {
        v.u32(x.id);
        v.u32(x.tile);
        for n in x.needs {
            v.u32(n);
        }
    }
    println!("wrote {path} ({} bytes)", bytes.len());
    println!(
        "tick {}  villagers {}  buildings {}",
        s.tick,
        s.villagers.len(),
        s.buildings.len()
    );
    println!("sim_hash 0x{:016X}", s.hash());
    println!(
        "children {}  chronicle {}",
        s.villagers
            .iter()
            .filter(|v| v.parents[0].is_some())
            .count(),
        s.chronicle.len()
    );
    println!(
        "sprigs {}  effects {}  pending {}",
        s.overseer.sprigs(),
        s.player.effects().len(),
        s.player.pending().count()
    );
    println!("world_hash 0x{:016X}", s.world.hash());
    println!(
        "neighbors: requests {:?}  friendship of {first} {:?}  letters {}",
        s.neighbors.requests(),
        s.neighbors.friendship(first),
        s.mailbox.len()
    );
    println!("clock {:?}  saved_at {saved_at}", s.clock);
    println!("villager_hash 0x{:016X}", v.finish());
    println!(
        "camp {:?}",
        (s.camp.tile, s.camp.food, s.camp.wood, s.camp.stone)
    );
    let kinds: Vec<&str> = s.buildings.iter().map(|b| b.kind.name()).collect();
    println!("building kinds {kinds:?}");
    println!(
        "settlement {:?}  farmland {}",
        s.settlement,
        (0..s.world.len())
            .filter(|&i| s.world.terrain_at(i) == Terrain::Farmland)
            .count()
    );
}

fn farmland(s: &SimState) -> Option<u32> {
    (0..s.world.len() as u32).find(|&i| s.world.terrain_at(i as usize) == Terrain::Farmland)
}
