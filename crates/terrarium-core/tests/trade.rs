//! The trader's cart (earning rework, E2): every other day it stops by the
//! fire with crates to fill. The player picks one, villagers with time to
//! spare fill it, and the cart pays for what is in it when it leaves.

use terrarium_core::ai::Action;
use terrarium_core::chronicle::Event;
use terrarium_core::overseer::Source;
use terrarium_core::terrain::{Resource, Terrain};
use terrarium_core::trade::Visit;
use terrarium_core::villager::{Good, STEP};
use terrarium_core::{SimConfig, SimState, save};

const V17_FIXTURE: &[u8] = include_bytes!("fixtures/v17_seed42.sav");

/// Twenty-minute days on which nobody gathers and nothing lies about.
fn quiet() -> SimConfig {
    let mut cfg = SimConfig::embedded().unwrap().with_fast_clock();
    for k in &mut cfg.gatherings.kinds {
        k.daily_pct = 0;
    }
    cfg
}

fn minute(s: &SimState, cfg: &SimConfig) -> u32 {
    s.calendar(cfg).minute_of_day
}

fn visit(s: &SimState) -> &Visit {
    s.trade.visit().expect("the cart is there")
}

/// Step until the cart has stopped, at most `days` from now.
fn until_parked(s: &mut SimState, cfg: &SimConfig, days: u32) {
    assert!(parks(s, cfg, days), "no cart in {days} days");
}

/// The same, or false if none comes: a few towns have no level ground for it.
fn parks(s: &mut SimState, cfg: &SimConfig, days: u32) -> bool {
    for _ in 0..days * cfg.time.ticks_per_day {
        s.step(cfg);
        if s.trade.visit().is_some_and(|v| v.parked(s.tick)) {
            return true;
        }
    }
    false
}

fn until_paid(s: &mut SimState, cfg: &SimConfig) {
    while visit(s).paid().is_none() {
        s.step(cfg);
    }
}

fn until_gone(s: &mut SimState, cfg: &SimConfig) {
    while s.trade.visit().is_some() {
        s.step(cfg);
    }
}

fn pick(s: &mut SimState, good: Good) -> bool {
    let i = visit(s).crates.iter().position(|c| c.good == good);
    i.is_some_and(|i| s.pick_crate(i))
}

#[test]
fn it_comes_every_other_morning_and_leaves_the_next_evening() {
    let cfg = quiet();
    let mut s = SimState::new(42, &cfg).unwrap();
    let mut days = Vec::new();
    for _ in 0..3 {
        until_parked(&mut s, &cfg, 3);
        let day = s.calendar(&cfg).day;
        days.push(day);
        let m = minute(&s, &cfg);
        assert!((cfg.trade.comes..cfg.trade.comes + 60).contains(&m), "{m}");
        until_paid(&mut s, &cfg);
        assert_eq!(s.calendar(&cfg).day, day + 1);
        assert!(minute(&s, &cfg).abs_diff(cfg.trade.leaves) <= 1);
        until_gone(&mut s, &cfg);
    }
    assert!(days.windows(2).all(|d| d[1] - d[0] == 2), "{days:?}");
}

#[test]
fn it_rolls_over_open_level_ground_and_stops_by_the_fire() {
    let cfg = quiet();
    for seed in [42, 7, 64, 5, 11, 23] {
        let mut s = SimState::new(seed, &cfg).unwrap();
        for _ in 0..30 {
            s.quiet_day(&cfg);
        }
        until_parked(&mut s, &cfg, 4);
        let v = visit(&s);
        let w = s.world.width();
        let far = terrarium_core::camp::chebyshev(w, v.stop, s.camp.tile);
        assert!(far <= 16, "seed {seed}: {far} tiles from the fire");
        assert!(v.run >= 4, "seed {seed}: it rolls in for {} tiles", v.run);
        for t in v.ground() {
            let i = t as usize;
            assert_eq!(s.world.level_at(i), s.world.level_at(v.stop as usize));
            assert!(s.world.is_known(i));
            assert_eq!(s.world.resource_at(i), Resource::None);
            let wet = matches!(
                s.world.terrain_at(i),
                Terrain::DeepWater | Terrain::ShallowWater | Terrain::River
            );
            assert!(!wet, "seed {seed}");
            let on = |b: &terrarium_core::camp::Building| {
                terrarium_core::camp::covers(&s.world, b.kind, b.tile, t)
            };
            assert!(!s.buildings.iter().any(on), "seed {seed}: through a house");
        }
    }
}

#[test]
fn it_moves_smoothly_stands_still_while_parked_and_goes_out_of_sight() {
    let cfg = quiet();
    let mut s = SimState::new(42, &cfg).unwrap();
    while s.trade.visit().is_none() {
        s.step(&cfg);
    }
    let mut at = visit(&s).roll(s.tick).off;
    assert_eq!(at.unsigned_abs(), visit(&s).run * STEP, "it starts far off");
    let mut stood = 0;
    while let Some(v) = s.trade.visit() {
        let now = v.roll(s.tick);
        assert!((now.off - at).unsigned_abs() <= STEP / 2, "no jumps");
        assert_eq!(v.parked(s.tick), now.off == 0 && !now.moving);
        stood += u32::from(v.parked(s.tick));
        at = now.off;
        s.step(&cfg);
    }
    assert!(
        at.unsigned_abs() >= 4 * STEP - STEP / 2,
        "it is gone at {at}"
    );
    assert!(stood > cfg.time.ticks_per_day);
}

#[test]
fn it_brings_crates_that_differ_and_the_town_can_fill() {
    let cfg = quiet();
    let mut seen = std::collections::HashSet::new();
    for seed in 1..=8 {
        let mut s = SimState::new(seed, &cfg).unwrap();
        until_parked(&mut s, &cfg, 3);
        let v = visit(&s);
        assert!((1..=3).contains(&v.crates.len()), "seed {seed}");
        for (i, c) in v.crates.iter().enumerate() {
            assert!(c.count >= 5 && c.count % 5 == 0 && c.pays % 5 == 0 && c.pays > 0);
            assert!(v.crates[..i].iter().all(|o| o.good != c.good));
            seen.insert((c.good, c.count));
        }
        assert!(v.crates.iter().any(|c| c.good == Good::Wood), "seed {seed}");
        assert_eq!((v.picked(), v.loaded(), v.paid()), (None, 0, None));
    }
    assert!(seen.len() > 4, "not the same every time: {seen:?}");
}

#[test]
fn no_crate_pays_best_every_time() {
    let cfg = quiet();
    let mut best = [0; 3];
    for seed in 1..=24 {
        let mut s = SimState::new(seed, &cfg).unwrap();
        if !parks(&mut s, &cfg, 3) {
            continue;
        }
        let v = visit(&s);
        if v.crates.len() == 3 {
            let most = v.crates.iter().map(|c| c.pays).max().unwrap();
            let i = v.crates.iter().position(|c| c.pays == most).unwrap();
            best[i] += 1;
        }
    }
    let all: i32 = best.iter().sum();
    assert!(all >= 12, "{best:?}");
    assert!(best.iter().all(|&n| n > 0 && 10 * n <= 6 * all), "{best:?}");
}

#[test]
fn a_picked_crate_can_be_put_back_until_something_is_in_it() {
    let cfg = quiet();
    let mut s = SimState::new(42, &cfg).unwrap();
    assert!(!s.pick_crate(0), "no cart yet");
    until_parked(&mut s, &cfg, 3);
    assert!(!s.pick_crate(9));
    assert!(s.pick_crate(1));
    assert_eq!(visit(&s).picked(), Some(1));
    assert!(s.pick_crate(0), "another one instead");
    assert_eq!(visit(&s).picked(), Some(0));
    assert!(s.pick_crate(0), "and back on the cart");
    assert_eq!(visit(&s).picked(), None);
    assert!(pick(&mut s, Good::Wood));
    while visit(&s).loaded() == 0 {
        s.step(&cfg);
    }
    let was = visit(&s).picked();
    assert!(!s.pick_crate(was.unwrap()) && !s.pick_crate(was.unwrap() ^ 1));
    assert_eq!(visit(&s).picked(), was);
}

#[test]
fn wood_comes_from_the_trees_and_stone_from_the_rocks_and_neither_from_the_store() {
    let cfg = quiet();
    for good in [Good::Wood, Good::Stone] {
        let mut s = SimState::new(42, &cfg).unwrap();
        for _ in 0..6 {
            s.quiet_day(&cfg);
        }
        until_parked(&mut s, &cfg, 3);
        assert!(pick(&mut s, good), "{good:?}");
        let there = |s: &SimState, t: u32| match good {
            Good::Wood => u32::from(s.world.wood_at(t as usize)),
            _ => u32::from(s.world.amount_at(t as usize)),
        };
        let mut taken = 0;
        let mut hands = std::collections::HashSet::new();
        while visit(&s).paid().is_none() {
            let had = s.camp.wood + s.camp.stone;
            let loaded = visit(&s).loaded();
            let hauls = s.villagers.iter();
            let hauls = hauls.filter(|v| v.task.action == Action::Haul);
            let at: Vec<u32> = hauls.filter_map(|v| v.task.target).collect();
            let held: Vec<u32> = at.iter().map(|&t| there(&s, t)).collect();
            s.step(&cfg);
            let now = at.iter().map(|&t| there(&s, t));
            taken += held
                .iter()
                .zip(now)
                .map(|(h, n)| h.saturating_sub(n))
                .sum::<u32>();
            let hauls = s.villagers.iter().filter(|v| v.task.action == Action::Haul);
            hands.extend(hauls.map(|v| v.id));
            let v = s.trade.visit().unwrap();
            if v.loaded() > loaded {
                assert!(s.camp.wood + s.camp.stone >= had, "not from the store");
            }
        }
        let v = visit(&s);
        assert!(
            v.loaded() > 0 && hands.len() >= 2,
            "{good:?}: {}",
            v.loaded()
        );
        assert!(v.loaded() <= v.crates[v.picked().unwrap()].count);
        assert!(taken >= v.loaded(), "{good:?}: {taken} from where it grows");
        let child = |id: &u32| s.villager(*id).is_some_and(|v| v.is_child(s.tick, &cfg));
        assert!(!hands.iter().any(child), "children do not haul");
    }
}

#[test]
fn food_comes_out_of_the_store_but_never_the_last_of_it() {
    let cfg = quiet();
    let mut s = SimState::new(42, &cfg).unwrap();
    until_parked(&mut s, &cfg, 3);
    assert!(pick(&mut s, Good::Food));
    let (mut taken, mut hand) = (0, 0);
    while visit(&s).loaded() == 0 {
        // It is winter: nothing else comes in.
        s.camp.food = 60;
        s.step(&cfg);
        let packs = s.villagers.iter().filter(|v| v.task.action == Action::Pack);
        let now = packs
            .filter_map(|v| v.carrying)
            .map(|c| u32::from(c.1))
            .sum();
        if now > hand {
            taken = taken.max(60 - s.camp.food);
        }
        hand = now;
    }
    assert!(taken > 0, "out of the store");
    until_gone(&mut s, &cfg);

    let mut s = SimState::new(42, &cfg).unwrap();
    until_parked(&mut s, &cfg, 3);
    assert!(pick(&mut s, Good::Food));
    let keeps = cfg.trade.store_keeps * s.villagers.len() as u32;
    for _ in 0..3_000 {
        s.camp.food = s.camp.food.min(keeps);
        s.step(&cfg);
        assert_eq!(visit(&s).loaded(), 0, "the town keeps {keeps}");
    }
}

#[test]
fn it_pays_when_it_leaves_and_only_for_what_is_in_the_crate() {
    let cfg = quiet();
    let mut s = SimState::new(42, &cfg).unwrap();
    until_parked(&mut s, &cfg, 3);
    assert!(pick(&mut s, Good::Wood));
    let order = visit(&s).crates[visit(&s).picked().unwrap()];
    while minute(&s, &cfg) != cfg.trade.leaves - 2 || visit(&s).loaded() == 0 {
        s.step(&cfg);
    }
    let (had, before) = (s.overseer.sprigs(), s.earned_today(&cfg));
    until_paid(&mut s, &cfg);
    let v = visit(&s);
    let pays = order.pays * v.loaded() / order.count;
    assert_eq!(v.paid(), Some(pays));
    let now = s.earned_today(&cfg);
    let from = |l: &terrarium_core::overseer::Ledger| l.amount(Source::Trade);
    assert_eq!(from(&now) - from(&before), pays);
    assert!(s.overseer.sprigs() >= had + pays);
    let n = v.loaded();
    let told = |e: &terrarium_core::chronicle::Entry| {
        e.event
            == Event::Traded {
                good: Good::Wood,
                count: n,
                pays,
            }
    };
    assert!(s.chronicle.entries().any(told), "the chronicle has it");
}

#[test]
fn a_town_that_picks_nothing_loads_nothing_and_is_paid_nothing() {
    let cfg = quiet();
    let mut s = SimState::new(42, &cfg).unwrap();
    let mut came = 0;
    for _ in 0..5 * cfg.time.ticks_per_day {
        s.step(&cfg);
        let at_it = |a| matches!(a, Action::Haul | Action::Pack);
        assert!(!s.villagers.iter().any(|v| at_it(v.task.action)));
        if let Some(n) = s.trade.visit().and_then(|v| v.paid()) {
            assert_eq!(n, 0);
            came += 1;
        }
    }
    assert!(came > 0);
    let told = |e: &terrarium_core::chronicle::Entry| matches!(e.event, Event::Traded { .. });
    assert!(!s.chronicle.entries().any(told));
}

#[test]
fn people_walk_around_the_cart_and_not_through_it() {
    let cfg = quiet();
    for seed in [42, 7, 64, 5] {
        let mut s = SimState::new(seed, &cfg).unwrap();
        until_parked(&mut s, &cfg, 3);
        assert!(pick(&mut s, Good::Wood));
        let on: Vec<u32> = visit(&s).stands_on().collect();
        assert_eq!(on.len(), 7, "the cart and the donkey");
        // Whoever is in its way as it stops walks on.
        for _ in 0..200 {
            s.step(&cfg);
        }
        while visit(&s).parked(s.tick) {
            for v in &s.villagers {
                assert!(
                    !on.contains(&v.tile),
                    "seed {seed}: {} is in the cart",
                    v.name
                );
            }
            s.step(&cfg);
        }
        until_gone(&mut s, &cfg);
        s.step(&cfg);
        assert!(!s.villagers.is_empty());
        let free = |t: &u32| s.world.object_at(*t as usize).is_none();
        assert!(on.iter().all(free), "seed {seed}: the ground is free again");
    }
}

#[test]
fn the_town_can_say_where_a_crate_would_be_filled_from() {
    let cfg = quiet();
    let mut s = SimState::new(42, &cfg).unwrap();
    until_parked(&mut s, &cfg, 3);
    let w = s.world.width();
    let order = |s: &SimState, g| *visit(s).crates.iter().find(|c| c.good == g).unwrap();
    let trees = s.comes_from(order(&s, Good::Wood), &cfg);
    let wood: u32 = trees
        .iter()
        .map(|&t| u32::from(s.world.wood_at(t as usize)))
        .sum();
    assert!(wood >= order(&s, Good::Wood).count, "enough of them");
    let far = |t: u32| terrarium_core::camp::chebyshev(w, t, visit(&s).stop);
    assert!(
        trees.windows(2).all(|p| far(p[0]) <= far(p[1])),
        "the nearest"
    );
    assert_eq!(s.comes_from(order(&s, Good::Food), &cfg), [s.camp.tile]);
}

#[test]
fn the_trader_warms_up_by_the_fire_at_night_and_is_back_by_morning() {
    let cfg = quiet();
    let mut s = SimState::new(42, &cfg).unwrap();
    until_parked(&mut s, &cfg, 3);
    let w = s.world.width();
    let far = |s: &SimState| {
        let (x, y) = visit(s).trader(s.tick);
        let (cx, cy) = (s.camp.tile % w, s.camp.tile / w);
        let off = |a: i32, b: u32| (a - (b * STEP) as i32).unsigned_abs() / STEP;
        off(x, cx).max(off(y, cy))
    };
    let day = visit(&s).trader(s.tick);
    let mut last = day;
    let mut near = u32::MAX;
    while visit(&s).parked(s.tick) {
        if minute(&s, &cfg) < 180 {
            near = near.min(far(&s));
        }
        let now = visit(&s).trader(s.tick);
        let step = (now.0 - last.0).abs() + (now.1 - last.1).abs();
        assert!(step <= STEP as i32 / 2, "no jumps");
        last = now;
        s.step(&cfg);
    }
    assert!(near <= 3, "{near} tiles from the fire");
    assert_eq!(last, day);
}

#[test]
fn the_trader_finds_the_fire_from_another_level_too() {
    let cfg = quiet();
    let mut levels = 0;
    for seed in 1..=12 {
        let mut s = SimState::new(seed, &cfg).unwrap();
        for _ in 0..20 {
            s.quiet_day(&cfg);
        }
        until_parked(&mut s, &cfg, 4);
        let level = |t: u32| s.world.level_at(t as usize);
        levels += u32::from(level(visit(&s).stop) != level(s.camp.tile));
        while s.trade.visit().is_some_and(|v| !v.by_the_fire(s.tick)) {
            s.step(&cfg);
        }
        assert!(s.trade.visit().is_some(), "seed {seed}: out in the cold");
    }
    assert!(levels > 0, "none of these stops is on another level");
}

#[test]
fn nothing_is_set_down_where_the_cart_stands_and_it_finds_another_way_out() {
    use terrarium_core::place::Refusal;
    let cfg = quiet();
    let mut s = SimState::new(43, &cfg).unwrap();
    until_parked(&mut s, &cfg, 3);
    s.overseer.owned = vec![4; 40];
    let v = visit(&s).clone();
    for t in v.stop..v.stop + terrarium_core::trade::WIDE {
        assert_eq!(s.can_place(4, t, 0, None, &cfg), Err(Refusal::Taken));
        let house = terrarium_core::camp::BuildingKind::Well;
        assert!(s.can_build(house, t, None, &cfg).is_err());
    }
    // A fence right across the way it would have gone.
    let last = |v: &Visit, tick| {
        let end = v.roll(tick).off / STEP as i32;
        v.stop as i32 + end
    };
    let ahead = if v.from_the_west() {
        v.stop + terrarium_core::trade::WIDE + 1
    } else {
        v.stop - 2
    };
    let blocked = s.place(4, ahead, 0, &cfg).is_ok();
    let mut furthest = 0;
    while let Some(v) = s.trade.visit() {
        if v.paid().is_some() {
            furthest = last(v, s.tick);
        }
        s.step(&cfg);
    }
    assert!(blocked, "there was room for a fence");
    let over = (v.stop as i32 + 2..=furthest).contains(&(ahead as i32));
    assert!(!over && furthest != v.stop as i32, "it went the other way");
}

#[test]
fn time_away_pays_for_what_was_loaded_and_misses_nothing_else() {
    let cfg = quiet();
    let mut s = SimState::new(42, &cfg).unwrap();
    until_parked(&mut s, &cfg, 3);
    assert!(pick(&mut s, Good::Wood));
    while visit(&s).loaded() == 0 {
        s.step(&cfg);
    }
    let v = visit(&s);
    let order = v.crates[v.picked().unwrap()];
    let (pays, had) = (order.pays * v.loaded() / order.count, s.overseer.sprigs());
    s.quiet_day(&cfg);
    assert!(s.trade.visit().is_none());
    assert!(s.overseer.sprigs() >= had + pays);
    for _ in 0..9 {
        s.quiet_day(&cfg);
    }
    assert!(s.trade.visit().is_none(), "nobody is there to pick");
    until_parked(&mut s, &cfg, 3);
}

#[test]
fn a_visit_goes_on_after_a_save() {
    let cfg = quiet();
    let mut s = SimState::new(42, &cfg).unwrap();
    until_parked(&mut s, &cfg, 3);
    assert!(pick(&mut s, Good::Wood));
    while !s.villagers.iter().any(|v| v.task.action == Action::Haul) {
        s.step(&cfg);
    }
    let bytes = save::encode(&s, 1).unwrap();
    let mut again = save::decode(&bytes, &cfg).unwrap().sim;
    assert_eq!(again.hash(), s.hash());
    for _ in 0..4_000 {
        s.step(&cfg);
        again.step(&cfg);
    }
    assert_eq!(again.hash(), s.hash());
    assert!(visit(&s).loaded() > 0);
}

#[test]
fn a_v17_save_opens_as_it_was() {
    let cfg = quiet();
    let loaded = save::decode(V17_FIXTURE, &cfg).expect("v17 fixture must load");
    let mut s = loaded.sim;
    assert_eq!((s.tick, s.villagers.len()), (9_500, 8));
    // As before v25, but its brooks have fords and no bridge came by itself.
    assert_eq!(s.world.hash(), 0x306E_567E_E35D_AD1D);
    assert_eq!(s.hash(), 0x7694_08D8_7BA7_DB79, "no cart yet");
    assert_eq!(s.overseer.sprigs(), 60);
    assert!(s.trade.visit().is_none());
    let bytes = save::encode(&s, loaded.saved_at_unix).unwrap();
    assert_eq!(bytes[4..8], save::FORMAT_VERSION.to_le_bytes());
    assert_eq!(save::decode(&bytes, &cfg).unwrap().sim.hash(), s.hash());
    until_parked(&mut s, &cfg, 3);
}

#[test]
fn broken_settings_are_refused() {
    use terrarium_core::trade::TradeConfig;
    let good = quiet().trade;
    assert!(good.validate().is_ok());
    for spoil in [
        (|c| c.every_days = 1) as fn(&mut TradeConfig),
        |c| c.latest = c.comes - 1,
        |c| c.leaves = c.comes,
        |c| c.goods.clear(),
        |c| c.goods[1].good = c.goods[0].good,
        |c| c.goods[0].least = 0,
        |c| c.goods[0].most = c.goods[0].least - 1,
        |c| c.goods[0].pays = 0,
        |c| c.farthest = 0,
        |c| c.swing = 100,
    ] {
        let mut c = good.clone();
        spoil(&mut c);
        assert!(c.validate().is_err());
    }
}
