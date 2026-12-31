//! Stairs: none come by themselves where the town lives. The player picks a
//! style and a ledge, pays for it bit by bit, and only then can anybody
//! climb.

use std::collections::HashSet;

use terrarium_core::camp::{self, chebyshev};
use terrarium_core::land::Job;
use terrarium_core::passage::{RAMP_E, RAMP_N, RAMP_S, RAMP_W};
use terrarium_core::path::{beside, passable};
use terrarium_core::place::{Refusal, Undone};
use terrarium_core::{Resource, SimConfig, SimState, Terrain, save};

/// The five, with what they cost.
const STAIRS: [(&str, u32); 5] = [
    ("log_steps", 800),
    ("plank_stairs", 1400),
    ("stone_stairs", 2200),
    ("brick_stairs", 3000),
    ("garden_stairs", 4500),
];

const SEEDS: [u64; 3] = [42, 7, 11];
const RAMP: u8 = RAMP_N | RAMP_E | RAMP_S | RAMP_W;

fn id(cfg: &SimConfig, key: &str) -> u16 {
    let thing = cfg.catalog.things.iter().find(|t| t.key == key);
    thing.unwrap_or_else(|| panic!("no {key} in the shop")).id
}

fn town(seed: u64) -> (SimConfig, SimState) {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let mut s = SimState::new(seed, &cfg).unwrap();
    s.step(&cfg);
    s.overseer.grant(50_000, &cfg.economy);
    (cfg, s)
}

/// On the island the town lives on, the middle one of nine.
fn at_home(s: &SimState, t: usize) -> bool {
    let (x, y) = s.world.xy(t);
    let side = s.world.width() / 3;
    (x / side, y / side) == (1, 1)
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

/// The two tiles of a flight at `t`, its top first.
fn ends(s: &SimState, t: u32, turn: u8) -> (u32, u32) {
    let next = t + if turn.is_multiple_of(2) {
        s.world.width()
    } else {
        1
    };
    if turn == 0 || turn == 3 {
        (t, next)
    } else {
        (next, t)
    }
}

/// Everywhere within `far` of the fire, nearest first.
fn around(s: &SimState, far: u32) -> Vec<u32> {
    let (w, fire) = (s.world.width(), s.camp.tile);
    let mut near: Vec<u32> = (0..s.world.len() as u32)
        .filter(|&t| chebyshev(w, t, fire) <= far)
        .collect();
    near.sort_by_key(|&t| (chebyshev(w, t, fire), t));
    near
}

/// Where `item` can go nearest the fire, with one end in reach and the other
/// not, and how it is turned.
fn spot(s: &mut SimState, item: u16, cfg: &SimConfig) -> Option<(u32, u8)> {
    let reach = in_reach(s);
    for t in around(s, 48) {
        for turn in 0..4 {
            let (top, foot) = ends(s, t, turn);
            if reach.contains(&top) != reach.contains(&foot)
                && s.can_place(item, t, turn, None, cfg).is_ok()
            {
                return Some((t, turn));
            }
        }
    }
    None
}

/// A finished `key` as near the fire as it goes: its id, top, and foot.
fn finished(s: &mut SimState, key: &str, cfg: &SimConfig) -> (u32, u32, u32) {
    let item = id(cfg, key);
    let (at, turn) = spot(s, item, cfg).unwrap_or_else(|| panic!("no ledge for {key}"));
    let n = s.place(item, at, turn, cfg).unwrap();
    let price = cfg.catalog.thing(item).unwrap().price;
    assert!(s.pay_towards(n, price, cfg).unwrap().done);
    let (top, foot) = ends(s, at, turn);
    (n, top, foot)
}

fn stand(s: &mut SimState, who: usize, at: u32) {
    let v = &mut s.villagers[who];
    (v.tile, v.next, v.progress) = (at, None, 0);
    v.path.clear();
}

fn ways(s: &SimState) -> Vec<(u8, u8)> {
    let of = |i| (s.world.crossing_at(i), s.world.level_at(i));
    (0..s.world.len()).map(of).collect()
}

#[test]
fn five_flights_are_sold_from_cheap_to_dear() {
    let cfg = SimConfig::embedded().unwrap();
    for (key, price) in STAIRS {
        let thing = cfg.catalog.thing(id(&cfg, key)).unwrap();
        assert_eq!(thing.price, price, "{key}");
        assert_eq!(thing.turns, 4, "{key} faces any way");
        assert!(thing.flat, "{key} is walked on");
    }
}

#[test]
fn none_come_by_themselves_where_the_town_lives() {
    for seed in SEEDS {
        let (_, s) = town(seed);
        let ramps = |home: bool| {
            let of = |&i: &usize| s.world.crossing_at(i) & RAMP != 0 && at_home(&s, i) == home;
            (0..s.world.len()).filter(of).count()
        };
        assert_eq!(ramps(true), 0, "island {seed}");
        assert!(ramps(false) > 0, "nobody could build any elsewhere");
    }
}

#[test]
fn a_flight_is_paid_bit_by_bit_and_climbed_only_when_done() {
    let (cfg, mut s) = town(42);
    for (key, price) in STAIRS {
        let item = id(&cfg, key);
        let (at, turn) = spot(&mut s, item, &cfg).unwrap_or_else(|| panic!("no ledge for {key}"));
        let (had, sprigs) = (in_reach(&s).len(), s.overseer.sprigs());
        let n = s.place(item, at, turn, &cfg).unwrap();
        assert_eq!(s.overseer.sprigs(), sprigs, "the site is free");
        assert!(!s.pay_towards(n, price - 1, &cfg).unwrap().done);
        assert!(in_reach(&s).len() <= had, "{key} is not done");
        assert!(s.pay_towards(n, 1, &cfg).unwrap().done);
        assert!(in_reach(&s).len() > had, "{key} leads somewhere");
        assert_eq!(s.overseer.sprigs(), sprigs - price);
    }
}

#[test]
fn styles_can_be_swapped_as_taking_one_away_pays_everything_back() {
    let (cfg, mut s) = town(42);
    let (log, brick) = (id(&cfg, "log_steps"), id(&cfg, "brick_stairs"));
    let (at, turn) = spot(&mut s, log, &cfg).unwrap();
    let sprigs = s.overseer.sprigs();
    let n = s.place(log, at, turn, &cfg).unwrap();
    assert!(s.pay_towards(n, 800, &cfg).unwrap().done);
    let had = in_reach(&s).len();
    s.take_away(n, &cfg).expect("nobody is up there yet");
    assert_eq!(s.overseer.sprigs(), sprigs);
    let n = s.place(brick, at, turn, &cfg).unwrap();
    assert!(s.pay_towards(n, 3000, &cfg).unwrap().done);
    assert_eq!(in_reach(&s).len(), had, "the same way up");
}

#[test]
fn a_town_without_stairs_has_what_it_needs() {
    for seed in 1..=8 {
        let (_, s) = town(seed);
        let reach = in_reach(&s);
        let of = |r| {
            reach.iter().any(|&t| {
                let mut near = s.world.neighbors4(t as usize);
                near.any(|n| s.world.resource_at(n) == r)
            })
        };
        assert!(of(Resource::Stone), "no stone on island {seed}");
        assert!(of(Resource::Berries), "nothing to eat on island {seed}");
        let near = |&&t: &&u32| chebyshev(s.world.width(), t, s.camp.tile) <= 32;
        let room = reach.iter().filter(near).count();
        assert!(room >= 600, "island {seed}: {room} tiles");
        let up = s.villagers.iter().filter(|v| !reach.contains(&v.tile));
        assert_eq!(up.count(), 0, "somebody is left up a ledge on {seed}");
    }
}

#[test]
fn a_saved_town_finds_its_stairs_again() {
    let (cfg, mut s) = town(7);
    let item = id(&cfg, "stone_stairs");
    let (at, turn) = spot(&mut s, item, &cfg).unwrap();
    let n = s.place(item, at, turn, &cfg).unwrap();
    s.pay_towards(n, 2200, &cfg).unwrap();
    let back = save::decode(&save::encode(&s, 0).unwrap(), &cfg)
        .unwrap()
        .sim;
    assert_eq!(ways(&back), ways(&s));
    assert_eq!(back.hash(), s.hash());
}

// ------------------------------------------------------------ where they go

#[test]
fn each_climbs_as_high_as_it_says_and_no_higher() {
    let (mut told, mut fits) = (HashSet::new(), HashSet::new());
    for seed in SEEDS {
        let (cfg, mut s) = town(seed);
        // Steep ledges are rare: some ground goes all the way up.
        for t in around(&s, 12).into_iter().step_by(5) {
            if s.can_place(1, t, 0, None, &cfg).is_ok() {
                s.world.set_level(t as usize, 3);
            }
        }
        s.world.refresh_passage();
        for (key, _) in STAIRS {
            let item = id(&cfg, key);
            let most = cfg.catalog.thing(item).unwrap().climbs as i32;
            for t in around(&s, 30) {
                for turn in 0..4 {
                    let (top, foot) = ends(&s, t, turn);
                    let level = |t: u32| i32::from(s.world.level_at(t as usize));
                    let up = level(top) - level(foot);
                    let can = s.can_place(item, t, turn, None, &cfg);
                    match can {
                        Ok(()) => {
                            assert!((1..=most).contains(&up), "{key} goes up {up}");
                            fits.insert((key, up));
                        }
                        Err(why) => {
                            assert!(up > 0 || why == Refusal::Flat, "{why:?} on flat ground");
                            told.insert(why);
                        }
                    }
                }
            }
        }
    }
    assert!(fits.contains(&("log_steps", 1)) && fits.contains(&("garden_stairs", 2)));
    for why in [Refusal::Flat, Refusal::TooHigh] {
        assert!(told.contains(&why), "{told:?}");
    }
}

#[test]
fn every_way_around_fits_somewhere() {
    let mut turns = HashSet::new();
    for seed in SEEDS {
        let (cfg, mut s) = town(seed);
        let item = id(&cfg, "log_steps");
        for t in around(&s, 40) {
            turns.extend((0..4).filter(|&k| s.can_place(item, t, k, None, &cfg).is_ok()));
        }
    }
    assert_eq!(turns.len(), 4, "{turns:?}");
}

#[test]
fn pointing_at_a_ledge_is_enough() {
    let (cfg, mut s) = town(42);
    let item = id(&cfg, "stone_stairs");
    let mut found = 0;
    for t in around(&s, 24) {
        let level = |i: usize| s.world.level_at(i);
        let ledge = s
            .world
            .neighbors4(t as usize)
            .any(|n| level(n) != level(t as usize));
        for turn in 0..4 {
            let Some((at, k)) = s.stairs_spot(item, t, turn, &cfg) else {
                assert!(
                    !ledge
                        || s.world.terrain_at(t as usize).is_water()
                        || (0..4).all(|k| { s.can_place(item, t, k, None, &cfg).is_err() })
                );
                continue;
            };
            let (top, foot) = ends(&s, at, k);
            let far = |o| chebyshev(s.world.width(), t, o);
            assert!(far(top).min(far(foot)) <= 1, "right where one points");
            if s.can_place(item, t, turn, None, &cfg).is_ok() {
                assert_eq!(k, turn, "turned as asked where that fits");
            }
            found += u32::from(s.can_place(item, at, k, None, &cfg).is_ok());
        }
    }
    assert!(found > 100, "{found}");
    assert_eq!(
        s.stairs_spot(id(&cfg, "log_bridge"), s.camp.tile, 0, &cfg),
        None
    );
    assert_eq!(s.stairs_spot(item, u32::MAX, 0, &cfg), None);
}

#[test]
fn one_flight_is_paid_for_at_a_time_beside_a_bridge() {
    let (cfg, mut s) = town(42);
    let (log, brick) = (id(&cfg, "log_steps"), id(&cfg, "brick_stairs"));
    let (at, turn) = spot(&mut s, log, &cfg).unwrap();
    let n = s.place(log, at, turn, &cfg).unwrap();
    assert!(!s.for_sale(log, &cfg) && !s.for_sale(brick, &cfg));
    assert!(s.for_sale(id(&cfg, "log_bridge"), &cfg));
    assert_eq!(s.stairs_under_way(&cfg).map(|p| p.id), Some(n));
    s.pay_towards(n, 800, &cfg).unwrap();
    assert!(s.for_sale(log, &cfg) && s.for_sale(brick, &cfg));
}

// ------------------------------------------------------------ living with it

#[test]
fn the_town_climbs_it_and_nobody_goes_up_a_ledge_elsewhere() {
    let (cfg, mut s) = town(42);
    let (_, top, foot) = finished(&mut s, "plank_stairs", &cfg);
    // Somebody is up there already, and the others see to what grows there.
    stand(&mut s, 0, top);
    let mut over = 0;
    for _ in 0..3 * cfg.time.ticks_per_day {
        let was: Vec<(u32, u32)> = s.villagers.iter().map(|v| (v.id, v.tile)).collect();
        s.camp.food = s.camp.food.max(200);
        s.step(&cfg);
        for v in &s.villagers {
            let Some(&(_, from)) = was.iter().find(|(id, _)| *id == v.id) else {
                continue;
            };
            let level = |t: u32| s.world.level_at(t as usize);
            let home = at_home(&s, from as usize) && at_home(&s, v.tile as usize);
            if home && level(from) != level(v.tile) {
                let ends = [from, v.tile];
                assert!(ends.contains(&top) && ends.contains(&foot), "{}", v.name);
                over += 1;
            }
        }
    }
    assert!(over > 0, "nobody climbed");
}

#[test]
fn it_stays_while_somebody_is_on_it_or_beyond_it() {
    let (cfg, mut s) = town(42);
    let was = in_reach(&s);
    let (n, top, foot) = finished(&mut s, "log_steps", &cfg);
    let far = in_reach(&s).into_iter().filter(|t| !was.contains(t));
    let beyond = far.filter(|&t| t != top && t != foot).max().unwrap();
    let home = s.villagers[0].tile;
    for at in [top, foot, beyond] {
        stand(&mut s, 0, at);
        assert!(s.may_take_away(n, &cfg).is_err());
        assert_eq!(s.take_away(n, &cfg), None);
        assert!(
            s.world.ramp_between(top as usize, foot as usize),
            "it still stands"
        );
    }
    stand(&mut s, 0, home);
    let hash = s.hash();
    assert_eq!(s.may_take_away(n, &cfg), Ok(()));
    assert_eq!(s.hash(), hash, "asking changes nothing");
    assert_eq!(s.take_away(n, &cfg), Some(800));
    assert_eq!(in_reach(&s).len(), was.len());
    assert!(matches!(
        s.undo(&cfg),
        Ok(Undone::Removed { cost: 800, .. })
    ));
    assert!(s.world.ramp_between(top as usize, foot as usize));
}

#[test]
fn it_can_be_moved_to_another_ledge() {
    let (cfg, mut s) = town(42);
    let item = id(&cfg, "log_steps");
    let (n, top, foot) = finished(&mut s, "log_steps", &cfg);
    let w = s.world.width();
    let to = around(&s, 48).into_iter().find_map(|t| {
        let far = chebyshev(w, t, top) > 4;
        let turn = (0..4).find(|&k| far && s.can_place(item, t, k, Some(n), &cfg).is_ok())?;
        Some((t, turn))
    });
    let (at, turn) = to.expect("another ledge");
    let sprigs = s.overseer.sprigs();
    s.move_placed(n, at, turn, &cfg).unwrap();
    let (a, b) = ends(&s, at, turn);
    assert!(s.world.ramp_between(a as usize, b as usize));
    assert!(!s.world.ramp_between(top as usize, foot as usize));
    assert_eq!(s.overseer.sprigs(), sprigs, "moving is free");
    let back = save::decode(&save::encode(&s, 0).unwrap(), &cfg)
        .unwrap()
        .sim;
    assert_eq!(ways(&back), ways(&s));
}

#[test]
fn the_ground_under_it_stays_as_it_is() {
    let (cfg, mut s) = town(42);
    let (_, top, foot) = finished(&mut s, "garden_stairs", &cfg);
    for t in [top, foot] {
        assert_eq!(s.can_mark(t, Job::Dig, &cfg), Err(Refusal::Taken));
        assert_eq!(s.can_mark(t, Job::Plant, &cfg), Err(Refusal::Taken));
        let to = if t == top { foot } else { top };
        let to = s.world.level_at(to as usize);
        assert_eq!(s.can_level(t, to, &cfg), Err(Refusal::Taken));
        assert!(s.can_place(1, t, 0, None, &cfg).is_err());
        assert!(
            s.world.object_at(t as usize).is_none(),
            "nothing grows on it"
        );
    }
}

#[test]
fn newcomers_find_the_way_into_a_town_up_on_a_ledge() {
    for seed in [42, 7, 11, 3] {
        let (cfg, mut s) = town(seed);
        s.camp.food = 400;
        for _ in 0..200 {
            s.step(&cfg);
        }
        let Some(slot) = (0..4u8).find(|&k| s.can_invite(k, &cfg).is_ok()) else {
            continue;
        };
        let who = s
            .invite(slot, &cfg)
            .unwrap_or_else(|e| panic!("island {seed}: {e:?}"));
        let at = s.villagers.iter().find(|v| v.id == who).unwrap().tile;
        assert!(
            in_reach(&s).contains(&at),
            "island {seed}: they can walk in"
        );
    }
}

// ------------------------------------------------------------ older towns

const V25_FIXTURE: &[u8] = include_bytes!("fixtures/v25_seed42.sav");

/// The file as it was written, but for the buildings and fields that are not
/// on the level of the fire.
fn older_town(cfg: &SimConfig) -> Vec<u8> {
    let mut s = save::decode_unmoved(V25_FIXTURE, cfg).unwrap().sim;
    let level = s.world.level_at(s.camp.tile as usize);
    let world = &s.world;
    s.buildings
        .retain(|b| world.level_at(b.tile as usize) == level);
    let off = |i: &usize| s.world.level_at(*i) != level;
    let fields = |i: &usize| s.world.terrain_at(*i) == Terrain::Farmland;
    let gone: Vec<usize> = (0..s.world.len()).filter(off).filter(fields).collect();
    for i in gone {
        s.world.clear_resource(i);
        s.world.set_terrain(i, Terrain::Grass);
    }
    let mut bytes = save::encode(&s, 0).unwrap();
    // It did not say yet which homes grew further, nor whether slopes come
    // by themselves.
    assert_eq!((bytes.pop(), bytes.pop()), (Some(0), Some(0)));
    let body = bytes.split_off(20);
    bytes[4..8].copy_from_slice(&25u32.to_le_bytes());
    bytes[8..16].copy_from_slice(&(body.len() as u64).to_le_bytes());
    bytes[16..20].copy_from_slice(&crc32fast::hash(&body).to_le_bytes());
    bytes.extend(body);
    bytes
}

fn small_islands() -> SimConfig {
    let mut cfg = SimConfig::embedded().unwrap().with_fast_clock();
    cfg.land.roam = 200;
    cfg
}

#[test]
fn an_older_town_gives_up_its_free_slopes_once_and_keeps_its_people() {
    let cfg = small_islands();
    let file = older_town(&cfg);
    let old = save::decode_unmoved(&file, &cfg).unwrap().sim;
    let new = save::decode(&file, &cfg).unwrap().sim;
    let ramps = |s: &SimState| {
        let on = |&i: &usize| s.world.crossing_at(i) & RAMP != 0 && at_home(s, i);
        (0..s.world.len()).filter(on).count()
    };
    assert!(ramps(&old) > 0);
    assert_eq!(ramps(&new), 0);
    let reach = in_reach(&new);
    let who = |s: &SimState| s.villagers.iter().map(|v| v.id).collect::<Vec<_>>();
    assert_eq!(who(&new), who(&old));
    for v in &new.villagers {
        let by = camp::neighbors8(&new.world, v.tile);
        let out = by.iter().any(|t| reach.contains(t)) || reach.contains(&v.tile);
        assert!(out, "{} is left up a ledge", v.name);
    }
    assert_eq!(new.overseer.sprigs(), old.overseer.sprigs());
    assert_eq!(new.buildings.len(), old.buildings.len());
    // It happens once.
    let again = save::decode(&save::encode(&new, 0).unwrap(), &cfg)
        .unwrap()
        .sim;
    assert_eq!(again.hash(), new.hash());
    assert_eq!(ways(&again), ways(&new));
}

#[test]
fn a_town_that_could_not_live_without_keeps_its_slopes() {
    let mut tight = small_islands();
    tight.land.roam = 100_000;
    // One has too little room, and the other a farm down a ledge.
    let small = (older_town(&tight), tight);
    let farm = (V25_FIXTURE.to_vec(), small_islands());
    for (file, cfg) in [small, farm] {
        let old = save::decode_unmoved(&file, &cfg).unwrap().sim;
        let new = save::decode(&file, &cfg).unwrap().sim;
        assert_eq!(ways(&new), ways(&old));
        assert!(!new.world.ways_are_built());
        let again = save::decode(&save::encode(&new, 0).unwrap(), &cfg)
            .unwrap()
            .sim;
        assert_eq!(ways(&again), ways(&old), "for good");
    }
}

#[test]
fn no_slope_on_the_next_island_is_a_way_around() {
    for seed in [42, 3, 7] {
        let (_, s) = town(seed);
        // Everywhere one could walk on all of the known and unknown land.
        let mut seen = vec![false; s.world.len()];
        let mut next = vec![s.camp.tile as usize];
        seen[next[0]] = true;
        while let Some(t) = next.pop() {
            for n in s.world.neighbors4(t) {
                if !seen[n] && s.world.step_ok(t, n) {
                    seen[n] = true;
                    next.push(n);
                }
            }
        }
        let level = s.world.level_at(s.camp.tile as usize);
        let mut home = (0..s.world.len()).filter(|&t| seen[t] && at_home(&s, t));
        assert!(home.all(|t| s.world.level_at(t) == level), "island {seed}");
    }
}

/// Somebody who began right below the town's ledge was taken for being in it,
/// and starved there with plenty in store.
#[test]
fn everybody_begins_where_they_can_walk_to_the_fire() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    for seed in [221, 42, 14, 33] {
        let s = SimState::new(seed, &cfg).unwrap();
        let reach = in_reach(&s);
        for v in &s.villagers {
            let out = |t: &u32| beside(&s.world, *t, v.tile);
            let home = reach.contains(&v.tile) || reach.iter().any(out);
            assert!(home, "seed {seed}: {} is shut out", v.name);
        }
    }
}
