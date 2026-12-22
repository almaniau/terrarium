//! W1b: villagers walk around what stands in the world (trees, boulders,
//! bushes, buildings), climb ledges only on ramps, cross rivers only on
//! bridges, and work beside what they gather, build, or sleep in.

use terrarium_core::ai::{Action, Stage};
use terrarium_core::camp::{self, BuildingKind};
use terrarium_core::passage::Object;
use terrarium_core::path::passable;
use terrarium_core::{SimConfig, SimState, World};

fn chebyshev(w: &World, a: u32, b: u32) -> u32 {
    let ((ax, ay), (bx, by)) = (w.xy(a as usize), w.xy(b as usize));
    ax.abs_diff(bx).max(ay.abs_diff(by))
}

fn town(seed: u64, people: u32) -> (SimConfig, SimState) {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let mut s = SimState::new(seed, &cfg).unwrap();
    s.populate(people, &cfg);
    (cfg, s)
}

#[test]
fn villagers_never_walk_onto_objects_cliffs_or_rivers() {
    let (cfg, mut s) = town(3, 24);
    for _ in 0..12_000 {
        let before: Vec<(u32, u32)> = s.villagers.iter().map(|v| (v.id, v.tile)).collect();
        // A house's whole 2 x 2 footprint is walls, not just its own tile.
        let built: Vec<u32> = s
            .buildings
            .iter()
            .flat_map(|b| camp::footprint(&s.world, b.kind, b.tile))
            .chain([s.camp.tile])
            .collect();
        s.step(&cfg);
        let w = &s.world;
        for v in &s.villagers {
            let Some(&(_, a)) = before.iter().find(|(id, _)| *id == v.id) else {
                continue;
            };
            let b = v.tile;
            if a == b {
                continue;
            }
            assert!(
                w.step_ok(a as usize, b as usize),
                "villager {} stepped {:?} -> {:?} over a ledge or river at tick {}",
                v.id,
                w.xy(a as usize),
                w.xy(b as usize),
                s.tick
            );
            assert!(
                !matches!(
                    w.object_at(b as usize),
                    Some(Object::Tree | Object::Boulder | Object::Bush)
                ),
                "villager {} walked onto a {:?} at {:?}, tick {}",
                v.id,
                w.object_at(b as usize),
                w.xy(b as usize),
                s.tick
            );
            assert!(
                !built.contains(&b),
                "villager {} walked into a building at {:?}, tick {}",
                v.id,
                w.xy(b as usize),
                s.tick
            );
        }
    }
}

#[test]
fn villagers_walk_only_north_east_south_and_west() {
    let (cfg, mut s) = town(4, 24);
    let mut steps = 0;
    for _ in 0..12_000 {
        s.step(&cfg);
        let w = &s.world;
        for v in &s.villagers {
            let Some(n) = v.next else { continue };
            let ((ax, ay), (bx, by)) = (w.xy(v.tile as usize), w.xy(n as usize));
            assert_eq!(
                ax.abs_diff(bx) + ay.abs_diff(by),
                1,
                "villager {} {:?} steps ({ax}, {ay}) -> ({bx}, {by}), tick {}",
                v.id,
                v.task.action,
                s.tick
            );
            steps += 1;
        }
    }
    assert!(steps > 10_000, "they do walk: {steps}");
}

#[test]
fn villagers_work_beside_what_they_gather_build_or_sleep_in() {
    let (cfg, mut s) = town(5, 20);
    let mut checked = [0u32; 3];
    for _ in 0..12_000 {
        s.step(&cfg);
        for v in &s.villagers {
            if v.task.stage != Stage::Work {
                continue;
            }
            let Some(t) = v.task.target else { continue };
            let k = match v.task.action {
                Action::Forage | Action::Chop | Action::Quarry => 0,
                Action::Build => 1,
                Action::Sleep => 2,
                _ => continue,
            };
            assert_eq!(
                chebyshev(&s.world, v.tile, t),
                1,
                "villager {} {:?} at {:?} on target {:?}, tick {}",
                v.id,
                v.task.action,
                s.world.xy(v.tile as usize),
                s.world.xy(t as usize),
                s.tick
            );
            checked[k] += 1;
        }
    }
    assert!(
        checked.iter().all(|&n| n > 0),
        "every kind was seen: {checked:?}"
    );
}

#[test]
fn the_town_still_gathers_wood_stone_and_food() {
    let (cfg, mut s) = town(7, 16);
    let total = |w: &World, f: &dyn Fn(usize) -> u32| (0..w.len()).map(f).sum::<u32>();
    let wood0 = total(&s.world, &|i| u32::from(s.world.wood_at(i)));
    let stone = |w: &World| {
        total(w, &|i| {
            u32::from(w.amount_at(i))
                * u32::from(w.resource_at(i) == terrarium_core::terrain::Resource::Stone)
        })
    };
    let stone0 = stone(&s.world);
    for _ in 0..3 * u64::from(cfg.time.ticks_per_day) {
        s.step(&cfg);
    }
    let wood1 = total(&s.world, &|i| u32::from(s.world.wood_at(i)));
    assert!(wood0 - wood1 >= 10, "trees were felled: {wood0} -> {wood1}");
    assert!(stone0 > stone(&s.world), "stone was quarried");
    assert!(
        s.buildings.iter().any(|b| b.complete()),
        "something got built"
    );
    assert!(
        s.villagers
            .iter()
            .all(|v| v.need(terrarium_core::villager::NeedKind::Food) > 0),
        "nobody starves"
    );
}

#[test]
fn buildings_stand_clear_of_crossings_and_keep_a_way_in() {
    let (cfg, mut s) = town(9, 24);
    for _ in 0..4 * u64::from(cfg.time.ticks_per_day) {
        s.step(&cfg);
    }
    assert!(s.buildings.len() >= 3);
    let w = &s.world;
    assert!(
        s.buildings.iter().any(|b| b.kind != BuildingKind::Well),
        "no house was built"
    );
    for b in &s.buildings {
        let i = b.tile as usize;
        let foot = camp::footprint(w, b.kind, b.tile);
        let want = if b.kind == BuildingKind::Well { 1 } else { 4 };
        assert_eq!(foot.len(), want, "{:?} clipped at {:?}", b.kind, w.xy(i));
        for &f in &foot {
            let f = f as usize;
            assert_eq!(
                w.object_at(f),
                Some(Object::Structure),
                "{:?} at {:?}",
                b.kind,
                w.xy(f)
            );
            assert_eq!(
                w.crossing_at(f),
                0,
                "a building on a ramp or bridge at {:?}",
                w.xy(f)
            );
            assert_eq!(
                w.level_at(f),
                w.level_at(i),
                "a house astride a ledge at {:?}",
                w.xy(f)
            );
        }
        let (x, y) = w.xy(i);
        let door = (-1i32..=1)
            .flat_map(|dy| (-1i32..=1).map(move |dx| (dx, dy)))
            .any(|(dx, dy)| {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                (dx, dy) != (0, 0)
                    && nx >= 0
                    && ny >= 0
                    && (nx as u32) < w.width()
                    && (ny as u32) < w.height()
                    && {
                        let n = w.idx(nx as u32, ny as u32);
                        passable(w, n as u32) && w.level_at(n) == w.level_at(i)
                    }
            });
        assert!(door, "no way in to the building at {:?}", w.xy(i));
    }
}

/// Nothing stands right against water or a bridge: a sprite there hangs
/// out over the river.
#[test]
fn buildings_keep_a_tile_clear_of_water_and_bridges() {
    for seed in [9, 42] {
        let (cfg, mut s) = town(seed, 24);
        for _ in 0..4 * u64::from(cfg.time.ticks_per_day) {
            s.step(&cfg);
        }
        assert!(s.buildings.len() >= 3, "seed {seed}: too few buildings");
        let w = &s.world;
        for b in &s.buildings {
            for r in camp::around(w, b.kind, b.tile) {
                let i = r as usize;
                assert!(
                    !w.terrain_at(i).is_water() && !w.bridge_at(i),
                    "seed {seed}: {:?} at {:?} against {:?} at {:?}",
                    b.kind,
                    w.xy(b.tile as usize),
                    w.terrain_at(i),
                    w.xy(i)
                );
            }
        }
    }
}

#[test]
fn someone_standing_where_a_tree_grew_walks_off() {
    let (cfg, mut s) = town(3, 8);
    for _ in 0..200 {
        s.step(&cfg);
    }
    let w = &s.world;
    let near = s.camp.tile;
    let tree = (0..w.len() as u32)
        .filter(|&t| w.tree_at(t as usize))
        .min_by_key(|&t| chebyshev(w, t, near))
        .unwrap();
    let v = &mut s.villagers[0];
    v.tile = tree;
    v.next = None;
    v.path.clear();
    let id = v.id;
    let mut left = false;
    for _ in 0..2_000 {
        s.step(&cfg);
        let v = s.villagers.iter().find(|v| v.id == id).unwrap();
        if v.tile != tree {
            left = true;
            assert!(
                passable(&s.world, v.tile)
                    || s.world.object_at(v.tile as usize) == Some(Object::Structure)
            );
            break;
        }
    }
    assert!(left, "still standing in the tree");
}

#[test]
fn the_same_seed_still_makes_the_same_town() {
    let (cfg, mut a) = town(11, 20);
    let (_, mut b) = town(11, 20);
    for _ in 0..5_000 {
        a.step(&cfg);
        b.step(&cfg);
    }
    assert_eq!(a.hash(), b.hash());
}
