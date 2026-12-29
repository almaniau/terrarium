//! Bridges: none come by themselves. The player picks a style and a spot,
//! pays for it bit by bit, and only then can anybody cross.

use std::collections::HashSet;

use terrarium_core::camp::{self, chebyshev};
use terrarium_core::catalog::Sale;
use terrarium_core::land::Job;
use terrarium_core::passage::{BRIDGE_EW, BRIDGE_NS};
use terrarium_core::path::{Pathfinder, beside, passable, step_cost};
use terrarium_core::place::{Refusal, Undone};
use terrarium_core::{SimConfig, SimState, save};

/// The five, with what they cost and the most tiles they span.
const BRIDGES: [(&str, u32, u32); 5] = [
    ("log_bridge", 900, 3),
    ("rope_bridge", 1600, 4),
    ("stone_bridge", 2500, 4),
    ("brick_bridge", 3500, 5),
    ("covered_bridge", 5000, 5),
];

const SEEDS: [u64; 3] = [7, 5, 11];

/// How far east of the fire the river runs.
const OFF: u32 = 9;

fn id(cfg: &SimConfig, key: &str) -> u16 {
    cfg.catalog.things.iter().find(|t| t.key == key).unwrap().id
}

/// A town with a straight river `wide` tiles across, from the north edge of
/// the world to the south, `OFF` tiles east of the fire.
fn split(seed: u64, wide: u32) -> (SimConfig, SimState) {
    let mut cfg = SimConfig::embedded().unwrap().with_fast_clock();
    // Only the river made here.
    cfg.rivers.tries = 0;
    let mut s = SimState::new(seed, &cfg).unwrap();
    s.step(&cfg);
    let (x, y) = s.world.xy(s.camp.tile as usize);
    // Level ground on both sides, as no slopes come by themselves.
    let level = s.world.level_at(s.camp.tile as usize);
    for y in y - 40..y + 40 {
        for x in x + 3..x + OFF + wide + 20 {
            let i = s.world.idx(x, y);
            if !s.world.terrain_at(i).is_water() {
                s.world.set_level(i, level);
            }
        }
    }
    let x = x + OFF;
    for y in 0..s.world.height() {
        for x in x..x + wide {
            let i = s.world.idx(x, y);
            if !s.world.terrain_at(i).is_water() {
                let level = s.world.level_at(i);
                s.world.run_river(i, level);
            }
        }
    }
    s.world.refresh_passage();
    // Everybody on the town's side.
    let door = camp::neighbors8(&s.world, s.camp.tile);
    let door = door.into_iter().find(|&t| beside(&s.world, t, s.camp.tile));
    for who in 0..s.villagers.len() {
        stand(&mut s, who, door.unwrap());
    }
    s.overseer.grant(50_000, &cfg.economy);
    (cfg, s)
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

/// Where `item` can go over the river nearest the fire, with its near bank in
/// reach.
fn spot(s: &mut SimState, item: u16, cfg: &SimConfig) -> Option<u32> {
    let reach = in_reach(s);
    let (x, y) = s.world.xy(s.camp.tile as usize);
    let w = s.world.width();
    (0..40u32)
        .flat_map(|d| [y - d, y + d])
        .map(|y| y * w + x + OFF)
        .find(|&t| {
            let ends = [t - 1, t + w - 1].iter().all(|b| reach.contains(b));
            ends && s.can_place(item, t, 0, None, cfg).is_ok()
        })
}

/// A finished `key` bridge as near the fire as it goes, and its id.
fn finished(s: &mut SimState, key: &str, cfg: &SimConfig) -> u32 {
    let item = id(cfg, key);
    let at = spot(s, item, cfg).expect("somewhere to cross");
    let n = s.place(item, at, 0, cfg).unwrap();
    let price = cfg.catalog.thing(item).unwrap().price;
    assert!(s.pay_towards(n, price, cfg).unwrap().done);
    n
}

fn deck(s: &SimState, n: u32, cfg: &SimConfig) -> Vec<u32> {
    let p = s.overseer.placed.iter().find(|p| p.id == n).unwrap();
    s.placed_tiles(p, cfg)
}

fn stand(s: &mut SimState, who: usize, at: u32) {
    let v = &mut s.villagers[who];
    (v.tile, v.next, v.progress) = (at, None, 0);
    v.path.clear();
}

/// The crossing bits and the level of every tile.
fn ways(s: &SimState) -> Vec<(u8, u8)> {
    let of = |i| (s.world.crossing_at(i), s.world.level_at(i));
    (0..s.world.len()).map(of).collect()
}

// ------------------------------------------------------------ what there is

#[test]
fn five_bridges_are_sold_from_cheap_to_dear() {
    let cfg = SimConfig::embedded().unwrap();
    let (all, rest): (Vec<_>, Vec<_>) =
        (cfg.catalog.things.iter()).partition(|t| t.sale == Sale::Bridge);
    let all: Vec<_> = all
        .iter()
        .map(|t| (t.key.as_str(), t.price, t.span))
        .collect();
    assert_eq!(all, BRIDGES);
    assert!(rest.iter().all(|t| t.span == 0), "only bridges span water");
}

#[test]
fn none_comes_by_itself() {
    for seed in SEEDS {
        let (_, s) = split(seed, 1);
        let bridges = (0..s.world.len()).filter(|&i| s.world.bridge_at(i));
        assert_eq!(bridges.count(), 0, "seed {seed}");
        // So what lies across the river is out of reach.
        let (x, y) = s.world.xy(s.camp.tile as usize);
        let across = |t: &&u32| {
            let (a, b) = s.world.xy(**t as usize);
            (x + OFF + 1..x + 30).contains(&a) && b.abs_diff(y) < 10
        };
        let reach = in_reach(&s);
        assert_eq!(reach.iter().filter(across).count(), 0, "seed {seed}");
    }
}

// ------------------------------------------------------------ where they go

#[test]
fn each_spans_as_much_as_it_says_and_no_more() {
    let mut told = HashSet::new();
    for wide in 1..=6 {
        let (cfg, mut s) = split(7, wide);
        for (key, _, most) in BRIDGES {
            let item = id(&cfg, key);
            let at = spot(&mut s, item, &cfg);
            assert_eq!(at.is_some(), wide <= most, "{key} over {wide}");
            let Some(at) = at else {
                let (x, y) = s.world.xy(s.camp.tile as usize);
                told.extend((y - 15..y + 15).filter_map(|y| {
                    let t = s.world.idx(x + OFF, y) as u32;
                    s.can_place(item, t, 0, None, &cfg).err()
                }));
                continue;
            };
            let n = s.place(item, at, 0, &cfg).unwrap();
            let tiles = deck(&s, n, &cfg);
            assert_eq!(tiles.len() as u32, 2 * wide, "two abreast");
            let wet = |&t: &u32| s.world.terrain_at(t as usize).is_water();
            assert!(tiles.iter().all(wet));
            s.take_away(n, &cfg).unwrap();
        }
    }
    assert!(told.contains(&Refusal::TooWide), "{told:?}");
}

#[test]
fn it_goes_over_water_between_two_level_banks() {
    let (cfg, mut s) = split(7, 2);
    let log = id(&cfg, "log_bridge");
    let w = s.world.width();
    let at = spot(&mut s, log, &cfg).unwrap();
    // On dry land, along the water, or from its middle.
    assert_eq!(s.can_place(log, at - 3, 0, None, &cfg), Err(Refusal::Dry));
    assert_eq!(s.can_place(log, at, 1, None, &cfg), Err(Refusal::TooWide));
    assert!(s.can_place(log, at + 1, 0, None, &cfg).is_err());
    // A bank a step higher than the other.
    let high = s.world.level_at(at as usize - 1) + 1;
    for t in [at + 2, at + 2 + w] {
        s.world.set_level(t as usize, high);
    }
    s.world.refresh_passage();
    assert_eq!(s.can_place(log, at, 0, None, &cfg), Err(Refusal::Uneven));
}

#[test]
fn anywhere_over_the_water_finds_where_the_bridge_begins() {
    let (cfg, mut s) = split(7, 3);
    let log = id(&cfg, "log_bridge");
    let at = spot(&mut s, log, &cfg).unwrap();
    for t in at..at + 3 {
        assert_eq!(s.bridge_spot(log, t, 0, &cfg), Some((at, 0)));
        // Turned the wrong way, it turns itself.
        assert_eq!(s.bridge_spot(log, t, 1, &cfg), Some((at, 0)));
    }
    assert_eq!(s.bridge_spot(log, at - 4, 0, &cfg), None);
    assert_eq!(s.bridge_spot(id(&cfg, "bench"), at, 0, &cfg), None);
}

#[test]
fn a_notch_in_the_bank_is_nothing_to_go_over() {
    let (cfg, mut s) = split(SEEDS[0], 6);
    let log = id(&cfg, "log_bridge");
    let (x, y) = s.world.xy(s.camp.tile as usize);
    // One tile more of water beside a river too wide for it.
    let notch = s.world.idx(x + OFF - 1, y);
    let level = s.world.level_at(notch);
    s.world.run_river(notch, level);
    s.world.refresh_passage();
    assert_eq!(s.bridge_spot(log, notch as u32, 0, &cfg), None);
    // From north to south, with one lane over it and the other on the bank.
    let at = notch as u32 - 1;
    assert_eq!(s.can_place(log, at, 1, None, &cfg), Err(Refusal::Dry));
}

#[test]
fn two_bridges_keep_apart() {
    let (cfg, mut s) = split(7, 2);
    let n = finished(&mut s, "log_bridge", &cfg);
    let at = deck(&s, n, &cfg)[0];
    let (w, rope) = (s.world.width(), id(&cfg, "rope_bridge"));
    for y in 0..3 {
        let got = s.can_place(rope, at + y * w, 0, None, &cfg);
        assert_eq!(got, Err(Refusal::Taken), "{y} down");
    }
}

// ------------------------------------------------------------ paying

#[test]
fn it_is_paid_bit_by_bit_and_crossed_only_when_done() {
    let mut built = 0;
    for seed in SEEDS {
        for (key, price, most) in BRIDGES {
            let (cfg, mut s) = split(seed, most);
            let item = id(&cfg, key);
            let Some(at) = spot(&mut s, item, &cfg) else {
                continue;
            };
            built += 1;
            let had = s.overseer.sprigs();
            let n = s.place(item, at, 0, &cfg).unwrap();
            assert_eq!(s.overseer.sprigs(), had, "a site is free");
            let far = at + most;
            let shut = |s: &SimState| {
                let tiles = deck(s, n, &cfg);
                assert!(tiles.iter().all(|&t| !passable(&s.world, t)), "{key}");
                assert!(!in_reach(s).contains(&far), "{key}");
            };
            shut(&s);
            assert!(!s.pay_towards(n, 50, &cfg).unwrap().done);
            assert!(!s.pay_towards(n, price - 51, &cfg).unwrap().done);
            shut(&s);
            assert!(s.pay_towards(n, 250, &cfg).unwrap().done);
            assert_eq!(s.overseer.sprigs(), had - price);

            let tiles = deck(&s, n, &cfg);
            assert!(tiles.iter().all(|&t| passable(&s.world, t)), "{key}");
            assert!(in_reach(&s).contains(&far), "{key}: seed {seed}");
            let mut pf = Pathfinder::new(s.world.len(), 64);
            let way = pf.find(&s.world, at - 1, far, 100_000).unwrap();
            assert_eq!(way.len() as u32, most + 1, "straight over");
        }
    }
    assert!(built >= 10, "only {built}");
}

#[test]
fn one_bridge_at_a_time_beside_the_towns_own_project() {
    let (cfg, mut s) = split(7, 2);
    let (log, rope) = (id(&cfg, "log_bridge"), id(&cfg, "rope_bridge"));
    let fountain = id(&cfg, "fountain");
    let next = s.next_project(&cfg);
    assert_eq!(next, Some(fountain));
    let at = spot(&mut s, log, &cfg).unwrap();
    let n = s.place(log, at, 0, &cfg).unwrap();
    // The town's order of things is as it was.
    assert_eq!(s.next_project(&cfg), next);
    assert!(s.for_sale(fountain, &cfg) && s.under_way(&cfg).is_none());
    assert!(!s.for_sale(rope, &cfg) && !s.for_sale(log, &cfg));
    assert_eq!(s.place(rope, at, 0, &cfg), Err(Refusal::OneAtATime));
    s.pay_towards(n, 900, &cfg).unwrap();
    // As many as you like, one after another, of any kind.
    assert!(s.for_sale(rope, &cfg) && s.for_sale(log, &cfg));
    assert!(!s.overseer.owned.contains(&log));
}

// ------------------------------------------------------------ the way over

#[test]
fn nobody_climbs_over_the_rails() {
    for wide in [2, 4] {
        let (cfg, mut s) = split(7, wide);
        let n = finished(&mut s, "brick_bridge", &cfg);
        let tiles = deck(&s, n, &cfg);
        let w = s.world.width();
        let (first, last) = (tiles[0], *tiles.iter().max().unwrap());
        for &t in &tiles {
            let bits = s.world.crossing_at(t as usize);
            assert_eq!(bits & (BRIDGE_EW | BRIDGE_NS), BRIDGE_EW);
        }
        // A bank that juts out beside it does not lead onto it.
        s.world
            .set_terrain((first - w) as usize, terrarium_core::Terrain::Grass);
        s.world.refresh_passage();
        for t in first..first + wide {
            assert_eq!(step_cost(&s.world, t - w, t), None);
            assert_eq!(step_cost(&s.world, t, t - w), None);
            assert!(step_cost(&s.world, t, t + w).is_some(), "the other lane");
        }
        assert!(step_cost(&s.world, first - 1, first).is_some());
        assert!(step_cost(&s.world, last, last + 1).is_some());
    }
}

#[test]
fn a_bridge_leaves_every_ramp_where_it_was() {
    for seed in SEEDS {
        let (cfg, mut s) = split(seed, 3);
        let before = ways(&s);
        let n = finished(&mut s, "stone_bridge", &cfg);
        let tiles = deck(&s, n, &cfg);
        for (i, (was, is)) in before.iter().zip(ways(&s)).enumerate() {
            assert_eq!(was.1, is.1, "a bridge lies level with its banks");
            assert!(*was == is || tiles.contains(&(i as u32)), "seed {seed}");
        }
        assert_eq!(s.take_away(n, &cfg), Some(2500));
        assert_eq!(ways(&s), before);
    }
}

#[test]
fn the_town_walks_over_it() {
    let (cfg, mut s) = split(7, 3);
    finished(&mut s, "log_bridge", &cfg);
    let mut over = 0;
    for _ in 0..4 * cfg.time.ticks_per_day {
        s.camp.food = s.camp.food.max(200);
        s.step(&cfg);
        for v in &s.villagers {
            let i = v.tile as usize;
            let (wet, bridge) = (s.world.terrain_at(i).is_water(), s.world.bridge_at(i));
            assert!(!wet || bridge, "{} is in the river", v.name);
            over += u32::from(wet && bridge);
        }
    }
    assert!(over > 0, "nobody crossed");
}

// ------------------------------------------------------------ taking it away

#[test]
fn taking_it_away_pays_everything_back_unless_somebody_would_be_shut_out() {
    let (cfg, mut s) = split(7, 3);
    let had = s.overseer.sprigs();
    let n = finished(&mut s, "log_bridge", &cfg);
    let (first, w) = (deck(&s, n, &cfg)[0], s.world.width());
    let home = s.villagers[0].tile;
    // On the bridge, then across the river.
    for at in [first + 1, first + w + 2, first + 3] {
        stand(&mut s, 0, at);
        assert!(s.may_take_away(n, &cfg).is_err());
        assert_eq!(s.take_away(n, &cfg), None);
        assert!(passable(&s.world, first), "it still stands");
    }
    stand(&mut s, 0, home);
    assert_eq!(s.may_take_away(n, &cfg), Ok(()));
    assert_eq!(s.take_away(n, &cfg), Some(900));
    assert_eq!(s.overseer.sprigs(), had);
    assert!(!passable(&s.world, first));
    // And back again.
    assert!(matches!(
        s.undo(&cfg),
        Ok(Undone::Removed { cost: 900, .. })
    ));
    assert!(passable(&s.world, first));
    assert_eq!(s.overseer.sprigs(), had - 900);
}

#[test]
fn a_second_bridge_lets_the_first_one_go() {
    let (cfg, mut s) = split(7, 3);
    let a = finished(&mut s, "log_bridge", &cfg);
    let across = deck(&s, a, &cfg)[0] + 4;
    let b = finished(&mut s, "log_bridge", &cfg);
    stand(&mut s, 0, across);
    assert_eq!(s.take_away(a, &cfg), Some(900));
    assert_eq!(s.take_away(b, &cfg), None, "now it is the only one");
}

#[test]
fn it_can_be_moved_along_the_river() {
    let (cfg, mut s) = split(7, 3);
    let n = finished(&mut s, "log_bridge", &cfg);
    let from = deck(&s, n, &cfg);
    let (log, w) = (id(&cfg, "log_bridge"), s.world.width());
    let to = (2..30)
        .map(|k| from[0] + k * w)
        .find(|&t| s.can_place(log, t, 0, Some(n), &cfg).is_ok())
        .unwrap();
    s.move_placed(n, to, 0, &cfg).unwrap();
    assert!(!passable(&s.world, from[0]) && passable(&s.world, to));
    assert_eq!(s.undo(&cfg), Ok(Undone::Moved { item: log }));
    assert!(passable(&s.world, from[0]) && !passable(&s.world, to));
    // Not from under somebody's feet.
    stand(&mut s, 0, from[1]);
    assert_eq!(s.move_placed(n, to, 0, &cfg), Err(Refusal::Somebody));
    assert!(passable(&s.world, from[0]));
}

// ------------------------------------------------------------ what is around it

#[test]
fn the_ground_it_stands_on_stays() {
    let (cfg, mut s) = split(7, 2);
    let log = id(&cfg, "log_bridge");
    let at = spot(&mut s, log, &cfg).unwrap();
    let w = s.world.width();
    let banks = [at - 1, at - 1 + w, at + 2, at + 2 + w];
    let n = s.place(log, at, 0, &cfg).unwrap();
    for paid in [false, true] {
        for t in banks {
            assert!(s.ground_for_digging(t, &cfg).is_err(), "paid: {paid}");
            assert!(s.ground_for_leveling(t, &cfg).is_err(), "paid: {paid}");
        }
        for t in [at, at + 1 + w] {
            assert!(s.mark(t, Job::Fill, &cfg).is_err(), "paid: {paid}");
        }
        if !paid {
            s.pay_towards(n, 900, &cfg).unwrap();
        }
    }
}

#[test]
fn a_river_cannot_be_filled_in() {
    let (cfg, mut s) = split(7, 2);
    let (w, fire) = (s.world.width(), s.camp.tile);
    let near: Vec<u32> = (0..s.world.len() as u32)
        .filter(|&t| s.world.river_at(t as usize) && chebyshev(w, t, fire) < 40)
        .collect();
    assert!(near.len() > 50);
    for t in near {
        assert!(s.mark(t, Job::Fill, &cfg).is_err());
    }
}

// ------------------------------------------------------------ saving

#[test]
fn bridges_are_there_after_loading() {
    let (cfg, mut s) = split(7, 3);
    let n = finished(&mut s, "stone_bridge", &cfg);
    let rope = id(&cfg, "rope_bridge");
    let at = spot(&mut s, rope, &cfg).unwrap();
    let half = s.place(rope, at, 0, &cfg).unwrap();
    s.pay_towards(half, 700, &cfg).unwrap();

    let mut back = save::decode(&save::encode(&s, 7).unwrap(), &cfg)
        .unwrap()
        .sim;
    assert_eq!(back.hash(), s.hash());
    assert_eq!(back.overseer, s.overseer);
    assert_eq!(ways(&back), ways(&s));
    for i in 0..s.world.len() {
        assert_eq!(back.world.cut_at(i), s.world.cut_at(i));
    }
    let open = |s: &SimState, n: u32| {
        let tiles = deck(s, n, &cfg);
        tiles.iter().filter(|&&t| passable(&s.world, t)).count()
    };
    assert_eq!((open(&back, n), open(&back, half)), (6, 0));
    assert!(back.pay_towards(half, 900, &cfg).unwrap().done);
    assert!(s.pay_towards(half, 900, &cfg).unwrap().done);
    assert_eq!(open(&back, half), 6);
    for _ in 0..500 {
        s.step(&cfg);
        back.step(&cfg);
    }
    assert_eq!(back.hash(), s.hash());
}
