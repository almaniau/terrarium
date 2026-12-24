//! Villager data: identity, needs, movement state, and what they carry.

use serde::{Deserialize, Serialize};

use crate::ai::Task;
use crate::config::{NameParts, SimConfig, VillagerConfig};
use crate::rng::SplitMix64;
use crate::time::TimeConfig;

/// Needs run 0..=NEED_MAX, where NEED_MAX is fully satisfied.
pub const NEED_MAX: u32 = 1_000_000;
/// Movement progress units per tile step.
pub const STEP: u32 = 1000;
/// In-game days per year (4 seasons; used for ages).
pub const DAYS_PER_YEAR_DEFAULT: u32 = 28;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum NeedKind {
    Food,
    Rest,
    Shelter,
    Social,
}

pub const NEEDS: [NeedKind; 4] = [
    NeedKind::Food,
    NeedKind::Rest,
    NeedKind::Shelter,
    NeedKind::Social,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Trait {
    Industrious,
    Lazy,
    Sociable,
    Loner,
    Hardy,
    Glutton,
    Curious,
    Homebody,
}

impl Trait {
    pub fn name(self) -> &'static str {
        match self {
            Trait::Industrious => "Industrious",
            Trait::Lazy => "Lazy",
            Trait::Sociable => "Sociable",
            Trait::Loner => "Loner",
            Trait::Hardy => "Hardy",
            Trait::Glutton => "Glutton",
            Trait::Curious => "Curious",
            Trait::Homebody => "Homebody",
        }
    }

    /// Pairs that never appear on the same villager.
    fn conflicts(self, other: Trait) -> bool {
        use Trait::*;
        matches!(
            (self, other),
            (Industrious, Lazy) | (Lazy, Industrious) | (Sociable, Loner) | (Loner, Sociable)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Good {
    Food,
    Wood,
    Stone,
}

impl Good {
    pub fn name(self) -> &'static str {
        match self {
            Good::Food => "food",
            Good::Wood => "wood",
            Good::Stone => "stone",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Villager {
    pub id: u32,
    pub name: String,
    pub traits: Vec<Trait>,
    pub age_days_at_spawn: u32,
    pub spawn_tick: u64,
    /// Indexed by `NeedKind as usize`.
    pub needs: [u32; 4],
    /// Tile the villager stands on (or is leaving).
    pub tile: u32,
    /// Tile being stepped into, with `progress` 0..STEP.
    pub next: Option<u32>,
    pub progress: u32,
    /// Remaining steps, last element first (pop from the end).
    pub path: Vec<u32>,
    pub task: Task,
    pub carrying: Option<(Good, u8)>,
    /// Building id of this villager's hut.
    pub home: Option<u32>,
    pub sleeping: bool,
    /// Targets that recently failed to path; skipped until the next day.
    pub failed_targets: Vec<u32>,
    /// Fixed-point position (tiles * STEP) at the start of the last tick, for
    /// render interpolation. Derived, so not saved or hashed.
    #[serde(skip)]
    pub prev_fp: (i32, i32),
    /// Parent ids, lower first; None for the founding band and travelers.
    pub parents: [Option<u32>; 2],
    pub partner: Option<u32>,
    /// Children born to this villager (including any no longer here).
    pub children: u32,
    /// Consecutive ticks with the food need at zero.
    pub hungry_ticks: u32,
    /// Finished chats per acquaintance: (villager id, count).
    pub affinity: Vec<(u32, u32)>,
    /// First tick this villager may have another child.
    pub birth_ready_tick: u64,
}

impl Villager {
    pub fn spawn(
        id: u32,
        tile: u32,
        tick: u64,
        world_w: u32,
        rng: &mut SplitMix64,
        cfg: &VillagerConfig,
    ) -> Self {
        let years = 18 + rng.below(28);
        let mut v = Self {
            id,
            name: make_name(&cfg.names, rng),
            traits: pick_traits(cfg, rng),
            age_days_at_spawn: years * DAYS_PER_YEAR_DEFAULT + rng.below(DAYS_PER_YEAR_DEFAULT),
            spawn_tick: tick,
            // Start comfortable but not full, staggered so the band does not
            // act in lockstep.
            needs: [0; 4].map(|_| 600_000 + rng.below(300_000)),
            tile,
            next: None,
            progress: 0,
            path: Vec::new(),
            task: Task::idle(),
            carrying: None,
            home: None,
            sleeping: false,
            failed_targets: Vec::new(),
            prev_fp: (0, 0),
            parents: [None, None],
            partner: None,
            children: 0,
            hungry_ticks: 0,
            affinity: Vec::new(),
            birth_ready_tick: 0,
        };
        v.prev_fp = v.fp(world_w);
        v
    }

    pub fn need(&self, n: NeedKind) -> u32 {
        self.needs[n as usize]
    }

    /// 0..=1000: how unmet a need is.
    pub fn deficit(&self, n: NeedKind) -> u32 {
        (NEED_MAX - self.need(n).min(NEED_MAX)) / 1000
    }

    /// Age in life years (28 life days each) at `tick`. Life days run at
    /// `life_days_per_day` per day of world time.
    pub fn age_years(&self, tick: u64, t: &TimeConfig) -> u32 {
        let lived = u128::from(tick.saturating_sub(self.spawn_tick))
            * u128::from(t.life_days_per_day)
            / u128::from(t.ticks_per_day.max(1));
        let days = u128::from(self.age_days_at_spawn) + lived;
        (days / u128::from(DAYS_PER_YEAR_DEFAULT)) as u32
    }

    /// Under `life.adult_age`: children play, eat, and sleep but never work.
    pub fn is_child(&self, tick: u64, cfg: &SimConfig) -> bool {
        self.age_years(tick, &cfg.time) < cfg.life.adult_age
    }

    /// Count a finished chat with `other`. A full list forgets its weakest
    /// acquaintance (lowest count, then lowest id) to make room.
    pub(crate) fn bump_affinity(&mut self, other: u32, slots: u32) {
        if let Some(e) = self.affinity.iter_mut().find(|e| e.0 == other) {
            e.1 = e.1.saturating_add(1);
            return;
        }
        if self.affinity.len() >= slots as usize
            && let Some(i) = (0..self.affinity.len()).min_by_key(|&i| {
                let (id, count) = self.affinity[i];
                (count, id)
            })
        {
            self.affinity.swap_remove(i);
        }
        self.affinity.push((other, 1));
        self.affinity.sort_unstable();
    }

    pub fn has_trait(&self, t: Trait) -> bool {
        self.traits.contains(&t)
    }

    /// The tile a new path should start from: finish the current step first.
    pub fn path_origin(&self) -> u32 {
        self.next.unwrap_or(self.tile)
    }

    pub fn is_moving(&self) -> bool {
        self.next.is_some() || !self.path.is_empty()
    }

    /// Fixed-point position in tiles * STEP.
    pub fn fp(&self, world_w: u32) -> (i32, i32) {
        let xy = |t: u32| ((t % world_w) as i32, (t / world_w) as i32);
        let (x0, y0) = xy(self.tile);
        let s = STEP as i32;
        match self.next {
            None => (x0 * s, y0 * s),
            Some(n) => {
                let (x1, y1) = xy(n);
                let p = self.progress.min(STEP) as i32;
                (x0 * s + (x1 - x0) * p, y0 * s + (y1 - y0) * p)
            }
        }
    }
}

pub fn make_name(parts: &NameParts, rng: &mut SplitMix64) -> String {
    let mut pick = |v: &[String]| v[rng.below(v.len() as u32) as usize].clone();
    let mut name = pick(&parts.starts);
    name.push_str(&pick(&parts.middles));
    name.push_str(&pick(&parts.ends));
    name
}

/// Two or three distinct, non-conflicting traits from the configured pool.
fn pick_traits(cfg: &VillagerConfig, rng: &mut SplitMix64) -> Vec<Trait> {
    let want = 2 + rng.below(2) as usize;
    let pool: Vec<Trait> = cfg.traits.iter().map(|d| d.kind).collect();
    let mut out: Vec<Trait> = Vec::with_capacity(3);
    for _ in 0..32 {
        if out.len() == want {
            break;
        }
        let t = pool[rng.below(pool.len() as u32) as usize];
        if !out.contains(&t) && !out.iter().any(|&o| o.conflicts(t)) {
            out.push(t);
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SimConfig;

    fn cfg() -> VillagerConfig {
        SimConfig::embedded().unwrap().villagers
    }

    #[test]
    fn a_full_list_of_friends_forgets_the_weakest_not_the_closest() {
        let mut v = Villager::spawn(9, 10, 0, 256, &mut SplitMix64::new(5), &cfg());
        v.affinity = vec![(0, 7), (2, 3), (3, 1), (4, 1)];
        v.bump_affinity(5, 4);
        assert_eq!(v.affinity, [(0, 7), (2, 3), (4, 1), (5, 1)]);
    }

    #[test]
    fn spawn_is_deterministic() {
        let c = cfg();
        let a = Villager::spawn(1, 10, 0, 256, &mut SplitMix64::new(5), &c);
        let b = Villager::spawn(1, 10, 0, 256, &mut SplitMix64::new(5), &c);
        assert_eq!(a, b);
    }

    #[test]
    fn traits_are_distinct_and_compatible() {
        let c = cfg();
        let mut rng = SplitMix64::new(9);
        for _ in 0..500 {
            let t = pick_traits(&c, &mut rng);
            assert!((2..=3).contains(&t.len()), "{t:?}");
            for (i, a) in t.iter().enumerate() {
                for b in &t[i + 1..] {
                    assert_ne!(a, b);
                    assert!(!a.conflicts(*b));
                }
            }
        }
    }

    #[test]
    fn names_are_nonempty_and_vary() {
        let c = cfg();
        let mut rng = SplitMix64::new(3);
        let names: std::collections::BTreeSet<String> =
            (0..50).map(|_| make_name(&c.names, &mut rng)).collect();
        assert!(names.len() > 30);
        assert!(names.iter().all(|n| n.len() >= 2));
    }

    #[test]
    fn fixed_point_position_interpolates_step() {
        let c = cfg();
        let mut v = Villager::spawn(1, 0, 0, 16, &mut SplitMix64::new(1), &c);
        v.next = Some(1);
        v.progress = 250;
        assert_eq!(v.fp(16), (250, 0));
    }
}
