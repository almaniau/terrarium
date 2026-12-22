//! The player's powers (Section 5.5), paid in Sprigs (see `overseer`). The
//! player never controls villagers directly; powers reshape the world or nudge
//! the settlement.
//!
//! Powers arrive as `Command`s, are queued in saved state, and are applied at
//! the start of the next tick in queue order, so a game is fully determined by
//! its seed plus the commands issued at each tick.

use serde::{Deserialize, Serialize};

use crate::config::{PowersConfig, SimConfig};
use crate::overseer::LandBefore;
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

/// The powers still in use.
pub const TOOLS: [PowerKind; 3] = [PowerKind::Terraform, PowerKind::Forest, PowerKind::Traveler];

/// Every power there ever was, in the order saves count them.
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
    /// Retired: only old saves may still hold one.
    DropCache,
    /// A new villager arrives on the coast.
    SendTraveler,
    /// Retired: only old saves may still hold one.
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
    NotEnoughSprigs,
    OnCooldown,
    OutOfBounds,
    NothingToChange,
    NoReachableCoast,
    /// The town already holds `town_cap` villagers.
    TownFull,
    /// Nobody has seen that land yet.
    Unseen,
    /// The power is gone; an old save still asked for it.
    Retired,
}

impl Rejection {
    pub fn message(self) -> &'static str {
        match self {
            Rejection::NotEnoughSprigs => "You have not saved up enough for that",
            Rejection::OnCooldown => "That power is still recovering",
            Rejection::OutOfBounds => "That is beyond the edge of the world",
            Rejection::NothingToChange => "Nothing there would change",
            Rejection::NoReachableCoast => "No shore the camp can reach",
            Rejection::Retired => "Nobody does that any more",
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

/// A lasting power: a blessing on the harvest, in an old save. It runs out.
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

/// `Default` is only the placeholder serde puts in
/// `SimState` while decoding; the save loader always replaces it. Use
/// `PlayerState::new`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerState {
    pending: Vec<(u32, Command)>,
    next_serial: u32,
    /// First tick each power (by `PowerKind` index) may be used again.
    ready_at: [u64; POWERS.len()],
    effects: Vec<Effect>,
}

impl PlayerState {
    pub fn new() -> Self {
        Self {
            pending: Vec::new(),
            next_serial: 1,
            ready_at: [0; POWERS.len()],
            effects: Vec::new(),
        }
    }

    /// Rebuild from a save's parts.
    pub(crate) fn from_parts(
        pending: Vec<(u32, Command)>,
        next_serial: u32,
        ready_at: [u64; POWERS.len()],
        effects: Vec<Effect>,
    ) -> Self {
        Self {
            pending,
            next_serial,
            ready_at,
            effects,
        }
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

    /// Start the cooldown of a power that took effect. `pace` converts the
    /// configured slow ticks into ticks.
    pub(crate) fn start_cooldown(
        &mut self,
        kind: PowerKind,
        tick: u64,
        cfg: &PowersConfig,
        pace: u32,
    ) {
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
/// height. Returns what the changed tiles were like before.
pub(crate) fn terraform(
    world: &mut World,
    center: u32,
    raise: bool,
    protected: &[u32],
    cfg: &SimConfig,
) -> Vec<LandBefore> {
    let tc = &cfg.powers.terraform;
    let r2 = tc.radius * tc.radius;
    let mut changed = Vec::new();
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
            changed.push(world.land_at(i));
            world.set_elevation(i, ne);
            reclassify(world, i, cfg);
        }
    }
    changed
}

/// Plant forest on bare grass around `center`. Returns what the planted tiles
/// were like before.
pub(crate) fn plant_forest(
    world: &mut World,
    center: u32,
    protected: &[u32],
    cfg: &SimConfig,
) -> Vec<LandBefore> {
    let mut planted = Vec::new();
    for (t, _) in brush(world, center, cfg.powers.forest.radius) {
        let i = t as usize;
        if world.terrain_at(i) == Terrain::Grass
            && world.resource_at(i) == Resource::None
            && protected.binary_search(&t).is_err()
            && world.is_known(i)
        {
            planted.push(world.land_at(i));
            world.plant_forest(i, cfg.worldgen.forest_wood);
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
    fn a_used_power_has_to_recover() {
        let c = cfg();
        let mut p = PlayerState::new();
        assert_eq!(p.cooldown_left(PowerKind::Traveler, 10), 0);
        p.start_cooldown(PowerKind::Traveler, 10, &c.powers, 1);
        let cd = u64::from(c.powers.cooldown_ticks(PowerKind::Traveler));
        assert!(cd > 0);
        assert_eq!(p.cooldown_left(PowerKind::Traveler, 10), cd);
        assert_eq!(p.cooldown_left(PowerKind::Traveler, 10 + cd), 0);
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

        assert!(!terraform(&mut w, center, false, &[], &c).is_empty());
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
