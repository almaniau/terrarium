//! Ponds and channels (L2): what can be dug, when the water comes in, where
//! the earth goes, filling water in, and that nobody is ever shut in by it.

use std::collections::{BTreeSet, HashSet};

use terrarium_core::ai::Action;
use terrarium_core::camp::{self, chebyshev};
use terrarium_core::land::{Job, LandConfig};
use terrarium_core::passage::Object;
use terrarium_core::path::{beside, passable};
use terrarium_core::place::Refusal;
use terrarium_core::player::{Command, Rejection};
use terrarium_core::rng::SplitMix64;
use terrarium_core::time::{Hemisphere, WorldClock, days_from_civil};
use terrarium_core::water::Digs;
use terrarium_core::{Resource, SimConfig, SimState, Terrain, save};

const V22_FIXTURE: &[u8] = include_bytes!("fixtures/v22_seed42.sav");

/// The town needs nothing, nobody gathers, and no cart comes.
fn quiet() -> SimConfig {
    let mut cfg = SimConfig::embedded().unwrap().with_fast_clock();
    for d in &mut cfg.troubles.needs {
        d.daily_pct = 0;
    }
    for k in &mut cfg.gatherings.kinds {
        k.daily_pct = 0;
    }
    cfg
}

/// A town begun in May, lived in for `days`, with plenty in store.
fn town(seed: u64, days: u32, cfg: &SimConfig) -> SimState {
    let mut s = SimState::new(seed, cfg).unwrap();
    let unix = days_from_civil(2026, 5, 2) * 86_400 + 8 * 3600;
    s.clock = WorldClock::starting_at(unix, 0, Hemisphere::North);
    steps(&mut s, cfg, days * a_day(cfg));
    s.camp.food = 400;
    s
}

fn steps(s: &mut SimState, cfg: &SimConfig, n: u32) {
    for _ in 0..n {
        s.step(cfg);
    }
}

fn a_day(cfg: &SimConfig) -> u32 {
    cfg.time.ticks_per_day
}

/// Everything within `far` tiles of the fire, nearest first.
fn around(s: &SimState, far: u32) -> Vec<u32> {
    let (w, fire) = (s.world.width(), s.camp.tile);
    let mut all: Vec<u32> = (0..s.world.len() as u32)
        .filter(|&t| chebyshev(w, t, fire) <= far)
        .collect();
    all.sort_by_key(|&t| (chebyshev(w, t, fire), t));
    all
}

/// Every tile somebody at the fire could walk to.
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

fn block(wide: i32, tall: i32) -> Vec<(i32, i32)> {
    (0..tall)
        .flat_map(|y| (0..wide).map(move |x| (x, y)))
        .collect()
}

/// Mark `shape` for digging, as near the fire as it all goes, on ground that
/// can be walked to.
fn ask(s: &mut SimState, shape: &[(i32, i32)], cfg: &SimConfig) -> Vec<u32> {
    let w = s.world.width() as i32;
    let reach = in_reach(s);
    for t in around(s, 40) {
        let all: Vec<u32> = shape
            .iter()
            .map(|(x, y)| (t as i32 + x + y * w) as u32)
            .collect();
        let open =
            |&t: &u32| reach.contains(&t) && s.world.terrain_at(t as usize) == Terrain::Grass;
        if !all.iter().all(open) {
            continue;
        }
        let done = all
            .iter()
            .take_while(|&&t| s.mark(t, Job::Dig, cfg).is_ok())
            .count();
        if done == all.len() {
            return all;
        }
        for &t in &all[..done] {
            s.unmark(t);
        }
    }
    panic!("nowhere for {} tiles", shape.len());
}

fn wet(s: &SimState, t: u32) -> bool {
    s.world.terrain_at(t as usize).is_water()
}

fn pit(s: &SimState, t: u32) -> bool {
    s.world.dug_at(t as usize) && !wet(s, t)
}

/// Until nothing is marked and no pit is dry, for at most `days`.
fn until_done(s: &mut SimState, cfg: &SimConfig, days: u32) -> bool {
    let done = |s: &SimState| s.land.marks().is_empty() && s.digs.dug().all(|(_, wet)| wet);
    for _ in 0..days * a_day(cfg) {
        if done(s) {
            return true;
        }
        s.camp.food = s.camp.food.max(200);
        s.step(cfg);
    }
    done(s)
}

fn reloaded(s: &SimState, cfg: &SimConfig) -> SimState {
    save::decode(&save::encode(s, 1_800_000_000).unwrap(), cfg)
        .unwrap()
        .sim
}

/// Everybody and every building can be got to, and nobody is in the water.
fn nobody_shut_in(s: &SimState, when: &str) {
    let reach = in_reach(s);
    for b in &s.buildings {
        let sides = camp::around(&s.world, b.kind, b.tile);
        assert!(
            sides.iter().any(|t| reach.contains(t)),
            "{when}: nobody gets to {:?}",
            b.kind
        );
    }
    for v in &s.villagers {
        let i = v.tile as usize;
        assert!(
            !wet(s, v.tile) || s.world.bridge_at(i),
            "{when}: {} swims",
            v.name
        );
        if passable(&s.world, v.tile) {
            assert!(reach.contains(&v.tile), "{when}: {} is shut in", v.name);
        }
    }
}

// ------------------------------------------------------------ what can be dug

#[test]
fn only_open_level_ground_away_from_buildings_is_dug() {
    let cfg = quiet();
    let (mut yes, mut no) = (0, BTreeSet::new());
    for seed in [3, 42] {
        let mut s = town(seed, 3, &cfg);
        for t in around(&s, 30) {
            let i = t as usize;
            let land = s.world.terrain_at(i);
            let said = s.can_mark(t, Job::Dig, &cfg);
            if let Err(why) = said {
                no.insert(format!("{why:?}"));
                continue;
            }
            yes += 1;
            assert!(!land.is_water() && land != Terrain::Farmland);
            assert!(s.world.is_known(i) && s.world.object_at(i).is_none());
            assert_eq!(s.world.crossing_at(i), 0);
            for n in camp::neighbors8(&s.world, t) {
                let n = n as usize;
                assert_eq!(s.world.level_at(n), s.world.level_at(i), "water lies level");
                assert_ne!(s.world.object_at(n), Some(Object::Structure));
            }
        }
        assert_eq!(s.digs, Digs::default(), "asking changes nothing");
        assert!(s.land.marks().is_empty());
    }
    assert!(yes > 200, "{yes}");
    for why in ["Unseen", "Water", "Field", "Wild", "Taken", "Ground"] {
        assert!(no.contains(why), "{why} is not among {no:?}");
    }
}

#[test]
fn it_costs_nothing_and_is_not_asked_for_twice() {
    let cfg = quiet();
    let mut s = town(42, 2, &cfg);
    let (had, land) = (s.overseer.sprigs(), s.world.hash());
    let t = ask(&mut s, &[(0, 0)], &cfg)[0];
    assert_eq!(s.mark(t, Job::Dig, &cfg), Err(Refusal::Taken));
    assert_eq!((s.overseer.sprigs(), s.world.hash()), (had, land));
    assert!(s.unmark(t));
    assert!(s.land.marks().is_empty());
}

#[test]
fn raising_and_lowering_land_at_a_click_is_gone() {
    let cfg = quiet();
    let mut s = town(42, 1, &cfg);
    s.overseer.grant(1_000, &cfg.economy);
    let (had, land) = (s.overseer.sprigs(), s.world.hash());
    let t = around(&s, 12)[300];
    for raise in [true, false] {
        s.command(Command::Terraform { tile: t, raise });
        s.step(&cfg);
        assert_eq!(s.take_outcomes()[0].result, Err(Rejection::Retired));
    }
    assert_eq!((s.overseer.sprigs(), s.world.hash()), (had, land));
}

// ------------------------------------------------------------ digging

#[test]
fn a_pit_stays_dry_until_all_of_it_is_dug() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let all = ask(&mut s, &block(4, 3), &cfg);
    let mut seen = BTreeSet::new();
    for _ in 0..4 * a_day(&cfg) {
        s.camp.food = 400;
        s.step(&cfg);
        let water = all.iter().filter(|&&t| wet(&s, t)).count();
        assert!(water == 0 || water == all.len(), "{water} of them wet");
        seen.insert(all.iter().filter(|&&t| pit(&s, t)).count());
        for &t in all.iter().filter(|&&t| pit(&s, t)) {
            assert!(passable(&s.world, t), "a pit can be walked through");
        }
        if water > 0 {
            break;
        }
    }
    assert!(
        all.iter().all(|&t| wet(&s, t)),
        "left: {:?}",
        s.land.marks()
    );
    assert!(seen.len() > 6, "it went tile by tile: {seen:?}");
    let fire = s.world.level_at(all[0] as usize - 1);
    for &t in &all {
        assert_eq!(s.world.terrain_at(t as usize), Terrain::ShallowWater);
        assert_eq!(s.world.level_at(t as usize), fire, "level with the land");
    }
    assert_eq!(s.digs.dug().count(), all.len());
    assert!(s.world.availability_consistent());
    nobody_shut_in(&s, "after");
}

#[test]
fn a_tile_takes_about_twenty_minutes() {
    let cfg = quiet();
    let c = &cfg.land;
    let minutes = u32::from(c.dig_units) * c.dig_ticks * 60 / 500;
    assert!((18..=22).contains(&minutes), "{minutes}");
}

#[test]
fn water_comes_into_what_is_dug_when_the_rest_is_called_off() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let all = ask(&mut s, &block(4, 3), &cfg);
    while all.iter().filter(|&&t| pit(&s, t)).count() < 4 {
        s.step(&cfg);
    }
    let dug: Vec<u32> = all.iter().copied().filter(|&t| pit(&s, t)).collect();
    for &t in &all {
        s.unmark(t);
    }
    assert!(until_done(&mut s, &cfg, 1));
    for &t in &all {
        assert_eq!(wet(&s, t), dug.contains(&t));
    }
}

#[test]
fn the_water_waits_for_whoever_stands_in_the_pit() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let all = ask(&mut s, &block(3, 3), &cfg);
    // Everything but the last of it.
    while s.land.marks().len() > 1 {
        s.camp.food = 400;
        s.step(&cfg);
    }
    let stands = all.iter().copied().find(|&t| pit(&s, t)).unwrap();
    let v = (s.villagers.iter())
        .position(|v| !matches!(v.task.action, Action::DigOut))
        .unwrap();
    let hold = |s: &mut SimState| {
        let v = &mut s.villagers[v];
        (v.tile, v.next, v.progress) = (stands, None, 0);
        v.path.clear();
    };
    let last = s.land.marks()[0].tile;
    for _ in 0..2 * a_day(&cfg) {
        hold(&mut s);
        s.camp.food = 400;
        s.step(&cfg);
        assert!(all.iter().all(|&t| !wet(&s, t)), "somebody stands there");
        if pit(&s, last) {
            break;
        }
    }
    assert!(pit(&s, last));
    for _ in 0..200 {
        hold(&mut s);
        s.step(&cfg);
        assert!(all.iter().all(|&t| !wet(&s, t)));
    }
    assert!(until_done(&mut s, &cfg, 1));
    assert!(all.iter().all(|&t| wet(&s, t)));
}

#[test]
fn nothing_grows_is_sown_or_built_in_a_pit() {
    let mut cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let all = ask(&mut s, &block(4, 4), &cfg);
    cfg.ecology.forest_spread_ppm = 1_000_000;
    cfg.ecology.regrow_min_moisture = 0;
    while all.iter().filter(|&&t| pit(&s, t)).count() < 15 {
        s.camp.food = 400;
        s.step(&cfg);
    }
    // Nobody finishes the last of it.
    let last = s.land.marks()[0];
    cfg.land.dig_ticks = 1_000_000;
    s.unmark(last.tile);
    s.mark(last.tile, Job::Dig, &cfg).unwrap();
    for day in 0..12 {
        s.camp.food = 400;
        steps(&mut s, &cfg, a_day(&cfg) / 4);
        assert!(s.land.mark_at(last.tile).is_some(), "day {day}");
        for &t in all.iter().filter(|&&t| t != last.tile) {
            let i = t as usize;
            assert!(pit(&s, t) && s.world.object_at(i).is_none());
            assert_eq!(s.world.resource_at(i), Resource::None);
            assert_ne!(s.world.terrain_at(i), Terrain::Farmland);
        }
        for f in s.finds.items() {
            assert!(!s.world.dug_at(f.tile as usize), "nothing lies in a pit");
        }
    }
}

#[test]
fn a_new_town_builds_around_a_pond_that_is_wanted() {
    let cfg = quiet();
    for seed in [42, 7, 11] {
        // Its first homes are still to come, and would go right there.
        let mut s = town(seed, 0, &cfg);
        s.step(&cfg);
        let all = ask(&mut s, &block(3, 2), &cfg);
        assert!(until_done(&mut s, &cfg, 6), "seed {seed}");
        assert!(all.iter().all(|&t| wet(&s, t)), "seed {seed}");
        assert!(!s.buildings.is_empty(), "seed {seed}");
    }
}

// ------------------------------------------------------------ ponds and channels

#[test]
fn wide_water_is_a_pond_and_a_long_thin_one_a_channel() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let mut shape = block(3, 3);
    shape.extend((3..11).map(|x| (x, 1)));
    let all = ask(&mut s, &shape, &cfg);
    assert!(until_done(&mut s, &cfg, 5), "left: {:?}", s.land.marks());
    for (k, &t) in all.iter().enumerate() {
        let want = if k < 9 {
            Terrain::ShallowWater
        } else {
            Terrain::River
        };
        assert_eq!(s.world.terrain_at(t as usize), want, "tile {k}");
    }
    // A short thin one is only a puddle, and nobody builds a bridge there.
    let mut s = town(42, 3, &cfg);
    let all = ask(&mut s, &block(4, 1), &cfg);
    assert!(until_done(&mut s, &cfg, 3));
    for &t in &all {
        assert_eq!(s.world.terrain_at(t as usize), Terrain::ShallowWater);
    }
}

#[test]
fn a_bridge_comes_only_where_the_way_around_is_long() {
    let cfg = quiet();
    for (long, bridged) in [(8, false), (24, true)] {
        let (mut yes, mut tried) = (0, 0);
        for seed in 1..=8 {
            let mut s = town(seed, 2, &cfg);
            let shape: Vec<(i32, i32)> = (0..long).map(|x| (x, 0)).collect();
            let Ok(all) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                ask(&mut s, &shape, &cfg)
            })) else {
                continue;
            };
            assert!(until_done(&mut s, &cfg, 8), "seed {seed}");
            tried += 1;
            yes += u32::from(all.iter().any(|&t| s.world.bridge_at(t as usize)));
            nobody_shut_in(&s, "with a channel");
        }
        assert!(tried > 1, "{long} long: {tried} tried");
        if bridged {
            assert_eq!(yes, tried, "{long} long");
        } else {
            assert_eq!(yes, 0, "{long} long");
        }
    }
}

// ------------------------------------------------------------ earth and filling

#[test]
fn the_earth_lies_in_heaps_close_by() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    assert_eq!(s.digs.earth(), 0);
    let all = ask(&mut s, &block(5, 4), &cfg);
    assert!(until_done(&mut s, &cfg, 5));
    assert_eq!(s.digs.earth(), 20, "a tile of earth for each");
    let w = s.world.width();
    assert!(
        (1..=4).contains(&s.digs.heaps().len()),
        "{:?}",
        s.digs.heaps()
    );
    for h in s.digs.heaps() {
        assert!(passable(&s.world, h.tile), "nobody is kept from anywhere");
        assert!(h.earth > 0 && h.earth <= cfg.land.heap_most);
        assert!(!s.world.dug_at(h.tile as usize));
        let far = all.iter().map(|&t| chebyshev(w, t, h.tile)).min().unwrap();
        assert!(far <= cfg.land.heap_far, "{far} away");
    }
}

#[test]
fn filling_uses_the_earth_up_and_needs_some() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let all = ask(&mut s, &block(4, 3), &cfg);
    assert_eq!(s.mark(all[0], Job::Fill, &cfg), Err(Refusal::Taken));
    assert!(until_done(&mut s, &cfg, 4));
    let shore = (around(&s, 40).into_iter())
        .find(|&t| !wet(&s, t) && s.world.is_known(t as usize) && !s.world.dug_at(t as usize));
    assert_eq!(
        s.mark(shore.unwrap(), Job::Fill, &cfg),
        Err(Refusal::Nothing)
    );
    for &t in &all {
        assert_eq!(s.mark(t, Job::Fill, &cfg), Ok(()));
    }
    // Nothing is left over for any other water.
    let other = (around(&s, 48).into_iter()).find(|&t| {
        wet(&s, t)
            && s.world.terrain_at(t as usize) != Terrain::DeepWater
            && s.world.is_known(t as usize)
            && !s.world.dug_at(t as usize)
    });
    if let Some(t) = other {
        assert!(s.can_mark(t, Job::Fill, &cfg).is_err());
    }
    // From the shore inwards.
    assert!(until_done(&mut s, &cfg, 5), "left: {:?}", s.land.marks());
    assert_eq!(s.digs, Digs::default(), "as if it had never been");
    for &t in &all {
        let i = t as usize;
        assert_eq!(s.world.terrain_at(i), Terrain::Grass);
        assert!(!s.world.dug_at(i) && passable(&s.world, t));
        assert!(s.land.is_cleared(t), "the woods stay off it");
    }
    assert!(s.world.availability_consistent());
    nobody_shut_in(&s, "filled");
}

#[test]
fn a_dry_pit_is_filled_up_again() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let all = ask(&mut s, &block(3, 3), &cfg);
    while all.iter().filter(|&&t| pit(&s, t)).count() < 3 {
        s.step(&cfg);
    }
    let dug: Vec<u32> = all.iter().copied().filter(|&t| pit(&s, t)).collect();
    for &t in &all {
        s.unmark(t);
    }
    for &t in &dug {
        assert_eq!(s.mark(t, Job::Fill, &cfg), Ok(()));
    }
    for _ in 0..2 * a_day(&cfg) {
        s.camp.food = 400;
        s.step(&cfg);
        assert!(all.iter().all(|&t| !wet(&s, t)), "it stays dry");
    }
    assert_eq!(s.digs, Digs::default());
}

#[test]
fn shallow_water_the_world_came_with_is_filled_and_the_deep_sea_never() {
    let cfg = quiet();
    let (mut deep, mut filled) = (0, 0);
    for seed in 1..=12 {
        let mut s = town(seed, 3, &cfg);
        let far = around(&s, 48);
        for &t in &far {
            if s.world.is_known(t as usize) && s.world.terrain_at(t as usize) == Terrain::DeepWater
            {
                assert_eq!(s.can_mark(t, Job::Fill, &cfg), Err(Refusal::TooDeep));
                deep += 1;
            }
        }
        assert!(
            far.iter().all(|&t| s.can_mark(t, Job::Fill, &cfg).is_err()),
            "no earth yet"
        );
        ask(&mut s, &block(3, 3), &cfg);
        assert!(until_done(&mut s, &cfg, 4));
        let reach = in_reach(&s);
        let mut some = Vec::new();
        for t in far {
            let shore = camp::neighbors8(&s.world, t)
                .iter()
                .any(|&n| reach.contains(&n) && beside(&s.world, n, t));
            let own = !s.world.dug_at(t as usize);
            if some.len() < 4 && own && shore && s.mark(t, Job::Fill, &cfg).is_ok() {
                some.push(t);
            }
        }
        assert!(
            until_done(&mut s, &cfg, 4),
            "seed {seed}: {:?}",
            s.land.marks()
        );
        for t in some {
            assert_eq!(s.world.terrain_at(t as usize), Terrain::Grass);
            let l = s.world.level_at(t as usize);
            let near = camp::neighbors8(&s.world, t);
            assert!(
                near.iter().all(|&n| s.world.level_at(n as usize) == l),
                "no lump"
            );
            filled += 1;
        }
        nobody_shut_in(&s, "filled");
    }
    assert!(deep > 0 && filled > 8, "{deep} deep, {filled} filled");
}

#[test]
fn a_heap_moves_aside_for_whatever_is_put_there() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    s.overseer.grant(5_000, &cfg.economy);
    ask(&mut s, &block(3, 2), &cfg);
    assert!(until_done(&mut s, &cfg, 3));
    let bench = cfg.catalog.things.iter().find(|t| t.key == "bench");
    let bench = bench.unwrap().id;
    let at = s.digs.heaps()[0].tile;
    s.place(bench, at, 0, &cfg)
        .expect("a heap is in nobody's way");
    steps(&mut s, &cfg, 2 * cfg.time.pace);
    assert_eq!(s.digs.earth(), 6, "none is lost");
    assert!(
        s.digs
            .heaps()
            .iter()
            .all(|h| !s.world.decor_at(h.tile as usize))
    );
}

/// A town with a pond, the first heap beside it, and what lies in all of them.
fn with_heaps(cfg: &SimConfig) -> (SimState, u32, u32) {
    let mut s = town(42, 3, cfg);
    ask(&mut s, &block(5, 4), cfg);
    assert!(until_done(&mut s, cfg, 5));
    let (heap, earth) = (s.digs.heaps()[0].tile, s.digs.earth());
    (s, heap, earth)
}

fn earth_at(s: &SimState, tile: u32) -> u32 {
    s.digs.earth_at(tile)
}

#[test]
fn a_heap_is_carted_off_bit_by_bit_when_asked() {
    let cfg = quiet();
    let (mut s, heap, all) = with_heaps(&cfg);
    let (mut had, stone) = (earth_at(&s, heap), s.camp.stone);
    let rest = all - had;
    assert!(had > 1);
    assert_eq!(s.mark(heap, Job::Clear, &cfg), Ok(()));
    let mut at_it = false;
    for _ in 0..2 * a_day(&cfg) {
        s.camp.food = 400;
        s.step(&cfg);
        at_it |= s.villagers.iter().any(|v| v.task.action == Action::CartOff);
        let now = earth_at(&s, heap);
        assert!(now == had || now + 1 == had, "{had} to {now} at once");
        had = now;
        if s.land.marks().is_empty() {
            break;
        }
    }
    assert!(at_it && s.land.marks().is_empty());
    assert_eq!((had, s.digs.earth()), (0, rest), "the others stay");
    assert!(s.camp.stone <= stone + 8, "earth is no stone");
    let bare = around(&s, 20).into_iter().find(|&t| {
        let i = t as usize;
        s.world.is_known(i) && s.world.object_at(i).is_none() && earth_at(&s, t) == 0
    });
    assert_eq!(
        s.mark(bare.unwrap(), Job::Clear, &cfg),
        Err(Refusal::Nothing)
    );
}

#[test]
fn earth_that_is_spoken_for_is_not_carted_off_and_the_other_way_around() {
    let cfg = quiet();
    let (mut s, heap, all) = with_heaps(&cfg);
    let ponds: Vec<u32> = s.digs.dug().map(|(t, _)| t).collect();
    assert_eq!(ponds.len() as u32, all);
    // All of it is to go back in.
    for &t in &ponds {
        assert_eq!(s.mark(t, Job::Fill, &cfg), Ok(()));
    }
    assert_eq!(s.mark(heap, Job::Clear, &cfg), Err(Refusal::NoEarth));
    for &t in &ponds {
        s.unmark(t);
    }
    // Now that heap is to go, and only the rest can be used.
    assert_eq!(s.mark(heap, Job::Clear, &cfg), Ok(()));
    let rest = all - earth_at(&s, heap);
    let can = ponds
        .iter()
        .filter(|&&t| s.mark(t, Job::Fill, &cfg).is_ok());
    assert_eq!(can.count() as u32, rest);
    assert!(until_done(&mut s, &cfg, 6), "left: {:?}", s.land.marks());
    assert_eq!(s.digs.earth(), 0);
}

#[test]
fn a_heap_past_where_one_may_dig_can_go_too() {
    let mut cfg = quiet();
    let (mut s, heap, _) = with_heaps(&cfg);
    cfg.land.farthest = chebyshev(s.world.width(), heap, s.camp.tile) - 1;
    assert_eq!(s.can_mark(heap, Job::Dig, &cfg), Err(Refusal::TooFar));
    assert_eq!(s.can_mark(heap, Job::Clear, &cfg), Ok(()));
}

#[test]
fn new_earth_does_not_go_on_a_heap_that_is_to_go() {
    let cfg = quiet();
    let (mut s, _, _) = with_heaps(&cfg);
    let heaps: Vec<u32> = s.digs.heaps().iter().map(|h| h.tile).collect();
    for &t in &heaps {
        assert_eq!(s.mark(t, Job::Clear, &cfg), Ok(()));
    }
    let had: Vec<u32> = heaps.iter().map(|&t| earth_at(&s, t)).collect();
    let near = around(&s, 40);
    let more = near
        .into_iter()
        .find(|&t| s.mark(t, Job::Dig, &cfg).is_ok());
    for _ in 0..3 * a_day(&cfg) {
        s.camp.food = 400;
        s.step(&cfg);
        for (&t, &had) in heaps.iter().zip(&had) {
            assert!(earth_at(&s, t) <= had);
        }
    }
    assert!(more.is_some() && s.land.marks().is_empty());
    assert_eq!(s.digs.earth(), 1, "only the new one");
}

#[test]
fn heaps_are_carted_off_while_the_player_is_away_and_after_a_reload() {
    let cfg = quiet();
    let (mut s, _, _) = with_heaps(&cfg);
    let heaps: Vec<u32> = s.digs.heaps().iter().map(|h| h.tile).collect();
    for &t in &heaps {
        s.mark(t, Job::Clear, &cfg).unwrap();
    }
    let mut lived = reloaded(&s, &cfg);
    assert_eq!((&lived.land, &lived.digs), (&s.land, &s.digs));
    steps(&mut lived, &cfg, a_day(&cfg) / 2);
    let mut b = reloaded(&lived, &cfg);
    for _ in 0..a_day(&cfg) {
        lived.step(&cfg);
        b.step(&cfg);
    }
    assert_eq!(lived.hash(), b.hash());
    let stone = s.camp.stone;
    for _ in 0..4 {
        s.camp.food = 400;
        s.quiet_day(&cfg);
    }
    assert_eq!(s.digs.earth(), 0, "left: {:?}", s.land.marks());
    assert!(s.land.marks().is_empty());
    assert!(s.camp.stone <= stone + 60);
}

// ------------------------------------------------------------ the ways stay open

#[test]
fn nothing_is_filled_in_that_would_take_the_only_bridge_away() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    // Earth to fill with, from a hole somewhere.
    ask(&mut s, &block(1, 1), &cfg);
    assert!(until_done(&mut s, &cfg, 2));
    assert_eq!(s.digs.earth(), 1);
    // Land with water on three sides, a channel across the fourth, and one
    // tile more, without which that would be too short for a bridge.
    let all = ask(&mut s, &block(7, 7), &cfg);
    let at = |x: usize, y: usize| all[y * 7 + x] as usize;
    all.iter().for_each(|&t| assert!(s.unmark(t)));
    let sea = (0..7).map(|x| (x, 0));
    for (x, y) in sea.chain((1..5).flat_map(|y| [(0, y), (6, y)])) {
        s.world.set_terrain(at(x, y), Terrain::ShallowWater);
    }
    let more = at(3, 5) as u32;
    for i in (1..6).map(|x| at(x, 4)).chain([more as usize]) {
        s.world.set_dug(i, true);
        s.world.set_terrain(i, Terrain::River);
    }
    s.world.refresh_passage();
    let bridge = |s: &SimState| (1..6).any(|x| s.world.bridge_at(at(x, 4)));
    assert!(bridge(&s));
    let inside = at(3, 2) as u32;
    let hold = |s: &mut SimState| {
        let v = &mut s.villagers[0];
        (v.tile, v.next, v.progress) = (inside, None, 0);
        v.path.clear();
    };
    hold(&mut s);
    nobody_shut_in(&s, "before");
    s.mark(more, Job::Fill, &cfg).unwrap();
    for _ in 0..2 * a_day(&cfg) {
        hold(&mut s);
        s.camp.food = 400;
        s.step(&cfg);
    }
    assert!(bridge(&s) && wet(&s, more));
    assert_eq!(s.digs.earth(), 1, "nothing is used up");
    assert!(s.land.marks().is_empty(), "it cannot be");
    nobody_shut_in(&s, "after");
}

#[test]
fn nobody_is_ever_shut_in_by_water() {
    let cfg = quiet();
    let (mut dug, mut bridges) = (0, 0);
    for seed in [3, 7, 23, 42] {
        let mut s = town(seed, 6, &cfg);
        let mut rng = SplitMix64::new(seed);
        // Moats around the fire, buildings, and people, long ditches, and a
        // lot of single holes.
        let mut middles: Vec<u32> = s.buildings.iter().map(|b| b.tile).collect();
        middles.push(s.camp.tile);
        middles.extend(s.villagers.iter().take(4).map(|v| v.tile));
        let (w, h) = (s.world.width(), s.world.height());
        for m in middles {
            for r in [3, 5] {
                let mut ring = Vec::new();
                camp::ring(w, h, m, r, |t| {
                    ring.push(t);
                    false
                });
                for t in ring {
                    let _ = s.mark(t, Job::Dig, &cfg);
                }
            }
        }
        for t in around(&s, 24) {
            if t % w == (s.camp.tile + 9) % w || t / w == s.camp.tile / w + 11 {
                let _ = s.mark(t, Job::Dig, &cfg);
            }
        }
        let near = around(&s, 20);
        for _ in 0..60 {
            let t = near[rng.below(near.len() as u32) as usize];
            let _ = s.mark(t, Job::Dig, &cfg);
        }
        assert!(s.land.marks().len() > 60, "{}", s.land.marks().len());
        for day in 0..10 {
            for _ in 0..4 {
                s.camp.food = 400;
                steps(&mut s, &cfg, a_day(&cfg) / 4);
                nobody_shut_in(&s, &format!("seed {seed}, day {day}"));
            }
            // Fill some in again as it goes.
            let wet: Vec<u32> = s.digs.dug().filter(|d| d.1).map(|d| d.0).collect();
            for _ in 0..4.min(wet.len()) {
                let t = wet[rng.below(wet.len() as u32) as usize];
                let _ = s.mark(t, Job::Fill, &cfg);
            }
        }
        dug += s.digs.dug().filter(|d| d.1).count();
        bridges += (s.digs.dug())
            .filter(|&(t, _)| s.world.bridge_at(t as usize))
            .count();
        // A fresh look at the land finds the same ways.
        let again = reloaded(&s, &cfg);
        assert_eq!(again.hash(), s.hash(), "seed {seed}");
        for i in 0..s.world.len() {
            assert_eq!(again.world.level_at(i), s.world.level_at(i));
            assert_eq!(again.world.crossing_at(i), s.world.crossing_at(i));
            assert_eq!(again.world.cut_at(i), s.world.cut_at(i));
        }
    }
    assert!(dug > 200, "{dug}");
    assert!(bridges > 0, "a moat has a bridge");
}

// ------------------------------------------------------------ away, saves

#[test]
fn it_goes_on_while_the_player_is_away() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let all = ask(&mut s, &block(4, 3), &cfg);
    for _ in 0..4 {
        s.camp.food = 400;
        s.quiet_day(&cfg);
    }
    assert!(s.land.marks().is_empty(), "left: {:?}", s.land.marks());
    assert!(until_done(&mut s, &cfg, 1));
    assert!(all.iter().all(|&t| wet(&s, t)));
    for &t in &all {
        s.mark(t, Job::Fill, &cfg).unwrap();
    }
    for _ in 0..4 {
        s.camp.food = 400;
        s.quiet_day(&cfg);
    }
    assert_eq!(s.digs, Digs::default(), "left: {:?}", s.land.marks());
}

#[test]
fn a_save_in_the_middle_of_it_goes_on_the_same() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let all = ask(&mut s, &block(4, 3), &cfg);
    for k in 0..14 {
        steps(&mut s, &cfg, a_day(&cfg) / 7);
        s.camp.food = 400;
        if k == 9 {
            for &t in &all[..5] {
                let _ = s.mark(t, Job::Fill, &cfg);
            }
        }
        let mut b = reloaded(&s, &cfg);
        assert_eq!((&b.land, &b.digs), (&s.land, &s.digs));
        assert_eq!(b.hash(), s.hash());
        let mut a = s.clone();
        for _ in 0..600 {
            a.step(&cfg);
            b.step(&cfg);
        }
        assert_eq!(a.hash(), b.hash(), "tick {}", s.tick);
    }
    assert!(s.digs != Digs::default());
}

#[test]
fn a_v22_save_opens_with_nothing_dug() {
    let cfg = quiet();
    let loaded = save::decode(V22_FIXTURE, &cfg).expect("v22 fixture must load");
    let mut s = loaded.sim;
    // Printed when the fixture was made.
    assert_eq!((s.tick, s.villagers.len()), (13_870, 9));
    assert_eq!(s.world.hash(), 0xB79B_E30D_48C5_C092);
    assert_eq!(s.hash(), 0x96E2_0899_8F03_84A9, "nothing dug yet");
    assert_eq!((s.land.marks().len(), s.land.planted().count()), (11, 2));
    assert_eq!(s.digs, Digs::default());
    let bytes = save::encode(&s, loaded.saved_at_unix).unwrap();
    assert_eq!(bytes[4..8], save::FORMAT_VERSION.to_le_bytes());
    assert_eq!(save::decode(&bytes, &cfg).unwrap().sim.hash(), s.hash());
    s.camp.food = 400;
    ask(&mut s, &block(2, 2), &cfg);
    assert!(until_done(&mut s, &cfg, 4));
}

// ------------------------------------------------------------ settings

#[test]
fn broken_digging_settings_are_caught() {
    let good = quiet();
    let bad: [fn(&mut LandConfig); 4] = [
        |l| l.dig_units = 0,
        |l| l.dig_ticks = 0,
        |l| l.heap_most = 0,
        |l| l.heap_far = 0,
    ];
    for (i, f) in bad.iter().enumerate() {
        let mut c = good.clone();
        f(&mut c.land);
        assert!(c.validate().is_err(), "case {i}");
    }
}
