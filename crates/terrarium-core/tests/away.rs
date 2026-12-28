//! M5b: time away. When the player comes back, the world catches up on its
//! own, oldest time first: anything beyond the last 30 days and the last few
//! hours rests, up to 30 earlier days pass as quiet days (daily life only),
//! and the last hours (up to 12, fewer for big populations) are simulated in
//! full. A "While you were away" letter lands in the mailbox, each game day
//! brings a small gift, and villagers' milestone birthdays are remembered.

use terrarium_core::away::{self, AwayPlan, CatchUp, Letter, LetterBody, Mailbox};
use terrarium_core::chronicle::Event;
use terrarium_core::config::SimConfig;
use terrarium_core::save;
use terrarium_core::sim::SimState;
use terrarium_core::time::days_from_civil;
use terrarium_core::villager::DAYS_PER_YEAR_DEFAULT;

const V6_FIXTURE: &[u8] = include_bytes!("fixtures/v6_seed42.sav");
const V7_FIXTURE: &[u8] = include_bytes!("fixtures/v7_seed42.sav");

fn real() -> SimConfig {
    SimConfig::embedded().unwrap()
}

fn fast() -> SimConfig {
    SimConfig::embedded().unwrap().with_fast_clock()
}

fn hours(cfg: &SimConfig, h: u64) -> u64 {
    cfg.time.ticks_per_hour() * h
}

fn days(cfg: &SimConfig, d: u64) -> u64 {
    u64::from(cfg.time.ticks_per_day) * d
}

fn run(s: &mut SimState, cfg: &SimConfig, ticks: u64) {
    for _ in 0..ticks {
        s.step(cfg);
    }
}

fn total(p: &AwayPlan, cfg: &SimConfig) -> u64 {
    p.rest + u64::from(p.quiet_days) * days(cfg, 1) + p.simulate
}

fn count(s: &SimState, from_tick: u64, pick: impl Fn(&Event) -> bool) -> usize {
    s.chronicle
        .entries()
        .filter(|e| e.tick > from_tick && pick(&e.event))
        .count()
}

// ---- configuration ----

#[test]
fn the_shipped_settings_match_the_plan() {
    let a = real().away;
    assert_eq!(a.max_simulated_hours, 12);
    assert_eq!(a.max_quiet_days, 30);
    assert_eq!(a.letter_after_minutes, 60);
    assert_eq!(a.mailbox_cap, 30);
    // About 20 seconds of simulation at roughly one microsecond per
    // villager per tick.
    assert_eq!(a.catch_up_villager_ticks, 20_000_000);
}

#[test]
fn away_settings_are_validated() {
    let mut bad = real();
    bad.away.max_simulated_hours = 0;
    assert!(bad.validate().is_err(), "nothing would ever be simulated");
    let mut bad = real();
    bad.away.max_simulated_hours = 25;
    assert!(
        bad.validate().is_err(),
        "more than a day is a quiet day's job"
    );
    let mut bad = real();
    bad.away.mailbox_cap = 0;
    assert!(bad.validate().is_err());
    let mut bad = real();
    bad.away.catch_up_villager_ticks = 0;
    assert!(bad.validate().is_err());
}

// ---- the catch-up plan ----

#[test]
fn nothing_to_catch_up_when_on_time() {
    let cfg = real();
    assert_eq!(away::plan(0, 10, &cfg), AwayPlan::default());
}

#[test]
fn short_absences_are_simulated_in_full() {
    let cfg = real();
    for behind in [1, 599, hours(&cfg, 1), hours(&cfg, 12)] {
        let p = away::plan(behind, 10, &cfg);
        assert_eq!(
            p,
            AwayPlan {
                rest: 0,
                quiet_days: 0,
                simulate: behind
            }
        );
    }
}

#[test]
fn the_last_twelve_hours_are_lived_and_earlier_days_are_quiet() {
    let cfg = real();
    let behind = days(&cfg, 3);
    let p = away::plan(behind, 10, &cfg);
    assert_eq!(p.simulate, hours(&cfg, 12));
    assert_eq!(p.quiet_days, 2, "2.5 earlier days: two whole quiet days");
    assert_eq!(p.rest, hours(&cfg, 12), "the leftover half day rests");
    assert_eq!(total(&p, &cfg), behind);
}

#[test]
fn beyond_thirty_quiet_days_the_world_rests() {
    let cfg = real();
    let behind = days(&cfg, 100) + 1234;
    let p = away::plan(behind, 10, &cfg);
    assert_eq!(p.quiet_days, 30);
    assert_eq!(p.simulate, hours(&cfg, 12));
    assert_eq!(total(&p, &cfg), behind);
}

#[test]
fn big_populations_simulate_a_shorter_window() {
    let cfg = real();
    let behind = days(&cfg, 2);
    let p = away::plan(behind, 500, &cfg);
    assert_eq!(p.simulate, 20_000_000 / 500, "the villager-tick budget");
    assert!(p.simulate < hours(&cfg, 12));
    assert_eq!(total(&p, &cfg), behind);
    // An empty world still uses the full window.
    assert_eq!(away::plan(behind, 0, &cfg).simulate, hours(&cfg, 12));
    // A window can never be empty while time is owed.
    let huge = away::plan(behind, u32::MAX, &cfg);
    assert!(huge.simulate >= 1);
    assert_eq!(total(&huge, &cfg), behind);
}

// ---- quiet days ----

fn fast_world(seed: u64, live_days: u64) -> (SimState, SimConfig) {
    let cfg = fast();
    let mut s = SimState::new(seed, &cfg).unwrap();
    run(&mut s, &cfg, days(&cfg, live_days));
    (s, cfg)
}

#[test]
fn a_quiet_day_moves_one_day_and_nobody_walks() {
    let (mut s, cfg) = fast_world(42, 2);
    let tick = s.tick;
    let day = s.calendar(&cfg).day;
    let places: Vec<(u32, u32)> = s.villagers.iter().map(|v| (v.id, v.tile)).collect();
    s.quiet_day(&cfg);
    assert_eq!(s.tick, tick + days(&cfg, 1));
    assert_eq!(s.calendar(&cfg).day, day + 1);
    for (id, tile) in places {
        if let Some(v) = s.villager(id) {
            assert_eq!(v.tile, tile, "villager {id} stayed put");
        }
    }
}

#[test]
fn quiet_days_are_deterministic() {
    let (mut a, cfg) = fast_world(7, 1);
    let mut b = a.clone();
    for _ in 0..5 {
        a.quiet_day(&cfg);
        b.quiet_day(&cfg);
    }
    assert_eq!(a.hash(), b.hash());
}

#[test]
fn everyone_ages_through_quiet_days() {
    let (mut s, cfg) = fast_world(42, 1);
    let before: Vec<(u32, u32)> = s
        .villagers
        .iter()
        .map(|v| (v.id, v.age_years(s.tick, &cfg.time)))
        .collect();
    for _ in 0..DAYS_PER_YEAR_DEFAULT {
        s.quiet_day(&cfg);
    }
    for (id, age) in before {
        if let Some(v) = s.villager(id) {
            assert_eq!(v.age_years(s.tick, &cfg.time), age + 1, "villager {id}");
        }
    }
}

#[test]
fn quiet_days_keep_the_village_fed_from_its_fields_and_bushes() {
    let (mut s, cfg) = fast_world(42, 3);
    let from = s.tick;
    for _ in 0..10 {
        s.quiet_day(&cfg);
    }
    assert_eq!(
        count(&s, from, |e| matches!(e, Event::Left { .. })),
        0,
        "nobody leaves hungry while the player is away"
    );
    let target = cfg.villagers.stock.food_per_villager * s.villagers.len() as u32;
    assert!(
        s.camp.food > 0 && s.camp.food <= target,
        "the store is topped up toward its target: {} of {target}",
        s.camp.food
    );
}

#[test]
fn quiet_days_grow_crops() {
    use terrarium_core::terrain::Resource;
    let (mut s, cfg) = fast_world(42, 1);
    // Ripe fields are eaten; growth shows as food the ledger could take.
    let crops = |s: &SimState| {
        (0..s.world.len())
            .filter(|&i| s.world.resource_at(i) == Resource::Crop)
            .count()
    };
    let fields = crops(&s);
    s.quiet_day(&cfg);
    assert!(crops(&s) >= fields, "fields stay fields");
}

#[test]
fn new_year_arrives_on_a_quiet_day() {
    let cfg = real();
    let mut s = SimState::new(42, &cfg).unwrap();
    s.clock.epoch_unix = days_from_civil(2026, 12, 25) * 86_400 + 8 * 3600;
    let from = s.tick;
    for _ in 0..10 {
        s.quiet_day(&cfg);
    }
    assert_eq!(
        count(&s, from, |e| matches!(e, Event::NewYear { year: 2027 })),
        1
    );
}

#[test]
fn quiet_days_on_the_real_clock_run_life_hourly() {
    let cfg = real();
    let mut s = SimState::new(42, &cfg).unwrap();
    let ages: Vec<(u32, u32)> = s
        .villagers
        .iter()
        .map(|v| (v.id, v.age_years(s.tick, &cfg.time)))
        .collect();
    // 28 life days is 28 hours: seven quiet days age everyone six years.
    for _ in 0..7 {
        s.quiet_day(&cfg);
    }
    for (id, age) in ages {
        if let Some(v) = s.villager(id) {
            let now = v.age_years(s.tick, &cfg.time);
            assert!(
                (age + 5..=age + 6).contains(&now),
                "villager {id}: {age} -> {now}"
            );
        }
    }
}

// ---- families while you are away ----

/// A town with homes, where everybody but the first two is a couple past
/// having children, and those two are single, 25 and 28.
fn two_singles(cfg: &SimConfig) -> (SimState, u32, u32) {
    let mut s = SimState::new(42, cfg).unwrap();
    run(&mut s, cfg, days(cfg, 1) * 3 / 2);
    let tick = s.tick;
    let ids: Vec<u32> = s.villagers.iter().map(|v| v.id).collect();
    for (i, v) in s.villagers.iter_mut().enumerate() {
        v.spawn_tick = tick;
        let years = [25, 28].get(i).copied().unwrap_or(50);
        v.age_days_at_spawn = years * DAYS_PER_YEAR_DEFAULT;
        v.partner = (i > 1).then(|| ids.get(i ^ 1).copied()).flatten();
        // Their best friend is somebody who is spoken for.
        let best = if i == 2 { ids[3] } else { ids[2] };
        v.affinity = vec![(best, 30)];
        v.birth_ready_tick = 0;
    }
    (s, ids[0], ids[1])
}

#[test]
fn who_has_no_home_moves_into_a_free_one_on_quiet_days() {
    let cfg = fast();
    let (mut s, a, _) = two_singles(&cfg);
    for b in &mut s.buildings {
        b.residents.retain(|&r| r != a);
    }
    s.villagers[0].home = None;
    let free = |s: &SimState| {
        let done = s.buildings.iter().filter(|b| b.complete());
        done.map(|b| b.capacity - b.residents.len() as u32)
            .sum::<u32>()
    };
    assert!(free(&s) > 0, "precondition: a free place");
    s.quiet_day(&cfg);
    let home = s.villager(a).unwrap().home.expect("a home");
    let home = s.buildings.iter().find(|b| b.id == home).unwrap();
    assert!(home.residents.contains(&a) && home.residents.len() as u32 <= home.capacity);
}

#[test]
fn single_people_get_to_know_each_other_on_quiet_days() {
    let cfg = fast();
    let (mut s, a, b) = two_singles(&cfg);
    for _ in 0..cfg.life.partner_chats + 1 {
        s.quiet_day(&cfg);
    }
    assert_eq!(s.villager(a).unwrap().partner, Some(b));
    assert_eq!(s.villager(b).unwrap().partner, Some(a));
}

#[test]
fn close_family_is_no_match_on_quiet_days() {
    let cfg = fast();
    let (mut s, a, b) = two_singles(&cfg);
    for v in &mut s.villagers[..2] {
        v.parents = [Some(900), Some(901)];
    }
    for _ in 0..cfg.life.partner_chats + 1 {
        s.quiet_day(&cfg);
    }
    assert_ne!(s.villager(a).unwrap().partner, Some(b));
}

// ---- milestone birthdays ----

fn milestones(s: &SimState, id: u32) -> (usize, usize) {
    let of_age = s
        .chronicle
        .entries()
        .filter(|e| matches!(&e.event, Event::CameOfAge { id: i, .. } if *i == id))
        .count();
    let elder = s
        .chronicle
        .entries()
        .filter(|e| matches!(&e.event, Event::BecameElder { id: i, .. } if *i == id))
        .count();
    (of_age, elder)
}

fn near_milestones(cfg: &SimConfig) -> (SimState, u32, u32) {
    let mut s = SimState::new(42, cfg).unwrap();
    let tick = s.tick;
    let (a, b) = (s.villagers[0].id, s.villagers[1].id);
    for (i, age) in [(0, cfg.life.adult_age), (1, cfg.life.elder_age)] {
        let v = &mut s.villagers[i];
        v.spawn_tick = tick;
        v.age_days_at_spawn = age * DAYS_PER_YEAR_DEFAULT - 3;
    }
    (s, a, b)
}

#[test]
fn coming_of_age_and_becoming_an_elder_are_remembered_once() {
    let cfg = fast();
    let (mut s, a, b) = near_milestones(&cfg);
    run(&mut s, &cfg, days(&cfg, 6));
    assert_eq!(milestones(&s, a), (1, 0), "villager {a} came of age once");
    if s.villager(b).is_some() {
        assert_eq!(
            milestones(&s, b),
            (0, 1),
            "villager {b} became an elder once"
        );
    }
    let named = s
        .chronicle
        .entries()
        .any(|e| matches!(&e.event, Event::CameOfAge { id, name } if *id == a && !name.is_empty()));
    assert!(named, "the entry carries the villager's name");
}

#[test]
fn milestones_are_remembered_on_quiet_days_too() {
    for cfg in [fast(), real()] {
        let (mut s, a, b) = near_milestones(&cfg);
        // Real clock: 3 life days is 3 hours; a quiet day covers 24.
        let n = if cfg.time.life_days_per_day == 1 {
            6
        } else {
            1
        };
        for _ in 0..n {
            s.quiet_day(&cfg);
        }
        assert_eq!(
            milestones(&s, a).0,
            1,
            "life days/day {}",
            cfg.time.life_days_per_day
        );
        if s.villager(b).is_some() {
            assert_eq!(milestones(&s, b).1, 1);
        }
    }
}

// ---- catching up ----

/// A fast-clock world that owes 3 days and 3 hours: 3 hours are simulated
/// (the window is capped to keep the test quick), 3 quiet days pass.
fn owed() -> (SimState, SimConfig, u64) {
    let mut cfg = fast();
    cfg.away.max_simulated_hours = 3;
    let mut s = SimState::new(42, &cfg).unwrap();
    run(&mut s, &cfg, days(&cfg, 1));
    let real_tick = s.tick + days(&cfg, 3) + hours(&cfg, 3);
    (s, cfg, real_tick)
}

fn catch_up(s: &mut SimState, cfg: &SimConfig, real_tick: u64, chunk: u64) -> CatchUp {
    let mut c = CatchUp::begin(s, real_tick, cfg).expect("time is owed");
    let mut last = c.progress();
    while !c.done() {
        c.run(s, cfg, chunk);
        assert!(c.progress() >= last, "progress never goes backward");
        last = c.progress();
    }
    assert_eq!(c.progress(), 1.0);
    c
}

#[test]
fn catching_up_reaches_the_clock_in_order() {
    let (mut s, cfg, real_tick) = owed();
    let c = CatchUp::begin(&mut s, real_tick, &cfg).unwrap();
    assert_eq!(
        c.plan(),
        AwayPlan {
            rest: 0,
            quiet_days: 3,
            simulate: hours(&cfg, 3)
        }
    );
    let mut c = c;
    while !c.done() {
        c.run(&mut s, &cfg, 500);
    }
    assert_eq!(s.tick, real_tick);
}

#[test]
fn catching_up_rests_the_oldest_time_first() {
    let (mut s, mut cfg, _) = owed();
    cfg.away.max_quiet_days = 1;
    let start = s.tick;
    let real_tick = start + days(&cfg, 5);
    let c = CatchUp::begin(&mut s, real_tick, &cfg).unwrap();
    let p = c.plan();
    assert_eq!(p.quiet_days, 1);
    assert_eq!(
        s.tick,
        start + p.rest,
        "the rest is taken at once, up front"
    );
}

#[test]
fn nothing_to_catch_up_returns_none() {
    let (mut s, cfg, _) = owed();
    let now = s.tick;
    assert!(CatchUp::begin(&mut s, now, &cfg).is_none());
    assert!(CatchUp::begin(&mut s, now - 1, &cfg).is_none());
    assert_eq!(s.tick, now);
}

#[test]
fn the_result_does_not_depend_on_how_the_work_is_split() {
    let (mut a, cfg, real_tick) = owed();
    let mut b = a.clone();
    catch_up(&mut a, &cfg, real_tick, 1).finish(&mut a, &cfg);
    catch_up(&mut b, &cfg, real_tick, 100_000).finish(&mut b, &cfg);
    assert_eq!(a.tick, real_tick);
    assert_eq!(a.hash(), b.hash());
}

#[test]
fn skipping_rests_whatever_is_left() {
    let (mut s, cfg, real_tick) = owed();
    let mut c = CatchUp::begin(&mut s, real_tick, &cfg).unwrap();
    c.run(&mut s, &cfg, 1);
    c.skip(&mut s);
    assert!(c.done());
    assert_eq!(c.progress(), 1.0);
    assert_eq!(s.tick, real_tick);
}

// ---- the letter ----

/// Letters about time away (explorers write home too).
fn away_letters(s: &SimState) -> Vec<&Letter> {
    s.mailbox
        .letters()
        .filter(|l| matches!(l.body, LetterBody::Away(_)))
        .collect()
}

#[test]
fn coming_back_brings_a_letter_about_the_time_away() {
    let (mut s, cfg, real_tick) = owed();
    let from = s.tick;
    let pop = s.villagers.len() as u32;
    let food = s.camp.food;
    let c = catch_up(&mut s, &cfg, real_tick, 5_000);
    assert!(c.finish(&mut s, &cfg), "away over an hour: a letter");
    assert_eq!(away_letters(&s).len(), 1);
    let letter: &Letter = s.mailbox.letters().last().unwrap();
    assert!(!letter.read);
    assert_eq!(letter.tick, real_tick);
    let LetterBody::Away(r) = &letter.body else {
        panic!("expected an away letter")
    };
    assert_eq!((r.from_tick, r.to_tick), (from, real_tick));
    assert_eq!(r.quiet_days, 3);
    assert_eq!(r.simulated_ticks, hours(&cfg, 3));
    assert_eq!(r.rested_ticks, 0);
    assert_eq!(
        (r.population_before, r.population_after),
        (pop, s.villagers.len() as u32)
    );
    assert_eq!((r.food_before, r.food_after), (food, s.camp.food));
    let born = count(&s, from, |e| matches!(e, Event::Born { .. }));
    let died = count(&s, from, |e| matches!(e, Event::Died { .. }));
    assert_eq!((r.born as usize, r.died as usize), (born, died));
    assert!(r.highlights.len() <= 8);
    assert!(r.highlights.iter().all(|e| e.tick > from));
}

#[test]
fn a_short_absence_sends_no_letter() {
    let (mut s, cfg, _) = owed();
    let real_tick = s.tick + hours(&cfg, 1) - 1;
    let c = catch_up(&mut s, &cfg, real_tick, 5_000);
    assert!(!c.finish(&mut s, &cfg));
    assert!(away_letters(&s).is_empty());
}

#[test]
fn the_mailbox_keeps_the_latest_letters() {
    let (mut s, cfg, real_tick) = owed();
    catch_up(&mut s, &cfg, real_tick, 100_000).finish(&mut s, &cfg);
    let letter = s.mailbox.letters().last().unwrap().clone();
    let mut m = Mailbox::default();
    for i in 0..35u64 {
        let mut l = letter.clone();
        l.tick = i;
        m.deliver(l, cfg.away.mailbox_cap);
    }
    assert_eq!(m.len(), 30);
    assert_eq!(m.letters().next().unwrap().tick, 5, "the oldest go first");
    assert_eq!(m.unread(), 30);
    m.mark_read(0);
    m.mark_read(0);
    m.mark_read(99);
    assert_eq!(m.unread(), 29);
}

// ---- saves ----

#[test]
fn letters_survive_save_and_load() {
    let (mut s, cfg, real_tick) = owed();
    catch_up(&mut s, &cfg, real_tick, 100_000).finish(&mut s, &cfg);
    s.mailbox.mark_read(0);
    let bytes = save::encode(&s, 1_800_000_000).unwrap();
    assert_eq!(
        u32::from_le_bytes(bytes[4..8].try_into().unwrap()),
        save::FORMAT_VERSION
    );
    let back = save::decode(&bytes, &cfg).unwrap().sim;
    assert_eq!(back.mailbox, s.mailbox);
    assert_eq!(back.hash(), s.hash());
}

#[test]
fn v6_saves_load_with_an_empty_mailbox() {
    let cfg = fast();
    let loaded = save::decode_unmoved(V6_FIXTURE, &cfg).unwrap();
    let s = loaded.sim;
    assert_eq!(s.tick, 9500);
    assert_eq!(
        s.world.hash(),
        0x6EAC_4522_AB5E_F60E,
        "the land is untouched"
    );
    assert_eq!(s.mailbox.len(), 0);
    assert_eq!(
        (s.clock.epoch_unix, s.clock.utc_offset_s),
        (1_796_061_600, -28_800),
        "the clock is kept"
    );
}

#[test]
fn v7_saves_load_exactly() {
    let cfg = fast();
    let loaded = save::decode_unmoved(V7_FIXTURE, &cfg).unwrap();
    let s = &loaded.sim;
    // Printed by examples/write_fixture.rs when the fixture was made was
    // 0x68A9_40FC_F7FC_D782. The whole-sim hash moved in v8, which adds
    // neighbors, in v9, which counts the cuts through the woods, in v11,
    // where Sprigs replace influence, and in v16, which says who is bringing
    // things home; the land did not.
    // As before v25, but its brooks have fords and no bridge came by itself.
    assert_eq!(s.hash(), 0x60DF_AF07_51A1_A997);
    assert_eq!(s.world.hash(), 0x6EAC_4522_AB5E_F60E);
    assert_eq!(s.tick, 9500);
    assert_eq!(loaded.saved_at_unix, 1_796_130_000);
    assert_eq!(s.mailbox.len(), 1, "the fixture holds one letter");
    assert_eq!(s.mailbox.unread(), 1);
    let LetterBody::Away(r) = &s.mailbox.letters().next().unwrap().body else {
        panic!("expected an away letter")
    };
    assert_eq!(
        (r.from_tick, r.to_tick, r.born, r.built),
        (3500, 9500, 1, 1)
    );
    assert_eq!(r.highlights.len(), 2);
    // It now saves as v8 (with no neighbors yet) and comes back the same.
    let again = save::encode(s, loaded.saved_at_unix).unwrap();
    assert_eq!(save::decode(&again, &cfg).unwrap().sim.hash(), s.hash());
}

// ---- balance: quiet days stand in for lived days ----

/// After two lived real days, compare seven more lived days with seven quiet
/// days: the quiet ledger should land near the same population, and nobody
/// leaves hungry.
fn quiet_matches_lived(seed: u64) {
    let cfg = real();
    let mut lived = SimState::new(seed, &cfg).unwrap();
    run(&mut lived, &cfg, days(&cfg, 2));
    let mut quiet = lived.clone();
    let from = lived.tick;
    run(&mut lived, &cfg, days(&cfg, 7));
    for _ in 0..7 {
        quiet.quiet_day(&cfg);
    }
    assert_eq!(quiet.tick, lived.tick);
    let (l, q) = (lived.villagers.len() as i64, quiet.villagers.len() as i64);
    // Towns are small (capped at 16 since M7), so a few births either way
    // are noise: M7's daily requests moved the random stream, and the gap
    // across seeds 42, 7, 1234, 99, and 5 now runs from -4 to +3.
    let slack = (l / 3).max(4);
    assert!(
        (q - l).abs() <= slack,
        "seed {seed}: lived {l}, quiet {q} (food lived {}, quiet {})",
        lived.camp.food,
        quiet.camp.food
    );
    assert_eq!(count(&quiet, from, |e| matches!(e, Event::Left { .. })), 0);
}

#[test]
fn quiet_days_match_lived_days_seed_42() {
    quiet_matches_lived(42);
}

#[test]
fn quiet_days_match_lived_days_seed_7() {
    quiet_matches_lived(7);
}

#[test]
fn quiet_days_match_lived_days_seed_1234() {
    quiet_matches_lived(1234);
}
