//! Field notes (L1): what is about around the town and when, who draws it,
//! what the player circles, and the book it all goes into.

use std::collections::BTreeSet;

use terrarium_core::ai::{Action, Stage};
use terrarium_core::away::CatchUp;
use terrarium_core::camp::chebyshev;
use terrarium_core::catalog::Sale;
use terrarium_core::chronicle::Event;
use terrarium_core::notes::{Habitat, Notes, NotesConfig, Page, SPECIES, Species};
use terrarium_core::time::{Hemisphere, Season, WorldClock, days_from_civil};
use terrarium_core::villager::NeedKind;
use terrarium_core::{SimConfig, SimState, Terrain, save};

const V20_FIXTURE: &[u8] = include_bytes!("fixtures/v20_seed42.sav");

/// What winter has, now that N1 is here.
const WINTER: [Species; 11] = [
    Species::Robin,
    Species::Bluebird,
    Species::Goldfinch,
    Species::Carp,
    Species::Heron,
    Species::Squirrel,
    Species::Woodpecker,
    Species::Fox,
    Species::SnowHare,
    Species::Owl,
    Species::NorthernLights,
];
/// Those of the warm months that came with N2.
const WARM: [Species; 5] = [
    Species::Frog,
    Species::Hedgehog,
    Species::Snail,
    Species::Moth,
    Species::Bat,
];

fn fast() -> SimConfig {
    SimConfig::embedded().unwrap().with_fast_clock()
}

/// Days on which the town needs nothing and nobody gathers.
fn quiet() -> SimConfig {
    let mut cfg = fast();
    for d in &mut cfg.troubles.needs {
        d.daily_pct = 0;
    }
    for k in &mut cfg.gatherings.kinds {
        k.daily_pct = 0;
    }
    cfg
}

/// A town begun in `month` of 2026, lived in for `days`.
fn town(seed: u64, month: u32, days: u32, cfg: &SimConfig) -> SimState {
    let mut s = SimState::new(seed, cfg).unwrap();
    let unix = days_from_civil(2026, month, 2) * 86_400 + 8 * 3600;
    s.clock = WorldClock::starting_at(unix, 0, Hemisphere::North);
    steps(&mut s, cfg, days * cfg.time.ticks_per_day);
    s
}

fn steps(s: &mut SimState, cfg: &SimConfig, n: u32) {
    for _ in 0..n {
        s.step(cfg);
    }
}

fn stand_id(cfg: &SimConfig) -> u16 {
    let mut all = cfg.catalog.things.iter();
    all.find(|t| t.key == "book_stand").unwrap().id
}

fn give_stand(s: &mut SimState, cfg: &SimConfig) -> u32 {
    s.overseer.grant(5_000, &cfg.economy);
    let (w, camp) = (s.world.width(), s.camp.tile);
    let level = |t: u32| s.world.level_at(t as usize);
    let near = |t: &u32| (3..20).contains(&chebyshev(w, *t, camp)) && level(*t) == level(camp);
    let mut spots: Vec<u32> = (0..s.world.len() as u32).filter(near).collect();
    // Close by, and not in some pocket of the woods.
    spots.sort_by_key(|&t| (chebyshev(w, t, camp), t));
    let put = spots
        .into_iter()
        .find_map(|t| s.place(stand_id(cfg), t, 0, cfg).ok());
    put.expect("room for a book stand")
}

/// A town in `month` with a stand and enough to eat.
fn with_stand(seed: u64, month: u32, cfg: &SimConfig) -> SimState {
    let mut s = town(seed, month, 2, cfg);
    give_stand(&mut s, cfg);
    s
}

fn drawn(s: &SimState) -> Vec<Species> {
    s.notes.entries().iter().map(|e| e.species).collect()
}

/// Until `n` are in the book, for at most `days`.
fn until_drawn(s: &mut SimState, cfg: &SimConfig, n: usize, days: u32) -> bool {
    for _ in 0..days * cfg.time.ticks_per_day {
        if s.notes.entries().len() >= n {
            return true;
        }
        s.step(cfg);
    }
    false
}

// ------------------------------------------------------------ the book

#[test]
fn the_book_has_four_pages_with_everything_once() {
    let cfg = fast();
    let on = |p: Page| {
        let all = SPECIES.iter();
        all.filter(|&&s| cfg.notes.def(s).page == p).count()
    };
    let pages = [Page::Meadow, Page::Water, Page::Woods, Page::Night];
    assert_eq!(pages.map(on), [7, 6, 6, 5]);
    let names: BTreeSet<&str> = SPECIES
        .iter()
        .map(|&s| cfg.notes.def(s).name.as_str())
        .collect();
    assert_eq!(names.len(), 24, "no two are called the same");
    let winter: Vec<Species> = SPECIES
        .into_iter()
        .filter(|&s| cfg.notes.def(s).seasons.contains(&Season::Winter))
        .collect();
    assert_eq!(winter, WINTER);
}

#[test]
fn what_makes_no_sense_is_refused() {
    let ok = fast().notes;
    assert_eq!(ok.validate(&fast().catalog), Ok(()));
    let bad = |change: fn(&mut NotesConfig)| {
        let mut c = fast().notes;
        change(&mut c);
        assert!(c.validate(&fast().catalog).is_err());
    };
    bad(|c| drop(c.species.pop()));
    bad(|c| c.species[0].species = Species::Bat);
    bad(|c| c.species[3].pct = 101);
    bad(|c| c.species[3].stays = 0);
    bad(|c| c.species[3].hours = (900, 900));
    bad(|c| c.species[3].hours = (900, 900 + 1441));
    bad(|c| c.species[3].seasons.clear());
    bad(|c| c.stand = "nothing".into());
    bad(|c| c.lamp = "nothing".into());
    bad(|c| c.showers.lasts = (0, 60));
    bad(|c| c.showers.lasts = (90, 60));
    bad(|c| c.showers.hours = (480, 540));
    bad(|c| c.showers.hours = (1300, 1500));
    bad(|c| c.draw_ticks = 0);
    bad(|c| c.quiet_pct = 101);
}

// ------------------------------------------------------------ what is about

/// A day and a half of looking at everything that is about.
fn look(s: &mut SimState, cfg: &SimConfig, days: u32) -> BTreeSet<Species> {
    let mut seen = BTreeSet::new();
    for _ in 0..days * cfg.time.ticks_per_day {
        s.step(cfg);
        let cal = s.calendar(cfg);
        for x in s.notes.about() {
            let d = cfg.notes.def(x.species);
            seen.insert(x.species);
            if d.rain {
                assert!(s.showering(cfg), "{:?} on a dry hour", x.species);
            }
            assert!(d.seasons.contains(&cal.season), "{:?}", x.species);
            let (from, to) = d.hours;
            let m = cal.minute_of_day;
            let on = (from..=to + 1).contains(&m) || (from..=to + 1).contains(&(m + 1440));
            assert!(on, "{:?} at minute {m}", x.species);
            let t = x.tile as usize;
            assert!(s.world.is_known(t));
            let wet = s.world.terrain_at(t).is_water();
            match d.land {
                Habitat::Shore | Habitat::Water => assert!(wet),
                Habitat::Sand => assert_eq!(s.world.terrain_at(t), Terrain::Sand),
                Habitat::Tree => assert_eq!(s.world.terrain_at(t), Terrain::Forest),
                Habitat::Grass | Habitat::Edge | Habitat::Sky | Habitat::Lamp => assert!(!wet),
            }
        }
        let kinds: BTreeSet<Species> = s.notes.about().iter().map(|x| x.species).collect();
        assert_eq!(kinds.len(), s.notes.about().len(), "one of each at a time");
    }
    seen
}

#[test]
fn everything_winter_has_comes_by_whether_or_not_there_is_a_book() {
    let cfg = quiet();
    let mut seen = BTreeSet::new();
    for seed in [42, 7] {
        let mut s = town(seed, 1, 2, &cfg);
        seen.extend(look(&mut s, &cfg, 16));
        assert!(s.notes.entries().is_empty(), "nobody draws without a stand");
    }
    assert_eq!(seen, WINTER.into_iter().collect());
}

#[test]
fn summer_has_its_own() {
    let cfg = quiet();
    let mut s = town(42, 7, 2, &cfg);
    let seen = look(&mut s, &cfg, 12);
    let warm = SPECIES.into_iter().filter(|&x| {
        let d = cfg.notes.def(x);
        d.seasons.contains(&Season::Summer)
    });
    assert_eq!(seen, warm.collect());
    assert!(!seen.contains(&Species::SnowHare));
}

/// The day of every shower in a year from January 2, and its minutes.
fn showers(seed: u64, cfg: &SimConfig) -> Vec<(i64, Season, (u32, u32))> {
    let first = days_from_civil(2026, 1, 2);
    let mut s = SimState::new(seed, cfg).unwrap();
    let on = |day: i64| {
        let unix = (first + day) * 86_400 + 12 * 3600;
        s.clock = WorldClock::starting_at(unix, 0, Hemisphere::North);
        let (cal, today) = (s.calendar(cfg), s.shower_today(cfg));
        today.map(|minutes| (day, cal.season, minutes))
    };
    (0..365).filter_map(on).collect()
}

#[test]
fn it_showers_one_day_in_three_and_never_in_winter() {
    let cfg = fast();
    let mut years = BTreeSet::new();
    for seed in 0..24 {
        let all = showers(seed, &cfg);
        assert_eq!(all, showers(seed, &cfg), "always the same");
        assert!((88..=95).contains(&all.len()), "{seed}: {}", all.len());
        for (_, season, (from, to)) in &all {
            assert_ne!(*season, Season::Winter);
            assert!((120..=180).contains(&(to - from)), "{from} to {to}");
            assert!(*from >= 480 && *to <= 1140, "{from} to {to}");
        }
        let gaps = all.windows(2).map(|d| d[1].0 - d[0].0);
        assert!(gaps.clone().all(|g| (2..=4).contains(&g)), "{seed}");
        assert!(
            gaps.collect::<BTreeSet<_>>().len() == 3,
            "not like clockwork"
        );
        years.insert(all.iter().map(|d| d.0).collect::<Vec<_>>());
    }
    assert!(years.len() > 20, "each town has its own");
}

#[test]
fn a_shower_is_only_to_look_at() {
    let cfg = quiet();
    let mut dry = cfg.clone();
    dry.notes.showers.seasons.clear();
    let run = |cfg: &SimConfig| {
        let mut s = town(42, 5, 6, cfg);
        s.notes = Notes::default();
        s.hash()
    };
    assert_eq!(run(&cfg), run(&dry));
}

#[test]
fn moths_are_at_a_lamp_where_there_is_one() {
    let cfg = quiet();
    for lit in [true, false] {
        let mut s = town(42, 7, 1, &cfg);
        s.overseer.grant(5_000, &cfg.economy);
        let (w, camp) = (s.world.width(), s.camp.tile);
        let lamp = cfg.catalog.things.iter().find(|t| t.key == "lamp").unwrap();
        let mut at = None;
        if lit {
            let far = |t: &u32| chebyshev(w, *t, camp);
            let all = 0..s.world.len() as u32;
            let mut near: Vec<u32> = all.filter(|t| (3..20).contains(&far(t))).collect();
            near.sort_by_key(|t| (far(t), *t));
            let mut near = near.into_iter();
            at = near.find(|&t| s.place(lamp.id, t, 0, &cfg).is_ok());
            assert!(at.is_some(), "room for a lamp");
        }
        let mut nights = 0;
        for _ in 0..3 * cfg.time.ticks_per_day {
            s.step(&cfg);
            let Some(m) = s.notes.sight(Species::Moth) else {
                continue;
            };
            nights += 1;
            match at {
                Some(lamp) => assert_eq!(chebyshev(w, m.tile, lamp), 1, "right by it"),
                None => assert_eq!(s.world.terrain_at(m.tile as usize), Terrain::Grass),
            }
        }
        assert!(nights > 0, "lamp: {lit}");
    }
}

#[test]
fn rare_ones_are_rare_and_the_others_are_not() {
    let cfg = quiet();
    let mut s = town(11, 1, 2, &cfg);
    let days = 24;
    let mut on = std::collections::BTreeMap::new();
    for _ in 0..days * cfg.time.ticks_per_day {
        s.step(&cfg);
        let day = s.calendar(&cfg).day;
        for x in s.notes.about() {
            on.entry(x.species)
                .or_insert_with(BTreeSet::new)
                .insert(day);
        }
    }
    let n = |x: Species| on.get(&x).map_or(0, BTreeSet::len);
    assert!(n(Species::Robin) >= 23 && n(Species::Squirrel) >= 23);
    assert!((1..=12).contains(&n(Species::NorthernLights)), "{on:?}");
    assert!((3..=17).contains(&n(Species::Heron)), "{on:?}");
    assert!((2..=15).contains(&n(Species::Fox)), "{on:?}");
}

#[test]
fn what_is_about_is_the_same_on_every_computer() {
    let cfg = quiet();
    let run = || {
        let mut s = town(5, 1, 1, &cfg);
        let mut all = Vec::new();
        for _ in 0..2 * cfg.time.ticks_per_day {
            s.step(&cfg);
            all.push(s.notes.about().to_vec());
        }
        (all, s.hash())
    };
    assert_eq!(run(), run());
}

// ------------------------------------------------------------ the stand

#[test]
fn the_stand_is_always_in_the_shop_for_120() {
    let cfg = fast();
    let mut all = cfg.catalog.things.iter();
    let t = all.find(|t| t.key == "book_stand").unwrap();
    assert_eq!((t.price, t.sale, t.size), (120, Sale::Always, (1, 1)));
    let mut s = town(42, 1, 1, &cfg);
    assert!(!s.has_book(&cfg));
    assert_eq!(s.would_come_for(t.id, &cfg), 1, "it brings somebody a day");
    let id = give_stand(&mut s, &cfg);
    assert!(s.has_book(&cfg));
    s.take_away(id, &cfg).unwrap();
    assert!(!s.has_book(&cfg));
}

#[test]
fn a_town_without_a_stand_lives_as_it_did() {
    let cfg = quiet();
    let mut far = cfg.clone();
    // Nothing else about the notes matters without one.
    (far.notes.outing_pct, far.notes.notice) = (100, 200);
    let run = |cfg: &SimConfig| {
        let mut s = town(42, 1, 4, cfg);
        s.notes = Notes::default();
        s.hash()
    };
    assert_eq!(run(&cfg), run(&far));
}

// ------------------------------------------------------------ drawing

#[test]
fn somebody_goes_up_to_it_draws_it_and_it_is_in_the_book() {
    let cfg = quiet();
    let mut s = with_stand(42, 1, &cfg);
    let mut at_it = None;
    for _ in 0..6 * cfg.time.ticks_per_day {
        s.step(&cfg);
        if !s.notes.entries().is_empty() {
            break;
        }
        let Some(a) = s.notes.artist() else { continue };
        let v = s.villager(a.villager).unwrap();
        assert_eq!(v.task.action, Action::Sketch);
        assert!(!v.is_child(s.tick, &cfg) && v.carrying.is_none());
        if v.task.stage != Stage::Work {
            continue;
        }
        let what = s.notes.sight(a.species).expect("it stays to be drawn");
        let far = chebyshev(s.world.width(), v.tile, what.tile);
        assert!((1..=3).contains(&far), "{far} tiles off");
        at_it = Some((a, v.name.clone()));
    }
    let (a, name) = at_it.expect("somebody drew");
    let e = s.notes.entries().first().expect("and it is in the book");
    assert_eq!(
        (e.species, e.villager, &e.name),
        (a.species, a.villager, &name)
    );
    assert_eq!(e.soul, s.soul(a.villager));
    assert_eq!(e.day, s.calendar(&cfg).day);
    assert_eq!(s.notes.entry(a.species), Some(e));
    let told = s.chronicle.entries().any(|x| {
        matches!(&x.event, Event::Drew { name: n, species, .. }
            if *n == name && *species == a.species)
    });
    assert!(told);
}

#[test]
fn left_to_themselves_they_draw_one_every_few_days_and_none_twice() {
    let cfg = quiet();
    for seed in [42, 7, 64] {
        let mut s = with_stand(seed, 1, &cfg);
        steps(&mut s, &cfg, 14 * cfg.time.ticks_per_day);
        let all = s.notes.entries();
        // At most one every other day, and the fifteenth has begun.
        assert!((3..=8).contains(&all.len()), "{seed}: {:?}", drawn(&s));
        let days: Vec<i64> = all.iter().map(|e| e.day).collect();
        let rest = i64::from(cfg.notes.rest_days);
        assert!(days.windows(2).all(|d| d[1] - d[0] >= rest), "{days:?}");
        let kinds: BTreeSet<Species> = drawn(&s).into_iter().collect();
        assert_eq!(kinds.len(), all.len());
    }
}

#[test]
fn only_one_draws_at_a_time() {
    let cfg = quiet();
    let mut s = with_stand(7, 1, &cfg);
    s.circle(Some(Species::Robin), &cfg);
    for _ in 0..5 * cfg.time.ticks_per_day {
        s.step(&cfg);
        let all = s.villagers.iter();
        let n = all.filter(|v| v.task.action == Action::Sketch).count();
        assert!(n <= 1);
        assert_eq!(n == 1, s.notes.artist().is_some());
    }
}

#[test]
fn nobody_hungry_goes_drawing() {
    let cfg = quiet();
    let mut s = with_stand(42, 1, &cfg);
    s.circle(Some(Species::Robin), &cfg);
    for _ in 0..2 * cfg.time.ticks_per_day {
        for v in &mut s.villagers {
            v.needs[NeedKind::Food as usize] = 200_000;
        }
        s.camp.food = 0;
        s.step(&cfg);
        assert!(s.notes.artist().is_none());
    }
}

// ------------------------------------------------------------ circling

#[test]
fn what_is_circled_is_looked_for_and_drawn_within_three_days() {
    let cfg = quiet();
    let mut quick = 0;
    let mut all = 0;
    for seed in [42, 7, 64] {
        for what in WINTER {
            let mut s = with_stand(seed, 1, &cfg);
            assert!(s.circle(Some(what), &cfg));
            assert_eq!(s.notes.wanted(), Some(what));
            for _ in 0..3 * cfg.time.ticks_per_day {
                s.step(&cfg);
                if s.notes.entry(what).is_some() {
                    assert_eq!(s.notes.wanted(), None, "done looking");
                    quick += 1;
                    break;
                }
            }
            all += 1;
        }
    }
    assert!(quick * 10 >= all * 9, "{quick} of {all}");
}

#[test]
fn those_of_the_warm_months_are_drawn_within_five_days() {
    let cfg = quiet();
    let (mut quick, mut all) = (0, 0);
    for seed in [42, 7, 64] {
        for what in WARM {
            let mut s = with_stand(seed, 5, &cfg);
            assert!(s.circle(Some(what), &cfg));
            for _ in 0..5 * cfg.time.ticks_per_day {
                s.step(&cfg);
                if s.notes.entry(what).is_some() {
                    quick += 1;
                    break;
                }
            }
            all += 1;
        }
    }
    assert!(quick * 10 >= all * 9, "{quick} of {all}");
}

#[test]
fn a_finished_page_brings_one_more_visitor_a_day() {
    let cfg = quiet();
    let mut s = with_stand(42, 5, &cfg);
    let stand = stand_id(&cfg);
    assert_eq!(s.visitors_a_day(&cfg), 1);
    let on = |p: Page| {
        let all = SPECIES.into_iter();
        all.filter(move |&x| fast().notes.def(x).page == p)
    };
    for what in on(Page::Water) {
        assert!(!s.notes.finished(Page::Water, &cfg.notes));
        assert_eq!(s.visitors_a_day(&cfg), 1, "not before all are in");
        s.circle(Some(what), &cfg);
        let mut days = 0;
        while s.notes.entry(what).is_none() {
            s.quiet_day(&cfg);
            days += 1;
            assert!(days < 40, "{what:?} never comes on quiet days");
        }
    }
    assert!(s.notes.finished(Page::Water, &cfg.notes));
    assert!(!s.notes.finished(Page::Night, &cfg.notes));
    assert_eq!(s.visitors_a_day(&cfg), 2);

    // They really come, each on their own, to look at the book.
    let day = s.calendar(&cfg).day;
    while s.calendar(&cfg).day == day {
        s.step(&cfg);
    }
    let mut came = BTreeSet::new();
    let id = s.overseer.placed.last().unwrap().id;
    while s.calendar(&cfg).day == day + 1 {
        for v in s.visitors.here() {
            assert_eq!(v.sees, terrarium_core::visitors::Sees::Thing(id));
            came.insert(v.id);
        }
        s.step(&cfg);
    }
    assert_eq!(came.len(), 2);

    // And the stand says so in the shop, should it be put away.
    s.take_away(id, &cfg).unwrap();
    assert_eq!(s.visitors_a_day(&cfg), 0);
    assert_eq!(s.would_come_for(stand, &cfg), 2);
}

#[test]
fn the_player_can_change_their_mind() {
    let cfg = quiet();
    let mut s = town(42, 1, 2, &cfg);
    assert!(!s.circle(Some(Species::Fox), &cfg), "there is no book yet");
    give_stand(&mut s, &cfg);
    assert!(s.circle(Some(Species::Fox), &cfg));
    assert!(s.circle(Some(Species::Heron), &cfg));
    assert_eq!(s.notes.wanted(), Some(Species::Heron));
    assert!(s.circle(None, &cfg));
    assert_eq!(s.notes.wanted(), None);
    assert!(until_drawn(&mut s, &cfg, 1, 6));
    let done = drawn(&s)[0];
    assert!(!s.circle(Some(done), &cfg), "it is in the book already");
}

#[test]
fn what_is_out_of_season_waits_and_the_others_are_drawn_meanwhile() {
    let cfg = quiet();
    for what in [Species::RoseButterfly, Species::Frog] {
        let mut s = with_stand(42, 1, &cfg);
        assert!(s.circle(Some(what), &cfg));
        assert!(until_drawn(&mut s, &cfg, 2, 10));
        assert_eq!(s.notes.wanted(), Some(what), "still wanted");
    }
}

#[test]
fn it_goes_away_when_its_place_is_built_on() {
    let cfg = quiet();
    let mut s = town(43, 1, 2, &cfg);
    s.overseer.grant(5_000, &cfg.economy);
    let robin = loop {
        s.step(&cfg);
        if let Some(x) = s.notes.sight(Species::Robin) {
            break *x;
        }
    };
    let oak = cfg.catalog.things.iter().find(|t| t.key == "oak").unwrap();
    s.place(oak.id, robin.tile, 0, &cfg).unwrap();
    s.step(&cfg);
    assert_eq!(s.notes.sight(Species::Robin), None);
}

// ------------------------------------------------------------ time away

#[test]
fn the_book_fills_on_quiet_days_too() {
    let cfg = fast();
    let mut s = with_stand(42, 1, &cfg);
    s.circle(Some(Species::Carp), &cfg);
    for _ in 0..12 {
        s.quiet_day(&cfg);
        assert!(s.notes.about().is_empty() && s.notes.artist().is_none());
    }
    let all = drawn(&s);
    assert!(all.contains(&Species::Carp) && s.notes.wanted().is_none());
    assert!((3..=7).contains(&all.len()), "{all:?}");
    assert!(all.iter().all(|x| WINTER.contains(x)), "{all:?}");
    let mut bare = town(42, 1, 1, &cfg);
    for _ in 0..6 {
        bare.quiet_day(&cfg);
    }
    assert!(bare.notes.entries().is_empty());
}

#[test]
fn catching_up_draws_the_same_in_any_pieces() {
    let cfg = fast();
    let run = |piece: u64| {
        let mut s = with_stand(7, 1, &cfg);
        let back = s.tick + 5 * u64::from(cfg.time.ticks_per_day);
        let mut c = CatchUp::begin(&mut s, back, &cfg).unwrap();
        while !c.done() {
            c.run(&mut s, &cfg, piece);
        }
        (drawn(&s), s.hash())
    };
    assert_eq!(run(500), run(7_000));
}

// ------------------------------------------------------------ saves

#[test]
fn a_drawing_goes_on_after_a_save() {
    let cfg = quiet();
    let mut s = with_stand(42, 1, &cfg);
    s.circle(Some(Species::Robin), &cfg);
    let at_it = |s: &SimState| {
        let who = s.notes.artist().and_then(|a| s.villager(a.villager));
        who.is_some_and(|v| v.task.stage == Stage::Work)
    };
    while !at_it(&s) {
        s.step(&cfg);
    }
    let bytes = save::encode(&s, 0).unwrap();
    let mut again = save::decode(&bytes, &cfg).unwrap().sim;
    assert_eq!((again.hash(), &again.notes), (s.hash(), &s.notes));
    for _ in 0..3 * cfg.time.ticks_per_day {
        s.step(&cfg);
        again.step(&cfg);
    }
    assert_eq!(again.hash(), s.hash());
    assert!(s.notes.entry(Species::Robin).is_some());
}

#[test]
fn a_v20_save_opens_as_it_was_with_an_empty_book() {
    let cfg = fast();
    let loaded = save::decode(V20_FIXTURE, &cfg).expect("v20 fixture must load");
    let mut s = loaded.sim;
    // Printed by examples/write_fixture.rs when the fixture was made.
    assert_eq!((s.tick, s.villagers.len()), (13_736, 9));
    // As before v25, but its brooks have fords and no bridge came by itself.
    assert_eq!(s.world.hash(), 0xA416_6C85_7CF5_D18B);
    assert_eq!(s.hash(), 0xBFAB_3B30_918B_0B82, "nothing noted yet");
    assert_eq!(s.overseer.sprigs(), 5_536);
    assert!(s.troubles.now().is_some(), "the fields are dry");
    assert_eq!(s.notes, Notes::default());
    let bytes = save::encode(&s, loaded.saved_at_unix).unwrap();
    assert_eq!(bytes[4..8], save::FORMAT_VERSION.to_le_bytes());
    assert_eq!(save::decode(&bytes, &cfg).unwrap().sim.hash(), s.hash());
    give_stand(&mut s, &cfg);
    assert!(until_drawn(&mut s, &cfg, 1, 6), "and it begins to fill");
}
