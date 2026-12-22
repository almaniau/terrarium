//! O1: Sprigs, the town's one currency. The village earns them by living,
//! they are paid when the game day turns, and powers are paid with them.

use terrarium_core::camp::{self, BuildingKind};
use terrarium_core::chronicle::Event;
use terrarium_core::overseer::{Charm, Edit, LandBefore, Placed, Source};
use terrarium_core::player::{Command, PowerKind, Rejection};
use terrarium_core::save;
use terrarium_core::villager::Good;
use terrarium_core::{Resource, SimConfig, SimState, Terrain};

const V10_FIXTURE: &[u8] = include_bytes!("fixtures/v10_seed42.sav");

/// A world on twenty-minute days whose people neither come nor go, so a
/// day's earnings can be worked out by hand.
fn steady(seed: u64) -> (SimConfig, SimState) {
    let mut cfg = SimConfig::embedded().unwrap().with_fast_clock();
    cfg.life.enabled = false;
    let s = SimState::new(seed, &cfg).unwrap();
    (cfg, s)
}

/// Step until the next tick would turn the game day.
fn to_last_tick_of_day(s: &mut SimState, cfg: &SimConfig) {
    let day = s.calendar(cfg).day;
    while s.clock.calendar(s.tick + 1, &cfg.time).day == day {
        s.step(cfg);
    }
}

fn village(s: &SimState, cfg: &SimConfig) -> u32 {
    cfg.economy.village + cfg.economy.per_villager * s.villagers.len() as u32
}

// ---------------------------------------------------------------- the wallet

#[test]
fn a_new_world_starts_with_the_configured_sprigs() {
    let (cfg, s) = steady(42);
    assert_eq!(cfg.economy.name, "Sprigs");
    assert!(cfg.economy.start > 0);
    assert_eq!(s.overseer.sprigs(), cfg.economy.start);
}

#[test]
fn the_wallet_holds_no_more_than_the_cap() {
    let (cfg, mut s) = steady(42);
    assert_eq!(cfg.economy.cap, 99_999);
    s.overseer.grant(99_990, &cfg.economy);
    assert_eq!(s.overseer.sprigs(), 99_999);
    s.overseer.grant(u32::MAX, &cfg.economy);
    assert_eq!(s.overseer.sprigs(), 99_999);
    // A payday on a full wallet changes nothing either.
    to_last_tick_of_day(&mut s, &cfg);
    s.step(&cfg);
    assert_eq!(s.overseer.sprigs(), 99_999);
}

#[test]
fn powers_are_paid_in_sprigs_and_refused_without_them() {
    let (cfg, mut s) = steady(42);
    let cost = cfg.powers.cost(PowerKind::Terraform);
    let had = s.overseer.sprigs();
    let w = s.world.width();
    let fire = s.camp.tile;
    let away = |&t: &u32| camp::chebyshev(w, t, fire) > 15 && s.world.is_known(t as usize);
    let grass = |t: &u32| s.world.terrain_at(*t as usize) == Terrain::Grass;
    let tile = (0..s.world.len() as u32).find(|t| away(t) && grass(t));
    let tile = tile.unwrap();
    s.command(Command::Terraform { tile, raise: true });
    s.step(&cfg);
    assert_eq!(s.take_outcomes()[0].result, Ok(()));
    assert_eq!(s.overseer.sprigs(), had - cost);
    for i in 0..had / cost {
        let raise = i % 2 == 1;
        s.command(Command::Terraform { tile, raise });
    }
    s.step(&cfg);
    let left = s.overseer.sprigs();
    assert!(left < cost);
    assert_eq!(
        s.take_outcomes().last().unwrap().result,
        Err(Rejection::NotEnoughSprigs)
    );
}

// ---------------------------------------------------------------- earning

#[test]
fn a_days_earnings_are_paid_when_the_day_turns_and_not_before() {
    let (cfg, mut s) = steady(42);
    to_last_tick_of_day(&mut s, &cfg);
    assert_eq!(s.overseer.sprigs(), cfg.economy.start, "nothing yet");
    let due = s.earned_today(&cfg);
    assert_eq!(due.amount(Source::Village), village(&s, &cfg));

    s.step(&cfg);
    assert_eq!(s.overseer.sprigs(), cfg.economy.start + due.total());
    assert_eq!(*s.overseer.last_payday(), due, "the ledger keeps the day");
    // A new page: only the village itself so far.
    assert_eq!(s.earned_today(&cfg).total(), village(&s, &cfg));

    let after = s.overseer.sprigs();
    for _ in 0..100 {
        s.step(&cfg);
    }
    assert_eq!(s.overseer.sprigs(), after, "once a day");
}

#[test]
fn harvests_and_crafts_pay_for_what_villagers_really_brought_in() {
    let (cfg, mut s) = steady(42);
    let e = &cfg.economy;
    let (mut harvested, mut crafted, mut finished) = (0, 0, 0);
    for _ in 0..6 {
        let (mut crops, mut goods) = (0u32, 0u32);
        let built = |s: &SimState| {
            let done = |e: &&Event| matches!(e, Event::Built { .. });
            s.chronicle.entries().map(|e| &e.event).filter(done).count() as u32
        };
        let built_before = built(&s);
        let day = s.calendar(&cfg).day;
        while s.clock.calendar(s.tick + 1, &cfg.time).day == day {
            let loads: Vec<_> = s.villagers.iter().map(|v| v.carrying).collect();
            let fields: Vec<(usize, u8)> = s
                .buildings
                .iter()
                .filter(|b| b.kind == BuildingKind::Farm && b.complete())
                .flat_map(|b| camp::around(&s.world, b.kind, b.tile))
                .map(|t| t as usize)
                .filter(|&i| s.world.resource_at(i) == Resource::Crop)
                .map(|i| (i, s.world.amount_at(i)))
                .collect();
            s.step(&cfg);
            for (i, n) in fields {
                crops += u32::from(n.saturating_sub(s.world.amount_at(i)));
            }
            for (v, before) in s.villagers.iter().zip(loads) {
                if let Some((g @ (Good::Wood | Good::Stone), n)) = before
                    && !matches!(v.carrying, Some((now, _)) if now == g)
                {
                    goods += u32::from(n);
                }
            }
        }
        let built_today = built(&s) - built_before;
        let page = s.earned_today(&cfg);
        assert_eq!(page.amount(Source::Harvests), crops / e.crops_per_sprig);
        assert_eq!(
            page.amount(Source::Crafts),
            built_today * e.building + goods / e.bundle * e.bundle_pays
        );
        harvested += crops;
        crafted += goods;
        finished += built_today;
        s.step(&cfg);
    }
    // The days above had something of everything, or they prove nothing.
    assert!(
        harvested >= e.crops_per_sprig,
        "{harvested} from the fields"
    );
    assert!(crafted >= e.bundle, "{crafted} wood and stone");
    assert!(finished > 0);
}

#[test]
fn a_traveler_who_comes_to_stay_is_on_the_days_page() {
    let (cfg, mut s) = steady(42);
    s.overseer.grant(1_000, &cfg.economy);
    s.command(Command::SendTraveler);
    s.step(&cfg);
    assert_eq!(s.take_outcomes()[0].result, Ok(()));
    let page = s.earned_today(&cfg);
    assert_eq!(page.amount(Source::Visitors), cfg.economy.traveler);
    assert!(
        cfg.economy.traveler < cfg.powers.cost(PowerKind::Traveler),
        "sending for company is never a way to make money"
    );
}

#[test]
fn the_morning_gift_pays_at_once_and_is_not_paid_again() {
    let (cfg, mut s) = steady(42);
    let had = s.overseer.sprigs();
    assert_eq!(s.claim_gift(&cfg), Some(40));
    assert_eq!(s.overseer.sprigs(), had + 40);
    assert_eq!(s.claim_gift(&cfg), None, "one a day");
    let page = s.earned_today(&cfg);
    assert_eq!(page.amount(Source::Gift), 40);
    assert_eq!(page.total(), village(&s, &cfg) + 40);

    to_last_tick_of_day(&mut s, &cfg);
    let page = s.earned_today(&cfg);
    let had = s.overseer.sprigs();
    s.step(&cfg);
    assert_eq!(s.overseer.sprigs(), had + page.total() - 40);
    assert_eq!(s.overseer.last_payday().amount(Source::Gift), 40);
}

// ---------------------------------------------------------------- time away

#[test]
fn every_quiet_day_is_paid() {
    let (cfg, mut s) = steady(42);
    s.step(&cfg);
    let mut had = s.overseer.sprigs();
    for _ in 0..5 {
        s.quiet_day(&cfg);
        let now = s.overseer.sprigs();
        assert_eq!(now, had + s.overseer.last_payday().total());
        assert!(s.overseer.last_payday().amount(Source::Village) > 0);
        had = now;
    }
}

#[test]
fn a_day_that_turns_while_the_world_rests_is_still_paid_once() {
    let (cfg, mut s) = steady(42);
    s.step(&cfg);
    let had = s.overseer.sprigs();
    let due = s.earned_today(&cfg).total();
    assert!(due > 0);
    // The world rests past the turn of the day, as it does when the game
    // was closed for a little longer than it plays back.
    assert!(s.rest_until(s.tick + u64::from(cfg.time.ticks_per_day)));
    s.step(&cfg);
    assert_eq!(s.overseer.sprigs(), had + due);
    s.step(&cfg);
    assert_eq!(s.overseer.sprigs(), had + due, "once");
}

#[test]
fn moving_the_clock_back_and_forth_does_not_pay_twice() {
    let (cfg, mut s) = steady(42);
    to_last_tick_of_day(&mut s, &cfg);
    s.step(&cfg);
    let had = s.overseer.sprigs();
    assert!(had > cfg.economy.start, "the day was paid");
    let home = s.clock.utc_offset_s;
    for _ in 0..3 {
        s.set_utc_offset(home - 3_600);
        s.step(&cfg);
        s.set_utc_offset(home);
        s.step(&cfg);
    }
    assert_eq!(s.overseer.sprigs(), had);
}

// ---------------------------------------------------------------- saves

#[test]
fn a_v10_save_turns_its_influence_into_sprigs() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let loaded = save::decode(V10_FIXTURE, &cfg).expect("v10 fixture must load");
    let mut s = loaded.sim;
    // Printed by examples/write_fixture.rs when the fixture was made, with
    // influence 100 where Sprigs are now.
    assert_eq!(loaded.saved_at_unix, 1_796_130_000);
    assert_eq!(s.overseer.sprigs(), 100);
    assert_eq!(
        (s.tick, s.villagers.len(), s.buildings.len()),
        (9_500, 9, 5)
    );
    assert_eq!(s.world.hash(), 0x3AEC_D3BE_13E8_132C);
    assert_eq!(
        (s.camp.tile, s.camp.food, s.camp.wood, s.camp.stone),
        (82_739, 70, 17, 28)
    );
    assert_eq!(s.mailbox.len(), 2);
    assert_eq!(s.player.effects().len(), 1, "blessing still active");
    assert!(s.player.cooldown_left(PowerKind::Bless, s.tick) > 0);
    assert_eq!(
        s.player.pending().collect::<Vec<_>>(),
        vec![Command::DropCache]
    );
    // Nothing is owned or placed, and no page of the ledger is written.
    assert!(s.overseer.owned.is_empty() && s.overseer.placed.is_empty());
    assert!(s.overseer.journal.is_empty());
    assert_eq!(s.overseer.last_payday().total(), 0);
    // It plays on: the queued power is gone, and takes nothing.
    s.step(&cfg);
    assert_eq!(s.take_outcomes()[0].result, Err(Rejection::Retired));
    assert_eq!(s.overseer.sprigs(), 100, "no payday for the days before");
}

#[test]
fn the_whole_overseer_block_survives_a_save() {
    let (cfg, mut s) = steady(42);
    s.claim_gift(&cfg);
    to_last_tick_of_day(&mut s, &cfg);
    s.step(&cfg);
    for _ in 0..4_000 {
        s.step(&cfg);
    }
    // The parts later steps fill in: they are in the format from the start.
    let bench = Placed {
        id: 3,
        item: 12,
        tile: s.camp.tile + 4,
        turn: 2,
        paid: 60,
    };
    let o = &mut s.overseer;
    o.owned = vec![4, 12];
    o.placed = vec![bench.clone()];
    o.next_placed_id = 4;
    o.charm = Charm {
        score: 77,
        level: 2,
    };
    o.journal = vec![
        Edit::Placed { id: 3 },
        Edit::Moved {
            id: 3,
            tile: 9,
            turn: 1,
        },
        Edit::Removed(bench),
        Edit::Land {
            paid: 10,
            was: vec![LandBefore {
                tile: 8,
                elevation: 120,
                terrain: Terrain::Forest,
                resource: Resource::Berries,
                amount: 3,
                wood: 5,
            }],
        },
        Edit::Built { id: 3 },
        Edit::Shifted { id: 3, tile: 9 },
    ];
    let bytes = save::encode(&s, 7).unwrap();
    let mut t = save::decode(&bytes, &cfg).unwrap().sim;
    assert_eq!(t.overseer, s.overseer);
    assert_eq!(t.hash(), s.hash());
    assert!(s.overseer.sprigs() > 0 && s.overseer.last_payday().total() > 0);
    // A day half done is paid the same after a save.
    for _ in 0..u64::from(cfg.time.ticks_per_day) {
        s.step(&cfg);
        t.step(&cfg);
    }
    assert_eq!(t.overseer, s.overseer);
    assert_eq!(t.hash(), s.hash());
}

#[test]
fn the_hash_counts_the_overseer() {
    let (cfg, s) = steady(42);
    let mut t = s.clone();
    assert_eq!(t.hash(), s.hash());
    t.overseer.grant(1, &cfg.economy);
    assert_ne!(t.hash(), s.hash());
}

// ---------------------------------------------------------------- the economy

/// Sixty days of a village nobody touches beyond claiming the morning gift.
#[test]
fn sixty_days_of_village_life_pay_what_was_planned() {
    for seed in [42, 7] {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut s = SimState::new(seed, &cfg).unwrap();
        let (mut earned, mut people) = (0u32, 0usize);
        for _ in 0..60 {
            s.claim_gift(&cfg);
            to_last_tick_of_day(&mut s, &cfg);
            s.step(&cfg);
            earned += s.overseer.last_payday().total();
            people += s.villagers.len();
        }
        assert_eq!(s.overseer.sprigs(), cfg.economy.start + earned);
        let (day, town) = (earned / 60, people / 60);
        println!("seed {seed}: {day} Sprigs a day in a town of {town}");
        assert!(
            (90..=130).contains(&day),
            "seed {seed}: {day} a day in a town of {town}"
        );
    }
}
