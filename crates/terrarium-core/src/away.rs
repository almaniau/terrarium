//! Time away (SPEC 5.1, M5b). When the player comes back, the world catches
//! up on its own, oldest time first:
//!
//! 1. anything older than the quiet days and the simulated window rests
//!    (`SimState::rest_until`),
//! 2. up to `away.max_quiet_days` earlier days pass as quiet days (daily
//!    life only: `SimState::quiet_day`),
//! 3. the last hours (up to `away.max_simulated_hours`, fewer for big
//!    populations) are simulated in full.
//!
//! `CatchUp` does the work in chunks so the app can show progress; the
//! result does not depend on the chunk size. After an absence of at least
//! `away.letter_after_minutes`, a "While you were away" letter is delivered
//! to the mailbox.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::chronicle::{Entry, Event};
use crate::config::SimConfig;
use crate::finds::FindKind;
use crate::neighbors::RequestKind;
use crate::people::Job;
use crate::regions::Side;
use crate::settlement::Tier;
use crate::sim::SimState;

/// Most notable events a letter quotes.
pub const HIGHLIGHTS: usize = 8;

/// How the ticks owed are spent: `rest + quiet_days * ticks_per_day +
/// simulate` always equals the time away.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AwayPlan {
    pub rest: u64,
    pub quiet_days: u32,
    pub simulate: u64,
}

/// Split `behind` ticks of absence for a world of `population` villagers.
pub fn plan(behind: u64, population: u32, cfg: &SimConfig) -> AwayPlan {
    if behind == 0 {
        return AwayPlan::default();
    }
    let a = &cfg.away;
    let window = (u64::from(a.max_simulated_hours) * cfg.time.ticks_per_hour())
        .min(a.catch_up_villager_ticks / u64::from(population.max(1)))
        .max(1);
    let simulate = behind.min(window);
    let earlier = behind - simulate;
    let tpd = u64::from(cfg.time.ticks_per_day);
    let quiet_days = (earlier / tpd).min(u64::from(a.max_quiet_days)) as u32;
    AwayPlan {
        rest: earlier - u64::from(quiet_days) * tpd,
        quiet_days,
        simulate,
    }
}

/// What happened while the player was away.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwayReport {
    pub from_tick: u64,
    pub to_tick: u64,
    pub rested_ticks: u64,
    pub quiet_days: u32,
    pub simulated_ticks: u64,
    pub population_before: u32,
    pub population_after: u32,
    pub food_before: u32,
    pub food_after: u32,
    pub tier_before: Tier,
    pub tier_after: Tier,
    pub born: u32,
    pub died: u32,
    pub left: u32,
    pub arrived: u32,
    pub partnered: u32,
    pub built: u32,
    /// Milestone birthdays: coming of age and becoming an elder.
    pub birthdays: u32,
    /// The latest notable events, oldest first (at most `HIGHLIGHTS`).
    pub highlights: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LetterBody {
    Away(AwayReport),
    // M7. Appended so v7 mailboxes still decode.
    /// Thanks for answering a request.
    Thanks {
        id: u32,
        name: String,
        kind: RequestKind,
    },
    /// A friendly note from a good friend.
    Note {
        id: u32,
        name: String,
        text: String,
    },
    /// An elder retiring says goodbye.
    Farewell {
        id: u32,
        name: String,
        age: u32,
        hearts: u32,
    },
    // Explore and fog, P2. Appended so v9 mailboxes still decode.
    /// An explorer tells of a new island.
    Sighted {
        id: u32,
        name: String,
        side: Side,
    },
    // Sprigs S3. Appended so v14 mailboxes still decode.
    /// Something a good friend picked up for the player.
    Present {
        id: u32,
        name: String,
        find: FindKind,
        sprigs: u32,
    },
    /// The best of friends took something on for good.
    Job {
        id: u32,
        name: String,
        job: Job,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Letter {
    /// When it arrived.
    pub tick: u64,
    pub read: bool,
    pub body: LetterBody,
}

/// Letters, oldest first. `last_gift_day` was the game day of the last morning
/// gift claimed; nothing reads it since v16, and it stays for the save format.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mailbox {
    letters: VecDeque<Letter>,
    pub last_gift_day: i64,
}

impl Mailbox {
    /// Add a letter, dropping the oldest beyond `cap`.
    pub fn deliver(&mut self, letter: Letter, cap: u32) {
        while self.letters.len() >= cap.max(1) as usize {
            self.letters.pop_front();
        }
        self.letters.push_back(letter);
    }

    /// Oldest first.
    pub fn letters(&self) -> impl DoubleEndedIterator<Item = &Letter> + ExactSizeIterator {
        self.letters.iter()
    }

    pub fn len(&self) -> usize {
        self.letters.len()
    }

    pub fn is_empty(&self) -> bool {
        self.letters.is_empty()
    }

    pub fn unread(&self) -> usize {
        self.letters.iter().filter(|l| !l.read).count()
    }

    /// Mark the letter at `index` (oldest first) read. Out of range does
    /// nothing.
    pub fn mark_read(&mut self, index: usize) {
        if let Some(l) = self.letters.get_mut(index) {
            l.read = true;
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Before {
    tick: u64,
    population: u32,
    food: u32,
    tier: Tier,
}

/// Catching up on time away, a chunk at a time.
#[derive(Clone, Debug)]
pub struct CatchUp {
    plan: AwayPlan,
    target: u64,
    quiet_left: u32,
    sim_left: u64,
    /// A quiet day's share of the progress bar, in simulated ticks.
    quiet_weight: u64,
    before: Before,
}

impl CatchUp {
    /// Start catching `sim` up to `real_tick`. The oldest time rests at
    /// once. None (changing nothing) if no time is owed.
    pub fn begin(sim: &mut SimState, real_tick: u64, cfg: &SimConfig) -> Option<Self> {
        if real_tick <= sim.tick {
            return None;
        }
        let before = Before {
            tick: sim.tick,
            population: sim.villagers.len() as u32,
            food: sim.camp.food,
            tier: sim.settlement.tier,
        };
        let plan = plan(real_tick - sim.tick, before.population, cfg);
        sim.rest_until(sim.tick + plan.rest);
        Some(Self {
            plan,
            target: real_tick,
            quiet_left: plan.quiet_days,
            sim_left: plan.simulate,
            quiet_weight: u64::from(cfg.time.slow_ticks_per_day()),
            before,
        })
    }

    pub fn plan(&self) -> AwayPlan {
        self.plan
    }

    pub fn done(&self) -> bool {
        self.quiet_left == 0 && self.sim_left == 0
    }

    /// Do some of the work: one quiet day if any are left, otherwise up to
    /// `max_ticks` simulated ticks (at least one).
    pub fn run(&mut self, sim: &mut SimState, cfg: &SimConfig, max_ticks: u64) {
        if self.quiet_left > 0 {
            sim.quiet_day(cfg);
            self.quiet_left -= 1;
            return;
        }
        let n = max_ticks.max(1).min(self.sim_left);
        // Nothing that was paid for is held with nobody there to see it.
        sim.rt.away = true;
        for _ in 0..n {
            sim.step(cfg);
        }
        sim.rt.away = false;
        self.sim_left -= n;
    }

    /// 0.0 to 1.0, never decreasing.
    pub fn progress(&self) -> f32 {
        let total = u64::from(self.plan.quiet_days) * self.quiet_weight + self.plan.simulate;
        if total == 0 {
            return 1.0;
        }
        let left = u64::from(self.quiet_left) * self.quiet_weight + self.sim_left;
        1.0 - left as f32 / total as f32
    }

    /// Let whatever is left rest: the world jumps to the clock.
    pub fn skip(&mut self, sim: &mut SimState) {
        sim.rest_until(self.target);
        self.quiet_left = 0;
        self.sim_left = 0;
    }

    /// Finish: deliver a letter if the player was away long enough. Returns
    /// whether a letter came.
    pub fn finish(self, sim: &mut SimState, cfg: &SimConfig) -> bool {
        debug_assert!(self.done(), "finish after the work is done");
        let away = self.target.saturating_sub(self.before.tick);
        let min = u64::from(cfg.away.letter_after_minutes) * cfg.time.ticks_per_hour() / 60;
        if away < min {
            return false;
        }
        let quiet_days = self.plan.quiet_days - self.quiet_left;
        let simulated_ticks = self.plan.simulate - self.sim_left;
        let lived = u64::from(quiet_days) * u64::from(cfg.time.ticks_per_day) + simulated_ticks;
        let b = self.before;
        let mut report = AwayReport {
            from_tick: b.tick,
            to_tick: self.target,
            rested_ticks: away.saturating_sub(lived),
            quiet_days,
            simulated_ticks,
            population_before: b.population,
            population_after: sim.villagers.len() as u32,
            food_before: b.food,
            food_after: sim.camp.food,
            tier_before: b.tier,
            tier_after: sim.settlement.tier,
            born: 0,
            died: 0,
            left: 0,
            arrived: 0,
            partnered: 0,
            built: 0,
            birthdays: 0,
            highlights: Vec::new(),
        };
        let mut notable = Vec::new();
        for e in sim.chronicle.entries().filter(|e| e.tick > b.tick) {
            let counter = match e.event {
                Event::Born { .. } => Some(&mut report.born),
                // Elders retire since M7; both are goodbyes for good.
                Event::Died { .. } | Event::Retired { .. } => Some(&mut report.died),
                Event::Left { .. } => Some(&mut report.left),
                Event::Arrived { .. } => Some(&mut report.arrived),
                Event::Partnered { .. } => Some(&mut report.partnered),
                Event::Built { .. } => Some(&mut report.built),
                Event::CameOfAge { .. } | Event::BecameElder { .. } => Some(&mut report.birthdays),
                _ => None,
            };
            if let Some(c) = counter {
                *c += 1;
            }
            if is_notable(&e.event) {
                notable.push(e.clone());
            }
        }
        let skip = notable.len().saturating_sub(HIGHLIGHTS);
        report.highlights = notable.into_iter().skip(skip).collect();
        sim.mailbox.deliver(
            Letter {
                tick: sim.tick,
                read: false,
                body: LetterBody::Away(report),
            },
            cfg.away.mailbox_cap,
        );
        true
    }
}

/// Worth a line in a letter: comings and goings, milestones, and the
/// settlement's growth.
fn is_notable(e: &Event) -> bool {
    matches!(
        e,
        Event::Born { .. }
            | Event::Died { .. }
            | Event::Left { .. }
            | Event::Arrived { .. }
            | Event::Partnered { .. }
            | Event::TierReached { .. }
            | Event::NewYear { .. }
            | Event::CameOfAge { .. }
            | Event::BecameElder { .. }
            | Event::Retired { .. }
            | Event::Sighted { .. }
            | Event::Drew { .. }
    )
}
