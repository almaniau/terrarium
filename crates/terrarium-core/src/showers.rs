//! Showers: soft rain by day, from spring to autumn. They are there for the
//! frog and the snail (`notes`), and to look at: nothing leaks, grows, or
//! slows down for them. When one falls follows from the world's seed and the
//! day alone, so nothing of it is saved. Settings are in `data/notes.ron`.

use serde::Deserialize;

use crate::config::SimConfig;
use crate::rng::SplitMix64;
use crate::sim::SimState;
use crate::time::{Calendar, MINUTES_PER_DAY, Season};

const SHOWERS_SALT: u64 = 0x5403_E125_0000_0023;
/// One falls in every so many days.
const EVERY: i64 = 3;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ShowersConfig {
    pub seasons: Vec<Season>,
    /// Minutes of the day between which they fall.
    pub hours: (u32, u32),
    /// The fewest and the most minutes one lasts.
    pub lasts: (u32, u32),
}

impl ShowersConfig {
    pub fn validate(&self) -> Result<(), String> {
        let ((from, to), (least, most)) = (self.hours, self.lasts);
        if least == 0 || most < least {
            return Err("a shower lasts (least, most) minutes".into());
        }
        if to > MINUTES_PER_DAY || from + most > to {
            return Err("the longest shower must fit into its hours".into());
        }
        Ok(())
    }

    /// The minutes a shower falls between on the day of `cal`: on the first
    /// or the second of every three days, so that none is long in coming.
    pub(crate) fn on(&self, seed: u64, cal: &Calendar) -> Option<(u32, u32)> {
        if !self.seasons.contains(&cal.season) {
            return None;
        }
        let which = cal.day.div_euclid(EVERY) as u64;
        let salt = SHOWERS_SALT ^ which.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut rng = SplitMix64::new(seed ^ salt);
        if i64::from(rng.below(2)) != cal.day.rem_euclid(EVERY) {
            return None;
        }
        let (least, most) = self.lasts;
        let long = least + rng.below(most - least + 1);
        let from = self.hours.0 + rng.below(self.hours.1 - long - self.hours.0 + 1);
        Some((from, from + long))
    }
}

impl SimState {
    /// The minutes of the day today's shower falls between, if there is one.
    pub fn shower_today(&self, cfg: &SimConfig) -> Option<(u32, u32)> {
        cfg.notes.showers.on(self.seed, &self.calendar(cfg))
    }

    /// A shower is falling right now.
    pub fn showering(&self, cfg: &SimConfig) -> bool {
        let m = self.calendar(cfg).minute_of_day;
        self.shower_today(cfg)
            .is_some_and(|(from, to)| (from..to).contains(&m))
    }
}
