//! M3: influence and the first five powers, applied as deterministic
//! commands at tick boundaries.

use terrarium_core::hash::Fnv64;
use terrarium_core::path::{Pathfinder, passable};
use terrarium_core::player::{Command, PowerKind, Rejection};
use terrarium_core::save;
use terrarium_core::terrain::{Resource, Terrain};
use terrarium_core::{SimConfig, SimState};

const V2_FIXTURE: &[u8] = include_bytes!("fixtures/v2_seed42.sav");
const V3_FIXTURE: &[u8] = include_bytes!("fixtures/v3_seed42.sav");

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

fn chebyshev(w: u32, a: u32, b: u32) -> u32 {
    (a % w).abs_diff(b % w).max((a / w).abs_diff(b / w))
}

/// A grass tile at least `min_dist` from the camp.
fn far_grass(s: &SimState, min_dist: u32) -> u32 {
    let w = s.world.width();
    (0..s.world.len() as u32)
        .find(|&t| {
            s.world.is_known(t as usize)
                && s.world.terrain_at(t as usize) == Terrain::Grass
                && chebyshev(w, t, s.camp.tile) >= min_dist
        })
        .expect("a grass tile far from camp")
}

// ---------------------------------------------------------------- influence

#[test]
fn influence_starts_at_configured_value() {
    let (cfg, s) = new_sim(42);
    assert_eq!(s.player.influence(), cfg.powers.influence.start);
}

#[test]
fn influence_regenerates_exactly_and_caps() {
    let (cfg, mut s) = new_sim(42);
    let ic = &cfg.powers.influence;
    let tpd = u64::from(cfg.time.ticks_per_day);
    let n = s.villagers.len() as u64;
    let per_day = u64::from(ic.base_per_day) + u64::from(ic.per_villager_per_day) * n;

    steps(&mut s, &cfg, tpd / 2);
    let expected = (u64::from(ic.start) + per_day / 2).min(u64::from(ic.cap));
    assert_eq!(u64::from(s.player.influence()), expected);

    steps(&mut s, &cfg, 3 * tpd);
    assert_eq!(s.player.influence(), ic.cap);
}

#[test]
fn commands_cost_influence_and_report_outcomes() {
    let (cfg, mut s) = new_sim(42);
    let before = s.player.influence();
    let food = s.camp.food;
    let serial = s.command(Command::DropCache);
    s.step(&cfg);

    let outcomes = s.take_outcomes();
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].serial, serial);
    assert_eq!(outcomes[0].power, PowerKind::Cache);
    assert_eq!(outcomes[0].result, Ok(()));
    assert!(s.take_outcomes().is_empty(), "outcomes are drained");

    let cost = cfg.powers.cost(PowerKind::Cache);
    let after = s.player.influence();
    assert!(
        after + cost >= before && after + cost <= before + 1,
        "{before} -> {after}"
    );
    assert_eq!(s.camp.food, food + cfg.powers.cache.food);
}

#[test]
fn unaffordable_command_is_rejected_and_free() {
    let (cfg, mut s) = new_sim(42);
    let cost = cfg.powers.cost(PowerKind::Cache);
    let affordable = s.player.influence() / cost;
    let food = s.camp.food;
    for _ in 0..=affordable {
        s.command(Command::DropCache);
    }
    s.step(&cfg);
    let outcomes = s.take_outcomes();
    assert_eq!(outcomes.len() as u32, affordable + 1);
    assert!(
        outcomes[..affordable as usize]
            .iter()
            .all(|o| o.result.is_ok())
    );
    assert_eq!(
        outcomes[affordable as usize].result,
        Err(Rejection::NotEnoughInfluence)
    );
    assert_eq!(s.camp.food, food + affordable * cfg.powers.cache.food);
}

#[test]
fn cooldown_blocks_repeat_use() {
    let (cfg, mut s) = new_sim(42);
    assert!(cfg.powers.cooldown_ticks(PowerKind::Traveler) > 0);
    s.player.add_influence(1_000, &cfg);
    s.command(Command::SendTraveler);
    s.command(Command::SendTraveler);
    s.step(&cfg);
    let o = s.take_outcomes();
    assert_eq!(o[0].result, Ok(()));
    assert_eq!(o[1].result, Err(Rejection::OnCooldown));

    steps(
        &mut s,
        &cfg,
        u64::from(cfg.powers.cooldown_ticks(PowerKind::Traveler)),
    );
    s.player.add_influence(1_000, &cfg);
    s.command(Command::SendTraveler);
    s.step(&cfg);
    assert_eq!(s.take_outcomes()[0].result, Ok(()));
}

#[test]
fn same_commands_give_same_hash_and_different_ones_diverge() {
    let run = |cmd: Option<Command>| {
        let (cfg, mut s) = new_sim(7);
        steps(&mut s, &cfg, 300);
        if let Some(c) = cmd {
            s.player.add_influence(1_000, &cfg);
            s.command(c);
        }
        steps(&mut s, &cfg, 2_000);
        s.hash()
    };
    assert_eq!(
        run(Some(Command::SendTraveler)),
        run(Some(Command::SendTraveler))
    );
    assert_ne!(run(Some(Command::SendTraveler)), run(None));
    assert_ne!(
        run(Some(Command::DropCache)),
        run(Some(Command::BlessHarvest))
    );
}

// ---------------------------------------------------------------- terraform

#[test]
fn lowering_floods_land_and_raising_restores_it() {
    let (cfg, mut s) = new_sim(42);
    let t = far_grass(&s, 20);
    let mut lowered = false;
    for _ in 0..20 {
        s.player.add_influence(1_000, &cfg);
        s.command(Command::Terraform {
            tile: t,
            raise: false,
        });
        s.step(&cfg);
        if s.world.terrain_at(t as usize).is_water() {
            lowered = true;
            break;
        }
    }
    assert!(lowered, "repeated lowering never reached the sea");
    assert_eq!(s.world.resource_at(t as usize), Resource::None);

    for _ in 0..20 {
        s.player.add_influence(1_000, &cfg);
        s.command(Command::Terraform {
            tile: t,
            raise: true,
        });
        s.step(&cfg);
        if !s.world.terrain_at(t as usize).is_water() {
            return;
        }
    }
    panic!("repeated raising never made land again");
}

#[test]
fn terraform_never_strands_villagers_or_touches_the_camp() {
    let (cfg, mut s) = new_sim(42);
    let camp_terrain = s.world.terrain_at(s.camp.tile as usize);
    for i in 0..4_000u64 {
        if i % 40 == 0 {
            let v = &s.villagers[(i / 40) as usize % s.villagers.len()];
            let target = v.next.unwrap_or(v.tile);
            s.player.add_influence(1_000, &cfg);
            s.command(Command::Terraform {
                tile: target,
                raise: false,
            });
        }
        s.step(&cfg);
        for v in &s.villagers {
            assert!(
                passable(&s.world, v.tile),
                "villager {} on water at {}",
                v.id,
                s.tick
            );
            if let Some(n) = v.next {
                assert!(
                    passable(&s.world, n),
                    "villager {} stepping into water",
                    v.id
                );
            }
        }
    }
    assert_eq!(s.world.terrain_at(s.camp.tile as usize), camp_terrain);
    for b in &s.buildings {
        // A building now blocks its own tile, so ask only that it is dry.
        assert!(
            !s.world.terrain_at(b.tile as usize).is_water(),
            "building {} flooded",
            b.id
        );
    }
}

// ---------------------------------------------------------------- forest

#[test]
fn plant_forest_only_converts_bare_grass() {
    let (cfg, mut s) = new_sim(42);
    let before: Vec<(Terrain, Resource)> = (0..s.world.len())
        .map(|i| (s.world.terrain_at(i), s.world.resource_at(i)))
        .collect();
    s.command(Command::PlantForest { tile: s.camp.tile });
    s.step(&cfg);
    assert_eq!(s.take_outcomes()[0].result, Ok(()));

    let mut changed = 0;
    for (i, &(t0, r0)) in before.iter().enumerate() {
        let t1 = s.world.terrain_at(i);
        if t1 != t0 {
            assert_eq!((t0, r0), (Terrain::Grass, Resource::None), "tile {i}");
            assert_eq!(t1, Terrain::Forest);
            assert_eq!(s.world.wood_at(i), cfg.worldgen.forest_wood);
            changed += 1;
        }
    }
    assert!(changed > 0, "nothing was planted");
    assert_ne!(s.world.terrain_at(s.camp.tile as usize), Terrain::Forest);
    assert!(s.world.availability_consistent());
}

#[test]
fn planting_with_nothing_to_plant_is_rejected_and_free() {
    let (cfg, mut s) = new_sim(42);
    let sea = (0..s.world.len() as u32)
        .filter(|&t| s.world.is_known(t as usize))
        .find(|&t| s.world.terrain_at(t as usize) == Terrain::DeepWater)
        .unwrap();
    let before = s.player.influence();
    s.command(Command::PlantForest { tile: sea });
    s.step(&cfg);
    assert_eq!(s.take_outcomes()[0].result, Err(Rejection::NothingToChange));
    assert!(s.player.influence() >= before);
}

#[test]
fn out_of_bounds_target_is_rejected() {
    let (cfg, mut s) = new_sim(42);
    s.command(Command::Terraform {
        tile: u32::MAX,
        raise: true,
    });
    s.step(&cfg);
    assert_eq!(s.take_outcomes()[0].result, Err(Rejection::OutOfBounds));
}

// ---------------------------------------------------------------- traveler

#[test]
fn traveler_arrives_on_land_reachable_from_camp() {
    let (cfg, mut s) = new_sim(42);
    s.player.add_influence(1_000, &cfg);
    let n = s.villagers.len();
    s.command(Command::SendTraveler);
    s.step(&cfg);
    assert_eq!(s.take_outcomes()[0].result, Ok(()));
    assert_eq!(s.villagers.len(), n + 1);

    let v = s.villagers.last().unwrap();
    assert!(passable(&s.world, v.tile));
    assert!(chebyshev(s.world.width(), v.tile, s.camp.tile) >= cfg.powers.traveler.min_dist);
    let mut pf = Pathfinder::new(s.world.len(), 0);
    assert!(pf.find(&s.world, s.camp.tile, v.tile, 200_000).is_some());
}

// ---------------------------------------------------------------- bless

fn berries_within(s: &SimState, center: u32, r: u32, inside: bool) -> u64 {
    let w = s.world.width();
    (0..s.world.len() as u32)
        .filter(|&t| s.world.resource_at(t as usize) == Resource::Berries)
        .filter(|&t| (chebyshev(w, t, center) <= r) == inside)
        .map(|t| u64::from(s.world.amount_at(t as usize)))
        .sum()
}

#[test]
fn bless_speeds_regrowth_near_camp_only_and_expires() {
    let bare = || {
        let (cfg, mut s) = new_sim(42);
        s.villagers.clear();
        for i in 0..s.world.len() {
            while s.world.resource_at(i) == Resource::Berries && s.world.amount_at(i) > 0 {
                s.world.take_resource(i);
            }
        }
        (cfg, s)
    };
    let (cfg, mut plain) = bare();
    let (_, mut blessed) = bare();
    blessed.player.add_influence(1_000, &cfg);
    blessed.command(Command::BlessHarvest);

    let day = u64::from(cfg.time.ticks_per_day);
    steps(&mut plain, &cfg, day);
    steps(&mut blessed, &cfg, day);
    assert_eq!(blessed.take_outcomes()[0].result, Ok(()));

    let (c, r) = (plain.camp.tile, cfg.powers.bless.radius);
    assert!(
        berries_within(&blessed, c, r, true) > berries_within(&plain, c, r, true),
        "blessing did not speed regrowth"
    );
    assert_eq!(
        berries_within(&blessed, c, r, false),
        berries_within(&plain, c, r, false),
        "blessing leaked outside its radius"
    );
    assert!(!blessed.player.effects().is_empty());
    steps(
        &mut blessed,
        &cfg,
        u64::from(cfg.powers.bless.duration_days) * day,
    );
    assert!(
        blessed.player.effects().is_empty(),
        "blessing never expired"
    );
}

// ---------------------------------------------------------------- saves

#[test]
fn queued_command_survives_save_and_load() {
    let (cfg, mut a) = new_sim(42);
    a.player.add_influence(1_000, &cfg);
    a.command(Command::SendTraveler);
    a.command(Command::BlessHarvest);
    let mut b = save::decode(&save::encode(&a, 0).unwrap(), &cfg)
        .unwrap()
        .sim;
    assert_eq!(b.player.influence(), a.player.influence());
    for _ in 0..3_000 {
        a.step(&cfg);
        b.step(&cfg);
    }
    assert_eq!(a.hash(), b.hash());
    assert_eq!(a.villagers.len(), b.villagers.len());
}

#[test]
fn v2_save_loads_with_default_player_state() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let loaded = save::decode_unmoved(V2_FIXTURE, &cfg).expect("v2 fixture must still load");
    let s = &loaded.sim;
    assert_eq!(loaded.saved_at_unix, 1_765_000_000);
    assert_eq!(
        (s.seed, s.tick, s.villagers.len(), s.buildings.len()),
        (42, 2_000, 8, 4)
    );
    // Checksums printed by examples/write_fixture.rs when the fixture was made.
    assert_eq!(s.world.hash(), 0x5C71_9192_030B_8316);
    let mut v = Fnv64::new();
    for x in &s.villagers {
        v.u32(x.id);
        v.u32(x.tile);
        for n in x.needs {
            v.u32(n);
        }
    }
    assert_eq!(v.finish(), 0xB2DF_8369_57C8_D48C);
    assert_eq!(
        (s.camp.tile, s.camp.food, s.camp.wood, s.camp.stone),
        (32543, 43, 32, 20)
    );
    assert_eq!(s.player.influence(), cfg.powers.influence.start);
    assert!(s.player.effects().is_empty());
}

#[test]
fn v3_save_keeps_player_state_exactly() {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let loaded = save::decode_unmoved(V3_FIXTURE, &cfg).expect("v3 fixture must load");
    let mut s = loaded.sim;
    // Printed by examples/write_fixture.rs when the fixture was made. (The
    // whole-sim hash changed in v4, which adds lineage and the chronicle.)
    assert_eq!(s.world.hash(), 0x19F7_F420_8E3A_F940);
    assert_eq!(s.player.influence(), 36);
    assert_eq!(s.player.effects().len(), 1, "blessing still active");
    assert_eq!(
        s.player.pending().collect::<Vec<_>>(),
        vec![Command::DropCache]
    );
    let food = s.camp.food;
    s.step(&cfg);
    let out = s.take_outcomes();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].result, Ok(()));
    assert!(s.camp.food >= food + cfg.powers.cache.food - 1);
}
