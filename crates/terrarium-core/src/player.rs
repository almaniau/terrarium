//! What was once the player's powers, and where newcomers land.
//!
//! The player asks and the villagers do (`land`, `place`, `build`): nothing
//! is changed at a click any more. Powers arrived as `Command`s, queued in
//! saved state; an old save may still hold one, which is refused, and a
//! blessing on the harvest, which runs out.

use serde::{Deserialize, Serialize};

use crate::config::SimConfig;
use crate::path::{Pathfinder, passable};
use crate::rng::SplitMix64;
use crate::terrain::Terrain;
use crate::world::World;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PowerKind {
    Terraform,
    Forest,
    Cache,
    Bless,
    Traveler,
}

/// Every power there ever was, in the order saves count them.
pub const POWERS: [PowerKind; 5] = [
    PowerKind::Terraform,
    PowerKind::Forest,
    PowerKind::Cache,
    PowerKind::Bless,
    PowerKind::Traveler,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// Retired: only old saves may still hold one. Ground is dug out by the
    /// villagers (`land`, `water`), not at a click.
    Terraform { tile: u32, raise: bool },
    /// Retired: only old saves may still hold one. Trees are asked for
    /// (`land`), not conjured up.
    PlantForest { tile: u32 },
    /// Retired: only old saves may still hold one.
    DropCache,
    /// Retired: only old saves may still hold one.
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
}

/// Why a command did nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    /// The power is gone; an old save still asked for it.
    Retired,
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

    /// Ticks an old save still counts down for `kind` (0 = none).
    pub fn cooldown_left(&self, kind: PowerKind, tick: u64) -> u64 {
        self.ready_at[kind as usize].saturating_sub(tick)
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

/// Candidate landing tiles to collect before choosing one.
const LANDINGS: usize = 32;

fn coastal(world: &World, t: u32) -> bool {
    let i = t as usize;
    passable(world, t)
        && world.terrain_at(i) != Terrain::River
        // Nobody comes over the sea into a pond somebody dug.
        && world.neighbors4(i).any(|n| {
            !world.dug_at(n)
                && matches!(
                    world.terrain_at(n),
                    Terrain::ShallowWater | Terrain::DeepWater
                )
        })
}

/// A coastal tile between `near` and `far` (Chebyshev) from `camp` from which
/// a villager could walk to the camp.
pub(crate) fn landing_site(
    world: &World,
    camp: u32,
    (near, far): (u32, u32),
    rng: &mut SplitMix64,
    pf: &mut Pathfinder,
    cfg: &SimConfig,
) -> Option<u32> {
    let (w, h) = (world.width() as i64, world.height() as i64);
    let (cx, cy) = (i64::from(camp) % w, i64::from(camp) / w);
    let mut found = Vec::new();
    'rings: for r in near..=far {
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
                if found.len() >= LANDINGS {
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
    fn landlocked_world_has_no_traveler_site() {
        let c = cfg();
        let w = flat(64, 64);
        let mut pf = Pathfinder::new(w.len(), 0);
        let mut rng = SplitMix64::new(1);
        let camp = w.idx(32, 32) as u32;
        assert_eq!(
            landing_site(&w, camp, (12, 60), &mut rng, &mut pf, &c),
            None
        );
    }
}
