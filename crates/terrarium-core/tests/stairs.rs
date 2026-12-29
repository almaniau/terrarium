//! Stairs: none come by themselves where the town lives. The player picks a
//! style and a ledge, pays for it bit by bit, and only then can anybody
//! climb.

use std::collections::HashSet;

use terrarium_core::camp::{self, chebyshev};
use terrarium_core::passage::{RAMP_E, RAMP_N, RAMP_S, RAMP_W};
use terrarium_core::path::{beside, passable};
use terrarium_core::{Resource, SimConfig, SimState, save};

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

/// Where `item` can go nearest the fire, with one end in reach and the other
/// not, and how it is turned.
fn spot(s: &mut SimState, item: u16, cfg: &SimConfig) -> Option<(u32, u8)> {
    let (w, fire) = (s.world.width(), s.camp.tile);
    let reach = in_reach(s);
    let mut near: Vec<u32> = (0..s.world.len() as u32)
        .filter(|&t| chebyshev(w, t, fire) <= 48)
        .collect();
    near.sort_by_key(|&t| (chebyshev(w, t, fire), t));
    for t in near {
        let by = |t: u32| {
            s.world
                .neighbors4(t as usize)
                .any(|n| reach.contains(&(n as u32)))
        };
        if !reach.contains(&t) && !by(t) {
            continue;
        }
        for turn in 0..4 {
            if s.can_place(item, t, turn, None, cfg).is_ok() {
                return Some((t, turn));
            }
        }
    }
    None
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
    let ways =
        |s: &SimState| -> Vec<u8> { (0..s.world.len()).map(|i| s.world.crossing_at(i)).collect() };
    assert_eq!(ways(&back), ways(&s));
    assert_eq!(back.hash(), s.hash());
}
