//! M7: neighbors. A town capped at `town_cap`, personalities, friendship
//! hearts, daily chatter, requests answered with powers, villager letters,
//! and elders who retire with a farewell letter.

use std::collections::BTreeSet;

use terrarium_core::away::LetterBody;
use terrarium_core::camp::{self, BuildingKind};
use terrarium_core::chronicle::Event;
use terrarium_core::neighbors::{
    self, PERSONALITIES, Personality, Request, RequestKind, chatter, hearts, personality,
};
use terrarium_core::overseer::Source;
use terrarium_core::place::Refusal;
use terrarium_core::player::{Command, PowerKind, Rejection};
use terrarium_core::save;
use terrarium_core::villager::DAYS_PER_YEAR_DEFAULT;
use terrarium_core::{SimConfig, SimState, Terrain};

const V7_FIXTURE: &[u8] = include_bytes!("fixtures/v7_seed42.sav");

fn fast() -> SimConfig {
    SimConfig::embedded().unwrap().with_fast_clock()
}

fn new_sim(seed: u64, cfg: &SimConfig) -> SimState {
    SimState::new(seed, cfg).unwrap()
}

fn steps(s: &mut SimState, cfg: &SimConfig, n: u64) {
    for _ in 0..n {
        s.step(cfg);
    }
}

/// Step across the next game day change.
fn next_day(s: &mut SimState, cfg: &SimConfig) {
    let today = s.calendar(cfg).day;
    while s.calendar(cfg).day == today {
        s.step(cfg);
    }
}

fn today(s: &SimState, cfg: &SimConfig) -> i64 {
    s.calendar(cfg).day
}

/// Every personality asks only for `kind`; requests come every day.
fn asking_only(kind: RequestKind) -> SimConfig {
    let mut cfg = fast();
    cfg.neighbors.request_daily_ppm = 1_000_000;
    for p in &mut cfg.neighbors.personalities {
        p.requests = vec![(kind, 1)];
    }
    cfg
}

/// A sim with one open request, asked at the first day change.
fn with_request(seed: u64, cfg: &SimConfig) -> (SimState, Request) {
    let mut s = new_sim(seed, cfg);
    next_day(&mut s, cfg);
    let r = s
        .neighbors
        .requests()
        .first()
        .cloned()
        .expect("precondition: a request is asked when the chance is certain");
    (s, r)
}

fn rich(s: &mut SimState, cfg: &SimConfig) {
    s.overseer.grant(u32::MAX, &cfg.economy);
}

/// Apply `cmd` at the next tick and return its result.
fn use_power(s: &mut SimState, cfg: &SimConfig, cmd: Command) -> Result<(), Rejection> {
    s.take_outcomes();
    let serial = s.command(cmd);
    s.step(cfg);
    s.take_outcomes()
        .into_iter()
        .find(|o| o.serial == serial)
        .expect("the command was applied")
        .result
}

fn chebyshev(w: u32, a: u32, b: u32) -> u32 {
    let (ax, ay, bx, by) = (a % w, a / w, b % w, b / w);
    ax.abs_diff(bx).max(ay.abs_diff(by))
}

/// A grass tile whose distance from `from` is in `range`, clear of the camp,
/// buildings, and villagers.
fn grass_at(s: &SimState, from: u32, range: std::ops::RangeInclusive<u32>) -> u32 {
    let w = s.world.width();
    let busy: BTreeSet<u32> = std::iter::once(s.camp.tile)
        .chain(s.buildings.iter().map(|b| b.tile))
        .chain(s.villagers.iter().map(|v| v.tile))
        .collect();
    (0..s.world.len() as u32)
        .filter(|&t| range.contains(&chebyshev(w, from, t)))
        .filter(|&t| s.world.terrain_at(t as usize) == Terrain::Grass)
        .find(|&t| !busy.iter().any(|&b| chebyshev(w, b, t) <= 3))
        .expect("precondition: grass in range")
}

fn fill_town(s: &mut SimState, cfg: &SimConfig) {
    let have = s.villagers.len() as u32;
    let cap = cfg.neighbors.town_cap;
    if have < cap {
        s.populate(cap - have, cfg);
    }
    assert_eq!(s.villagers.len() as u32, cap);
}

fn letters_from(s: &SimState) -> Vec<&LetterBody> {
    s.mailbox.letters().map(|l| &l.body).collect()
}

// ------------------------------------------------------------ settings

#[test]
fn the_shipped_settings_match_the_plan() {
    let cfg = SimConfig::embedded().unwrap();
    let n = &cfg.neighbors;
    assert_eq!(n.town_cap, 16);
    assert_eq!((n.points_per_heart, n.max_hearts), (100, 5));
    for p in PERSONALITIES {
        let d = n.def(p);
        assert!(!d.chatter.is_empty() && !d.notes.is_empty(), "{p:?}");
        assert!(d.requests.iter().any(|&(_, w)| w > 0), "{p:?}");
    }
    let city = cfg.settlement.tiers.last().unwrap();
    assert!(
        city.population <= n.town_cap,
        "every tier is reachable within the cap"
    );
}

#[test]
fn neighbors_settings_are_validated() {
    let good = SimConfig::embedded().unwrap();
    assert!(good.validate().is_ok());
    let broken: [fn(&mut SimConfig); 5] = [
        |c| c.neighbors.town_cap = 0,
        |c| c.neighbors.points_per_heart = 0,
        |c| {
            c.neighbors.personalities.pop();
        },
        |c| c.neighbors.personalities[0].chatter.clear(),
        |c| c.neighbors.personalities[0].requests = vec![(RequestKind::Food, 0)],
    ];
    for (i, f) in broken.iter().enumerate() {
        let mut c = good.clone();
        f(&mut c);
        assert!(c.validate().is_err(), "case {i} should be rejected");
    }
}

// ------------------------------------------------------------ the cap

#[test]
fn births_wait_when_the_town_is_full() {
    let mut cfg = fast();
    cfg.life.birth_daily_ppm = 1_000_000;
    let mut s = new_sim(3, &cfg);
    steps(&mut s, &cfg, 18_000);
    fill_town(&mut s, &cfg);
    // Every adult partnered, housed, young enough, and ready.
    let home = s.buildings.first().map(|b| b.id);
    assert!(home.is_some(), "precondition: a hut exists");
    let tick = s.tick;
    let ids: Vec<u32> = s.villagers.iter().map(|v| v.id).collect();
    for pair in ids.chunks(2) {
        if let [a, b] = *pair {
            for (me, mate) in [(a, b), (b, a)] {
                let v = s.villagers.iter_mut().find(|v| v.id == me).unwrap();
                v.partner = Some(mate);
                v.home = home;
                v.spawn_tick = tick;
                v.age_days_at_spawn = 25 * DAYS_PER_YEAR_DEFAULT;
                v.birth_ready_tick = 0;
            }
        }
    }
    s.camp.food = 10_000;
    let from = s.tick;
    for _ in 0..3 {
        next_day(&mut s, &cfg);
    }
    assert_eq!(s.villagers.len() as u32, cfg.neighbors.town_cap);
    let born = s
        .chronicle
        .entries()
        .filter(|e| e.tick > from && matches!(e.event, Event::Born { .. }))
        .count();
    assert_eq!(born, 0);
}

#[test]
fn travelers_are_turned_away_when_the_town_is_full() {
    let cfg = fast();
    let mut s = new_sim(5, &cfg);
    fill_town(&mut s, &cfg);
    rich(&mut s, &cfg);
    let before = s.overseer.sprigs();
    assert_eq!(
        use_power(&mut s, &cfg, Command::SendTraveler),
        Err(Rejection::TownFull)
    );
    assert_eq!(s.villagers.len() as u32, cfg.neighbors.town_cap);
    assert!(s.overseer.sprigs() >= before, "nothing was charged");
    assert!(!Rejection::TownFull.message().is_empty());
}

// ------------------------------------------------------------ personalities

#[test]
fn personalities_are_fixed_per_seed_and_villager_and_varied() {
    let cfg = fast();
    let s = new_sim(11, &cfg);
    for v in &s.villagers {
        assert_eq!(s.personality(v.id), personality(11, v.id));
        assert_eq!(personality(11, v.id), personality(11, v.id));
    }
    let kinds: BTreeSet<Personality> = (0..64).map(|id| personality(11, id)).collect();
    assert!(kinds.len() >= 5, "only {kinds:?}");
    assert!(
        (0..32).any(|id| personality(11, id) != personality(12, id)),
        "seeds matter"
    );
}

// ------------------------------------------------------------ hearts

#[test]
fn hearts_are_whole_and_capped() {
    let n = fast().neighbors;
    assert_eq!(hearts(0, &n), 0);
    assert_eq!(hearts(n.points_per_heart - 1, &n), 0);
    assert_eq!(hearts(n.points_per_heart, &n), 1);
    assert_eq!(hearts(u32::MAX, &n), n.max_hearts);
}

#[test]
fn a_visit_counts_once_per_game_day() {
    let cfg = fast();
    let mut s = new_sim(7, &cfg);
    let id = s.villagers[0].id;
    let p = cfg.neighbors.visit_points;
    assert_eq!(s.neighbors.friendship(id).points, 0);
    assert!(s.visit(id, &cfg));
    assert!(!s.visit(id, &cfg), "once a day");
    assert_eq!(s.neighbors.friendship(id).points, p);
    next_day(&mut s, &cfg);
    assert!(s.visit(id, &cfg));
    assert_eq!(s.neighbors.friendship(id).points, 2 * p);
    assert!(!s.visit(9_999, &cfg), "nobody by that id");
}

#[test]
fn friendship_stops_at_full_hearts() {
    let mut cfg = fast();
    cfg.neighbors.visit_points = 1_000_000;
    let mut s = new_sim(7, &cfg);
    let id = s.villagers[0].id;
    s.visit(id, &cfg);
    assert_eq!(
        s.neighbors.friendship(id).points,
        cfg.neighbors.max_points()
    );
    assert_eq!(s.hearts(id, &cfg), cfg.neighbors.max_hearts);
}

// ------------------------------------------------------------ chatter

#[test]
fn chatter_holds_for_the_day_and_moves_on() {
    let cfg = fast();
    let mut s = new_sim(13, &cfg);
    let say = |s: &SimState| -> Vec<String> {
        s.villagers
            .iter()
            .map(|v| chatter(s, v.id, &cfg).expect("everyone has something to say"))
            .collect()
    };
    let first = say(&s);
    for line in &first {
        assert!(!line.is_empty());
        assert!(!line.contains('{') && !line.contains('}'), "{line}");
    }
    steps(&mut s, &cfg, 50);
    assert_eq!(say(&s), first, "the same all day");
    let mut changed = false;
    for _ in 0..6 {
        s.quiet_day(&cfg);
        changed |= say(&s) != first;
    }
    assert!(changed, "chatter moves on over the days");
    assert_eq!(chatter(&s, 9_999, &cfg), None);
}

// ------------------------------------------------------------ requests

#[test]
fn requests_come_from_adults_one_each_and_never_too_many() {
    let mut cfg = fast();
    cfg.neighbors.request_daily_ppm = 1_000_000;
    let mut s = new_sim(17, &cfg);
    let mut seen = 0;
    for _ in 0..5 {
        next_day(&mut s, &cfg);
        let rs = s.neighbors.requests();
        seen += rs.len();
        assert!(rs.len() as u32 <= cfg.neighbors.max_open_requests);
        let askers: BTreeSet<u32> = rs.iter().map(|r| r.villager).collect();
        assert_eq!(askers.len(), rs.len(), "one request per villager");
        for r in rs {
            let v = s.villager(r.villager).expect("the asker lives here");
            assert!(!v.is_child(s.tick, &cfg), "children do not ask");
            assert!(r.until_day >= today(&s, &cfg));
            assert_eq!(s.neighbors.request_of(r.villager), Some(r));
        }
    }
    assert!(seen > 0);
}

#[test]
fn requests_lapse_after_their_days() {
    let cfg = asking_only(RequestKind::Food);
    let (mut s, r) = with_request(19, &cfg);
    let mut quiet = cfg.clone();
    quiet.neighbors.request_daily_ppm = 0;
    for _ in 0..cfg.neighbors.request_days {
        assert!(s.neighbors.request_of(r.villager).is_some());
        s.quiet_day(&quiet);
    }
    assert!(s.neighbors.requests().is_empty(), "let go quietly");
    assert!(
        !s.chronicle
            .entries()
            .any(|e| matches!(e.event, Event::Helped { .. }))
    );
}

#[test]
fn powers_answer_the_requests_they_fit() {
    use RequestKind::*;
    for (kind, yes, no) in [
        (Trees, &[PowerKind::Forest][..], PowerKind::Terraform),
        (Food, &[][..], PowerKind::Forest),
        (Land, &[PowerKind::Terraform][..], PowerKind::Forest),
        (Company, &[PowerKind::Traveler][..], PowerKind::Terraform),
    ] {
        for &p in yes {
            assert!(kind.answered_by(p), "{kind:?} by {p:?}");
        }
        assert!(!kind.answered_by(no), "{kind:?} not by {no:?}");
    }
}

#[test]
fn answering_a_request_brings_thanks_and_friendship() {
    let cfg = asking_only(RequestKind::Food);
    let (mut s, r) = with_request(23, &cfg);
    rich(&mut s, &cfg);
    let before = s.neighbors.friendship(r.villager).points;
    choose(&mut s, &cfg, BuildingKind::Farm);
    assert_eq!(s.neighbors.request_of(r.villager), None);
    assert_eq!(
        s.neighbors.friendship(r.villager).points,
        before + cfg.neighbors.request_points
    );
    assert!(letters_from(&s).iter().any(|b| matches!(
        b,
        LetterBody::Thanks { id, kind: RequestKind::Food, .. } if *id == r.villager
    )));
    assert!(s.chronicle.entries().any(|e| matches!(
        e.event,
        Event::Helped { id, kind: RequestKind::Food, .. } if id == r.villager
    )));
}

/// Have a `kind` built at the first spot that takes it.
fn choose(s: &mut SimState, cfg: &SimConfig, kind: BuildingKind) {
    let (w, h, fire) = (s.world.width(), s.world.height(), s.camp.tile);
    let mut near = Vec::new();
    for r in 1..=cfg.buildings.crowded_radius {
        camp::ring(w, h, fire, r, |t| {
            near.push(t);
            false
        });
    }
    let mut near = near.into_iter();
    let tile = near.find(|&t| s.can_build(kind, t, None, cfg).is_ok());
    s.build(kind, tile.unwrap(), cfg).unwrap();
}

/// What choosing a `kind` leaves the player with, and today's favors.
fn chosen(s: &mut SimState, cfg: &SimConfig, kind: BuildingKind) -> (i64, u32) {
    let had = i64::from(s.overseer.sprigs());
    choose(s, cfg, kind);
    (
        i64::from(s.overseer.sprigs()) - had,
        s.earned_today(cfg).amount(Source::Favors),
    )
}

/// The Sprigs `cmd` leaves the player with, over what they had, and what
/// today's page counts as favors.
fn gain(s: &mut SimState, cfg: &SimConfig, cmd: Command) -> (i64, u32) {
    let had = i64::from(s.overseer.sprigs());
    assert_eq!(use_power(s, cfg, cmd), Ok(()));
    (
        i64::from(s.overseer.sprigs()) - had,
        s.earned_today(cfg).amount(Source::Favors),
    )
}

#[test]
fn a_favor_pays_back_the_power_and_twenty_more() {
    use RequestKind::*;
    for kind in [BuildingKind::Farm, BuildingKind::Well] {
        let cfg = asking_only(Food);
        let (mut s, _) = with_request(23, &cfg);
        s.overseer.grant(500, &cfg.economy);
        assert_eq!(chosen(&mut s, &cfg, kind), (20, 20), "{kind:?}");
        // Paid back already, so there is nothing to undo.
        assert_eq!(s.undo(&cfg), Err(Refusal::NothingToUndo));
        // Nobody asked this time, so it costs what it costs.
        let price = i64::from(kind.cost(&cfg.buildings).price);
        assert_eq!(chosen(&mut s, &cfg, kind), (-price, 20));
        assert!(s.undo(&cfg).is_ok());
    }
    let cfg = asking_only(Company);
    let (mut s, _) = with_request(23, &cfg);
    s.overseer.grant(500, &cfg.economy);
    assert_eq!(gain(&mut s, &cfg, Command::SendTraveler), (20, 20));
    for (kind, seed) in [(Trees, 29), (Land, 29)] {
        let cfg = asking_only(kind);
        let (mut s, r) = with_request(seed, &cfg);
        s.overseer.grant(500, &cfg.economy);
        let tile = grass_at(&s, r.tile, 1..=cfg.neighbors.request_radius);
        let cmd = match kind {
            Trees => Command::PlantForest { tile },
            _ => Command::Terraform { tile, raise: true },
        };
        let had = s.overseer.journal.len();
        assert_eq!(gain(&mut s, &cfg, cmd), (20, 20), "{kind:?}");
        assert_eq!(s.overseer.journal.len(), had, "a favor is not undone");
    }
}

#[test]
fn one_farm_that_answers_two_is_paid_back_once() {
    let cfg = asking_only(RequestKind::Food);
    let (mut s, _) = with_request(23, &cfg);
    next_day(&mut s, &cfg);
    assert_eq!(s.neighbors.requests().len(), 2);
    s.overseer.grant(500, &cfg.economy);
    assert_eq!(chosen(&mut s, &cfg, BuildingKind::Farm), (40, 40));
}

#[test]
fn a_targeted_power_must_land_near_home() {
    let cfg = asking_only(RequestKind::Trees);
    let (mut s, r) = with_request(29, &cfg);
    rich(&mut s, &cfg);
    let reach = cfg.neighbors.request_radius;
    let far = grass_at(&s, r.tile, reach + 10..=reach + 40);
    assert_eq!(
        use_power(&mut s, &cfg, Command::PlantForest { tile: far }),
        Ok(())
    );
    assert!(s.neighbors.request_of(r.villager).is_some(), "too far away");
    let near = grass_at(&s, r.tile, 1..=reach);
    assert_eq!(
        use_power(&mut s, &cfg, Command::PlantForest { tile: near }),
        Ok(())
    );
    assert_eq!(s.neighbors.request_of(r.villager), None);
}

#[test]
fn the_wrong_power_answers_nothing() {
    let cfg = asking_only(RequestKind::Food);
    let (mut s, r) = with_request(31, &cfg);
    rich(&mut s, &cfg);
    let near = grass_at(&s, r.tile, 1..=cfg.neighbors.request_radius);
    assert_eq!(
        use_power(&mut s, &cfg, Command::PlantForest { tile: near }),
        Ok(())
    );
    assert!(s.neighbors.request_of(r.villager).is_some());
    assert_eq!(s.neighbors.friendship(r.villager).points, 0);
}

#[test]
fn nobody_asks_for_company_in_a_full_town() {
    let cfg = asking_only(RequestKind::Company);
    let mut s = new_sim(37, &cfg);
    fill_town(&mut s, &cfg);
    next_day(&mut s, &cfg);
    next_day(&mut s, &cfg);
    assert!(s.neighbors.requests().is_empty());
}

// ------------------------------------------------------------ letters

#[test]
fn good_friends_write_notes() {
    let mut cfg = fast();
    cfg.neighbors.note_daily_ppm = 1_000_000;
    cfg.neighbors.request_daily_ppm = 0;
    let mut s = new_sim(41, &cfg);
    next_day(&mut s, &cfg);
    assert!(
        !letters_from(&s)
            .iter()
            .any(|b| matches!(b, LetterBody::Note { .. })),
        "no friends yet, no notes"
    );
    let id = s.villagers[0].id;
    cfg.neighbors.visit_points = cfg.neighbors.points_per_heart * cfg.neighbors.note_min_hearts;
    assert!(s.visit(id, &cfg));
    next_day(&mut s, &cfg);
    let note = letters_from(&s).into_iter().find_map(|b| match b {
        LetterBody::Note { id: from, text, .. } => Some((*from, text.clone())),
        _ => None,
    });
    let (from, text) = note.expect("a friend wrote");
    assert_eq!(from, id);
    assert!(!text.is_empty() && !text.contains('{'), "{text}");
}

#[test]
fn elders_retire_with_a_farewell_letter() {
    let mut cfg = fast();
    cfg.neighbors.request_daily_ppm = 0;
    let mut s = new_sim(43, &cfg);
    let id = s.villagers[0].id;
    cfg.neighbors.visit_points = cfg.neighbors.points_per_heart * 2;
    s.visit(id, &cfg);
    let tick = s.tick;
    let v = &mut s.villagers[0];
    v.spawn_tick = tick;
    v.age_days_at_spawn = cfg.life.max_age * DAYS_PER_YEAR_DEFAULT;
    next_day(&mut s, &cfg);
    assert!(s.villager(id).is_none(), "retired");
    assert!(s.chronicle.entries().any(|e| matches!(
        e.event, Event::Retired { id: r, .. } if r == id
    )));
    assert!(
        !s.chronicle
            .entries()
            .any(|e| matches!(e.event, Event::Died { .. })),
        "nobody passes away in town"
    );
    assert!(letters_from(&s).iter().any(|b| matches!(
        b,
        LetterBody::Farewell { id: r, hearts: 2, .. } if *r == id
    )));
    assert_eq!(s.neighbors.friendship(id), Default::default());
}

#[test]
fn a_villager_who_retires_takes_their_request_along() {
    let mut cfg = asking_only(RequestKind::Food);
    let (mut s, r) = with_request(47, &cfg);
    cfg.neighbors.request_daily_ppm = 0;
    let tick = s.tick;
    let v = s.villagers.iter_mut().find(|v| v.id == r.villager).unwrap();
    v.spawn_tick = tick;
    v.age_days_at_spawn = cfg.life.max_age * DAYS_PER_YEAR_DEFAULT;
    next_day(&mut s, &cfg);
    assert!(s.villager(r.villager).is_none());
    assert_eq!(s.neighbors.request_of(r.villager), None);
}

// ------------------------------------------------------------ saves

#[test]
fn friendships_and_requests_survive_save_and_load() {
    let cfg = asking_only(RequestKind::Trees);
    let (mut s, r) = with_request(53, &cfg);
    s.visit(r.villager, &cfg);
    let bytes = save::encode(&s, 1_800_000_000).unwrap();
    assert_eq!(
        u32::from_le_bytes(bytes[4..8].try_into().unwrap()),
        save::FORMAT_VERSION
    );
    let back = save::decode(&bytes, &cfg).unwrap().sim;
    assert_eq!(back.neighbors, s.neighbors);
    assert_eq!(back.hash(), s.hash());
}

#[test]
fn v7_saves_load_with_no_friendships_or_requests() {
    let cfg = fast();
    let loaded = save::decode_unmoved(V7_FIXTURE, &cfg).expect("v7 fixture must load");
    let s = loaded.sim;
    assert_eq!(s.tick, 9500);
    assert_eq!(
        s.world.hash(),
        0x6EAC_4522_AB5E_F60E,
        "the land is untouched"
    );
    assert_eq!(s.mailbox.len(), 1, "letters are kept");
    assert_eq!(s.neighbors, neighbors::Neighbors::default());
    for v in &s.villagers {
        assert_eq!(s.personality(v.id), personality(42, v.id));
    }
    // It now saves as the current format and comes back the same.
    let again = save::encode(&s, loaded.saved_at_unix).unwrap();
    assert_eq!(
        u32::from_le_bytes(again[4..8].try_into().unwrap()),
        save::FORMAT_VERSION
    );
    assert_eq!(save::decode(&again, &cfg).unwrap().sim.hash(), s.hash());
}

#[test]
fn neighbors_are_deterministic() {
    let cfg = asking_only(RequestKind::Food);
    let run = || {
        let mut s = new_sim(59, &cfg);
        for _ in 0..3 {
            next_day(&mut s, &cfg);
            let id = s.villagers[0].id;
            s.visit(id, &cfg);
        }
        s
    };
    let (a, b) = (run(), run());
    assert_eq!(a.neighbors, b.neighbors);
    assert_eq!(a.hash(), b.hash());
}

const V8_FIXTURE: &[u8] = include_bytes!("fixtures/v8_seed42.sav");

#[test]
fn v8_saves_load_exactly() {
    let cfg = fast();
    let loaded = save::decode_unmoved(V8_FIXTURE, &cfg).expect("v8 fixture must load");
    let s = &loaded.sim;
    // Printed by examples/write_fixture.rs when the fixture was made was
    // 0x4EE6_3B22_9343_3064. The whole-sim hash moved in v9, which counts
    // the cuts through the woods, and in v11, where Sprigs replace influence;
    // the land did not.
    assert_eq!(s.hash(), 0x8BD1_8F1B_BA4A_B984);
    assert_eq!(s.world.hash(), 0x6EAC_4522_AB5E_F60E);
    assert_eq!((s.tick, loaded.saved_at_unix), (9500, 1_796_130_000));
    assert_eq!(
        s.neighbors.requests(),
        &[Request {
            id: 0,
            villager: 5,
            kind: RequestKind::Company,
            tile: 32033,
            until_day: 20790,
        }]
    );
    assert_eq!(s.neighbors.friendship(0).points, 10);
    assert_eq!(s.neighbors.friendship(0).last_visit_day, 20788);
    // It now saves as v9 (the v8 body plus the cuts through the woods)
    // and comes back the same.
    let again = save::encode(s, loaded.saved_at_unix).unwrap();
    assert_eq!(
        u32::from_le_bytes(again[4..8].try_into().unwrap()),
        save::FORMAT_VERSION
    );
    assert_eq!(save::decode(&again, &cfg).unwrap().sim.hash(), s.hash());
}
