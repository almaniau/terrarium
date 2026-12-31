//! Leveling ground (L3): what can be brought to which height, that a piece
//! changes all at once, where the earth goes and comes from, that ramps
//! come by themselves, and that nobody is ever shut in by it.

use std::collections::{BTreeSet, HashSet};

use terrarium_core::ai::Action;
use terrarium_core::camp::{self, chebyshev};
use terrarium_core::land::Job;
use terrarium_core::path::{beside, passable};
use terrarium_core::place::Refusal;
use terrarium_core::rng::SplitMix64;
use terrarium_core::time::{Hemisphere, WorldClock, days_from_civil};
use terrarium_core::water::Digs;
use terrarium_core::{SimConfig, SimState, Terrain, save};

const V23_FIXTURE: &[u8] = include_bytes!("fixtures/v23_seed42.sav");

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

fn wet(s: &SimState, t: u32) -> bool {
    s.world.terrain_at(t as usize).is_water()
}

/// How much ground was brought to another height. A river has one too.
fn leveled(s: &SimState) -> usize {
    let all = s.world.leveled().keys();
    all.filter(|&&t| !s.world.river_at(t as usize)).count()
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

fn level(s: &SimState, t: u32) -> u8 {
    s.world.level_at(t as usize)
}

/// Until nothing is marked, for at most `days`.
fn until_done(s: &mut SimState, cfg: &SimConfig, days: u32) -> bool {
    for _ in 0..days * a_day(cfg) {
        if s.land.marks().is_empty() {
            return true;
        }
        s.camp.food = s.camp.food.max(200);
        s.step(cfg);
    }
    s.land.marks().is_empty()
}

/// A block of `wide` by `tall` on one height that all goes to the height of
/// the ground right beside it, one step `down` or up, marked as near the
/// fire as there is one. Its tiles, and that height.
fn ask(s: &mut SimState, (wide, tall): (i32, i32), down: bool, cfg: &SimConfig) -> (Vec<u32>, u8) {
    find(s, (wide, tall), down, cfg).expect("somewhere to level")
}

fn find(
    s: &mut SimState,
    (wide, tall): (i32, i32),
    down: bool,
    cfg: &SimConfig,
) -> Option<(Vec<u32>, u8)> {
    let w = s.world.width() as i32;
    let reach = in_reach(s);
    for t in around(s, 44) {
        let shape = block(wide, tall);
        let all: Vec<u32> = shape
            .iter()
            .map(|(x, y)| (t as i32 + x + y * w) as u32)
            .collect();
        let from = level(s, t);
        if (down && from == 0)
            || !all
                .iter()
                .all(|&t| reach.contains(&t) && level(s, t) == from)
        {
            continue;
        }
        let to = if down { from - 1 } else { from + 1 };
        // Right at a step in the land.
        let sides = all.iter().flat_map(|&t| s.world.neighbors4(t as usize));
        let mut sides = sides.filter(|&n| !all.contains(&(n as u32)));
        if !sides.any(|n| !wet(s, n as u32) && s.world.level_at(n) == to) {
            continue;
        }
        let done = all
            .iter()
            .take_while(|&&t| s.mark_level(t, to, cfg).is_ok())
            .count();
        if done == all.len() {
            return Some((all, to));
        }
        for &t in &all[..done] {
            s.unmark(t);
        }
    }
    None
}

// ------------------------------------------------------------ what can be done

#[test]
fn only_open_ground_that_is_not_that_high_yet_is_leveled() {
    let cfg = quiet();
    let (mut yes, mut up, mut no) = (0, 0, BTreeSet::new());
    for seed in [3, 42] {
        let mut s = town(seed, 6, &cfg);
        let before = s.hash();
        for t in around(&s, 52) {
            let i = t as usize;
            for to in 0..4 {
                let said = s.can_level(t, to, &cfg);
                if let Err(why) = said {
                    no.insert(format!("{why:?}"));
                    continue;
                }
                yes += 1;
                assert_ne!(level(&s, t), to);
                up += u32::from(to > level(&s, t));
                assert!(s.world.is_known(i) && !wet(&s, t) && s.world.object_at(i).is_none());
                assert!(!s.world.decor_at(i) && s.world.terrain_at(i) != Terrain::Farmland);
                let near = camp::neighbors8(&s.world, t);
                assert_eq!(near.len(), 8);
                for n in near {
                    assert!(!s.world.structure_at(n as usize), "right beside a house");
                }
                assert!(s.world.neighbors4(i).all(|n| !s.world.bridge_at(n)));
                assert!(chebyshev(s.world.width(), t, s.camp.tile) <= cfg.land.farthest);
            }
            assert!(s.can_level(t, 4, &cfg).is_err(), "nothing is that high");
        }
        assert!(s.can_level(u32::MAX, 0, &cfg).is_err());
        assert_eq!(s.hash(), before, "asking changes nothing");
    }
    assert!(yes > 200 && up > 200, "{yes}, {up} of them up");
    for why in ["Nothing", "Water", "Taken", "Wild", "TooFar"] {
        assert!(no.contains(why), "{why} never said: {no:?}");
    }
}

#[test]
fn a_height_belongs_to_leveling_and_goes_with_its_mark() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let fresh = s.hash();
    let (all, to) = ask(&mut s, (3, 2), true, &cfg);
    let t = all[0];
    assert_eq!(s.land.mark_at(t), Some(Job::Level));
    assert_eq!(s.land.height_at(t), Some(to));
    assert_eq!(s.can_level(t, to, &cfg), Err(Refusal::Taken));
    assert_eq!(s.can_mark(t, Job::Dig, &cfg), Err(Refusal::Taken));
    for &t in &all {
        assert!(s.unmark(t));
        assert_eq!(s.land.height_at(t), None);
    }
    assert_eq!(s.hash(), fresh, "as if it had never been asked");
    // Without a height there is nothing to do.
    assert!(s.mark(t, Job::Level, &cfg).is_err());
}

#[test]
fn a_ledge_nobody_can_climb_comes_down_from_its_foot() {
    let cfg = quiet();
    let mut done = 0;
    for seed in [3, 7, 42] {
        let mut s = town(seed, 3, &cfg);
        let reach = in_reach(&s);
        let up = around(&s, 40).into_iter().find(|&t| {
            let mut sides = s.world.neighbors4(t as usize);
            let foot = sides.find(|&n| reach.contains(&(n as u32)) && !reach.contains(&t));
            let to = foot.map(|n| s.world.level_at(n));
            to.is_some_and(|to| to < level(&s, t) && s.can_level(t, to, &cfg).is_ok())
        });
        let Some(t) = up else { continue };
        let to = level(&s, t) - 1;
        s.mark_level(t, to, &cfg).unwrap();
        assert!(until_done(&mut s, &cfg, 6));
        assert_eq!(level(&s, t), to, "island {seed}");
        done += 1;
    }
    assert!(done >= 2, "{done}");
}

/// A block of `n` by `n` on top of a mound that nobody can climb, with its
/// first row right over the foot, and the height of the foot. All of `rock`
/// or none of it.
fn mound(s: &mut SimState, n: i32, rock: bool, cfg: &SimConfig) -> (Vec<u32>, u8) {
    let (w, reach) = (s.world.width() as i32, in_reach(s));
    let found = around(s, 44).into_iter().find_map(|t| {
        let is = level(s, t);
        let foot = |t: i32| reach.contains(&(t as u32)) && level(s, t as u32) + 1 == is;
        // Into the mound, away from the foot.
        [w, -w, 1, -1].into_iter().find_map(|into| {
            let along = if into.abs() == w { 1 } else { w };
            let rows = (0..n).flat_map(|y| (0..n).map(move |x| (x, y)));
            let all: Vec<u32> = rows
                .map(|(x, y)| (t as i32 + x * along + y * into) as u32)
                .collect();
            let on_top = |&t: &u32| {
                let i = t as usize;
                let near = camp::neighbors8(&s.world, t);
                i < s.world.len()
                    && s.world.is_known(i)
                    && level(s, t) == is
                    && !reach.contains(&t)
                    && chebyshev(w as u32, t, s.camp.tile) <= cfg.land.farthest
                    && s.world.terrain_at(i) != Terrain::Mountain
                    && near
                        .iter()
                        .all(|&n| !wet(s, n) && s.world.object_at(n as usize).is_none())
            };
            let up = is > 0 && foot(t as i32 - into) && all.iter().all(on_top);
            // Its middle is nowhere near a place to stand.
            let deep = |&t: &u32| {
                camp::neighbors8(&s.world, t)
                    .iter()
                    .all(|n| !reach.contains(n))
            };
            (up && all.iter().any(deep)).then(|| (all, is - 1))
        })
    });
    let (all, to) = found.expect("a mound");
    if rock {
        for &t in &all {
            s.world.set_terrain(t as usize, Terrain::Mountain);
        }
        s.world.refresh_passage();
    }
    (all, to)
}

/// Islands with such a mound.
const MOUNDS: [u64; 3] = [2, 17, 22];

#[test]
fn a_whole_mound_can_be_marked_and_comes_down_from_its_rim() {
    let cfg = quiet();
    for seed in MOUNDS {
        for rock in [false, true] {
            let mut s = town(seed, 3, &cfg);
            let (all, to) = mound(&mut s, 5, rock, &cfg);
            for &t in &all {
                assert_eq!(
                    s.mark_level(t, to, &cfg),
                    Ok(()),
                    "island {seed}, rock {rock}"
                );
            }
            let mut some = false;
            for _ in 0..12 * a_day(&cfg) {
                if s.land.marks().is_empty() {
                    break;
                }
                s.camp.food = s.camp.food.max(200);
                s.step(&cfg);
                let down = all.iter().filter(|&&t| level(&s, t) == to).count();
                some |= down > 0 && down < all.len();
            }
            assert!(
                s.land.marks().is_empty(),
                "island {seed}: they get to all of it"
            );
            assert!(
                all.iter().all(|&t| level(&s, t) == to),
                "island {seed}, rock {rock}"
            );
            nobody_shut_in(&s, "the mound is down");
            assert!(some, "island {seed}, rock {rock}: from the rim inward");
        }
    }
}

#[test]
fn a_whole_mound_goes_while_the_player_is_away_and_after_a_reload() {
    let cfg = quiet();
    for seed in MOUNDS {
        let mut s = town(seed, 3, &cfg);
        let (all, to) = mound(&mut s, 5, true, &cfg);
        for &t in &all {
            assert_eq!(s.mark_level(t, to, &cfg), Ok(()));
        }
        steps(&mut s, &cfg, a_day(&cfg) / 2);
        let mut again = reloaded(&s, &cfg);
        steps(&mut s, &cfg, a_day(&cfg) / 2);
        steps(&mut again, &cfg, a_day(&cfg) / 2);
        assert_eq!(s.hash(), again.hash(), "the same after a reload");
        for _ in 0..20 {
            s.camp.food = 400;
            s.quiet_day(&cfg);
        }
        assert!(s.land.marks().is_empty(), "island {seed}");
        assert!(all.iter().all(|&t| level(&s, t) == to), "island {seed}");
    }
}

// ------------------------------------------------------------ what is done

#[test]
fn a_piece_comes_down_all_at_once_when_it_is_all_worked() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let (all, to) = ask(&mut s, (4, 3), true, &cfg);
    let was: Vec<u8> = (0..s.world.len()).map(|i| s.world.level_at(i)).collect();
    let mut worked = 0;
    let mut seen = false;
    for _ in 0..6 * a_day(&cfg) {
        s.camp.food = 400;
        s.step(&cfg);
        seen |= s.villagers.iter().any(|v| v.task.action == Action::Level);
        let down = all.iter().filter(|&&t| level(&s, t) == to).count();
        assert!(down == 0 || down == all.len(), "{down} of {}", all.len());
        let bare = s.land.marks().iter().filter(|m| m.left == 0).count();
        worked = worked.max(bare);
        if down > 0 {
            break;
        }
    }
    assert!(seen, "somebody is seen at it");
    assert!(worked > all.len() / 2, "tile by tile: {worked}");
    assert!(s.land.marks().is_empty());
    for t in 0..s.world.len() as u32 {
        if !all.contains(&t) {
            assert_eq!(level(&s, t), was[t as usize], "nothing else moved");
        }
    }
    assert_eq!(s.digs, Digs::default(), "no earth is left lying about");
    assert!(all.iter().all(|&t| s.land.is_cleared(t)));
    nobody_shut_in(&s, "it is down");
}

#[test]
fn raising_takes_no_earth_and_what_goes_back_up_is_as_it_was() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    // Nothing was ever dug, and ground goes up all the same.
    let (all, to) = ask(&mut s, (4, 3), false, &cfg);
    assert!(until_done(&mut s, &cfg, 6));
    assert!(all.iter().all(|&t| level(&s, t) == to));
    assert_eq!(leveled(&s), all.len());
    for &t in &all {
        s.mark_level(t, to - 1, &cfg).unwrap();
    }
    assert!(until_done(&mut s, &cfg, 6));
    assert!(all.iter().all(|&t| level(&s, t) == to - 1));
    assert_eq!(leveled(&s), 0, "that is how it always was");
    nobody_shut_in(&s, "back down");
}

#[test]
fn marks_under_the_cart_wait_until_it_is_gone() {
    let mut cfg = quiet();
    cfg.land.dig_ticks *= 1_000;
    let mut s = town(42, 3, &cfg);
    // All the ground around where it stops is to go up.
    let mut came = false;
    for t in around(&s, 14) {
        if level(&s, t) < 3 {
            let _ = s.mark_level(t, level(&s, t) + 1, &cfg);
        }
    }
    let had: Vec<u32> = s.land.marks().iter().map(|m| m.tile).collect();
    for _ in 0..8 * a_day(&cfg) {
        s.camp.food = 400;
        s.step(&cfg);
        let Some(stop) = s.trade.visit().map(|v| v.stop) else {
            continue;
        };
        if had.contains(&stop) {
            came = true;
            assert!(s.land.mark_at(stop).is_some(), "wiped by the cart");
        }
    }
    assert!(came, "no cart on marked ground");
}

/// Raise a block in the middle of flat ground, and its tiles.
fn platform(s: &mut SimState, (wide, tall): (i32, i32), cfg: &SimConfig) -> Vec<u32> {
    let (w, reach) = (s.world.width() as i32, in_reach(s));
    for t in around(s, 40) {
        let all = |by: i32| {
            let shape = block(wide + 2 * by, tall + 2 * by).into_iter();
            shape
                .map(|(x, y)| (t as i32 + x - by + (y - by) * w) as u32)
                .collect::<Vec<_>>()
        };
        let is = level(s, t);
        let flat = all(6)
            .iter()
            .all(|&t| (t as usize) < s.world.len() && level(s, t) == is);
        let tiles = all(0);
        // Nothing grows in the middle, nor north and south of it.
        let mid = |y: i32| (t as i32 + wide / 2 + y * w) as u32;
        let open = flat && (-4..tall + 5).all(|y| s.can_mark(mid(y), Job::Dig, cfg).is_ok());
        if !open || is == 3 || !tiles.iter().all(|t| reach.contains(t)) {
            continue;
        }
        if tiles.iter().all(|&t| s.mark_level(t, is + 1, cfg).is_ok())
            && until_done(s, cfg, 8)
            && level(s, t) == is + 1
        {
            return tiles;
        }
        for t in tiles {
            s.unmark(t);
        }
    }
    panic!("nowhere for a platform");
}

/// The next island begins somewhere in the grass, and nobody sees where.
#[test]
fn a_platform_over_the_edge_of_the_island_goes_down_again_too() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let edge = s.world.origin().0;
    let w = s.world.width();
    let blocks = around(&s, 40).into_iter().filter(|&t| t % w == edge - 3);
    let blocks: Vec<Vec<u32>> = blocks
        .map(|t| {
            block(5, 4)
                .iter()
                .map(|&(x, y)| t + x as u32 + y as u32 * w)
                .collect()
        })
        .collect();
    let up = |s: &mut SimState, all: &Vec<u32>| {
        let to = level(s, all[0]) + 1;
        let flat = all.iter().all(|&t| level(s, t) + 1 == to);
        let done = flat && all.iter().all(|&t| s.mark_level(t, to, &cfg).is_ok());
        if !done {
            all.iter().for_each(|&t| _ = s.unmark(t));
        }
        done && until_done(s, &cfg, 8)
    };
    let all = blocks.into_iter().find(|all| up(&mut s, all));
    let all = all.expect("room for one on the edge");
    let to = level(&s, all[0]) - 1;
    for &t in &all {
        assert_eq!(
            s.mark_level(t, to, &cfg),
            Ok(()),
            "{:?}",
            s.world.xy(t as usize)
        );
    }
    assert!(until_done(&mut s, &cfg, 8));
    assert!(all.iter().all(|&t| level(&s, t) == to));
}

#[test]
fn a_platform_goes_down_again_its_middle_too() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let all = platform(&mut s, (5, 4), &cfg);
    let to = level(&s, all[0]) - 1;
    for &t in &all {
        assert_eq!(s.mark_level(t, to, &cfg), Ok(()));
    }
    assert!(until_done(&mut s, &cfg, 8));
    assert!(all.iter().all(|&t| level(&s, t) == to && !wet(&s, t)));
    nobody_shut_in(&s, "the platform is gone");
}

/// Dig `tiles`, and let the water in.
fn water_on(s: &mut SimState, tiles: &[u32], cfg: &SimConfig) {
    for &t in tiles {
        assert_eq!(
            s.mark(t, Job::Dig, cfg),
            Ok(()),
            "at {:?}",
            s.world.xy(t as usize)
        );
    }
    for _ in 0..10 * a_day(cfg) {
        if tiles.iter().all(|&t| wet(s, t)) {
            return;
        }
        s.camp.food = 400;
        s.step(cfg);
    }
    panic!("no water came");
}

#[test]
fn water_runs_over_a_ledge_and_each_part_keeps_its_height() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let all = platform(&mut s, (5, 4), &cfg);
    let w = s.world.width();
    let high = level(&s, all[0]);
    // From the middle of it over its south edge, and on over the low ground.
    let run: Vec<u32> = (1..7).map(|y| all[2] + y * w).collect();
    let heights = |s: &SimState| run.iter().map(|&t| level(s, t)).collect::<Vec<_>>();
    let was = heights(&s);
    assert_eq!(was, [high, high, high, high - 1, high - 1, high - 1]);
    water_on(&mut s, &run, &cfg);
    assert_eq!(heights(&s), was);
    nobody_shut_in(&s, "a waterfall");
    let again = reloaded(&s, &cfg);
    assert!(run.iter().all(|&t| wet(&again, t)));
    assert_eq!(heights(&again), was);

    // The ground beside it goes up or down, and the water stays as it is.
    let bank = run[1] + 1;
    assert_eq!(s.mark_level(bank, high - 1, &cfg), Ok(()));
    assert!(until_done(&mut s, &cfg, 6));
    assert_eq!(level(&s, bank), high - 1);
    assert_eq!(heights(&s), was);
    assert!(run.iter().all(|&t| wet(&s, t)));

    // And all of it can be filled in, the edge too.
    for &t in &run {
        assert_eq!(s.mark(t, Job::Fill, &cfg), Ok(()));
    }
    assert!(until_done(&mut s, &cfg, 6));
    assert!(run.iter().all(|&t| !wet(&s, t)));
    assert_eq!(heights(&s), was);
}

#[test]
fn no_bridge_crosses_water_at_two_heights() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let all = platform(&mut s, (3, 1), &cfg);
    let w = s.world.width();
    // Up over a narrow bank and down again: too long a way to go around.
    let run: Vec<u32> = (0..9).map(|y| all[1] + y * w - 4 * w).collect();
    let was: Vec<u8> = run.iter().map(|&t| level(&s, t)).collect();
    water_on(&mut s, &run, &cfg);
    let is: Vec<u8> = run.iter().map(|&t| level(&s, t)).collect();
    assert_eq!(is, was);
    nobody_shut_in(&s, "water over a bank");
}

#[test]
fn two_steps_take_twice_the_work() {
    let cfg = quiet();
    let mut found = false;
    for seed in [3, 7, 42, 99] {
        let mut s = town(seed, 3, &cfg);
        let reach = in_reach(&s);
        let low = around(&s, 40).into_iter().find(|&t| {
            let to = level(&s, t) + 2;
            reach.contains(&t) && s.can_level(t, to, &cfg).is_ok()
        });
        let Some(t) = low else { continue };
        let to = level(&s, t) + 2;
        s.mark_level(t, to, &cfg).unwrap();
        assert_eq!(s.land.marks()[0].left, cfg.land.dig_units * 2);
        assert!(until_done(&mut s, &cfg, 6));
        found |= level(&s, t) == to;
    }
    assert!(found, "nothing went that high");
}

#[test]
fn one_pond_goes_over_what_was_a_step() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let (all, to) = ask(&mut s, (6, 5), true, &cfg);
    assert!(until_done(&mut s, &cfg, 10));
    // Dug and undug again: the level stays.
    let inner: Vec<u32> = all
        .iter()
        .copied()
        .filter(|&t| s.can_mark(t, Job::Dig, &cfg).is_ok())
        .collect();
    let mut dug = Vec::new();
    for t in inner {
        if s.mark(t, Job::Dig, &cfg).is_ok() {
            dug.push(t);
        }
    }
    assert!(dug.len() >= 9, "{}", dug.len());
    for _ in 0..10 * a_day(&cfg) {
        s.camp.food = 400;
        s.step(&cfg);
    }
    assert!(dug.iter().all(|&t| wet(&s, t) && level(&s, t) == to));
    for &t in &dug {
        s.mark(t, Job::Fill, &cfg).unwrap();
    }
    assert!(until_done(&mut s, &cfg, 6));
    assert!(dug.iter().all(|&t| !wet(&s, t) && level(&s, t) == to));
}

#[test]
fn the_town_does_not_build_where_ground_is_to_be_leveled() {
    let cfg = quiet();
    let mut s = town(42, 1, &cfg);
    for t in around(&s, 12) {
        if level(&s, t) > 0 {
            let _ = s.mark_level(t, level(&s, t) - 1, &cfg);
        }
    }
    assert!(s.land.marks().len() > 10, "{}", s.land.marks().len());
    let had = s.buildings.len();
    let marked: Vec<u32> = s.land.marks().iter().map(|m| m.tile).collect();
    // Too hungry to see to the land, but not to build.
    for _ in 0..4 * a_day(&cfg) {
        s.camp.food = 1;
        s.camp.wood = 200;
        s.camp.stone = 200;
        s.step(&cfg);
        for b in &s.buildings[had.min(s.buildings.len())..] {
            assert!(
                !marked
                    .iter()
                    .any(|&t| camp::covers(&s.world, b.kind, b.tile, t)
                        && s.land.mark_at(t).is_some()),
                "{:?}",
                b.kind
            );
        }
    }
}

// ------------------------------------------------------------ nobody shut in

#[test]
fn whatever_is_asked_for_nobody_is_ever_shut_in() {
    let cfg = quiet();
    let (mut asked, mut done, mut raised) = (0, 0, 0);
    let runs: Vec<(u64, usize, usize, usize)> = std::thread::scope(|sc| {
        let one = |seed: u64| {
            let cfg = cfg.clone();
            sc.spawn(move || a_wild_month(seed, &cfg))
        };
        let all: Vec<_> = [1, 3, 7, 42, 99, 1234].map(one).into();
        all.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (seed, a, d, r) in runs {
        println!("seed {seed}: {a} asked for, {d} done, {r} of them up");
        asked += a;
        done += d;
        raised += r;
    }
    assert!(done > 300 && raised > 20, "{done} done, {raised} up");
    assert!(done * 10 >= asked * 7, "{done} of {asked}");
}

/// Blocks brought to all kinds of heights for days on end.
fn a_wild_month(seed: u64, cfg: &SimConfig) -> (u64, usize, usize, usize) {
    let mut s = town(seed, 6, cfg);
    let mut rng = SplitMix64::new(seed);
    let w = s.world.width();
    let (mut want, mut done, mut up) = (Vec::<(u32, u8, bool)>::new(), 0, 0);
    let mut asked = 0;
    for day in 0..16 {
        let near = around(&s, 26);
        for _ in 0..if day < 12 { 5 } else { 0 } {
            let from = near[rng.below(near.len() as u32) as usize];
            let to = level(&s, near[rng.below(near.len() as u32) as usize]);
            let (a, b) = (2 + rng.below(4), 1 + rng.below(4));
            for t in block(a as i32, b as i32)
                .into_iter()
                .map(|(x, y)| from + x as u32 + y as u32 * w)
            {
                let was = level(&s, t.min(s.world.len() as u32 - 1));
                if s.mark_level(t, to, cfg).is_ok() {
                    want.push((t, to, to > was));
                    asked += 1;
                }
            }
        }
        for _ in 0..4 {
            s.camp.food = 400;
            steps(&mut s, cfg, a_day(cfg) / 4);
            nobody_shut_in(&s, &format!("seed {seed}, day {day}"));
        }
        want.retain(|&(t, to, higher)| {
            let is = s.land.mark_at(t).is_none() && level(&s, t) == to;
            done += usize::from(is);
            up += usize::from(is && higher);
            !is
        });
    }
    let again = reloaded(&s, cfg);
    assert_eq!(again.hash(), s.hash(), "seed {seed}");
    for i in 0..s.world.len() {
        assert_eq!(again.world.level_at(i), s.world.level_at(i));
        assert_eq!(again.world.crossing_at(i), s.world.crossing_at(i));
        assert_eq!(again.world.cut_at(i), s.world.cut_at(i));
    }
    (seed, asked, done, up)
}

// ------------------------------------------------------------ away, saves

#[test]
fn it_goes_on_while_the_player_is_away() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let (all, to) = ask(&mut s, (4, 3), true, &cfg);
    for _ in 0..5 {
        s.camp.food = 400;
        s.quiet_day(&cfg);
    }
    assert!(until_done(&mut s, &cfg, 1), "left: {:?}", s.land.marks());
    assert!(all.iter().all(|&t| level(&s, t) == to));
}

#[test]
fn a_save_in_the_middle_of_it_goes_on_the_same() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    ask(&mut s, (4, 3), true, &cfg);
    let mut finished = false;
    for k in 0..14 {
        steps(&mut s, &cfg, a_day(&cfg) / 7);
        s.camp.food = 400;
        if s.land.marks().is_empty() && !finished {
            finished = true;
            find(&mut s, (3, 2), true, &cfg);
        }
        let mut b = reloaded(&s, &cfg);
        assert_eq!((&b.land, &b.digs), (&s.land, &s.digs));
        assert_eq!(b.world.leveled(), s.world.leveled());
        assert_eq!(b.hash(), s.hash());
        let mut a = s.clone();
        for _ in 0..600 {
            a.step(&cfg);
            b.step(&cfg);
        }
        assert_eq!(a.hash(), b.hash(), "step {k}");
    }
    assert!(finished, "left: {:?}", s.land.marks());
}

#[test]
fn a_v23_save_opens_with_its_pond_and_nothing_leveled() {
    let cfg = quiet();
    let loaded = save::decode(V23_FIXTURE, &cfg).expect("v23 fixture must load");
    let mut s = loaded.sim;
    // Printed when the fixture was made.
    assert_eq!((s.tick, s.villagers.len()), (14_296, 9));
    // As before v25, but its brooks have fords and no bridge came by itself.
    assert_eq!(s.world.hash(), 0xFE12_62D9_F13F_C7C7);
    assert_eq!(s.hash(), 0xE2F4_C416_E669_83FC, "nothing leveled yet");
    assert_eq!(s.digs.dug().filter(|d| d.1).count(), 4);
    assert!(s.world.leveled().is_empty());
    let bytes = save::encode(&s, loaded.saved_at_unix).unwrap();
    assert_eq!(bytes[4..8], save::FORMAT_VERSION.to_le_bytes());
    assert_eq!(save::decode(&bytes, &cfg).unwrap().sim.hash(), s.hash());
    s.camp.food = 400;
    ask(&mut s, (2, 2), true, &cfg);
    assert!(s.land.marks().iter().any(|m| m.job == Job::Level));
}
