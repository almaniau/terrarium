//! Homes that differ: bigger ones, hearths, gardens, and colors.
//!
//! Each is an input from the player, paid and done at once, for one finished
//! home at a time. What a home has is kept in its [`Lot`]; a garden is also
//! marked on the ground, so that nothing else is put there.

use crate::build::{Estate, Garden, Lot};
use crate::camp::{self, Building, BuildingKind};
use crate::config::{BuildingConfig, HomeConfig, SimConfig};
use crate::neighbors;
use crate::overseer::Edit;
use crate::place::{Cover, Refusal, Undone, land_allows, settle};
use crate::sim::SimState;
use crate::troubles::Need;

/// How many colors there are for a roof and for a door. 0 is as built.
pub const ROOFS: u8 = 5;
pub const DOORS: u8 = 5;

/// One thing done to a home.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Upgrade {
    /// Sleeps more.
    Bigger,
    Hearth,
    Garden,
    Roof(u8),
    Door(u8),
}

impl Upgrade {
    pub fn price(self, h: &HomeConfig) -> u32 {
        match self {
            Upgrade::Bigger => h.bigger,
            Upgrade::Hearth => h.hearth,
            Upgrade::Garden => h.garden,
            Upgrade::Roof(_) | Upgrade::Door(_) => h.paint,
        }
    }
}

impl Estate {
    /// What the player made of `building`.
    pub fn lot(&self, building: u32) -> Lot {
        let at = self.lots.binary_search_by_key(&building, |l| l.building);
        at.map_or(
            Lot {
                building,
                ..Lot::default()
            },
            |i| self.lots[i],
        )
    }

    /// Keep `lot`, or forget it if it says nothing.
    fn keep(&mut self, lot: Lot) {
        let plain = Lot {
            building: lot.building,
            ..Lot::default()
        };
        let at = self
            .lots
            .binary_search_by_key(&lot.building, |l| l.building);
        match at {
            Ok(i) if lot == plain => drop(self.lots.remove(i)),
            Ok(i) => self.lots[i] = lot,
            Err(_) if lot == plain => {}
            Err(i) => self.lots.insert(i, lot),
        }
    }
}

/// Beds the bigger homes have on top of what the town plans with.
pub(crate) fn extra_beds(estate: &Estate, cfg: &BuildingConfig) -> u32 {
    let big = estate.lots.iter().filter(|l| l.big).count() as u32;
    big * cfg.homes.beds.saturating_sub(cfg.hut.capacity)
}

impl SimState {
    /// The most villagers the town holds: more with bigger homes.
    pub fn town_cap(&self, cfg: &SimConfig) -> u32 {
        let n = &cfg.neighbors;
        (n.town_cap + extra_beds(&self.estate, &cfg.buildings)).min(n.town_most)
    }

    /// Whether `what` could be done to home `id` now, Sprigs aside.
    pub fn can_improve(&mut self, id: u32, what: Upgrade, cfg: &SimConfig) -> Result<(), Refusal> {
        self.judge_upgrade(id, what, cfg).map(|_| ())
    }

    /// `can_improve`, giving where a garden would go.
    fn judge_upgrade(
        &mut self,
        id: u32,
        what: Upgrade,
        cfg: &SimConfig,
    ) -> Result<Garden, Refusal> {
        let home = |b: &&Building| b.id == id && b.kind == BuildingKind::Hut;
        let b = self.buildings.iter().find(home);
        let b = b.ok_or(Refusal::NotForSale)?;
        if !b.complete() {
            return Err(Refusal::NotFinished);
        }
        let lot = self.estate.lot(id);
        let new = match what {
            Upgrade::Bigger => !lot.big && b.capacity < cfg.buildings.homes.beds,
            Upgrade::Hearth => !lot.hearth,
            Upgrade::Garden => lot.garden == Garden::None,
            Upgrade::Roof(c) => c < ROOFS && c != lot.roof,
            Upgrade::Door(c) => c < DOORS && c != lot.door,
        };
        if !new {
            return Err(Refusal::NotForSale);
        }
        if what != Upgrade::Garden {
            return Ok(Garden::None);
        }
        let tile = b.tile;
        self.sync_structures();
        self.garden_side(tile, cfg).ok_or(Refusal::Crowded)
    }

    /// The west tile of the garden home `id` would get, if it can have one.
    pub fn garden_site(&mut self, id: u32, cfg: &SimConfig) -> Option<u32> {
        let side = self.judge_upgrade(id, Upgrade::Garden, cfg).ok()?;
        let b = self.buildings.iter().find(|b| b.id == id)?;
        self.plot(b.tile, side).map(|[west, _]| west)
    }

    /// Improve home `id`. Takes nothing if refused.
    pub fn improve(&mut self, id: u32, what: Upgrade, cfg: &SimConfig) -> Result<(), Refusal> {
        let garden = self.judge_upgrade(id, what, cfg)?;
        let paid = what.price(&cfg.buildings.homes);
        if !self.overseer.spend(paid) {
            return Err(Refusal::NotEnoughSprigs);
        }
        let mut lot = self.estate.lot(id);
        // What it takes to undo it: the color there was.
        let mut was = what;
        match what {
            Upgrade::Bigger => {
                lot.big = true;
                self.set_beds(id, cfg.buildings.homes.beds);
            }
            Upgrade::Hearth => lot.hearth = true,
            Upgrade::Garden => {}
            Upgrade::Roof(c) => was = Upgrade::Roof(std::mem::replace(&mut lot.roof, c)),
            Upgrade::Door(c) => was = Upgrade::Door(std::mem::replace(&mut lot.door, c)),
        }
        self.estate.keep(lot);
        if what == Upgrade::Garden {
            self.lay_garden(id, garden);
        }
        let wished = what == Upgrade::Hearth && neighbors::on_hearth(self, id, cfg) > 0;
        let day = self.calendar(cfg).day;
        let needed = what == Upgrade::Hearth && self.troubles.answered(Need::Cold, id, day);
        // What somebody wished for or needed is not taken back.
        if !wished && !needed {
            self.note(Edit::Improved { id, paid, was }, cfg);
        }
        Ok(())
    }

    /// Undo an improvement, unless somebody sleeps in the new beds by now.
    pub(crate) fn unimprove(
        &mut self,
        id: u32,
        paid: u32,
        was: Upgrade,
        cfg: &SimConfig,
    ) -> Option<Undone> {
        let b = self.buildings.iter().find(|b| b.id == id)?;
        let mut lot = self.estate.lot(id);
        match was {
            Upgrade::Bigger => {
                if b.residents.len() as u32 > cfg.buildings.hut.capacity {
                    return None;
                }
                lot.big = false;
                self.set_beds(id, cfg.buildings.hut.capacity);
            }
            Upgrade::Hearth => lot.hearth = false,
            Upgrade::Garden => {
                self.lift_garden(id);
                lot.garden = Garden::None;
            }
            Upgrade::Roof(c) => lot.roof = c,
            Upgrade::Door(c) => lot.door = c,
        }
        self.estate.keep(lot);
        self.overseer.grant(paid, &cfg.economy);
        Some(Undone::Improved { back: paid })
    }

    fn set_beds(&mut self, id: u32, beds: u32) {
        if let Some(b) = self.buildings.iter_mut().find(|b| b.id == id) {
            b.capacity = beds;
        }
    }

    /// The two tiles a garden lies on, `side` of a home on `tile`, if they
    /// are on the map.
    fn plot(&self, tile: u32, side: Garden) -> Option<[u32; 2]> {
        let (dx, dy) = match side {
            Garden::None => return None,
            Garden::SouthEast => (2, 1),
            Garden::SouthWest => (-2, 1),
            Garden::East => (2, 0),
            Garden::West => (-2, 0),
            Garden::South => (0, 2),
        };
        let (w, h) = (self.world.width(), self.world.height());
        let x = (tile % w).checked_add_signed(dx)?;
        let y = tile / w + dy;
        (x + 1 < w && y < h).then(|| [y * w + x, y * w + x + 1])
    }

    /// Where a home on `tile` has room for a garden: open, level ground that
    /// nobody needs to walk over and the town does not need to build on.
    fn garden_side(&mut self, tile: u32, cfg: &SimConfig) -> Option<Garden> {
        const SIDES: [Garden; 5] = [
            Garden::SouthEast,
            Garden::SouthWest,
            Garden::East,
            Garden::West,
            Garden::South,
        ];
        let before = self.world.begin_trial();
        let side = SIDES
            .into_iter()
            .find(|&side| self.fits_garden(tile, side, cfg));
        self.world.end_trial(before);
        side
    }

    fn fits_garden(&mut self, tile: u32, side: Garden, cfg: &SimConfig) -> bool {
        let Some(plot) = self.plot(tile, side) else {
            return false;
        };
        let level = |t: u32| self.world.level_at(t as usize);
        let open = |t: u32| land_allows(&self.world, t).is_ok() && level(t) == level(tile);
        let here = |t: u32| plot.contains(&t);
        let mut people = self.villagers.iter();
        plot.into_iter().all(open)
            && !people.any(|v| here(v.tile) || v.next.is_some_and(here))
            && !self.cuts_off(&plot, cfg)
            && !self.chokes_town(&plot, Cover::Stands, cfg)
    }

    /// Where the garden of home `id` would go with the home on `tile`. The
    /// old house and garden are off the ground already.
    pub(crate) fn garden_after_move(
        &mut self,
        id: u32,
        tile: u32,
        cfg: &SimConfig,
    ) -> Option<Garden> {
        let i = self.buildings.iter().position(|b| b.id == id)?;
        let foot = camp::footprint(&self.world, BuildingKind::Hut, tile);
        let from = std::mem::replace(&mut self.buildings[i].tile, tile);
        for &t in &foot {
            self.world.set_structure(t as usize, true);
        }
        let side = self.garden_side(tile, cfg);
        for &t in &foot {
            self.world.set_structure(t as usize, false);
        }
        self.buildings[i].tile = from;
        side
    }

    /// The ground home `id`'s garden lies on, west first; none without one.
    pub fn garden_tiles(&self, id: u32) -> Vec<u32> {
        let side = self.estate.lot(id).garden;
        let b = self.buildings.iter().find(|b| b.id == id);
        b.and_then(|b| self.plot(b.tile, side))
            .map_or(Vec::new(), Vec::from)
    }

    /// Dig the garden of home `id`.
    pub(crate) fn lay_garden(&mut self, id: u32, side: Garden) {
        let mut lot = self.estate.lot(id);
        if lot.garden != side {
            lot.garden = side;
            self.estate.keep(lot);
        }
        let plot = self.garden_tiles(id);
        settle(&mut self.world, &plot, Some(false));
    }

    pub(crate) fn lift_garden(&mut self, id: u32) {
        let plot = self.garden_tiles(id);
        settle(&mut self.world, &plot, None);
    }

    /// Food the gardens bring in on a growing day.
    pub(crate) fn pick_gardens(&mut self, each: u32) {
        let lots = self.estate.lots.iter();
        let n = lots.filter(|l| l.garden != Garden::None).count() as u32;
        self.camp.food += n * each;
    }

    /// After loading: only homes have been improved, only as far as this game
    /// knows, and the gardens lie on the ground again.
    pub(crate) fn settle_homes(&mut self, cfg: &SimConfig) {
        for mut lot in self.estate.lots.clone() {
            let b = self.buildings.iter().find(|b| b.id == lot.building);
            let home = b.is_some_and(|b| b.kind == BuildingKind::Hut && b.complete());
            if !home {
                let Lot {
                    building, bought, ..
                } = lot;
                lot = Lot {
                    building,
                    bought,
                    ..Lot::default()
                };
            }
            lot.roof = if lot.roof < ROOFS { lot.roof } else { 0 };
            lot.door = if lot.door < DOORS { lot.door } else { 0 };
            self.estate.keep(lot);
            if lot.big {
                self.set_beds(lot.building, cfg.buildings.homes.beds);
            }
            let plot = self.garden_tiles(lot.building);
            settle(&mut self.world, &plot, Some(false));
        }
    }
}
