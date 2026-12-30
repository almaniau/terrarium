//! People: postcards from those who would like to move in, presents, what
//! each villager likes, and what hearts do.

use std::collections::BTreeSet;

use terrarium_core::away::LetterBody;
use terrarium_core::camp::{self, BuildingKind, chebyshev};
use terrarium_core::chronicle::Event;
use terrarium_core::homes::Upgrade;
use terrarium_core::neighbors::{Personality, RequestKind};
use terrarium_core::overseer::Source;
use terrarium_core::path::{Pathfinder, passable};
use terrarium_core::people::{GIFTS, Gift, Job};
use terrarium_core::place::Refusal;
use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState, save};

const V14_FIXTURE: &[u8] = include_bytes!("fixtures/v14_seed42.sav");

fn fast() -> SimConfig {
    let mut cfg = SimConfig::embedded().unwrap().with_fast_clock();
    // Births and farewells would only blur what is counted here.
    cfg.life.enabled = false;
    cfg
}

fn steps(s: &mut SimState, cfg: &SimConfig, n: u32) {
    for _ in 0..n {
        s.step(cfg);
    }
}

fn next_day(s: &mut SimState, cfg: &SimConfig) {
    let today = s.calendar(cfg).day;
    while s.calendar(cfg).day == today {
        s.step(cfg);
    }
}

/// A town where everybody has a home, and Sprigs to spend.
fn town(seed: u64, cfg: &SimConfig) -> SimState {
    let mut s = SimState::new(seed, cfg).unwrap();
    for _ in 0..60_000 {
        s.step(cfg);
        if s.villagers.iter().all(|v| v.home.is_some()) {
            break;
        }
    }
    assert!(s.villagers.iter().all(|v| v.home.is_some()));
    s.overseer.grant(20_000, &cfg.economy);
    s
}

/// The same town with two beds nobody sleeps in.
fn with_beds(seed: u64, cfg: &SimConfig) -> SimState {
    let mut s = town(seed, cfg);
    let id = home_of(&s, 0);
    s.improve(id, Upgrade::Bigger, cfg).unwrap();
    assert!(s.free_beds() >= 2);
    s
}

fn home_of(s: &SimState, i: usize) -> u32 {
    s.villagers[i].home.unwrap()
}

/// Make villager `id` a friend of `hearts` hearts.
fn befriend(s: &mut SimState, cfg: &SimConfig, id: u32, hearts: u32) {
    let mut much = cfg.clone();
    much.neighbors.visit_points = hearts * cfg.neighbors.points_per_heart;
    s.visit(id, &much);
    assert_eq!(s.hearts(id, cfg), hearts);
}

fn put_near(s: &mut SimState, cfg: &SimConfig, kind: BuildingKind) -> u32 {
    let (w, h, fire) = (s.world.width(), s.world.height(), s.camp.tile);
    let mut near = Vec::new();
    for r in 1..=cfg.buildings.crowded_radius {
        camp::ring(w, h, fire, r, |t| {
            near.push(t);
            false
        });
    }
    let fits = |t: &u32| s.can_build(kind, *t, None, cfg).is_ok();
    let tile = near.into_iter().find(fits).unwrap();
    s.build(kind, tile, cfg).unwrap()
}

/// Everybody asks for `kind`, every day.
fn asking_only(kind: RequestKind) -> SimConfig {
    let mut cfg = fast();
    cfg.neighbors.request_daily_ppm = 1_000_000;
    for p in &mut cfg.neighbors.personalities {
        p.requests = vec![(kind, 1)];
    }
    cfg
}

fn item(cfg: &SimConfig, key: &str) -> u16 {
    cfg.catalog.things.iter().find(|t| t.key == key).unwrap().id
}

// ------------------------------------------------------------ postcards

#[test]
fn two_postcards_a_day_stay_all_day_and_are_new_the_next() {
    let cfg = fast();
    let mut s = town(42, &cfg);
    let cards = s.postcards(&cfg);
    assert_eq!(cards.len(), 2);
    assert_ne!(cards[0].who, cards[1].who, "two different people");
    steps(&mut s, &cfg, 500);
    assert_eq!(s.postcards(&cfg), cards, "the same all day");
    let mut seen: BTreeSet<u32> = cards.iter().map(|c| c.soul).collect();
    let mut kinds: BTreeSet<Personality> = BTreeSet::new();
    for _ in 0..8 {
        s.quiet_day(&cfg);
        for c in s.postcards(&cfg) {
            assert!(!c.name.is_empty() && c.traits.len() >= 2);
            assert_ne!(c.likes[0], c.likes[1]);
            assert!(seen.insert(c.soul), "a new face every day");
            kinds.insert(c.who);
        }
    }
    assert!(kinds.len() >= 4, "{kinds:?}");
}

#[test]
fn looking_at_the_postcards_changes_nothing() {
    let cfg = fast();
    let mut a = town(7, &cfg);
    let mut b = a.clone();
    for _ in 0..3_000 {
        let _ = (a.postcards(&cfg), a.can_invite(0, &cfg));
        a.step(&cfg);
        b.step(&cfg);
    }
    assert_eq!(a.hash(), b.hash());
}

#[test]
fn whoever_is_on_the_card_is_who_moves_in() {
    for seed in [42, 7, 5] {
        let cfg = fast();
        let mut s = with_beds(seed, &cfg);
        for slot in [1, 0] {
            let cards = s.postcards(&cfg);
            let card = cards.into_iter().find(|c| c.slot == slot).unwrap();
            let (had, n) = (s.overseer.sprigs(), s.villagers.len());
            let id = s.invite(slot, &cfg).unwrap();
            assert_eq!(s.overseer.sprigs(), had - 80);
            assert_eq!(s.villagers.len(), n + 1);
            let v = s.villager(id).unwrap();
            assert_eq!((&v.name, &v.traits), (&card.name, &card.traits));
            assert_eq!(s.personality(id), card.who);
            assert_eq!(s.soul(id), card.soul, "the same face");
            assert_eq!(s.likes(id), card.likes);
            // Their card said what they like.
            assert_eq!(s.known_likes(id, &cfg), card.likes);
            // They land on a shore and can walk to the fire.
            assert!(passable(&s.world, v.tile));
            assert!(chebyshev(s.world.width(), v.tile, s.camp.tile) >= cfg.people.lands.0);
            let mut pf = Pathfinder::new(s.world.len(), 0);
            let way = pf.find(&s.world, s.camp.tile, v.tile, 200_000);
            assert!(way.is_some());
            let said = |e: &Event| matches!(e, Event::Arrived { id: i, .. } if *i == id);
            assert!(s.chronicle.entries().any(|e| said(&e.event)));
            // The card is used up.
            assert!(s.postcards(&cfg).iter().all(|c| c.slot != slot));
            assert_eq!(s.invite(slot, &cfg), Err(Refusal::NotForSale));
        }
        next_day(&mut s, &cfg);
        assert_eq!(s.postcards(&cfg).len(), 2, "two more in the morning");
    }
}

#[test]
fn an_invitation_needs_a_free_bed_room_and_the_fare() {
    let cfg = fast();
    let mut s = town(42, &cfg);
    // Everybody moves out of nowhere: fill every bed there is.
    while s.free_beds() > 0 {
        s.invite(0, &cfg)
            .or_else(|_| s.invite(1, &cfg))
            .unwrap_or_else(|_| {
                s.quiet_day(&cfg);
                0
            });
    }
    let full = s.hash();
    for slot in [0, 1] {
        assert_eq!(s.can_invite(slot, &cfg), Err(Refusal::NoBed));
        assert_eq!(s.invite(slot, &cfg), Err(Refusal::NoBed));
    }
    assert_eq!(s.hash(), full, "a refusal takes nothing");

    let id = home_of(&s, 0);
    s.improve(id, Upgrade::Bigger, &cfg).unwrap();
    s.quiet_day(&cfg);
    assert_eq!(s.can_invite(0, &cfg), Ok(()));
    let mut small = cfg.clone();
    small.neighbors.town_cap = 1;
    small.neighbors.town_most = 1;
    assert_eq!(s.can_invite(0, &small), Err(Refusal::TownFull));
    s.overseer = SimState::new(1, &cfg).unwrap().overseer;
    let poor = s.hash();
    assert_eq!(s.can_invite(0, &cfg), Err(Refusal::NotEnoughSprigs));
    assert_eq!(s.invite(0, &cfg), Err(Refusal::NotEnoughSprigs));
    assert_eq!(s.hash(), poor);
}

#[test]
fn newcomers_settle_in_a_home_and_the_page_counts_them() {
    let cfg = fast();
    let mut s = with_beds(42, &cfg);
    let id = s.invite(0, &cfg).unwrap();
    let page = s.earned_today(&cfg);
    assert_eq!(page.amount(Source::Visitors), cfg.economy.traveler);
    assert!(cfg.economy.traveler < cfg.people.invite);
    steps(&mut s, &cfg, 2 * cfg.time.ticks_per_day);
    let v = s.villager(id).expect("they stayed");
    assert!(v.home.is_some());
    assert!(chebyshev(s.world.width(), v.tile, s.camp.tile) <= 40);
}

// ------------------------------------------------------------ presents

#[test]
fn everybody_likes_two_of_the_six_and_it_never_changes() {
    let cfg = fast();
    let mut s = town(42, &cfg);
    assert_eq!(GIFTS.len(), 6);
    let mut liked: BTreeSet<Gift> = BTreeSet::new();
    let ids: Vec<u32> = s.villagers.iter().map(|v| v.id).collect();
    let before: Vec<_> = ids.iter().map(|&id| s.likes(id)).collect();
    for l in &before {
        assert_ne!(l[0], l[1]);
        liked.extend(l);
    }
    assert!(liked.len() >= 4, "{liked:?}");
    s.quiet_day(&cfg);
    let after: Vec<_> = ids.iter().map(|&id| s.likes(id)).collect();
    assert_eq!(before, after);
}

#[test]
fn a_present_costs_its_price_and_one_they_like_means_more() {
    let cfg = fast();
    let prices: Vec<u32> = GIFTS.iter().map(|&g| cfg.people.present(g).price).collect();
    assert_eq!(prices, [15, 20, 30, 35, 45, 60]);
    for gift in GIFTS {
        let p = cfg.people.present(gift);
        let mut s = town(42, &cfg);
        let ids: Vec<u32> = s.villagers.iter().map(|v| v.id).collect();
        for id in ids {
            let (had, was) = (s.overseer.sprigs(), s.neighbors.friendship(id).points);
            let liked = s.likes(id).contains(&gift);
            assert_eq!(s.give(id, gift, &cfg), Ok(liked));
            assert_eq!(s.overseer.sprigs(), had - p.price);
            let more = s.neighbors.friendship(id).points - was;
            assert_eq!(
                more,
                if liked {
                    p.points * cfg.people.liked_pct / 100
                } else {
                    p.points
                }
            );
        }
    }
}

#[test]
fn one_present_a_day_and_a_refusal_takes_nothing() {
    let cfg = fast();
    let mut s = town(42, &cfg);
    let (a, b) = (s.villagers[0].id, s.villagers[1].id);
    assert_eq!(s.can_give(a, &cfg), Ok(()));
    s.give(a, Gift::Flowers, &cfg).unwrap();
    let before = s.hash();
    assert_eq!(s.can_give(a, &cfg), Err(Refusal::Today));
    assert_eq!(s.give(a, Gift::Scarf, &cfg), Err(Refusal::Today));
    assert_eq!(s.give(9_999, Gift::Book, &cfg), Err(Refusal::NotForSale));
    assert_eq!(s.hash(), before);
    s.give(b, Gift::Flowers, &cfg).unwrap();
    next_day(&mut s, &cfg);
    s.give(a, Gift::Scarf, &cfg).unwrap();
    s.overseer = SimState::new(1, &cfg).unwrap().overseer;
    let poor = s.hash();
    assert_eq!(
        s.give(s.villagers[2].id, Gift::Scarf, &cfg),
        Err(Refusal::NotEnoughSprigs)
    );
    assert_eq!(s.hash(), poor);
}

#[test]
fn what_they_like_shows_once_you_know_them() {
    let cfg = fast();
    let mut s = town(42, &cfg);
    let id = s.villagers[0].id;
    let likes = s.likes(id);
    assert!(s.known_likes(id, &cfg).is_empty(), "not known yet");
    let other = GIFTS.into_iter().find(|g| !likes.contains(g)).unwrap();
    s.give(id, other, &cfg).unwrap();
    assert!(s.known_likes(id, &cfg).is_empty());
    next_day(&mut s, &cfg);
    s.give(id, likes[1], &cfg).unwrap();
    assert_eq!(s.known_likes(id, &cfg), [likes[1]], "found out by giving");
    let id = s.villagers[1].id;
    befriend(&mut s, &cfg, id, 1);
    assert_eq!(s.known_likes(id, &cfg), s.likes(id), "a friend tells you");
}

// ------------------------------------------------------------ hearts

/// How long the town takes over a storehouse the player chose.
fn takes(seed: u64, hearts: u32) -> u32 {
    let cfg = fast();
    let mut s = town(seed, &cfg);
    if hearts > 0 {
        for id in s.villagers.iter().map(|v| v.id).collect::<Vec<_>>() {
            befriend(&mut s, &cfg, id, hearts);
        }
    }
    let id = put_near(&mut s, &cfg, BuildingKind::Storehouse);
    let from = s.tick;
    while !s.buildings.iter().any(|b| b.id == id && b.complete()) {
        s.step(&cfg);
        assert!(s.tick < from + 100_000);
    }
    (s.tick - from) as u32
}

#[test]
fn friends_are_quicker_at_what_you_asked_for() {
    let seeds = [42, 7, 5, 11, 23, 3];
    let sum = |hearts| seeds.iter().map(|&s| takes(s, hearts)).sum::<u32>();
    let (none, one, two) = (sum(0), sum(1), sum(2));
    assert_eq!(none, one, "it takes two hearts");
    // Over 47 islands it is 13 to 15 in a hundred sooner.
    assert!(two * 100 < none * 90, "{two} against {none}");
}

#[test]
fn a_friend_of_three_hearts_gives_something_back() {
    let mut cfg = fast();
    cfg.neighbors.request_daily_ppm = 0;
    let given = |hearts: u32| {
        let mut s = town(42, &cfg);
        for id in s.villagers.iter().map(|v| v.id).collect::<Vec<_>>() {
            befriend(&mut s, &cfg, id, hearts);
        }
        let (mut presents, mut sprigs) = (0, 0);
        for _ in 0..12 {
            let had = s.overseer.sprigs();
            next_day(&mut s, &cfg);
            // Paid just before the page was closed.
            let page = s.overseer.last_payday();
            sprigs += page.amount(Source::Friends);
            presents += s
                .mailbox
                .letters()
                .filter(|l| l.tick == s.tick)
                .filter(|l| matches!(l.body, LetterBody::Present { sprigs, .. } if sprigs > 0))
                .count();
            assert!(s.overseer.sprigs() >= had);
        }
        (presents, sprigs)
    };
    assert_eq!(given(2), (0, 0));
    let (presents, sprigs) = given(3);
    // Eight friends, twelve days: now and then, not every day from each.
    assert!((4..=40).contains(&presents), "{presents}");
    assert!(sprigs >= 5 * presents as u32, "{sprigs}");
}

#[test]
fn a_friend_of_five_hearts_takes_on_one_thing_for_good() {
    let cfg = fast();
    let mut s = town(42, &cfg);
    let ids: Vec<u32> = s.villagers.iter().map(|v| v.id).collect();
    befriend(&mut s, &cfg, ids[0], 4);
    next_day(&mut s, &cfg);
    assert_eq!(s.job(ids[0]), None);
    for &id in &ids[1..4] {
        befriend(&mut s, &cfg, id, 5);
    }
    next_day(&mut s, &cfg);
    let jobs: Vec<Job> = ids[1..4].iter().map(|&id| s.job(id).unwrap()).collect();
    assert!(jobs.contains(&Job::Waters) && jobs.contains(&Job::Cooks));
    let told = |id| {
        s.mailbox
            .letters()
            .any(|l| matches!(l.body, LetterBody::Job { id: i, .. } if i == id))
    };
    assert!(ids[1..4].iter().all(|&id| told(id)), "each says so");
    next_day(&mut s, &cfg);
    s.quiet_day(&cfg);
    let still: Vec<Job> = ids[1..4].iter().map(|&id| s.job(id).unwrap()).collect();
    assert_eq!(jobs, still, "for good");
}

/// How much the food in the fields and the store changes in a day, with two
/// villagers on `job`.
fn food(seed: u64, job: Option<Job>) -> i64 {
    let mut cfg = fast();
    cfg.neighbors.request_daily_ppm = 0;
    // A picnic eats from the store too.
    for k in &mut cfg.gatherings.kinds {
        k.daily_pct = 0;
    }
    let mut s = town(seed, &cfg);
    while s.calendar(&cfg).season == Season::Winter {
        s.quiet_day(&cfg);
    }
    for _ in 0..2 {
        put_near(&mut s, &cfg, BuildingKind::Farm);
    }
    while s.buildings.iter().any(|b| !b.complete()) {
        s.step(&cfg);
    }
    if let Some(job) = job {
        for id in s.villagers.iter().map(|v| v.id).take(2).collect::<Vec<_>>() {
            s.take_on(id, job);
        }
    }
    let grown = |s: &SimState| -> u32 {
        (0..s.world.len())
            .filter(|&i| s.world.terrain_at(i) == terrarium_core::Terrain::Farmland)
            .map(|i| u32::from(s.world.amount_at(i)))
            .sum::<u32>()
            + s.camp.food
    };
    let from = i64::from(grown(&s));
    steps(&mut s, &cfg, cfg.time.ticks_per_day);
    i64::from(grown(&s)) - from
}

#[test]
fn what_they_take_on_brings_in_food() {
    let seeds = [42, 7, 5, 11, 3, 9, 21, 23];
    for job in [Job::Waters, Job::Cooks] {
        let sum = |j| seeds.iter().map(|&s| food(s, j)).sum::<i64>();
        let (with, without) = (sum(Some(job)), sum(None));
        assert!(with > without + 40, "{job:?}: {with} against {without}");
    }
}

#[test]
fn who_leaves_is_forgotten() {
    let mut cfg = fast();
    let mut s = with_beds(42, &cfg);
    let id = s.invite(0, &cfg).unwrap();
    s.give(id, Gift::Book, &cfg).unwrap();
    s.take_on(id, Job::Cooks);
    cfg.life.enabled = true;
    let limit = cfg.life.leave_after_hungry_days * cfg.time.slow_ticks_per_day();
    let v = s.villagers.iter_mut().find(|v| v.id == id).unwrap();
    v.hungry_ticks = 10 * limit;
    v.needs[0] = 0;
    s.camp.food = 0;
    s.quiet_day(&cfg);
    assert!(s.villager(id).is_none());
    assert_eq!(s.job(id), None);
    assert_eq!(s.soul(id), id);
}

// ------------------------------------------------------------ wishes

/// A town with one open wish of `kind`, and whose it is.
fn wishing(kind: RequestKind) -> (SimConfig, SimState, u32) {
    let cfg = asking_only(kind);
    let mut s = with_beds(42, &cfg);
    while s.neighbors.requests().iter().all(|r| r.kind != kind) {
        next_day(&mut s, &cfg);
    }
    let r = s.neighbors.requests().iter().find(|r| r.kind == kind);
    let id = r.unwrap().villager;
    (cfg, s, id)
}

/// Grant the wish with `act`: it pays `price` and gives back only 20.
fn granted(kind: RequestKind, act: impl Fn(&mut SimState, &SimConfig, u32) -> (u32, bool)) {
    let (cfg, mut s, id) = wishing(kind);
    let asked = s.neighbors.requests().len() as u32;
    let (had, was) = (s.overseer.sprigs(), s.neighbors.friendship(id).points);
    let (price, done) = act(&mut s, &cfg, id);
    assert!(done);
    assert!(s.neighbors.request_of(id).is_none(), "{kind:?}");
    let answered = asked - s.neighbors.requests().len() as u32;
    let thanks = answered * cfg.economy.favor;
    assert_eq!(cfg.economy.favor, 20);
    assert_eq!(s.overseer.sprigs(), had - price + thanks, "{kind:?}");
    assert!(price > thanks / answered, "a wish is a real choice");
    assert_eq!(s.earned_today(&cfg).amount(Source::Favors), thanks);
    let more = s.neighbors.friendship(id).points - was;
    assert_eq!(more, cfg.neighbors.request_points);
    // What was a present is not taken back.
    assert_eq!(s.undo(&cfg).ok(), None, "{kind:?}");
}

fn set_near_home(key: &'static str) -> impl Fn(&mut SimState, &SimConfig, u32) -> (u32, bool) {
    move |s, cfg, id| {
        s.overseer.journal.clear();
        let thing = item(cfg, key);
        let tile = s.neighbors.request_of(id).unwrap().tile;
        let (w, h) = (s.world.width(), s.world.height());
        for r in 1..=cfg.neighbors.request_radius {
            let mut near = Vec::new();
            camp::ring(w, h, tile, r, |t| {
                near.push(t);
                false
            });
            for t in near {
                if let Ok(p) = s.place(thing, t, 0, cfg) {
                    let price = cfg.catalog.thing(thing).unwrap().price;
                    // It is theirs now: taking it away pays nothing back.
                    let mut copy = s.clone();
                    assert_eq!(copy.take_away(p, cfg), Some(0));
                    return (price, true);
                }
            }
        }
        (0, false)
    }
}

#[test]
fn a_tree_or_a_bench_near_home_grants_a_wish() {
    granted(RequestKind::Tree, set_near_home("oak"));
    granted(RequestKind::Bench, set_near_home("bench"));
}

#[test]
fn a_hearth_in_their_own_home_grants_a_wish() {
    granted(RequestKind::Hearth, |s, cfg, id| {
        s.overseer.journal.clear();
        let home = s.villager(id).unwrap().home.unwrap();
        s.improve(home, Upgrade::Hearth, cfg).unwrap();
        (cfg.buildings.homes.hearth, true)
    });
}

#[test]
fn an_invitation_grants_the_wish_for_a_neighbor() {
    granted(RequestKind::Neighbor, |s, cfg, _| {
        s.overseer.journal.clear();
        (cfg.people.invite, s.invite(0, cfg).is_ok())
    });
}

#[test]
fn what_is_far_from_home_or_something_else_grants_nothing() {
    let (cfg, mut s, id) = wishing(RequestKind::Bench);
    let home = s.neighbors.request_of(id).unwrap().tile;
    let w = s.world.width();
    let oak = item(&cfg, "oak");
    let bench = item(&cfg, "bench");
    let all = 0..s.world.len() as u32;
    let far = |t: &u32| (12..30).contains(&chebyshev(w, *t, home));
    let mut all = all.filter(far);
    all.find(|&t| s.place(bench, t, 0, &cfg).is_ok()).unwrap();
    let near = |t: &u32| chebyshev(w, *t, home) <= 8;
    let mut all = (0..s.world.len() as u32).filter(near);
    all.find(|&t| s.place(oak, t, 0, &cfg).is_ok()).unwrap();
    assert!(s.neighbors.request_of(id).is_some());
    assert!(s.undo(&cfg).is_ok(), "nobody's present: it can be undone");
}

#[test]
fn nobody_wishes_for_what_cannot_be_given() {
    // A hearth, when every home has one.
    let cfg = asking_only(RequestKind::Hearth);
    let mut s = town(42, &cfg);
    let homes: BTreeSet<u32> = s.villagers.iter().filter_map(|v| v.home).collect();
    for id in homes {
        s.improve(id, Upgrade::Hearth, &cfg).unwrap();
    }
    // A neighbor, with no bed free.
    let mut full = asking_only(RequestKind::Neighbor);
    full.neighbors.town_cap = s.villagers.len() as u32;
    for cfg in [cfg, full] {
        let mut t = s.clone();
        for _ in 0..5 {
            next_day(&mut t, &cfg);
        }
        assert!(t.neighbors.requests().is_empty());
    }
}

#[test]
fn the_shipped_wishes_are_the_new_ones() {
    let cfg = fast();
    use RequestKind::*;
    for p in &cfg.neighbors.personalities {
        let kinds: BTreeSet<RequestKind> = p.requests.iter().map(|r| r.0).collect();
        assert_eq!(kinds, BTreeSet::from([Tree, Bench, Hearth, Neighbor]));
    }
}

// ------------------------------------------------------------ settings, saves

#[test]
fn people_settings_are_validated() {
    let good = SimConfig::embedded().unwrap();
    let broken: [fn(&mut SimConfig); 6] = [
        |c| c.people.postcards = 0,
        |c| c.people.invite = 0,
        |c| c.people.lands = (0, 60),
        |c| {
            c.people.presents.pop();
        },
        |c| c.people.liked_pct = 100,
        |c| c.people.trees = vec!["no_such_thing".into()],
    ];
    for (i, f) in broken.iter().enumerate() {
        let mut c = good.clone();
        f(&mut c);
        assert!(c.validate().is_err(), "case {i} should be rejected");
    }
}

#[test]
fn people_survive_save_and_load() {
    let cfg = fast();
    let mut a = with_beds(42, &cfg);
    let id = a.invite(1, &cfg).unwrap();
    a.give(id, Gift::Kite, &cfg).unwrap();
    a.take_on(id, Job::Waters);
    let mut b = save::decode(&save::encode(&a, 0).unwrap(), &cfg)
        .unwrap()
        .sim;
    assert_eq!(a.hash(), b.hash());
    assert_eq!(a.postcards(&cfg), b.postcards(&cfg));
    assert_eq!((b.soul(id), b.job(id)), (a.soul(id), Some(Job::Waters)));
    assert_eq!(b.can_give(id, &cfg), Err(Refusal::Today));
    steps(&mut a, &cfg, 2_000);
    steps(&mut b, &cfg, 2_000);
    assert_eq!(a.hash(), b.hash());
}

#[test]
fn a_v14_save_loads_with_postcards_waiting() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let loaded = save::decode(V14_FIXTURE, &cfg).expect("the v14 save loads");
    let mut s = loaded.sim;
    assert!(!s.villagers.is_empty() && !s.estate.lots.is_empty());
    for v in &s.villagers {
        assert_eq!(s.soul(v.id), v.id, "everybody is who they were");
        assert_eq!(s.job(v.id), None);
    }
    assert_eq!(s.postcards(&cfg).len(), 2);
    // Wishes from before are let go: nothing can grant them any more.
    use RequestKind::*;
    next_day(&mut s, &cfg);
    let old = [Trees, Food, Land, Company];
    assert!(
        s.neighbors
            .requests()
            .iter()
            .all(|r| !old.contains(&r.kind))
    );
}
