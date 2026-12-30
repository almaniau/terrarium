//! Homes that differ: bigger ones, hearths, gardens, and colors; and a town
//! that grows with its beds.

use terrarium_core::build::Garden;
use terrarium_core::camp::{self, BuildingKind};
use terrarium_core::homes::{DOORS, ROOFS, Upgrade};
use terrarium_core::path::passable;
use terrarium_core::place::{Refusal, Undone};
use terrarium_core::{SimConfig, SimState, save};

const V13_FIXTURE: &[u8] = include_bytes!("fixtures/v13_seed42.sav");

/// A town with homes standing, and Sprigs to spend.
fn town(seed: u64) -> (SimConfig, SimState) {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let mut s = SimState::new(seed, &cfg).unwrap();
    for _ in 0..100_000 {
        if homes(&s).len() >= 3 {
            break;
        }
        s.step(&cfg);
    }
    s.overseer.grant(50_000, &cfg.economy);
    (cfg, s)
}

/// The finished homes, by id.
fn homes(s: &SimState) -> Vec<u32> {
    let all = s.buildings.iter();
    all.filter(|b| b.kind == BuildingKind::Hut && b.complete())
        .map(|b| b.id)
        .collect()
}

fn beds(s: &SimState, id: u32) -> u32 {
    s.buildings.iter().find(|b| b.id == id).unwrap().capacity
}

fn tile(s: &SimState, id: u32) -> u32 {
    s.buildings.iter().find(|b| b.id == id).unwrap().tile
}

fn steps(s: &mut SimState, cfg: &SimConfig, n: u32) {
    for _ in 0..n {
        s.step(cfg);
    }
}

/// A home there is room for a garden beside.
fn with_room(s: &mut SimState, cfg: &SimConfig) -> u32 {
    let all = homes(s);
    let fits = |id: &u32| s.can_improve(*id, Upgrade::Garden, cfg).is_ok();
    all.into_iter().find(fits).expect("room for a garden")
}

const ALL: [Upgrade; 5] = [
    Upgrade::Bigger,
    Upgrade::Hearth,
    Upgrade::Garden,
    Upgrade::Roof(2),
    Upgrade::Door(3),
];

#[test]
fn each_improvement_costs_its_price_once_and_shows_on_the_home() {
    let (cfg, mut s) = town(42);
    let id = with_room(&mut s, &cfg);
    for what in ALL {
        let had = s.overseer.sprigs();
        s.improve(id, what, &cfg).unwrap();
        let price = what.price(&cfg.buildings.homes);
        assert!(price > 0);
        assert_eq!(s.overseer.sprigs(), had - price, "{what:?}");
        let before = s.hash();
        assert_eq!(s.improve(id, what, &cfg), Err(Refusal::NotForSale));
        assert_eq!(s.hash(), before, "{what:?} is not sold twice");
    }
    let lot = s.estate.lot(id);
    assert!(lot.big && lot.hearth && lot.garden != Garden::None);
    assert_eq!((lot.roof, lot.door), (2, 3));
    assert!(!lot.bought, "the town built this one");
    s.improve(id, Upgrade::Roof(0), &cfg).unwrap();
    assert_eq!(s.estate.lot(id).roof, 0, "it can be painted back");
}

#[test]
fn only_finished_homes_are_improved_and_a_refusal_takes_nothing() {
    let (cfg, mut s) = town(42);
    let id = homes(&s)[0];
    let site = (0..s.world.len() as u32)
        .find(|&t| s.can_build(BuildingKind::Hut, t, None, &cfg).is_ok())
        .unwrap();
    let new = s.build(BuildingKind::Hut, site, &cfg).unwrap();
    let well = (0..s.world.len() as u32)
        .find_map(|t| s.build(BuildingKind::Well, t, &cfg).ok())
        .unwrap();
    let before = s.hash();
    for what in ALL {
        assert_eq!(s.improve(new, what, &cfg), Err(Refusal::NotFinished));
        assert!(s.improve(well, what, &cfg).is_err());
        assert!(s.improve(9_999, what, &cfg).is_err());
    }
    let wrong = [Upgrade::Roof(ROOFS), Upgrade::Door(DOORS)];
    for what in wrong {
        assert_eq!(s.improve(id, what, &cfg), Err(Refusal::NotForSale));
    }
    assert_eq!(s.hash(), before);

    let poor = SimState::new(42, &cfg).unwrap().overseer;
    s.overseer = poor;
    let before = s.hash();
    assert_eq!(
        s.improve(id, Upgrade::Bigger, &cfg),
        Err(Refusal::NotEnoughSprigs)
    );
    assert_eq!(s.hash(), before);
}

#[test]
fn a_bigger_home_sleeps_four_and_fills_up() {
    let (cfg, mut s) = town(7);
    let id = homes(&s)[0];
    assert_eq!(beds(&s, id), 2);
    s.improve(id, Upgrade::Bigger, &cfg).unwrap();
    assert_eq!(beds(&s, id), 4);
    // Two people without a home move in, and no house is built for them.
    for v in s
        .villagers
        .iter_mut()
        .filter(|v| v.home != Some(id))
        .take(2)
    {
        let old = v.home.take();
        let of = s.buildings.iter_mut().find(|b| Some(b.id) == old);
        if let Some(b) = of {
            b.residents.retain(|&r| r != v.id);
        }
    }
    let b = s.buildings.iter().find(|b| b.id == id).unwrap();
    let lived = b.residents.len();
    steps(&mut s, &cfg, cfg.buildings.plan_every_ticks + 1);
    let b = s.buildings.iter().find(|b| b.id == id).unwrap();
    assert!(b.residents.len() > lived, "{lived} before");
}

#[test]
fn the_town_holds_as_many_as_its_beds_up_to_24() {
    let (cfg, mut s) = town(42);
    let n = &cfg.neighbors;
    assert_eq!((n.town_cap, n.town_most), (16, 24));
    assert_eq!(s.town_cap(&cfg), 16);
    let mut want = 16;
    for id in homes(&s) {
        s.improve(id, Upgrade::Bigger, &cfg).unwrap();
        want = (want + 2).min(24);
        assert_eq!(s.town_cap(&cfg), want);
    }
    // However many there are.
    for _ in 0..4 {
        let mut b = s.buildings[0].clone();
        b.id = s.next_building_id;
        s.next_building_id += 1;
        s.buildings.push(b);
        let mut lot = s.estate.lots[0];
        lot.building = s.next_building_id - 1;
        s.estate.lots.push(lot);
    }
    assert_eq!(s.town_cap(&cfg), 24);
}

/// Invite people, and let homes go up, until the town takes no more.
fn fill(s: &mut SimState, cfg: &SimConfig) -> usize {
    while (s.villagers.len() as u32) < s.town_cap(cfg) {
        s.overseer.grant(1_000, &cfg.economy);
        if s.free_beds() == 0 {
            let mut all = 0..s.world.len() as u32;
            let site = |t| s.build(BuildingKind::Hut, t, cfg).ok();
            let id = all.find_map(site).expect("room for a home");
            while s.buildings.iter().any(|b| b.id == id && !b.complete()) {
                s.step(cfg);
            }
        }
        for slot in 0..cfg.people.postcards {
            let _ = s.invite(slot, cfg);
        }
        steps(s, cfg, cfg.time.ticks_per_day / 4);
    }
    s.villagers.len()
}

#[test]
fn bigger_homes_let_a_full_town_grow_and_it_stays_content() {
    let (mut cfg, mut s) = town(42);
    cfg.life.enabled = false;
    // The seasons go on; only births and farewells wait. A hand of cards.
    cfg.people.postcards = 8;
    assert_eq!(fill(&mut s, &cfg), 16);
    for _ in 0..2 {
        let plain = |id: &u32| !s.estate.lot(*id).big;
        let id = homes(&s).into_iter().find(plain).unwrap();
        s.improve(id, Upgrade::Bigger, &cfg).unwrap();
    }
    assert_eq!(fill(&mut s, &cfg), 20, "two bigger homes, four more people");
    steps(&mut s, &cfg, 5 * cfg.time.ticks_per_day);
    assert_eq!(s.villagers.len(), 20, "nobody went hungry and left");
    assert!(s.villagers.iter().all(|v| v.hungry_ticks == 0));
}

#[test]
fn a_garden_lies_by_its_home_and_shuts_nobody_in() {
    for seed in [42, 7, 5] {
        let (cfg, mut s) = town(seed);
        let id = with_room(&mut s, &cfg);
        s.improve(id, Upgrade::Garden, &cfg).unwrap();
        let plot = s.garden_tiles(id);
        assert_eq!(plot.len(), 2);
        let house = camp::footprint(&s.world, BuildingKind::Hut, tile(&s, id));
        let w = s.world.width();
        for &t in &plot {
            assert!(!house.contains(&t));
            assert!(house.iter().any(|&h| camp::chebyshev(w, h, t) <= 2));
            assert!(!passable(&s.world, t), "people walk around it");
            let item = cfg.catalog.things.iter().find(|t| t.price > 0).unwrap().id;
            assert_eq!(
                s.can_place(item, t, 0, None, &cfg),
                Err(Refusal::Taken),
                "nothing is put down on it"
            );
        }
        // Everybody still gets home and eats.
        steps(&mut s, &cfg, 3 * cfg.time.ticks_per_day);
        assert!(s.villagers.iter().all(|v| v.hungry_ticks == 0), "{seed}");
    }
}

#[test]
fn most_homes_have_room_for_a_garden() {
    let (mut fit, mut all) = (0, 0);
    for seed in [42, 7, 5, 11, 23, 99] {
        let (cfg, mut s) = town(seed);
        for id in homes(&s) {
            all += 1;
            fit += u32::from(s.improve(id, Upgrade::Garden, &cfg).is_ok());
        }
    }
    assert!(fit * 4 >= all * 3, "{fit} of {all}");
}

#[test]
fn a_garden_brings_in_a_little_food_every_day() {
    let (cfg, mut s) = town(42);
    let mut with = save::decode(&save::encode(&s, 0).unwrap(), &cfg)
        .unwrap()
        .sim;
    let id = with_room(&mut with, &cfg);
    with.improve(id, Upgrade::Garden, &cfg).unwrap();
    let day = s.calendar(&cfg).day;
    while s.clock.calendar(s.tick + 1, &cfg.time).day == day {
        s.step(&cfg);
        with.step(&cfg);
    }
    let (a, b) = (s.camp.food, with.camp.food);
    s.step(&cfg);
    with.step(&cfg);
    let (plain, garden) = (
        s.camp.food as i64 - a as i64,
        with.camp.food as i64 - b as i64,
    );
    assert!(garden > plain, "{garden} and {plain}");
}

#[test]
fn a_home_moves_with_its_garden() {
    let (cfg, mut s) = town(42);
    let id = with_room(&mut s, &cfg);
    s.improve(id, Upgrade::Garden, &cfg).unwrap();
    let old = s.garden_tiles(id);
    let to = (0..s.world.len() as u32)
        .filter(|&t| t != tile(&s, id))
        .collect::<Vec<_>>()
        .into_iter()
        .find(|&t| s.can_build(BuildingKind::Hut, t, Some(id), &cfg).is_ok())
        .expect("somewhere else");
    s.move_building(id, to, &cfg).unwrap();
    let new = s.garden_tiles(id);
    assert_eq!(new.len(), 2);
    for t in &old {
        assert_eq!(s.world.decor_at(*t as usize), new.contains(t));
    }
    assert!(new.iter().all(|&t| s.world.decor_at(t as usize)));
}

#[test]
fn undo_takes_back_every_improvement_and_pays_it_back() {
    let (cfg, mut s) = town(42);
    let id = with_room(&mut s, &cfg);
    let mut was = vec![(s.hash(), s.overseer.sprigs())];
    for what in ALL {
        s.improve(id, what, &cfg).unwrap();
        was.push((s.hash(), s.overseer.sprigs()));
    }
    was.pop();
    for (what, (hash, sprigs)) in ALL.into_iter().zip(was).rev() {
        let back = what.price(&cfg.buildings.homes);
        assert_eq!(s.undo(&cfg), Ok(Undone::Improved { back }));
        assert_eq!((s.hash(), s.overseer.sprigs()), (hash, sprigs), "{what:?}");
    }
    assert!(s.estate.lots.is_empty());
}

#[test]
fn a_bigger_home_somebody_moved_into_stays_big() {
    let (cfg, mut s) = town(42);
    let id = homes(&s)[0];
    s.improve(id, Upgrade::Bigger, &cfg).unwrap();
    let more: Vec<u32> = s.villagers.iter().map(|v| v.id).take(3).collect();
    let b = s.buildings.iter_mut().find(|b| b.id == id).unwrap();
    b.residents = more;
    assert_eq!(s.undo(&cfg), Err(Refusal::NothingToUndo));
    assert!(s.estate.lot(id).big);
}

#[test]
fn improved_homes_survive_a_save_and_go_on_the_same() {
    let (cfg, mut s) = town(42);
    let id = with_room(&mut s, &cfg);
    for what in ALL {
        s.improve(id, what, &cfg).unwrap();
    }
    let bytes = save::encode(&s, 1).unwrap();
    let mut t = save::decode(&bytes, &cfg).unwrap().sim;
    assert_eq!((t.hash(), &t.estate), (s.hash(), &s.estate));
    assert_eq!(t.garden_tiles(id), s.garden_tiles(id));
    for &g in &t.garden_tiles(id) {
        assert!(t.world.decor_at(g as usize));
    }
    steps(&mut s, &cfg, 5_000);
    steps(&mut t, &cfg, 5_000);
    assert_eq!(t.hash(), s.hash());
    assert_eq!(t.undo(&cfg), s.undo(&cfg));
}

#[test]
fn a_v13_save_keeps_everything() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let loaded = save::decode(V13_FIXTURE, &cfg).expect("v13 fixture must load");
    let mut s = loaded.sim;
    // Printed by examples/write_fixture.rs when the fixture was made.
    assert_eq!(s.overseer.sprigs(), 761);
    assert_eq!(
        (s.tick, s.villagers.len(), s.buildings.len()),
        (9_500, 9, 6)
    );
    // As before v25, but its brooks have fords and no bridge came by itself.
    assert_eq!(s.world.hash(), 0xB8A2_39FC_D634_5C4D);
    assert_eq!(s.estate.bought(), [5]);
    assert_eq!(s.estate.lot(5).garden, Garden::None);
    s.step(&cfg);
    // An older game must refuse what it cannot read, not misread it.
    let bytes = save::encode(&s, 7).unwrap();
    let now = save::FORMAT_VERSION;
    assert_eq!(bytes[4..8], now.to_le_bytes(), "saved in the new format");
}

/// The food in store, on average over a week.
fn stored(mut s: SimState, cfg: &SimConfig) -> f64 {
    let mut sum = 0.0;
    for _ in 0..7 * 24 {
        steps(&mut s, cfg, cfg.time.ticks_per_day / 24);
        sum += f64::from(s.camp.food);
    }
    sum / (7.0 * 24.0)
}

#[test]
fn towns_with_gardens_have_more_in_store() {
    let gain = |seed: u64| {
        let (cfg, plain) = town(seed);
        let mut dug = save::decode(&save::encode(&plain, 0).unwrap(), &cfg)
            .unwrap()
            .sim;
        for id in homes(&dug) {
            let _ = dug.improve(id, Upgrade::Garden, &cfg);
        }
        stored(dug, &cfg) - stored(plain, &cfg)
    };
    // One town's luck is worth more than its gardens: look at many.
    let seeds: Vec<u64> = (1..=24).collect();
    let gains: Vec<f64> = std::thread::scope(|t| {
        let all: Vec<_> = seeds.iter().map(|&k| t.spawn(move || gain(k))).collect();
        all.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mean = gains.iter().sum::<f64>() / gains.len() as f64;
    let more = gains.iter().filter(|&&g| g > 0.0).count();
    assert!(mean > 1.0 && more * 2 > gains.len(), "{mean} {gains:?}");
}
