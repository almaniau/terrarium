//! M4b: the settlement grows. Tiers, farms and crops, storehouses, wells,
//! the planner that decides what to build next, and naming.

use terrarium_core::camp::{self, Building, BuildingKind};
use terrarium_core::chronicle::Event;
use terrarium_core::save;
use terrarium_core::settlement::{self, NAME_MAX_CHARS, NameError, Tier};
use terrarium_core::terrain::{Resource, Terrain};
use terrarium_core::time::{self, Season};
use terrarium_core::world::ResKind;
use terrarium_core::{SimConfig, SimState};

const V4_FIXTURE: &[u8] = include_bytes!("fixtures/v4_seed42.sav");
const V5_FIXTURE: &[u8] = include_bytes!("fixtures/v5_seed42.sav");

fn new_sim(seed: u64) -> (SimConfig, SimState) {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let s = SimState::new(seed, &cfg).unwrap();
    (cfg, s)
}

/// Births and deaths off, so the population only changes when a test says.
fn quiet_sim(seed: u64) -> (SimConfig, SimState) {
    let (mut cfg, _) = new_sim(seed);
    cfg.life.enabled = false;
    let s = SimState::new(seed, &cfg).unwrap();
    (cfg, s)
}

fn steps(s: &mut SimState, cfg: &SimConfig, n: u64) {
    for _ in 0..n {
        s.step(cfg);
    }
}

/// Step across the next calendar day change.
fn next_day(s: &mut SimState, cfg: &SimConfig) {
    while s.clock.calendar(s.tick + 1, &cfg.time).day == s.calendar(cfg).day {
        s.step(cfg);
    }
    s.step(cfg);
}

fn day_ticks(cfg: &SimConfig) -> u64 {
    u64::from(cfg.time.ticks_per_day)
}

fn done(id: u32, kind: BuildingKind, tile: u32) -> Building {
    Building {
        id,
        kind,
        tile,
        progress: 1,
        required: 1,
        capacity: 0,
        residents: Vec::new(),
    }
}

fn count(buildings: &[Building], kind: BuildingKind) -> usize {
    buildings.iter().filter(|b| b.kind == kind).count()
}

/// Everyone counts as housed, so the planner looks past huts.
fn house_everyone(s: &mut SimState) {
    for v in &mut s.villagers {
        v.home = Some(u32::MAX);
    }
}

/// A farm's fields ring its whole 2 x 2 barn (W1c).
fn fields(s: &SimState, farm: u32) -> Vec<usize> {
    camp::around(&s.world, BuildingKind::Farm, farm)
        .into_iter()
        .map(|t| t as usize)
        .filter(|&i| s.world.terrain_at(i) == Terrain::Farmland)
        .collect()
}

/// The fewest steps between any tile of one footprint and any of another.
fn gap(s: &SimState, a: &[u32], b: &[u32]) -> u32 {
    let w = s.world.width();
    a.iter()
        .flat_map(|&p| {
            b.iter()
                .map(move |&q| (p % w).abs_diff(q % w).max((p / w).abs_diff(q / w)))
        })
        .min()
        .unwrap()
}

/// Run a quiet, housed, well-stocked sim until its first farm is finished.
fn with_farm(seed: u64) -> (SimConfig, SimState, u32) {
    let (cfg, mut s) = quiet_sim(seed);
    house_everyone(&mut s);
    s.camp.wood = 500;
    s.camp.stone = 500;
    s.camp.food = 500;
    for _ in 0..3 * day_ticks(&cfg) {
        s.step(&cfg);
        if let Some(f) = s
            .buildings
            .iter()
            .find(|b| b.kind == BuildingKind::Farm && b.complete())
        {
            let tile = f.tile;
            return (cfg, s, tile);
        }
    }
    panic!("no farm finished within 3 days");
}

// ------------------------------------------------------------ identity

#[test]
fn a_new_world_is_a_named_camp() {
    let (cfg, s) = new_sim(42);
    assert_eq!(s.settlement.tier, Tier::Camp);
    let name = &s.settlement.name;
    assert!(
        name.chars().next().is_some_and(char::is_uppercase),
        "{name}"
    );
    assert_eq!(SimState::new(42, &cfg).unwrap().settlement.name, *name);
    let mut names: Vec<String> = (0..8u64)
        .map(|seed| SimState::new(seed, &cfg).unwrap().settlement.name)
        .collect();
    names.sort();
    names.dedup();
    assert!(names.len() >= 3, "names barely vary: {names:?}");
}

// ------------------------------------------------------------ tiers

#[test]
fn tiers_need_population_and_buildings() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let hamlet = &cfg.settlement.tiers[0];
    let huts = |n: usize| -> Vec<Building> {
        (0..n as u32)
            .map(|i| done(i, BuildingKind::Hut, i))
            .collect()
    };
    let pop = hamlet.population;
    let need = hamlet.huts as usize;
    let tier = |p, b: &[Building]| settlement::evaluate_tier(p, b, &cfg.settlement);
    assert_eq!(tier(pop, &huts(need)), Tier::Hamlet);
    assert_eq!(tier(pop - 1, &huts(need)), Tier::Camp, "too few villagers");
    assert_eq!(tier(pop, &huts(need - 1)), Tier::Camp, "too few huts");
    let mut unfinished = huts(need);
    unfinished[0].progress = 0;
    assert_eq!(tier(pop, &unfinished), Tier::Camp, "sites do not count");
    assert_eq!(
        tier(10_000, &huts(need)),
        Tier::Hamlet,
        "village needs farms"
    );
}

#[test]
fn tier_order_and_names() {
    assert!(Tier::Camp < Tier::Hamlet && Tier::Hamlet < Tier::Village);
    assert!(Tier::Village < Tier::Town && Tier::Town < Tier::City);
    assert_eq!(Tier::Village.name(), "Village");
}

/// A quiet sim that meets the Hamlet requirements.
fn hamlet_ready() -> (SimConfig, SimState) {
    let (cfg, mut s) = quiet_sim(42);
    let req = cfg.settlement.tiers[0].clone();
    let have = s.villagers.len() as u32;
    if req.population > have {
        s.populate(req.population - have, &cfg);
    }
    for _ in 0..req.huts {
        let id = s.next_building_id;
        s.next_building_id += 1;
        let tile = s.camp.tile;
        s.buildings.push(done(id, BuildingKind::Hut, tile));
    }
    (cfg, s)
}

#[test]
fn the_settlement_rises_a_tier_at_day_change_and_it_is_chronicled() {
    let (cfg, mut s) = hamlet_ready();
    steps(&mut s, &cfg, 10);
    assert_eq!(s.settlement.tier, Tier::Camp, "tiers change at day change");
    next_day(&mut s, &cfg);
    assert_eq!(s.settlement.tier, Tier::Hamlet);
    assert!(
        s.chronicle
            .entries()
            .any(|e| e.event == Event::TierReached { tier: Tier::Hamlet })
    );
}

#[test]
fn tiers_never_fall() {
    let (cfg, mut s) = hamlet_ready();
    next_day(&mut s, &cfg);
    assert_eq!(s.settlement.tier, Tier::Hamlet);
    s.villagers.truncate(2);
    next_day(&mut s, &cfg);
    assert_eq!(s.settlement.tier, Tier::Hamlet);
}

#[test]
fn tiers_rise_one_step_a_day() {
    let (cfg, mut s) = hamlet_ready();
    // Enough of everything for a City, all at once.
    s.populate(200, &cfg);
    let mut id = s.next_building_id;
    for kind in [
        BuildingKind::Hut,
        BuildingKind::Farm,
        BuildingKind::Storehouse,
        BuildingKind::Well,
    ] {
        for _ in 0..40 {
            s.buildings.push(done(id, kind, s.camp.tile));
            id += 1;
        }
    }
    s.next_building_id = id;
    for want in [Tier::Hamlet, Tier::Village, Tier::Town, Tier::City] {
        next_day(&mut s, &cfg);
        assert_eq!(s.settlement.tier, want);
    }
}

// ------------------------------------------------------------ planner

#[test]
fn the_planner_wants_huts_first_then_farms_storehouses_and_wells() {
    let (cfg, mut s) = quiet_sim(42);
    let b = &cfg.buildings;
    let want = |s: &SimState| camp::wanted_building(&s.buildings, &[], &s.villagers, b);
    assert_eq!(want(&s), Some(BuildingKind::Hut), "homeless villagers");

    house_everyone(&mut s);
    let pop = s.villagers.len() as u32;
    assert!(pop >= b.villagers_per_farm);
    assert_eq!(want(&s), Some(BuildingKind::Farm));

    let mut id = 100;
    while count(&s.buildings, BuildingKind::Farm) < (pop / b.villagers_per_farm) as usize {
        s.buildings.push(done(id, BuildingKind::Farm, 0));
        id += 1;
    }
    let after_farms = want(&s);
    if pop >= b.villagers_per_storehouse {
        assert_eq!(after_farms, Some(BuildingKind::Storehouse));
    } else {
        assert_ne!(after_farms, Some(BuildingKind::Farm), "enough farms");
    }

    // Plenty of storehouses; farms enough to want a well.
    for _ in 0..10 {
        s.buildings.push(done(id, BuildingKind::Storehouse, 0));
        id += 1;
    }
    while count(&s.buildings, BuildingKind::Farm) < b.farms_per_well as usize {
        s.buildings.push(done(id, BuildingKind::Farm, 0));
        id += 1;
    }
    assert_eq!(want(&s), Some(BuildingKind::Well));
    s.buildings.push(done(id, BuildingKind::Well, 0));
    assert_eq!(want(&s), None, "nothing left to want");

    s.villagers[0].home = None;
    assert_eq!(
        want(&s),
        Some(BuildingKind::Hut),
        "homeless come first again"
    );
}

#[test]
fn villagers_gather_for_the_wanted_building() {
    let (cfg, mut s) = quiet_sim(42);
    house_everyone(&mut s);
    let farm = &cfg.buildings.farm;
    assert_eq!(
        camp::material_need(&s.buildings, &[], &s.villagers, &cfg.buildings),
        (farm.wood, farm.stone)
    );
    // A site in progress: nothing more to gather for.
    s.buildings.push(Building {
        progress: 0,
        ..done(0, BuildingKind::Farm, 0)
    });
    assert_eq!(
        camp::material_need(&s.buildings, &[], &s.villagers, &cfg.buildings),
        (0, 0)
    );
}

// ------------------------------------------------------------ farms

#[test]
fn a_finished_farm_lays_fields_and_is_chronicled() {
    let (cfg, s, farm) = with_farm(42);
    let f = fields(&s, farm);
    assert!(
        f.len() >= cfg.buildings.farm_min_fields as usize,
        "only {} fields",
        f.len()
    );
    for &i in &f {
        assert_eq!(s.world.resource_at(i), Resource::Crop);
    }
    for b in &s.buildings {
        for t in camp::footprint(&s.world, b.kind, b.tile) {
            assert!(!f.contains(&(t as usize)), "a field under a building");
            assert_ne!(
                s.world.terrain_at(t as usize),
                Terrain::Farmland,
                "a {:?} stands on a field",
                b.kind
            );
        }
    }
    assert!(
        !f.contains(&(s.camp.tile as usize)),
        "a field under the fire"
    );
    assert!(s.chronicle.entries().any(|e| e.event
        == Event::Built {
            kind: BuildingKind::Farm
        }));
    assert!(s.world.availability_consistent());
}

#[test]
fn farm_sites_leave_room_for_their_fields() {
    let (cfg, s, farm) = with_farm(7);
    let barn = camp::footprint(&s.world, BuildingKind::Farm, farm);
    assert_eq!(barn.len(), 4, "a barn covers 2 x 2 tiles");
    for b in s.buildings.iter().filter(|b| b.tile != farm) {
        let other = camp::footprint(&s.world, b.kind, b.tile);
        assert!(
            gap(&s, &barn, &other) > cfg.buildings.min_spacing,
            "crowded farm"
        );
    }
    assert!(gap(&s, &barn, &[s.camp.tile]) > cfg.buildings.min_spacing);
}

#[test]
fn crops_grow_each_day_by_season_and_slowly_in_winter() {
    let (cfg, mut s, farm) = with_farm(42);
    s.villagers.clear(); // nobody harvests
    let f = fields(&s, farm);
    let total = |s: &SimState| -> u32 { f.iter().map(|&i| u32::from(s.world.amount_at(i))).sum() };
    assert_eq!(total(&s), 0, "fields start bare");

    next_day(&mut s, &cfg);
    let season = s.calendar(&cfg).season;
    let g = settlement::crop_growth(season, false, &cfg.buildings.crops);
    assert!(g > 0, "{season:?} should grow crops");
    for &i in &f {
        assert_eq!(s.world.amount_at(i), g);
        assert!(s.world.offers(i, ResKind::Food), "ripe crops are food");
    }

    // Skip ahead to late November, then walk into winter a day at a time.
    let late_nov = time::days_from_civil(2026, 11, 28) * 86_400;
    assert!(s.rest_until(s.clock.tick_at(late_nov, &cfg.time)));
    while s.calendar(&cfg).season != Season::Winter {
        next_day(&mut s, &cfg);
    }
    let c = &cfg.buildings.crops;
    let g = settlement::crop_growth(Season::Winter, false, c);
    assert!(g > 0, "winter fields still grow");
    assert!(
        g < settlement::crop_growth(Season::Summer, false, c),
        "but slowly"
    );
    let before: Vec<u32> = f.iter().map(|&i| u32::from(s.world.amount_at(i))).collect();
    next_day(&mut s, &cfg);
    assert_eq!(s.calendar(&cfg).season, Season::Winter);
    let max = u32::from(c.max);
    for (&i, b) in f.iter().zip(before) {
        assert_eq!(u32::from(s.world.amount_at(i)), (b + u32::from(g)).min(max));
    }
}

#[test]
fn a_well_waters_nearby_farms() {
    let (cfg, mut dry, farm) = with_farm(42);
    dry.villagers.clear();
    let mut wet = dry.clone();
    let id = wet.next_building_id;
    wet.next_building_id += 1;
    wet.buildings.push(done(id, BuildingKind::Well, farm));
    let mut far = dry.clone();
    let w = far.world.width();
    let r = cfg.buildings.crops.well_radius + 2;
    let far_tile = if farm % w >= r { farm - r } else { farm + r };
    far.buildings.push(done(id, BuildingKind::Well, far_tile));
    for s in [&mut dry, &mut wet, &mut far] {
        next_day(s, &cfg);
    }
    let season = dry.calendar(&cfg).season;
    let c = &cfg.buildings.crops;
    let f = fields(&dry, farm);
    assert!(settlement::crop_growth(season, true, c) > settlement::crop_growth(season, false, c));
    for &i in &f {
        assert_eq!(
            wet.world.amount_at(i),
            settlement::crop_growth(season, true, c)
        );
        assert_eq!(
            dry.world.amount_at(i),
            settlement::crop_growth(season, false, c)
        );
        assert_eq!(
            far.world.amount_at(i),
            dry.world.amount_at(i),
            "well too far"
        );
    }
}

#[test]
fn villagers_harvest_crops() {
    let (cfg, mut s, farm) = with_farm(42);
    let f = fields(&s, farm);
    next_day(&mut s, &cfg);
    let amounts = |s: &SimState| -> Vec<u8> { f.iter().map(|&i| s.world.amount_at(i)).collect() };
    let mut prev = amounts(&s);
    let mut harvested = false;
    for _ in 0..3 * day_ticks(&cfg) {
        s.camp.food = 0;
        s.step(&cfg);
        let now = amounts(&s);
        harvested |= now.iter().zip(&prev).any(|(n, p)| n < p);
        prev = now;
        if harvested {
            break;
        }
    }
    assert!(harvested, "nobody harvested the fields");
    assert!(s.world.availability_consistent());
}

// ------------------------------------------------------------ storehouses

#[test]
fn deliveries_go_to_the_nearest_store() {
    let (_, s) = quiet_sim(42);
    let w = s.world.width();
    let fire = s.camp.tile;
    let store = if fire % w >= 20 { fire - 20 } else { fire + 20 };
    let near_store = if store % w >= 2 { store - 2 } else { store + 2 };
    let mut b = vec![done(0, BuildingKind::Storehouse, store)];
    assert_eq!(camp::drop_point(w, fire, &b, near_store), store);
    assert_eq!(camp::drop_point(w, fire, &b, fire), fire);
    b[0].progress = 0;
    assert_eq!(
        camp::drop_point(w, fire, &b, near_store),
        fire,
        "unfinished"
    );
    let hut = vec![done(0, BuildingKind::Hut, store)];
    assert_eq!(
        camp::drop_point(w, fire, &hut, near_store),
        fire,
        "huts are not stores"
    );
}

// ------------------------------------------------------------ saves

#[test]
fn v4_saves_migrate_with_a_settlement() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let loaded = save::decode_unmoved(V4_FIXTURE, &cfg).expect("v4 fixture must load");
    let s = &loaded.sim;
    // Printed by examples/write_fixture.rs when the v4 fixture was made.
    assert_eq!(s.world.hash(), 0x20C8_C2A6_C91B_0715);
    assert_eq!(s.villagers.len(), 9);
    assert_eq!(s.chronicle.len(), 2);
    assert_eq!(
        s.settlement.name,
        SimState::new(42, &cfg).unwrap().settlement.name
    );
    assert_eq!(
        s.settlement.tier,
        settlement::evaluate_tier(s.villagers.len() as u32, &s.buildings, &cfg.settlement)
    );
}

#[test]
fn v5_saves_keep_the_settlement_and_fields_exactly() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let loaded = save::decode_unmoved(V5_FIXTURE, &cfg).expect("v5 fixture must load");
    let s = &loaded.sim;
    // Printed by examples/write_fixture.rs when the fixture was made. (The
    // sim hash it printed, 0x08A4_9DFC_28EC_1171, now also covers the clock
    // that v6 adds, so only the world is pinned.)
    assert_eq!(s.world.hash(), 0xA124_2327_4DE7_C6B4);
    assert_eq!(s.settlement.name, "Fernley");
    assert_eq!(s.settlement.tier, Tier::Camp);
    let farm = s
        .buildings
        .iter()
        .find(|b| b.kind == BuildingKind::Farm && b.complete())
        .expect("fixture has a finished farm");
    // Laid before barns stood on 2 x 2 tiles: the 8 around the barn's own
    // tile, three of them now under its walls, all kept as saved.
    let f: Vec<usize> = camp::neighbors8(&s.world, farm.tile)
        .into_iter()
        .map(|t| t as usize)
        .filter(|&i| s.world.terrain_at(i) == Terrain::Farmland)
        .collect();
    assert_eq!(f.len(), 8);
    assert!(f.iter().all(|&i| s.world.resource_at(i) == Resource::Crop));
    assert!(s.chronicle.entries().any(|e| e.event
        == Event::Built {
            kind: BuildingKind::Farm
        }));
    // Saved again (as v6), it comes back the same.
    let again = save::decode(&save::encode(s, loaded.saved_at_unix).unwrap(), &cfg).unwrap();
    assert_eq!(again.sim.hash(), s.hash());
    assert_eq!(again.sim.clock, s.clock);
}

#[test]
fn farms_and_tiers_survive_save_and_load() {
    let (cfg, mut s, farm) = with_farm(42);
    s.settlement.tier = Tier::Hamlet;
    next_day(&mut s, &cfg);
    let bytes = save::encode(&s, 0).unwrap();
    let mut back = save::decode(&bytes, &cfg).unwrap().sim;
    assert_eq!(back.hash(), s.hash());
    assert_eq!(back.settlement, s.settlement);
    assert_eq!(fields(&back, farm), fields(&s, farm));
    steps(&mut s, &cfg, 2000);
    steps(&mut back, &cfg, 2000);
    assert_eq!(back.hash(), s.hash(), "diverged after load");
}

// ------------------------------------------------------------ naming

fn last_event(s: &SimState) -> Option<&Event> {
    s.chronicle.entries().next_back().map(|e| &e.event)
}

#[test]
fn renaming_a_villager_is_free_and_chronicled() {
    let (_, mut s) = new_sim(42);
    let id = s.villagers[2].id;
    let old = s.villagers[2].name.clone();
    let sprigs = s.overseer.sprigs();
    assert_eq!(s.rename_villager(id, "Ada"), Ok(()));
    assert_eq!(s.villager(id).unwrap().name, "Ada");
    assert_eq!(s.overseer.sprigs(), sprigs, "naming costs nothing");
    assert_eq!(
        last_event(&s),
        Some(&Event::Renamed {
            id,
            old,
            new: "Ada".into()
        })
    );
}

#[test]
fn names_are_trimmed_and_checked() {
    assert_eq!(settlement::clean_name("  Bo  "), Ok("Bo".to_string()));
    assert_eq!(settlement::clean_name(""), Err(NameError::Empty));
    assert_eq!(settlement::clean_name("   "), Err(NameError::Empty));
    let longest = "é".repeat(NAME_MAX_CHARS);
    assert_eq!(settlement::clean_name(&longest), Ok(longest.clone()));
    let too_long = "a".repeat(NAME_MAX_CHARS + 1);
    assert_eq!(settlement::clean_name(&too_long), Err(NameError::TooLong));
    assert_eq!(settlement::clean_name("A\nB"), Err(NameError::BadChar));
    assert_eq!(settlement::clean_name("A\tB"), Err(NameError::BadChar));
    for e in [NameError::Empty, NameError::TooLong, NameError::BadChar] {
        assert!(!e.message().is_empty());
    }
}

#[test]
fn bad_renames_change_nothing() {
    let (_, mut s) = new_sim(42);
    let id = s.villagers[0].id;
    let before = s.hash();
    assert_eq!(s.rename_villager(id, " "), Err(NameError::Empty));
    assert_eq!(
        s.rename_villager(9_999, "Ada"),
        Err(NameError::NoSuchVillager)
    );
    assert_eq!(s.rename_settlement("\u{7}"), Err(NameError::BadChar));
    let same = s.villagers[0].name.clone();
    assert_eq!(s.rename_villager(id, &same), Ok(()), "same name is fine");
    assert_eq!(s.hash(), before, "nothing changed, nothing chronicled");
}

#[test]
fn renaming_the_settlement_is_chronicled_and_saved() {
    let (cfg, mut s) = new_sim(42);
    let old = s.settlement.name.clone();
    assert_eq!(s.rename_settlement(" Brightwater "), Ok(()));
    assert_eq!(s.settlement.name, "Brightwater");
    assert_eq!(
        last_event(&s),
        Some(&Event::SettlementRenamed {
            old,
            new: "Brightwater".into()
        })
    );
    let back = save::decode(&save::encode(&s, 0).unwrap(), &cfg)
        .unwrap()
        .sim;
    assert_eq!(back.settlement.name, "Brightwater");
    assert_eq!(back.hash(), s.hash());
}

// ------------------------------------------------------------ soak

fn soak(seed: u64) {
    let (cfg, mut s) = new_sim(seed);
    for _ in 0..4 * 28 {
        next_day(&mut s, &cfg);
        assert!(!s.villagers.is_empty(), "seed {seed}: everyone is gone");
        assert!(s.villagers.len() <= 80, "seed {seed}: runaway growth");
    }
    let farms = s
        .buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::Farm && b.complete())
        .count();
    assert!(farms >= 1, "seed {seed}: no farm in 4 years");
    assert!(
        s.settlement.tier >= Tier::Hamlet,
        "seed {seed}: still a {:?} with {} villagers",
        s.settlement.tier,
        s.villagers.len()
    );
    assert!(s.world.availability_consistent());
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
