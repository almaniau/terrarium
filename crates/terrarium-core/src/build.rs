//! Choosing what the town builds next and where, and moving what stands.
//!
//! Like placing things (`place`), each of these is an input from the player,
//! applied and paid at once. Sprigs pay for the materials; the villagers
//! still do the building. A site follows the town's own rules, so nobody is
//! walled in, and the town keeps room for what it has yet to build itself.

use serde::{Deserialize, Serialize};

use crate::ai;
use crate::camp::{self, Building, BuildingKind};
use crate::config::SimConfig;
use crate::homes;
use crate::neighbors;
use crate::overseer::{Edit, Source};
use crate::path::{self, Reach, beside, passable};
use crate::place::{KINDS, Refusal, Undone, land_allows};
use crate::sim::SimState;
use crate::terrain::Terrain;

/// Where a garden lies, seen from its home.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Garden {
    #[default]
    None,
    // A v13 save has `false` or `true` here, which read as the first two.
    /// Beside the front of the house.
    SouthEast,
    SouthWest,
    /// Beside the house.
    East,
    West,
    /// Across from the door.
    South,
}

/// What the player made of one building.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lot {
    pub building: u32,
    /// Chosen and paid for: the town still builds its own.
    pub bought: bool,
    /// The rest is for homes: sleeps more, warm in winter, a garden, and
    /// the colors of the roof and the door (0 = as built).
    pub big: bool,
    pub hearth: bool,
    pub garden: Garden,
    pub roof: u8,
    pub door: u8,
}

/// The buildings the player had a hand in (its own block in saves from v13).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Estate {
    /// Sorted by building.
    pub lots: Vec<Lot>,
}

impl Estate {
    /// The buildings that were bought, sorted.
    pub fn bought(&self) -> Vec<u32> {
        let bought = self.lots.iter().filter(|l| l.bought);
        bought.map(|l| l.building).collect()
    }

    /// Forget lots whose building is not there.
    pub(crate) fn settle(&mut self, buildings: &[Building]) {
        self.lots
            .retain(|l| buildings.iter().any(|b| b.id == l.building));
        self.lots.sort_by_key(|l| l.building);
        self.lots.dedup_by_key(|l| l.building);
    }
}

impl SimState {
    /// Whether a building of `kind` could go on `tile` now, Sprigs aside.
    /// `moving` is the building being moved there, if it is one.
    pub fn can_build(
        &mut self,
        kind: BuildingKind,
        tile: u32,
        moving: Option<u32>,
        cfg: &SimConfig,
    ) -> Result<(), Refusal> {
        self.judge_spot(kind, tile, moving, cfg).map(|_| ())
    }

    /// `can_build`, giving where the garden of a home being moved would go.
    fn judge_spot(
        &mut self,
        kind: BuildingKind,
        tile: u32,
        moving: Option<u32>,
        cfg: &SimConfig,
    ) -> Result<Garden, Refusal> {
        if tile as usize >= self.world.len() {
            return Err(Refusal::OffTheMap);
        }
        self.sync_structures();
        let lifted = moving
            .and_then(|id| self.buildings.iter().find(|b| b.id == id))
            .map(|b| camp::footprint(&self.world, b.kind, b.tile))
            .unwrap_or_default();
        let before = self.world.begin_trial();
        let stood: Vec<u32> = lifted
            .into_iter()
            .filter(|&t| self.world.structure_at(t as usize))
            .collect();
        for &t in &stood {
            self.world.set_structure(t as usize, false);
        }
        // A garden moves with its home, and needs room there too.
        let bed = moving.map_or(Vec::new(), |id| self.garden_tiles(id));
        for &t in &bed {
            self.world.set_decor(t as usize, None);
        }
        let mut verdict = self
            .judge_site(kind, tile, moving, cfg)
            .map(|()| Garden::None);
        if let (Ok(_), Some(id), false) = (&verdict, moving, bed.is_empty()) {
            let there = self.garden_after_move(id, tile, cfg);
            verdict = there.ok_or(Refusal::Crowded);
        }
        for &t in &bed {
            self.world.set_decor(t as usize, Some(false));
        }
        for &t in &stood {
            self.world.set_structure(t as usize, true);
        }
        self.world.end_trial(before);
        verdict
    }

    fn judge_site(
        &mut self,
        kind: BuildingKind,
        tile: u32,
        moving: Option<u32>,
        cfg: &SimConfig,
    ) -> Result<(), Refusal> {
        let b = &cfg.buildings;
        let world = &self.world;
        let foot = camp::footprint(world, kind, tile);
        let (wide, tall) = camp::size(kind);
        if foot.len() as u32 != wide * tall {
            return Err(Refusal::OffTheMap);
        }
        for &t in &foot {
            land_allows(world, t)?;
            match world.terrain_at(t as usize) {
                Terrain::Forest => return Err(Refusal::Wild),
                Terrain::Hills => return Err(Refusal::Ground),
                _ => {}
            }
        }
        let far = b.max_radius.max(b.crowded_radius);
        if camp::chebyshev(world.width(), self.camp.tile, tile) > far {
            return Err(Refusal::TooFar);
        }
        if foot.iter().any(|&t| self.finds.dug_at(t)) {
            return Err(Refusal::Dug);
        }
        if !camp::fits(world, kind, tile) {
            return Err(Refusal::Ground);
        }
        let others: Vec<Building> = self
            .buildings
            .iter()
            .filter(|o| Some(o.id) != moving)
            .cloned()
            .collect();
        if !camp::spaced(world, &self.camp, &others, kind, tile, b) {
            return Err(Refusal::Taken);
        }
        if !camp::room_for_fields(world, &self.camp, &others, kind, tile, b) {
            return Err(Refusal::Crowded);
        }
        let around = Some((self.camp.tile, camp::AROUND_TOWN));
        let from = camp::doorstep(world, &self.camp);
        let open = Reach::new(world, from, around, &foot);
        let mut sides = camp::neighbors8(world, tile).into_iter();
        let by = |n: u32| !foot.contains(&n) && open.has(n) && beside(world, n, tile);
        if !sides.any(by) {
            return Err(Refusal::CutsOff);
        }
        if !path::way_around(world, &foot) {
            let before = (from, Reach::new(world, from, around, &[]));
            if camp::walls_in(world, &self.camp, &others, &foot, &before) {
                return Err(Refusal::CutsOff);
            }
        }
        if self.leaves_no_room(kind, tile, moving, &others, cfg) {
            return Err(Refusal::TownNeedsIt);
        }
        Ok(())
    }

    /// With a `kind` on `tile`, fewer of the buildings the town has yet to
    /// build by itself would find a site.
    fn leaves_no_room(
        &mut self,
        kind: BuildingKind,
        tile: u32,
        moving: Option<u32>,
        others: &[Building],
        cfg: &SimConfig,
    ) -> bool {
        let (b, people) = (&cfg.buildings, self.town_cap(cfg));
        let mut bought = self.estate.bought();
        let beds = homes::extra_beds(&self.estate, b);
        let (world, camp) = (&mut self.world, &self.camp);
        // As things are now: what is being moved still stands where it was.
        let still = moving.and_then(|id| self.buildings.iter().find(|o| o.id == id));
        let old = still.map(|o| camp::footprint(world, o.kind, o.tile));
        let stand = |w: &mut crate::world::World, foot: &[u32], on| {
            for &t in foot {
                w.set_structure(t as usize, on);
            }
        };
        if let Some(old) = &old {
            stand(world, old, true);
        }
        let before = camp::town_sites(world, camp, &self.buildings, &bought, (people, beds), b);
        camp::clear_sites(world, &before);
        if let Some(old) = &old {
            stand(world, old, false);
        }
        let mut with = others.to_vec();
        let id = moving.unwrap_or(u32::MAX);
        if moving.is_none() {
            bought.push(id);
        }
        with.push(Building {
            id,
            ..Building::site(kind, tile)
        });
        let foot = camp::footprint(world, kind, tile);
        stand(world, &foot, true);
        let after = camp::town_sites(world, camp, &with, &bought, (people, beds), b);
        camp::clear_sites(world, &after);
        stand(world, &foot, false);
        let count = |s: &[(BuildingKind, u32)], k| s.iter().filter(|(q, _)| *q == k).count();
        KINDS.iter().any(|&k| {
            // A home is a home, whoever chose it.
            let is_one = moving.is_none() && k == BuildingKind::Hut && kind == k;
            count(&after, k) + usize::from(is_one) < count(&before, k)
        })
    }

    /// Buy a building: the villagers build it next. Returns its id; takes
    /// nothing if refused.
    pub fn build(
        &mut self,
        kind: BuildingKind,
        tile: u32,
        cfg: &SimConfig,
    ) -> Result<u32, Refusal> {
        self.can_build(kind, tile, None, cfg)?;
        let cost = kind.cost(&cfg.buildings);
        if !self.overseer.spend(cost.price) {
            return Err(Refusal::NotEnoughSprigs);
        }
        let id = self.next_building_id;
        self.next_building_id += 1;
        self.buildings.push(Building {
            id,
            required: cost.work_ticks,
            capacity: cost.capacity,
            ..Building::site(kind, tile)
        });
        // Ids only increase.
        self.estate.lots.push(Lot {
            building: id,
            bought: true,
            ..Lot::default()
        });
        self.sync_structures();
        let answered = neighbors::on_chosen(self, kind, cfg);
        if answered > 0 {
            // Doing a favor never costs anything, and is not undone.
            let thanks = answered * cfg.economy.favor;
            self.overseer
                .pay(Source::Favors, cost.price + thanks, thanks, &cfg.economy);
        } else {
            self.note(Edit::Built { id }, cfg);
        }
        Ok(id)
    }

    /// Move a finished building, its people and fields with it. Staying put
    /// is free.
    pub fn move_building(&mut self, id: u32, tile: u32, cfg: &SimConfig) -> Result<(), Refusal> {
        let b = self.buildings.iter().find(|b| b.id == id);
        let b = b.ok_or(Refusal::NotForSale)?;
        let (kind, from) = (b.kind, b.tile);
        if !b.complete() {
            return Err(Refusal::NotFinished);
        }
        if from == tile {
            return Ok(());
        }
        let garden = self.judge_spot(kind, tile, Some(id), cfg)?;
        if !self.overseer.spend(cfg.buildings.move_price) {
            return Err(Refusal::NotEnoughSprigs);
        }
        self.carry(id, tile, garden, cfg);
        self.note(Edit::Shifted { id, tile: from }, cfg);
        Ok(())
    }

    /// Set building `id` down on `tile`, and its garden where `garden` says.
    fn carry(&mut self, id: u32, tile: u32, garden: Garden, cfg: &SimConfig) {
        self.ensure_runtime(cfg);
        let i = self.buildings.iter().position(|b| b.id == id);
        let i = i.expect("the caller found it");
        let (kind, from) = (self.buildings[i].kind, self.buildings[i].tile);
        let food = self.lift_fields(kind, from);
        self.lift_garden(id);
        let old = camp::footprint(&self.world, kind, from);
        self.buildings[i].tile = tile;
        let new = camp::footprint(&self.world, kind, tile);
        for &t in &old {
            self.world.set_structure(t as usize, false);
            self.world.touch(t as usize);
        }
        // A house in an old save may stand on part of another.
        self.rt.structures = None;
        self.sync_structures();
        for &t in &new {
            self.world.touch(t as usize);
        }
        if let Some(food) = food {
            self.lay_fields(tile, food, cfg);
        }
        self.lay_garden(id, garden);

        let w = self.world.width();
        for v in &mut self.villagers {
            let inside = old.contains(&v.tile);
            let bound = v.task.target.is_some_and(|t| {
                t == from
                    || old.contains(&t)
                    || kind == BuildingKind::Farm && !passable(&self.world, t)
            });
            if inside {
                v.tile = tile;
                (v.next, v.progress) = (None, 0);
                v.path.clear();
            }
            if inside && v.sleeping {
                v.task.target = Some(tile);
            } else if inside || bound {
                ai::end_task(v, &mut self.rt.claims);
                v.path.clear();
            }
            v.prev_fp = v.fp(w);
        }
    }

    /// Turn a farm's fields back into grass, unless another farm shares
    /// them. Returns the food that grew on them, None for other buildings.
    fn lift_fields(&mut self, kind: BuildingKind, tile: u32) -> Option<u32> {
        if kind != BuildingKind::Farm {
            return None;
        }
        let shared: Vec<u32> = self
            .buildings
            .iter()
            .filter(|b| b.kind == kind && b.tile != tile && b.complete())
            .flat_map(|b| camp::around(&self.world, kind, b.tile))
            .collect();
        let mut food = 0;
        for t in camp::around(&self.world, kind, tile) {
            let i = t as usize;
            if self.world.terrain_at(i) == Terrain::Farmland && !shared.contains(&t) {
                food += u32::from(self.world.amount_at(i));
                self.world.clear_resource(i);
                self.world.set_terrain(i, Terrain::Grass);
            }
        }
        Some(food)
    }

    /// Till the ground around a farm, with `food` spread over its fields.
    fn lay_fields(&mut self, tile: u32, food: u32, cfg: &SimConfig) {
        let fields = self.till(BuildingKind::Farm, tile);
        let n = fields.len() as u32;
        for (k, t) in fields.into_iter().enumerate() {
            let share = food / n + u32::from((k as u32) < food % n);
            let share = share.min(u32::from(u8::MAX)) as u8;
            self.world
                .grow_crop(t as usize, share, cfg.buildings.crops.max);
        }
    }

    /// Undo buying building `id`, unless it stands by now.
    pub(crate) fn unbuild(&mut self, id: u32, cfg: &SimConfig) -> Option<Undone> {
        let i = self.buildings.iter().position(|b| b.id == id)?;
        if self.buildings[i].complete() {
            return None;
        }
        self.ensure_runtime(cfg);
        self.sync_structures();
        let b = self.buildings.remove(i);
        self.estate.lots.retain(|l| l.building != id);
        for t in camp::footprint(&self.world, b.kind, b.tile) {
            self.world.set_structure(t as usize, false);
            self.world.touch(t as usize);
        }
        self.rt.structures = None;
        self.sync_structures();
        for v in &mut self.villagers {
            if v.task.target == Some(b.tile) {
                ai::end_task(v, &mut self.rt.claims);
                v.path.clear();
            }
        }
        let back = b.kind.cost(&cfg.buildings).price;
        self.overseer.grant(back, &cfg.economy);
        Some(Undone::Built { kind: b.kind, back })
    }

    /// Undo moving building `id` away from `tile`.
    pub(crate) fn carry_back(
        &mut self,
        id: u32,
        tile: u32,
        cfg: &SimConfig,
    ) -> Option<Result<Undone, Refusal>> {
        let kind = self.buildings.iter().find(|b| b.id == id)?.kind;
        let garden = match self.judge_spot(kind, tile, Some(id), cfg) {
            Ok(garden) => garden,
            Err(why) => return Some(Err(why)),
        };
        self.carry(id, tile, garden, cfg);
        let back = cfg.buildings.move_price;
        self.overseer.grant(back, &cfg.economy);
        Some(Ok(Undone::Shifted { kind, back }))
    }
}
