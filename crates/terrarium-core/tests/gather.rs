//! Gatherings (Sprigs S4): picnics, campfires, and market days start by
//! themselves; feasts, puppet shows, and fireworks are paid for. Whoever
//! comes makes friends and is in good spirits.

use terrarium_core::ai::{Action, Stage};
use terrarium_core::camp::BuildingKind;
use terrarium_core::gather::{Gathering, KINDS, Kind};
use terrarium_core::place::Refusal;
use terrarium_core::time::Season;
use terrarium_core::villager::{NEED_MAX, NeedKind};
use terrarium_core::{SimConfig, SimState, save};

const V16_FIXTURE: &[u8] = include_bytes!("fixtures/v16_seed42.sav");
const PAID: [Kind; 3] = [Kind::Feast, Kind::PuppetShow, Kind::Fireworks];
const FREE: [Kind; 3] = [Kind::Picnic, Kind::Campfire, Kind::Market];

/// Twenty-minute days on which nothing gathers by itself.
fn quiet() -> SimConfig {
    let mut cfg = SimConfig::embedded().unwrap().with_fast_clock();
    for k in &mut cfg.gatherings.kinds {
        k.daily_pct = 0;
    }
    cfg
}

/// Only `kind` gathers by itself, and on every day.
fn only(kind: Kind) -> SimConfig {
    let mut cfg = quiet();
    let all = &mut cfg.gatherings.kinds;
    all.iter_mut().find(|k| k.kind == kind).unwrap().daily_pct = 100;
    cfg
}

fn minute(s: &SimState, cfg: &SimConfig) -> u32 {
    s.calendar(cfg).minute_of_day
}

fn until_minute(s: &mut SimState, cfg: &SimConfig, m: u32) {
    while minute(s, cfg) != m {
        s.step(cfg);
    }
}

/// Step until something gathers, for at most `days`.
fn until_held(s: &mut SimState, cfg: &SimConfig, days: u32) -> Gathering {
    for _ in 0..days * cfg.time.ticks_per_day {
        s.step(cfg);
        if let Some(g) = s.gather.now() {
            return g.clone();
        }
    }
    panic!("nothing gathered in {days} days");
}

/// Step to the end of what is on now, and return how it stood just before.
fn to_the_end(s: &mut SimState, cfg: &SimConfig) -> Gathering {
    let mut last = s.gather.now().expect("something is on").clone();
    while let Some(g) = s.gather.now() {
        last = g.clone();
        s.step(cfg);
    }
    last
}

fn came(g: &Gathering) -> Vec<u32> {
    g.guests.iter().filter(|x| x.came).map(|x| x.id).collect()
}

fn rich(s: &mut SimState, cfg: &SimConfig) {
    s.overseer.grant(5_000, &cfg.economy);
}

fn friends(s: &SimState) -> u32 {
    let all = s.villagers.iter().flat_map(|v| v.affinity.iter());
    all.map(|&(_, n)| n).sum()
}

fn apart(s: &SimState, a: u32, b: u32) -> u32 {
    let w = s.world.width();
    (a % w).abs_diff(b % w).max((a / w).abs_diff(b / w))
}

/// Set down the thing `key` where it fits, near the camp and level with it.
fn put(s: &mut SimState, cfg: &SimConfig, key: &str) -> u32 {
    let id = cfg.catalog.things.iter().find(|t| t.key == key).unwrap().id;
    s.overseer.owned.push(id);
    let mut near: Vec<(u32, u32)> = (0..s.world.len() as u32)
        .map(|t| (apart(s, t, s.camp.tile), t))
        .filter(|n| (3..20).contains(&n.0))
        .filter(|n| s.world.level_at(n.1 as usize) == s.world.level_at(s.camp.tile as usize))
        .collect();
    near.sort_unstable();
    let at = near
        .into_iter()
        .find(|&(_, t)| s.place(id, t, 0, cfg).is_ok());
    at.expect("there is room for it").1
}

// ------------------------------------------------------------ the settings

#[test]
fn the_shipped_settings_match_the_plan() {
    let cfg = SimConfig::embedded().unwrap();
    let price = |k| cfg.gatherings.def(k).price;
    assert_eq!(PAID.map(price), [150, 250, 400]);
    assert_eq!(FREE.map(price), [0, 0, 0]);
    let d = |k| cfg.gatherings.def(k);
    let others = |k| KINDS.into_iter().filter(move |&o| o != k);
    for k in others(Kind::PuppetShow) {
        assert!(d(k).friends < d(Kind::PuppetShow).friends, "{k:?}");
    }
    for k in others(Kind::Fireworks) {
        assert!(d(k).spirits_days < d(Kind::Fireworks).spirits_days, "{k:?}");
    }
    let stalls = &cfg.gatherings.stalls;
    assert_eq!(stalls.len(), 3);
    for t in cfg
        .catalog
        .things
        .iter()
        .filter(|t| stalls.contains(&t.key))
    {
        assert_eq!((t.price, t.size), (200, (3, 1)), "{}", t.name);
    }
}

#[test]
fn broken_settings_are_refused() {
    let cfg = SimConfig::embedded().unwrap();
    assert!(cfg.gatherings.validate(&cfg.catalog).is_ok());
    let spoils: [fn(&mut SimConfig); 7] = [
        |c| c.gatherings.kinds.retain(|k| k.kind != Kind::Market),
        |c| c.gatherings.kinds[0].minutes = 0,
        |c| c.gatherings.kinds[0].starts = (900, 800),
        |c| c.gatherings.kinds[0].starts = (900, 1500),
        |c| c.gatherings.kinds[0].daily_pct = 101,
        |c| c.gatherings.work_pct = 99,
        |c| c.gatherings.stalls = vec!["no such thing".into()],
    ];
    for (i, spoil) in spoils.into_iter().enumerate() {
        let mut c = cfg.clone();
        spoil(&mut c);
        assert!(c.gatherings.validate(&c.catalog).is_err(), "{i}");
    }
}

// ------------------------------------------------------------ by themselves

#[test]
fn a_picnic_starts_by_itself_for_a_few_and_costs_nothing() {
    let cfg = only(Kind::Picnic);
    let mut s = SimState::new(42, &cfg).unwrap();
    s.camp.food = 200;
    let g = until_held(&mut s, &cfg, 6);
    let d = cfg.gatherings.def(Kind::Picnic);
    assert_eq!(g.kind, Kind::Picnic);
    assert!((d.starts.0..=d.starts.1).contains(&minute(&s, &cfg)));
    assert!(g.guests.len() >= 3 && g.guests.len() <= d.guests as usize);
    let had = s.overseer.sprigs();
    let end = to_the_end(&mut s, &cfg);
    assert!(came(&end).len() >= 3, "{:?}", end.guests);
    assert!(s.overseer.sprigs() >= had);
}

#[test]
fn a_picnic_needs_food_in_store_and_no_snow() {
    let cfg = only(Kind::Picnic);
    let mut s = SimState::new(42, &cfg).unwrap();
    for _ in 0..2 * cfg.time.ticks_per_day {
        s.camp.food = 0;
        s.step(&cfg);
        assert!(s.gather.now().is_none());
    }
    let mut s = SimState::new(42, &cfg).unwrap();
    while s.calendar(&cfg).season != Season::Winter {
        s.clock.epoch_unix += 10 * 86_400;
    }
    for _ in 0..2 * cfg.time.ticks_per_day {
        s.camp.food = 200;
        s.step(&cfg);
        assert!(s.gather.now().is_none());
    }
}

#[test]
fn a_table_brings_the_picnic_to_it_and_more_people() {
    let cfg = only(Kind::Picnic);
    let mut s = SimState::new(3, &cfg).unwrap();
    s.camp.food = 200;
    let few = until_held(&mut s, &cfg, 6).guests.len();
    let mut s = SimState::new(3, &cfg).unwrap();
    rich(&mut s, &cfg);
    let table = put(&mut s, &cfg, "picnic_table");
    s.camp.food = 200;
    let g = until_held(&mut s, &cfg, 6);
    assert!(apart(&s, g.tile, table) <= 1, "{} from {table}", g.tile);
    assert!(g.guests.len() > few, "{} and {few}", g.guests.len());
}

#[test]
fn a_campfire_draws_people_to_the_fire_and_seats_and_lamps_draw_more() {
    let cfg = only(Kind::Campfire);
    let mut s = SimState::new(7, &cfg).unwrap();
    let g = until_held(&mut s, &cfg, 4);
    assert_eq!((g.kind, g.tile), (Kind::Campfire, s.camp.tile));
    let few = g.guests.len();
    let long = g.until - s.tick;
    assert!(came(&to_the_end(&mut s, &cfg)).len() >= 3);

    let mut s = SimState::new(7, &cfg).unwrap();
    rich(&mut s, &cfg);
    for key in ["bench", "lamp", "lamp"] {
        put(&mut s, &cfg, key);
    }
    let g = until_held(&mut s, &cfg, 4);
    assert!(g.guests.len() > few, "{} and {few}", g.guests.len());
    assert!(g.until - s.tick > long, "they stay later");
}

#[test]
fn a_stall_brings_a_market_the_next_day_and_every_week() {
    let cfg = only(Kind::Market);
    let mut s = SimState::new(42, &cfg).unwrap();
    for _ in 0..8 * cfg.time.ticks_per_day {
        s.step(&cfg);
        assert!(s.gather.now().is_none(), "no stall, no market");
    }
    rich(&mut s, &cfg);
    put(&mut s, &cfg, "fruit_stall");
    let bought = s.calendar(&cfg).day;
    let mut days = Vec::new();
    for _ in 0..16 * cfg.time.ticks_per_day {
        s.step(&cfg);
        let day = s.calendar(&cfg).day - bought;
        if let Some(g) = s.gather.now()
            && days.last() != Some(&day)
        {
            assert_eq!(g.kind, Kind::Market);
            days.push(day);
        }
    }
    assert!(days[0] <= 1, "{days:?}");
    assert!(days.len() >= 2, "{days:?}");
    assert!(days.windows(2).all(|d| d[1] - d[0] == 7), "{days:?}");
}

#[test]
fn some_days_have_a_gathering_and_some_do_not() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let mut s = SimState::new(42, &cfg).unwrap();
    let first = s.calendar(&cfg).day;
    let mut held: Vec<(Kind, i64)> = Vec::new();
    for _ in 0..20 * cfg.time.ticks_per_day {
        s.step(&cfg);
        if let Some(g) = s.gather.now() {
            let day = s.calendar(&cfg).day - first;
            if held.last() != Some(&(g.kind, day)) {
                held.push((g.kind, day));
            }
        }
    }
    let n = |k| held.iter().filter(|h| h.0 == k).count();
    assert!((2..=14).contains(&n(Kind::Picnic)), "{held:?}");
    assert!((2..=14).contains(&n(Kind::Campfire)), "{held:?}");
    assert_eq!(held.len(), n(Kind::Picnic) + n(Kind::Campfire));
}

#[test]
fn guests_have_spots_of_their_own_clear_of_the_tables() {
    let cfg = quiet();
    for kind in PAID {
        let mut s = SimState::new(42, &cfg).unwrap();
        rich(&mut s, &cfg);
        s.book(kind, &cfg).unwrap();
        let g = until_held(&mut s, &cfg, 2);
        let mut spots: Vec<u32> = g.guests.iter().map(|x| x.tile).collect();
        assert_eq!(spots.len(), s.villagers.len(), "{kind:?} asks everybody");
        spots.sort_unstable();
        spots.dedup();
        assert_eq!(spots.len(), g.guests.len(), "{kind:?}");
        let taken = g.covers(&s.world);
        for &t in &spots {
            assert!(!taken.contains(&t), "{kind:?}");
            assert!(terrarium_core::path::passable(&s.world, t));
        }
    }
}

// ------------------------------------------------------------------- paid

/// Tiles around the corner of a part that something stands on: trees,
/// houses, water, and the edge of the map.
fn in_the_way(s: &SimState, corner: u32, x: (i32, i32), y: (i32, i32)) -> usize {
    use terrarium_core::terrain::{Resource, Terrain as Water};
    let w = s.world.width() as i32;
    let (cx, cy) = (corner as i32 % w, corner as i32 / w);
    let taken = |t: u32| {
        let house = |b: &terrarium_core::camp::Building| {
            terrarium_core::camp::covers(&s.world, b.kind, b.tile, t)
        };
        s.buildings.iter().any(house)
            || matches!(
                s.world.terrain_at(t as usize),
                Water::DeepWater | Water::ShallowWater | Water::River
            )
            || s.world.resource_at(t as usize) != Resource::None
    };
    let all = (y.0..=y.1).flat_map(|dy| (x.0..=x.1).map(move |dx| (cx + dx, cy + dy)));
    all.filter(|&(x, y)| taken((y * w + x) as u32)).count()
}

#[test]
fn an_event_is_held_on_an_open_lawn_with_nothing_in_front_of_it() {
    let cfg = quiet();
    for seed in [42, 9, 3, 5] {
        let mut s = SimState::new(seed, &cfg).unwrap();
        for _ in 0..60 {
            s.quiet_day(&cfg);
        }
        for _ in 0..cfg.time.ticks_per_day {
            s.step(&cfg);
        }
        let (corner, _) = s.planned(Kind::PuppetShow, &cfg).unwrap();
        let n = in_the_way(&s, corner, (-1, 4), (0, 5));
        assert_eq!(n, 0, "seed {seed}: the stage is hidden");
        let (_, tables) = s.planned(Kind::Feast, &cfg).unwrap();
        let t = tables[0];
        let n = in_the_way(&s, t.tile, (0, i32::from(t.wide) - 1), (-1, 4));
        assert_eq!(n, 0, "seed {seed}: the table is hidden");
    }
}

#[test]
fn a_market_has_more_buyers_than_sellers() {
    let cfg = only(Kind::Market);
    let mut s = SimState::new(42, &cfg).unwrap();
    rich(&mut s, &cfg);
    s.step(&cfg);
    // Each with room behind it for whoever sells.
    let (w, fire) = (s.world.width(), s.camp.tile);
    let mut stalls = Vec::new();
    for id in 28..=30 {
        let mut near: Vec<u32> = (0..40 * w).map(|k| fire - 20 * w + k).collect();
        let level = |t: u32| s.world.level_at(t as usize);
        near.retain(|&t| (3..18).contains(&apart(&s, t, fire)) && level(t) == level(fire));
        near.sort_by_key(|&t| apart(&s, t, fire));
        let mut roomy = s.clone();
        let fits = |t: &u32| {
            let mut fits = |t| roomy.can_place(id, t, 0, None, &cfg).is_ok();
            fits(*t) && fits(*t - w)
        };
        let t = near.into_iter().find(fits).unwrap();
        s.place(id, t, 0, &cfg).unwrap();
        stalls.push(t);
    }
    let g = until_held(&mut s, &cfg, 12);
    let w = s.world.width();
    let sells = |t: u32| stalls.iter().any(|&stall| stall + 1 == t + w);
    let sellers = g.guests.iter().filter(|x| sells(x.tile)).count();
    assert!(sellers >= 1);
    assert!(
        2 * sellers <= g.guests.len(),
        "{sellers} of {}",
        g.guests.len()
    );
}

#[test]
fn an_event_is_paid_for_starts_that_evening_and_everybody_comes() {
    let cfg = quiet();
    for kind in PAID {
        let mut s = SimState::new(7, &cfg).unwrap();
        rich(&mut s, &cfg);
        until_minute(&mut s, &cfg, 12 * 60);
        let (had, day) = (s.overseer.sprigs(), s.calendar(&cfg).day);
        assert!(s.tonight(kind, &cfg));
        s.book(kind, &cfg).unwrap();
        let d = cfg.gatherings.def(kind);
        assert_eq!(s.overseer.sprigs(), had - d.price);
        assert_eq!(s.gather.booked(), Some(kind));
        let g = until_held(&mut s, &cfg, 1);
        assert_eq!((g.kind, s.calendar(&cfg).day), (kind, day));
        assert!(minute(&s, &cfg).abs_diff(d.starts.0) <= 1);
        assert_eq!(s.gather.booked(), None);
        let end = to_the_end(&mut s, &cfg);
        let n = came(&end).len();
        assert!(n * 4 >= s.villagers.len() * 3, "{kind:?}: {n} came");
    }
}

#[test]
fn paid_for_in_the_evening_it_starts_at_once_and_late_at_night_tomorrow() {
    let cfg = quiet();
    let d = cfg.gatherings.def(Kind::Feast);
    let mut s = SimState::new(42, &cfg).unwrap();
    rich(&mut s, &cfg);
    until_minute(&mut s, &cfg, d.starts.0 + 30);
    s.book(Kind::Feast, &cfg).unwrap();
    for _ in 0..cfg.time.ticks_per_day / 1440 * 2 {
        s.step(&cfg);
    }
    assert!(s.gather.now().is_some());

    let mut s = SimState::new(42, &cfg).unwrap();
    rich(&mut s, &cfg);
    until_minute(&mut s, &cfg, d.starts.1 + 10);
    let day = s.calendar(&cfg).day;
    assert!(!s.tonight(Kind::Feast, &cfg));
    s.book(Kind::Feast, &cfg).unwrap();
    until_held(&mut s, &cfg, 2);
    assert_eq!(s.calendar(&cfg).day, day + 1);
}

#[test]
fn an_event_can_be_called_off_until_it_starts() {
    let cfg = quiet();
    let mut s = SimState::new(42, &cfg).unwrap();
    let poor = s.overseer.sprigs();
    assert!(poor < 400);
    assert_eq!(s.book(Kind::Fireworks, &cfg), Err(Refusal::NotEnoughSprigs));
    assert_eq!(s.book(Kind::Picnic, &cfg), Err(Refusal::NotForSale));
    rich(&mut s, &cfg);
    let had = s.overseer.sprigs();
    s.book(Kind::Fireworks, &cfg).unwrap();
    assert_eq!(s.book(Kind::Feast, &cfg), Err(Refusal::OneAtATime));
    assert!(s.call_off(&cfg));
    assert!(!s.call_off(&cfg), "only once");
    assert_eq!((s.overseer.sprigs(), s.gather.booked()), (had, None));
    s.book(Kind::Feast, &cfg).unwrap();
    until_held(&mut s, &cfg, 2);
    assert!(!s.call_off(&cfg), "it has started");
    assert_eq!(s.book(Kind::Feast, &cfg), Err(Refusal::OneAtATime));
}

#[test]
fn an_event_waits_while_you_are_away() {
    let cfg = quiet();
    let mut s = SimState::new(42, &cfg).unwrap();
    rich(&mut s, &cfg);
    s.book(Kind::PuppetShow, &cfg).unwrap();
    for _ in 0..3 {
        s.quiet_day(&cfg);
    }
    assert_eq!(s.gather.booked(), Some(Kind::PuppetShow));
    assert_eq!(until_held(&mut s, &cfg, 2).kind, Kind::PuppetShow);
    // One that is on when you leave is over when you are back.
    s.quiet_day(&cfg);
    assert!(s.gather.now().is_none());
}

// ----------------------------------------------------------- what it brings

#[test]
fn those_who_came_are_better_friends_and_in_good_spirits() {
    let cfg = quiet();
    let mut grew = Vec::new();
    for kind in PAID {
        let mut s = SimState::new(42, &cfg).unwrap();
        rich(&mut s, &cfg);
        s.book(kind, &cfg).unwrap();
        let mut last = until_held(&mut s, &cfg, 2);
        let mut before = friends(&s);
        while let Some(g) = s.gather.now() {
            last = g.clone();
            before = friends(&s);
            s.step(&cfg);
        }
        grew.push(friends(&s) - before);
        let went = came(&last);
        for v in &s.villagers {
            assert_eq!(s.good_spirits(v.id), went.contains(&v.id), "{}", v.name);
        }
        let day = u64::from(cfg.time.ticks_per_day);
        let days = u64::from(cfg.gatherings.def(kind).spirits_days);
        let id = went[0];
        for _ in 0..days * day - 10 {
            s.step(&cfg);
        }
        if s.villager(id).is_some() {
            assert!(s.good_spirits(id), "{kind:?} lasts {days} days");
            for _ in 0..20 {
                s.step(&cfg);
            }
            assert!(!s.good_spirits(id), "and no longer");
        }
    }
    assert!(grew[1] > grew[0] && grew[1] > grew[2], "{grew:?}");
}

#[test]
fn a_feast_fills_everybody_up_and_leaves_the_store_alone() {
    let cfg = quiet();
    let mut s = SimState::new(42, &cfg).unwrap();
    rich(&mut s, &cfg);
    s.book(Kind::Feast, &cfg).unwrap();
    let mut last = until_held(&mut s, &cfg, 2);
    let mut store = s.camp.food;
    while let Some(g) = s.gather.now() {
        last = g.clone();
        store = s.camp.food;
        s.step(&cfg);
    }
    assert!(s.camp.food + 1 >= store, "at most somebody else's supper");
    for id in came(&last) {
        let food = s.villager(id).unwrap().need(NeedKind::Food);
        assert!(food > NEED_MAX / 100 * 98, "{food}");
    }
}

#[test]
fn a_home_you_order_is_up_sooner_when_the_town_is_in_good_spirits() {
    let fast = quiet();
    // Built on the clock people play on: there most of a job is the work
    // itself, not the way there.
    let mut cfg = quiet();
    cfg.time = SimConfig::embedded().unwrap().time;
    for seed in [42, 7, 64] {
        let mut town = SimState::new(seed, &fast).unwrap();
        for _ in 0..4 * fast.time.ticks_per_day {
            town.step(&fast);
        }
        rich(&mut town, &cfg);
        let mut near: Vec<(u32, u32)> = (0..town.world.len() as u32)
            .map(|t| (apart(&town, t, town.camp.tile), t))
            .filter(|n| (3..24).contains(&n.0))
            .collect();
        near.sort_unstable();
        let lot = |&(_, t): &(u32, u32)| town.build(BuildingKind::Hut, t, &cfg).ok();
        let home = near.iter().find_map(lot).expect("there is a lot for it");
        let built = |cheer: bool| {
            let mut s = town.clone();
            for v in town.villagers.iter().filter(|_| cheer) {
                s.cheer_up(v.id, 1, &cfg);
            }
            let up = |s: &SimState| s.buildings.iter().any(|b| b.id == home && b.complete());
            while !up(&s) {
                s.step(&cfg);
                assert!(s.tick - town.tick < 100_000, "nobody builds it");
            }
            s.tick - town.tick
        };
        let (plain, quick) = (built(false), built(true));
        assert!(quick * 100 < plain * 80, "{seed}: {quick} against {plain}");
    }
}

#[test]
fn the_hungry_and_the_worn_out_stay_away() {
    let cfg = quiet();
    let mut s = SimState::new(42, &cfg).unwrap();
    rich(&mut s, &cfg);
    s.book(Kind::Fireworks, &cfg).unwrap();
    until_held(&mut s, &cfg, 2);
    let (hungry, worn) = (s.villagers[0].id, s.villagers[1].id);
    s.camp.food = 0;
    while s.gather.now().is_some() {
        for v in &mut s.villagers {
            if v.id == hungry {
                v.needs[NeedKind::Food as usize] = 0;
            }
            if v.id == worn {
                v.needs[NeedKind::Rest as usize] = NEED_MAX / 10;
            }
        }
        s.step(&cfg);
        for id in [hungry, worn] {
            let t = &s.villager(id).unwrap().task;
            assert_ne!((t.action, t.stage), (Action::Gather, Stage::Work));
        }
    }
    assert!(!s.good_spirits(hungry) && !s.good_spirits(worn));
}

#[test]
fn nobody_is_left_standing_when_it_is_over() {
    let cfg = quiet();
    let mut s = SimState::new(7, &cfg).unwrap();
    rich(&mut s, &cfg);
    s.book(Kind::PuppetShow, &cfg).unwrap();
    until_held(&mut s, &cfg, 2);
    to_the_end(&mut s, &cfg);
    for _ in 0..5 {
        s.step(&cfg);
    }
    assert!(s.villagers.iter().all(|v| v.task.action != Action::Gather));
}

// ------------------------------------------------------------------- saves

#[test]
fn a_gathering_goes_on_after_a_save() {
    let cfg = quiet();
    let mut s = SimState::new(42, &cfg).unwrap();
    rich(&mut s, &cfg);
    s.book(Kind::Feast, &cfg).unwrap();
    until_held(&mut s, &cfg, 2);
    for _ in 0..200 {
        s.step(&cfg);
    }
    let bytes = save::encode(&s, 1).unwrap();
    let mut again = save::decode(&bytes, &cfg).unwrap().sim;
    assert_eq!(again.hash(), s.hash());
    for _ in 0..2_000 {
        s.step(&cfg);
        again.step(&cfg);
    }
    assert_eq!(again.hash(), s.hash());
}

#[test]
fn a_v16_save_opens_as_it_was() {
    let cfg = quiet();
    let loaded = save::decode(V16_FIXTURE, &cfg).expect("v16 fixture must load");
    let mut s = loaded.sim;
    // Printed by examples/write_fixture.rs when the fixture was made.
    assert_eq!((s.tick, s.villagers.len()), (9_500, 9));
    // As before v25, but its brooks have fords and no bridge came by itself.
    assert_eq!(s.world.hash(), 0x2C30_D3D8_7DC0_4B03);
    assert_eq!(s.hash(), 0x995E_615B_B6A8_C8C9, "nothing gathered yet");
    assert_eq!(s.overseer.sprigs(), 783);
    assert!(s.gather.now().is_none() && s.gather.booked().is_none());
    let bytes = save::encode(&s, loaded.saved_at_unix).unwrap();
    assert_eq!(bytes[4..8], save::FORMAT_VERSION.to_le_bytes());
    assert_eq!(save::decode(&bytes, &cfg).unwrap().sim.hash(), s.hash());
    for _ in 0..cfg.time.ticks_per_day {
        s.step(&cfg);
    }
}
