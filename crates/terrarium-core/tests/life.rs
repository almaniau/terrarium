//! M4a: births, partners, lineage, old age, hungry villagers leaving, and the
//! chronicle that records it all.

use terrarium_core::ai::{Action, Task};
use terrarium_core::chronicle::{Chronicle, Event};
use terrarium_core::hash::Fnv64;
use terrarium_core::life::old_age_daily_ppm;
use terrarium_core::save;
use terrarium_core::villager::{DAYS_PER_YEAR_DEFAULT, NeedKind};
use terrarium_core::{SimConfig, SimState};

const V3_FIXTURE: &[u8] = include_bytes!("fixtures/v3_seed42.sav");
const V4_FIXTURE: &[u8] = include_bytes!("fixtures/v4_seed42.sav");

fn new_sim(seed: u64) -> (SimConfig, SimState) {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let s = SimState::new(seed, &cfg).unwrap();
    (cfg, s)
}

fn steps(s: &mut SimState, cfg: &SimConfig, n: u64) {
    for _ in 0..n {
        s.step(cfg);
    }
}

/// Step until the tick before the calendar day changes.
fn to_eve(s: &mut SimState, cfg: &SimConfig) {
    while s.clock.calendar(s.tick + 1, &cfg.time).day == s.calendar(cfg).day {
        s.step(cfg);
    }
}

/// Step across the next calendar day change.
fn next_day(s: &mut SimState, cfg: &SimConfig) {
    to_eve(s, cfg);
    s.step(cfg);
}

/// Make villager `i` exactly `years` old now.
fn set_age(s: &mut SimState, i: usize, years: u32) {
    let tick = s.tick;
    let v = &mut s.villagers[i];
    v.spawn_tick = tick;
    v.age_days_at_spawn = years * DAYS_PER_YEAR_DEFAULT;
}

fn day_ticks(cfg: &SimConfig) -> u64 {
    u64::from(cfg.time.ticks_per_day)
}

fn children_of(s: &SimState, a: u32, b: u32) -> usize {
    let p = [Some(a.min(b)), Some(a.max(b))];
    s.villagers.iter().filter(|v| v.parents == p).count()
}

/// Two housed adults of childbearing age, partnered and ready, with food to
/// spare and births forced on.
fn ready_couple(seed: u64) -> (SimConfig, SimState, u32, u32) {
    let (mut cfg, mut s) = new_sim(seed);
    cfg.life.birth_daily_ppm = 1_000_000;
    steps(&mut s, &cfg, day_ticks(&cfg) * 3 / 2);
    let housed: Vec<usize> = (0..s.villagers.len())
        .filter(|&i| s.villagers[i].home.is_some())
        .take(2)
        .collect();
    assert_eq!(housed.len(), 2, "precondition: two villagers have homes");
    for &i in &housed {
        set_age(&mut s, i, 25);
        s.villagers[i].birth_ready_tick = 0;
    }
    let (a, b) = (s.villagers[housed[0]].id, s.villagers[housed[1]].id);
    s.villagers[housed[0]].partner = Some(b);
    s.villagers[housed[1]].partner = Some(a);
    s.camp.food = 500;
    (cfg, s, a, b)
}

// ---------------------------------------------------------------- aging

#[test]
fn old_age_hazard_starts_at_elder_age_and_is_certain_at_max_age() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let l = &cfg.life;
    assert_eq!(old_age_daily_ppm(l.elder_age - 1, l), 0);
    assert_eq!(old_age_daily_ppm(l.elder_age, l), l.elder_daily_ppm);
    let mut last = 0;
    for age in l.elder_age..l.max_age {
        let p = old_age_daily_ppm(age, l);
        assert!(p >= last && p < 1_000_000, "age {age}: {p}");
        last = p;
    }
    assert!(old_age_daily_ppm(l.max_age - 1, l) >= l.oldest_daily_ppm);
    assert_eq!(old_age_daily_ppm(l.max_age, l), 1_000_000);
    assert_eq!(old_age_daily_ppm(l.max_age + 10, l), 1_000_000);
}

#[test]
fn children_grow_up_at_adult_age() {
    let (cfg, mut s) = new_sim(42);
    set_age(&mut s, 0, cfg.life.adult_age - 1);
    s.villagers[0].age_days_at_spawn += DAYS_PER_YEAR_DEFAULT - 1;
    assert!(s.villagers[0].is_child(s.tick, &cfg));
    steps(&mut s, &cfg, day_ticks(&cfg));
    assert!(!s.villagers[0].is_child(s.tick, &cfg));
}

#[test]
fn children_never_gather_haul_or_build() {
    let (cfg, mut s) = new_sim(7);
    for i in 0..s.villagers.len() {
        set_age(&mut s, i, 6);
    }
    for _ in 0..day_ticks(&cfg) {
        s.step(&cfg);
        for v in &s.villagers {
            assert!(
                !matches!(
                    v.task.action,
                    Action::Forage
                        | Action::Chop
                        | Action::Quarry
                        | Action::Deliver
                        | Action::Build
                ),
                "child {} is {:?}",
                v.id,
                v.task.action
            );
        }
    }
}

// ---------------------------------------------------------------- partners

#[test]
fn chatting_builds_affinity() {
    let (cfg, mut s) = new_sim(42);
    steps(&mut s, &cfg, day_ticks(&cfg) * 3);
    let total: u32 = s
        .villagers
        .iter()
        .flat_map(|v| v.affinity.iter().map(|&(_, n)| n))
        .sum();
    assert!(total > 0, "three days without a finished chat");
}

#[test]
fn close_adults_become_partners() {
    let (cfg, mut s) = new_sim(42);
    for v in &mut s.villagers {
        v.affinity.clear();
    }
    set_age(&mut s, 0, 30);
    set_age(&mut s, 1, 30);
    let (a, b) = (s.villagers[0].id, s.villagers[1].id);
    s.villagers[0].affinity = vec![(b, cfg.life.partner_chats)];
    next_day(&mut s, &cfg);
    assert_eq!(s.villager(a).unwrap().partner, Some(b));
    assert_eq!(s.villager(b).unwrap().partner, Some(a));
    assert!(
        s.chronicle
            .entries()
            .any(|e| matches!(&e.event, Event::Partnered { .. })),
        "partnership not chronicled"
    );
}

// ---------------------------------------------------------------- births

/// Everybody has a partner or is a child, but for villagers 0 and 1: two
/// adults who know each other well.
fn two_who_could_pair(seed: u64) -> (SimConfig, SimState, u32, u32) {
    let (cfg, mut s) = new_sim(seed);
    for i in 0..s.villagers.len() {
        set_age(&mut s, i, if i < 2 { 25 + 2 * i as u32 } else { 5 });
    }
    let (a, b) = (s.villagers[0].id, s.villagers[1].id);
    s.villagers[0].affinity = vec![(b, 50)];
    s.villagers[1].affinity = vec![(a, 50)];
    (cfg, s, a, b)
}

#[test]
fn close_family_never_pairs_up() {
    let paired = |family: fn(&mut SimState, u32)| {
        let (cfg, mut s, a, b) = two_who_could_pair(42);
        family(&mut s, a);
        next_day(&mut s, &cfg);
        s.villager(a).unwrap().partner == Some(b)
    };
    assert!(paired(|_, _| ()), "two who are not related do");
    let siblings = |s: &mut SimState, _: u32| {
        s.villagers[0].parents = [Some(900), Some(901)];
        s.villagers[1].parents = [Some(900), Some(901)];
    };
    assert!(!paired(siblings), "brother and sister");
    let half = |s: &mut SimState, _: u32| {
        s.villagers[0].parents = [Some(900), Some(901)];
        s.villagers[1].parents = [Some(901), Some(902)];
    };
    assert!(!paired(half), "with one parent in common");
    let child = |s: &mut SimState, a: u32| s.villagers[1].parents = [Some(a), Some(900)];
    assert!(!paired(child), "parent and child");
}

#[test]
fn who_is_gone_leaves_room_for_new_friends() {
    let (cfg, mut s, a, b) = two_who_could_pair(42);
    to_eve(&mut s, &cfg);
    s.villagers[0].affinity = vec![(b, 5), (900, 70), (901, 40), (902, 30)];
    s.step(&cfg);
    let friends = &s.villager(a).unwrap().affinity;
    assert!(friends.iter().all(|f| f.0 < 900), "{friends:?}");
    assert!(friends.iter().any(|f| f.0 == b && f.1 >= 5), "{friends:?}");
}

#[test]
fn partners_with_a_home_and_food_have_a_child() {
    let (cfg, mut s, a, b) = ready_couple(42);
    let before = s.villagers.len();
    next_day(&mut s, &cfg);
    assert_eq!(children_of(&s, a, b), 1, "no child born");
    assert!(s.villagers.len() > before);

    let p = [Some(a.min(b)), Some(a.max(b))];
    let child = s.villagers.iter().find(|v| v.parents == p).unwrap();
    assert!(child.is_child(s.tick, &cfg));
    assert_eq!(child.age_years(s.tick, &cfg.time), 0);
    assert_eq!(child.partner, None);
    for id in [a, b] {
        let parent = s.villager(id).unwrap();
        assert_eq!(parent.children, 1);
        assert!(parent.birth_ready_tick > s.tick, "no birth spacing");
    }
    assert!(
        s.chronicle
            .entries()
            .any(|e| matches!(&e.event, Event::Born { parents, .. } if !parents[0].is_empty())),
        "birth not chronicled with parent names"
    );

    // Birth spacing: no second child the next day.
    next_day(&mut s, &cfg);
    assert_eq!(children_of(&s, a, b), 1);
}

#[test]
fn grown_children_move_out_so_huts_get_planned() {
    let (cfg, mut s, a, b) = ready_couple(42);
    next_day(&mut s, &cfg);
    let p = [Some(a.min(b)), Some(a.max(b))];
    let i = s.villagers.iter().position(|v| v.parents == p).unwrap();
    let home = s.villagers[i].home.expect("child lives with the family");
    let id = s.villagers[i].id;
    // Come of age tonight.
    set_age(&mut s, i, cfg.life.adult_age);
    next_day(&mut s, &cfg);
    let v = s.villager(id).unwrap();
    let hut = s.buildings.iter().find(|x| x.id == home).unwrap();
    assert!(
        v.home.is_none() || hut.residents.contains(&id),
        "adult still lodging uncounted in the family hut"
    );
}

#[test]
fn no_births_without_spare_food() {
    let (mut cfg, mut s, a, b) = ready_couple(42);
    cfg.life.birth_food_per_villager = 10_000;
    next_day(&mut s, &cfg);
    next_day(&mut s, &cfg);
    assert_eq!(children_of(&s, a, b), 0);
}

#[test]
fn no_births_or_deaths_when_life_is_off() {
    let (mut cfg, mut s, a, b) = ready_couple(42);
    cfg.life.enabled = false;
    let elder = s
        .villagers
        .iter()
        .position(|v| v.id != a && v.id != b)
        .unwrap();
    set_age(&mut s, elder, cfg.life.max_age + 1);
    let n = s.villagers.len();
    next_day(&mut s, &cfg);
    assert_eq!(children_of(&s, a, b), 0);
    assert_eq!(s.villagers.len(), n);
}

// ---------------------------------------------------------------- leaving life

#[test]
fn elders_retire_and_are_unlinked() {
    let (cfg, mut s) = new_sim(42);
    steps(&mut s, &cfg, day_ticks(&cfg) * 3 / 2);
    set_age(&mut s, 0, cfg.life.max_age);
    let (gone, mate) = (s.villagers[0].id, s.villagers[1].id);
    s.villagers[0].partner = Some(mate);
    s.villagers[1].partner = Some(gone);
    let name = s.villagers[0].name.clone();

    next_day(&mut s, &cfg);
    assert!(s.villager(gone).is_none(), "elder still in town");
    // Unlinked (the widow may pair again that same day change).
    assert_ne!(s.villager(mate).unwrap().partner, Some(gone));
    assert!(s.buildings.iter().all(|b| !b.residents.contains(&gone)));
    assert!(s.chronicle.entries().any(|e| matches!(
        &e.event,
        Event::Retired { id, name: n, age } if *id == gone && *n == name && *age >= cfg.life.max_age
    )));
    // The sim keeps running cleanly without them.
    steps(&mut s, &cfg, 2_000);
    assert!(s.villagers.iter().all(|v| v.partner != Some(gone)));
}

fn starve_tonight(s: &mut SimState, cfg: &SimConfig, hungry_ticks: u32) -> u32 {
    to_eve(s, cfg);
    s.camp.food = 0;
    let v = &mut s.villagers[0];
    v.needs[NeedKind::Food as usize] = 0;
    v.carrying = None;
    v.task = Task::idle();
    v.hungry_ticks = hungry_ticks;
    v.id
}

#[test]
fn villagers_leave_after_days_without_food() {
    let (cfg, mut s) = new_sim(42);
    let limit = cfg.life.leave_after_hungry_days * cfg.time.slow_ticks_per_day();
    let id = starve_tonight(&mut s, &cfg, limit);
    s.step(&cfg);
    assert!(s.villager(id).is_none(), "starving villager stayed");
    assert!(
        s.chronicle
            .entries()
            .any(|e| matches!(&e.event, Event::Left { id: i, .. } if *i == id))
    );
}

#[test]
fn villagers_stay_until_the_limit() {
    let (cfg, mut s) = new_sim(42);
    let limit = cfg.life.leave_after_hungry_days * cfg.time.slow_ticks_per_day();
    let id = starve_tonight(&mut s, &cfg, limit - 2);
    s.step(&cfg);
    assert!(s.villager(id).is_some());
}

#[test]
fn hunger_counter_tracks_ticks_at_zero_food() {
    let (cfg, mut s) = new_sim(42);
    s.camp.food = 0;
    s.villagers[0].needs[NeedKind::Food as usize] = 0;
    s.villagers[0].carrying = None;
    s.step(&cfg);
    assert!(s.villagers[0].hungry_ticks >= 1);
    s.villagers[0].needs[NeedKind::Food as usize] = 500_000;
    s.step(&cfg);
    assert_eq!(s.villagers[0].hungry_ticks, 0);
}

// ---------------------------------------------------------------- chronicle

#[test]
fn chronicle_opens_with_the_founding() {
    let (_, s) = new_sim(42);
    let first = s.chronicle.entries().next().expect("empty chronicle");
    assert_eq!(first.tick, 0);
    assert!(matches!(first.event, Event::Founded { .. }));
}

#[test]
fn chronicle_keeps_the_newest_entries_in_order() {
    let mut c = Chronicle::with_cap(10);
    for y in 0..25u32 {
        c.push(u64::from(y), Event::NewYear { year: y });
    }
    assert_eq!(c.len(), 10);
    let ticks: Vec<u64> = c.entries().map(|e| e.tick).collect();
    assert_eq!(ticks, (15..25).collect::<Vec<u64>>());
}

// ---------------------------------------------------------------- determinism and saves

#[test]
fn life_is_deterministic_across_save_and_load() {
    let (cfg, mut a, x, y) = ready_couple(42);
    let mut b = a.clone();
    next_day(&mut a, &cfg);
    next_day(&mut b, &cfg);
    assert_eq!(children_of(&a, x, y), 1);
    let mut c = save::decode(&save::encode(&a, 0).unwrap(), &cfg)
        .unwrap()
        .sim;
    assert_eq!(c.hash(), a.hash());
    steps(&mut a, &cfg, 3_000);
    steps(&mut b, &cfg, 3_000);
    steps(&mut c, &cfg, 3_000);
    assert_eq!(a.hash(), b.hash());
    assert_eq!(a.hash(), c.hash());
}

#[test]
fn v3_save_migrates_with_empty_lineage() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let s = save::decode_unmoved(V3_FIXTURE, &cfg)
        .expect("v3 fixture must load")
        .sim;
    // Checksums printed by examples/write_fixture.rs when the fixture was made.
    assert_eq!(s.world.hash(), 0x19F7_F420_8E3A_F940);
    let mut h = Fnv64::new();
    for x in &s.villagers {
        h.u32(x.id);
        h.u32(x.tile);
        for n in x.needs {
            h.u32(n);
        }
    }
    assert_eq!(h.finish(), 0x2663_A88B_0A88_2DD3);
    for v in &s.villagers {
        assert_eq!(v.parents, [None, None]);
        assert_eq!((v.partner, v.children, v.hungry_ticks), (None, 0, 0));
    }
    let first = s.chronicle.entries().next().expect("empty chronicle");
    assert!(matches!(first.event, Event::RecordsBegin));
    assert_eq!(first.tick, s.tick);
}

#[test]
fn v4_save_keeps_lineage_and_chronicle() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let loaded = save::decode_unmoved(V4_FIXTURE, &cfg).expect("v4 fixture must load");
    let s = &loaded.sim;
    // Printed by examples/write_fixture.rs when the fixture was made.
    assert_eq!(s.world.hash(), 0x20C8_C2A6_C91B_0715);
    let kids: Vec<_> = s
        .villagers
        .iter()
        .filter(|v| v.parents[0].is_some())
        .collect();
    assert_eq!(kids.len(), 1);
    let [Some(a), Some(b)] = kids[0].parents else {
        panic!("child without both parents");
    };
    assert_eq!(s.villager(a).unwrap().partner, Some(b));
    let events: Vec<_> = s.chronicle.entries().map(|e| &e.event).collect();
    assert!(matches!(
        events[..],
        [Event::Founded { .. }, Event::Born { .. }]
    ));
}

// ---------------------------------------------------------------- long runs

/// Three in-game years: the settlement never dies out, grows, and stays in
/// sane bounds without any player help.
fn soak(seed: u64) {
    let (cfg, mut s) = new_sim(seed);
    let start = s.villagers.len();
    for day in 0..u64::from(DAYS_PER_YEAR_DEFAULT) * 3 {
        steps(&mut s, &cfg, day_ticks(&cfg));
        assert!(
            !s.villagers.is_empty(),
            "seed {seed}: died out on day {day}"
        );
    }
    let n = s.villagers.len();
    assert!(
        n > start && n <= 80,
        "seed {seed}: population {start} -> {n}"
    );
    assert!(
        s.chronicle
            .entries()
            .any(|e| matches!(&e.event, Event::Born { .. })),
        "seed {seed}: no births in three years"
    );
}

#[test]
fn soak_seed_42() {
    soak(42);
}

#[test]
fn soak_seed_7() {
    soak(7);
}

#[test]
fn soak_seed_1234() {
    soak(1234);
}
