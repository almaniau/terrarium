//! Shaping the land: the player marks trees to fell, rocks to clear, places
//! for a tree (L1), and ground to dig out or water to fill in (L2, `water`),
//! and whoever has time to spare sees to it (`ai`).
//!
//! Marking is an input from the player and costs nothing. Ground that was
//! cleared on request stays clear: the woods do not creep back over it. What
//! was planted on request always shows a tree, grows up in about a week, and
//! is left alone by the town when it wants wood. Where a tree would shut
//! somebody in or take the town's room to grow, none is planted. One that
//! would only shut off what else is marked waits until that is done.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ai::{self, Action};
use crate::camp::{self, Building, chebyshev};
use crate::config::SimConfig;
use crate::level;
use crate::neighbors;
use crate::passage::Object;
use crate::path::{self, Pathfinder, Reach, beside, passable};
use crate::place::{Cover, Refusal, land_allows, mark};
use crate::sim::SimState;
use crate::stairs;
use crate::terrain::Terrain;
use crate::villager::Good;
use crate::water::{self, Digs};
use crate::world::World;

/// A sapling that somebody is in the way of waits this many slow ticks (half
/// an hour), this often.
const AGAIN: u64 = 250;
const TRIES: u8 = 48;

/// Append only: what is marked is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Job {
    /// A tree comes down.
    Fell,
    /// A rock goes, or a heap of earth. A bush comes up again elsewhere.
    Clear,
    /// A tree goes in.
    Plant,
    /// Ground is dug out, and water comes in.
    Dig,
    /// Water, or a pit, is filled in.
    Fill,
    /// Ground is brought to another height (`level`).
    Level,
}

impl Job {
    pub const ALL: [Job; 6] = [
        Job::Fell,
        Job::Clear,
        Job::Plant,
        Job::Dig,
        Job::Fill,
        Job::Level,
    ];

    pub(crate) fn action(self) -> Action {
        match self {
            Job::Fell => Action::Fell,
            Job::Clear => Action::Clear,
            Job::Plant => Action::Plant,
            Job::Dig => Action::DigOut,
            Job::Fill => Action::FillIn,
            Job::Level => Action::Level,
        }
    }

    /// Rounds of work, and slow ticks for each. A tree takes what wood is in
    /// it.
    fn rounds(self, c: &LandConfig) -> u8 {
        match self {
            Job::Clear => c.rock_units,
            Job::Dig | Job::Fill | Job::Level => c.dig_units,
            Job::Fell | Job::Plant => 1,
        }
    }

    /// Slow ticks for one round.
    pub(crate) fn round_ticks(self, cfg: &SimConfig) -> u32 {
        match self {
            Job::Fell => cfg.villagers.work_ticks_per_unit,
            Job::Clear => cfg.land.rock_ticks,
            Job::Plant => cfg.land.plant_ticks,
            Job::Dig | Job::Fill | Job::Level => cfg.land.dig_ticks,
        }
    }

    pub(crate) fn of(action: Action) -> Option<Job> {
        if matches!(action, Action::CartOff | Action::Uproot) {
            return Some(Job::Clear);
        }
        Job::ALL.into_iter().find(|j| j.action() == action)
    }
}

/// How far along a planted tree is. Append only: saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Growth {
    Sapling,
    Young,
    Grown,
}

impl Growth {
    /// The wood in a tree this far along, of what a grown one has.
    fn wood(self, grown: u8) -> u8 {
        match self {
            Growth::Sapling => 1,
            Growth::Young => (grown / 2).max(1),
            Growth::Grown => grown,
        }
    }
}

/// Tunables from `data/land.ron`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct LandConfig {
    pub farthest: u32,
    pub most: u32,
    pub roam: u32,
    pub share: u32,
    pub food_pct: u32,
    pub rock_units: u8,
    pub bush_units: u8,
    pub rock_ticks: u32,
    pub plant_ticks: u32,
    pub young_days: u32,
    pub grown_days: u32,
    pub quiet_ticks: u32,
    pub quiet_walk: u32,
    pub dig_units: u8,
    pub dig_ticks: u32,
    pub heap_most: u32,
    pub heap_far: u32,
}

impl LandConfig {
    pub fn validate(&self) -> Result<(), String> {
        let some = [self.farthest, self.most, self.share];
        if some.contains(&0) {
            return Err("farthest, most, and share must be > 0".into());
        }
        if self.rock_units == 0
            || self.bush_units == 0
            || self.rock_ticks == 0
            || self.plant_ticks == 0
        {
            return Err("every job takes some time".into());
        }
        if self.dig_units == 0 || self.dig_ticks == 0 {
            return Err("digging takes some time".into());
        }
        if self.heap_most == 0 || self.heap_far == 0 {
            return Err("the earth has to go somewhere".into());
        }
        if self.young_days == 0 || self.young_days >= self.grown_days {
            return Err("a tree is young before it is grown".into());
        }
        Ok(())
    }

    /// How many of `people` may be at it at once.
    pub(crate) fn hands(&self, people: u32) -> u32 {
        (people / self.share).max(1)
    }
}

/// Something the player would like done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub tile: u32,
    pub job: Job,
    /// Rounds of work still to go; for a tree, 1 until it is done.
    pub left: u8,
    /// How often it was ready and somebody was in the way. At least 1 once
    /// it had to wait.
    tries: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Planted {
    tile: u32,
    /// The game day it went in.
    day: i64,
    growth: Growth,
}

/// What is marked, and what became of the land (its own block in saves, from
/// v22). Everything is sorted by tile.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Land {
    marks: Vec<Mark>,
    cleared: Vec<u32>,
    planted: Vec<Planted>,
    /// The height each tile marked for leveling is to have. Saved beside the
    /// rest (v24).
    #[serde(skip)]
    pub(crate) heights: BTreeMap<u32, u8>,
}

impl Land {
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    fn slot(&self, tile: u32) -> Result<usize, usize> {
        self.marks.binary_search_by_key(&tile, |m| m.tile)
    }

    /// Every tile kept clear, and every one something is marked on.
    pub(crate) fn touched(&self) -> impl Iterator<Item = u32> + '_ {
        self.cleared
            .iter()
            .copied()
            .chain(self.marks.iter().map(|m| m.tile))
    }

    /// What is to be done on `tile`, if anything.
    pub fn mark_at(&self, tile: u32) -> Option<Job> {
        self.slot(tile).ok().map(|i| self.marks[i].job)
    }

    /// What is marked on `tile` is worked, and only has to happen.
    pub(crate) fn is_worked(&self, tile: u32) -> bool {
        self.slot(tile).is_ok_and(|i| self.marks[i].left == 0)
    }

    /// The height the ground on `tile` is to be brought to, if any.
    pub fn height_at(&self, tile: u32) -> Option<u8> {
        self.heights.get(&tile).copied()
    }

    pub(crate) fn heights(&self) -> &BTreeMap<u32, u8> {
        &self.heights
    }

    /// Mark a tile that has no mark yet.
    pub(crate) fn put(&mut self, tile: u32, job: Job, left: u8) {
        if let Err(i) = self.slot(tile) {
            let tries = 0;
            self.marks.insert(
                i,
                Mark {
                    tile,
                    job,
                    left,
                    tries,
                },
            );
        }
    }

    /// After loading: a mark for leveling has a height, and nothing else has.
    pub(crate) fn match_heights(&mut self) {
        let heights = &mut self.heights;
        self.marks
            .retain(|m| m.job != Job::Level || heights.contains_key(&m.tile));
        let marks = &self.marks;
        heights.retain(|t, _| {
            let mark = marks.binary_search_by_key(t, |m| m.tile);
            mark.is_ok_and(|i| marks[i].job == Job::Level)
        });
    }

    /// The trees that were planted, and how far along each is.
    pub fn planted(&self) -> impl Iterator<Item = (u32, Growth)> + '_ {
        self.planted.iter().map(|p| (p.tile, p.growth))
    }

    /// The ground was cleared on request, and stays so.
    pub fn is_cleared(&self, tile: u32) -> bool {
        self.cleared.binary_search(&tile).is_ok()
    }

    fn unmark(&mut self, tile: u32) -> bool {
        self.heights.remove(&tile);
        self.slot(tile).map(|i| self.marks.remove(i)).is_ok()
    }

    pub(crate) fn keep_clear(&mut self, tile: u32) {
        if let Err(i) = self.cleared.binary_search(&tile) {
            self.cleared.insert(i, tile);
        }
    }

    /// One round of work on `tile` is done. How many are left.
    pub(crate) fn worked(&mut self, tile: u32) -> u8 {
        let Ok(i) = self.slot(tile) else {
            return 0;
        };
        let left = &mut self.marks[i].left;
        *left = left.saturating_sub(1);
        *left
    }

    /// After loading: forget what is not on the land, and tell the world
    /// which trees were planted. Before the world is validated.
    pub(crate) fn settle(&mut self, world: &mut World) {
        let n = world.len();
        self.marks.retain(|m| (m.tile as usize) < n);
        self.marks.sort_by_key(|m| m.tile);
        self.marks.dedup_by_key(|m| m.tile);
        self.cleared.retain(|&t| (t as usize) < n);
        self.cleared.sort_unstable();
        self.cleared.dedup();
        self.planted.retain(|p| (p.tile as usize) < n);
        self.planted.sort_by_key(|p| p.tile);
        self.planted.dedup_by_key(|p| p.tile);
        for p in &self.planted {
            world.restore_planted(p.tile as usize, p.growth);
        }
    }
}

/// Too little is in store to spend time on the land.
pub(crate) fn food_is_short(
    food: u32,
    people: u32,
    buildings: &[Building],
    cfg: &SimConfig,
) -> bool {
    food * 100 < camp::food_target(people, buildings, cfg) * cfg.land.food_pct
}

impl SimState {
    /// Whether anything at all could be marked on `tile` now.
    pub(crate) fn may_mark(&mut self, tile: u32, cfg: &SimConfig) -> Result<(), Refusal> {
        let i = tile as usize;
        if i >= self.world.len() {
            return Err(Refusal::OffTheMap);
        }
        if !self.world.is_known(i) {
            return Err(Refusal::Unseen);
        }
        if self.land.mark_at(tile).is_some() {
            return Err(Refusal::Taken);
        }
        if chebyshev(self.world.width(), tile, self.camp.tile) > cfg.land.farthest {
            return Err(Refusal::TooFar);
        }
        self.sync_structures();
        let rev = self.world.passage_rev();
        if self.rt.lands.as_ref().is_none_or(|l| l.0 != rev) {
            self.rt.lands = Some((rev, self.lands(cfg)));
        }
        if self.rt.lands.as_ref().is_some_and(|l| !l.1[i]) {
            return Err(Refusal::Beyond);
        }
        Ok(())
    }

    /// Per tile: somebody could get there or right beside it, once what grows
    /// and stands in the way is gone. Still water is filled in from its
    /// shore, so all of it is as near as that; so is all of what the player
    /// built up or took down, and, where they build every way, whatever is
    /// joined to it by land that can be marked: up a ledge the rim comes
    /// first, and then what lies behind it. Land that only meets far away
    /// or out of sight does not count.
    pub fn lands(&self, cfg: &SimConfig) -> Vec<bool> {
        let world = &self.world;
        let fire = self.camp.tile as usize;
        let mut on = vec![false; world.len()];
        on[fire] = true;
        let mut next = vec![fire];
        while let Some(i) = next.pop() {
            for n in world.neighbors4(i) {
                if !on[n] && world.step_ok(i, n) {
                    on[n] = true;
                    next.push(n);
                }
            }
        }
        let still = |i: usize| world.terrain_at(i).is_water() && !world.river_at(i);
        let own = |i: usize| still(i) || path::is_shaped(world, i);
        let built = world.ways_are_built();
        let land = |i: usize| {
            let near = chebyshev(world.width(), i as u32, self.camp.tile) <= cfg.land.farthest;
            built && near && world.is_known(i) && !world.terrain_at(i).is_water()
        };
        let mut near = on.clone();
        next.extend((0..on.len()).filter(|&i| on[i]));
        while let Some(i) = next.pop() {
            for n in world.neighbors4(i) {
                // From the water only on to more of it, not ashore.
                if !near[n] && (on[i] || own(n) || land(i) && land(n)) {
                    near[n] = true;
                    if own(n) || land(i) && land(n) {
                        next.push(n);
                    }
                }
            }
        }
        near
    }

    pub(crate) fn has_room_for_marks(&self, cfg: &SimConfig) -> Result<(), Refusal> {
        if self.land.marks.len() >= cfg.land.most as usize {
            return Err(Refusal::TooMany);
        }
        Ok(())
    }

    /// Whether `job` could be marked on `tile` now. Leveling needs a height
    /// as well (`can_level`).
    pub fn can_mark(&mut self, tile: u32, job: Job, cfg: &SimConfig) -> Result<(), Refusal> {
        let heap = if job == Job::Clear {
            self.digs.earth_at(tile)
        } else {
            0
        };
        match self.may_mark(tile, cfg) {
            // Earth can end up a little farther out than one may dig.
            Err(Refusal::TooFar) if heap > 0 => {}
            other => other?,
        }
        if heap > 0 {
            return self.has_room_for_marks(cfg);
        }
        match (job, self.world.object_at(tile as usize)) {
            (Job::Fell, Some(Object::Tree))
            | (Job::Clear, Some(Object::Boulder | Object::Bush)) => {}
            (Job::Fell | Job::Clear, Some(Object::Structure)) => return Err(Refusal::Taken),
            (Job::Fell | Job::Clear, _) => return Err(Refusal::Nothing),
            (Job::Plant, _) => {
                // As if all that is marked already stood there.
                let plants = self.land.marks.iter().filter(|m| m.job == Job::Plant);
                let others: Vec<u32> = plants.map(|m| m.tile).collect();
                self.may_plant(tile, &others, cfg)?;
            }
            (Job::Dig, _) => self.may_dig(tile, cfg)?,
            (Job::Fill, _) => self.may_fill(tile)?,
            (Job::Level, _) => return Err(Refusal::Nothing),
        }
        self.has_room_for_marks(cfg)
    }

    /// Ask for `job` on `tile`. It costs nothing but somebody's time.
    pub fn mark(&mut self, tile: u32, job: Job, cfg: &SimConfig) -> Result<(), Refusal> {
        self.can_mark(tile, job, cfg)?;
        let rounds = match self.digs.earth_at(tile) {
            // A tile's worth of earth each time.
            heap if heap > 0 && job == Job::Clear => heap.try_into().unwrap_or(u8::MAX),
            _ if self.world.object_at(tile as usize) == Some(Object::Bush) => cfg.land.bush_units,
            _ => job.rounds(&cfg.land),
        };
        self.land.put(tile, job, rounds);
        Ok(())
    }

    /// Take a mark away again. False if there was none.
    pub fn unmark(&mut self, tile: u32) -> bool {
        self.land.unmark(tile)
    }

    /// With trees on `others`, one more can go in on `tile` without shutting
    /// anybody in or taking the town's room to grow.
    fn may_plant(&mut self, tile: u32, others: &[u32], cfg: &SimConfig) -> Result<(), Refusal> {
        let i = tile as usize;
        land_allows(&self.world, tile)?;
        if !matches!(self.world.terrain_at(i), Terrain::Grass | Terrain::Forest) {
            return Err(Refusal::Ground);
        }
        if self.trade.takes_up(tile, self.tick) {
            return Err(Refusal::Taken);
        }
        if !self.world.can_wood(i, others) {
            return Err(Refusal::CutsOff);
        }
        let before = self.world.begin_trial();
        // A mark may lie where something was put since.
        let free = |t: &&u32| !self.world.decor_at(**t as usize);
        let mut trees: Vec<u32> = others.iter().filter(free).copied().collect();
        mark(&mut self.world, &trees, Some(false));
        let cuts_off = self.cuts_off(&[tile], cfg);
        mark(&mut self.world, &trees, None);
        trees.push(tile);
        let verdict = if cuts_off {
            Err(Refusal::CutsOff)
        } else if self.chokes_town(&trees, Cover::Stands, cfg) {
            Err(Refusal::TownNeedsIt)
        } else {
            Ok(())
        };
        self.world.end_trial(before);
        verdict
    }

    /// What each of the grown-ups could walk to from where they are, with
    /// `blocked` in the way: those who share their ways share a `Reach`.
    fn ways(&self, blocked: &[u32], cfg: &SimConfig) -> Vec<Reach> {
        let world = &self.world;
        let mut out: Vec<Reach> = Vec::new();
        for v in self
            .villagers
            .iter()
            .filter(|v| !v.is_child(self.tick, cfg))
        {
            let at = v.path_origin();
            // Somebody at home steps out to any side.
            let from = if passable(world, at) {
                vec![at]
            } else {
                camp::neighbors8(world, at)
            };
            for t in from {
                let open = passable(world, t) && !blocked.contains(&t);
                if open && !out.iter().any(|r| r.has(t)) {
                    out.push(Reach::new(world, t, None, blocked));
                }
            }
        }
        out
    }

    /// A tree on `tile` would close somebody's way to something marked that
    /// still needs work. The land it closes off may be too little for
    /// `may_plant` to mind.
    fn shuts_off_work(&self, tile: u32, cfg: &SimConfig) -> bool {
        let world = &self.world;
        let marks = self.land.marks.iter();
        let mut left = marks.filter(|m| m.left > 0 && m.tile != tile).peekable();
        if left.peek().is_none() || path::way_around(world, &[tile]) {
            return false;
        }
        let (before, after) = (self.ways(&[], cfg), self.ways(&[tile], cfg));
        // Ways only ever split up: one that got to a mark and has a part
        // that does not any more leaves somebody outside.
        left.any(|m| {
            let mut sides = camp::neighbors8(world, m.tile);
            sides.retain(|&n| beside(world, n, m.tile));
            let gets_to = |r: &Reach| sides.iter().any(|&n| r.has(n));
            let had = |part: &Reach| {
                let whole = |b: &&Reach| part.tiles().next().is_some_and(|t| b.has(t));
                before.iter().find(whole).is_some_and(gets_to)
            };
            after.iter().any(|part| !gets_to(part) && had(part))
        })
    }

    /// Somebody stands on `tile` or is about to.
    pub(crate) fn is_stood_on(&self, tile: u32) -> bool {
        let on = |v: &crate::villager::Villager| v.tile == tile || v.next == Some(tile);
        self.villagers.iter().any(on) || self.visitors.stands_on(tile)
    }
}

/// Somebody at the fire's doorstep, `from`, could work on `tile`: beside it, or from
/// below or above.
pub(crate) fn can_be_worked(world: &World, pf: &mut Pathfinder, from: u32, tile: u32) -> bool {
    ai::open_side(world, tile) && pf.reaches(world, from, tile)
        || pf.side_of(world, from, tile).is_some()
}

/// `mark` asks for something that is not there any more.
fn is_over(world: &World, land: &Land, digs: &Digs, mark: &Mark) -> bool {
    let i = mark.tile as usize;
    match mark.job {
        Job::Fell => !world.tree_at(i),
        Job::Clear => {
            let there = matches!(world.object_at(i), Some(Object::Boulder | Object::Bush));
            !there && digs.earth_at(mark.tile) == 0
        }
        Job::Plant => land_allows(world, mark.tile).is_err(),
        Job::Dig | Job::Fill => water::is_over(world, mark.tile, mark.job),
        Job::Level => level::is_over(world, mark.tile, land.height_at(mark.tile)),
    }
}

/// A tree or a rock is gone from `tile` on request, or it is dug out: open ground from now on,
/// and so is the forest floor beside it that no tree is left to stand by.
fn open_up(s: &mut SimState, tile: u32) {
    let mut next = vec![tile as usize];
    while let Some(i) = next.pop() {
        if s.world.terrain_at(i) == Terrain::Forest {
            s.world.set_terrain(i, Terrain::Grass);
            // One at a time, so the ways through the woods are only looked
            // at close by.
            s.world.refresh_passage();
        }
        s.land.keep_clear(i as u32);
        let floor = |&n: &usize| {
            let w = &s.world;
            // None that shows: a house may stand where one was.
            let tree = |n: usize| w.object_at(n) == Some(Object::Tree);
            let bare = w.terrain_at(n) == Terrain::Forest && w.object_at(n).is_none();
            bare && !w.neighbors4(n).any(tree)
        };
        let more: Vec<usize> = s.world.neighbors4(i).filter(floor).collect();
        next.extend(more);
    }
}

/// Whoever is in the way of the mark on `tile` moves on, or it cannot be:
/// true once it has waited long enough.
pub(crate) fn gives_up(land: &mut Land, tile: u32) -> bool {
    let Ok(k) = land.slot(tile) else {
        return true;
    };
    let tries = &mut land.marks[k].tries;
    *tries += 1;
    *tries >= TRIES
}

/// Put the saplings in the ground that are ready, dig out and fill in what
/// is, and forget the marks for what is done or can no longer be. `again`
/// for those that had to wait.
fn settle_marks(s: &mut SimState, day: i64, again: bool, cfg: &SimConfig) {
    // The cart will be off again: what lies under it or beside it
    // waits, until the last of it is gone.
    let cart = |t: u32| s.trade.visit().is_some_and(|v| v.covers(t));
    let waits = |t: u32| cart(t) || camp::neighbors8(&s.world, t).into_iter().any(cart);
    let over: Vec<Mark> = {
        let all = s.land.marks.iter().filter(|m| !waits(m.tile));
        all.filter(|m| is_over(&s.world, &s.land, &s.digs, m))
            .copied()
            .collect()
    };
    for m in over {
        s.land.unmark(m.tile);
        let i = m.tile as usize;
        // Something may have been built over it instead.
        let gone = matches!(m.job, Job::Fell | Job::Clear);
        if gone && s.world.object_at(i).is_none() && !s.world.decor_at(i) {
            open_up(s, m.tile);
        }
    }
    let ready = |s: &SimState, job: Job| -> Vec<u32> {
        let all = s.land.marks.iter();
        all.filter(|m| m.job == job && m.left == 0 && (m.tries == 0 || again))
            .map(|m| m.tile)
            .collect()
    };
    for tile in ready(s, Job::Dig) {
        s.land.unmark(tile);
        open_up(s, tile);
        water::dig_out(s, tile);
    }
    let fills = ready(s, Job::Fill);
    if !fills.is_empty() {
        let done = water::fill_in(s, &fills, cfg);
        for tile in fills {
            if done || gives_up(&mut s.land, tile) {
                s.land.unmark(tile);
            }
        }
    }
    let mut bushes = ready(s, Job::Clear);
    bushes.retain(|&t| s.world.object_at(t as usize) == Some(Object::Bush));
    if !bushes.is_empty() {
        let gone = stairs::move_bushes(s, &bushes, cfg);
        for tile in bushes {
            s.land.unmark(tile);
        }
        for tile in gone {
            open_up(s, tile);
        }
    }
    let worked = ready(s, Job::Level);
    level::settle_pieces(s, &worked, cfg);
    for tile in ready(s, Job::Plant) {
        s.world.refresh_passage();
        if s.shuts_off_work(tile, cfg) {
            // Not a try: it goes in once that work is done.
            if let Ok(k) = s.land.slot(tile) {
                let tries = &mut s.land.marks[k].tries;
                *tries = (*tries).max(1);
            }
            continue;
        }
        let fits = !s.is_stood_on(tile) && s.may_plant(tile, &[], cfg).is_ok();
        if !fits && !gives_up(&mut s.land, tile) {
            continue;
        }
        s.land.unmark(tile);
        if !fits {
            continue;
        }
        let growth = Growth::Sapling;
        let wood = growth.wood(cfg.worldgen.forest_wood);
        s.world.plant_tree(tile as usize, growth, wood);
        s.world.refresh_passage();
        if let Ok(k) = s.land.cleared.binary_search(&tile) {
            s.land.cleared.remove(k);
        }
        let planted = Planted { tile, day, growth };
        match s.land.planted.binary_search_by_key(&tile, |p| p.tile) {
            Ok(k) => s.land.planted[k] = planted,
            Err(k) => s.land.planted.insert(k, planted),
        }
        neighbors::on_trees(s, tile, cfg);
    }
}

/// See to what became of the marks. On slow ticks only.
pub(crate) fn step(s: &mut SimState, day: i64, cfg: &SimConfig) {
    let pace = u64::from(cfg.time.pace.max(1));
    if s.tick.is_multiple_of(pace) {
        let again = s.tick.is_multiple_of(pace * AGAIN);
        if !s.land.marks.is_empty() {
            settle_marks(s, day, again, cfg);
        }
        water::step(s, again, cfg);
    }
}

/// Planted trees grow, and those that are gone are forgotten.
pub(crate) fn new_day(s: &mut SimState, day: i64, cfg: &SimConfig) {
    let c = &cfg.land;
    let world = &mut s.world;
    s.land.planted.retain_mut(|p| {
        let i = p.tile as usize;
        if !world.tree_at(i) || world.growth_at(i).is_none() {
            return false;
        }
        let age = day - p.day;
        let growth = if age >= i64::from(c.grown_days) {
            Growth::Grown
        } else if age >= i64::from(c.young_days) {
            Growth::Young
        } else {
            Growth::Sapling
        };
        // The clock may be set back; a tree does not shrink for it.
        if growth > p.growth {
            p.growth = growth;
            world.grow_tree(i, growth, growth.wood(cfg.worldgen.forest_wood));
        }
        true
    });
}

/// A quiet day: those with time to spare get done what a day has room for,
/// nearest to the fire first.
pub(crate) fn quiet_day(s: &mut SimState, cfg: &SimConfig) {
    let people = s.villagers.len() as u32;
    if s.land.marks.is_empty() || food_is_short(s.camp.food, people, &s.buildings, cfg) {
        return;
    }
    s.sync_structures();
    let grown = s.villagers.iter().filter(|v| !v.is_child(s.tick, cfg));
    let hands = cfg.land.hands(people).min(grown.count() as u32);
    let mut time = hands * cfg.land.quiet_ticks;
    let day = s.calendar(cfg).day;
    let (w, fire) = (s.world.width(), s.camp.tile);
    // Trees at the edge first, then those behind them.
    loop {
        let from = camp::doorstep(&s.world, &s.camp);
        let mut open: Vec<Mark> = {
            let (world, pf) = (&s.world, s.rt.pf.as_mut().expect("runtime initialized"));
            let left = s.land.marks.iter().filter(|m| m.left > 0);
            left.filter(|m| can_be_worked(world, pf, from, m.tile))
                .copied()
                .collect()
        };
        open.sort_by_key(|m| (chebyshev(w, m.tile, fire), m.tile));
        let any = !open.is_empty();
        for m in open {
            let i = m.tile as usize;
            let rounds = match m.job {
                Job::Fell => s.world.wood_at(i),
                _ => m.left,
            };
            let takes = u32::from(rounds) * m.job.round_ticks(cfg) + cfg.land.quiet_walk;
            let Some(rest) = time.checked_sub(takes) else {
                settle_marks(s, day, true, cfg);
                return;
            };
            time = rest;
            let mut got = 0;
            match m.job {
                Job::Fell => {
                    while s.world.tree_at(i) && s.world.chop(i) {
                        got += 1;
                    }
                    s.camp.add(Good::Wood, got);
                }
                Job::Clear if s.digs.earth_at(m.tile) > 0 => {
                    while s.land.worked(m.tile) > 0 {}
                    s.digs.cart_off(m.tile, u32::MAX);
                }
                Job::Clear if s.world.object_at(i) == Some(Object::Bush) => {
                    while s.land.worked(m.tile) > 0 {}
                }
                Job::Clear => {
                    got = u32::from(m.left.min(s.world.amount_at(i)));
                    s.world.clear_resource(i);
                    s.camp.add(Good::Stone, got);
                }
                Job::Plant | Job::Dig | Job::Fill | Job::Level => {
                    while s.land.worked(m.tile) > 0 {}
                }
            }
            s.overseer.tally.goods += got;
            s.world.refresh_passage();
        }
        settle_marks(s, day, true, cfg);
        if !any {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::SplitMix64;

    /// A town on open grass, and far from it a corner walled in on all sides
    /// but one: the way in, and a place at the far end of it.
    fn walled_corner() -> (SimConfig, SimState, u32, u32) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let world = crate::world::tests::flat(128, 128);
        let mut s = SimState::with_band(1, 0, world, SplitMix64::new(1), &cfg);
        s.ensure_runtime(&cfg);
        let (x, y) = s.world.xy(s.camp.tile as usize);
        let x = if x < 64 { x + 36 } else { x - 36 };
        let at = |dx: u32, dy: u32| (y + dy) * 128 + x + dx;
        let walls: Vec<u32> = (0..5)
            .flat_map(|dx| [at(dx, 0), at(dx, 2)])
            .chain([at(4, 1)])
            .collect();
        crate::place::settle(&mut s.world, &walls, Some(false));
        s.world.refresh_passage();
        (cfg, s, at(0, 1), at(3, 1))
    }

    fn worked_and_settled(s: &mut SimState, tile: u32, cfg: &SimConfig) {
        while s.land.worked(tile) > 0 {}
        settle_marks(s, 0, true, cfg);
    }

    #[test]
    fn a_sapling_waits_while_it_would_shut_off_what_is_still_to_be_done() {
        let (cfg, mut s, way_in, end) = walled_corner();
        s.mark(way_in, Job::Plant, &cfg).unwrap();
        s.mark(end, Job::Plant, &cfg).unwrap();
        // Longer than a sapling waits for somebody in the way.
        for _ in 0..2 * TRIES {
            worked_and_settled(&mut s, way_in, &cfg);
        }
        assert_eq!(s.land.mark_at(way_in), Some(Job::Plant), "it waits");
        assert!(!s.world.tree_at(way_in as usize));
        worked_and_settled(&mut s, end, &cfg);
        settle_marks(&mut s, 0, true, &cfg);
        assert!(s.world.tree_at(end as usize) && s.world.tree_at(way_in as usize));
        assert!(s.land.marks().is_empty());
    }

    #[test]
    fn a_sapling_waits_for_nothing_nobody_could_get_to_anyway() {
        let (cfg, mut s, way_in, end) = walled_corner();
        crate::place::settle(&mut s.world, &[way_in + 1], Some(false));
        s.world.refresh_passage();
        s.mark(end, Job::Plant, &cfg).unwrap();
        s.mark(way_in, Job::Plant, &cfg).unwrap();
        worked_and_settled(&mut s, way_in, &cfg);
        assert!(s.world.tree_at(way_in as usize));
        assert_eq!(s.land.mark_at(end), Some(Job::Plant));
    }

    #[test]
    fn a_sapling_stops_waiting_when_the_other_mark_is_taken_away() {
        let (cfg, mut s, way_in, end) = walled_corner();
        s.mark(way_in, Job::Plant, &cfg).unwrap();
        s.mark(end, Job::Plant, &cfg).unwrap();
        worked_and_settled(&mut s, way_in, &cfg);
        assert!(!s.world.tree_at(way_in as usize));
        assert!(s.unmark(end));
        settle_marks(&mut s, 0, true, &cfg);
        assert!(s.world.tree_at(way_in as usize));
    }
}
