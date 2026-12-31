//! Rivers that part an island, and brooks that do not (v25).

use std::collections::HashSet;

use terrarium_core::camp::{self, BuildingKind, chebyshev};
use terrarium_core::land::Job;
use terrarium_core::passage::Object;
use terrarium_core::path::{beside, passable};
use terrarium_core::place::Refusal;
use terrarium_core::rivers::Drawn;
use terrarium_core::{SimConfig, SimState, Terrain, save};

fn fast() -> SimConfig {
    SimConfig::embedded().unwrap().with_fast_clock()
}

/// Everywhere somebody at the fire could walk to by now, or once it is known.
fn in_reach(s: &SimState, all: bool) -> HashSet<u32> {
    reach_with(s, all, false)
}

/// The same, with `stairs` up every ledge.
fn reach_with(s: &SimState, all: bool, stairs: bool) -> HashSet<u32> {
    let mut next = camp::neighbors8(&s.world, s.camp.tile);
    next.retain(|&t| beside(&s.world, t, s.camp.tile));
    let mut seen: HashSet<u32> = next.iter().copied().collect();
    while let Some(t) = next.pop() {
        for n in s.world.neighbors4(t as usize) {
            let open = (all || s.world.is_known(n)) && passable(&s.world, n as u32);
            let dry = |i: usize| !s.world.terrain_at(i).is_water();
            let climbs = stairs && dry(t as usize) && dry(n);
            if open && (climbs || s.world.step_ok(t as usize, n)) && seen.insert(n as u32) {
                next.push(n as u32);
            }
        }
    }
    seen
}

/// The land of the town's own island.
fn home(s: &SimState) -> Vec<u32> {
    let (x0, y0) = s.world.origin();
    let on = |&t: &u32| {
        let (x, y) = s.world.xy(t as usize);
        (x0..2 * x0).contains(&x) && (y0..2 * y0).contains(&y)
    };
    let land = |t: &u32| on(t) && !s.world.terrain_at(*t as usize).is_water();
    (0..s.world.len() as u32).filter(land).collect()
}

/// What `s` would be, had the version before saved it.
fn before(s: &SimState) -> Vec<u8> {
    let mut bytes = save::encode(s, 1_796_130_000).unwrap();
    bytes[4..8].copy_from_slice(&24u32.to_le_bytes());
    bytes
}

/// A river from the top of the island to its foot, `off` tiles east of the
/// fire, drawn for this town.
fn drawn(s: &SimState, off: i32) -> Drawn {
    let ((x0, y0), (x, _)) = (s.world.origin(), s.world.xy(s.camp.tile as usize));
    let (x, foot) = (x as i32 - x0 as i32 + off, y0 as i32 - 1);
    let half = foot / 2;
    let lines = vec![vec![(x, half), (x, 0)], vec![(x, half), (x, foot)]];
    Drawn {
        seed: s.seed,
        lines,
    }
}

/// A new town on an island without rivers.
fn undivided(seed: u64) -> (SimConfig, SimState) {
    let mut cfg = fast();
    cfg.rivers.tries = 0;
    let mut s = SimState::new(seed, &cfg).unwrap();
    s.step(&cfg);
    (cfg, s)
}

#[test]
fn a_new_island_is_parted_by_its_rivers() {
    let cfg = fast();
    let clear = cfg.rivers.clear;
    let log = cfg.catalog.things.iter().find(|t| t.key == "log_bridge");
    let log = log.unwrap().id;
    for seed in 1..=8 {
        let mut s = SimState::new(seed, &cfg).unwrap();
        let w = s.world.width();
        let river = |t: &u32| s.world.river_at(*t as usize);
        let rivers: Vec<u32> = (0..s.world.len() as u32).filter(river).collect();
        assert!(rivers.len() > 300, "seed {seed}: {}", rivers.len());
        let near = |t: &&u32| chebyshev(w, **t, s.camp.tile) < clear;
        assert_eq!(rivers.iter().filter(near).count(), 0, "seed {seed}");
        // Enough to live off on this side.
        let reach = in_reach(&s, false);
        assert!(reach.len() > 1_500, "seed {seed}: {}", reach.len());
        for v in &s.villagers {
            let from = camp::neighbors8(&s.world, v.tile);
            assert!(from.iter().any(|t| reach.contains(t)), "seed {seed}");
        }
        // And somewhere even the cheapest bridge goes over.
        let mut over = |t: &u32| s.bridge_spot(log, *t, 0, &cfg).is_some();
        assert!(rivers.iter().any(&mut over), "seed {seed}");
    }
}

#[test]
fn the_same_seed_has_the_same_rivers_and_they_are_saved() {
    let cfg = fast();
    let (a, b) = (
        SimState::new(9, &cfg).unwrap(),
        SimState::new(9, &cfg).unwrap(),
    );
    assert_eq!(a.world.hash(), b.world.hash());
    let again = save::decode(&save::encode(&a, 5).unwrap(), &cfg).unwrap();
    assert_eq!(again.sim.hash(), a.hash());
    for i in 0..a.world.len() {
        assert_eq!(again.sim.world.river_at(i), a.world.river_at(i));
        assert_eq!(again.sim.world.surface_at(i), a.world.surface_at(i));
    }
}

#[test]
fn a_brook_parts_nothing() {
    let (_, s) = undivided(42);
    let (land, reach) = (home(&s), reach_with(&s, true, true));
    let brooks = (0..s.world.len()).filter(|&i| s.world.terrain_at(i) == Terrain::River);
    assert!(brooks.count() > 500);
    let cut = land.iter().filter(|&&t| passable(&s.world, t));
    let cut = cut.filter(|t| !reach.contains(t)).count();
    assert!(cut * 20 < land.len(), "{cut} of {}", land.len());
}

#[test]
fn what_there_is_to_find_is_on_this_side() {
    let cfg = fast();
    let mut s = SimState::new(2, &cfg).unwrap();
    let mut seen = 0;
    for _ in 0..12 {
        s.quiet_day(&cfg);
        for _ in 0..200 {
            s.step(&cfg);
        }
        let reach = in_reach(&s, false);
        for f in s.finds.items() {
            assert!(reach.contains(&f.tile), "{f:?}");
            seen += 1;
        }
        let buried = s.finds.treasure();
        assert!(buried.is_none_or(|t| reach.contains(&t.tile)));
    }
    assert!(seen > 4, "{seen}");
}

#[test]
fn rivers_drawn_for_an_older_town_run_once_and_strand_nobody() {
    let (mut cfg, mut s) = undivided(42);
    // Somebody is out beyond.
    let far = in_reach(&s, false);
    let (x, _) = s.world.xy(s.camp.tile as usize);
    let beyond = far.iter().filter(|&&t| s.world.xy(t as usize).0 > x + 30);
    let beyond = *beyond.min().unwrap();
    (s.villagers[0].tile, s.villagers[0].next) = (beyond, None);
    cfg.rivers.drawn = vec![drawn(&s, 22)];
    let old = before(&s);
    let now = save::decode(&old, &cfg).unwrap().sim;
    let rivers = |s: &SimState| (0..s.world.len()).filter(|&i| s.world.river_at(i)).count();
    assert_eq!(rivers(&s), 0);
    assert!(rivers(&now) > 300, "{}", rivers(&now));
    let reach = in_reach(&now, false);
    assert!(!reach.contains(&beyond));
    for v in &now.villagers {
        let from = camp::neighbors8(&now.world, v.tile);
        assert!(from.iter().any(|t| reach.contains(t)), "{}", v.id);
    }
    assert_eq!(now.villagers.len(), s.villagers.len());
    assert_eq!(now.buildings.len(), s.buildings.len());
    // Saved by this version, they are not laid again.
    let bytes = save::encode(&now, 5).unwrap();
    cfg.rivers.drawn[0].lines.pop();
    let again = save::decode(&bytes, &cfg).unwrap().sim;
    assert_eq!(again.hash(), now.hash());
    // And life goes on.
    let mut now = now;
    for _ in 0..cfg.time.ticks_per_day / 4 {
        now.step(&cfg);
    }
}

#[test]
fn rivers_drawn_through_a_house_do_not_run() {
    let (mut cfg, mut s) = undivided(42);
    s.overseer.grant(5_000, &cfg.economy);
    let near = |&t: &u32| (8..14).contains(&chebyshev(s.world.width(), t, s.camp.tile));
    let spots: Vec<u32> = (0..s.world.len() as u32).filter(near).collect();
    let mut spots = spots.into_iter();
    let well = spots.find(|&t| s.build(BuildingKind::Well, t, &cfg).is_ok());
    let off = s.world.xy(well.unwrap() as usize).0 as i32;
    let off = off - s.world.xy(s.camp.tile as usize).0 as i32;
    cfg.rivers.drawn = vec![drawn(&s, off)];
    let now = save::decode(&before(&s), &cfg).unwrap().sim;
    assert!((0..now.world.len()).all(|i| !now.world.river_at(i)));
}

#[test]
fn a_v24_save_opens_with_fords_and_without_free_bridges() {
    let cfg = fast();
    let bytes = include_bytes!("fixtures/v24_seed42.sav");
    let loaded = save::decode_unmoved(bytes, &cfg).expect("v24 fixture must load");
    let s = &loaded.sim;
    // Printed by examples/write_fixture.rs when the fixture was made.
    assert_eq!((s.tick, loaded.saved_at_unix), (14_880, 1_796_168_736));
    assert_eq!((s.villagers.len(), s.buildings.len()), (9, 6));
    assert_eq!((s.camp.tile, s.camp.food), (82_739, 400));
    assert_eq!(s.overseer.sprigs(), 5_536);
    assert_eq!(s.digs.dug().count(), 7);
    assert_eq!(s.land.marks().len(), 1);
    assert_eq!(s.settlement.name, "Fernley");
    assert!((0..s.world.len()).all(|i| !s.world.bridge_at(i)));
    let mut s = loaded.sim;
    for _ in 0..cfg.time.ticks_per_day {
        s.step(&cfg);
    }
    let again = save::decode(&save::encode(&s, 5).unwrap(), &cfg).unwrap();
    assert_eq!(again.sim.hash(), s.hash());
}

#[test]
fn broken_settings_are_refused() {
    let ok = fast();
    assert!(ok.validate().is_ok());
    let mut cfg = ok.clone();
    cfg.rivers.far = cfg.rivers.near - 1;
    assert!(cfg.validate().is_err());
    let mut cfg = ok.clone();
    cfg.rivers.share = (60, 40);
    assert!(cfg.validate().is_err());
    let mut cfg = ok;
    cfg.rivers.drawn[0].lines[0] = vec![(5, 5)];
    assert!(cfg.validate().is_err());
}

#[test]
fn nothing_is_asked_for_where_nobody_can_get() {
    let cfg = fast();
    let mut s = SimState::new(42, &cfg).unwrap();
    s.step(&cfg);
    let near = in_reach(&s, true);
    let lands = s.lands(&cfg);
    assert!(near.iter().all(|&t| lands[t as usize]));
    // Nor along the sea to a shore across the river.
    let mut on = vec![false; s.world.len()];
    let mut next = vec![s.camp.tile as usize];
    while let Some(i) = next.pop() {
        if !std::mem::replace(&mut on[i], true) {
            let open = |&n: &usize| s.world.step_ok(i, n);
            next.extend(s.world.neighbors4(i).filter(open));
        }
    }
    // Up a ledge counts, as far as the land goes: from its rim they get to
    // the rest of it in time.
    let dry = |&i: &usize| !s.world.terrain_at(i).is_water();
    let w = s.world.width();
    let markable = |i: &usize| {
        let near = camp::chebyshev(w, *i as u32, s.camp.tile) <= cfg.land.farthest;
        near && dry(i) && s.world.is_known(*i)
    };
    let mut joined = vec![false; s.world.len()];
    let mut next: Vec<usize> = (0..on.len()).filter(|&i| on[i]).collect();
    while let Some(i) = next.pop() {
        if !std::mem::replace(&mut joined[i], true) && markable(&i) {
            next.extend(s.world.neighbors4(i).filter(markable));
        }
    }
    let up = (0..on.len()).filter(|&i| joined[i] && !on[i]).count();
    assert!(up > 100, "{up} up a ledge");
    for i in (0..s.world.len()).filter(dry) {
        let beside = s.world.neighbors4(i).any(|n| on[n]);
        assert_eq!(lands[i], joined[i] || beside, "{:?}", s.world.xy(i));
    }
    let (mut here, mut beyond) = (0, 0);
    for t in 0..s.world.len() as u32 {
        if s.world.object_at(t as usize) != Some(Object::Tree) {
            continue;
        }
        match s.can_mark(t, Job::Fell, &cfg) {
            Ok(()) => here += 1,
            Err(Refusal::Beyond) => {
                assert!(!near.contains(&t));
                beyond += 1;
            }
            Err(_) => {}
        }
    }
    assert!(here > 100 && beyond > 20, "{here} and {beyond}");
}

#[test]
fn no_brook_in_town_sends_anybody_a_long_way_around() {
    let cfg = fast();
    for seed in [42, 1, 2, 3] {
        let s = SimState::new(seed, &cfg).unwrap();
        let (w, fire) = (s.world.width() as usize, s.camp.tile);
        let mut far = vec![u32::MAX; s.world.len()];
        far[fire as usize] = 0;
        let mut next = std::collections::VecDeque::from([fire as usize]);
        while let Some(i) = next.pop_front() {
            for n in s.world.neighbors4(i) {
                if far[n] == u32::MAX && passable(&s.world, n as u32) && s.world.step_ok(i, n) {
                    far[n] = far[i] + 1;
                    next.push_back(n);
                }
            }
        }
        let near = |t: usize| camp::chebyshev(w as u32, t as u32, fire) <= cfg.rivers.town;
        for i in (0..s.world.len()).filter(|&i| near(i) && far[i] < u32::MAX) {
            for (wet, to) in [(i + 1, i + 2), (i + w, i + 2 * w)] {
                let brook = s.world.terrain_at(wet) == Terrain::River && !s.world.river_at(wet);
                let level = s.world.level_at(i) == s.world.level_at(to);
                if brook && level && near(to) && passable(&s.world, to as u32) {
                    let more = far[to].abs_diff(far[i]);
                    assert!(more <= 40, "seed {seed}: {more} around at {i}");
                }
            }
        }
    }
}
