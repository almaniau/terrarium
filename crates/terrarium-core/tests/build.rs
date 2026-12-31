//! Choosing what the town builds next and where, moving what stands, and
//! undoing changes to the land.

use terrarium_core::camp::{self, BuildingKind};
use terrarium_core::overseer::{Edit, LandBefore};
use terrarium_core::path::beside;
use terrarium_core::place::{Refusal, Undone};
use terrarium_core::player::{Command, Rejection};
use terrarium_core::{SimConfig, SimState, Terrain, save};

const V12_FIXTURE: &[u8] = include_bytes!("fixtures/v12_seed42.sav");
const SEEDS: [u64; 3] = [42, 7, 5];
const KINDS: [BuildingKind; 4] = [
    BuildingKind::Hut,
    BuildingKind::Farm,
    BuildingKind::Well,
    BuildingKind::Storehouse,
];

fn rich(seed: u64) -> (SimConfig, SimState) {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let mut s = SimState::new(seed, &cfg).unwrap();
    s.step(&cfg);
    s.overseer.grant(50_000, &cfg.economy);
    (cfg, s)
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

fn site(s: &mut SimState, kind: BuildingKind, cfg: &SimConfig) -> u32 {
    near_camp(s, 22)
        .into_iter()
        .find(|&t| s.can_build(kind, t, None, cfg).is_ok())
        .expect("there is room somewhere")
}

fn steps(s: &mut SimState, cfg: &SimConfig, n: u32) {
    for _ in 0..n {
        s.step(cfg);
    }
}

/// Run until building `id` stands.
fn raise(s: &mut SimState, id: u32, cfg: &SimConfig) {
    for _ in 0..400_000 {
        if s.buildings.iter().any(|b| b.id == id && b.complete()) {
            return;
        }
        s.step(cfg);
    }
    panic!("building {id} was never finished");
}

fn kind_and_tile(s: &SimState, id: u32) -> (BuildingKind, u32) {
    let b = s.buildings.iter().find(|b| b.id == id).unwrap();
    (b.kind, b.tile)
}

fn fields(s: &SimState, farm: u32) -> Vec<u32> {
    let mut f = camp::around(&s.world, BuildingKind::Farm, farm);
    f.retain(|&t| s.world.terrain_at(t as usize) == Terrain::Farmland);
    f
}

fn food_on(s: &SimState, tiles: &[u32]) -> u32 {
    let on = |&t: &u32| u32::from(s.world.amount_at(t as usize));
    tiles.iter().map(on).sum()
}

// ---------------------------------------------------------------- choosing

#[test]
fn a_chosen_building_costs_sprigs_and_no_materials_and_gets_built() {
    for kind in KINDS {
        let (cfg, mut s) = rich(42);
        let tile = site(&mut s, kind, &cfg);
        let had = (s.overseer.sprigs(), s.camp.wood, s.camp.stone);
        let id = s.build(kind, tile, &cfg).unwrap();
        let price = kind.cost(&cfg.buildings).price;
        assert!(price > 0);
        assert_eq!(s.overseer.sprigs(), had.0 - price);
        assert_eq!((s.camp.wood, s.camp.stone), (had.1, had.2));
        raise(&mut s, id, &cfg);
        assert_eq!(kind_and_tile(&s, id), (kind, tile));
        if kind == BuildingKind::Farm {
            assert!(fields(&s, tile).len() as u32 >= cfg.buildings.farm_min_fields);
        }
    }
}

#[test]
fn building_without_enough_sprigs_takes_nothing() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let mut s = SimState::new(42, &cfg).unwrap();
    s.step(&cfg);
    let tile = site(&mut s, BuildingKind::Storehouse, &cfg);
    let (had, before) = (s.overseer.sprigs(), s.hash());
    assert!(had < BuildingKind::Storehouse.cost(&cfg.buildings).price);
    assert_eq!(
        s.build(BuildingKind::Storehouse, tile, &cfg),
        Err(Refusal::NotEnoughSprigs)
    );
    assert_eq!(s.hash(), before);
}

#[test]
fn asking_whether_it_fits_changes_nothing() {
    let (cfg, mut s) = rich(7);
    let before = s.hash();
    for t in near_camp(&s, 16) {
        for kind in KINDS {
            let _ = s.can_build(kind, t, None, &cfg);
        }
    }
    assert_eq!(s.hash(), before);
}

#[test]
fn wrong_spots_are_refused_for_their_reason() {
    let (cfg, mut s) = rich(42);
    let all = 0..s.world.len() as u32;
    let find = |s: &SimState, f: &dyn Fn(&SimState, usize) -> bool| {
        near_camp(s, 60)
            .into_iter()
            .find(|&t| s.world.is_known(t as usize) && f(s, t as usize))
            .unwrap()
    };
    let water = find(&s, &|s, i| s.world.terrain_at(i).is_water());
    let trees = find(&s, &|s, i| s.world.terrain_at(i) == Terrain::Forest);
    let unseen = all
        .clone()
        .find(|&t| !s.world.is_known(t as usize))
        .unwrap();
    let far = s.world.len() as u32 + 5;
    let well = BuildingKind::Well;
    let fire = s.camp.tile;
    let open = |&t: &u32| {
        let i = t as usize;
        matches!(s.world.terrain_at(i), Terrain::Grass | Terrain::Sand)
            && s.world.object_at(i).is_none()
    };
    let beside = camp::neighbors8(&s.world, fire).into_iter().find(open);
    let beside = beside.unwrap();
    for (tile, why) in [
        (water, Refusal::Water),
        (trees, Refusal::Wild),
        (unseen, Refusal::Unseen),
        (far, Refusal::OffTheMap),
        (fire, Refusal::Taken),
        (beside, Refusal::Taken),
    ] {
        assert_eq!(s.can_build(well, tile, None, &cfg), Err(why), "{tile}");
        assert_eq!(s.build(well, tile, &cfg), Err(why));
    }
    let away = near_camp(&s, 40).into_iter().rev();
    let reasons: Vec<_> = away
        .take(300)
        .map(|t| s.can_build(well, t, None, &cfg))
        .collect();
    assert!(reasons.contains(&Err(Refusal::TooFar)));
    assert!(!reasons.contains(&Ok(())));
}

#[test]
fn a_bought_farm_is_one_more_than_the_town_builds_by_itself() {
    let (cfg, mut s) = rich(42);
    let people = 2 * cfg.buildings.villagers_per_farm;
    let everyone_housed = |s: &mut SimState| {
        for v in &mut s.villagers {
            v.home = Some(0);
        }
    };
    let tile = site(&mut s, BuildingKind::Farm, &cfg);
    s.build(BuildingKind::Farm, tile, &cfg).unwrap();
    while (s.villagers.len() as u32) < people {
        let v = s.villagers[0].clone();
        s.villagers.push(v);
    }
    everyone_housed(&mut s);
    let wanted = camp::wanted_building(
        &s.buildings,
        &s.estate.bought(),
        &s.villagers,
        &cfg.buildings,
    );
    assert_eq!(
        wanted,
        Some(BuildingKind::Farm),
        "its own farms still to come"
    );
}

/// Food in the store with one more storehouse than without, on average over
/// the last two of `days`, for towns from `seeds`.
fn kept_more(seeds: std::ops::Range<u64>, away: bool) -> Vec<i64> {
    let one = move |seed: u64, more: bool| {
        let (cfg, mut s) = rich(seed);
        if more {
            let tile = site(&mut s, BuildingKind::Storehouse, &cfg);
            let id = s.build(BuildingKind::Storehouse, tile, &cfg).unwrap();
            raise(&mut s, id, &cfg);
        }
        let day = cfg.time.ticks_per_day;
        if away {
            (0..6).for_each(|_| s.quiet_day(&cfg));
            return i64::from(s.camp.food);
        }
        steps(&mut s, &cfg, 4 * day);
        let mut sum = 0;
        for _ in 0..20 {
            steps(&mut s, &cfg, day / 10);
            sum += i64::from(s.camp.food);
        }
        sum / 20
    };
    let all: Vec<_> = seeds
        .map(|seed| std::thread::spawn(move || one(seed, true) - one(seed, false)))
        .collect();
    all.into_iter().map(|t| t.join().unwrap()).collect()
}

#[test]
fn a_storehouse_keeps_more_food_in_reserve() {
    for away in [false, true] {
        let more = kept_more(50..58, away);
        let mean = more.iter().sum::<i64>() / more.len() as i64;
        assert!(mean >= 12, "away {away}: {more:?}");
    }
}

#[test]
fn nobody_is_walled_in_by_what_is_chosen() {
    for seed in SEEDS {
        let (cfg, mut s) = rich(seed);
        for (i, t) in near_camp(&s, 14).into_iter().enumerate() {
            let _ = s.build(KINDS[i % 4], t, &cfg);
        }
        assert!(s.buildings.len() > 4, "seed {seed}");
        s.step(&cfg);
        let from = camp::neighbors8(&s.world, s.camp.tile);
        let mut open: Vec<u32> = from
            .into_iter()
            .filter(|&t| terrarium_core::path::passable(&s.world, t))
            .collect();
        let mut seen: std::collections::HashSet<u32> = open.iter().copied().collect();
        while let Some(t) = open.pop() {
            for n in camp::neighbors8(&s.world, t) {
                if terrarium_core::path::passable(&s.world, n)
                    && s.world.step_ok(t as usize, n as usize)
                    && seen.insert(n)
                {
                    open.push(n);
                }
            }
        }
        for b in &s.buildings {
            let mut sides = camp::neighbors8(&s.world, b.tile).into_iter();
            assert!(
                sides.any(|n| seen.contains(&n) && beside(&s.world, n, b.tile)),
                "seed {seed}: no way to the {:?} at {}",
                b.kind,
                b.tile
            );
        }
    }
}

#[test]
fn undo_takes_back_a_site_until_it_stands() {
    let (cfg, mut s) = rich(42);
    let tile = site(&mut s, BuildingKind::Well, &cfg);
    let (had, before) = (s.overseer.sprigs(), s.buildings.len());
    let id = s.build(BuildingKind::Well, tile, &cfg).unwrap();
    let price = had - s.overseer.sprigs();
    let undone = Undone::Built {
        kind: BuildingKind::Well,
        back: price,
    };
    assert_eq!(s.undo(&cfg), Ok(undone));
    assert_eq!((s.overseer.sprigs(), s.buildings.len()), (had, before));
    assert!(s.world.object_at(tile as usize).is_none());
    assert_eq!(s.can_build(BuildingKind::Well, tile, None, &cfg), Ok(()));

    let again = s.build(BuildingKind::Well, tile, &cfg).unwrap();
    assert!(again >= id);
    raise(&mut s, again, &cfg);
    assert_eq!(s.undo(&cfg), Err(Refusal::NothingToUndo));
    assert_eq!(kind_and_tile(&s, again).1, tile);
}

// ---------------------------------------------------------------- moving

/// A town with a finished building of `kind`, and its id.
fn standing(kind: BuildingKind, seed: u64) -> (SimConfig, SimState, u32) {
    let (cfg, mut s) = rich(seed);
    let tile = site(&mut s, kind, &cfg);
    let id = s.build(kind, tile, &cfg).unwrap();
    raise(&mut s, id, &cfg);
    (cfg, s, id)
}

fn new_spot(s: &mut SimState, id: u32, cfg: &SimConfig) -> u32 {
    let (kind, tile) = kind_and_tile(s, id);
    near_camp(s, 22)
        .into_iter()
        .rev()
        .find(|&t| t != tile && s.can_build(kind, t, Some(id), cfg).is_ok())
        .expect("somewhere else fits")
}

/// Bare tiles of a hilltop under a building of `kind` on `tile`.
fn hilltops(s: &SimState, kind: BuildingKind, tile: u32) -> Vec<u32> {
    let mut foot = camp::footprint(&s.world, kind, tile);
    foot.retain(|&t| {
        let i = t as usize;
        s.world.is_known(i)
            && s.world.terrain_at(i) == Terrain::Hills
            && s.world.object_at(i).is_none()
    });
    foot
}

/// A hilltop looks like a meadow and is as flat, so it is judged like one: a
/// house was once refused for one tile of it that nobody could see.
#[test]
fn a_hilltop_takes_a_building_like_a_meadow_does() {
    let (mut fine, mut rocks) = (0, 0);
    for seed in SEEDS {
        let (cfg, mut s, id) = standing(BuildingKind::Hut, seed);
        for t in near_camp(&s, 14) {
            let foot = camp::footprint(&s.world, BuildingKind::Hut, t);
            let rock = |&t: &u32| {
                s.world.terrain_at(t as usize) == Terrain::Hills
                    && s.world.object_at(t as usize).is_some()
            };
            if foot.iter().any(rock) {
                let can = s.can_build(BuildingKind::Hut, t, Some(id), &cfg);
                assert!(can.is_err(), "through a rock at {t}, seed {seed}");
                rocks += 1;
                continue;
            }
            let hills = hilltops(&s, BuildingKind::Hut, t);
            if hills.is_empty() {
                continue;
            }
            let can = s.can_build(BuildingKind::Hut, t, Some(id), &cfg);
            for &h in &hills {
                s.world.set_terrain(h as usize, Terrain::Grass);
            }
            let meadow = s.can_build(BuildingKind::Hut, t, Some(id), &cfg);
            for &h in &hills {
                s.world.set_terrain(h as usize, Terrain::Hills);
            }
            assert_eq!(can, meadow, "at {t}, seed {seed}");
            fine += u32::from(can.is_ok());
        }
    }
    assert!(fine > 50 && rocks > 5, "{fine} {rocks}");
}

#[test]
fn a_home_on_a_hilltop_is_lived_in_and_saved() {
    let mut homes = 0;
    for seed in SEEDS {
        let (cfg, mut s, _) = standing(BuildingKind::Hut, seed);
        let lived_in = |s: &SimState| {
            let mut homes = s.buildings.iter();
            homes.find(|b| !b.residents.is_empty()).map(|b| b.id)
        };
        while lived_in(&s).is_none() {
            s.step(&cfg);
        }
        let id = lived_in(&s).unwrap();
        let spot = near_camp(&s, 14).into_iter().find(|&t| {
            !hilltops(&s, BuildingKind::Hut, t).is_empty()
                && s.can_build(BuildingKind::Hut, t, Some(id), &cfg).is_ok()
        });
        let Some(spot) = spot else { continue };
        s.move_building(id, spot, &cfg).unwrap();
        let mut slept = false;
        for _ in 0..3 * cfg.time.ticks_per_day {
            s.step(&cfg);
            slept |= s
                .villagers
                .iter()
                .any(|v| v.home == Some(id) && v.sleeping && beside(&s.world, v.tile, spot));
        }
        assert!(slept, "nobody sleeps there, seed {seed}");
        assert_eq!(kind_and_tile(&s, id).1, spot);
        let kept = save::encode(&s, 0).unwrap();
        let mut again = save::decode(&kept, &cfg).unwrap().sim;
        assert_eq!(again.hash(), s.hash());
        steps(&mut s, &cfg, 500);
        steps(&mut again, &cfg, 500);
        assert_eq!(again.hash(), s.hash());
        homes += 1;
    }
    assert!(homes > 0, "no hilltop near any town");
}

#[test]
fn moving_a_home_takes_its_people_along() {
    for seed in SEEDS {
        let (cfg, mut s, id) = standing(BuildingKind::Hut, seed);
        for _ in 0..100_000 {
            let lived_in = s
                .buildings
                .iter()
                .any(|b| b.id == id && !b.residents.is_empty());
            if lived_in && s.villagers.iter().any(|v| v.home == Some(id) && v.sleeping) {
                break;
            }
            s.step(&cfg);
        }
        let from = kind_and_tile(&s, id).1;
        let to = new_spot(&mut s, id, &cfg);
        let had = s.overseer.sprigs();
        let residents = s
            .buildings
            .iter()
            .find(|b| b.id == id)
            .unwrap()
            .residents
            .clone();
        s.move_building(id, to, &cfg).unwrap();
        assert_eq!(s.overseer.sprigs(), had - cfg.buildings.move_price);
        assert_eq!(kind_and_tile(&s, id).1, to);
        let b = s.buildings.iter().find(|b| b.id == id).unwrap();
        assert_eq!(b.residents, residents);
        for t in camp::footprint(&s.world, BuildingKind::Hut, from) {
            if !camp::covers(&s.world, BuildingKind::Hut, to, t) {
                assert!(s.world.object_at(t as usize).is_none());
                assert!(
                    s.villagers.iter().all(|v| v.tile != t),
                    "seed {seed}: left behind"
                );
            }
        }
        for t in camp::footprint(&s.world, BuildingKind::Hut, to) {
            assert!(s.world.object_at(t as usize).is_some());
        }
        let people = s.villagers.len();
        steps(&mut s, &cfg, 3 * cfg.time.ticks_per_day);
        assert!(s.villagers.len() >= people, "seed {seed}: nobody is lost");
        s.validate().unwrap();
    }
}

#[test]
fn moving_a_farm_takes_its_fields_and_food_along() {
    let (cfg, mut s, id) = standing(BuildingKind::Farm, 42);
    let from = kind_and_tile(&s, id).1;
    let old = fields(&s, from);
    for &t in &old {
        s.world.grow_crop(t as usize, 3, cfg.buildings.crops.max);
    }
    let food = food_on(&s, &old);
    let to = new_spot(&mut s, id, &cfg);
    s.move_building(id, to, &cfg).unwrap();
    let new = fields(&s, to);
    assert!(new.len() as u32 >= cfg.buildings.farm_min_fields);
    assert_eq!(food_on(&s, &new), food);
    let left = old.iter().filter(|t| !new.contains(t));
    for &t in left {
        assert_eq!(s.world.terrain_at(t as usize), Terrain::Grass);
        assert_eq!(s.world.amount_at(t as usize), 0);
    }
    assert!(s.world.availability_consistent());
    steps(&mut s, &cfg, cfg.time.ticks_per_day);
}

#[test]
fn an_old_barn_leaves_no_field_behind_where_it_stood() {
    let (cfg, mut s, id) = standing(BuildingKind::Farm, 42);
    let from = kind_and_tile(&s, id).1;
    // Barns were one tile once, and what they tilled came to lie under them.
    let under = camp::footprint(&s.world, BuildingKind::Farm, from);
    s.world.set_terrain(under[0] as usize, Terrain::Farmland);
    let to = new_spot(&mut s, id, &cfg);
    s.move_building(id, to, &cfg).unwrap();
    let new = fields(&s, to);
    for t in under.into_iter().filter(|t| !new.contains(t)) {
        assert_eq!(s.world.terrain_at(t as usize), Terrain::Grass);
    }
    assert!(s.world.availability_consistent());
}

#[test]
fn undo_moves_it_back_and_pays_back() {
    for kind in KINDS {
        let (cfg, mut s, id) = standing(kind, 42);
        let from = kind_and_tile(&s, id).1;
        let had = s.overseer.sprigs();
        let to = new_spot(&mut s, id, &cfg);
        s.move_building(id, to, &cfg).unwrap();
        let undone = Undone::Shifted {
            kind,
            back: cfg.buildings.move_price,
        };
        assert_eq!(s.undo(&cfg), Ok(undone));
        assert_eq!(kind_and_tile(&s, id).1, from);
        assert_eq!(s.overseer.sprigs(), had);
    }
}

#[test]
fn moving_is_free_and_as_often_as_one_likes() {
    let (cfg, mut s, id) = standing(BuildingKind::Well, 42);
    let from = kind_and_tile(&s, id).1;
    s.overseer = SimState::new(42, &cfg).unwrap().overseer;
    let had = s.overseer.sprigs();
    let to = new_spot(&mut s, id, &cfg);
    for tile in [to, from, to, to, from] {
        assert_eq!(s.move_building(id, tile, &cfg), Ok(()));
        assert_eq!(kind_and_tile(&s, id).1, tile);
    }
    assert_eq!(s.overseer.sprigs(), had);
}

#[test]
fn a_building_moves_while_it_is_still_being_built() {
    for kind in KINDS {
        let (cfg, mut s) = rich(42);
        let tile = site(&mut s, kind, &cfg);
        let id = s.build(kind, tile, &cfg).unwrap();
        // Until something has been brought, and somebody works on it.
        let begun = |s: &SimState| {
            let b = s.buildings.iter().find(|b| b.id == id).unwrap();
            b.progress > 0 && !b.complete()
        };
        for _ in 0..200_000 {
            if begun(&s) {
                break;
            }
            s.step(&cfg);
        }
        assert!(begun(&s), "{kind:?}");
        let before = s.buildings.iter().find(|b| b.id == id).unwrap().clone();
        let to = new_spot(&mut s, id, &cfg);
        s.move_building(id, to, &cfg).unwrap();
        let after = s.buildings.iter().find(|b| b.id == id).unwrap().clone();
        assert_eq!(after, camp::Building { tile: to, ..before }, "all is kept");
        raise(&mut s, id, &cfg);
        assert_eq!(kind_and_tile(&s, id).1, to);
        s.validate().unwrap();
    }
}

#[test]
fn moving_a_farm_site_leaves_the_fields_of_others_alone() {
    let (cfg, mut s, farm) = standing(BuildingKind::Farm, 42);
    let theirs = fields(&s, kind_and_tile(&s, farm).1);
    let tile = site(&mut s, BuildingKind::Farm, &cfg);
    let id = s.build(BuildingKind::Farm, tile, &cfg).unwrap();
    let to = new_spot(&mut s, id, &cfg);
    s.move_building(id, to, &cfg).unwrap();
    assert_eq!(fields(&s, kind_and_tile(&s, farm).1), theirs);
    assert!(
        fields(&s, to).is_empty(),
        "nothing is tilled before it stands"
    );
}

/// The town by itself grows this far from the fire.
const TOWN: u32 = 32;

#[test]
fn a_building_goes_as_far_as_the_town_can_grow() {
    let mut beyond = 0;
    for seed in SEEDS {
        let (cfg, mut s, id) = standing(BuildingKind::Hut, seed);
        let w = s.world.width();
        let fire = s.camp.tile;
        let far = |t: &u32| camp::chebyshev(w, *t, fire) > cfg.buildings.crowded_radius;
        let spots: Vec<u32> = near_camp(&s, TOWN + 6).into_iter().filter(far).collect();
        let mut to = None;
        for t in spots {
            if s.can_build(BuildingKind::Hut, t, Some(id), &cfg).is_ok() {
                assert!(camp::chebyshev(w, t, fire) <= TOWN);
                to = Some(t);
            }
        }
        let Some(to) = to else { continue };
        beyond += 1;
        s.move_building(id, to, &cfg).unwrap();
        let people = s.villagers.len();
        steps(&mut s, &cfg, 3 * cfg.time.ticks_per_day);
        assert!(s.villagers.len() >= people, "seed {seed}: nobody is lost");
        let slept = s.buildings.iter().find(|b| b.id == id).unwrap();
        assert!(!slept.residents.is_empty(), "seed {seed}: it is lived in");
    }
    assert!(beyond > 0, "there is room out there somewhere");
}

// ---------------------------------------------------------------- the land

/// Everything about the land that shaping it can change.
fn land(s: &SimState) -> Vec<(u8, Terrain, u8, u8)> {
    let w = &s.world;
    let of = |i| {
        (
            w.elevation_at(i),
            w.terrain_at(i),
            w.amount_at(i),
            w.wood_at(i),
        )
    };
    (0..w.len()).map(of).collect()
}

/// Open ground away from the town and its people.
fn far_grass(s: &SimState) -> u32 {
    near_camp(s, 50)
        .into_iter()
        .rev()
        .find(|&t| {
            s.world.is_known(t as usize)
                && s.world.terrain_at(t as usize) == Terrain::Grass
                && s.villagers
                    .iter()
                    .all(|v| camp::chebyshev(s.world.width(), v.tile, t) > 8)
        })
        .unwrap()
}

/// What raising or lowering land at a click left in an old save's journal.
fn an_old_stroke(s: &mut SimState, tile: u32, by: i32) {
    let i = tile as usize;
    let world = &mut s.world;
    let was = LandBefore {
        tile,
        elevation: world.elevation_at(i),
        terrain: world.terrain_at(i),
        resource: world.resource_at(i),
        amount: world.amount_at(i),
        wood: world.wood_at(i),
    };
    world.set_elevation(i, (i32::from(was.elevation) + by) as u8);
    world.refresh_passage();
    let was = vec![was];
    s.overseer.journal.push(Edit::Land { paid: 10, was });
}

#[test]
fn undo_still_brings_back_land_shaped_in_an_old_game() {
    let (cfg, mut s) = rich(42);
    let tile = far_grass(&s);
    let mut seen = vec![(land(&s), s.overseer.sprigs())];
    for by in [20, -20, -20] {
        an_old_stroke(&mut s, tile, by);
        seen.push((land(&s), s.overseer.sprigs()));
    }
    while seen.len() > 1 {
        let (now, had) = seen.pop().unwrap();
        assert_eq!((land(&s), s.overseer.sprigs()), (now, had));
        assert_eq!(s.undo(&cfg), Ok(Undone::Land { back: 10 }));
        assert_eq!(land(&s), seen.last().unwrap().0);
        assert_eq!(s.overseer.sprigs(), had + 10);
        for one in &mut seen {
            one.1 = had + 10;
        }
        assert!(s.world.availability_consistent());
    }
}

#[test]
fn undoing_land_leaves_what_was_built_on_it_since() {
    let (cfg, mut s) = rich(42);
    let tile = site(&mut s, BuildingKind::Well, &cfg);
    an_old_stroke(&mut s, tile, 1);
    let id = s.build(BuildingKind::Well, tile, &cfg).unwrap();
    raise(&mut s, id, &cfg);
    let height = s.world.elevation_at(tile as usize);
    let _ = s.undo(&cfg);
    assert_eq!(s.world.elevation_at(tile as usize), height);
    assert!(s.world.object_at(tile as usize).is_some());
}

// ---------------------------------------------------------------- old powers

#[test]
fn gifts_and_blessings_are_gone_and_take_nothing() {
    let (cfg, mut s) = rich(42);
    let had = (s.overseer.sprigs(), s.camp.food, s.camp.wood);
    s.command(Command::DropCache);
    s.command(Command::BlessHarvest);
    s.step(&cfg);
    let said: Vec<_> = s.take_outcomes().iter().map(|o| o.result).collect();
    assert_eq!(said, [Err(Rejection::Retired); 2]);
    assert_eq!((s.overseer.sprigs(), s.camp.food, s.camp.wood), had);
    assert!(s.player.effects().is_empty());
}

// ---------------------------------------------------------------- saves

#[test]
fn a_v12_save_keeps_everything() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let loaded = save::decode(V12_FIXTURE, &cfg).expect("v12 fixture must load");
    let mut s = loaded.sim;
    // Printed by examples/write_fixture.rs when the fixture was made.
    assert_eq!(loaded.saved_at_unix, 1_796_130_000);
    assert_eq!(s.overseer.sprigs(), 331);
    assert_eq!(
        (s.tick, s.villagers.len(), s.buildings.len()),
        (9_500, 9, 5)
    );
    // As before v25, but its brooks have fords and no bridge came by itself.
    assert_eq!(s.world.hash(), 0x648F_8F8A_E5E8_01C5);
    assert_eq!(s.finds.items().len(), 8);
    assert!(s.estate.lots.is_empty());
    s.step(&cfg);
    assert_eq!(
        s.overseer.sprigs(),
        331,
        "the gift still queued is not paid for"
    );
    let bytes = save::encode(&s, 7).unwrap();
    assert_eq!(
        bytes[4..8],
        save::FORMAT_VERSION.to_le_bytes(),
        "saved in the new format"
    );
}

#[test]
fn what_was_chosen_and_moved_survives_a_save_and_goes_on_the_same() {
    let (cfg, mut s, id) = standing(BuildingKind::Farm, 42);
    let to = new_spot(&mut s, id, &cfg);
    s.move_building(id, to, &cfg).unwrap();
    let tile = site(&mut s, BuildingKind::Well, &cfg);
    s.build(BuildingKind::Well, tile, &cfg).unwrap();
    s.step(&cfg);
    let bytes = save::encode(&s, 1).unwrap();
    let mut t = save::decode(&bytes, &cfg).unwrap().sim;
    assert_eq!(t.hash(), s.hash());
    assert_eq!(t.estate, s.estate);
    steps(&mut s, &cfg, 5_000);
    steps(&mut t, &cfg, 5_000);
    assert_eq!(t.hash(), s.hash());
    assert_eq!(t.undo(&cfg), s.undo(&cfg));
}
