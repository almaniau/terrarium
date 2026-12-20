//! The player: influence and powers (Section 5.5). The player never controls
//! villagers directly; powers reshape the world or nudge the settlement.
//!
//! Powers arrive as `Command`s, are queued in saved state, and are applied at
//! the start of the next tick in queue order, so a game is fully determined by
//! its seed plus the commands issued at each tick.

use serde::{Deserialize, Serialize};

use crate::config::{PowersConfig, SimConfig};
use crate::path::{Pathfinder, passable};
use crate::rng::SplitMix64;
use crate::terrain::{Resource, Terrain};
use crate::world::World;
use crate::worldgen::classify;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PowerKind {
    Terraform,
    Forest,
    Cache,
    Bless,
    Traveler,
}

/// Every power, in toolbar order.
pub const POWERS: [PowerKind; 5] = [
    PowerKind::Terraform,
    PowerKind::Forest,
    PowerKind::Cache,
    PowerKind::Bless,
    PowerKind::Traveler,
];

impl PowerKind {
    pub fn name(self) -> &'static str {
        match self {
            PowerKind::Terraform => "Shape land",
            PowerKind::Forest => "Plant forest",
            PowerKind::Cache => "Gift supplies",
            PowerKind::Bless => "Bless harvest",
            PowerKind::Traveler => "Send traveler",
        }
    }

    /// True if the power is aimed at a tile on the map.
    pub fn targeted(self) -> bool {
        matches!(self, PowerKind::Terraform | PowerKind::Forest)
    }

    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// Raise or lower land in a brush around `tile`.
    Terraform { tile: u32, raise: bool },
    /// Turn bare grass around `tile` into forest.
    PlantForest { tile: u32 },
    /// Food, wood, and stone appear at the camp.
    DropCache,
    /// A new villager arrives on the coast.
    SendTraveler,
    /// Berries near the camp regrow faster for a while.
    BlessHarvest,
}

impl Command {
    pub fn power(self) -> PowerKind {
        match self {
            Command::Terraform { .. } => PowerKind::Terraform,
            Command::PlantForest { .. } => PowerKind::Forest,
            Command::DropCache => PowerKind::Cache,
            Command::SendTraveler => PowerKind::Traveler,
            Command::BlessHarvest => PowerKind::Bless,
        }
    }

    pub fn tile(self) -> Option<u32> {
        match self {
            Command::Terraform { tile, .. } | Command::PlantForest { tile } => Some(tile),
            _ => None,
        }
    }
}

/// Why a command did nothing. Rejected commands cost nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    NotEnoughInfluence,
    /// STUB: replaces the one above.
    NotEnoughSprigs,
    OnCooldown,
    OutOfBounds,
    NothingToChange,
    NoReachableCoast,
    /// The town already holds `town_cap` villagers.
    TownFull,
    /// Nobody has seen that land yet.
    Unseen,
}

impl Rejection {
    pub fn message(self) -> &'static str {
        match self {
            Rejection::NotEnoughInfluence => "Not enough influence",
            Rejection::NotEnoughSprigs => "You have not saved up enough for that",
            Rejection::OnCooldown => "That power is still recovering",
            Rejection::OutOfBounds => "That is beyond the edge of the world",
            Rejection::NothingToChange => "Nothing there would change",
            Rejection::NoReachableCoast => "No shore the camp can reach",
            Rejection::Unseen => "Nobody has seen that land yet",
            Rejection::TownFull => "The town is full: every home has its neighbor",
        }
    }
}

/// Result of one applied command. Runtime only: not saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub serial: u32,
    pub power: PowerKind,
    pub result: Result<(), Rejection>,
}

/// A lasting power, e.g. a blessing on the harvest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Effect {
    pub kind: PowerKind,
    pub center: u32,
    pub radius: u32,
    /// Berry regrowth inside the radius, percent of normal.
    pub regrow_pct: u32,
    /// Last tick the effect is active.
    pub until_tick: u64,
}

impl Effect {
    fn covers(&self, world_w: u32, tile: u32) -> bool {
        chebyshev(world_w, self.center, tile) <= self.radius
    }
}

/// `Default` (zero influence) is only the placeholder serde puts in
/// `SimState` while decoding; the save loader always replaces it. Use
/// `PlayerState::new`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerState {
    /// Influence in thousandths of a point.
    influence_milli: u32,
    /// Regeneration carried below one tick's worth, so a day's regeneration
    /// is exact.
    regen_acc: u32,
    pending: Vec<(u32, Command)>,
    next_serial: u32,
    /// First tick each power (by `PowerKind` index) may be used again.
    ready_at: [u64; POWERS.len()],
    effects: Vec<Effect>,
}

impl PlayerState {
    pub fn new(cfg: &PowersConfig) -> Self {
        Self {
            influence_milli: cfg.influence.start * 1000,
            regen_acc: 0,
            pending: Vec::new(),
            next_serial: 1,
            ready_at: [0; POWERS.len()],
            effects: Vec::new(),
        }
    }

    /// Whole influence points available.
    pub fn influence(&self) -> u32 {
        self.influence_milli / 1000
    }

    /// Add points (capped). For tests, tools, and future events.
    pub fn add_influence(&mut self, points: u32, cfg: &SimConfig) {
        let cap = cfg.powers.influence.cap * 1000;
        self.influence_milli = self
            .influence_milli
            .saturating_add(points.saturating_mul(1000))
            .min(cap);
    }

    /// Move every tile a queued command or an effect names (the world grew
    /// around its land).
    pub(crate) fn move_tiles(&mut self, f: impl Fn(u32) -> u32) {
        for (_, c) in &mut self.pending {
            match c {
                Command::Terraform { tile, .. } | Command::PlantForest { tile } => *tile = f(*tile),
                _ => {}
            }
        }
        for e in &mut self.effects {
            e.center = f(e.center);
        }
    }

    pub fn effects(&self) -> &[Effect] {
        &self.effects
    }

    pub fn pending(&self) -> impl Iterator<Item = Command> + '_ {
        self.pending.iter().map(|&(_, c)| c)
    }

    /// Ticks until `kind` can be used again (0 = ready).
    pub fn cooldown_left(&self, kind: PowerKind, tick: u64) -> u64 {
        self.ready_at[kind.index()].saturating_sub(tick)
    }

    /// Queue a command for the next tick; returns its serial.
    pub fn queue(&mut self, cmd: Command) -> u32 {
        let serial = self.next_serial;
        self.next_serial = self.next_serial.wrapping_add(1);
        self.pending.push((serial, cmd));
        serial
    }

    pub(crate) fn take_pending(&mut self) -> Vec<(u32, Command)> {
        std::mem::take(&mut self.pending)
    }

    /// Check cooldown and affordability, without charging.
    pub(crate) fn check(
        &self,
        kind: PowerKind,
        tick: u64,
        cfg: &PowersConfig,
    ) -> Result<(), Rejection> {
        if tick < self.ready_at[kind.index()] {
            return Err(Rejection::OnCooldown);
        }
        if self.influence() < cfg.cost(kind) {
            return Err(Rejection::NotEnoughInfluence);
        }
        Ok(())
    }

    /// Charge for a power that took effect and start its cooldown.
    /// `pace` converts the configured slow ticks into ticks.
    pub(crate) fn charge(&mut self, kind: PowerKind, tick: u64, cfg: &PowersConfig, pace: u32) {
        self.influence_milli -= cfg.cost(kind) * 1000;
        self.ready_at[kind.index()] = tick + u64::from(cfg.cooldown_ticks(kind)) * u64::from(pace);
    }

    /// Stretch every stored tick by `factor` (moving an old save onto a
    /// faster tick rate): ticks before `now` keep their distance in days.
    pub(crate) fn rescale_ticks(&mut self, factor: u64) {
        for r in &mut self.ready_at {
            *r *= factor;
        }
        for e in &mut self.effects {
            e.until_tick *= factor;
        }
        self.regen_acc = (u64::from(self.regen_acc) * factor).min(u64::from(u32::MAX)) as u32;
    }

    pub(crate) fn add_effect(&mut self, e: Effect) {
        self.effects.push(e);
    }

    /// One tick of regeneration for a population of `villagers`.
    pub(crate) fn regen(&mut self, villagers: u32, cfg: &PowersConfig, ticks_per_day: u32) {
        self.regen_ticks(villagers, cfg, ticks_per_day, 1);
    }

    /// `regen` for `ticks` ticks at once (quiet days), exactly as if called
    /// once per tick while the cap is not reached.
    pub(crate) fn regen_ticks(
        &mut self,
        villagers: u32,
        cfg: &PowersConfig,
        ticks_per_day: u32,
        ticks: u64,
    ) {
        let ic = &cfg.influence;
        let per_day_milli = (u64::from(ic.base_per_day)
            + u64::from(ic.per_villager_per_day) * u64::from(villagers))
            * 1000;
        let tpd = u64::from(ticks_per_day);
        let acc = u64::from(self.regen_acc) + per_day_milli * ticks;
        self.regen_acc = (acc % tpd) as u32;
        let cap = u64::from(ic.cap) * 1000;
        self.influence_milli = (u64::from(self.influence_milli) + acc / tpd).min(cap) as u32;
    }

    /// Drop effects that ended before `tick`.
    pub(crate) fn expire(&mut self, tick: u64) {
        self.effects.retain(|e| e.until_tick >= tick);
    }

    /// Berry regrowth percent at `tile` (100 = normal).
    pub(crate) fn berry_regrow_pct(&self, world_w: u32, tile: u32) -> u32 {
        self.effects
            .iter()
            .filter(|e| e.kind == PowerKind::Bless && e.covers(world_w, tile))
            .map(|e| e.regrow_pct)
            .max()
            .unwrap_or(100)
    }
}

fn chebyshev(w: u32, a: u32, b: u32) -> u32 {
    (a % w).abs_diff(b % w).max((a / w).abs_diff(b / w))
}

/// Tiles within Euclidean `radius` of `center`, in row-major order, with the
/// squared distance of each.
fn brush(world: &World, center: u32, radius: u32) -> impl Iterator<Item = (u32, u32)> + use<> {
    let (w, h) = (world.width() as i64, world.height() as i64);
    let (cx, cy) = (i64::from(center) % w, i64::from(center) / w);
    let r = i64::from(radius);
    (-r..=r).flat_map(move |dy| {
        (-r..=r).filter_map(move |dx| {
            let (x, y) = (cx + dx, cy + dy);
            let d2 = dx * dx + dy * dy;
            (x >= 0 && y >= 0 && x < w && y < h && d2 <= r * r)
                .then(|| ((y * w + x) as u32, d2 as u32))
        })
    })
}

/// Elevation bands that decide when terrain is re-derived: moving within a
/// band keeps the tile's current terrain (a forest stays a forest, a river
/// stays a river) instead of resetting it to what worldgen would pick.
fn band(t: Terrain) -> u8 {
    match t {
        Terrain::DeepWater => 0,
        Terrain::ShallowWater => 1,
        Terrain::Sand => 2,
        Terrain::Grass | Terrain::Forest | Terrain::River | Terrain::Farmland => 3,
        Terrain::Hills => 4,
        Terrain::Mountain => 5,
    }
}

fn reclassify(world: &mut World, idx: usize, cfg: &SimConfig) {
    let old = world.terrain_at(idx);
    let new = classify(
        world.elevation_at(idx),
        world.moisture_at(idx),
        &cfg.worldgen,
    );
    if band(new) == band(old) {
        return;
    }
    // A deposit stays only where worldgen could have placed it (water
    // allows none), so stone survives hills becoming mountain but berries
    // do not survive grass becoming hills.
    let r = world.resource_at(idx);
    let allowed = !new.is_water()
        && cfg
            .worldgen
            .resources
            .iter()
            .any(|d| d.kind == r && d.terrains.contains(&new));
    if r != Resource::None && !allowed {
        world.clear_resource(idx);
    }
    if new == Terrain::Forest {
        world.plant_forest(idx, cfg.worldgen.forest_wood);
    } else {
        world.set_terrain(idx, new);
    }
}

/// Raise or lower land around `center`. `protected` (sorted) tiles keep their
/// height. Returns how many tiles changed height.
pub(crate) fn terraform(
    world: &mut World,
    center: u32,
    raise: bool,
    protected: &[u32],
    cfg: &SimConfig,
) -> u32 {
    let tc = &cfg.powers.terraform;
    let r2 = tc.radius * tc.radius;
    let mut changed = 0;
    for (t, d2) in brush(world, center, tc.radius) {
        if protected.binary_search(&t).is_ok() || !world.is_known(t as usize) {
            continue;
        }
        let delta = (u32::from(tc.step) * (r2 + 1 - d2) / (r2 + 1)).max(1) as u8;
        let i = t as usize;
        let e = world.elevation_at(i);
        let ne = if raise {
            e.saturating_add(delta)
        } else {
            e.saturating_sub(delta)
        };
        if ne != e {
            world.set_elevation(i, ne);
            reclassify(world, i, cfg);
            changed += 1;
        }
    }
    changed
}

/// Plant forest on bare grass around `center`. Returns tiles planted.
pub(crate) fn plant_forest(
    world: &mut World,
    center: u32,
    protected: &[u32],
    cfg: &SimConfig,
) -> u32 {
    let mut planted = 0;
    for (t, _) in brush(world, center, cfg.powers.forest.radius) {
        let i = t as usize;
        if world.terrain_at(i) == Terrain::Grass
            && world.resource_at(i) == Resource::None
            && protected.binary_search(&t).is_err()
            && world.is_known(i)
        {
            world.plant_forest(i, cfg.worldgen.forest_wood);
            planted += 1;
        }
    }
    planted
}

/// Candidate landing tiles to collect before choosing one.
const TRAVELER_CANDIDATES: usize = 32;

fn coastal(world: &World, t: u32) -> bool {
    let i = t as usize;
    passable(world, t)
        && world.terrain_at(i) != Terrain::River
        && world.neighbors4(i).any(|n| {
            matches!(
                world.terrain_at(n),
                Terrain::ShallowWater | Terrain::DeepWater
            )
        })
}

/// A coastal tile between `min_dist` and `max_dist` (Chebyshev) from `camp`
/// from which a villager could walk to the camp.
pub(crate) fn traveler_site(
    world: &World,
    camp: u32,
    rng: &mut SplitMix64,
    pf: &mut Pathfinder,
    cfg: &SimConfig,
) -> Option<u32> {
    let tc = &cfg.powers.traveler;
    let (w, h) = (world.width() as i64, world.height() as i64);
    let (cx, cy) = (i64::from(camp) % w, i64::from(camp) / w);
    let mut found = Vec::new();
    'rings: for r in tc.min_dist..=tc.max_dist {
        let r = i64::from(r);
        // Ring perimeter in a fixed order: top and bottom rows, then sides.
        let top_bottom = (-r..=r).flat_map(|dx| [(dx, -r), (dx, r)]);
        let sides = (-r + 1..r).flat_map(|dy| [(-r, dy), (r, dy)]);
        for (dx, dy) in top_bottom.chain(sides) {
            let (x, y) = (cx + dx, cy + dy);
            if x < 0 || y < 0 || x >= w || y >= h {
                continue;
            }
            let t = (y * w + x) as u32;
            if coastal(world, t) {
                found.push(t);
                if found.len() >= TRAVELER_CANDIDATES {
                    break 'rings;
                }
            }
        }
    }
    if found.is_empty() {
        return None;
    }
    let start = rng.below(found.len() as u32) as usize;
    (0..found.len())
        .map(|k| found[(start + k) % found.len()])
        .find(|&t| {
            pf.find(world, camp, t, cfg.villagers.path_max_nodes)
                .is_some()
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::tests::flat;

    fn cfg() -> SimConfig {
        SimConfig::embedded().unwrap()
    }

    #[test]
    fn regeneration_is_exact_over_a_day() {
        let c = cfg();
        let mut p = PlayerState::new(&c.powers);
        p.influence_milli = 0;
        let tpd = 7_919; // prime: almost every tick leaves a remainder
        for _ in 0..tpd {
            p.regen(3, &c.powers, tpd);
        }
        let ic = &c.powers.influence;
        let want = (ic.base_per_day + 3 * ic.per_villager_per_day).min(ic.cap);
        assert_eq!(p.influence(), want);
        assert_eq!(p.influence_milli % 1000, 0);
    }

    #[test]
    fn add_influence_caps_and_charge_starts_cooldown() {
        let c = cfg();
        let mut p = PlayerState::new(&c.powers);
        p.add_influence(u32::MAX, &c);
        assert_eq!(p.influence(), c.powers.influence.cap);
        assert_eq!(p.check(PowerKind::Traveler, 10, &c.powers), Ok(()));
        p.charge(PowerKind::Traveler, 10, &c.powers, 1);
        assert_eq!(
            p.check(PowerKind::Traveler, 10, &c.powers),
            Err(Rejection::OnCooldown)
        );
        let cd = u64::from(c.powers.cooldown_ticks(PowerKind::Traveler));
        assert_eq!(p.cooldown_left(PowerKind::Traveler, 10), cd);
    }

    #[test]
    fn crossing_sea_level_floods_and_drains() {
        let c = cfg();
        let mut w = flat(32, 32);
        let center = w.idx(16, 16) as u32;
        let sea = c.worldgen.sea_level;
        w.set_elevation(center as usize, sea);
        w.set_terrain(center as usize, classify(sea, 128, &c.worldgen));
        assert!(!w.terrain_at(center as usize).is_water());

        assert!(terraform(&mut w, center, false, &[], &c) > 0);
        assert!(w.terrain_at(center as usize).is_water());
        terraform(&mut w, center, true, &[], &c);
        assert!(!w.terrain_at(center as usize).is_water());
    }

    #[test]
    fn protected_tiles_keep_their_height() {
        let c = cfg();
        let mut w = flat(32, 32);
        let center = w.idx(10, 10) as u32;
        let before = w.elevation_at(center as usize);
        terraform(&mut w, center, true, &[center], &c);
        assert_eq!(w.elevation_at(center as usize), before);
        assert!(w.elevation_at(center as usize + 1) > before);
    }

    /// A 32x32 world at elevation `e` (dry), with `r` at the center.
    fn one_deposit(e: u8, r: Resource, c: &SimConfig) -> (World, usize) {
        let n = 32 * 32;
        let mut resource = vec![Resource::None; n];
        let mut amount = vec![0; n];
        let center = 16 * 32 + 16;
        resource[center] = r;
        amount[center] = 5;
        let t = classify(e, 0, &c.worldgen);
        let layers = crate::world::Layers {
            elevation: vec![e; n],
            moisture: vec![0; n],
            terrain: vec![t; n],
            resource,
            amount,
            wood: vec![0; n],
        };
        (World::new(32, 32, layers).unwrap(), center)
    }

    #[test]
    fn resources_follow_worldgen_terrain_rules_when_land_moves() {
        let c = cfg();
        // Berries on grass just below the hills: raising makes hills, where
        // berries never grow, so the bush goes.
        let (mut w, i) = one_deposit(c.worldgen.hill_level - 1, Resource::Berries, &c);
        assert_eq!(w.terrain_at(i), Terrain::Grass);
        terraform(&mut w, i as u32, true, &[], &c);
        assert_eq!(w.terrain_at(i), Terrain::Hills);
        assert_eq!(w.resource_at(i), Resource::None);
        assert!(w.availability_consistent());

        // Stone on hills just below the mountains stays: it belongs there.
        let (mut w, i) = one_deposit(c.worldgen.mountain_level - 1, Resource::Stone, &c);
        assert_eq!(w.terrain_at(i), Terrain::Hills);
        terraform(&mut w, i as u32, true, &[], &c);
        assert_eq!(w.terrain_at(i), Terrain::Mountain);
        assert_eq!(w.resource_at(i), Resource::Stone);
    }

    #[test]
    fn landlocked_world_has_no_traveler_site() {
        let c = cfg();
        let w = flat(64, 64);
        let mut pf = Pathfinder::new(w.len(), 0);
        let mut rng = SplitMix64::new(1);
        let camp = w.idx(32, 32) as u32;
        assert_eq!(traveler_site(&w, camp, &mut rng, &mut pf, &c), None);
    }
}
