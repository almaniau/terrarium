//! Homes that grow in steps: two floors, then a manor. Saved up for bit by
//! bit, built in a day, and then with walls, roofs, and doors to choose.

use terrarium_core::camp::BuildingKind;
use terrarium_core::homes::{ARCHES, CROWNS, Upgrade, WALLS};
use terrarium_core::place::{Refusal, Undone};
use terrarium_core::{SimConfig, SimState, save};

const V26_FIXTURE: &[u8] = include_bytes!("fixtures/v26_seed42.sav");

/// A town with three homes standing, the first of them bigger, and Sprigs.
fn town(seed: u64) -> (SimConfig, SimState, u32) {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let mut s = SimState::new(seed, &cfg).unwrap();
    while homes(&s).len() < 3 {
        s.step(&cfg);
    }
    s.overseer.grant(50_000, &cfg.economy);
    let id = homes(&s)[0];
    s.improve(id, Upgrade::Bigger, &cfg).unwrap();
    (cfg, s, id)
}

fn homes(s: &SimState) -> Vec<u32> {
    let all = s.buildings.iter();
    all.filter(|b| b.kind == BuildingKind::Hut && b.complete())
        .map(|b| b.id)
        .collect()
}

fn steps(s: &mut SimState, cfg: &SimConfig, n: u32) {
    for _ in 0..n {
        s.step(cfg);
    }
}

/// Pay all of the next step and wait until it is built.
fn grow(s: &mut SimState, id: u32, cfg: &SimConfig) {
    let next = s.next_step(id, cfg).expect("there is one");
    assert!(s.save_for(id, next.missing, cfg).unwrap().done);
    steps(
        s,
        cfg,
        cfg.buildings.homes.build_days * cfg.time.ticks_per_day + 5,
    );
}

fn again(s: &SimState, cfg: &SimConfig) -> SimState {
    let bytes = save::encode(s, 0).unwrap();
    save::decode(&bytes, cfg).unwrap().sim
}

#[test]
fn the_steps_come_one_after_another() {
    let (cfg, mut s, id) = town(42);
    let h = cfg.buildings.homes.clone();
    assert_eq!((h.bigger, h.two_floors, h.manor), (180, 1_200, 3_000));
    let cottage = homes(&s)[1];
    assert_eq!(
        s.next_step(cottage, &cfg),
        None,
        "a bigger home comes first"
    );
    assert_eq!(s.save_for(cottage, 50, &cfg), Err(Refusal::NotForSale));
    for (step, price) in [(1, h.two_floors), (2, h.manor)] {
        let next = s.next_step(id, &cfg).unwrap();
        assert_eq!((next.step, next.price, next.missing), (step, price, price));
        grow(&mut s, id, &cfg);
        assert_eq!(s.fine(id).step, step);
        assert_eq!(s.fine(id).paid, 0, "nothing is left over");
    }
    assert_eq!(s.next_step(id, &cfg), None, "a manor is as far as it goes");
    assert_eq!(s.save_for(id, 50, &cfg), Err(Refusal::NotForSale));
}

#[test]
fn a_step_is_saved_up_for_bit_by_bit() {
    let (cfg, mut s, id) = town(42);
    let (had, price) = (s.overseer.sprigs(), cfg.buildings.homes.two_floors);
    let paid = s.save_for(id, 250, &cfg).unwrap();
    assert_eq!((paid.amount, paid.done), (250, false));
    assert_eq!(s.next_step(id, &cfg).unwrap().missing, price - 250);
    assert!(!s.fine(id).building(), "nothing is built yet");
    let paid = s.save_for(id, 9_999, &cfg).unwrap();
    assert_eq!((paid.amount, paid.done), (price - 250, true));
    assert_eq!(s.overseer.sprigs(), had - price, "never more than it costs");
    assert!(s.fine(id).building());
    assert_eq!(s.next_step(id, &cfg), None, "one at a time");
    assert_eq!(s.save_for(id, 50, &cfg), Err(Refusal::NotForSale));
}

#[test]
fn a_refusal_takes_nothing() {
    let (cfg, mut s, id) = town(42);
    let site = (0..s.world.len() as u32)
        .find_map(|t| s.build(BuildingKind::Hut, t, &cfg).ok())
        .unwrap();
    s.overseer = SimState::new(42, &cfg).unwrap().overseer;
    let before = s.hash();
    assert_eq!(s.save_for(id, 0, &cfg), Err(Refusal::NotForSale));
    assert_eq!(s.save_for(id, 1_000, &cfg), Err(Refusal::NotEnoughSprigs));
    assert_eq!(s.save_for(site, 50, &cfg), Err(Refusal::NotForSale));
    assert_eq!(s.save_for(9_999, 50, &cfg), Err(Refusal::NotForSale));
    assert_eq!(s.hash(), before);
}

#[test]
fn it_takes_a_day_and_people_go_on_living_there() {
    let (cfg, mut s, id) = town(42);
    let lived = |s: &SimState| {
        let b = s.buildings.iter().find(|b| b.id == id).unwrap();
        (b.capacity, b.residents.len(), b.complete())
    };
    let was = lived(&s);
    s.save_for(id, 9_999, &cfg).unwrap();
    let day = cfg.time.ticks_per_day;
    assert_eq!(cfg.buildings.homes.build_days, 1);
    steps(&mut s, &cfg, day - 10);
    assert_eq!(s.fine(id).step, 0);
    assert!(lived(&s).1 >= was.1 && lived(&s).0 == was.0 && lived(&s).2);
    steps(&mut s, &cfg, 15);
    assert_eq!(s.fine(id).step, 1);
    assert!(!s.fine(id).building());
    assert_eq!(lived(&s).0, was.0, "no more beds than before");
}

#[test]
fn undo_gives_the_sprigs_back_until_it_is_being_built() {
    let (cfg, mut s, id) = town(42);
    let (hash, had) = (s.hash(), s.overseer.sprigs());
    s.save_for(id, 250, &cfg).unwrap();
    s.save_for(id, 100, &cfg).unwrap();
    assert_eq!(s.undo(&cfg), Ok(Undone::Improved { back: 100 }));
    assert_eq!(s.undo(&cfg), Ok(Undone::Improved { back: 250 }));
    assert_eq!((s.hash(), s.overseer.sprigs()), (hash, had));
    // The home has to stay bigger while it grows.
    s.save_for(id, 9_999, &cfg).unwrap();
    assert_eq!(s.undo(&cfg), Err(Refusal::NothingToUndo));
    assert!(s.estate.lot(id).big);
    assert!(s.fine(id).building());
}

#[test]
fn walls_come_with_two_floors_and_shapes_with_a_manor() {
    let (cfg, mut s, id) = town(42);
    let (wall, crown, arch) = (Upgrade::Walls(2), Upgrade::Crown(1), Upgrade::Arch(2));
    for what in [wall, crown, arch] {
        assert_eq!(s.improve(id, what, &cfg), Err(Refusal::NotForSale));
    }
    grow(&mut s, id, &cfg);
    let had = s.overseer.sprigs();
    s.improve(id, wall, &cfg).unwrap();
    assert_eq!(s.overseer.sprigs(), had - cfg.buildings.homes.paint);
    assert_eq!(s.improve(id, crown, &cfg), Err(Refusal::NotForSale));
    grow(&mut s, id, &cfg);
    s.improve(id, crown, &cfg).unwrap();
    s.improve(id, arch, &cfg).unwrap();
    let f = s.fine(id);
    assert_eq!((f.walls, f.crown, f.arch), (2, 1, 2), "walls are kept");
    let wrong = [
        Upgrade::Walls(WALLS),
        Upgrade::Crown(CROWNS),
        Upgrade::Arch(ARCHES),
        wall,
    ];
    for what in wrong {
        assert_eq!(s.improve(id, what, &cfg), Err(Refusal::NotForSale));
    }
    let back = cfg.buildings.homes.paint;
    assert_eq!(s.undo(&cfg), Ok(Undone::Improved { back }));
    assert_eq!(s.fine(id).arch, 0);
}

#[test]
fn a_better_home_is_worth_living_in() {
    let (cfg, mut s, id) = town(42);
    let who = s.buildings.iter().find(|b| b.id == id).unwrap();
    let who = who.residents.clone();
    assert!(!who.is_empty());
    grow(&mut s, id, &cfg);
    assert!(
        who.iter().all(|&v| s.good_spirits(v)),
        "they are glad of it"
    );
    // And again and again, more so in a manor.
    let glad = |s: &SimState| {
        let mut t = again(s, &cfg);
        let mut n = 0;
        for _ in 0..24 {
            steps(&mut t, &cfg, cfg.time.ticks_per_day);
            n += u32::from(t.good_spirits(who[0]));
        }
        n
    };
    let two = glad(&s);
    grow(&mut s, id, &cfg);
    let manor = glad(&s);
    assert!(two >= 5 && manor > two, "{two} and {manor} days of 24");
}

#[test]
fn steps_survive_a_save_and_go_on_the_same() {
    let (cfg, mut s, id) = town(42);
    grow(&mut s, id, &cfg);
    s.improve(id, Upgrade::Walls(3), &cfg).unwrap();
    s.save_for(id, 700, &cfg).unwrap();
    let mut t = again(&s, &cfg);
    assert_eq!((t.hash(), t.fine(id)), (s.hash(), s.fine(id)));
    assert_eq!(s.fine(id).paid, 700);
    // Half built, too.
    for x in [&mut s, &mut t] {
        x.save_for(id, 9_999, &cfg).unwrap();
        steps(x, &cfg, 100);
    }
    let mut u = again(&s, &cfg);
    for x in [&mut s, &mut t, &mut u] {
        steps(x, &cfg, cfg.time.ticks_per_day + 5);
        assert_eq!(x.fine(id).step, 2);
    }
    assert_eq!((t.hash(), u.hash()), (s.hash(), s.hash()));
}

#[test]
fn a_home_that_grows_can_be_moved() {
    let (cfg, mut s, id) = town(42);
    s.save_for(id, 9_999, &cfg).unwrap();
    let to = (0..s.world.len() as u32)
        .find(|&t| s.can_build(BuildingKind::Hut, t, Some(id), &cfg).is_ok())
        .expect("somewhere else");
    s.move_building(id, to, &cfg).unwrap();
    assert!(s.fine(id).building());
    steps(&mut s, &cfg, cfg.time.ticks_per_day + 5);
    assert_eq!(s.fine(id).step, 1);
}

#[test]
fn what_a_save_says_of_no_home_is_let_go() {
    let (cfg, mut s, id) = town(42);
    grow(&mut s, id, &cfg);
    let mut odd = s.fine(id);
    odd.building = 9_999;
    s.fine.push(odd);
    s.fine[0].walls = 99;
    let t = again(&s, &cfg);
    assert_eq!(t.fine.len(), 1);
    assert_eq!((t.fine(id).step, t.fine(id).walls), (1, 0));
}

#[test]
fn a_v26_save_keeps_everything() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let mut s = save::decode(V26_FIXTURE, &cfg).expect("it loads").sim;
    // Printed when the file was written, by the last game before this one.
    assert_eq!((s.tick, s.villagers.len()), (1_110, 8));
    assert_eq!(s.overseer.sprigs(), 4_760);
    assert_eq!(s.hash(), 0x587B_B6CB_1C1B_59C8, "not a thing is different");
    let lot = s.estate.lot(0);
    assert!(lot.big && lot.roof == 2 && s.estate.lot(1).hearth);
    assert!(s.fine.is_empty(), "nothing grew by itself");
    assert_eq!(s.next_step(0, &cfg).unwrap().step, 1);
    s.step(&cfg);
}
