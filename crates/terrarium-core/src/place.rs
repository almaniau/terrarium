//! Putting things from the shop into the world, moving them, taking them
//! away, and undoing it.
//!
//! Each of these is an input from the player, applied and paid at once. A
//! thing's `tile` is the north-west corner of what it stands on. What lies
//! flat only keeps the town from building, farming, or growing there; what
//! stands also blocks the way.

use crate::bridge;
use crate::camp::{self, BuildingKind, Sites, chebyshev};
use crate::catalog::{Sale, Thing};
use crate::config::SimConfig;
use crate::homes;
use crate::neighbors;
use crate::overseer::{Edit, LandBefore, Placed};
use crate::passage::Object;
use crate::path::{self, Reach, beside, passable};
use crate::sim::SimState;
use crate::terrain::{Resource, Terrain};
use crate::villager::Villager;
use crate::world::World;

/// Why a thing cannot go somewhere, or an edit cannot be undone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Refusal {
    NotForSale,
    /// The town builds its projects in order, one at a time.
    OneAtATime,
    NotEnoughSprigs,
    OffTheMap,
    Unseen,
    Water,
    /// Hills, rock, or the end of a ramp or bridge, or not all on one level.
    Ground,
    Field,
    /// A tree, a bush, or a rock.
    Wild,
    /// A building, the fire, or another placed thing.
    Taken,
    Somebody,
    CutsOff,
    TownNeedsIt,
    Crowded,
    TooMany,
    NothingToUndo,
    /// Farther out than the town builds.
    TooFar,
    /// A building still going up.
    NotFinished,
    /// Nobody can move in: every bed is taken.
    NoBed,
    /// The town holds no more people.
    TownFull,
    /// No shore a newcomer could land on and walk to the town.
    NoShore,
    /// They had a present already.
    Today,
    /// No tree to fell there, no rock to clear, or no water to fill in.
    Nothing,
    /// The deep sea and the rivers stay where they are.
    TooDeep,
    /// Beyond a river, or up a ledge, with no way there.
    Beyond,
    /// A bridge, and there is no water.
    Dry,
    /// More water than the bridge can span.
    TooWide,
    /// The banks, or the water between them, are not on one level.
    Uneven,
    /// Stairs, and there is no ledge, or it goes up the other way.
    Flat,
    /// More levels than the stairs go up.
    TooHigh,
}

/// How much of the land may be out of reach after a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Loss {
    /// No more than a yard.
    Yard,
    /// Any of it: a bridge or stairs lead there. But nobody is left there, nor a
    /// building or a field, and the town keeps room enough to live off.
    Land,
    /// The same for a bridge or stairs that go: the town lived without them
    /// before, however little room that is.
    Way,
}

/// How something covers the ground it is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cover {
    Flat,
    Stands,
    /// Blocks the way like anything that stands, and nothing is built right
    /// beside it.
    Water,
}

impl Refusal {
    pub fn message(self) -> &'static str {
        match self {
            Refusal::NotForSale => "That is not for sale today",
            Refusal::OneAtATime => "The town builds one thing at a time",
            Refusal::NotEnoughSprigs => "You have not saved up enough for that",
            Refusal::OffTheMap => "That is beyond the edge of the world",
            Refusal::Unseen => "Nobody has seen that land yet",
            Refusal::Water => "That would get wet",
            Refusal::Ground => "It needs level, open ground",
            Refusal::Field => "Food grows there",
            Refusal::Wild => "Something grows or lies there",
            Refusal::Taken => "Something is in the way",
            Refusal::Somebody => "Somebody is standing there",
            Refusal::CutsOff => "That would block somebody's way",
            Refusal::TownNeedsIt => "The town needs that spot to grow",
            Refusal::Crowded => "There is no room for more around here",
            Refusal::TooMany => "The world is full of things already",
            Refusal::NothingToUndo => "There is nothing to undo",
            Refusal::TooFar => "That is too far from the town",
            Refusal::NotFinished => "It is still being built",
            Refusal::NoBed => "No free bed",
            Refusal::TownFull => "Full town",
            Refusal::NoShore => "No shore in reach",
            Refusal::Today => "One a day",
            Refusal::Nothing => "Nothing there",
            Refusal::TooDeep => "Too deep",
            Refusal::Beyond => "Nobody can get there",
            Refusal::Dry => "That goes over water",
            Refusal::TooWide => "The water is too wide for it",
            Refusal::Uneven => "The banks are not level",
            Refusal::Flat => "That goes up a ledge",
            Refusal::TooHigh => "The ledge is too high for it",
        }
    }
}

/// What went into a project, and whether that finished it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paid {
    pub amount: u32,
    pub done: bool,
}

/// What `undo` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Undone {
    /// Taken away again, and this much paid back.
    Placed {
        item: u16,
        back: u32,
    },
    Moved {
        item: u16,
    },
    /// Put back, and this much paid again.
    Removed {
        item: u16,
        cost: u32,
    },
    /// A chosen building will not be built after all.
    Built {
        kind: BuildingKind,
        back: u32,
    },
    /// A building is back where it stood.
    Shifted {
        kind: BuildingKind,
        back: u32,
    },
    /// A home is as it was.
    Improved {
        back: u32,
    },
    /// The land is as it was.
    Land {
        back: u32,
    },
}

/// What the town builds.
pub(crate) const KINDS: [BuildingKind; 4] = [
    BuildingKind::Hut,
    BuildingKind::Farm,
    BuildingKind::Storehouse,
    BuildingKind::Well,
];

/// Some kind of building has fewer sites in `after` than in `before`, near or
/// in all.
pub(crate) fn fewer(after: &Sites, before: &Sites) -> bool {
    KINDS.iter().any(|&k| {
        let (now, had) = (after.count(k), before.count(k));
        now[0] < had[0] || now[1] < had[1]
    })
}

/// How far around a spot `most_near` counts.
const NEAR: u32 = 16;

/// The tiles `thing` covers with its north-west corner on `tile`, or None
/// where it would reach over the edge of the map.
pub(crate) fn tiles_of(world: &World, thing: &Thing, tile: u32, turn: u8) -> Option<Vec<u32>> {
    if tile as usize >= world.len() {
        return None;
    }
    let (x, y) = world.xy(tile as usize);
    let (w, d) = thing.size(turn);
    if x + w > world.width() || y + d > world.height() {
        return None;
    }
    let row = move |dy| (0..w).map(move |dx| (x + dx, y + dy));
    Some(
        (0..d)
            .flat_map(row)
            .map(|(x, y)| world.idx(x, y) as u32)
            .collect(),
    )
}

pub(crate) fn mark(world: &mut World, tiles: &[u32], flat: Option<bool>) {
    for &t in tiles {
        world.set_decor(t as usize, flat);
    }
}

/// Mark them for good: the ground there is drawn again.
pub(crate) fn settle(world: &mut World, tiles: &[u32], flat: Option<bool>) {
    mark(world, tiles, flat);
    for &t in tiles {
        world.touch(t as usize);
    }
}

/// What the land has to say against a thing on `t`.
pub(crate) fn land_allows(world: &World, t: u32) -> Result<(), Refusal> {
    open_ground(world, t)?;
    if world.crossing_at(t as usize) != 0 {
        return Err(Refusal::Ground);
    }
    Ok(())
}

/// The same, but for a ramp or a bridge there.
pub(crate) fn open_ground(world: &World, t: u32) -> Result<(), Refusal> {
    let i = t as usize;
    let land = world.terrain_at(i);
    if !world.is_known(i) {
        return Err(Refusal::Unseen);
    }
    if land.is_water() {
        return Err(Refusal::Water);
    }
    if land == Terrain::Farmland {
        return Err(Refusal::Field);
    }
    if world.decor_at(i) || world.object_at(i) == Some(Object::Structure) {
        return Err(Refusal::Taken);
    }
    if world.object_at(i).is_some() {
        return Err(Refusal::Wild);
    }
    if world.dug_at(i)
        || !matches!(
            land,
            Terrain::Grass | Terrain::Sand | Terrain::Forest | Terrain::Hills
        )
    {
        return Err(Refusal::Ground);
    }
    if world.resource_at(i) != Resource::None {
        return Err(Refusal::Wild);
    }
    Ok(())
}

/// The open tiles beside `object`, where villagers stand to use it.
fn sides(world: &World, object: u32) -> Vec<u32> {
    let mut s = camp::neighbors8(world, object);
    s.retain(|&n| beside(world, n, object));
    s
}

impl SimState {
    fn thing_tiles(&self, p: &Placed, cfg: &SimConfig) -> Option<(Vec<u32>, bool)> {
        let thing = cfg.catalog.thing(p.item)?;
        let tiles = if thing.span > 0 {
            bridge::span(&self.world, thing, p.tile, p.turn).ok()?.tiles
        } else {
            tiles_of(&self.world, thing, p.tile, p.turn)?
        };
        Some((tiles, thing.flat))
    }

    /// The tiles a placed thing covers.
    pub fn placed_tiles(&self, p: &Placed, cfg: &SimConfig) -> Vec<u32> {
        self.thing_tiles(p, cfg).map_or(Vec::new(), |(t, _)| t)
    }

    /// The placed thing standing or lying on `tile`.
    pub fn placed_at(&self, tile: u32, cfg: &SimConfig) -> Option<&Placed> {
        if !self.world.decor_at(tile as usize) {
            return None;
        }
        let covers = |p: &&Placed| self.placed_tiles(p, cfg).contains(&tile);
        self.overseer.placed.iter().find(covers)
    }

    /// Whether `item` could go on `tile` now, Sprigs aside. `moving` is the
    /// placed thing being moved there, if it is one.
    pub fn can_place(
        &mut self,
        item: u16,
        tile: u32,
        turn: u8,
        moving: Option<u32>,
        cfg: &SimConfig,
    ) -> Result<(), Refusal> {
        self.check(item, tile, turn, moving, false, cfg).map(|_| ())
    }

    /// `can_place`, giving the tiles it would cover. The world is tried out
    /// with the thing in place and left exactly as it was. Undo puts things
    /// where they were (`again`), so how many there are and what the town
    /// will need was settled then.
    fn check(
        &mut self,
        item: u16,
        tile: u32,
        turn: u8,
        moving: Option<u32>,
        again: bool,
        cfg: &SimConfig,
    ) -> Result<Vec<u32>, Refusal> {
        let thing = cfg.catalog.thing(item).ok_or(Refusal::NotForSale)?;
        self.sync_structures();
        if thing.is_way() {
            return self.check_way(thing, (tile, turn), moving, again, cfg);
        }
        let tiles = tiles_of(&self.world, thing, tile, turn).ok_or(Refusal::OffTheMap)?;
        let lifted = moving
            .and_then(|id| self.overseer.placed.iter().find(|p| p.id == id))
            .and_then(|p| self.thing_tiles(p, cfg));
        let before = self.world.begin_trial();
        if let Some((from, _)) = &lifted {
            mark(&mut self.world, from, None);
        }
        let verdict = self.judge(thing, &tiles, moving, again, cfg);
        if let Some((from, flat)) = &lifted {
            mark(&mut self.world, from, Some(*flat));
        }
        self.world.end_trial(before);
        verdict.map(|()| tiles)
    }

    fn judge(
        &mut self,
        thing: &Thing,
        tiles: &[u32],
        moving: Option<u32>,
        again: bool,
        cfg: &SimConfig,
    ) -> Result<(), Refusal> {
        let world = &self.world;
        for &t in tiles {
            land_allows(world, t)?;
        }
        let level = |t: u32| world.level_at(t as usize);
        if tiles.iter().any(|&t| level(t) != level(tiles[0])) {
            return Err(Refusal::Ground);
        }
        if tiles.iter().any(|&t| self.trade.takes_up(t, self.tick)) {
            return Err(Refusal::Taken);
        }
        let here = |t: u32| tiles.contains(&t);
        if !thing.flat
            && self
                .villagers
                .iter()
                .any(|v| here(v.tile) || v.next.is_some_and(here))
            || !thing.flat && tiles.iter().any(|&t| self.visitors.stands_on(t))
        {
            return Err(Refusal::Somebody);
        }
        let w = world.width();
        let others = || self.overseer.placed.iter().filter(|p| Some(p.id) != moving);
        if !again && others().count() >= cfg.catalog.most as usize {
            return Err(Refusal::TooMany);
        }
        let near = others().filter(|p| chebyshev(w, p.tile, tiles[0]) <= NEAR);
        if !again && near.count() >= cfg.catalog.most_near as usize {
            return Err(Refusal::Crowded);
        }
        if !thing.flat && self.cuts_off(tiles, cfg) {
            return Err(Refusal::CutsOff);
        }
        let cover = if thing.flat {
            Cover::Flat
        } else {
            Cover::Stands
        };
        if !again && self.chokes_town(tiles, cover, cfg) {
            return Err(Refusal::TownNeedsIt);
        }
        Ok(())
    }

    /// Blocking `tiles` would keep somebody from the fire, a building, or a
    /// field, or close off more land than a yard.
    pub(crate) fn cuts_off(&mut self, tiles: &[u32], cfg: &SimConfig) -> bool {
        let used = self.used_from();
        let close = used
            .iter()
            .any(|(_, s)| s.iter().any(|t| tiles.contains(t)));

        mark(&mut self.world, tiles, Some(false));
        let fine = !close && path::way_around(&self.world, tiles);
        let after = (!fine).then(|| self.walked());
        mark(&mut self.world, tiles, None);
        let Some(after) = after else {
            return false;
        };
        let before = self.walked();
        mark(&mut self.world, tiles, Some(false));
        let cut = self.shut_out(tiles, &used, &before, &after, Loss::Yard, cfg);
        mark(&mut self.world, tiles, None);
        cut
    }

    /// The fire and every building, and where each can be used from as
    /// things are.
    pub(crate) fn used_from(&self) -> Vec<(u32, Vec<u32>)> {
        let fire = self.camp.tile;
        let places = std::iter::once(fire).chain(self.buildings.iter().map(|b| b.tile));
        places.map(|o| (o, sides(&self.world, o))).collect()
    }

    /// Every tile that can be walked to from the fire.
    pub(crate) fn walked(&self) -> Reach {
        let start = camp::doorstep(&self.world, &self.camp);
        Reach::new(&self.world, start, None, &[])
    }

    /// Something that could be walked to from the fire `before` cannot be
    /// `after`, with `tiles` blocked.
    pub(crate) fn shut_out(
        &self,
        tiles: &[u32],
        used: &[(u32, Vec<u32>)],
        before: &Reach,
        after: &Reach,
        loss: Loss,
        cfg: &SimConfig,
    ) -> bool {
        let world = &self.world;
        let any = |r: &Reach, at: &[u32]| at.iter().any(|&t| r.has(t));
        let shut = |(o, was): &(u32, Vec<u32>)| any(before, was) && !any(after, &sides(world, *o));
        if used.iter().any(shut) {
            return true;
        }
        for v in &self.villagers {
            // Somebody at home steps out to any side.
            let mut from = vec![v.tile];
            if !passable(world, v.tile) {
                from = camp::neighbors8(world, v.tile);
            }
            if any(before, &from) && !any(after, &from) {
                return true;
            }
        }
        let mut lost = 0;
        for t in before.tiles().filter(|&t| !after.has(t)) {
            if tiles.contains(&t) {
                continue;
            }
            lost += 1;
            let unseen = |n: u32| !world.is_known(n as usize);
            let field = world.terrain_at(t as usize) == Terrain::Farmland;
            let too_much = match loss {
                Loss::Land | Loss::Way => field,
                Loss::Yard => {
                    lost > cfg.catalog.pocket || camp::neighbors8(world, t).into_iter().any(unseen)
                }
            };
            if too_much || world.resource_at(t as usize) == Resource::Crop {
                return true;
            }
        }
        let land = loss == Loss::Land && lost > cfg.catalog.pocket;
        loss != Loss::Yard
            && (land && after.tiles().count() < cfg.land.roam as usize
                || self
                    .visitors
                    .tiles()
                    .any(|t| before.has(t) && !after.has(t)))
    }

    /// None of `tiles` is anywhere the town would build.
    fn is_out_of_town(&self, tiles: &[u32], cfg: &SimConfig) -> bool {
        let b = &cfg.buildings;
        let reach = b.max_radius.max(b.crowded_radius).max(camp::AROUND_TOWN) + 3;
        let (w, fire) = (self.world.width(), self.camp.tile);
        tiles.iter().all(|&t| chebyshev(w, t, fire) > reach)
    }

    /// Where the buildings still to come would go, or None if `tiles` make
    /// no difference to that.
    pub(crate) fn room_to_grow(&mut self, tiles: &[u32], cfg: &SimConfig) -> Option<Sites> {
        if self.is_out_of_town(tiles, cfg) {
            return None;
        }
        let b = &cfg.buildings;
        let people = (self.town_cap(cfg), homes::extra_beds(&self.estate, b));
        let bought = self.estate.bought();
        let before = self.world.begin_trial();
        let sites = camp::town_sites(
            &mut self.world,
            &self.camp,
            &self.buildings,
            &bought,
            people,
            b,
        );
        camp::clear_sites(&mut self.world, &sites);
        self.world.end_trial(before);
        Some(sites)
    }

    /// With `tiles` covered, fewer of the buildings still to come would find
    /// a site.
    pub(crate) fn chokes_town(&mut self, tiles: &[u32], cover: Cover, cfg: &SimConfig) -> bool {
        if self.is_out_of_town(tiles, cfg) {
            return false;
        }
        let b = &cfg.buildings;
        let (w, fire) = (self.world.width(), self.camp.tile);
        let flat = cover == Cover::Flat;
        let beds = homes::extra_beds(&self.estate, b);
        let people = (self.town_cap(cfg), beds);
        let (camp, buildings) = (&self.camp, &self.buildings);
        let bought = self.estate.bought();
        let sites = |w: &mut World| camp::town_sites(w, camp, buildings, &bought, people, b);
        let before = sites(&mut self.world);

        mark(&mut self.world, tiles, Some(flat));
        let mut lent = tiles.to_vec();
        lent.retain(|&t| cover == Cover::Water && !self.world.dug_at(t as usize));
        self.world.lend_dug(&lent, true);
        // Clear of every one of those sites, the ways around them, and the
        // ways between them, it leaves them all as they are.
        let world = &self.world;
        let room = if flat { 1 } else { path::DETOUR };
        let spoils = |&(kind, t): &(BuildingKind, u32)| {
            camp::gap(w, &camp::footprint(world, kind, t), tiles) <= room
        };
        let clear = !before.all.iter().any(spoils)
            && (flat
                || path::way_around(world, tiles) && camp::gap(w, &[fire], tiles) > path::DETOUR);
        camp::clear_sites(&mut self.world, &before);
        let after = (!clear).then(|| {
            let after = sites(&mut self.world);
            camp::clear_sites(&mut self.world, &after);
            after
        });
        self.world.lend_dug(&lent, false);
        mark(&mut self.world, tiles, None);
        after.is_some_and(|after| fewer(&after, &before))
    }

    pub(crate) fn note(&mut self, edit: Edit, cfg: &SimConfig) {
        let j = &mut self.overseer.journal;
        j.push(edit);
        let over = j.len().saturating_sub(cfg.catalog.undo as usize);
        j.drain(..over);
    }

    /// Buy a thing, or mark out a project's site, and put it down. Returns its id; takes nothing if refused.
    pub fn place(
        &mut self,
        item: u16,
        tile: u32,
        turn: u8,
        cfg: &SimConfig,
    ) -> Result<u32, Refusal> {
        let thing = cfg.catalog.thing(item).ok_or(Refusal::NotForSale)?;
        let in_parts = thing.in_parts();
        if !self.for_sale(item, cfg) {
            return Err(if in_parts {
                Refusal::OneAtATime
            } else {
                Refusal::NotForSale
            });
        }
        // Such a site is free: it is paid for bit by bit.
        let price = if in_parts { 0 } else { thing.price };
        let turn = turn % thing.turns;
        let tiles = self.check(item, tile, turn, None, false, cfg)?;
        if !self.overseer.spend(price) {
            return Err(Refusal::NotEnoughSprigs);
        }
        let id = self.overseer.next_placed_id;
        let p = Placed {
            id,
            item,
            tile,
            turn,
            paid: price,
        };
        self.set_down(&p, &tiles, thing, cfg);
        let o = &mut self.overseer;
        o.next_placed_id += 1;
        o.placed.push(p);
        if !in_parts && !o.owned.contains(&item) {
            o.owned.push(item);
        }
        if neighbors::on_placed(self, item, tile, cfg) > 0 {
            // It is theirs now: never undone, and nothing is paid back.
            self.overseer
                .placed
                .last_mut()
                .expect("just put there")
                .paid = 0;
        } else {
            self.note(Edit::Placed { id }, cfg);
        }
        Ok(id)
    }

    /// Put placed thing `i` where `tile` and `turn` say. Returns where it was.
    fn shift(
        &mut self,
        i: usize,
        tile: u32,
        turn: u8,
        again: bool,
        cfg: &SimConfig,
    ) -> Result<(u32, u8), Refusal> {
        let p = self.overseer.placed[i].clone();
        let to = self.check(p.item, tile, turn, Some(p.id), again, cfg)?;
        let q = &mut self.overseer.placed[i];
        (q.tile, q.turn) = (tile, turn);
        let q = q.clone();
        if let Some(thing) = cfg.catalog.thing(p.item) {
            self.pick_up(&p, cfg);
            self.set_down(&q, &to, thing, cfg);
        }
        Ok((p.tile, p.turn))
    }

    /// Put `p` on `tiles` in the world.
    fn set_down(&mut self, p: &Placed, tiles: &[u32], thing: &Thing, cfg: &SimConfig) {
        settle(&mut self.world, tiles, Some(thing.flat));
        if let Some(way) = self.way_of(p, cfg) {
            way.lay(&mut self.world);
            self.world.look_at_ways();
        }
    }

    /// Take `p` out of the world.
    fn pick_up(&mut self, p: &Placed, cfg: &SimConfig) {
        if let Some((tiles, _)) = self.thing_tiles(p, cfg) {
            let way = self.way_of(p, cfg);
            settle(&mut self.world, &tiles, None);
            if let Some(way) = way {
                way.lift(&mut self.world);
                self.world.look_at_ways();
            }
        }
    }

    fn index_of(&self, id: u32) -> Option<usize> {
        // Ids only increase, and a thing put back goes where it was.
        let placed = &self.overseer.placed;
        placed.binary_search_by_key(&id, |p| p.id).ok()
    }

    /// Move or turn a placed thing. Free.
    pub fn move_placed(
        &mut self,
        id: u32,
        tile: u32,
        turn: u8,
        cfg: &SimConfig,
    ) -> Result<(), Refusal> {
        let i = self.index_of(id).ok_or(Refusal::NotForSale)?;
        let p = &self.overseer.placed[i];
        let turns = cfg.catalog.thing(p.item).map_or(1, |t| t.turns);
        let turn = turn % turns;
        if (p.tile, p.turn) == (tile, turn) {
            return Ok(());
        }
        let (tile, turn) = self.shift(i, tile, turn, false, cfg)?;
        self.note(Edit::Moved { id, tile, turn }, cfg);
        Ok(())
    }

    /// Lift placed thing `i` out of the world and pay it back.
    fn lift(&mut self, i: usize, cfg: &SimConfig) -> Placed {
        let p = self.overseer.placed.remove(i);
        self.pick_up(&p, cfg);
        self.overseer.grant(p.paid, &cfg.economy);
        p
    }

    /// Pay `amount` towards project or way `id`, or only what is missing if
    /// that is less. Takes nothing if refused.
    pub fn pay_towards(&mut self, id: u32, amount: u32, cfg: &SimConfig) -> Result<Paid, Refusal> {
        let i = self.index_of(id).ok_or(Refusal::NotForSale)?;
        let missing = cfg.catalog.missing(&self.overseer.placed[i]);
        let amount = amount.min(missing);
        if amount == 0 {
            return Err(Refusal::NotForSale);
        }
        if !self.overseer.spend(amount) {
            return Err(Refusal::NotEnoughSprigs);
        }
        let o = &mut self.overseer;
        o.placed[i].paid += amount;
        // Undo must not sweep away what has been paid into.
        o.journal.retain(|e| *e != Edit::Placed { id });
        let p = o.placed[i].clone();
        let done = amount == missing;
        if done
            && let Some(thing) = cfg.catalog.thing(p.item).filter(|t| t.is_way())
            && let Some((tiles, _)) = self.thing_tiles(&p, cfg)
        {
            // Now it can be crossed or climbed.
            self.set_down(&p, &tiles, thing, cfg);
        }
        Ok(Paid { amount, done })
    }

    /// Take a placed thing away. Returns the Sprigs paid back: all of them.
    /// None if it has to stay (`may_take_away`).
    pub fn take_away(&mut self, id: u32, cfg: &SimConfig) -> Option<u32> {
        self.may_take_away(id, cfg).ok()?;
        let i = self.index_of(id)?;
        let p = self.lift(i, cfg);
        let paid = p.paid;
        self.note(Edit::Removed(p), cfg);
        Some(paid)
    }

    /// Undo the last placement, move, or removal that still can be. One that
    /// is refused for good (a house went up there) is forgotten; one that
    /// only has to wait is kept.
    pub fn undo(&mut self, cfg: &SimConfig) -> Result<Undone, Refusal> {
        while let Some(edit) = self.overseer.journal.pop() {
            let done = match &edit {
                Edit::Placed { id } => self.index_of(*id).map(|i| {
                    let p = self.lift(i, cfg);
                    let next = &mut self.overseer.next_placed_id;
                    if *next == p.id + 1 {
                        *next = p.id;
                    }
                    Ok(Undone::Placed {
                        item: p.item,
                        back: p.paid,
                    })
                }),
                &Edit::Moved { id, tile, turn } => self.index_of(id).map(|i| {
                    let item = self.overseer.placed[i].item;
                    self.shift(i, tile, turn, true, cfg)
                        .map(|_| Undone::Moved { item })
                }),
                Edit::Removed(p) => cfg
                    .catalog
                    .thing(p.item)
                    .map(|thing| self.put_back(p, thing, cfg)),
                Edit::Land { paid, was } => self.unshape(*paid, was, cfg),
                &Edit::Built { id } => self.unbuild(id, cfg).map(Ok),
                &Edit::Shifted { id, tile } => self.carry_back(id, tile, cfg),
                &Edit::Improved { id, paid, was } => self.unimprove(id, paid, was, cfg).map(Ok),
                &Edit::Saved { id, paid } => self.unsave(id, paid, cfg).map(Ok),
            };
            match done {
                None => {}
                Some(Err(why)) => {
                    if matches!(why, Refusal::Somebody | Refusal::NotEnoughSprigs) {
                        self.overseer.journal.push(edit);
                    }
                    return Err(why);
                }
                Some(done) => return done,
            }
        }
        Err(Refusal::NothingToUndo)
    }

    /// Put the land back as it was, except under what has been built, laid
    /// out, or planted there since.
    fn unshape(
        &mut self,
        paid: u32,
        was: &[LandBefore],
        cfg: &SimConfig,
    ) -> Option<Result<Undone, Refusal>> {
        let taken = self.protected_tiles();
        let free = |l: &&LandBefore| {
            let i = l.tile as usize;
            taken.binary_search(&l.tile).is_err()
                && self.world.terrain_at(i) != Terrain::Farmland
                && self.world.growth_at(i).is_none()
                && !self.land.is_cleared(l.tile)
        };
        let back: Vec<&LandBefore> = was.iter().filter(free).collect();
        let here = |t: u32| back.iter().any(|l| l.tile == t);
        let on = |v: &Villager| here(v.tile) || v.next.is_some_and(here);
        if self.villagers.iter().any(on) {
            return Some(Err(Refusal::Somebody));
        }
        if back.is_empty() {
            return None;
        }
        for l in back {
            self.world.restore_land(l);
        }
        self.world.refresh_passage();
        self.overseer.grant(paid, &cfg.economy);
        Some(Ok(Undone::Land { back: paid }))
    }

    fn put_back(&mut self, p: &Placed, thing: &Thing, cfg: &SimConfig) -> Result<Undone, Refusal> {
        let project = thing.sale == Sale::Project;
        let again = self.overseer.placed.iter().any(|o| o.item == p.item);
        let half = thing.in_parts() && cfg.catalog.missing(p) > 0;
        if project && again || half && self.half_paid(thing.sale, cfg).is_some() {
            return Err(Refusal::OneAtATime);
        }
        let tiles = self.check(p.item, p.tile, p.turn, None, true, cfg)?;
        if !self.overseer.spend(p.paid) {
            return Err(Refusal::NotEnoughSprigs);
        }
        self.set_down(p, &tiles, thing, cfg);
        let placed = &mut self.overseer.placed;
        let at = placed.partition_point(|o| o.id < p.id);
        placed.insert(at, p.clone());
        Ok(Undone::Removed {
            item: p.item,
            cost: p.paid,
        })
    }

    /// After loading: mark what is placed in the world. A thing the catalog
    /// no longer knows, or that cannot be where it says, is paid back.
    pub(crate) fn settle_placed(&mut self, cfg: &SimConfig) {
        let mut placed = std::mem::take(&mut self.overseer.placed);
        placed.sort_by_key(|p| p.id);
        placed.dedup_by_key(|p| p.id);
        for p in placed {
            let free = |t: &u32| !self.world.decor_at(*t as usize);
            match self.thing_tiles(&p, cfg) {
                Some((tiles, flat)) if tiles.iter().all(free) => {
                    mark(&mut self.world, &tiles, Some(flat));
                    if let Some(way) = self.way_of(&p, cfg) {
                        way.lay(&mut self.world);
                    }
                    let next = &mut self.overseer.next_placed_id;
                    *next = (*next).max(p.id.saturating_add(1));
                    self.overseer.placed.push(p);
                }
                _ => self.overseer.grant(p.paid, &cfg.economy),
            }
        }
        if self.world.has_ways() {
            self.world.look_at_ways();
        }
    }
}
