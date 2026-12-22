//! Earning Sprigs by hand: the day's finds, its favorite, its treasure,
//! planting, and paid favors.

use std::collections::HashSet;

use terrarium_core::camp;
use terrarium_core::finds::{FindKind, KINDS, Land, Worth, land_at};
use terrarium_core::overseer::Source;
use terrarium_core::player::{Command, PowerKind};
use terrarium_core::save;
use terrarium_core::{SimConfig, SimState, Terrain};

const V11_FIXTURE: &[u8] = include_bytes!("fixtures/v11_seed42.sav");
const SEEDS: [u64; 4] = [42, 7, 5, 11];

/// A world on twenty-minute days, one tick in, so today's finds are out.
fn today(seed: u64) -> (SimConfig, SimState) {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let mut s = SimState::new(seed, &cfg).unwrap();
    s.step(&cfg);
    (cfg, s)
}

fn next_day(s: &mut SimState, cfg: &SimConfig) {
    let day = s.calendar(cfg).day;
    while s.calendar(cfg).day == day {
        s.step(cfg);
    }
}

fn from_camp(s: &SimState, tile: u32) -> u32 {
    let (a, b) = (s.world.xy(tile as usize), s.world.xy(s.camp.tile as usize));
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))
}

fn earned(s: &SimState, cfg: &SimConfig, from: Source) -> u32 {
    s.earned_today(cfg).amount(from)
}

fn dig_out(s: &mut SimState, cfg: &SimConfig) -> Vec<u32> {
    std::iter::from_fn(|| s.dig(cfg)).collect()
}

// ---------------------------------------------------------------- the day's finds

#[test]
fn eight_things_turn_up_where_they_belong() {
    for seed in SEEDS {
        let (cfg, mut s) = today(seed);
        for _ in 0..5 {
            let items = s.finds.items();
            assert_eq!(items.len(), 8, "seed {seed}");
            let tiles: HashSet<u32> = items.iter().map(|f| f.tile).collect();
            assert_eq!(tiles.len(), 8, "never two on a tile");
            for f in items {
                let t = f.tile as usize;
                assert!(s.world.is_known(t), "never under the fog");
                assert!(s.world.object_at(t).is_none(), "nothing stands on it");
                assert_eq!(land_at(&s.world, t), Some(cfg.finds.def(f.kind).land));
            }
            let near = items.iter().filter(|f| from_camp(&s, f.tile) <= 32).count();
            assert!(near >= 5, "seed {seed}: only {near} near the camp");
            next_day(&mut s, &cfg);
        }
    }
}

#[test]
fn one_lies_on_the_nearest_shore() {
    for seed in SEEDS {
        let (cfg, s) = today(seed);
        let beach = |k: FindKind| cfg.finds.def(k).land == Land::Beach;
        let found: Vec<_> = s.finds.items().iter().filter(|f| beach(f.kind)).collect();
        assert_eq!(found.len(), 1, "seed {seed}");
        assert!(from_camp(&s, found[0].tile) <= 64);
    }
}

#[test]
fn the_same_world_and_day_hide_the_same_things() {
    let ((cfg, mut a), (_, mut b)) = (today(42), today(42));
    let first = a.finds.clone();
    assert!(!first.items().is_empty());
    assert_eq!(first, b.finds);
    next_day(&mut a, &cfg);
    next_day(&mut b, &cfg);
    assert_eq!(a.finds, b.finds);
    assert_ne!(a.finds.items(), first.items(), "new ones each day");
}

#[test]
fn a_find_pays_once_and_is_on_todays_page() {
    let (cfg, mut s) = today(42);
    let mut paid = 0;
    for f in s.finds.items().to_vec() {
        let had = s.overseer.sprigs();
        let due = s.find_pays(f.kind, &cfg);
        assert_eq!(s.pick_find(f.tile, &cfg), Some((f.kind, due)));
        assert_eq!(s.overseer.sprigs(), had + due);
        assert_eq!(s.pick_find(f.tile, &cfg), None, "it is gone");
        assert_eq!(s.overseer.sprigs(), had + due);
        paid += due;
        assert_eq!(earned(&s, &cfg, Source::Finds), paid);
    }
    assert!(paid > 0 && s.finds.items().is_empty());
    // The day turns: the page is kept, and nothing is paid a second time.
    let had = s.overseer.sprigs();
    next_day(&mut s, &cfg);
    let page = s.overseer.last_payday();
    assert_eq!(page.amount(Source::Finds), paid);
    assert_eq!(s.overseer.sprigs(), had + page.total() - paid);
    assert_eq!(earned(&s, &cfg, Source::Finds), 0);
}

#[test]
fn a_full_wallet_stays_at_the_cap() {
    let (cfg, mut s) = today(42);
    s.overseer.grant(99_998, &cfg.economy);
    let f = s.finds.items()[0];
    assert!(s.pick_find(f.tile, &cfg).is_some());
    assert_eq!(s.overseer.sprigs(), 99_999);
}

#[test]
fn todays_favorite_pays_double_and_there_are_two_of_it() {
    let mut favorites = HashSet::new();
    for seed in SEEDS {
        let (cfg, mut s) = today(seed);
        for _ in 0..6 {
            let best = s.finds.favorite().expect("a favorite every day");
            let def = cfg.finds.def(best);
            assert_eq!(def.worth, Worth::Common);
            assert_ne!(def.land, Land::Beach);
            assert_eq!(s.find_pays(best, &cfg), 2 * cfg.finds.common);
            let count = s.finds.items().iter().filter(|f| f.kind == best).count();
            assert!(count >= 2, "seed {seed}: {count} of {best:?}");
            for k in KINDS.into_iter().filter(|&k| k != best) {
                let plain = match cfg.finds.def(k).worth {
                    Worth::Common => 5,
                    Worth::Nice => 12,
                    Worth::Rare => 40,
                };
                assert_eq!(s.find_pays(k, &cfg), plain);
            }
            favorites.insert(format!("{best:?}"));
            next_day(&mut s, &cfg);
        }
    }
    assert_eq!(favorites.len(), 3, "it changes from day to day");
}

#[test]
fn yesterdays_finds_are_replaced_and_never_pile_up() {
    let (cfg, mut s) = today(42);
    let f = s.finds.items()[0];
    s.pick_find(f.tile, &cfg);
    assert_eq!(s.finds.items().len(), 7);
    for _ in 0..3 {
        s.step(&cfg);
    }
    assert_eq!(s.finds.items().len(), 7, "not refilled the same day");
    for _ in 0..4 {
        s.quiet_day(&cfg);
    }
    s.rest_until(s.tick + 10 * u64::from(cfg.time.ticks_per_day));
    s.step(&cfg);
    assert_eq!(s.finds.items().len(), 8, "one day's worth");
}

#[test]
fn moving_the_clock_back_brings_nothing_new() {
    let (cfg, mut s) = today(42);
    assert_eq!(s.finds.items().len(), 8);
    for f in s.finds.items().to_vec() {
        s.pick_find(f.tile, &cfg);
    }
    let zone = s.clock.utc_offset_s;
    s.set_utc_offset(zone - 86_400);
    s.step(&cfg);
    assert!(s.finds.items().is_empty());
    s.set_utc_offset(zone);
    s.step(&cfg);
    assert!(s.finds.items().is_empty());
}

#[test]
fn a_covered_find_moves_to_a_free_spot() {
    let (cfg, mut s) = today(42);
    let inland = |k: FindKind| cfg.finds.def(k).land != Land::Beach;
    let i = s.finds.items().iter().position(|f| inland(f.kind)).unwrap();
    let old = s.finds.items()[i];
    s.world.set_terrain(old.tile as usize, Terrain::Farmland);
    let buried = s.finds.treasure().expect("a treasure every day").tile;
    s.world.set_terrain(buried as usize, Terrain::ShallowWater);
    s.step(&cfg);
    let new = s.finds.items()[i];
    assert_eq!(new.kind, old.kind);
    assert_ne!(new.tile, old.tile);
    assert_eq!(
        land_at(&s.world, new.tile as usize),
        Some(cfg.finds.def(old.kind).land)
    );
    let moved = s.finds.treasure().unwrap().tile;
    assert_ne!(moved, buried);
    assert!(s.world.object_at(moved as usize).is_none());
}

/// Trees are two tiles wide and nearly two tall, so one right beside a
/// thing, or just south of it, would hide it.
#[test]
fn nothing_tall_hides_what_there_is_to_find() {
    for seed in SEEDS {
        let (cfg, mut s) = today(seed);
        for _ in 0..4 {
            let treasure = s.finds.treasure().expect("a treasure every day").tile;
            let tiles = s.finds.items().iter().map(|f| f.tile).chain([treasure]);
            for t in tiles {
                let (x, y) = s.world.xy(t as usize);
                for (dx, dy) in [(-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1), (0, 2)] {
                    let at = (x.checked_add_signed(dx), y + dy);
                    if let (Some(x), y) = at
                        && x < s.world.width()
                        && y < s.world.height()
                    {
                        let there = s.world.object_at(s.world.idx(x, y));
                        assert_eq!(there, None, "seed {seed}: {dx},{dy} of {t}");
                    }
                }
            }
            next_day(&mut s, &cfg);
        }
    }
}

// ---------------------------------------------------------------- the treasure

#[test]
fn each_dig_pays_more_until_it_is_dug_out() {
    for seed in SEEDS {
        let (cfg, mut s) = today(seed);
        let t = s.finds.treasure().expect("a treasure every day");
        assert!(from_camp(&s, t.tile) <= 48);
        assert!(s.finds.items().iter().all(|f| f.tile != t.tile));
        let had = s.overseer.sprigs();
        assert!(!s.hole_open(&cfg));
        assert_eq!(dig_out(&mut s, &cfg), [2, 3, 5, 8, 12]);
        assert_eq!(s.dig(&cfg), None);
        assert!(s.hole_open(&cfg));
        assert_eq!(s.overseer.sprigs(), had + 30);
        assert_eq!(earned(&s, &cfg, Source::Finds), 30);
        next_day(&mut s, &cfg);
        assert!(!s.hole_open(&cfg), "the empty hole closed");
        assert_eq!(s.dig(&cfg), Some(2), "a new one is buried");
    }
}

// ---------------------------------------------------------------- planting

#[test]
fn planted_sprigs_give_double_after_three_days_however_long_you_wait() {
    for wait in [0, 60] {
        let (cfg, mut s) = today(42);
        assert!(!s.plant(&cfg), "no hole yet");
        dig_out(&mut s, &cfg);
        let had = s.overseer.sprigs();
        assert!(s.plant(&cfg));
        assert_eq!(s.overseer.sprigs(), had - 20);
        assert!(!s.plant(&cfg), "one a day");
        for left in (1..=3).rev() {
            let p = s.finds.plantings()[0];
            assert_eq!(s.days_to_ripe(&p, &cfg), left);
            assert_eq!(s.gather(p.tile, &cfg), None, "{left} days to go");
            next_day(&mut s, &cfg);
        }
        for _ in 0..wait {
            s.quiet_day(&cfg);
        }
        s.step(&cfg);
        let p = s.finds.plantings()[0];
        assert_eq!(s.days_to_ripe(&p, &cfg), 0);
        let had = s.overseer.sprigs();
        assert_eq!(s.gather(p.tile, &cfg), Some(40));
        assert_eq!(s.overseer.sprigs(), had + 40);
        assert_eq!(earned(&s, &cfg, Source::Plantings), 20, "only the gain");
        assert_eq!(s.gather(p.tile, &cfg), None);
        assert!(s.finds.plantings().is_empty());
    }
}

#[test]
fn planting_needs_the_sprigs() {
    let (cfg, mut s) = today(42);
    dig_out(&mut s, &cfg);
    // Spend down to less than a planting costs.
    let cost = cfg.powers.cost(PowerKind::Terraform);
    let far = |t: &u32| {
        let i = *t as usize;
        s.world.is_known(i)
            && s.world.terrain_at(i) == Terrain::Grass
            && camp::chebyshev(s.world.width(), *t, s.camp.tile) > 15
    };
    let tile = (0..s.world.len() as u32).find(far).unwrap();
    for i in 0..s.overseer.sprigs() / cost - 1 {
        let raise = i % 2 == 0;
        s.command(Command::Terraform { tile, raise });
        s.step(&cfg);
    }
    let had = s.overseer.sprigs();
    assert!(had < 20);
    assert!(!s.plant(&cfg));
    assert_eq!(s.overseer.sprigs(), had);
    assert!(s.hole_open(&cfg), "the hole waits");
}

// ---------------------------------------------------------------- saves and village life

#[test]
fn finds_digs_and_plantings_survive_a_save() {
    let (cfg, mut s) = today(42);
    dig_out(&mut s, &cfg);
    assert!(s.plant(&cfg));
    next_day(&mut s, &cfg);
    let f = s.finds.items()[0];
    s.pick_find(f.tile, &cfg);
    s.dig(&cfg);
    s.dig(&cfg);
    let bytes = save::encode(&s, 7).unwrap();
    let mut t = save::decode(&bytes, &cfg).unwrap().sim;
    assert_eq!(t.finds, s.finds);
    assert_eq!(t.hash(), s.hash());
    assert_eq!(t.finds.items().len(), 7);
    assert_eq!(t.dig(&cfg), Some(5));
    assert_ne!(t.hash(), s.hash(), "the hash counts the finds");
    s.dig(&cfg);
    for _ in 0..u64::from(cfg.time.ticks_per_day) {
        s.step(&cfg);
        t.step(&cfg);
    }
    assert_eq!(t.hash(), s.hash());
}

#[test]
fn a_v11_save_keeps_everything_and_gets_its_first_finds() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let loaded = save::decode(V11_FIXTURE, &cfg).expect("v11 fixture must load");
    let mut s = loaded.sim;
    // Printed by examples/write_fixture.rs when the fixture was made.
    assert_eq!(loaded.saved_at_unix, 1_796_130_000);
    assert_eq!(s.overseer.sprigs(), 331);
    assert_eq!(
        (s.tick, s.villagers.len(), s.buildings.len()),
        (9_500, 9, 5)
    );
    assert_eq!(s.world.hash(), 0x3AEC_D3BE_13E8_132C);
    assert_eq!(s.mailbox.len(), 2);
    assert_eq!(s.player.pending().count(), 1);
    assert!(s.finds.items().is_empty());
    s.step(&cfg);
    assert_eq!(s.finds.items().len(), 8);
    assert!(s.finds.treasure().is_some());
    let bytes = save::encode(&s, 7).unwrap();
    assert_eq!(
        bytes[4..8],
        save::FORMAT_VERSION.to_le_bytes(),
        "saved in the new format"
    );
}

// ---------------------------------------------------------------- the economy

/// Sixty days of doing everything there is to do by hand, favors aside.
#[test]
fn sixty_busy_days_pay_about_twice_what_the_village_does() {
    for seed in [42, 7] {
        let (cfg, mut s) = today(seed);
        let (mut total, mut finds) = (0, 0);
        for _ in 0..60 {
            s.claim_gift(&cfg);
            for f in s.finds.items().to_vec() {
                s.pick_find(f.tile, &cfg);
            }
            for p in s.finds.plantings().to_vec() {
                s.gather(p.tile, &cfg);
            }
            finds += earned(&s, &cfg, Source::Finds);
            dig_out(&mut s, &cfg);
            s.plant(&cfg);
            next_day(&mut s, &cfg);
            total += s.overseer.last_payday().total();
        }
        let (day, found) = (total / 60, finds / 60);
        println!("seed {seed}: {day} Sprigs a day, {found} of them finds");
        assert!(
            (60..=95).contains(&found),
            "seed {seed}: {found} from finds"
        );
        assert!((210..=280).contains(&day), "seed {seed}: {day} a day");
    }
}
