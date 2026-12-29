//! What villagers find and bring home: small things that turn up through the
//! day, and now and then a treasure to dig up. The player does none of it.

use std::collections::HashSet;
use std::thread;

use terrarium_core::ai::Action;
use terrarium_core::camp;
use terrarium_core::finds::{KINDS, Land, Loot, Worth, land_at};
use terrarium_core::overseer::Source;
use terrarium_core::path::{beside, passable};
use terrarium_core::save;
use terrarium_core::villager::{NEED_MAX, NeedKind};
use terrarium_core::{SimConfig, SimState, Terrain};

const V11_FIXTURE: &[u8] = include_bytes!("fixtures/v11_seed42.sav");
const V15_FIXTURE: &[u8] = include_bytes!("fixtures/v15_seed42.sav");
const SEEDS: [u64; 4] = [42, 7, 5, 11];

fn fast() -> SimConfig {
    SimConfig::embedded().unwrap().with_fast_clock()
}

/// Everywhere somebody at the fire could walk to.
fn in_reach(s: &SimState) -> HashSet<u32> {
    let mut next = camp::neighbors8(&s.world, s.camp.tile);
    next.retain(|&t| beside(&s.world, t, s.camp.tile));
    let mut seen: HashSet<u32> = next.iter().copied().collect();
    while let Some(t) = next.pop() {
        for n in s.world.neighbors4(t as usize) {
            let open = s.world.is_known(n) && passable(&s.world, n as u32);
            if open && s.world.step_ok(t as usize, n) && seen.insert(n as u32) {
                next.push(n as u32);
            }
        }
    }
    seen
}

/// A world on twenty-minute days, one tick in.
fn today(seed: u64) -> (SimConfig, SimState) {
    let cfg = fast();
    let mut s = SimState::new(seed, &cfg).unwrap();
    s.step(&cfg);
    (cfg, s)
}

/// The same with nobody in it, so whatever turns up stays where it lies.
fn deserted(seed: u64) -> (SimConfig, SimState) {
    let cfg = fast();
    let mut s = SimState::new(seed, &cfg).unwrap();
    s.villagers.clear();
    s.step(&cfg);
    (cfg, s)
}

fn hours(s: &mut SimState, cfg: &SimConfig, n: u64) {
    for _ in 0..n * cfg.time.ticks_per_hour() {
        s.step(cfg);
    }
}

fn next_day(s: &mut SimState, cfg: &SimConfig) {
    let day = s.calendar(cfg).day;
    while s.calendar(cfg).day == day {
        s.step(cfg);
    }
}

/// Everything a day brings, one after another.
fn whole_day(cfg: &SimConfig) -> usize {
    (cfg.finds.near.count + cfg.finds.shore.count) as usize
}

fn from_camp(s: &SimState, tile: u32) -> u32 {
    camp::chebyshev(s.world.width(), tile, s.camp.tile)
}

fn earned(s: &SimState, cfg: &SimConfig, from: Source) -> u32 {
    s.earned_today(cfg).amount(from)
}

/// Run until somebody has something with them, at most `days`.
fn until_held(s: &mut SimState, cfg: &SimConfig, days: u32) {
    for _ in 0..days * cfg.time.ticks_per_day {
        s.step(cfg);
        if !s.finds.held().is_empty() {
            return;
        }
    }
    panic!("nobody found anything in {days} days");
}

// ---------------------------------------------------------------- what turns up

#[test]
fn things_turn_up_one_by_one_where_they_belong() {
    for seed in SEEDS {
        let (cfg, mut s) = deserted(seed);
        next_day(&mut s, &cfg);
        let reach = in_reach(&s);
        for _ in 0..3 {
            assert_eq!(s.finds.items().len(), 1, "seed {seed}: the first");
            let mut had = 1;
            for _ in 0..cfg.finds.hours {
                hours(&mut s, &cfg, 1);
                let n = s.finds.items().len();
                assert!(n == had || n == had + 1, "one at a time");
                had = n;
            }
            let items = s.finds.items();
            assert_eq!(items.len(), whole_day(&cfg), "seed {seed}");
            let tiles: HashSet<u32> = items.iter().map(|f| f.tile).collect();
            assert_eq!(tiles.len(), items.len(), "never two on a tile");
            for f in items {
                let t = f.tile as usize;
                assert!(s.world.is_known(t), "never under the fog");
                assert!(s.world.object_at(t).is_none(), "nothing stands on it");
                assert_eq!(land_at(&s.world, t), Some(cfg.finds.def(f.kind).land));
            }
            let near = |t: u32| from_camp(&s, t) <= cfg.finds.near.within;
            let near = items.iter().filter(|f| near(f.tile)).count();
            assert!(near >= cfg.finds.near.count as usize, "seed {seed}: {near}");
            let beach = |f: &&terrarium_core::finds::Find| {
                cfg.finds.def(f.kind).land == Land::Beach && from_camp(&s, f.tile) <= 64
            };
            // One, if there is a way down to the shore.
            let mut shore = 0..s.world.len() as u32;
            let shore = shore.any(|t| {
                let sand = land_at(&s.world, t as usize) == Some(Land::Beach);
                sand && from_camp(&s, t) <= 64 && reach.contains(&t)
            });
            let n = items.iter().filter(beach).count();
            assert!(n == 1 || n == 0 && !shore, "seed {seed}: {n} on the shore");
            next_day(&mut s, &cfg);
        }
    }
}

#[test]
fn the_same_world_and_day_hide_the_same_things() {
    let ((cfg, mut a), (_, mut b)) = (deserted(42), deserted(42));
    hours(&mut a, &cfg, 20);
    hours(&mut b, &cfg, 20);
    let first = a.finds.clone();
    assert_eq!(first, b.finds);
    next_day(&mut a, &cfg);
    hours(&mut a, &cfg, 20);
    assert_ne!(a.finds.items(), first.items(), "new ones each day");
}

#[test]
fn yesterdays_are_replaced_and_never_pile_up() {
    let (cfg, mut s) = deserted(42);
    for _ in 0..4 {
        s.quiet_day(&cfg);
    }
    s.rest_until(s.tick + 10 * u64::from(cfg.time.ticks_per_day));
    s.step(&cfg);
    assert_eq!(s.finds.items().len(), 1, "a new day begins with one");
    hours(&mut s, &cfg, 20);
    assert!(s.finds.items().len() <= whole_day(&cfg));
}

#[test]
fn moving_the_clock_back_brings_nothing_new() {
    let (cfg, mut s) = deserted(42);
    hours(&mut s, &cfg, 18);
    let had = s.finds.clone();
    let zone = s.clock.utc_offset_s;
    for shift in [-86_400, 0] {
        s.set_utc_offset(zone + shift);
        s.step(&cfg);
        assert_eq!(s.finds.items(), had.items());
    }
}

#[test]
fn a_covered_find_moves_to_a_free_spot() {
    let (cfg, mut s) = deserted(42);
    hours(&mut s, &cfg, 20);
    let inland = |f: &terrarium_core::finds::Find| cfg.finds.def(f.kind).land != Land::Beach;
    let i = s.finds.items().iter().position(inland).unwrap();
    let old = s.finds.items()[i];
    s.world.set_terrain(old.tile as usize, Terrain::Farmland);
    s.step(&cfg);
    let new = s.finds.items()[i];
    assert_eq!(new.kind, old.kind);
    assert_ne!(new.tile, old.tile);
    let land = land_at(&s.world, new.tile as usize);
    assert_eq!(land, Some(cfg.finds.def(old.kind).land));
}

/// Trees are two tiles wide and nearly two tall, so one right beside a
/// thing, or just south of it, would hide it.
#[test]
fn nothing_tall_hides_what_there_is_to_find() {
    for seed in SEEDS {
        let (cfg, mut s) = deserted(seed);
        for _ in 0..4 {
            next_day(&mut s, &cfg);
            hours(&mut s, &cfg, 1);
            for f in s.finds.items() {
                let (x, y) = s.world.xy(f.tile as usize);
                for (dx, dy) in [(-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1), (0, 2)] {
                    let at = (x.checked_add_signed(dx), y + dy);
                    if let (Some(x), y) = at
                        && x < s.world.width()
                        && y < s.world.height()
                    {
                        let there = s.world.object_at(s.world.idx(x, y));
                        assert_eq!(there, None, "seed {seed}: {dx},{dy} of {}", f.tile);
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- who finds it

/// It pays when it is home, once, and nobody clicked on anything.
#[test]
fn whoever_finds_something_carries_it_home_and_then_it_pays() {
    for seed in SEEDS {
        let (cfg, mut s) = today(seed);
        until_held(&mut s, &cfg, 3);
        let h = s.finds.held()[0];
        let due = s.loot_pays(h.what, &cfg);
        assert!(due > 0);
        assert_eq!(s.finds.held_by(h.villager), Some(h.what));
        let Loot::Find(_) = h.what else { continue };
        let (mut had, mut day) = (earned(&s, &cfg, Source::Finds), s.calendar(&cfg).day);
        let mut wallet = s.overseer.sprigs();
        loop {
            s.step(&cfg);
            let now = s.calendar(&cfg).day;
            if s.finds.held_by(h.villager).is_none() {
                assert_eq!(now, day, "seed {seed}: brought home the same day");
                break;
            }
            (day, had) = (now, earned(&s, &cfg, Source::Finds));
            wallet = s.overseer.sprigs();
        }
        let v = s.villager(h.villager).unwrap();
        let store = camp::drop_point(s.world.width(), s.camp.tile, &s.buildings, v.tile);
        assert!(camp::chebyshev(s.world.width(), v.tile, store) <= 1);
        assert_eq!(earned(&s, &cfg, Source::Finds), had + due);
        assert_eq!(s.overseer.sprigs(), wallet + due);
    }
}

/// Only when there is nothing better to do: by day, and never hungry.
#[test]
fn nobody_goes_looking_at_night_or_on_an_empty_stomach() {
    let mut trips = 0;
    for seed in SEEDS {
        let (cfg, mut s) = today(seed);
        for _ in 0..4 * cfg.time.ticks_per_day {
            let before: Vec<(u32, Action)> =
                s.villagers.iter().map(|v| (v.id, v.task.action)).collect();
            s.step(&cfg);
            for v in &s.villagers {
                let was = before.iter().find(|b| b.0 == v.id).map(|b| b.1);
                let off = matches!(v.task.action, Action::Fetch | Action::Dig);
                if !off || was == Some(v.task.action) || s.finds.held_by(v.id).is_some() {
                    continue;
                }
                trips += 1;
                let minute = s.calendar(&cfg).minute_of_day;
                assert!(!terrarium_core::time::is_night(minute), "{minute}");
                assert!(
                    v.need(NeedKind::Food) > NEED_MAX / 4,
                    "{} is hungry",
                    v.name
                );
                assert!(v.carrying.is_none());
                let child = v.is_child(s.tick, &cfg);
                assert!(!child || v.task.action == Action::Fetch, "no digging");
            }
        }
    }
    assert!(trips > 20, "{trips} trips");
}

#[test]
fn what_somebody_had_with_them_is_not_lost_when_they_are_gone() {
    let (cfg, mut s) = today(42);
    until_held(&mut s, &cfg, 3);
    let h = s.finds.held()[0];
    let (had, due) = (s.overseer.sprigs(), s.loot_pays(h.what, &cfg));
    s.villagers.retain(|v| v.id != h.villager);
    s.step(&cfg);
    assert!(s.finds.held().is_empty());
    assert_eq!(s.overseer.sprigs(), had + due);
}

#[test]
fn a_find_pays_by_how_special_it_is() {
    let (cfg, s) = today(42);
    for k in KINDS {
        let due = match cfg.finds.def(k).worth {
            Worth::Common => 5,
            Worth::Nice => 12,
            Worth::Rare => 40,
        };
        assert_eq!(s.loot_pays(Loot::Find(k), &cfg), due);
    }
    assert_eq!(s.loot_pays(Loot::Treasure, &cfg), 30);
}

// ---------------------------------------------------------------- the treasure

#[test]
fn now_and_then_a_treasure_is_buried_and_somebody_digs_it_up() {
    let (cfg, mut s) = today(42);
    let mut seen = HashSet::new();
    let (mut most, mut brought) = (0, 0);
    for _ in 0..24 * cfg.time.ticks_per_day {
        let had = s.finds.held().iter().filter(|h| h.what == Loot::Treasure);
        let had = had.count();
        s.step(&cfg);
        if let Some(t) = s.finds.treasure() {
            seen.insert(t.tile);
            most = most.max(t.dug);
            assert!(from_camp(&s, t.tile) <= cfg.finds.treasure.within);
            assert!(s.finds.items().iter().all(|f| f.tile != t.tile));
        }
        let now = s.finds.held().iter().filter(|h| h.what == Loot::Treasure);
        brought += usize::from(now.count() < had);
    }
    assert!((2..=9).contains(&seen.len()), "{} in 24 days", seen.len());
    assert_eq!(
        u32::from(most) + 1,
        cfg.finds.treasure.digs,
        "dug bit by bit"
    );
    assert!(brought >= 2, "{brought} brought home");
}

// ---------------------------------------------------------------- time away and saves

#[test]
fn quiet_days_bring_about_what_lived_days_do() {
    let (cfg, mut s) = today(42);
    next_day(&mut s, &cfg);
    let mut sum = 0;
    for _ in 0..40 {
        s.quiet_day(&cfg);
        sum += s.overseer.last_payday().amount(Source::Finds);
        assert!(s.finds.held().is_empty());
    }
    let day = sum / 40;
    assert!((20..=45).contains(&day), "{day} a quiet day");
    // Nobody home, nothing found.
    let (cfg, mut s) = deserted(42);
    for _ in 0..5 {
        s.quiet_day(&cfg);
        assert_eq!(s.overseer.last_payday().amount(Source::Finds), 0);
    }
}

#[test]
fn what_is_carried_and_half_dug_survives_a_save() {
    let (cfg, mut s) = today(42);
    let half = |s: &SimState| s.finds.treasure().is_some_and(|t| t.dug > 1);
    for _ in 0..30 * cfg.time.ticks_per_day {
        s.step(&cfg);
        if half(&s) {
            break;
        }
    }
    assert!(half(&s), "a treasure in thirty days");
    let same = |s: &mut SimState| {
        let bytes = save::encode(s, 7).unwrap();
        let mut t = save::decode(&bytes, &cfg).unwrap().sim;
        assert_eq!(t.finds, s.finds);
        assert_eq!(t.hash(), s.hash());
        for _ in 0..cfg.time.ticks_per_day {
            s.step(&cfg);
            t.step(&cfg);
        }
        assert_eq!(t.hash(), s.hash());
    };
    same(&mut s);
    until_held(&mut s, &cfg, 3);
    same(&mut s);
}

#[test]
fn a_v11_save_keeps_everything_and_gets_its_first_finds() {
    let cfg = fast();
    let loaded = save::decode(V11_FIXTURE, &cfg).expect("v11 fixture must load");
    let mut s = loaded.sim;
    // Printed by examples/write_fixture.rs when the fixture was made.
    assert_eq!(loaded.saved_at_unix, 1_796_130_000);
    assert_eq!(s.overseer.sprigs(), 331);
    assert_eq!(
        (s.tick, s.villagers.len(), s.buildings.len()),
        (9_500, 9, 5)
    );
    // As before v25, but its brooks have fords and no bridge came by itself.
    assert_eq!(s.world.hash(), 0xD3D3_C307_C327_A19A);
    assert_eq!(s.mailbox.len(), 2);
    assert_eq!(s.player.pending().count(), 1);
    assert!(s.finds.items().is_empty());
    s.step(&cfg);
    assert_eq!(s.finds.items().len(), 1);
    let bytes = save::encode(&s, 7).unwrap();
    assert_eq!(
        bytes[4..8],
        save::FORMAT_VERSION.to_le_bytes(),
        "saved in the new format"
    );
}

/// The fixture has Sprigs planted: 20 of the player's own, and 20 more they
/// would have given. All of it is paid out; nothing is left in the ground.
#[test]
fn a_v15_save_pays_out_what_was_planted() {
    let cfg = fast();
    let loaded = save::decode(V15_FIXTURE, &cfg).expect("v15 fixture must load");
    let mut s = loaded.sim;
    // Printed by examples/write_fixture.rs when the fixture was made.
    assert_eq!((s.tick, s.villagers.len()), (9_500, 9));
    // As before v25, but its brooks have fords and no bridge came by itself.
    assert_eq!(s.world.hash(), 0xB8A2_39FC_D634_5C4D);
    assert_eq!(s.overseer.sprigs(), 881 + 40);
    assert_eq!(earned(&s, &cfg, Source::Plantings), 20, "only the gain");
    assert_eq!(s.finds.items().len(), 7, "what lay about still does");
    assert!(s.finds.treasure().is_none(), "it was dug up already");
    // Only once: it is not in the save any more.
    let bytes = save::encode(&s, loaded.saved_at_unix).unwrap();
    let again = save::decode(&bytes, &cfg).unwrap().sim;
    assert_eq!(again.overseer.sprigs(), 881 + 40);
    assert_eq!(again.hash(), s.hash());
    for _ in 0..cfg.time.ticks_per_day {
        s.step(&cfg);
    }
}

// ---------------------------------------------------------------- the economy

#[test]
fn villagers_bring_in_a_steady_little_and_nobody_goes_without_for_it() {
    let town = |seed: u64, look: bool| {
        let mut cfg = fast();
        if !look {
            (cfg.finds.near.count, cfg.finds.shore.count) = (0, 0);
            cfg.finds.treasure.chance_pct = 0;
        }
        let mut s = SimState::new(seed, &cfg).unwrap();
        for _ in 0..2 {
            next_day(&mut s, &cfg);
        }
        let (mut found, mut needs, mut n) = (0, [0u64; 2], 0u64);
        for _ in 0..8 {
            next_day(&mut s, &cfg);
            found += s.overseer.last_payday().amount(Source::Finds);
            for v in &s.villagers {
                needs[0] += u64::from(v.need(NeedKind::Food));
                needs[1] += u64::from(v.need(NeedKind::Social));
                n += 1;
            }
        }
        (f64::from(found) / 8.0, needs.map(|x| x / n.max(1)))
    };
    let runs: Vec<_> = (1..=6u64)
        .map(|seed| thread::spawn(move || (town(seed, true), town(seed, false))))
        .collect();
    let runs: Vec<_> = runs.into_iter().map(|h| h.join().unwrap()).collect();
    let k = runs.len();
    let found = runs.iter().map(|r| r.0.0).sum::<f64>() / k as f64;
    println!("{found:.1} Sprigs a day");
    assert!((25.0..=45.0).contains(&found), "{found:.1} a day");
    for i in 0..2 {
        let mean = |f: &dyn Fn(usize) -> u64| (0..k).map(f).sum::<u64>() / k as u64;
        let (with, without) = (mean(&|j| runs[j].0.1[i]), mean(&|j| runs[j].1.1[i]));
        println!("need {i}: {with} looking, {without} not");
        assert!(with + NEED_MAX as u64 / 20 >= without, "need {i} suffers");
    }
}
