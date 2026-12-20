//! The shop: what is for sale, and putting things into the world.

use std::collections::HashSet;

use terrarium_core::camp::{self, BuildingKind};
use terrarium_core::catalog::{Sale, Thing};
use terrarium_core::passage::Object;
use terrarium_core::path::{Pathfinder, beside};
use terrarium_core::place::{Paid, Refusal, Undone};
use terrarium_core::player::Command;
use terrarium_core::rng::SplitMix64;
use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState, Terrain, save};

const SEEDS: [u64; 4] = [42, 7, 5, 11];

/// A world on twenty-minute days, one tick in, with a full wallet.
fn rich(seed: u64) -> (SimConfig, SimState) {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let mut s = SimState::new(seed, &cfg).unwrap();
    s.step(&cfg);
    s.overseer.grant(50_000, &cfg.economy);
    (cfg, s)
}

fn id(cfg: &SimConfig, key: &str) -> u16 {
    cfg.catalog.things.iter().find(|t| t.key == key).unwrap().id
}

/// Everything has been bought before, so everything is for sale.
fn own_all(s: &mut SimState, cfg: &SimConfig) {
    s.overseer.owned = cfg.catalog.things.iter().map(|t| t.id).collect();
}

/// Tiles around the camp, nearest first.
fn near_camp(s: &SimState, radius: u32) -> Vec<u32> {
    let w = &s.world;
    let mut out = Vec::new();
    for r in 0..=radius {
        camp::ring(w.width(), w.height(), s.camp.tile, r, |t| {
            out.push(t);
            false
        });
    }
    out
}

/// The nearest spot to the camp where `item` can go.
fn spot(s: &mut SimState, item: u16, turn: u8, cfg: &SimConfig) -> u32 {
    near_camp(s, 30)
        .into_iter()
        .find(|&t| s.can_place(item, t, turn, None, cfg).is_ok())
        .expect("there is room somewhere")
}

fn scatter(s: &mut SimState, cfg: &SimConfig, n: usize, seed: u64) {
    let rng = &mut SplitMix64::new(seed);
    let tiles = near_camp(s, 18);
    let things = &cfg.catalog.things;
    for _ in 0..n {
        let t = tiles[rng.below(tiles.len() as u32) as usize];
        let thing = &things[rng.below(things.len() as u32) as usize];
        let turn = rng.below(u32::from(thing.turns)) as u8;
        let _ = s.place(thing.id, t, turn, cfg);
    }
}

/// Every tile something placed covers.
fn covered(s: &SimState, cfg: &SimConfig) -> Vec<u32> {
    let tiles = |p| s.placed_tiles(p, cfg);
    s.overseer.placed.iter().flat_map(tiles).collect()
}

/// What stands where, as the world sees it.
fn blocked(s: &SimState) -> Vec<bool> {
    let stands = |i| s.world.object_at(i).is_some();
    (0..s.world.len()).map(stands).collect()
}

// ---------------------------------------------------------------- what is for sale

#[test]
fn three_specials_a_day_that_change_and_come_back_within_a_week() {
    for seed in SEEDS {
        let (cfg, mut s) = rich(seed);
        let mut days: Vec<Vec<u16>> = Vec::new();
        for _ in 0..21 {
            let today = s.specials(&cfg);
            assert_eq!(today.len(), 3, "seed {seed}");
            for &i in &today {
                assert_eq!(cfg.catalog.thing(i).unwrap().sale, Sale::Special);
                assert!(s.for_sale(i, &cfg));
            }
            let day = s.calendar(&cfg).day;
            while s.calendar(&cfg).day == day {
                assert_eq!(s.specials(&cfg), today, "they hold all day");
                s.rest_until(s.tick + 500);
            }
            days.push(today);
        }
        let fresh = |d: &[Vec<u16>]| d[0].iter().all(|i| !d[1].contains(i));
        assert!(days.windows(2).all(fresh));
        let special = |t: &&Thing| t.sale == Sale::Special;
        for t in cfg.catalog.things.iter().filter(special) {
            let comes = |w: &[Vec<u16>]| w.iter().any(|d| d.contains(&t.id));
            assert!(days.windows(7).all(comes), "seed {seed}: {}", t.name);
        }
    }
}

#[test]
fn seasonal_things_are_for_sale_in_season_and_for_good_once_bought() {
    let (cfg, mut s) = rich(42);
    for _ in 0..20 {
        let now = s.calendar(&cfg).season;
        for t in &cfg.catalog.things {
            match t.sale {
                Sale::Season(x) => assert_eq!(s.for_sale(t.id, &cfg), x == now, "{}", t.name),
                Sale::Always => assert!(s.for_sale(t.id, &cfg)),
                Sale::Special | Sale::Project => {}
            }
        }
        s.rest_until(s.tick + u64::from(cfg.time.ticks_per_day) * 20);
    }
    let now = s.calendar(&cfg).season;
    let of = |f: &dyn Fn(Season) -> bool| {
        let fits = |t: &&Thing| matches!(t.sale, Sale::Season(x) if f(x));
        cfg.catalog.things.iter().find(fits).unwrap().id
    };
    let (here, gone) = (of(&|x| x == now), of(&|x| x != now));
    let t = spot(&mut s, here, 0, &cfg);
    assert_eq!(s.place(gone, t, 0, &cfg), Err(Refusal::NotForSale));
    s.place(here, t, 0, &cfg).unwrap();
    assert_eq!(s.overseer.owned, [here], "bought once, yours to buy");
    s.overseer.owned.push(gone);
    assert!(s.for_sale(here, &cfg) && s.for_sale(gone, &cfg));
    assert!(!s.for_sale(999, &cfg));
}

// ---------------------------------------------------------------- paying

#[test]
fn placing_takes_exactly_the_price_or_nothing() {
    let (cfg, mut s) = rich(42);
    own_all(&mut s, &cfg);
    let bought = |t: &&Thing| t.sale != Sale::Project;
    for t in cfg.catalog.things.iter().filter(bought) {
        let at = spot(&mut s, t.id, 0, &cfg);
        let had = s.overseer.sprigs();
        let n = s.place(t.id, at, 0, &cfg).unwrap();
        assert_eq!(s.overseer.sprigs(), had - t.price, "{}", t.name);
        assert_eq!(s.placed_at(at, &cfg).unwrap().id, n);
        let before = s.hash();
        assert_eq!(s.place(t.id, at, 0, &cfg), Err(Refusal::Taken));
        assert_eq!(s.hash(), before, "a refusal changes nothing");
    }
    let mut poor = SimState::new(42, &cfg).unwrap();
    let lamp = id(&cfg, "lamp");
    let at = spot(&mut poor, lamp, 0, &cfg);
    let before = poor.hash();
    assert!(poor.overseer.sprigs() < 90);
    let got = poor.place(lamp, at, 0, &cfg);
    assert_eq!(got, Err(Refusal::NotEnoughSprigs));
    assert_eq!(poor.hash(), before);
}

#[test]
fn taking_away_pays_all_of_it_back_whatever_the_price_is_now() {
    let (mut cfg, mut s) = rich(42);
    let bench = id(&cfg, "bench");
    let (had, earned) = (s.overseer.sprigs(), s.earned_today(&cfg));
    let at = spot(&mut s, bench, 0, &cfg);
    let n = s.place(bench, at, 0, &cfg).unwrap();
    let i = cfg.catalog.things.iter().position(|t| t.id == bench);
    cfg.catalog.things[i.unwrap()].price = 500;
    assert_eq!(s.take_away(n, &cfg), Some(60));
    assert_eq!(s.overseer.sprigs(), had);
    assert_eq!(s.take_away(n, &cfg), None, "only once");
    assert!(s.placed_at(at, &cfg).is_none());
    assert!(s.world.object_at(at as usize).is_none());
    assert_eq!(s.earned_today(&cfg), earned, "your own money is no income");
}

// ---------------------------------------------------------------- undo

#[test]
fn place_move_turn_take_away_and_undo_bring_back_the_same_world() {
    for seed in SEEDS {
        let (cfg, mut s) = rich(seed);
        own_all(&mut s, &cfg);
        scatter(&mut s, &cfg, 60, seed);
        s.overseer.journal.clear();
        let start = (s.hash(), blocked(&s));
        let rng = &mut SplitMix64::new(seed ^ 9);
        let tiles = near_camp(&s, 16);
        let mut edits = 0;
        for _ in 0..400 {
            if edits == 100 {
                break;
            }
            let t = tiles[rng.below(tiles.len() as u32) as usize];
            let all = s.overseer.placed.len() as u32;
            let some = s.overseer.placed[rng.below(all) as usize].clone();
            let turns = u32::from(cfg.catalog.thing(some.item).unwrap().turns);
            let things = &cfg.catalog.things;
            let done = match rng.below(4) {
                0 | 1 => {
                    let item = things[rng.below(things.len() as u32) as usize].id;
                    s.place(item, t, 0, &cfg).is_ok()
                }
                2 => {
                    let turn = rng.below(turns) as u8;
                    (some.tile, some.turn) != (t, turn)
                        && s.move_placed(some.id, t, turn, &cfg).is_ok()
                }
                _ => all > 5 && s.take_away(some.id, &cfg).is_some(),
            };
            edits += usize::from(done);
        }
        assert!(edits > 40, "seed {seed}: only {edits} edits");
        for _ in 0..edits {
            s.undo(&cfg).unwrap();
        }
        assert_eq!(s.undo(&cfg), Err(Refusal::NothingToUndo));
        assert_eq!((s.hash(), blocked(&s)), start, "seed {seed}");
    }
}

#[test]
fn undo_reaches_back_a_hundred_edits() {
    let (cfg, mut s) = rich(42);
    let path = id(&cfg, "dirt_path");
    let mut n = 0;
    for t in near_camp(&s, 20) {
        n += usize::from(n < 110 && s.place(path, t, 0, &cfg).is_ok());
    }
    assert_eq!(n, 110);
    let back = std::iter::from_fn(|| s.undo(&cfg).ok()).count();
    assert_eq!((back, s.overseer.placed.len()), (100, 10));
}

#[test]
fn undoing_a_removal_costs_what_it_paid_back() {
    let (mut cfg, mut s) = rich(42);
    let bench = id(&cfg, "bench");
    while s.dig(&cfg).is_some() {}
    let at = spot(&mut s, bench, 1, &cfg);
    let n = s.place(bench, at, 1, &cfg).unwrap();
    // Spend all but 5 on a very dear bit of path.
    cfg.catalog.things[0].price = s.overseer.sprigs() - 5;
    let path = cfg.catalog.things[0].id;
    let t = spot(&mut s, path, 0, &cfg);
    s.place(path, t, 0, &cfg).unwrap();
    let placed = s.overseer.placed.clone();
    assert_eq!(s.take_away(n, &cfg), Some(60));
    assert!(s.plant(&cfg), "20 more go into the ground");
    assert_eq!(s.overseer.sprigs(), 45);
    assert_eq!(s.undo(&cfg), Err(Refusal::NotEnoughSprigs));
    s.overseer.grant(20, &cfg.economy);
    let back = Undone::Removed {
        item: bench,
        cost: 60,
    };
    assert_eq!(s.undo(&cfg), Ok(back), "it waited for the Sprigs");
    assert_eq!(s.overseer.sprigs(), 5);
    assert_eq!(s.overseer.placed, placed);
}

#[test]
fn an_edit_that_cannot_be_undone_any_more_is_passed_over() {
    let (cfg, mut s) = rich(42);
    let (bench, path) = (id(&cfg, "bench"), id(&cfg, "dirt_path"));
    let p = spot(&mut s, path, 0, &cfg);
    s.place(path, p, 0, &cfg).unwrap();
    let at = spot(&mut s, bench, 0, &cfg);
    let n = s.place(bench, at, 0, &cfg).unwrap();
    s.take_away(n, &cfg);
    // A field is tilled where the bench stood.
    s.world.sow(at as usize);
    let had = s.overseer.sprigs();
    assert_eq!(s.undo(&cfg), Err(Refusal::Field), "says why once");
    assert_eq!(s.overseer.sprigs(), had, "and costs nothing");
    let next = s.undo(&cfg);
    assert!(
        matches!(next, Ok(Undone::Placed { item, .. }) if item == path),
        "the bench's own placement is passed over too: {next:?}"
    );
}

// ---------------------------------------------------------------- where things go

/// Why nothing can go on `t`, going by the land alone.
fn land_says(s: &SimState, t: u32) -> Option<Refusal> {
    let (w, i) = (&s.world, t as usize);
    let land = w.terrain_at(i);
    if !w.is_known(i) {
        Some(Refusal::Unseen)
    } else if land.is_water() {
        Some(Refusal::Water)
    } else if land == Terrain::Farmland {
        Some(Refusal::Field)
    } else if w.object_at(i) == Some(Object::Structure) {
        Some(Refusal::Taken)
    } else if w.object_at(i).is_some() {
        Some(Refusal::Wild)
    } else if w.crossing_at(i) != 0 || land == Terrain::Mountain {
        Some(Refusal::Ground)
    } else {
        None
    }
}

#[test]
fn every_wrong_spot_is_refused_for_its_reason() {
    let mut met: HashSet<Refusal> = HashSet::new();
    for seed in SEEDS {
        let (cfg, mut s) = rich(seed);
        own_all(&mut s, &cfg);
        let (lamp, path) = (id(&cfg, "lamp"), id(&cfg, "dirt_path"));
        let table = id(&cfg, "picnic_table");
        for t in near_camp(&s, 70) {
            let Some(want) = land_says(&s, t) else {
                continue;
            };
            for item in [lamp, path] {
                let got = s.can_place(item, t, 0, None, &cfg);
                assert_eq!(got, Err(want), "seed {seed}");
            }
            met.insert(want);
        }
        // Two tiles wide at the very edge of the map, and past the end.
        let (edge, beyond) = (s.world.width() - 1, s.world.len() as u32);
        for t in [edge, beyond, u32::MAX] {
            let got = s.can_place(table, t, 0, None, &cfg);
            assert_eq!(got, Err(Refusal::OffTheMap));
        }
        // Not across a ledge.
        let wide = s.world.width();
        for t in near_camp(&s, 40) {
            let level = |t: u32| s.world.level_at(t as usize);
            let four = [t + 1, t + wide, t + wide + 1];
            if four.iter().any(|&u| level(u) != level(t)) {
                assert!(s.can_place(table, t, 0, None, &cfg).is_err());
            }
        }
        // Nor on somebody, though a path may go under them.
        let people: Vec<u32> = s.villagers.iter().map(|v| v.tile).collect();
        for t in people {
            if s.can_place(path, t, 0, None, &cfg).is_ok() {
                let got = s.can_place(lamp, t, 0, None, &cfg);
                assert_eq!(got, Err(Refusal::Somebody));
                met.insert(Refusal::Somebody);
            }
        }
        if let Some(t) = s.finds.treasure() {
            let got = s.can_place(path, t.tile, 0, None, &cfg).unwrap_err();
            assert_eq!(got, land_says(&s, t.tile).unwrap_or(Refusal::Dug));
            met.insert(got);
        }
    }
    for r in [
        Refusal::Unseen,
        Refusal::Water,
        Refusal::Taken,
        Refusal::Wild,
        Refusal::Ground,
        Refusal::Somebody,
        Refusal::Dug,
    ] {
        assert!(met.contains(&r), "never met {r:?}");
    }
}

#[test]
fn a_field_and_a_planting_are_refused() {
    let (cfg, mut s) = rich(42);
    let path = id(&cfg, "dirt_path");
    let t = spot(&mut s, path, 0, &cfg);
    s.world.sow(t as usize);
    let got = s.can_place(path, t, 0, None, &cfg);
    assert_eq!(got, Err(Refusal::Field));
    while s.dig(&cfg).is_some() {}
    assert!(s.plant(&cfg));
    let at = s.finds.plantings()[0].tile;
    let got = s.can_place(path, at, 0, None, &cfg).unwrap_err();
    assert_eq!(got, land_says(&s, at).unwrap_or(Refusal::Dug));
}

#[test]
fn a_thing_can_move_onto_its_own_tiles_but_not_onto_another() {
    let (cfg, mut s) = rich(42);
    let bench = id(&cfg, "bench");
    let tiles = near_camp(&s, 30);
    let mut roomy = |t: u32| {
        [(0, 0), (0, 1), (1, 0)]
            .into_iter()
            .all(|(dx, turn)| s.can_place(bench, t + dx, turn, None, &cfg).is_ok())
    };
    let at = tiles.into_iter().find(|&t| roomy(t)).unwrap();
    let had = s.overseer.sprigs();
    let n = s.place(bench, at, 0, &cfg).unwrap();
    assert_eq!(s.move_placed(n, at, 1, &cfg), Ok(()), "turned in place");
    assert_eq!(s.move_placed(n, at, 0, &cfg), Ok(()));
    assert_eq!(s.move_placed(n, at + 1, 0, &cfg), Ok(()), "one tile over");
    assert!(s.world.object_at(at as usize).is_none());
    assert_eq!(s.overseer.sprigs(), had - 60, "moving is free");
    let other = spot(&mut s, bench, 0, &cfg);
    s.place(bench, other, 0, &cfg).unwrap();
    let before = s.hash();
    assert_eq!(s.move_placed(n, other, 0, &cfg), Err(Refusal::Taken));
    assert_eq!(s.hash(), before);
    assert_eq!(s.placed_at(at + 1, &cfg).unwrap().id, n);
    assert!(s.world.object_at(at as usize + 1).is_some());
}

#[test]
fn a_spot_with_enough_around_it_is_refused() {
    let (mut cfg, mut s) = rich(42);
    cfg.catalog.most_near = 10;
    let path = id(&cfg, "dirt_path");
    for _ in 0..10 {
        let t = spot(&mut s, path, 0, &cfg);
        s.place(path, t, 0, &cfg).unwrap();
    }
    let tiles = near_camp(&s, 12);
    let mut says = |cfg: &SimConfig, moving| -> Vec<_> {
        let mut ask = |&t: &u32| s.can_place(path, t, 0, moving, cfg);
        tiles.iter().map(&mut ask).collect()
    };
    let full = says(&cfg, None);
    assert!(full.iter().all(|r| r.is_err()));
    assert!(full.contains(&Err(Refusal::Crowded)));
    // Moving one does not count it twice.
    assert!(says(&cfg, Some(0)).iter().any(|r| r.is_ok()));
    cfg.catalog.most = 10;
    assert!(says(&cfg, None).contains(&Err(Refusal::TooMany)));
    assert!(says(&cfg, Some(0)).iter().any(|r| r.is_ok()));
}

// ---------------------------------------------------------------- nobody is cut off

/// Who can walk to the fire, and which buildings can be walked to from it.
fn in_reach(s: &SimState) -> (Vec<u32>, Vec<u32>) {
    let w = &s.world;
    let pf = &mut Pathfinder::new(w.len(), 0);
    let fire = s.camp.tile;
    let mut home = |from: u32| {
        from == fire || beside(w, from, fire) || pf.find_beside(w, from, fire, u32::MAX).is_some()
    };
    let mut people = Vec::new();
    for v in &s.villagers {
        if home(v.tile) {
            people.push(v.id);
        }
    }
    let mut houses = Vec::new();
    for b in &s.buildings {
        let mut sides = camp::neighbors8(w, b.tile).into_iter();
        if sides.any(|n| beside(w, n, b.tile) && home(n)) {
            houses.push(b.id);
        }
    }
    (people, houses)
}

/// As many things as you like.
fn no_limit(cfg: &SimConfig) -> SimConfig {
    let mut c = cfg.clone();
    c.catalog.most_near = 10_000;
    c
}

#[test]
fn nobody_is_ever_cut_off_by_what_is_placed() {
    for seed in SEEDS {
        let (cfg, mut s) = rich(seed);
        own_all(&mut s, &cfg);
        for _ in 0..24_000 {
            s.step(&cfg);
        }
        let before = in_reach(&s);
        assert!(!before.0.is_empty(), "seed {seed}");
        // Hedges wherever they are allowed, close to the fire and the homes.
        let (hedge, wild) = (id(&cfg, "hedge"), no_limit(&cfg));
        let mut refused = 0;
        for t in near_camp(&s, 12) {
            let got = s.place(hedge, t, 0, &wild);
            refused += usize::from(got == Err(Refusal::CutsOff));
        }
        assert!(refused > 0, "seed {seed}: never in the way");
        assert!(s.overseer.placed.len() > 40, "seed {seed}");
        assert_eq!(in_reach(&s), before, "seed {seed}");
    }
}

#[test]
fn the_fire_cannot_be_walled_in() {
    let (cfg, mut s) = rich(42);
    own_all(&mut s, &cfg);
    let hedge = id(&cfg, "hedge");
    let fire = s.camp.tile;
    for t in camp::neighbors8(&s.world, fire) {
        let _ = s.place(hedge, t, 0, &cfg);
    }
    assert!(s.overseer.placed.len() > 1);
    let mut sides = camp::neighbors8(&s.world, fire).into_iter();
    assert!(sides.any(|n| beside(&s.world, n, fire)));
    assert_eq!(in_reach(&s).0.len(), s.villagers.len());
}

#[test]
fn a_small_yard_may_be_closed_off_but_not_a_big_one() {
    // A ring of hedges around an empty square of `inside` tiles a side.
    let close = |inside: u32| -> Option<bool> {
        let (cfg, mut s) = rich(42);
        own_all(&mut s, &cfg);
        s.villagers.truncate(1);
        let (hedge, wide, side) = (id(&cfg, "hedge"), s.world.width(), inside + 2);
        let open = |s: &SimState, at: u32| {
            (0..side * side).all(|k| {
                let t = at + k % side + k / side * wide;
                let near = s.villagers.iter().any(|v| v.tile == t);
                land_says(s, t).is_none() && !near && s.finds.treasure().unwrap().tile != t
            })
        };
        let at = near_camp(&s, 40).into_iter().find(|&t| open(&s, t))?;
        let edge = (0..side * side).filter(|k| {
            let (x, y) = (k % side, k / side);
            x == 0 || y == 0 || x == side - 1 || y == side - 1
        });
        let mut all = true;
        for k in edge {
            let t = at + k % side + k / side * wide;
            all &= s.place(hedge, t, 0, &no_limit(&cfg)).is_ok();
        }
        Some(all)
    };
    assert_eq!(close(3), Some(true), "a 3 by 3 yard");
    assert_eq!(close(6), Some(false), "a 6 by 6 field keeps a gap");
}

// ---------------------------------------------------------------- the town keeps growing

/// How many of a full town's buildings find a site, one after the other.
fn room_for(s: &SimState, cfg: &SimConfig) -> usize {
    let pf = &mut Pathfinder::new(s.world.len(), 0);
    let mut w = s.world.clone();
    let mut buildings = s.buildings.clone();
    // As a town of sixteen gets them.
    use BuildingKind::{Farm, Hut, Storehouse, Well};
    let town = [
        Hut, Hut, Hut, Farm, Hut, Hut, Farm, Well, Hut, Storehouse, Hut, Hut, Farm,
    ];
    let mut n = 0;
    for kind in town {
        let Some(tile) = camp::find_site(&w, &s.camp, &buildings, kind, &cfg.buildings, pf) else {
            continue;
        };
        for t in camp::footprint(&w, kind, tile) {
            w.set_structure(t as usize, true);
        }
        n += 1;
        buildings.push(camp::Building {
            id: 1000 + n as u32,
            kind,
            tile,
            progress: 1,
            required: 1,
            capacity: 2,
            residents: Vec::new(),
        });
    }
    n
}

#[test]
fn the_whole_town_still_fits_with_things_packed_around_it() {
    for seed in SEEDS {
        let (cfg, mut s) = rich(seed);
        own_all(&mut s, &cfg);
        let bare = room_for(&s, &cfg);
        scatter(&mut s, &cfg, 2_000, seed);
        let n = s.overseer.placed.len();
        assert!(n > 80, "seed {seed}: {n} placed");
        let left = room_for(&s, &cfg);
        assert!(left >= bare, "seed {seed}: {left} of {bare} fit");
    }
}

/// What the town has built once sixteen people live there and it has had
/// all the wood and stone it wants.
fn grown_up(s: &SimState, cfg: &SimConfig) -> [usize; 4] {
    let mut s = s.clone();
    for _ in 0..40 {
        (s.camp.wood, s.camp.stone, s.camp.food) = (500, 500, 500);
        for b in &mut s.buildings {
            b.progress = b.required;
        }
        if s.villagers.len() < 16 {
            let mut v = s.villagers[0].clone();
            (v.id, v.home, v.partner) = (s.next_villager_id, None, None);
            s.next_villager_id += 1;
            s.villagers.push(v);
        }
        for _ in 0..cfg.buildings.plan_every_ticks {
            s.step(cfg);
        }
    }
    [
        BuildingKind::Hut,
        BuildingKind::Farm,
        BuildingKind::Storehouse,
        BuildingKind::Well,
    ]
    .map(|k| s.buildings.iter().filter(|b| b.kind == k).count())
}

#[test]
fn the_town_grows_to_full_size_around_placed_things() {
    for seed in SEEDS {
        let (cfg, mut s) = rich(seed);
        own_all(&mut s, &cfg);
        let bare = grown_up(&s, &cfg);
        assert_eq!(bare, [8, 3, 1, 1], "seed {seed}");
        scatter(&mut s, &cfg, 2_000, seed);
        assert!(s.overseer.placed.len() > 80, "seed {seed}");
        assert_eq!(grown_up(&s, &cfg), bare, "seed {seed}");
    }
}

#[test]
fn the_town_keeps_room_for_its_next_building() {
    let (cfg, mut s) = rich(42);
    // However much may be placed, and with nowhere else to build.
    let mut tight = no_limit(&cfg);
    tight.buildings.max_radius = 8;
    tight.buildings.crowded_radius = 8;
    let path = id(&cfg, "dirt_path");
    let mut kept = 0;
    for t in near_camp(&s, 12) {
        let got = s.place(path, t, 0, &tight);
        kept += usize::from(got == Err(Refusal::TownNeedsIt));
    }
    assert!(kept > 0);
    let pf = &mut Pathfinder::new(s.world.len(), 0);
    for kind in [BuildingKind::Hut, BuildingKind::Farm, BuildingKind::Well] {
        let cfg = &tight.buildings;
        let site = camp::find_site(&s.world, &s.camp, &s.buildings, kind, cfg, pf);
        assert!(site.is_some(), "{kind:?}");
    }
}

#[test]
fn nothing_is_built_farmed_or_grown_on_a_placed_thing() {
    for seed in SEEDS {
        let (cfg, mut s) = rich(seed);
        own_all(&mut s, &cfg);
        scatter(&mut s, &cfg, 600, seed ^ 1);
        let tiles = covered(&s, &cfg);
        assert!(tiles.len() > 60);
        let lie = |s: &SimState| -> Vec<(Terrain, u8)> {
            let at = |&t: &u32| {
                let i = t as usize;
                (s.world.terrain_at(i), s.world.elevation_at(i))
            };
            tiles.iter().map(at).collect()
        };
        let land = lie(&s);
        let check = |s: &SimState, when: &str| {
            assert!(lie(s) == land, "seed {seed}, {when}: the land changed");
            for b in &s.buildings {
                for t in camp::footprint(&s.world, b.kind, b.tile) {
                    assert!(!tiles.contains(&t), "seed {seed}, {when}: {:?}", b.kind);
                }
            }
            for f in s.finds.items() {
                assert!(!tiles.contains(&f.tile), "seed {seed}, {when}: {f:?}");
            }
        };
        for _ in 0..36_000 {
            s.step(&cfg);
        }
        check(&s, "after three days");
        for _ in 0..60 {
            s.quiet_day(&cfg);
        }
        s.step(&cfg);
        check(&s, "after two months away");
        // Nor do the player's own powers reshape what is under it.
        for &tile in &tiles[..5] {
            s.command(Command::PlantForest { tile });
            s.command(Command::Terraform { tile, raise: true });
            for _ in 0..12_000 {
                s.step(&cfg);
            }
        }
        check(&s, "after planting and shaping");
    }
}

#[test]
fn villagers_walk_over_paths_and_around_everything_else() {
    let (cfg, mut s) = rich(42);
    own_all(&mut s, &cfg);
    scatter(&mut s, &cfg, 600, 3);
    let is_flat = |item| cfg.catalog.thing(item).unwrap().flat;
    let (mut flat, mut stands) = (HashSet::new(), HashSet::new());
    for p in &s.overseer.placed {
        let side = if is_flat(p.item) {
            &mut flat
        } else {
            &mut stands
        };
        side.extend(s.placed_tiles(p, &cfg));
    }
    let mut on_path = 0;
    for _ in 0..24_000 {
        s.step(&cfg);
        for v in &s.villagers {
            assert!(!stands.contains(&v.tile));
            on_path += usize::from(flat.contains(&v.tile));
        }
    }
    assert!(on_path > 0);
}

// ---------------------------------------------------------------- saves

/// The ground's picture is drawn again where something changed (nothing grows
/// through a path), and not for only looking.
#[test]
fn the_ground_is_drawn_again_where_something_was_placed() {
    let (cfg, mut s) = rich(42);
    let path = id(&cfg, "dirt_path");
    let a = spot(&mut s, path, 0, &cfg);
    let chunk = |s: &SimState, t: u32| {
        let (x, y) = s.world.xy(t as usize);
        let c = terrarium_core::world::CHUNK_SIZE;
        s.world.chunk_revision(x / c, y / c)
    };
    let mut was = chunk(&s, a);
    s.can_place(path, a, 0, None, &cfg).unwrap();
    assert_eq!(chunk(&s, a), was, "only looking");
    let n = s.place(path, a, 0, &cfg).unwrap();
    assert_ne!(chunk(&s, a), was, "placed");
    let b = spot(&mut s, path, 0, &cfg);
    was = chunk(&s, b);
    s.move_placed(n, b, 0, &cfg).unwrap();
    assert_ne!(chunk(&s, b), was, "moved");
    was = chunk(&s, a);
    s.undo(&cfg).unwrap();
    assert_ne!(chunk(&s, a), was, "moved back");
    was = chunk(&s, a);
    s.take_away(n, &cfg);
    assert_ne!(chunk(&s, a), was, "taken away");
    was = chunk(&s, a);
    s.undo(&cfg).unwrap();
    assert_ne!(chunk(&s, a), was, "put back");
}

/// A hilltop is as flat as a meadow, so it takes things too; a ramp and bare
/// mountain rock do not.
#[test]
fn hilltops_take_things_but_ramps_and_rock_do_not() {
    let path = 1;
    let (mut hills, mut ramps, mut rock) = (0, 0, 0);
    for seed in SEEDS {
        let (cfg, mut s) = rich(seed);
        for t in near_camp(&s, 30) {
            let i = t as usize;
            let bare = s.world.object_at(i).is_none()
                && s.world.resource_at(i) == terrarium_core::terrain::Resource::None
                && s.world.is_known(i);
            let land = s.world.terrain_at(i);
            if !bare || land.is_water() {
                continue;
            }
            let can = s.can_place(path, t, 0, None, &cfg);
            if s.world.crossing_at(i) != 0 {
                assert_eq!(can, Err(Refusal::Ground), "a ramp at {t}");
                ramps += 1;
            } else if land == Terrain::Mountain {
                assert_eq!(can, Err(Refusal::Ground), "rock at {t}");
                rock += 1;
            } else if land == Terrain::Hills {
                assert_ne!(can, Err(Refusal::Ground), "a hilltop at {t}");
                hills += 1;
            }
        }
    }
    assert!(
        hills > 500 && ramps > 10 && rock > 100,
        "{hills} {ramps} {rock}"
    );
}

#[test]
fn placed_things_survive_a_save_and_the_town_goes_on_the_same() {
    let (cfg, mut s) = rich(42);
    own_all(&mut s, &cfg);
    scatter(&mut s, &cfg, 200, 9);
    assert!(s.overseer.placed.len() > 40);
    s.step(&cfg);
    let bytes = save::encode(&s, 7).unwrap();
    let mut t = save::decode(&bytes, &cfg).unwrap().sim;
    assert_eq!(t.overseer, s.overseer);
    assert_eq!(t.hash(), s.hash());
    t.step(&cfg);
    s.step(&cfg);
    assert_eq!(blocked(&t), blocked(&s));
    let lamp = id(&cfg, "lamp");
    for x in covered(&s, &cfg) {
        assert!(t.can_place(lamp, x, 0, None, &cfg).is_err());
    }
    for _ in 0..24_000 {
        s.step(&cfg);
        t.step(&cfg);
    }
    assert_eq!(t.hash(), s.hash());
    assert_eq!(t.undo(&cfg), s.undo(&cfg));
}

#[test]
fn a_thing_the_shop_no_longer_knows_is_paid_back() {
    let (cfg, mut s) = rich(42);
    let (lamp, bench) = (id(&cfg, "lamp"), id(&cfg, "bench"));
    let b = spot(&mut s, bench, 0, &cfg);
    s.place(bench, b, 0, &cfg).unwrap();
    let a = spot(&mut s, lamp, 0, &cfg);
    s.place(lamp, a, 0, &cfg).unwrap();
    let had = s.overseer.sprigs();
    let bytes = save::encode(&s, 7).unwrap();
    let mut later = cfg.clone();
    later.catalog.things.retain(|t| t.id != lamp);
    let mut t = save::decode(&bytes, &later).unwrap().sim;
    assert_eq!(t.overseer.sprigs(), had + 90);
    assert_eq!(t.overseer.placed.len(), 1);
    assert!(t.world.object_at(a as usize).is_none());
    t.step(&later);
    let next = t.undo(&later);
    assert!(
        matches!(next, Ok(Undone::Placed { item, .. }) if item == bench),
        "the lamp's placement is passed over: {next:?}"
    );
    assert_eq!(t.undo(&later), Err(Refusal::NothingToUndo));
}

// ---------------------------------------------------------------- town projects

const PROJECTS: [(&str, u32); 4] = [
    ("fountain", 500),
    ("pavilion", 1200),
    ("windmill", 2500),
    ("clock_tower", 5000),
];

/// Mark out a site for `key` where there is room.
fn site(s: &mut SimState, key: &str, cfg: &SimConfig) -> u32 {
    let item = id(cfg, key);
    let t = spot(s, item, 0, cfg);
    s.place(item, t, 0, cfg).unwrap()
}

fn paid(s: &SimState, id: u32) -> u32 {
    s.overseer.placed.iter().find(|p| p.id == id).unwrap().paid
}

#[test]
fn a_site_is_free_and_any_amount_up_to_what_is_missing_can_be_paid() {
    for seed in SEEDS {
        let (cfg, mut s) = rich(seed);
        let had = s.overseer.sprigs();
        let f = site(&mut s, "fountain", &cfg);
        assert_eq!((paid(&s, f), s.overseer.sprigs()), (0, had));
        let mut sum = 0;
        for amount in [1, 50, 249, 50] {
            let got = s.pay_towards(f, amount, &cfg);
            let want = Paid {
                amount,
                done: false,
            };
            assert_eq!(got, Ok(want));
            sum += amount;
            assert_eq!((paid(&s, f), s.overseer.sprigs()), (sum, had - sum));
        }
        // More than is missing: it takes only that.
        let rest = Paid {
            amount: 150,
            done: true,
        };
        assert_eq!(s.pay_towards(f, 1_000, &cfg), Ok(rest));
        assert_eq!((paid(&s, f), s.overseer.sprigs()), (500, had - 500));
        // And then nothing.
        assert!(s.pay_towards(f, 50, &cfg).is_err());
        assert_eq!(s.overseer.sprigs(), had - 500);
    }
}

#[test]
fn paying_without_enough_or_for_nothing_takes_nothing() {
    let (mut cfg, mut s) = rich(42);
    let f = site(&mut s, "fountain", &cfg);
    let bench = id(&cfg, "bench");
    let i = cfg.catalog.things.iter().position(|t| t.id == bench);
    cfg.catalog.things[i.unwrap()].price = s.overseer.sprigs() - 49;
    let t = spot(&mut s, bench, 0, &cfg);
    let b = s.place(bench, t, 0, &cfg).unwrap();
    assert_eq!(s.pay_towards(f, 50, &cfg), Err(Refusal::NotEnoughSprigs));
    assert!(s.pay_towards(f, 0, &cfg).is_err());
    assert!(s.pay_towards(b, 10, &cfg).is_err(), "a bench is no project");
    assert!(s.pay_towards(999, 10, &cfg).is_err());
    assert_eq!((paid(&s, f), s.overseer.sprigs()), (0, 49));
}

#[test]
fn the_town_builds_one_at_a_time_and_in_order() {
    let (cfg, mut s) = rich(7);
    // Having had one before changes nothing.
    own_all(&mut s, &cfg);
    for (i, (key, price)) in PROJECTS.into_iter().enumerate() {
        for (k, (other, _)) in PROJECTS.into_iter().enumerate() {
            assert_eq!(
                s.for_sale(id(&cfg, other), &cfg),
                k == i,
                "{other} at {key}"
            );
        }
        assert_eq!(s.next_project(&cfg), Some(id(&cfg, key)));
        let p = site(&mut s, key, &cfg);
        // While it is being built, no other one can start.
        assert!(s.pay_towards(p, price - 1, &cfg).is_ok());
        for (other, _) in PROJECTS {
            let t = near_camp(&s, 9)[200];
            let no = s.place(id(&cfg, other), t, 0, &cfg);
            assert_eq!(no, Err(Refusal::OneAtATime), "{other} at {key}");
        }
        assert_eq!(s.next_project(&cfg), Some(id(&cfg, key)), "still this one");
        assert!(s.pay_towards(p, 1, &cfg).unwrap().done);
    }
    assert_eq!(s.next_project(&cfg), None);
    assert_eq!(s.overseer.placed.len(), 4);
}

#[test]
fn taking_a_site_away_pays_back_all_that_went_in() {
    let (cfg, mut s) = rich(5);
    let had = s.overseer.sprigs();
    let f = site(&mut s, "fountain", &cfg);
    s.pay_towards(f, 50, &cfg).unwrap();
    s.pay_towards(f, 250, &cfg).unwrap();
    assert_eq!(s.take_away(f, &cfg), Some(300));
    assert_eq!(s.overseer.sprigs(), had);
    assert!(s.for_sale(id(&cfg, "fountain"), &cfg), "it can start again");
    // Undoing that puts it back as far along as it was, for the same.
    let put = s.undo(&cfg);
    assert!(matches!(put, Ok(Undone::Removed { cost: 300, .. })));
    assert_eq!((paid(&s, f), s.overseer.sprigs()), (300, had - 300));
    // A finished one pays back everything too, and comes round again.
    s.pay_towards(f, 200, &cfg).unwrap();
    assert_eq!(s.take_away(f, &cfg), Some(500));
    assert_eq!(s.overseer.sprigs(), had);
    assert_eq!(s.next_project(&cfg), Some(id(&cfg, "fountain")));
}

#[test]
fn undo_never_takes_a_project_that_was_paid_into_nor_makes_a_second() {
    let (cfg, mut s) = rich(11);
    // A site nothing went into yet can be undone like anything else.
    site(&mut s, "fountain", &cfg);
    assert!(matches!(s.undo(&cfg), Ok(Undone::Placed { back: 0, .. })));
    assert!(s.overseer.placed.is_empty());
    let f = site(&mut s, "fountain", &cfg);
    s.pay_towards(f, 50, &cfg).unwrap();
    assert_eq!(s.undo(&cfg), Err(Refusal::NothingToUndo));
    assert_eq!(paid(&s, f), 50);
    // Taken away, then started again: the old one does not come back too.
    s.take_away(f, &cfg).unwrap();
    let g = site(&mut s, "fountain", &cfg);
    s.pay_towards(g, 500, &cfg).unwrap();
    assert_eq!(s.undo(&cfg), Err(Refusal::OneAtATime));
    assert_eq!(s.undo(&cfg), Err(Refusal::NothingToUndo));
    assert_eq!(s.overseer.placed.len(), 1);
    // Nor does one half built while the next is under way.
    let p = site(&mut s, "pavilion", &cfg);
    s.pay_towards(p, 50, &cfg).unwrap();
    s.take_away(p, &cfg).unwrap();
    s.take_away(g, &cfg).unwrap();
    let h = site(&mut s, "fountain", &cfg);
    s.pay_towards(h, 50, &cfg).unwrap();
    let sprigs = s.overseer.sprigs();
    assert_eq!(s.undo(&cfg), Err(Refusal::OneAtATime));
    assert_eq!(s.undo(&cfg), Err(Refusal::OneAtATime));
    assert_eq!((s.overseer.placed.len(), s.overseer.sprigs()), (1, sprigs));
}

#[test]
fn a_site_can_move_and_keeps_what_was_paid() {
    let (cfg, mut s) = rich(42);
    let f = site(&mut s, "fountain", &cfg);
    s.pay_towards(f, 250, &cfg).unwrap();
    let item = id(&cfg, "fountain");
    let to = near_camp(&s, 30)
        .into_iter()
        .rev()
        .find(|&t| s.can_place(item, t, 0, Some(f), &cfg).is_ok())
        .unwrap();
    s.move_placed(f, to, 0, &cfg).unwrap();
    assert_eq!((paid(&s, f), s.overseer.placed[0].tile), (250, to));
}

#[test]
fn a_half_paid_project_survives_a_save() {
    let (cfg, mut s) = rich(7);
    let f = site(&mut s, "fountain", &cfg);
    s.pay_towards(f, 333, &cfg).unwrap();
    let mut back = save::decode(&save::encode(&s, 7).unwrap(), &cfg)
        .unwrap()
        .sim;
    assert_eq!(back.overseer, s.overseer);
    assert_eq!(back.next_project(&cfg), Some(id(&cfg, "fountain")));
    let rest = Paid {
        amount: 167,
        done: true,
    };
    assert_eq!(back.pay_towards(f, 250, &cfg), Ok(rest));
}
