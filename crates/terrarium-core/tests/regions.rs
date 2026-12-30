//! P1 of the explore-and-fog plan: the world is a grid of islands, the home
//! island in the middle exactly as a one-island world of the same seed, the
//! new ones joined to it by sandbars and not yet known.

use std::collections::VecDeque;

use terrarium_core::path::passable;
use terrarium_core::player::Command;
use terrarium_core::regions::{GRID, region_seed};
use terrarium_core::save::{self, FORMAT_VERSION};
use terrarium_core::world::ResKind;
use terrarium_core::{SimConfig, SimState, Terrain, World, worldgen};

const V9_FIXTURE: &[u8] = include_bytes!("fixtures/v9_seed42.sav");

fn cfg() -> SimConfig {
    SimConfig::embedded().unwrap()
}

/// Islands with no rivers of their own: what parts them on purpose is for
/// `tests/rivers.rs`.
fn undivided() -> SimConfig {
    let mut c = cfg();
    (c.rivers.tries, c.rivers.town) = (0, 0);
    // Nothing is made level or comes up for the town either.
    (c.stairs.room, c.stairs.rocks, c.stairs.bushes) = (0, 0, 0);
    c
}

fn fast() -> SimConfig {
    SimConfig::embedded().unwrap().with_fast_clock()
}

/// Grid position of a tile's island.
fn region(w: &World, i: usize, side: u32) -> (u32, u32) {
    let (x, y) = w.xy(i);
    (x / side, y / side)
}

/// Every tile that can be walked to from `from`, known or not.
/// With stairs up every ledge at home.
fn walked_from(w: &World, from: usize) -> Vec<bool> {
    let dry = |i: usize| w.at_home(i) && !w.terrain_at(i).is_water();
    let mut seen = vec![false; w.len()];
    let mut queue = VecDeque::from([from]);
    seen[from] = true;
    while let Some(i) = queue.pop_front() {
        for j in w.neighbors4(i) {
            let climbs = dry(i) && dry(j);
            if !seen[j] && passable(w, j as u32) && (climbs || w.step_ok(i, j)) {
                seen[j] = true;
                queue.push_back(j);
            }
        }
    }
    seen
}

#[test]
fn a_new_world_is_a_grid_of_islands_with_home_in_the_middle() {
    let c = cfg();
    let s = SimState::new(42, &c).unwrap();
    let (rw, rh) = (c.worldgen.width, c.worldgen.height);
    assert_eq!((s.world.width(), s.world.height()), (rw * GRID, rh * GRID));
    assert_eq!(s.world.origin(), (rw * (GRID / 2), rh * (GRID / 2)));
    let camp = s.world.map_xy(s.camp.tile as usize);
    assert!(
        camp.0 >= 0 && camp.1 >= 0 && camp.0 < rw as i32 && camp.1 < rh as i32,
        "the camp is on the home island: {camp:?}"
    );
}

#[test]
fn the_home_island_is_kept_tile_for_tile() {
    let c = undivided();
    let home = worldgen::generate(42, &c.worldgen).unwrap();
    let s = SimState::new(42, &c).unwrap();
    let (ox, oy) = s.world.origin();
    let (mut carved, mut fords, mut trees, mut lost) = (0, 0, 0, 0);
    for i in 0..home.len() {
        let (x, y) = home.xy(i);
        let j = s.world.idx(x + ox, y + oy);
        assert_eq!(s.world.map_xy(j), (x as i32, y as i32));
        let (was, now) = (home.terrain_at(i), s.world.terrain_at(j));
        if was != now {
            assert!(was.is_water(), "{was:?} -> {now:?} at ({x}, {y})");
            if was == Terrain::River {
                // Where another island's land came to its bank.
                assert!(!now.is_water());
                fords += 1;
            } else {
                assert_eq!(now, Terrain::Sand, "a sandbar at ({x}, {y})");
                carved += 1;
            }
            continue;
        }
        assert_eq!(
            (
                home.elevation_at(i),
                home.moisture_at(i),
                home.resource_at(i),
                home.amount_at(i),
                home.wood_at(i)
            ),
            (
                s.world.elevation_at(j),
                s.world.moisture_at(j),
                s.world.resource_at(j),
                s.world.amount_at(j),
                s.world.wood_at(j)
            ),
            "home tile ({x}, {y})"
        );
        if home.tree_at(i) {
            trees += 1;
            if !s.world.tree_at(j) {
                lost += 1;
                // Only where the home island's land now runs on into
                // another island's, and a way is cut through to join them.
                let edge = x == 0 || y == 0 || x + 1 == home.width() || y + 1 == home.height();
                assert!(edge, "tree at ({x}, {y}) moved inland");
            }
        }
        assert!(
            !s.world.tree_at(j) || home.tree_at(i),
            "no tree appears at ({x}, {y})"
        );
    }
    assert!(carved > 0, "sandbars leave from the home coast");
    assert!(fords < 10, "{fords} more fords");
    assert!(
        trees > 1000 && lost * 100 <= trees,
        "{lost} of {trees} home trees moved"
    );
}

/// P3: where two islands' squares meet, coasts, shallows, and woods run on
/// across the line, so no square edge shows on the map.
#[test]
fn coasts_and_woods_run_on_from_one_island_to_the_next() {
    let c = cfg();
    let side = c.worldgen.width;
    for seed in [42, 7, 1234] {
        let w = SimState::new(seed, &c).unwrap().world;
        let kind = |x: u32, y: u32| match w.terrain(x, y) {
            Terrain::DeepWater => 0,
            Terrain::ShallowWater => 1,
            Terrain::Forest => 2,
            // Rivers end at the line, and sandbars cross it.
            _ => 3,
        };
        let (mut breaks, mut pairs) = (0, 0);
        for k in 1..GRID {
            for i in 0..side * GRID {
                pairs += 2;
                breaks += u32::from(kind(k * side - 1, i) != kind(k * side, i));
                breaks += u32::from(kind(i, k * side - 1) != kind(i, k * side));
            }
        }
        assert!(
            breaks * 100 <= pairs * 3,
            "seed {seed}: the land changes at {breaks} of {pairs} places along the lines"
        );
    }
}

#[test]
fn the_new_islands_come_from_the_seed() {
    assert_eq!(region_seed(42, GRID / 2, GRID / 2), 42);
    let mut seeds: Vec<u64> = (0..GRID * GRID)
        .map(|k| region_seed(42, k % GRID, k / GRID))
        .collect();
    seeds.sort_unstable();
    seeds.dedup();
    assert_eq!(
        seeds.len(),
        (GRID * GRID) as usize,
        "every island has its own seed"
    );

    let c = cfg();
    let (a, b) = (
        SimState::new(42, &c).unwrap(),
        SimState::new(42, &c).unwrap(),
    );
    assert_eq!(a.world.hash(), b.world.hash());
    let other = SimState::new(43, &c).unwrap();
    assert_ne!(a.world.hash(), other.world.hash());

    let side = c.worldgen.width;
    let mut land = vec![0usize; (GRID * GRID) as usize];
    for i in 0..a.world.len() {
        if !a.world.terrain_at(i).is_water() {
            let (gx, gy) = region(&a.world, i, side);
            land[(gy * GRID + gx) as usize] += 1;
        }
    }
    let area = (side * side) as usize;
    for (k, &n) in land.iter().enumerate() {
        assert!(n * 10 >= area, "island {k} has land: {n} of {area} tiles");
    }
}

#[test]
fn every_new_island_can_be_walked_to_from_camp() {
    let c = undivided();
    let s = SimState::new(42, &c).unwrap();
    let w = &s.world;
    let side = c.worldgen.width;
    assert_eq!(w.width(), side * GRID, "a grid of islands to walk to");
    let seen = walked_from(w, s.camp.tile as usize);
    let k = |i: usize| {
        let (gx, gy) = region(w, i, side);
        (gy * GRID + gx) as usize
    };
    let (mut land, mut reached) = (vec![0usize; 9], vec![0usize; 9]);
    for i in 0..w.len() {
        if passable(w, i as u32) {
            land[k(i)] += 1;
            reached[k(i)] += usize::from(seen[i]);
        }
    }
    for r in 0..9 {
        assert!(
            reached[r] * 2 >= land[r],
            "island {r}: {} of {} walkable tiles reached from camp",
            reached[r],
            land[r]
        );
    }
}

#[test]
fn the_home_island_is_known_and_the_new_land_is_not() {
    let c = cfg();
    let s = SimState::new(42, &c).unwrap();
    let side = c.worldgen.width;
    for i in 0..s.world.len() {
        let home = region(&s.world, i, side) == (GRID / 2, GRID / 2);
        assert_eq!(s.world.is_known(i), home, "tile {:?}", s.world.xy(i));
    }
}

#[test]
fn a_v9_save_moves_into_the_middle_with_everything_in_place() {
    let c = fast();
    let old = save::decode_unmoved(V9_FIXTURE, &c).unwrap().sim;
    let new = save::decode(V9_FIXTURE, &c).unwrap().sim;
    let side = c.worldgen.width;
    assert_eq!(old.world.width(), side, "the fixture is a one-island world");
    assert_eq!(new.world.width(), side * GRID);

    let at_old = |t: u32| ((t % side) as i32, (t / side) as i32);
    let at = |t: u32| new.world.map_xy(t as usize);
    let same = |a: u32, b: u32| assert_eq!(at_old(a), at(b), "tile {a} -> {b}");

    assert_eq!((new.seed, new.tick), (old.seed, old.tick));
    same(old.camp.tile, new.camp.tile);
    assert_eq!(
        (old.camp.food, old.camp.wood, old.camp.stone),
        (new.camp.food, new.camp.wood, new.camp.stone)
    );
    assert_eq!(old.buildings.len(), new.buildings.len());
    for (a, b) in old.buildings.iter().zip(&new.buildings) {
        assert_eq!((a.id, a.kind, a.progress), (b.id, b.kind, b.progress));
        same(a.tile, b.tile);
    }
    assert_eq!(old.villagers.len(), new.villagers.len());
    for (a, b) in old.villagers.iter().zip(&new.villagers) {
        assert_eq!((a.id, &a.name, a.needs), (b.id, &b.name, b.needs));
        same(a.tile, b.tile);
        assert_eq!(a.next.map(at_old), b.next.map(at));
        assert_eq!(a.task.target.map(at_old), b.task.target.map(at));
        assert_eq!(
            a.path.iter().map(|&t| at_old(t)).collect::<Vec<_>>(),
            b.path.iter().map(|&t| at(t)).collect::<Vec<_>>()
        );
        assert_eq!(
            a.failed_targets
                .iter()
                .map(|&t| at_old(t))
                .collect::<Vec<_>>(),
            b.failed_targets.iter().map(|&t| at(t)).collect::<Vec<_>>()
        );
    }
    let reqs = |s: &SimState| s.neighbors.requests().to_vec();
    assert_eq!(reqs(&old).len(), 1, "the fixture has an open request");
    for (a, b) in reqs(&old).iter().zip(&reqs(&new)) {
        same(a.tile, b.tile);
    }
    let founded = |s: &SimState| {
        s.chronicle.entries().find_map(|e| match e.event {
            terrarium_core::chronicle::Event::Founded { camp } => Some(camp),
            _ => None,
        })
    };
    same(founded(&old).unwrap(), founded(&new).unwrap());
    let pending = |s: &SimState| {
        s.player
            .pending()
            .filter_map(|c| match c {
                Command::Terraform { tile, .. } | Command::PlantForest { tile } => Some(tile),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(pending(&old).len(), pending(&new).len());
    for (a, b) in pending(&old).into_iter().zip(pending(&new)) {
        same(a, b);
    }
    assert_eq!(old.player.effects().len(), new.player.effects().len());
    for (a, b) in old.player.effects().iter().zip(new.player.effects()) {
        same(a.center, b.center);
    }
    let paths = |s: &SimState| s.queued_paths().map(|p| (p.from, p.to)).collect::<Vec<_>>();
    for ((a0, a1), (b0, b1)) in paths(&old).into_iter().zip(paths(&new)) {
        same(a0, b0);
        same(a1, b1);
    }

    let mut moved = new.clone();
    for _ in 0..500 {
        moved.step(&c);
    }
    assert!(
        moved
            .villagers
            .iter()
            .all(|v| (v.tile as usize) < moved.world.len())
    );
}

#[test]
fn a_moved_save_keeps_everything_through_a_round_trip() {
    let c = fast();
    let s = save::decode(V9_FIXTURE, &c).unwrap().sim;
    let bytes = save::encode(&s, 1_796_130_000).unwrap();
    assert_eq!(
        u32::from_le_bytes(bytes[4..8].try_into().unwrap()),
        FORMAT_VERSION
    );
    const { assert!(FORMAT_VERSION >= 10) };
    let again = save::decode(&bytes, &c).unwrap().sim;
    assert_eq!(again.hash(), s.hash());
    assert_eq!(again.world.origin(), s.world.origin());
    assert!((0..s.world.len()).all(|i| again.world.is_known(i) == s.world.is_known(i)));
}

/// Each format's own tests pin what it decodes to, as it was written; here
/// the oldest to the newest one-island save moves into the grid and lives on.
#[test]
fn every_older_save_moves_into_the_grid_and_lives_on() {
    let c = fast();
    let fixtures: [&[u8]; 9] = [
        include_bytes!("fixtures/v1_seed42.sav"),
        include_bytes!("fixtures/v2_seed42.sav"),
        include_bytes!("fixtures/v3_seed42.sav"),
        include_bytes!("fixtures/v4_seed42.sav"),
        include_bytes!("fixtures/v5_seed42.sav"),
        include_bytes!("fixtures/v6_seed42.sav"),
        include_bytes!("fixtures/v7_seed42.sav"),
        include_bytes!("fixtures/v8_seed42.sav"),
        V9_FIXTURE,
    ];
    for (bytes, version) in fixtures.iter().zip(1..) {
        let old = save::decode_unmoved(bytes, &c).unwrap().sim;
        let mut new = save::decode(bytes, &c).unwrap().sim;
        assert_eq!(new.world.width(), old.world.width() * GRID, "v{version}");
        assert_eq!(new.villagers.len(), old.villagers.len(), "v{version}");
        let (a, b) = (old.camp.tile as usize, new.camp.tile as usize);
        assert_eq!(old.world.map_xy(a), new.world.map_xy(b), "v{version}");
        for _ in 0..200 {
            new.step(&c);
        }
    }
}

#[test]
fn time_stands_still_on_land_nobody_has_seen() {
    let c = fast();
    let mut s = SimState::new(42, &c).unwrap();
    let before = s.world.clone();
    for _ in 0..4_000 {
        s.step(&c);
    }
    let same = |i: usize| {
        before.terrain_at(i) == s.world.terrain_at(i)
            && before.amount_at(i) == s.world.amount_at(i)
            && before.wood_at(i) == s.world.wood_at(i)
    };
    let changed = (0..s.world.len()).filter(|&i| !same(i));
    let (home, unseen): (Vec<_>, Vec<_>) = changed.partition(|&i| s.world.is_known(i));
    assert!(!home.is_empty(), "the home island lives on");
    assert!(unseen.is_empty(), "{} unseen tiles changed", unseen.len());
}

#[test]
fn nobody_finds_a_way_into_land_not_yet_known() {
    let c = cfg();
    let s = SimState::new(42, &c).unwrap();
    let w = &s.world;
    let home = (0..w.len() as u32)
        .filter(|&i| passable(w, i) && w.is_known(i as usize))
        .find(|&i| {
            w.neighbors4(i as usize)
                .any(|j| !w.is_known(j) && passable(w, j as u32) && w.step_ok(i as usize, j))
        })
        .expect("a sandbar leaves the home island");
    let over = w
        .neighbors4(home as usize)
        .find(|&j| !w.is_known(j) && passable(w, j as u32) && w.step_ok(home as usize, j))
        .unwrap() as u32;
    let mut pf = terrarium_core::path::Pathfinder::new(w.len(), 16);
    assert_eq!(pf.find(w, home, over, 20_000), None);
}

#[test]
fn nobody_looks_for_work_on_land_not_yet_known() {
    let c = cfg();
    let s = SimState::new(42, &c).unwrap();
    let w = &s.world;
    let far = w.width();
    let mut unseen_offers = false;
    for kind in [ResKind::Food, ResKind::Wood, ResKind::Stone] {
        let found = |t: u32| w.is_known(t as usize);
        unseen_offers |= (0..w.len()).any(|t| !w.is_known(t) && w.offers(t, kind));
        assert_eq!(
            w.nearest_offering(kind, s.camp.tile, far, |t| !found(t)),
            None,
            "{kind:?} is offered on unseen land"
        );
        assert!(
            w.nearest_offering(kind, s.camp.tile, far, found).is_some(),
            "{kind:?} is still found at home"
        );
    }
    assert!(!unseen_offers);
}

#[test]
fn no_trees_are_cleared_for_a_way_over_land_not_yet_known() {
    let c = cfg();
    let s = SimState::new(42, &c).unwrap();
    let w = &s.world;
    let seen = walked_from(w, s.camp.tile as usize);
    // It can be walked to, so only not knowing the way stops the search.
    let side = c.worldgen.width;
    let there = (0..w.len())
        .find(|&t| seen[t] && region(w, t, side) == (1, 0))
        .unwrap() as u32;
    let mut pf = terrarium_core::path::Pathfinder::new(w.len(), 16);
    assert_eq!(pf.trees_in_the_way(w, s.camp.tile, there), None);
}
