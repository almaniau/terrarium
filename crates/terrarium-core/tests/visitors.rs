//! Visitors (earning rework, E3): people from elsewhere come over for the day
//! to see what was placed in the town, leave a little there, and go home.

use terrarium_core::camp::chebyshev;
use terrarium_core::catalog::Sale;
use terrarium_core::gather::Kind;
use terrarium_core::overseer::{Placed, Source};
use terrarium_core::path::passable;
use terrarium_core::villager::STEP;
use terrarium_core::visitors::{Sees, VisitorsConfig};
use terrarium_core::{SimConfig, SimState, save};

const V18_FIXTURE: &[u8] = include_bytes!("fixtures/v18_seed42.sav");

/// Twenty-minute days on which nobody gathers and no cart comes, and a shop
/// that sells everything every day.
fn quiet() -> SimConfig {
    let mut cfg = SimConfig::embedded().unwrap().with_fast_clock();
    for k in &mut cfg.gatherings.kinds {
        k.daily_pct = 0;
    }
    cfg.trade.every_days = 10_000;
    for t in &mut cfg.catalog.things {
        if t.sale != Sale::Project {
            t.sale = Sale::Always;
        }
    }
    cfg
}

fn item(cfg: &SimConfig, key: &str) -> u16 {
    let mut all = cfg.catalog.things.iter();
    all.find(|t| t.key == key).expect("it is for sale").id
}

/// Set `key` down near the fire and level with it. Returns what it is known
/// by.
fn put(s: &mut SimState, cfg: &SimConfig, key: &str) -> u32 {
    let id = item(cfg, key);
    let (w, fire) = (s.world.width(), s.camp.tile);
    let far = |t: u32| chebyshev(w, t, fire);
    let level = |t: u32| s.world.level_at(t as usize);
    let mut near: Vec<u32> = (0..s.world.len() as u32)
        .filter(|&t| (3..20).contains(&far(t)) && level(t) == level(fire))
        .collect();
    near.sort_by_key(|&t| (far(t), t));
    let ok = near.into_iter().any(|t| s.place(id, t, 0, cfg).is_ok());
    assert!(ok, "no room for {key}");
    s.overseer.placed.last().unwrap().id
}

fn town(cfg: &SimConfig, keys: &[&str]) -> SimState {
    let mut s = SimState::new(42, cfg).unwrap();
    s.overseer.grant(20_000, &cfg.economy);
    for key in keys {
        put(&mut s, cfg, key);
    }
    s
}

fn minute(s: &SimState, cfg: &SimConfig) -> u32 {
    s.calendar(cfg).minute_of_day
}

fn earned(s: &SimState, cfg: &SimConfig) -> u32 {
    s.overseer
        .today(s.villagers.len() as u32, &cfg.economy)
        .amount(Source::Guests)
}

/// Step to the next morning, before anybody comes.
fn next_morning(s: &mut SimState, cfg: &SimConfig) {
    let day = s.calendar(cfg).day;
    while s.calendar(cfg).day == day {
        s.step(cfg);
    }
}

/// Everybody who came on the whole day from this morning on, by id, and what
/// they left.
fn a_day(s: &mut SimState, cfg: &SimConfig) -> (Vec<u32>, u32) {
    let day = s.calendar(cfg).day;
    let (mut came, mut left) = (Vec::new(), 0);
    while s.calendar(cfg).day == day {
        for v in s.visitors.here() {
            if !came.contains(&v.id) {
                came.push(v.id);
            }
        }
        left = earned(s, cfg);
        s.step(cfg);
    }
    (came, left)
}

const FIVE: [&str; 5] = ["lamp", "bench", "birdbath", "signpost", "flower_bed"];

#[test]
fn nobody_comes_to_a_town_with_nothing_to_see() {
    let cfg = quiet();
    let mut s = town(&cfg, &["dirt_path", "rail_fence"]);
    for _ in 0..3 * cfg.time.ticks_per_day {
        s.step(&cfg);
        assert!(s.visitors.here().is_empty());
    }
    assert_eq!(s.visitors, Default::default(), "nothing to save");
}

#[test]
fn each_different_thing_brings_somebody_every_day() {
    let cfg = quiet();
    let mut s = town(&cfg, &FIVE);
    next_morning(&mut s, &cfg);
    for _ in 0..3 {
        let (came, left) = a_day(&mut s, &cfg);
        assert_eq!(came.len(), 5);
        assert_eq!(left, 5 * cfg.visitors.leaves);
    }
}

#[test]
fn another_of_the_same_brings_nobody_more() {
    let cfg = quiet();
    let mut s = town(&cfg, &["lamp"]);
    let lamp = item(&cfg, "lamp");
    assert_eq!(s.visitors_a_day(&cfg), 1);
    assert_eq!(s.would_come_for(lamp, &cfg), 0);
    assert_eq!(s.would_come_for(item(&cfg, "swing"), &cfg), 1);
    assert_eq!(s.would_come_for(item(&cfg, "fountain"), &cfg), 2);
    assert_eq!(s.would_come_for(item(&cfg, "dirt_path"), &cfg), 0);
    put(&mut s, &cfg, "lamp");
    put(&mut s, &cfg, "lamp");
    assert_eq!(s.visitors_a_day(&cfg), 1);
    next_morning(&mut s, &cfg);
    let (came, left) = a_day(&mut s, &cfg);
    assert_eq!((came.len() as u32, left), (1, cfg.visitors.leaves));
}

#[test]
fn a_project_draws_nobody_until_it_is_finished_and_then_two() {
    let cfg = quiet();
    let mut s = town(&cfg, &[]);
    let id = put(&mut s, &cfg, "fountain");
    assert_eq!(s.visitors_a_day(&cfg), 0);
    s.pay_towards(id, 10_000, &cfg).unwrap();
    assert_eq!(s.visitors_a_day(&cfg), 2);
    next_morning(&mut s, &cfg);
    let (came, left) = a_day(&mut s, &cfg);
    assert_eq!((came.len() as u32, left), (2, 2 * cfg.visitors.leaves));
}

#[test]
fn something_new_is_seen_the_same_day() {
    let cfg = quiet();
    let mut s = town(&cfg, &["lamp"]);
    next_morning(&mut s, &cfg);
    while minute(&s, &cfg) < cfg.visitors.latest - 60 {
        s.step(&cfg);
    }
    let swing = put(&mut s, &cfg, "birdbath");
    for _ in 0..cfg.time.ticks_per_hour() {
        s.step(&cfg);
    }
    let mut all = s.visitors.here().iter();
    assert!(all.any(|v| v.sees == Sees::Thing(swing)));
}

#[test]
fn there_are_only_so_many_at_a_time_and_a_day() {
    let mut cfg = quiet();
    let all = [
        "flower_bed",
        "bench",
        "lamp",
        "oak",
        "pine",
        "birch",
        "signpost",
        "fruit_tree",
        "birdbath",
        "swing",
        "picnic_table",
        "fruit_stall",
        "flower_stall",
        "craft_stall",
    ];
    let mut s = town(&cfg, &all);
    let mut most = 0;
    next_morning(&mut s, &cfg);
    let day = s.calendar(&cfg).day;
    while s.calendar(&cfg).day == day {
        s.step(&cfg);
        most = most.max(s.visitors.here().len());
    }
    assert_eq!(most, cfg.visitors.most_here as usize);
    cfg.visitors.most_a_day = 6;
    assert_eq!(s.visitors_a_day(&cfg), 6);
    assert_eq!(s.would_come_for(item(&cfg, "candle_arch"), &cfg), 0);
    assert_eq!(a_day(&mut s, &cfg).0.len(), 6);
}

#[test]
fn they_come_from_out_of_town_walk_on_open_ground_and_are_home_before_night() {
    let cfg = quiet();
    let mut s = town(&cfg, &FIVE);
    next_morning(&mut s, &cfg);
    let w = s.world.width();
    let (day, c) = (s.calendar(&cfg).day, cfg.visitors.clone());
    let mut seen: Vec<(u32, (i32, i32))> = Vec::new();
    let mut looked = 0;
    while s.calendar(&cfg).day == day {
        s.step(&cfg);
        let m = minute(&s, &cfg);
        for v in s.visitors.here() {
            assert!((c.opens..c.home_by + 60).contains(&m), "at {m}");
            assert!(passable(&s.world, v.tile()), "in something");
            let at = v.fp(w, s.tick);
            match seen.iter_mut().find(|x| x.0 == v.id) {
                Some((_, was)) => {
                    let gone = (at.0 - was.0).abs() + (at.1 - was.1).abs();
                    assert!(gone <= (STEP / 3) as i32, "jumped {gone}");
                    *was = at;
                }
                None => {
                    let far = chebyshev(w, v.tile(), s.camp.tile);
                    assert!((c.from.0..=c.from.1).contains(&far), "from {far}");
                    seen.push((v.id, at));
                }
            }
            if let Some(t) = v.looks_at(&s, &cfg) {
                assert!(!v.moving() && chebyshev(w, t, v.tile()) <= 4);
                looked += 1;
            }
        }
    }
    assert!(seen.len() == 5 && looked > 0);
    assert!(s.visitors.here().is_empty());
}

#[test]
fn what_they_leave_is_left_where_they_came_to_look() {
    let cfg = quiet();
    let mut s = town(&cfg, &["lamp"]);
    let lamp = s.overseer.placed[0].id;
    next_morning(&mut s, &cfg);
    while s.visitors.here().is_empty() {
        s.step(&cfg);
    }
    let before = s.overseer.sprigs();
    while s.visitors.here()[0].left().is_none() {
        assert_eq!(s.overseer.sprigs(), before);
        s.step(&cfg);
    }
    assert_eq!(s.overseer.sprigs(), before + cfg.visitors.leaves);
    assert_eq!(s.visitors.here()[0].left(), Some(s.tick));
    assert_eq!(s.visitors.here()[0].sees, Sees::Thing(lamp));
}

#[test]
fn if_it_is_taken_away_they_go_home_and_leave_nothing() {
    let cfg = quiet();
    let mut s = town(&cfg, &["lamp"]);
    let lamp = s.overseer.placed[0].id;
    next_morning(&mut s, &cfg);
    while s.visitors.here().is_empty() {
        s.step(&cfg);
    }
    s.take_away(lamp, &cfg).unwrap();
    for _ in 0..2 * cfg.time.ticks_per_hour() {
        s.step(&cfg);
    }
    assert!(s.visitors.here().is_empty());
    assert_eq!(earned(&s, &cfg), 0);
}

#[test]
fn something_set_down_in_their_way_is_walked_around() {
    let cfg = quiet();
    let mut s = town(&cfg, &["lamp"]);
    next_morning(&mut s, &cfg);
    while s.visitors.here().is_empty() {
        s.step(&cfg);
    }
    // A fence on the way they are going.
    let fence = item(&cfg, "rail_fence");
    let way = s.visitors.here()[0].way().to_vec();
    let ok = way[2..way.len() - 3]
        .iter()
        .any(|&t| s.place(fence, t, 0, &cfg).is_ok());
    assert!(ok, "nowhere to put it");
    while s
        .visitors
        .here()
        .first()
        .is_some_and(|v| v.left().is_none())
    {
        s.step(&cfg);
        for v in s.visitors.here() {
            assert!(passable(&s.world, v.tile()));
        }
    }
    assert_eq!(earned(&s, &cfg), cfg.visitors.leaves);
}

#[test]
fn an_evening_of_theirs_brings_more_and_they_stay_until_it_is_over() {
    let cfg = quiet();
    let mut s = town(&cfg, &["lamp"]);
    for _ in 0..3 * cfg.time.ticks_per_day {
        s.step(&cfg);
    }
    s.book(Kind::PuppetShow, &cfg).unwrap();
    while s.gather.now().is_none() {
        s.step(&cfg);
    }
    let before = earned(&s, &cfg);
    let mut most = 0;
    while s.gather.now().is_some() {
        s.step(&cfg);
        most = most.max(s.visitors.here().len() as u32);
        let mut all = s.visitors.here().iter();
        assert!(all.all(|v| v.sees == Sees::Fair));
    }
    assert_eq!(most, cfg.visitors.fair);
    assert_eq!(
        earned(&s, &cfg) - before,
        cfg.visitors.fair * cfg.visitors.leaves
    );
    for _ in 0..2 * cfg.time.ticks_per_hour() {
        s.step(&cfg);
    }
    assert!(s.visitors.here().is_empty(), "home again");
}

#[test]
fn at_the_market_they_stand_here_and_there_and_not_in_a_row() {
    let mut cfg = quiet();
    let market = SimConfig::embedded().unwrap().gatherings;
    cfg.gatherings.kinds = market.kinds;
    cfg.gatherings
        .kinds
        .iter_mut()
        .filter(|k| k.kind != Kind::Market)
        .for_each(|k| k.daily_pct = 0);
    let mut s = town(&cfg, &["fruit_stall", "flower_stall", "craft_stall"]);
    let on = |s: &SimState| s.gather.now().is_some_and(|g| g.kind == Kind::Market);
    let mut markets = 0;
    for _ in 0..3 {
        for _ in 0..15 * cfg.time.ticks_per_day {
            if on(&s) {
                break;
            }
            s.step(&cfg);
        }
        assert!(on(&s), "no market");
        let mut spots: Vec<(u32, u32)> = Vec::new();
        while on(&s) {
            for v in s.visitors.here() {
                let at = (v.id, v.tile());
                if v.sees == Sees::Fair && !v.moving() && !spots.contains(&at) {
                    spots.push(at);
                }
            }
            s.step(&cfg);
        }
        markets += 1;
        let w = s.world.width();
        for (i, a) in spots.iter().enumerate() {
            let near = |b: &&(u32, u32)| a.0 != b.0 && chebyshev(w, a.1, b.1) < 2;
            assert_eq!(spots[..i].iter().find(near), None, "{a:?} in {spots:?}");
        }
        assert!(spots.len() >= 3, "{spots:?}");
    }
    assert_eq!(markets, 3);
}

#[test]
fn what_nobody_can_get_to_keeps_nobody_else_away() {
    let cfg = quiet();
    let mut s = town(&cfg, &["lamp", "bench", "birdbath", "signpost"]);
    // Two more, out at sea.
    let (w, h) = (s.world.width(), s.world.height());
    let sea = |t: u32| {
        let near = |n: u32| (n % w) as i32 - (t % w) as i32;
        (0..11).all(|dy| {
            let row = t + dy * w - 5 * w;
            (0..11).all(|dx| near(row + dx - 5).abs() <= 5 && !passable(&s.world, row + dx - 5))
        })
    };
    let far = (6 * w + 6..(h - 7) * w).step_by(17).find(|&t| sea(t));
    let first = s.overseer.placed[0].clone();
    for (id, key) in [(900, "swing"), (901, "picnic_table")] {
        s.overseer.placed.push(Placed {
            id,
            item: item(&cfg, key),
            tile: far.expect("there is a sea"),
            ..first.clone()
        });
    }
    for _ in 0..4 {
        next_morning(&mut s, &cfg);
        assert_eq!(a_day(&mut s, &cfg).0.len(), 4);
    }
}

#[test]
fn a_town_with_much_to_see_is_seen_all_of_every_day() {
    let cfg = quiet();
    let all = [
        "flower_bed",
        "bench",
        "lamp",
        "oak",
        "pine",
        "birch",
        "signpost",
        "fruit_tree",
        "birdbath",
        "swing",
        "picnic_table",
        "fruit_stall",
        "flower_stall",
        "craft_stall",
        "candle_arch",
    ];
    let mut s = town(&cfg, &all);
    next_morning(&mut s, &cfg);
    let days: Vec<usize> = (0..4).map(|_| a_day(&mut s, &cfg).0.len()).collect();
    // Now and then somebody turns back before they are there.
    assert!(days.iter().all(|&n| (14..=15).contains(&n)), "{days:?}");
    assert!(days.iter().sum::<usize>() >= 58, "{days:?}");
}

#[test]
fn villagers_do_not_mind_them() {
    let cfg = quiet();
    let mut none = cfg.clone();
    none.visitors.sights.clear();
    let mut with = town(&cfg, &FIVE);
    let mut without = with.clone();
    for _ in 0..3 * cfg.time.ticks_per_day {
        with.step(&cfg);
        without.step(&none);
    }
    assert!(with.overseer.sprigs() > without.overseer.sprigs());
    assert_eq!(with.villagers, without.villagers);
    assert_eq!(with.world.hash(), without.world.hash());
}

#[test]
fn time_away_pays_what_the_days_would_have() {
    let cfg = quiet();
    let mut s = town(&cfg, &FIVE);
    next_morning(&mut s, &cfg);
    while minute(&s, &cfg) < 13 * 60 {
        s.step(&cfg);
    }
    let day = 5 * cfg.visitors.leaves;
    let (mut total, mut before) = (0, s.overseer.sprigs());
    for _ in 0..4 {
        let gone = s.overseer.sprigs();
        s.quiet_day(&cfg);
        let page = s.overseer.today(s.villagers.len() as u32, &cfg.economy);
        total += page.amount(Source::Guests);
        assert!(s.overseer.sprigs() >= gone + day);
        before = before.max(gone);
    }
    // Those who were there when time stood still leave theirs too.
    assert!((4 * day..=5 * day).contains(&total), "{total}");
    // And who came on those days does not come again on the last of them.
    let now = earned(&s, &cfg);
    let (came, left) = a_day(&mut s, &cfg);
    assert!(came.len() < 5, "{} came again", came.len());
    assert_eq!(left - now, came.len() as u32 * cfg.visitors.leaves);
}

#[test]
fn a_visit_goes_on_after_a_save() {
    let cfg = quiet();
    let mut s = town(&cfg, &FIVE);
    next_morning(&mut s, &cfg);
    while s.visitors.here().len() < 2 {
        s.step(&cfg);
    }
    let bytes = save::encode(&s, 0).unwrap();
    let mut again = save::decode(&bytes, &cfg).unwrap().sim;
    assert_eq!(again.visitors, s.visitors);
    assert_eq!(again.hash(), s.hash());
    for _ in 0..cfg.time.ticks_per_day {
        s.step(&cfg);
        again.step(&cfg);
    }
    assert_eq!(again.hash(), s.hash());
}

#[test]
fn a_v18_save_opens_as_it_was_and_visitors_come_to_it() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let loaded = save::decode(V18_FIXTURE, &cfg).expect("v18 fixture must load");
    let mut s = loaded.sim;
    assert_eq!((s.tick, s.villagers.len()), (12_963, 8));
    // As before v25, but its brooks have fords and no bridge came by itself.
    assert_eq!(s.world.hash(), 0x4403_FA9B_F29C_9C2A);
    assert_eq!(s.hash(), 0x9517_342B_6D4A_DB3A, "no visitors yet");
    assert_eq!(s.overseer.sprigs(), 5142);
    assert_eq!(s.trade.visit().map(|v| v.loaded()), Some(4));
    let bytes = save::encode(&s, loaded.saved_at_unix).unwrap();
    assert_eq!(bytes[4..8], save::FORMAT_VERSION.to_le_bytes());
    assert_eq!(save::decode(&bytes, &cfg).unwrap().sim.hash(), s.hash());
    // A lamp, a bench, and a birdbath.
    assert_eq!(s.visitors_a_day(&cfg), 3);
    next_morning(&mut s, &cfg);
    assert_eq!(a_day(&mut s, &cfg).0.len(), 3);
}

#[test]
fn nothing_pays_for_itself_in_under_two_weeks() {
    let cfg = SimConfig::embedded().unwrap();
    for d in &cfg.visitors.sights {
        let mut all = cfg.catalog.things.iter();
        let thing = all.find(|t| t.key == d.thing).unwrap();
        let days = thing.price / (d.draws * cfg.visitors.leaves);
        assert!(days >= 14, "{} in {days} days", d.thing);
    }
}

#[test]
fn broken_settings_are_refused() {
    let cfg = quiet();
    let good = cfg.visitors.clone();
    assert!(good.validate(&cfg.catalog).is_ok());
    for spoil in [
        (|c| c.latest = c.opens - 1) as fn(&mut VisitorsConfig),
        |c| c.home_by = c.latest,
        |c| c.home_by = 24 * 60,
        |c| c.stay = (90, 80),
        |c| c.look = (0, 5),
        |c| c.from = (3, 30),
        |c| c.from = (30, 20),
        |c| c.most_here = 0,
        |c| c.sights[0].thing = "a dragon".into(),
        |c| c.sights[0].draws = 0,
        |c| c.sights[1].thing = c.sights[0].thing.clone(),
    ] {
        let mut c = good.clone();
        spoil(&mut c);
        assert!(c.validate(&cfg.catalog).is_err());
    }
}
