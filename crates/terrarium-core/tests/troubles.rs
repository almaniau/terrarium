//! What the town needs (Sprigs S5): cold homes, dry fields, a leaky roof,
//! nobody's bed, and low spirits. Each slows the town down for a while, has a
//! cure, and passes by itself. None of them ever harms anybody.

use terrarium_core::ai::{Action, Stage};
use terrarium_core::away::CatchUp;
use terrarium_core::camp::{self, Building, BuildingKind, chebyshev};
use terrarium_core::chronicle::Event;
use terrarium_core::gather::Kind;
use terrarium_core::homes::Upgrade;
use terrarium_core::place::Refusal;
use terrarium_core::time::{Hemisphere, Season, WorldClock, days_from_civil};
use terrarium_core::troubles::{NEEDS, Need, TroublesConfig};
use terrarium_core::villager::{NEED_MAX, NeedKind};
use terrarium_core::{SimConfig, SimState, Terrain, save};

const V19_FIXTURE: &[u8] = include_bytes!("fixtures/v19_seed42.sav");

fn fast() -> SimConfig {
    SimConfig::embedded().unwrap().with_fast_clock()
}

/// Twenty-minute days on which nothing is needed and nobody gathers.
fn quiet() -> SimConfig {
    let mut cfg = fast();
    for d in &mut cfg.troubles.needs {
        d.daily_pct = 0;
    }
    for k in &mut cfg.gatherings.kinds {
        k.daily_pct = 0;
    }
    cfg
}

/// Only `need` comes up, and on the first day it can.
fn only(need: Need) -> SimConfig {
    let mut cfg = quiet();
    let mut all = cfg.troubles.needs.iter_mut();
    all.find(|d| d.need == need).unwrap().daily_pct = 100;
    cfg
}

/// Every need comes up whenever it can, one after the other.
fn always() -> SimConfig {
    let mut cfg = fast();
    for d in &mut cfg.troubles.needs {
        (d.daily_pct, d.every_days) = (100, 0);
    }
    cfg.troubles.rest_days = 0;
    cfg.troubles.quiet_days = 1;
    cfg
}

/// A town begun in `month` of 2026 and lived in for `days`, with Sprigs.
fn town(seed: u64, month: u32, days: u32, cfg: &SimConfig) -> SimState {
    let mut s = SimState::new(seed, cfg).unwrap();
    let unix = days_from_civil(2026, month, 2) * 86_400 + 8 * 3600;
    s.clock = WorldClock::starting_at(unix, 0, Hemisphere::North);
    let still = quiet();
    for _ in 0..days * cfg.time.ticks_per_day {
        s.step(&still);
    }
    s.overseer.grant(5_000, &cfg.economy);
    s
}

fn steps(s: &mut SimState, cfg: &SimConfig, n: u32) {
    for _ in 0..n {
        s.step(cfg);
    }
}

/// Until `need` comes up, in a town with enough to eat.
fn until(s: &mut SimState, cfg: &SimConfig, need: Need) {
    for _ in 0..40 * cfg.time.ticks_per_day {
        s.camp.food = s.camp.food.max(400);
        s.step(cfg);
        if let Some(t) = s.troubles.now() {
            assert_eq!(t.need, need);
            return;
        }
    }
    panic!("{need:?} never came up");
}

/// Ticks until nothing is needed.
fn to_the_end(s: &mut SimState, cfg: &SimConfig) -> u64 {
    let from = s.tick;
    while s.troubles.now().is_some() {
        s.step(cfg);
        let most = 60 * u64::from(cfg.time.ticks_per_day);
        assert!(s.tick - from < most, "it never passes");
    }
    s.tick - from
}

fn building(s: &SimState, id: u32) -> &Building {
    s.buildings.iter().find(|b| b.id == id).unwrap()
}

fn finished(s: &SimState, kind: BuildingKind) -> Vec<u32> {
    let all = s.buildings.iter();
    let these = all.filter(|b| b.kind == kind && b.complete());
    these.map(|b| b.id).collect()
}

fn huts(s: &SimState) -> Vec<u32> {
    finished(s, BuildingKind::Hut)
}

/// The building the need is about.
fn place(s: &SimState) -> u32 {
    s.troubles.now().unwrap().place.unwrap()
}

fn lasts(cfg: &SimConfig, need: Need) -> u64 {
    u64::from(cfg.troubles.def(need).lasts) * u64::from(cfg.time.ticks_per_day)
}

// ------------------------------------------------------------ the settings

#[test]
fn the_shipped_settings_match_the_plan() {
    let cfg = SimConfig::embedded().unwrap();
    let c = &cfg.troubles;
    assert_eq!(c.mend_price, 30);
    assert_eq!(c.def(Need::Dry).lasts, 7, "a dry week");
    assert_eq!(c.dry_pct, 50, "fields far from a well give half");
    assert_eq!(c.mend_after, 3, "mended in about 3 days");
    for n in NEEDS {
        assert!(n.name().split(' ').count() <= 2, "{n:?}");
        assert!((1..=10).contains(&c.def(n).lasts), "{n:?}");
    }
}

#[test]
fn broken_settings_are_refused() {
    let good = SimConfig::embedded().unwrap().troubles;
    assert!(good.validate().is_ok());
    let spoils: [fn(&mut TroublesConfig); 18] = [
        |c| c.needs.clear(),
        |c| c.needs[1].need = c.needs[0].need,
        |c| c.needs[0].lasts = 0,
        |c| c.needs[0].daily_pct = 101,
        |c| c.begins = (900, 800),
        |c| c.begins = (60, 800),
        |c| c.rains_from = c.begins.1,
        |c| c.rains_from = 24 * 60,
        |c| c.sleep_pct = 0,
        |c| c.sleep_pct = 101,
        |c| c.cold_work_pct = 0,
        |c| c.low_work_pct = 101,
        |c| c.dry_pct = 101,
        |c| c.quiet_days = 0,
        |c| c.some = 0,
        |c| c.spare_food = 0,
        |c| c.mend_after = 99,
        |c| c.mend_ticks = 0,
    ];
    for (i, spoil) in spoils.into_iter().enumerate() {
        let mut c = good.clone();
        spoil(&mut c);
        assert!(c.validate().is_err(), "{i}");
    }
}

// ------------------------------------------------------------ a cold home

#[test]
fn a_home_without_a_fire_is_cold_in_winter_and_only_then() {
    let cfg = only(Need::Cold);
    let mut s = town(42, 1, 4, &cfg);
    until(&mut s, &cfg, Need::Cold);
    let home = place(&s);
    assert!(huts(&s).contains(&home) && !s.estate.lot(home).hearth);
    let who = s.troubles.now().unwrap().who.clone();
    assert!(!who.is_empty());
    for id in who {
        assert_eq!(s.villager(id).unwrap().home, Some(home));
    }
    // It passes by itself, in its time.
    assert!(to_the_end(&mut s, &cfg) <= lasts(&cfg, Need::Cold));

    for month in [4, 7, 10] {
        let mut s = town(42, month, 4, &cfg);
        for _ in 0..6 * cfg.time.ticks_per_day {
            s.step(&cfg);
            assert!(s.troubles.now().is_none(), "in month {month}");
        }
    }
}

#[test]
fn winter_in_the_south_is_in_july() {
    let cfg = only(Need::Cold);
    let mut s = town(42, 7, 4, &cfg);
    s.clock.hemisphere = Hemisphere::South;
    assert_eq!(s.calendar(&cfg).season, Season::Winter);
    until(&mut s, &cfg, Need::Cold);
}

#[test]
fn a_fireplace_ends_the_cold_at_once_and_for_good() {
    let cfg = only(Need::Cold);
    let mut s = town(42, 1, 4, &cfg);
    until(&mut s, &cfg, Need::Cold);
    let home = place(&s);
    s.improve(home, Upgrade::Hearth, &cfg).unwrap();
    assert!(s.troubles.now().is_none());
    // What answered a need is not taken back.
    assert_eq!(s.undo(&cfg), Err(Refusal::NothingToUndo));
    for id in huts(&s) {
        if !s.estate.lot(id).hearth {
            s.improve(id, Upgrade::Hearth, &cfg).unwrap();
        }
    }
    let homes = huts(&s).len();
    for _ in 0..10 * cfg.time.ticks_per_day {
        s.step(&cfg);
        if huts(&s).len() > homes {
            break;
        }
        assert!(s.troubles.now().is_none(), "every home has a fire");
    }
}

/// The tick at which somebody who lives in `home` has slept enough.
fn slept_at(s: &SimState, cfg: &SimConfig, home: u32) -> u64 {
    let mut s = s.clone();
    let who = building(&s, home).residents[0];
    while s.calendar(cfg).minute_of_day != 22 * 60 {
        s.step(cfg);
    }
    let i = s.villagers.iter().position(|v| v.id == who).unwrap();
    s.villagers[i].needs = [NEED_MAX; 4];
    s.villagers[i].needs[NeedKind::Rest as usize] = NEED_MAX / 5;
    let from = s.tick;
    while s.villager(who).unwrap().need(NeedKind::Rest) < NEED_MAX / 100 * 90 {
        s.step(cfg);
        assert!(s.tick < from + 20_000, "they never sleep");
    }
    s.tick
}

#[test]
fn whoever_lives_in_the_cold_sleeps_longer() {
    let cfg = only(Need::Cold);
    let mut s = town(42, 1, 4, &cfg);
    until(&mut s, &cfg, Need::Cold);
    let home = place(&s);
    let mut warm = s.clone();
    warm.improve(home, Upgrade::Hearth, &cfg).unwrap();
    let (cold, warm) = (slept_at(&s, &cfg, home), slept_at(&warm, &cfg, home));
    assert!(cold > warm + 200, "{cold} and {warm}");
}

#[test]
fn needs_slow_down_only_those_who_have_them() {
    let cfg = only(Need::Cold);
    let mut s = town(42, 1, 4, &cfg);
    assert!(s.villagers.iter().all(|v| s.pace_of(v.id, &cfg) == 100));
    until(&mut s, &cfg, Need::Cold);
    let who = s.troubles.now().unwrap().who.clone();
    for v in &s.villagers {
        let cold = who.contains(&v.id);
        let want = if cold {
            cfg.troubles.cold_work_pct
        } else {
            100
        };
        assert_eq!(s.pace_of(v.id, &cfg), want, "{}", v.name);
    }
}

// ------------------------------------------------------------ a dry field

/// A finished building of `kind`, between `far` tiles from `from`.
fn put_up(
    s: &mut SimState,
    cfg: &SimConfig,
    kind: BuildingKind,
    from: u32,
    far: (u32, u32),
) -> u32 {
    let w = s.world.width();
    let mut near: Vec<(u32, u32)> = (0..s.world.len() as u32)
        .map(|t| (chebyshev(w, t, from), t))
        .filter(|n| (far.0..=far.1).contains(&n.0))
        .collect();
    near.sort_unstable();
    let had: Vec<u32> = s.buildings.iter().map(|b| b.id).collect();
    let fits = near.into_iter().any(|(_, t)| s.build(kind, t, cfg).is_ok());
    assert!(fits, "there is room for it");
    let new = |b: &&Building| !had.contains(&b.id);
    let id = s.buildings.iter().find(new).unwrap().id;
    let from = s.tick;
    while !building(s, id).complete() {
        (s.camp.wood, s.camp.stone) = (500, 500);
        s.step(cfg);
        assert!(s.tick < from + 60_000, "nobody builds it");
    }
    id
}

fn fields(s: &SimState, farm: u32) -> Vec<usize> {
    let all = camp::around(&s.world, BuildingKind::Farm, building(s, farm).tile);
    let all = all.into_iter().map(|t| t as usize);
    all.filter(|&t| s.world.terrain_at(t) == Terrain::Farmland)
        .collect()
}

/// A town in June with a farm, and no well.
fn without_a_well() -> SimState {
    let still = quiet();
    let mut s = town(42, 6, 3, &still);
    let fire = s.camp.tile;
    if finished(&s, BuildingKind::Farm).is_empty() {
        put_up(&mut s, &still, BuildingKind::Farm, fire, (3, 22));
    }
    assert!(finished(&s, BuildingKind::Well).is_empty());
    s
}

#[test]
fn a_field_far_from_a_well_is_dry_in_summer_and_a_well_ends_it() {
    let cfg = only(Need::Dry);
    let mut s = without_a_well();
    until(&mut s, &cfg, Need::Dry);
    let farm = place(&s);
    assert!(s.dry_farms(&cfg).contains(&farm));
    let mut left = s.clone();
    let reach = cfg.buildings.crops.well_radius;
    for farm in s.dry_farms(&cfg) {
        assert!(s.troubles.now().is_some());
        let tile = building(&s, farm).tile;
        put_up(&mut s, &cfg, BuildingKind::Well, tile, (2, reach - 1));
    }
    steps(&mut s, &cfg, 10);
    assert!(s.dry_farms(&cfg).is_empty());
    assert!(s.troubles.now().is_none(), "every field is watered now");
    // And without one it is over in a week.
    assert!(to_the_end(&mut left, &cfg) <= lasts(&cfg, Need::Dry));
}

#[test]
fn a_dry_field_grows_half_of_what_it_would() {
    let cfg = only(Need::Dry);
    let mut dry = without_a_well();
    until(&mut dry, &cfg, Need::Dry);
    let farm = place(&dry);
    let mut wet = dry.clone();
    wet.set_needs(false);
    let grown = |s: &mut SimState| {
        let mut sum = 0;
        for _ in 0..4 {
            while s.calendar(&cfg).minute_of_day != 4 * 60 + 58 {
                s.camp.food = 400;
                s.step(&cfg);
            }
            let day = s.calendar(&cfg).day;
            while s.calendar(&cfg).day == day {
                for t in fields(s, farm) {
                    while s.world.take_resource(t).is_some() {}
                }
                s.step(&cfg);
            }
            let ripe = fields(s, farm).into_iter();
            sum += ripe.map(|t| u32::from(s.world.amount_at(t))).sum::<u32>();
        }
        sum
    };
    let (dry, wet) = (grown(&mut dry), grown(&mut wet));
    assert!(wet > 0);
    assert_eq!(dry * 2, wet, "{dry} against {wet}");
}

// ------------------------------------------------------------ a leaky roof

fn until_rain(s: &mut SimState, cfg: &SimConfig) {
    for _ in 0..40 * cfg.time.ticks_per_day {
        s.step(cfg);
        if s.raining(cfg) {
            return;
        }
    }
    panic!("it never rains");
}

#[test]
fn it_rains_the_night_before_a_roof_leaks_and_at_no_other_time() {
    let cfg = only(Need::Leak);
    for month in [1, 4, 7, 10] {
        let mut s = town(42, month, 4, &cfg);
        until_rain(&mut s, &cfg);
        assert!(s.troubles.now().is_none(), "nothing is wrong yet");
        let m = s.calendar(&cfg).minute_of_day;
        assert!(m >= cfg.troubles.rains_from, "{m}");
        let day = s.calendar(&cfg).day;
        while s.raining(&cfg) {
            assert_eq!(s.calendar(&cfg).day, day);
            s.step(&cfg);
        }
        steps(&mut s, &cfg, 20);
        assert_eq!(s.troubles.now().unwrap().need, Need::Leak);
        assert!(huts(&s).contains(&place(&s)));
        while s.troubles.now().is_some() {
            assert!(!s.raining(&cfg));
            s.step(&cfg);
        }
    }
}

#[test]
fn mending_the_roof_costs_30_and_is_done_at_once() {
    let cfg = only(Need::Leak);
    let mut s = town(42, 10, 4, &cfg);
    let some = huts(&s)[0];
    assert_eq!(s.mend_roof(some, &cfg), Err(Refusal::NotForSale));
    until(&mut s, &cfg, Need::Leak);
    let home = place(&s);
    let other = huts(&s).into_iter().find(|&h| h != home).unwrap();
    assert_eq!(s.mend_roof(other, &cfg), Err(Refusal::NotForSale));
    let mut dear = cfg.clone();
    dear.troubles.mend_price = 1_000_000;
    let before = s.hash();
    assert_eq!(s.mend_roof(home, &dear), Err(Refusal::NotEnoughSprigs));
    assert_eq!(s.hash(), before);
    let had = s.overseer.sprigs();
    s.mend_roof(home, &cfg).unwrap();
    assert_eq!(s.overseer.sprigs(), had - 30);
    assert!(s.troubles.now().is_none());
    assert_eq!(s.mend_roof(home, &cfg), Err(Refusal::NotForSale));
}

#[test]
fn left_alone_somebody_mends_the_roof_in_about_three_days() {
    let cfg = only(Need::Leak);
    let mut mended = 0;
    for seed in [42, 7, 64, 11] {
        let mut s = town(seed, 10, 4, &cfg);
        until(&mut s, &cfg, Need::Leak);
        let since = s.troubles.now().unwrap().since;
        let home = building(&s, place(&s)).tile;
        let mut seen = false;
        while s.troubles.now().is_some() {
            let w = s.world.width();
            let mut all = s.villagers.iter();
            seen |= all.any(|v| {
                let at_it = (v.task.action, v.task.stage) == (Action::Mend, Stage::Work);
                at_it && chebyshev(w, v.tile, home) <= 2
            });
            s.step(&cfg);
        }
        let day = u64::from(cfg.time.ticks_per_day);
        let took = s.tick - since;
        assert!((3 * day..=4 * day).contains(&took), "{seed}: {took}");
        mended += u32::from(seen);
    }
    assert!(mended >= 3, "somebody took a hammer in {mended} of 4 towns");
}

// ------------------------------------------------------------ no bed

/// Every bed is taken, and somebody grown has none. The town has nothing to
/// build with.
fn one_too_many(s: &mut SimState, cfg: &SimConfig) -> u32 {
    let housed = |s: &SimState| s.villagers.iter().all(|v| v.home.is_some());
    let still = quiet();
    for _ in 0..12 * cfg.time.ticks_per_day {
        let building = s.buildings.iter().any(|b| !b.complete());
        if housed(s) && !building {
            break;
        }
        s.step(&still);
    }
    // The town sees that everybody has a home.
    steps(s, cfg, cfg.time.ticks_per_day);
    s.populate(s.free_beds(), cfg);
    (s.camp.wood, s.camp.stone) = (0, 0);
    steps(s, cfg, 200);
    assert!(housed(s) && s.free_beds() == 0, "{}", s.free_beds());
    s.populate(1, cfg);
    s.villagers.last().unwrap().id
}

/// Nobody finds anything to build with.
fn bare(s: &mut SimState, cfg: &SimConfig) {
    (s.camp.wood, s.camp.stone) = (0, 0);
    s.camp.food = s.camp.food.max(400);
    s.step(cfg);
}

fn short_of_a_bed(cfg: &SimConfig) -> (SimState, u32) {
    let mut s = town(42, 4, 4, cfg);
    let who = one_too_many(&mut s, cfg);
    for _ in 0..10 * cfg.time.ticks_per_day {
        bare(&mut s, cfg);
        if s.troubles.now().is_some() {
            return (s, who);
        }
    }
    panic!("nobody missed a bed");
}

#[test]
fn a_new_town_is_not_short_of_beds() {
    let cfg = only(Need::NoBed);
    for seed in [42, 7, 5] {
        let mut s = SimState::new(seed, &cfg).unwrap();
        while s.villagers.iter().any(|v| v.home.is_none()) {
            assert!(s.troubles.now().is_none(), "everybody is new here");
            s.step(&cfg);
        }
    }
}

#[test]
fn whoever_has_no_bed_needs_one_and_a_bigger_home_gives_it_to_them() {
    let cfg = only(Need::NoBed);
    let (mut s, who) = short_of_a_bed(&cfg);
    let t = s.troubles.now().unwrap();
    assert_eq!((t.need, t.place), (Need::NoBed, None));
    assert_eq!(t.who, [who]);
    assert_eq!(s.pace_of(who, &cfg), cfg.troubles.low_work_pct);
    let home = huts(&s)[0];
    s.improve(home, Upgrade::Bigger, &cfg).unwrap();
    steps(&mut s, &cfg, 200);
    assert!(s.villager(who).unwrap().home.is_some());
    assert!(s.troubles.now().is_none());
}

#[test]
fn whoever_has_no_bed_sits_down_by_a_house_now_and_then() {
    let cfg = only(Need::NoBed);
    let (mut s, who) = short_of_a_bed(&cfg);
    for _ in 0..3 * cfg.time.ticks_per_day {
        bare(&mut s, &cfg);
        let v = s.villager(who).unwrap();
        if (v.task.action, v.task.stage) == (Action::Sit, Stage::Work) {
            let w = s.world.width();
            let mut all = s.buildings.iter();
            assert!(all.any(|b| chebyshev(w, b.tile, v.tile) <= 2));
            return;
        }
    }
    panic!("they never sat down");
}

#[test]
fn no_child_is_born_while_somebody_has_no_bed() {
    let mut cfg = only(Need::NoBed);
    cfg.life.birth_daily_ppm = 1_000_000;
    cfg.life.birth_cooldown_days = 0;
    cfg.neighbors.town_cap = 60;
    cfg.neighbors.town_most = 60;
    let (mut s, _) = short_of_a_bed(&cfg);
    let next = s.next_villager_id;
    while s.troubles.now().is_some() {
        bare(&mut s, &cfg);
        assert!(s.next_villager_id == next || s.troubles.now().is_none());
    }
}

// ------------------------------------------------------------ low spirits

fn low(s: &SimState) -> Vec<u32> {
    let all = s.villagers.iter().map(|v| v.id);
    all.filter(|&id| s.low_spirits(id)).collect()
}

fn soon_low() -> SimConfig {
    let mut cfg = only(Need::Low);
    cfg.troubles.quiet_days = 5;
    cfg
}

#[test]
fn after_long_quiet_days_some_are_in_low_spirits_and_slower() {
    let cfg = soon_low();
    let mut s = town(42, 4, 4, &cfg);
    until(&mut s, &cfg, Need::Low);
    let who = low(&s);
    assert!(who.len() as u32 >= cfg.troubles.some);
    assert_eq!(who, s.troubles.now().unwrap().who);
    for &id in &who {
        assert_eq!(s.pace_of(id, &cfg), cfg.troubles.low_work_pct);
    }
    assert!(to_the_end(&mut s, &cfg) <= lasts(&cfg, Need::Low));
}

#[test]
fn a_free_gathering_lifts_low_spirits() {
    let mut cfg = soon_low();
    let mut s = town(42, 4, 4, &cfg);
    until(&mut s, &cfg, Need::Low);
    let mut all = cfg.gatherings.kinds.iter_mut();
    all.find(|k| k.kind == Kind::Campfire).unwrap().daily_pct = 100;
    while s.gather.now().is_none() {
        s.step(&cfg);
    }
    assert!(!low(&s).is_empty(), "not before it is held");
    while s.gather.now().is_some() {
        s.step(&cfg);
    }
    s.step(&cfg);
    assert!(s.troubles.now().is_none() && low(&s).is_empty());
}

#[test]
fn an_event_that_is_paid_for_lifts_them_at_once_and_not_if_it_is_called_off() {
    let cfg = soon_low();
    let mut s = town(42, 4, 4, &cfg);
    until(&mut s, &cfg, Need::Low);
    assert_eq!(s.needs(), Some(Need::Low));
    let had = s.overseer.sprigs();
    s.book(Kind::Feast, &cfg).unwrap();
    assert!(low(&s).is_empty() && s.needs().is_none());
    assert!(s.call_off(&cfg));
    assert_eq!(s.overseer.sprigs(), had);
    assert!(!low(&s).is_empty() && s.needs() == Some(Need::Low));
    s.book(Kind::Feast, &cfg).unwrap();
    while s.gather.now().is_none() {
        s.step(&cfg);
        assert!(low(&s).is_empty());
    }
    while s.gather.now().is_some() {
        assert!(low(&s).is_empty());
        s.step(&cfg);
    }
    s.step(&cfg);
    assert!(s.troubles.now().is_none());
}

#[test]
fn days_you_are_away_are_not_quiet_ones() {
    let cfg = soon_low();
    let mut s = town(42, 4, 2, &cfg);
    for _ in 0..12 {
        s.quiet_day(&cfg);
    }
    for _ in 0..cfg.time.ticks_per_day {
        s.step(&cfg);
        assert!(s.troubles.now().is_none(), "nobody was there to miss it");
    }
}

// ------------------------------------------------------------ the limit

/// A hungry town is never made hungrier.
#[test]
fn with_little_in_the_store_a_need_slows_nobody() {
    let cfg = only(Need::Cold);
    let mut s = town(42, 1, 4, &cfg);
    until(&mut s, &cfg, Need::Cold);
    let who = s.troubles.now().unwrap().who[0];
    assert!(s.pace_of(who, &cfg) < 100);
    for (food, slow) in [(0, false), (400, true), (0, false)] {
        for _ in 0..10 {
            s.camp.food = food;
            s.step(&cfg);
        }
        assert_eq!(s.needs(), Some(Need::Cold), "it is still cold");
        assert_eq!(s.pace_of(who, &cfg) < 100, slow, "{food} in the store");
    }
}

/// The longest those in the cold take to gather one thing to eat, and the
/// most rest a tick of sleep gives them, with `food` in the store.
fn in_the_cold(cfg: &SimConfig, food: u32) -> (u32, u32) {
    let mut s = town(42, 1, 4, cfg);
    until(&mut s, cfg, Need::Cold);
    let (mut gathers, mut sleeps) = (0, 0);
    while let Some(t) = s.troubles.now() {
        let who = t.who.clone();
        let rest = |s: &SimState, id| s.villager(id).map_or(0, |v| v.need(NeedKind::Rest));
        let before: Vec<u32> = who.iter().map(|&id| rest(&s, id)).collect();
        s.camp.food = food;
        s.step(cfg);
        for (&id, had) in who.iter().zip(before) {
            let Some(v) = s.villager(id) else { continue };
            if v.sleeping {
                sleeps = sleeps.max(rest(&s, id).saturating_sub(had));
            } else if v.task.action == Action::Forage && v.task.stage == Stage::Work {
                gathers = gathers.max(v.task.timer);
            }
        }
    }
    (gathers, sleeps)
}

/// What the town eats comes first: nobody is slower at gathering it, and
/// until the store is as full as it should be nobody sleeps longer.
#[test]
fn a_need_never_slows_the_gathering_of_food() {
    let cfg = only(Need::Cold);
    let vc = &cfg.villagers;
    let people = town(42, 1, 4, &cfg).villagers.len() as u32;
    let some = people * vc.stock.food_per_villager - 1;
    assert!(some >= people * cfg.troubles.spare_food, "a need is felt");
    let (gathers, sleeps) = in_the_cold(&cfg, some);
    assert_eq!(gathers, vc.work_ticks_per_unit);
    assert!(sleeps >= vc.sleep_restore_hut * 9 / 10, "{sleeps}");
    let (_, sleeps) = in_the_cold(&cfg, 400);
    assert!(sleeps < vc.sleep_restore_hut * 9 / 10, "{sleeps}");
}

#[test]
fn one_at_a_time_and_each_passes_by_itself() {
    let cfg = always();
    let mut seen = Vec::new();
    let towns = [(42, 1), (7, 6), (64, 10), (5, 3)];
    let towns = towns.map(|(seed, month)| town(seed, month, 5, &cfg));
    for mut s in towns.into_iter().chain([without_a_well()]) {
        let mut last: Option<(Need, u64)> = None;
        for _ in 0..30 * cfg.time.ticks_per_day {
            s.step(&cfg);
            let now = s.troubles.now().map(|t| (t.need, t.since));
            if let (Some(a), Some(b)) = (last, now) {
                assert_eq!(a, b, "one is over before the next begins");
            }
            if let Some((need, since)) = now {
                assert!(s.tick - since <= lasts(&cfg, need), "{need:?} goes on");
                assert!(!s.raining(&cfg));
                if !seen.contains(&need) {
                    seen.push(need);
                }
            }
            last = now;
        }
    }
    for need in [Need::Cold, Need::Dry, Need::Leak, Need::Low] {
        assert!(seen.contains(&need), "{need:?} never came up");
    }
}

/// Counts who leaves for want of food in the store: the only way a need could
/// drive anybody out. Somebody cut off from a full store is not counted.
#[derive(Default)]
struct Hungry {
    short: Option<u64>,
    seen: usize,
    left: usize,
}

impl Hungry {
    fn look(&mut self, s: &SimState, cfg: &SimConfig) {
        if (s.camp.food as usize) < s.villagers.len() {
            self.short = Some(s.tick);
        }
        let gone = |e: &Event| matches!(e, Event::Left { .. });
        let all = s.chronicle.entries().filter(|e| gone(&e.event)).count();
        let days = cfg.life.leave_after_hungry_days + 1;
        let lately = u64::from(days * cfg.time.ticks_per_day);
        if self.short.is_some_and(|t| s.tick - t <= lately) {
            self.left += all.saturating_sub(self.seen);
        }
        self.seen = all;
    }
}

/// However many needs there are and however little is done about them, no
/// more people leave than from the same towns when they need nothing (a town
/// begun in the winter can go hungry either way), and nothing is lost.
#[test]
fn needs_never_harm_anybody_or_anything() {
    let (all, none) = (always(), quiet());
    let live = |cfg: &SimConfig, seed: u64, month: u32| {
        let mut s = town(seed, month, 5, cfg);
        let mut hungry = Hungry::default();
        let mut n = s.buildings.len();
        for _ in 0..30 * cfg.time.ticks_per_day {
            s.step(cfg);
            assert!(s.buildings.len() >= n, "{seed}: a building is gone");
            n = s.buildings.len();
            hungry.look(&s, cfg);
        }
        hungry.left
    };
    let left = |cfg: &SimConfig| -> usize {
        std::thread::scope(|sc| {
            let towns = (0..12u32).map(|i| {
                let seed = 200 + u64::from(i);
                sc.spawn(move || live(cfg, seed, i + 1))
            });
            let towns: Vec<_> = towns.collect();
            towns.into_iter().map(|t| t.join().unwrap()).sum()
        })
    };
    let (with, without) = (left(&all), left(&none));
    assert!(with <= without, "{with} left, and {without} with no needs");
}

#[test]
fn a_town_that_never_spends_stays_content() {
    let with = fast();
    let mut without = with.clone();
    for d in &mut without.troubles.needs {
        d.daily_pct = 0;
    }
    let live = |cfg: &SimConfig, seed: u64, month: u32| {
        let mut s = town(seed, month, 0, cfg);
        let (mut fed, mut rested, mut n) = (0u64, 0u64, 0u64);
        let mut hungry = Hungry::default();
        for i in 0..25 * cfg.time.ticks_per_day {
            s.step(cfg);
            hungry.look(&s, cfg);
            if i % 500 == 0 {
                for v in &s.villagers {
                    fed += u64::from(v.need(NeedKind::Food) / 10_000);
                    rested += u64::from(v.need(NeedKind::Rest) / 10_000);
                    n += 1;
                }
            }
        }
        let left = hungry.left as u64;
        [fed / n, rested / n, s.villagers.len() as u64, left]
    };
    let sum = |cfg: &SimConfig| {
        std::thread::scope(|sc| {
            let towns = (1..=12u32).map(|m| sc.spawn(move || live(cfg, 100 + u64::from(m), m)));
            let towns: Vec<_> = towns.collect();
            towns.into_iter().fold([0; 4], |a, t| {
                let b = t.join().unwrap();
                std::array::from_fn(|i| a[i] + b[i])
            })
        })
    };
    let (a, b) = (sum(&with), sum(&without));
    // As fed and rested, within five in a hundred, as towns that never need
    // anything, and as many people within ten.
    assert!(a[0] * 100 >= b[0] * 95, "fed {a:?} and {b:?}");
    assert!(a[1] * 100 >= b[1] * 95, "rested {a:?} and {b:?}");
    assert!(a[2] * 100 >= b[2] * 90, "people {a:?} and {b:?}");
    assert!(a[3] <= b[3], "left {a:?} and {b:?}");
}

// ------------------------------------------------------------ time away

#[test]
fn nothing_begins_while_you_are_away() {
    let cfg = always();
    for (seed, month) in [(42, 1), (7, 6), (64, 10)] {
        let mut s = town(seed, month, 5, &cfg);
        // Away for half a day, again and again, and never there in between.
        for _ in 0..12 {
            let real = s.tick + 6_000;
            let mut c = CatchUp::begin(&mut s, real, &cfg).unwrap();
            while !c.done() {
                c.run(&mut s, &cfg, 500);
                assert!(s.troubles.now().is_none(), "something began");
            }
            c.finish(&mut s, &cfg);
        }
        for _ in 0..5 {
            s.quiet_day(&cfg);
            assert!(s.troubles.now().is_none());
        }
    }
}

#[test]
fn a_need_passes_while_you_are_away() {
    let cfg = only(Need::Cold);
    let mut s = town(42, 1, 4, &cfg);
    until(&mut s, &cfg, Need::Cold);
    let mut rested = s.clone();
    for _ in 0..cfg.troubles.def(Need::Cold).lasts {
        s.quiet_day(&cfg);
    }
    assert!(s.troubles.now().is_none());
    // And when the world only rested.
    rested.rest_until(rested.tick + 100 * u64::from(cfg.time.ticks_per_day));
    rested.quiet_day(&cfg);
    assert!(rested.troubles.now().is_none());
}

#[test]
fn a_roof_waits_until_you_are_back_the_next_day_and_is_forgotten_after_days() {
    let cfg = only(Need::Leak);
    let mut s = town(42, 10, 4, &cfg);
    until_rain(&mut s, &cfg);
    let mut late = s.clone();
    // Back in the middle of the next day.
    let real = s.tick + 8_000;
    let mut c = CatchUp::begin(&mut s, real, &cfg).unwrap();
    while !c.done() {
        c.run(&mut s, &cfg, 500);
        assert!(s.troubles.now().is_none());
    }
    c.finish(&mut s, &cfg);
    steps(&mut s, &cfg, 20);
    assert_eq!(s.needs(), Some(Need::Leak));
    // Back days later.
    for _ in 0..3 {
        late.quiet_day(&cfg);
    }
    let still = quiet();
    for _ in 0..cfg.time.ticks_per_day {
        late.step(&still);
        assert!(late.troubles.now().is_none() && !late.raining(&cfg));
    }
}

// ------------------------------------------------------------ the switch

#[test]
fn needs_can_be_switched_off_and_on_again() {
    let cfg = only(Need::Cold);
    let mut s = town(42, 1, 4, &cfg);
    until(&mut s, &cfg, Need::Cold);
    s.set_needs(false);
    assert!(s.troubles.now().is_none(), "over at once");
    for _ in 0..8 * cfg.time.ticks_per_day {
        s.step(&cfg);
        assert!(s.troubles.now().is_none());
    }
    s.set_needs(true);
    until(&mut s, &cfg, Need::Cold);
}

// ------------------------------------------------------------ saves

#[test]
fn a_need_goes_on_after_a_save() {
    let cfg = always();
    let mut s = town(42, 1, 5, &cfg);
    while s.troubles.now().is_none() {
        s.step(&cfg);
    }
    let bytes = save::encode(&s, 0).unwrap();
    let mut again = save::decode(&bytes, &cfg).unwrap().sim;
    assert_eq!((again.hash(), &again.troubles), (s.hash(), &s.troubles));
    steps(&mut s, &cfg, 3 * cfg.time.ticks_per_day);
    steps(&mut again, &cfg, 3 * cfg.time.ticks_per_day);
    assert_eq!(again.hash(), s.hash());
}

#[test]
fn a_v19_save_opens_as_it_was_and_the_town_begins_to_need_things() {
    let cfg = fast();
    let loaded = save::decode(V19_FIXTURE, &cfg).expect("v19 fixture must load");
    let mut s = loaded.sim;
    // Printed by examples/write_fixture.rs when the fixture was made.
    assert_eq!((s.tick, s.villagers.len()), (11_545, 9));
    assert_eq!(s.world.hash(), 0x7058_B06D_D405_1D27);
    assert_eq!(s.hash(), 0x4C5E_3D71_61B3_2390, "nothing needed yet");
    assert_eq!(s.overseer.sprigs(), 5_518);
    assert_eq!(s.visitors.here().len(), 1);
    assert!(s.troubles.now().is_none());
    let bytes = save::encode(&s, loaded.saved_at_unix).unwrap();
    assert_eq!(bytes[4..8], save::FORMAT_VERSION.to_le_bytes());
    assert_eq!(save::FORMAT_VERSION, 20);
    assert_eq!(save::decode(&bytes, &cfg).unwrap().sim.hash(), s.hash());
    let cfg = always();
    for _ in 0..5 * cfg.time.ticks_per_day {
        s.step(&cfg);
        if s.troubles.now().is_some() {
            return;
        }
    }
    panic!("nothing in five days");
}
