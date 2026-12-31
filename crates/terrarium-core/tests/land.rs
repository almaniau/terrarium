//! Shaping the land (L1): what the player marks, who sees to it, what becomes
//! of the ground, and how planted trees grow.

use std::collections::{BTreeSet, HashSet};

use terrarium_core::ai::{Action, Stage};
use terrarium_core::away::CatchUp;
use terrarium_core::camp::{self, chebyshev};
use terrarium_core::land::{Growth, Job, Land, LandConfig};
use terrarium_core::neighbors::RequestKind;
use terrarium_core::passage::Object;
use terrarium_core::path::{beside, passable};
use terrarium_core::place::Refusal;
use terrarium_core::player::{Command, Rejection};
use terrarium_core::rng::SplitMix64;
use terrarium_core::time::{Hemisphere, WorldClock, days_from_civil};
use terrarium_core::villager::{Good, NeedKind};
use terrarium_core::{Resource, SimConfig, SimState, Terrain, save};

const V21_FIXTURE: &[u8] = include_bytes!("fixtures/v21_seed42.sav");

const LAND: [Action; 6] = [
    Action::Fell,
    Action::Clear,
    Action::Plant,
    Action::DigOut,
    Action::FillIn,
    Action::Level,
];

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
    steps(&mut s, cfg, days * cfg.time.ticks_per_day);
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

/// Mark the `n` nearest that can be, and could be walked to. What is cleared
/// are rocks.
fn mark(s: &mut SimState, job: Job, n: usize, cfg: &SimConfig) -> Vec<u32> {
    let what = (job == Job::Clear).then_some(Object::Boulder);
    mark_all_of(s, job, what, n, cfg)
}

fn mark_all_of(
    s: &mut SimState,
    job: Job,
    what: Option<Object>,
    n: usize,
    cfg: &SimConfig,
) -> Vec<u32> {
    let reach = in_reach(s);
    let mut out = Vec::new();
    for t in around(s, 40) {
        let sides = camp::neighbors8(&s.world, t);
        let near = |&n: &u32| beside(&s.world, n, t) && reach.contains(&n);
        let is = what.is_none() || object(s, t) == what;
        if out.len() < n && is && sides.iter().any(near) && s.mark(t, job, cfg).is_ok() {
            out.push(t);
        }
    }
    assert_eq!(out.len(), n, "that many to {job:?}");
    out
}

fn object(s: &SimState, t: u32) -> Option<Object> {
    s.world.object_at(t as usize)
}

fn at_it(s: &SimState) -> usize {
    let on = |a: Action| LAND.contains(&a);
    s.villagers.iter().filter(|v| on(v.task.action)).count()
}

/// Until nothing is marked any more, for at most `days`.
fn until_done(s: &mut SimState, cfg: &SimConfig, days: u32) -> bool {
    for _ in 0..days * a_day(cfg) {
        if s.land.marks().is_empty() {
            return true;
        }
        s.step(cfg);
    }
    s.land.marks().is_empty()
}

fn reloaded(s: &SimState, cfg: &SimConfig) -> SimState {
    save::decode(&save::encode(s, 1_800_000_000).unwrap(), cfg)
        .unwrap()
        .sim
}

// ------------------------------------------------------------ marking

#[test]
fn trees_are_felled_rocks_cleared_and_open_ground_planted() {
    let cfg = quiet();
    let mut s = town(42, 2, &cfg);
    let mut tried = BTreeSet::new();
    let lands = s.lands(&cfg);
    for t in around(&s, 30) {
        if !s.world.is_known(t as usize) || !lands[t as usize] {
            continue;
        }
        let what = object(&s, t);
        tried.insert(what.map(|o| format!("{o:?}")));
        let can = [Job::Fell, Job::Clear, Job::Plant].map(|j| s.can_mark(t, j, &cfg).is_ok());
        match what {
            Some(Object::Tree) => assert_eq!(can, [true, false, false]),
            Some(Object::Boulder) => assert_eq!(can, [false, true, false]),
            Some(Object::Bush) => assert_eq!(can, [false, true, false]),
            Some(Object::Structure) => assert_eq!(can, [false; 3]),
            None => assert_eq!(can[..2], [false; 2]),
        }
        let land = s.world.terrain_at(t as usize);
        if can[2] {
            assert!(matches!(land, Terrain::Grass | Terrain::Forest), "{land:?}");
            assert!(passable(&s.world, t));
        }
    }
    assert_eq!(tried.len(), 5, "every kind of thing: {tried:?}");
    assert_eq!(s.land, Land::default(), "asking changes nothing");
}

#[test]
fn nothing_is_marked_out_of_sight_or_reach_or_twice() {
    let cfg = quiet();
    let mut s = town(42, 2, &cfg);
    let (w, fire) = (s.world.width(), s.camp.tile);
    let len = s.world.len() as u32;
    let unseen = (0..len).find(|&t| !s.world.is_known(t as usize)).unwrap();
    assert_eq!(s.mark(unseen, Job::Plant, &cfg), Err(Refusal::Unseen));
    assert_eq!(s.mark(len, Job::Plant, &cfg), Err(Refusal::OffTheMap));
    let far = |t: &u32| chebyshev(w, *t, fire) > cfg.land.farthest;
    let tree = |t: &u32| object(&s, *t) == Some(Object::Tree) && s.world.is_known(*t as usize);
    if let Some(t) = (0..len).find(|t| far(t) && tree(t)) {
        assert_eq!(s.mark(t, Job::Fell, &cfg), Err(Refusal::TooFar));
    }
    let t = mark(&mut s, Job::Fell, 1, &cfg)[0];
    assert_eq!(s.land.mark_at(t), Some(Job::Fell));
    assert_eq!(s.mark(t, Job::Fell, &cfg), Err(Refusal::Taken));
    assert_eq!(s.land.marks().len(), 1);
    assert!(s.unmark(t));
    assert!(!s.unmark(t));
    assert_eq!(s.land, Land::default());
}

#[test]
fn there_is_an_end_to_how_much_can_be_marked() {
    let mut cfg = quiet();
    cfg.land.most = 3;
    let mut s = town(42, 1, &cfg);
    mark(&mut s, Job::Fell, 3, &cfg);
    let more = around(&s, 30)
        .into_iter()
        .find(|&t| object(&s, t) == Some(Object::Tree) && s.land.mark_at(t).is_none());
    assert_eq!(
        s.mark(more.unwrap(), Job::Fell, &cfg),
        Err(Refusal::TooMany)
    );
}

#[test]
fn marking_costs_nothing_and_leaves_nothing_to_undo() {
    let cfg = quiet();
    let mut s = town(42, 2, &cfg);
    let (had, land) = (s.overseer.sprigs(), s.world.hash());
    mark(&mut s, Job::Fell, 5, &cfg);
    mark(&mut s, Job::Plant, 5, &cfg);
    assert_eq!((s.overseer.sprigs(), s.world.hash()), (had, land));
    assert_eq!(s.undo(&cfg), Err(Refusal::NothingToUndo));
}

#[test]
fn the_tree_tool_is_gone() {
    let cfg = quiet();
    let mut s = town(42, 1, &cfg);
    s.overseer.grant(1_000, &cfg.economy);
    let had = s.overseer.sprigs();
    s.command(Command::PlantForest { tile: s.camp.tile });
    s.step(&cfg);
    assert_eq!(s.take_outcomes()[0].result, Err(Rejection::Retired));
    assert_eq!(s.overseer.sprigs(), had);
}

// ------------------------------------------------------------ felling

#[test]
fn what_is_marked_is_felled_and_the_wood_goes_to_the_store() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let all = mark(&mut s, Job::Fell, 6, &cfg);
    let wood = s.camp.wood;
    assert!(until_done(&mut s, &cfg, 2), "left: {:?}", s.land.marks());
    for &t in &all {
        assert_eq!(object(&s, t), None);
        assert_eq!(s.world.terrain_at(t as usize), Terrain::Grass);
        assert!(s.land.is_cleared(t));
    }
    let carried = |v: &terrarium_core::villager::Villager| match v.carrying {
        Some((Good::Wood, n)) => u32::from(n),
        _ => 0,
    };
    let held: u32 = s.villagers.iter().map(carried).sum();
    let got = s.camp.wood + held - wood;
    assert!(got >= 5 * 4, "most of six trees of four, got {got}");
}

#[test]
fn cleared_ground_stays_clear() {
    let mut cfg = quiet();
    cfg.ecology.forest_spread_ppm = 1_000_000;
    cfg.ecology.regrow_min_moisture = 0;
    let mut s = town(42, 2, &cfg);
    let all = mark(&mut s, Job::Fell, 6, &cfg);
    assert!(until_done(&mut s, &cfg, 3));
    let grown = |s: &SimState| {
        let woods = |&i: &usize| s.world.terrain_at(i) == Terrain::Forest;
        (0..s.world.len()).filter(woods).count()
    };
    let before = grown(&s);
    for _ in 0..20 {
        s.quiet_day(&cfg);
    }
    steps(&mut s, &cfg, a_day(&cfg));
    assert!(grown(&s) > before, "the woods do spread elsewhere");
    for &t in &all {
        assert_eq!(s.world.terrain_at(t as usize), Terrain::Grass);
    }
}

#[test]
fn undergrowth_goes_with_the_last_tree_beside_it() {
    let cfg = quiet();
    let mut s = town(42, 2, &cfg);
    // Everything in one stand of trees near the town.
    for t in around(&s, 16) {
        let _ = s.mark(t, Job::Fell, &cfg);
    }
    until_done(&mut s, &cfg, 6);
    let tree = |t: usize| s.world.object_at(t) == Some(Object::Tree);
    for t in around(&s, 14) {
        let i = t as usize;
        // What a house stands on does not show.
        let bare = s.world.object_at(i).is_none() && !s.world.cut_at(i);
        if s.world.terrain_at(i) == Terrain::Forest && bare {
            let felled = s.world.neighbors4(i).any(|n| s.land.is_cleared(n as u32));
            let left = s.world.neighbors4(i).any(tree);
            assert!(!felled || left, "a bare patch of forest floor at {t}");
        }
    }
}

// ------------------------------------------------------------ clearing

#[test]
fn a_rock_is_cleared_for_some_stone_and_the_rest_is_rubble() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let all = mark(&mut s, Job::Clear, 2, &cfg);
    let lying: u32 = all
        .iter()
        .map(|&t| u32::from(s.world.amount_at(t as usize)).min(cfg.land.rock_units.into()))
        .sum();
    // The town has all it wants and takes none for itself.
    s.camp.stone = 5_000;
    s.camp.wood = 5_000;
    assert!(until_done(&mut s, &cfg, 3), "left: {:?}", s.land.marks());
    steps(&mut s, &cfg, a_day(&cfg) / 4);
    for &t in &all {
        assert_eq!(s.world.resource_at(t as usize), Resource::None);
        assert!(passable(&s.world, t));
    }
    assert!(lying > 0);
    let (got, used) = (s.camp.stone as i64 - 5_000, lying as i64);
    assert!(got <= used, "{got} from {used}");
}

#[test]
fn a_rock_left_half_done_is_gone_on_with() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let t = mark(&mut s, Job::Clear, 1, &cfg)[0];
    let left = |s: &SimState| s.land.marks().first().map(|m| m.left);
    let whole = left(&s).unwrap();
    for _ in 0..2 * a_day(&cfg) {
        s.step(&cfg);
        if left(&s).is_some_and(|n| n < whole) {
            break;
        }
    }
    let now = left(&s).expect("still at it");
    assert!((1..whole).contains(&now));
    let i = s.villagers.iter().position(|v| v.task.target == Some(t));
    if let Some(i) = i {
        s.villagers[i].needs[NeedKind::Food as usize] = 0;
    }
    steps(&mut s, &cfg, 50);
    assert!(left(&s).is_none_or(|n| n <= now), "nothing grows back");
    assert!(until_done(&mut s, &cfg, 2));
}

/// Every bush the town could walk up to.
fn bushes(s: &SimState) -> BTreeSet<u32> {
    let reach = in_reach(s);
    let near = |t: &u32| {
        let sides = camp::neighbors8(&s.world, *t);
        let mut open = sides.iter().filter(|n| reach.contains(n));
        open.any(|&n| beside(&s.world, n, *t))
    };
    let all = around(s, 48).into_iter();
    all.filter(|&t| object(s, t) == Some(Object::Bush))
        .filter(near)
        .collect()
}

#[test]
fn a_bush_that_is_cleared_comes_up_again_out_of_the_way() {
    let cfg = quiet();
    for seed in [42, 7, 3] {
        let mut s = town(seed, 3, &cfg);
        let had = bushes(&s);
        let all = mark_all_of(&mut s, Job::Clear, Some(Object::Bush), 12, &cfg);
        assert!(until_done(&mut s, &cfg, 3), "left: {:?}", s.land.marks());
        let has = bushes(&s);
        assert_eq!(has.len(), had.len(), "seed {seed}: the town eats from them");
        let w = s.world.width();
        for &t in &all {
            assert!(object(&s, t).is_none() && passable(&s.world, t));
            assert!(s.land.is_cleared(t), "nothing comes up there again");
        }
        let new: Vec<u32> = has.difference(&had).copied().collect();
        assert_eq!(new.len(), all.len(), "seed {seed}");
        for &n in &new {
            let from = all.iter().map(|&t| chebyshev(w, n, t)).min().unwrap();
            assert!(
                from >= 8,
                "seed {seed}: {n} is {from} from what was cleared"
            );
            assert!(chebyshev(w, n, s.camp.tile) >= cfg.stairs.near);
        }
        // They stay together: next to one that was there.
        let by = |n: &&u32| had.iter().any(|&t| chebyshev(w, **n, t) <= 2);
        let many = new.iter().filter(by).count();
        assert!(many * 2 >= new.len(), "seed {seed}: {many} of {new:?}");
    }
}

#[test]
fn a_bush_keeps_its_berries_when_it_is_moved() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let of = |s: &SimState, t: u32| s.world.amount_at(t as usize);
    let before: BTreeSet<u32> = bushes(&s);
    let t = mark_all_of(&mut s, Job::Clear, Some(Object::Bush), 1, &cfg)[0];
    let mut last = of(&s, t);
    while object(&s, t) == Some(Object::Bush) {
        last = of(&s, t);
        s.step(&cfg);
    }
    let new = bushes(&s).difference(&before).copied().next().unwrap();
    assert!(of(&s, new).abs_diff(last) <= 1, "{} of {last}", of(&s, new));
    assert_eq!(s.camp.stone, reloaded(&s, &cfg).camp.stone);
}

#[test]
fn all_the_bushes_can_be_asked_to_go_and_the_town_still_eats() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let had = bushes(&s);
    for &t in &had {
        assert_eq!(s.mark(t, Job::Clear, &cfg), Ok(()));
    }
    for _ in 0..6 {
        s.camp.food = s.camp.food.max(300);
        until_done(&mut s, &cfg, 2);
    }
    assert!(s.land.marks().is_empty(), "left: {:?}", s.land.marks());
    assert_eq!(bushes(&s).len(), had.len());
    assert!(had.iter().all(|&t| object(&s, t).is_none()));
}

#[test]
fn bushes_are_moved_while_the_player_is_away_and_after_a_reload() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let had = bushes(&s).len();
    let all = mark_all_of(&mut s, Job::Clear, Some(Object::Bush), 10, &cfg);
    for _ in 0..4 {
        steps(&mut s, &cfg, 40);
        let (mut a, mut b) = (s.clone(), reloaded(&s, &cfg));
        steps(&mut a, &cfg, 600);
        steps(&mut b, &cfg, 600);
        assert_eq!(a.hash(), b.hash());
    }
    for _ in 0..2 {
        s.camp.food = 400;
        s.quiet_day(&cfg);
    }
    assert!(s.land.marks().is_empty(), "left: {:?}", s.land.marks());
    assert!(all.iter().all(|&t| object(&s, t).is_none()));
    assert_eq!(bushes(&s).len(), had);
}

// ------------------------------------------------------------ planting

#[test]
fn what_is_planted_grows_up_in_a_week() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let all = mark(&mut s, Job::Plant, 8, &cfg);
    assert!(until_done(&mut s, &cfg, 2), "left: {:?}", s.land.marks());
    let tall = |s: &SimState, g: Growth| {
        let at = |&&t: &&u32| s.world.growth_at(t as usize) == Some(g);
        all.iter().filter(at).count()
    };
    assert_eq!(tall(&s, Growth::Sapling), 8);
    for &t in &all {
        assert_eq!(object(&s, t), Some(Object::Tree), "whatever the tile");
    }
    let mut seen = BTreeSet::new();
    for day in 1..=8 {
        s.camp.food = 400;
        steps(&mut s, &cfg, a_day(&cfg));
        let now = [Growth::Sapling, Growth::Young, Growth::Grown].map(|g| tall(&s, g));
        assert_eq!(now.iter().sum::<usize>(), 8, "day {day}: none lost");
        seen.insert(now.iter().rposition(|&n| n > 0));
    }
    assert_eq!(seen.len(), 3, "small, then young, then grown");
    assert_eq!(tall(&s, Growth::Grown), 8);
    assert!(s.world.availability_consistent());
}

#[test]
fn the_town_leaves_planted_trees_standing_until_told() {
    let mut cfg = quiet();
    // Whoever can goes for wood.
    cfg.villagers.stock.wood_reserve = 1_000;
    let mut s = town(43, 1, &cfg);
    let all = mark(&mut s, Job::Plant, 6, &cfg);
    assert!(until_done(&mut s, &cfg, 4));
    for _ in 0..10 {
        s.camp.food = 400;
        s.camp.wood = 0;
        steps(&mut s, &cfg, a_day(&cfg));
    }
    for &t in &all {
        assert_eq!(s.world.growth_at(t as usize), Some(Growth::Grown));
    }
    let t = all[0];
    assert_eq!(s.mark(t, Job::Fell, &cfg), Ok(()));
    s.camp.food = 400;
    s.camp.wood = 5_000;
    assert!(until_done(&mut s, &cfg, 2));
    assert_eq!(object(&s, t), None);
    assert_eq!(s.world.growth_at(t as usize), None);
}

#[test]
fn no_place_for_a_tree_is_shut_off_by_the_trees_before_it() {
    let mut cfg = quiet();
    cfg.villagers.stock.wood_reserve = 1_000;
    // Towns where the last places close to the fire were closed off by the
    // saplings around them, and stayed marked for good.
    for seed in [10, 14, 31, 40, 66] {
        let mut s = town(seed, 1, &cfg);
        let all = mark(&mut s, Job::Plant, 6, &cfg);
        assert!(
            until_done(&mut s, &cfg, 4),
            "seed {seed}, left: {:?}",
            s.land.marks()
        );
        for &t in &all {
            assert!(s.world.growth_at(t as usize).is_some(), "seed {seed}: {t}");
        }
    }
}

#[test]
fn a_planted_tree_does_not_spread() {
    let mut cfg = quiet();
    let mut s = town(42, 1, &cfg);
    let world = &s.world;
    // Open ground, away from the woods.
    let ring = |t: u32, r| {
        let mut out = Vec::new();
        camp::ring(world.width(), world.height(), t, r, |n| {
            out.push(n);
            false
        });
        out
    };
    let grass = |&t: &u32| world.terrain_at(t as usize) == Terrain::Grass;
    let open = |t: &u32| (1..=5).flat_map(|r| ring(*t, r)).all(|n| grass(&n));
    let spots: Vec<u32> = around(&s, 40).into_iter().filter(open).collect();
    let find = |&t: &u32| s.mark(t, Job::Plant, &cfg).is_ok();
    let t = spots.into_iter().find(find).expect("somewhere open");
    assert!(until_done(&mut s, &cfg, 2));
    let beside = s.world.neighbors4(t as usize).collect::<Vec<_>>();
    let before: Vec<Terrain> = beside.iter().map(|&n| s.world.terrain_at(n)).collect();
    cfg.ecology.forest_spread_ppm = 1_000_000;
    cfg.ecology.regrow_min_moisture = 0;
    cfg.ecology.samples_per_tick *= 20;
    // Not long enough for the woods themselves to come this far.
    steps(&mut s, &cfg, 20 * cfg.time.pace);
    let after: Vec<Terrain> = beside.iter().map(|&n| s.world.terrain_at(n)).collect();
    assert!(s.world.growth_at(t as usize).is_some());
    assert_eq!(before, after);
}

// ------------------------------------------------------------ who goes

#[test]
fn never_more_than_a_third_never_children_and_never_by_night() {
    let cfg = quiet();
    for seed in [3, 7, 42] {
        let mut s = town(seed, 6, &cfg);
        mark(&mut s, Job::Fell, 30, &cfg);
        mark(&mut s, Job::Plant, 30, &cfg);
        for t in around(&s, 40) {
            let _ = s.mark(t, Job::Clear, &cfg);
        }
        for t in around(&s, 14) {
            let _ = s.mark(t, Job::Dig, &cfg);
        }
        let mut most = 0;
        for _ in 0..2 * a_day(&cfg) {
            let before: BTreeSet<u32> = s.villagers.iter().filter(on_land).map(|v| v.id).collect();
            s.step(&cfg);
            let night = terrarium_core::time::is_night(s.calendar(&cfg).minute_of_day);
            for v in s.villagers.iter().filter(on_land) {
                assert!(!v.is_child(s.tick, &cfg));
                assert!(before.contains(&v.id) || !night, "nobody sets out by night");
            }
            most = most.max(at_it(&s));
            assert!(at_it(&s) <= (s.villagers.len() / 3).max(1), "seed {seed}");
        }
        assert!(most > 0, "seed {seed}: nobody went");
    }
}

fn on_land(v: &&terrarium_core::villager::Villager) -> bool {
    LAND.contains(&v.task.action)
}

#[test]
fn the_marks_wait_while_food_is_short() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    mark(&mut s, Job::Fell, 6, &cfg);
    for _ in 0..a_day(&cfg) {
        s.camp.food = s.villagers.len() as u32;
        s.step(&cfg);
        assert_eq!(at_it(&s), 0);
    }
    assert!(until_done(&mut s, &cfg, 3) || at_it(&s) > 0);
}

#[test]
fn a_mark_taken_away_calls_whoever_is_at_it_off() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let t = mark(&mut s, Job::Fell, 1, &cfg)[0];
    let working = |s: &SimState| {
        let on = |v: &&terrarium_core::villager::Villager| {
            v.task.action == Action::Fell && v.task.stage == Stage::Work
        };
        s.villagers.iter().find(on).map(|v| v.id)
    };
    let mut who = None;
    for _ in 0..2 * a_day(&cfg) {
        s.step(&cfg);
        who = working(&s);
        if who.is_some() {
            break;
        }
    }
    let who = who.expect("somebody fells it");
    s.unmark(t);
    steps(&mut s, &cfg, 2 * cfg.time.pace);
    let v = s.villager(who).unwrap();
    assert!(v.task.action != Action::Fell || v.task.stage != Stage::Work);
    assert!(!s.land.is_cleared(t));
}

#[test]
fn what_is_marked_near_the_town_is_done_within_a_day() {
    let cfg = quiet();
    let (mut done, mut all) = (0, 0);
    for seed in 1..=10 {
        let mut s = town(seed, 4, &cfg);
        let mut marked = mark(&mut s, Job::Fell, 5, &cfg);
        marked.extend(mark(&mut s, Job::Plant, 5, &cfg));
        steps(&mut s, &cfg, a_day(&cfg));
        all += marked.len();
        done += marked
            .iter()
            .filter(|&&t| s.land.mark_at(t).is_none())
            .count();
    }
    assert!(done * 10 >= all * 9, "{done} of {all}");
}

// ------------------------------------------------------------ the ways stay open

#[test]
fn nobody_is_ever_shut_in_by_what_is_planted() {
    let cfg = quiet();
    for seed in [3, 7, 42] {
        let mut s = town(seed, 6, &cfg);
        let mut rng = SplitMix64::new(seed);
        // Rings around the fire, every building, and a few people, and a lot
        // of single trees.
        let mut middles: Vec<u32> = s.buildings.iter().map(|b| b.tile).collect();
        middles.push(s.camp.tile);
        middles.extend(s.villagers.iter().take(3).map(|v| v.tile));
        let (w, h) = (s.world.width(), s.world.height());
        for m in middles {
            for r in 2..=4 {
                let mut ring = Vec::new();
                camp::ring(w, h, m, r, |t| {
                    ring.push(t);
                    false
                });
                for t in ring {
                    let _ = s.mark(t, Job::Plant, &cfg);
                }
            }
        }
        let near = around(&s, 24);
        for _ in 0..200 {
            let t = near[rng.below(near.len() as u32) as usize];
            let _ = s.mark(t, Job::Plant, &cfg);
        }
        assert!(s.land.marks().len() > 60, "{}", s.land.marks().len());
        for day in 0..6 {
            s.camp.food = 400;
            steps(&mut s, &cfg, a_day(&cfg));
            let reach = in_reach(&s);
            for b in &s.buildings {
                let sides = camp::around(&s.world, b.kind, b.tile);
                assert!(
                    sides.iter().any(|&t| reach.contains(&t)),
                    "seed {seed}, day {day}: nobody gets to {:?}",
                    b.kind
                );
            }
            for v in s.villagers.iter().filter(|v| passable(&s.world, v.tile)) {
                assert!(
                    reach.contains(&v.tile),
                    "seed {seed}, day {day}: {} is shut in",
                    v.name
                );
            }
        }
        // And a fresh look at the woods finds nothing more to cut.
        assert_eq!(reloaded(&s, &cfg).hash(), s.hash(), "seed {seed}");
    }
}

#[test]
fn a_building_or_a_bench_takes_the_place_of_a_mark() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    s.overseer.grant(5_000, &cfg.economy);
    let bench = cfg
        .catalog
        .things
        .iter()
        .find(|t| t.key == "bench")
        .unwrap();
    let t = around(&s, 20)
        .into_iter()
        .find(|&t| {
            let fits = s.can_place(bench.id, t, 0, None, &cfg).is_ok();
            fits && s.mark(t, Job::Plant, &cfg).is_ok()
        })
        .unwrap();
    s.place(bench.id, t, 0, &cfg).unwrap();
    steps(&mut s, &cfg, 2 * cfg.time.pace);
    assert_eq!(s.land.mark_at(t), None);
}

// ------------------------------------------------------------ wishes

#[test]
fn a_sapling_near_home_grants_the_wish_for_a_tree() {
    let mut cfg = quiet();
    cfg.neighbors.request_daily_ppm = 1_000_000;
    for p in &mut cfg.neighbors.personalities {
        p.requests = vec![(RequestKind::Tree, 1)];
    }
    let mut s = town(23, 3, &cfg);
    let wish = (0..10).find_map(|_| {
        s.camp.food = 400;
        steps(&mut s, &cfg, a_day(&cfg));
        s.neighbors.requests().first().cloned()
    });
    let wish = wish.expect("somebody would like a tree");
    let (w, reach) = (s.world.width(), cfg.neighbors.request_radius);
    let near: Vec<u32> = around(&s, 40)
        .into_iter()
        .filter(|&t| chebyshev(w, t, wish.tile) <= reach)
        .collect();
    let mut n = 0;
    for t in near {
        n += u32::from(n < 3 && s.mark(t, Job::Plant, &cfg).is_ok());
    }
    assert_eq!(n, 3);
    let points = s.neighbors.friendship(wish.villager).points;
    for _ in 0..a_day(&cfg) {
        s.step(&cfg);
        if s.neighbors.friendship(wish.villager).points > points {
            break;
        }
    }
    assert!(s.neighbors.friendship(wish.villager).points >= points + cfg.neighbors.request_points);
}

// ------------------------------------------------------------ away, saves

#[test]
fn it_goes_on_while_the_player_is_away() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    let fell = mark(&mut s, Job::Fell, 8, &cfg);
    let clear = mark(&mut s, Job::Clear, 1, &cfg);
    let plant = mark(&mut s, Job::Plant, 8, &cfg);
    let (wood, stone) = (s.camp.wood, s.camp.stone);
    for _ in 0..3 {
        s.camp.food = 400;
        s.quiet_day(&cfg);
    }
    // On a quiet day nobody moves, so somebody may be in the way of a tree.
    assert!(s.land.marks().len() <= 1, "left: {:?}", s.land.marks());
    steps(&mut s, &cfg, a_day(&cfg) / 4);
    assert!(s.land.marks().is_empty(), "left: {:?}", s.land.marks());
    for t in fell {
        assert_eq!(object(&s, t), None);
        assert!(s.land.is_cleared(t));
    }
    assert_eq!(object(&s, clear[0]), None);
    for t in plant {
        assert!(s.world.growth_at(t as usize).is_some());
    }
    assert!(s.camp.wood > wood && s.camp.stone > stone);
    // Not all at once, though.
    let mut s = town(42, 3, &cfg);
    mark(&mut s, Job::Fell, 60, &cfg);
    s.camp.food = 400;
    s.quiet_day(&cfg);
    assert!((1..60).contains(&s.land.marks().len()));
}

#[test]
fn a_catch_up_sees_to_the_marks_too() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    mark(&mut s, Job::Fell, 5, &cfg);
    let target = s.tick + 4 * u64::from(a_day(&cfg));
    let mut c = CatchUp::begin(&mut s, target, &cfg).unwrap();
    while !c.done() {
        c.run(&mut s, &cfg, 5_000);
    }
    c.finish(&mut s, &cfg);
    assert!(s.land.marks().is_empty());
}

#[test]
fn a_save_in_the_middle_of_it_goes_on_the_same() {
    let cfg = quiet();
    let mut s = town(42, 3, &cfg);
    mark(&mut s, Job::Fell, 6, &cfg);
    mark(&mut s, Job::Clear, 2, &cfg);
    mark(&mut s, Job::Plant, 10, &cfg);
    for _ in 0..12 {
        steps(&mut s, &cfg, a_day(&cfg) / 7);
        let mut b = reloaded(&s, &cfg);
        assert_eq!(b.land, s.land);
        assert_eq!(b.hash(), s.hash());
        let mut a = s.clone();
        for _ in 0..600 {
            a.step(&cfg);
            b.step(&cfg);
        }
        assert_eq!(a.hash(), b.hash(), "tick {}", s.tick);
    }
}

#[test]
fn a_v21_save_opens_with_nothing_marked() {
    let cfg = quiet();
    let loaded = save::decode(V21_FIXTURE, &cfg).expect("v21 fixture must load");
    let mut s = loaded.sim;
    // Printed when the fixture was made.
    assert_eq!((s.tick, s.villagers.len()), (13_880, 9));
    // As before v25, but its brooks have fords and no bridge came by itself.
    assert_eq!(s.world.hash(), 0xE4AA_6E97_4C9B_61C9);
    assert_eq!(s.hash(), 0x3244_3F09_FCA2_2919, "nothing shaped yet");
    assert_eq!(s.notes.entries().len(), 1);
    assert_eq!(s.land, Land::default());
    let bytes = save::encode(&s, loaded.saved_at_unix).unwrap();
    assert_eq!(bytes[4..8], save::FORMAT_VERSION.to_le_bytes());
    const { assert!(save::FORMAT_VERSION > 21) };
    assert_eq!(save::decode(&bytes, &cfg).unwrap().sim.hash(), s.hash());
    s.camp.food = 400;
    mark(&mut s, Job::Fell, 3, &cfg);
    assert!(until_done(&mut s, &cfg, 3));
}

// ------------------------------------------------------------ settings

#[test]
fn broken_land_settings_are_caught() {
    let good = quiet();
    assert!(good.validate().is_ok());
    let bad: [fn(&mut LandConfig); 5] = [
        |l| l.share = 0,
        |l| l.rock_units = 0,
        |l| l.plant_ticks = 0,
        |l| l.young_days = l.grown_days,
        |l| l.most = 0,
    ];
    for (i, f) in bad.iter().enumerate() {
        let mut c = good.clone();
        f(&mut c.land);
        assert!(c.validate().is_err(), "case {i}");
    }
}
