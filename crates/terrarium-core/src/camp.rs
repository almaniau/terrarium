//! The band's camp: shared stockpile, hut planning, and housing.
//! One camp in M2; settlements and tiers arrive in M4.

use serde::{Deserialize, Serialize};

use crate::config::BuildingConfig;
use crate::path::Pathfinder;
use crate::rng::SplitMix64;
use crate::terrain::{Resource, Terrain};
use crate::villager::{Good, Villager};
use crate::world::World;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Camp {
    pub tile: u32,
    pub food: u32,
    pub wood: u32,
    pub stone: u32,
}

impl Camp {
    pub fn new(tile: u32) -> Self {
        Self {
            tile,
            food: 0,
            wood: 0,
            stone: 0,
        }
    }

    pub fn stock(&self, g: Good) -> u32 {
        match g {
            Good::Food => self.food,
            Good::Wood => self.wood,
            Good::Stone => self.stone,
        }
    }

    pub fn add(&mut self, g: Good, n: u32) {
        match g {
            Good::Food => self.food += n,
            Good::Wood => self.wood += n,
            Good::Stone => self.stone += n,
        }
    }

    pub fn take(&mut self, g: Good, n: u32) -> bool {
        let s = match g {
            Good::Food => &mut self.food,
            Good::Wood => &mut self.wood,
            Good::Stone => &mut self.stone,
        };
        if *s >= n {
            *s -= n;
            true
        } else {
            false
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildingKind {
    Hut,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Building {
    pub id: u32,
    pub kind: BuildingKind,
    pub tile: u32,
    pub progress: u32,
    pub required: u32,
    pub capacity: u32,
    pub residents: Vec<u32>,
}

impl Building {
    pub fn complete(&self) -> bool {
        self.progress >= self.required
    }
}

fn chebyshev(w: u32, a: u32, b: u32) -> u32 {
    (a % w).abs_diff(b % w).max((a / w).abs_diff(b / w))
}

/// Tiles on the square ring at Chebyshev distance `r` around `center`, in a
/// fixed order, clipped to the map.
pub fn ring(w: u32, h: u32, center: u32, r: u32, mut f: impl FnMut(u32) -> bool) -> Option<u32> {
    let (cx, cy) = ((center % w) as i64, (center / w) as i64);
    let r = i64::from(r);
    let mut visit = |x: i64, y: i64| -> Option<u32> {
        if x < 0 || y < 0 || x >= i64::from(w) || y >= i64::from(h) {
            return None;
        }
        let t = y as u32 * w + x as u32;
        f(t).then_some(t)
    };
    if r == 0 {
        return visit(cx, cy);
    }
    for dx in -r..=r {
        if let Some(t) = visit(cx + dx, cy - r) {
            return Some(t);
        }
    }
    for dx in -r..=r {
        if let Some(t) = visit(cx + dx, cy + r) {
            return Some(t);
        }
    }
    for dy in -r + 1..r {
        if let Some(t) = visit(cx - r, cy + dy) {
            return Some(t);
        }
        if let Some(t) = visit(cx + r, cy + dy) {
            return Some(t);
        }
    }
    None
}

/// Nearest tile (Chebyshev rings, fixed order) within `radius` matching `f`.
pub fn nearest(
    world: &World,
    from: u32,
    radius: u32,
    mut f: impl FnMut(u32) -> bool,
) -> Option<u32> {
    (0..=radius).find_map(|r| ring(world.width(), world.height(), from, r, &mut f))
}

/// Pick the starting camp: grassland with berries, forest, and stone nearby.
pub fn choose_camp_site(world: &World, rng: &mut SplitMix64) -> u32 {
    let n = world.len() as u32;
    let (w, h) = (world.width(), world.height());
    let count = |c: u32, r: u32, pred: &dyn Fn(usize) -> bool| -> u32 {
        let (cx, cy) = ((c % w) as i64, (c / w) as i64);
        let r = i64::from(r);
        let mut k = 0;
        for y in (cy - r).max(0)..=(cy + r).min(i64::from(h) - 1) {
            for x in (cx - r).max(0)..=(cx + r).min(i64::from(w) - 1) {
                if pred((y as u32 * w + x as u32) as usize) {
                    k += 1;
                }
            }
        }
        k
    };
    let mut best: Option<(u32, u32)> = None;
    for _ in 0..400 {
        let t = rng.below(n);
        if world.terrain_at(t as usize) != Terrain::Grass {
            continue;
        }
        let berries = count(t, 10, &|i| world.resource_at(i) == Resource::Berries);
        let forest = count(t, 8, &|i| world.terrain_at(i) == Terrain::Forest);
        let stone = count(t, 16, &|i| world.resource_at(i) == Resource::Stone);
        let land = count(t, 6, &|i| tile_ok_for_camp(world, i));
        if berries == 0 || forest < 5 || land < 80 {
            continue;
        }
        let score = berries * 3 + forest.min(40) + stone.min(20) * 2;
        if best.is_none_or(|(s, _)| score > s) {
            best = Some((score, t));
        }
    }
    // Fallback: any grass tile, scanning in order.
    best.map(|(_, t)| t).unwrap_or_else(|| {
        (0..n)
            .find(|&t| world.terrain_at(t as usize) == Terrain::Grass)
            .unwrap_or(0)
    })
}

fn tile_ok_for_camp(world: &World, i: usize) -> bool {
    matches!(
        world.terrain_at(i),
        Terrain::Grass | Terrain::Forest | Terrain::Sand
    )
}

fn buildable(world: &World, t: u32) -> bool {
    matches!(world.terrain_at(t as usize), Terrain::Grass | Terrain::Sand)
        && world.resource_at(t as usize) == Resource::None
}

/// First buildable tile in rings around the camp, spaced from the fire and
/// other buildings, and reachable from the camp.
pub fn find_hut_site(
    world: &World,
    camp: &Camp,
    buildings: &[Building],
    cfg: &BuildingConfig,
    pf: &mut Pathfinder,
) -> Option<u32> {
    let w = world.width();
    for r in cfg.min_spacing.max(1)..=cfg.max_radius {
        let mut candidates = Vec::new();
        ring(w, world.height(), camp.tile, r, |t| {
            if buildable(world, t)
                && buildings
                    .iter()
                    .all(|b| chebyshev(w, b.tile, t) >= cfg.min_spacing)
            {
                candidates.push(t);
            }
            false
        });
        for t in candidates {
            if pf.find(world, camp.tile, t, 4000).is_some() {
                return Some(t);
            }
        }
    }
    None
}

/// Wood and stone the camp still needs before it can plan the next hut.
/// (wood, stone) the camp should hold on top of its reserves: the full cost
/// of the next hut while someone is homeless and no site is underway.
pub fn hut_material_need(
    buildings: &[Building],
    villagers: &[Villager],
    cfg: &BuildingConfig,
) -> (u32, u32) {
    if needs_new_hut(buildings, villagers) {
        (cfg.hut.wood, cfg.hut.stone)
    } else {
        (0, 0)
    }
}

fn needs_new_hut(buildings: &[Building], villagers: &[Villager]) -> bool {
    let homeless = villagers.iter().filter(|v| v.home.is_none()).count() as u32;
    let any_site = buildings.iter().any(|b| !b.complete());
    homeless > 0 && !any_site
}

/// Periodic camp logic: house the homeless, and plan a hut when there are
/// homeless villagers, no site in progress, and enough materials.
pub fn plan_step(
    world: &World,
    camp: &mut Camp,
    buildings: &mut Vec<Building>,
    villagers: &mut [Villager],
    next_building_id: &mut u32,
    cfg: &BuildingConfig,
    pf: &mut Pathfinder,
) {
    for b in buildings.iter_mut().filter(|b| b.complete()) {
        for v in villagers.iter_mut() {
            if b.residents.len() as u32 >= b.capacity {
                break;
            }
            if v.home.is_none() {
                v.home = Some(b.id);
                b.residents.push(v.id);
            }
        }
    }

    if needs_new_hut(buildings, villagers)
        && camp.wood >= cfg.hut.wood
        && camp.stone >= cfg.hut.stone
        && let Some(tile) = find_hut_site(world, camp, buildings, cfg, pf)
    {
        camp.wood -= cfg.hut.wood;
        camp.stone -= cfg.hut.stone;
        buildings.push(Building {
            id: *next_building_id,
            kind: BuildingKind::Hut,
            tile,
            progress: 0,
            required: cfg.hut.work_ticks,
            capacity: cfg.hut.capacity,
            residents: Vec::new(),
        });
        *next_building_id += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::tests::flat;

    #[test]
    fn ring_visits_perimeter_once() {
        let mut seen = Vec::new();
        ring(32, 32, 16 * 32 + 16, 2, |t| {
            seen.push(t);
            false
        });
        assert_eq!(seen.len(), 16);
        let mut dedup = seen.clone();
        dedup.sort();
        dedup.dedup();
        assert_eq!(dedup.len(), 16);
    }

    #[test]
    fn nearest_finds_closest_ring() {
        let w = flat(32, 32);
        let target = w.idx(20, 16) as u32;
        let got = nearest(&w, w.idx(16, 16) as u32, 10, |t| t == target);
        assert_eq!(got, Some(target));
    }

    #[test]
    fn camp_take_and_add() {
        let mut c = Camp::new(0);
        c.add(Good::Wood, 5);
        assert!(c.take(Good::Wood, 3));
        assert!(!c.take(Good::Wood, 3));
        assert_eq!(c.stock(Good::Wood), 2);
    }

    #[test]
    fn hut_sites_respect_spacing() {
        let w = flat(64, 64);
        let camp = Camp::new(w.idx(32, 32) as u32);
        let cfg = crate::config::SimConfig::embedded().unwrap().buildings;
        let mut pf = Pathfinder::new(w.len(), 0);
        let mut buildings = Vec::new();
        for id in 0..6 {
            let t = find_hut_site(&w, &camp, &buildings, &cfg, &mut pf).unwrap();
            assert!(chebyshev(64, t, camp.tile) >= cfg.min_spacing);
            for b in &buildings {
                assert!(chebyshev(64, t, b.tile) >= cfg.min_spacing);
            }
            buildings.push(Building {
                id,
                kind: BuildingKind::Hut,
                tile: t,
                progress: 0,
                required: 1,
                capacity: 2,
                residents: vec![],
            });
        }
    }
}
