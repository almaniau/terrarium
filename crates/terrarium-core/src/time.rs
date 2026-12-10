//! The world's clock (M5a). A world runs on the player's local time: tick 0
//! is a moment in Unix time (`WorldClock::epoch_unix`) and every tick after
//! it is a fixed slice of a day. The sim never reads the system clock; the
//! app passes the start time and the UTC offset in, so the same inputs still
//! give the same world.
//!
//! The shipped game ticks 10 times a second (864,000 ticks a day). Tests,
//! tools, and the benchmark use `TimeConfig::fast()`: 12,000 ticks a day,
//! each tick 7.2 seconds of world time.

use serde::{Deserialize, Serialize};

pub const SECONDS_PER_DAY: i64 = 86_400;
pub const MINUTES_PER_DAY: u32 = 1440;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimeConfig {
    /// Sim ticks per day of world time.
    pub ticks_per_day: u32,
    /// Ticks per "slow tick". Villagers walk every tick, but their needs,
    /// their work, and the land advance once every `pace` ticks, so a day
    /// holds the same amount of living at any tick rate.
    pub pace: u32,
    /// Life days (aging, partnering, births, old age) per day of world time.
    /// A life year is 28 life days.
    pub life_days_per_day: u32,
    /// Local hour when one game day ends and the next begins.
    pub rollover_hour: u32,
}

impl TimeConfig {
    /// Twenty-minute days with one tick per slow tick and one life day per
    /// day: the pace the sim was first balanced at.
    pub fn fast() -> Self {
        Self {
            ticks_per_day: 12_000,
            pace: 1,
            life_days_per_day: 1,
            rollover_hour: 5,
        }
    }

    pub fn ticks_per_hour(&self) -> u64 {
        u64::from(self.ticks_per_day / 24)
    }

    pub fn slow_ticks_per_day(&self) -> u32 {
        self.ticks_per_day / self.pace.max(1)
    }

    /// True on the ticks when villager `id` lives (needs and work advance).
    /// Staggered by id so the band does not update in lockstep.
    pub fn is_slow_tick(&self, tick: u64, id: u32) -> bool {
        (tick + u64::from(id)).is_multiple_of(u64::from(self.pace.max(1)))
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        let tpd = self.ticks_per_day;
        let life = self.life_days_per_day;
        if tpd < 24 || !tpd.is_multiple_of(24) {
            return Err("ticks_per_day must be a positive multiple of 24".into());
        }
        if self.pace == 0 || !tpd.is_multiple_of(self.pace) {
            return Err("pace must divide ticks_per_day".into());
        }
        if life == 0 || !tpd.is_multiple_of(life) || !(SECONDS_PER_DAY as u32).is_multiple_of(life)
        {
            return Err("life_days_per_day must divide ticks_per_day and 86400".into());
        }
        if self.rollover_hour >= 24 {
            return Err("rollover_hour must be 0..24".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub fn name(self) -> &'static str {
        match self {
            Season::Spring => "Spring",
            Season::Summer => "Summer",
            Season::Autumn => "Autumn",
            Season::Winter => "Winter",
        }
    }
}

/// Which half of the world the player lives in: seasons are opposite.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hemisphere {
    #[default]
    North,
    South,
}

/// Meteorological seasons: March to May is spring in the north.
pub fn season_of(month: u32, h: Hemisphere) -> Season {
    let north = match month {
        3..=5 => Season::Spring,
        6..=8 => Season::Summer,
        9..=11 => Season::Autumn,
        _ => Season::Winter,
    };
    match (h, north) {
        (Hemisphere::North, s) => s,
        (Hemisphere::South, Season::Spring) => Season::Autumn,
        (Hemisphere::South, Season::Summer) => Season::Winter,
        (Hemisphere::South, Season::Autumn) => Season::Spring,
        (Hemisphere::South, Season::Winter) => Season::Summer,
    }
}

/// A day on the proleptic Gregorian calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Date {
    pub year: i32,
    /// 1..=12.
    pub month: u32,
    /// 1..=31.
    pub day: u32,
}

impl Date {
    pub fn month_name(&self) -> &'static str {
        const NAMES: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        NAMES[(self.month.clamp(1, 12) - 1) as usize]
    }
}

/// Days since 1970-01-01 for a civil date (H. Hinnant's algorithm).
pub const fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = year as i64 - if month <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = month as i64;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Civil date of a day counted from 1970-01-01.
pub fn civil_from_days(days: i64) -> Date {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    Date {
        year: year as i32,
        month: month as u32,
        day: day as u32,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Calendar {
    /// Game day: days since 1970-01-01, turning at `rollover_hour` local
    /// time rather than midnight. Daily events run when it changes.
    pub day: i64,
    /// Local date, turning at midnight (what the player's clock shows).
    pub date: Date,
    pub season: Season,
    /// Local time, 0..1440.
    pub minute_of_day: u32,
}

/// Where a world's tick 0 sits in real time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldClock {
    /// Unix seconds (UTC) at tick 0.
    pub epoch_unix: i64,
    /// Local time minus UTC, in seconds. An input: the app updates it when
    /// the player's time zone or daylight saving changes.
    pub utc_offset_s: i32,
    pub hemisphere: Hemisphere,
}

/// 2026-03-21 08:00 UTC: a spring morning, for worlds made without a clock
/// (tests and tools).
pub const DEFAULT_EPOCH_UNIX: i64 = days_from_civil(2026, 3, 21) * SECONDS_PER_DAY + 8 * 3600;

impl Default for WorldClock {
    fn default() -> Self {
        Self {
            epoch_unix: DEFAULT_EPOCH_UNIX,
            utc_offset_s: 0,
            hemisphere: Hemisphere::North,
        }
    }
}

impl WorldClock {
    pub fn starting_at(epoch_unix: i64, utc_offset_s: i32, hemisphere: Hemisphere) -> Self {
        Self {
            epoch_unix,
            utc_offset_s,
            hemisphere,
        }
    }

    fn elapsed_seconds(tick: u64, cfg: &TimeConfig) -> i64 {
        (u128::from(tick) * SECONDS_PER_DAY as u128 / u128::from(cfg.ticks_per_day.max(1))) as i64
    }

    /// Unix seconds at `tick`.
    pub fn unix_at(&self, tick: u64, cfg: &TimeConfig) -> i64 {
        self.epoch_unix + Self::elapsed_seconds(tick, cfg)
    }

    /// The tick at Unix second `unix` (0 for anything before tick 0).
    pub fn tick_at(&self, unix: i64, cfg: &TimeConfig) -> u64 {
        if unix <= self.epoch_unix {
            return 0;
        }
        let secs = (unix - self.epoch_unix) as u128;
        (secs * u128::from(cfg.ticks_per_day) / SECONDS_PER_DAY as u128) as u64
    }

    fn local_seconds(&self, tick: u64, cfg: &TimeConfig) -> i64 {
        self.unix_at(tick, cfg) + i64::from(self.utc_offset_s)
    }

    pub fn calendar(&self, tick: u64, cfg: &TimeConfig) -> Calendar {
        let local = self.local_seconds(tick, cfg);
        let rollover = i64::from(cfg.rollover_hour) * 3600;
        let date = civil_from_days(local.div_euclid(SECONDS_PER_DAY));
        Calendar {
            day: (local - rollover).div_euclid(SECONDS_PER_DAY),
            date,
            season: season_of(date.month, self.hemisphere),
            minute_of_day: (local.rem_euclid(SECONDS_PER_DAY) / 60) as u32,
        }
    }

    /// Life day at `tick`: `life_days_per_day` of them per game day, the
    /// first starting at the rollover hour.
    pub fn life_day(&self, tick: u64, cfg: &TimeConfig) -> i64 {
        let local = self.local_seconds(tick, cfg);
        let rollover = i64::from(cfg.rollover_hour) * 3600;
        let len = SECONDS_PER_DAY / i64::from(cfg.life_days_per_day.max(1));
        (local - rollover).div_euclid(len)
    }
}

/// Daylight level 0..=1000. Full day 07:00 to 18:00, full night 20:00 to
/// 05:00, linear ramps at dawn and dusk. Integer-only.
pub fn daylight(minute_of_day: u32) -> u32 {
    const DAWN_START: u32 = 5 * 60;
    const DAWN_END: u32 = 7 * 60;
    const DUSK_START: u32 = 18 * 60;
    const DUSK_END: u32 = 20 * 60;
    let m = minute_of_day % MINUTES_PER_DAY;
    if !(DAWN_START..DUSK_END).contains(&m) {
        0
    } else if m < DAWN_END {
        (m - DAWN_START) * 1000 / (DAWN_END - DAWN_START)
    } else if m < DUSK_START {
        1000
    } else {
        (DUSK_END - m) * 1000 / (DUSK_END - DUSK_START)
    }
}

pub fn is_night(minute_of_day: u32) -> bool {
    daylight(minute_of_day) < 300
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_clock_starts_on_a_spring_morning() {
        let cfg = TimeConfig::fast();
        let c = WorldClock::default().calendar(0, &cfg);
        assert_eq!(c.minute_of_day, 480);
        assert_eq!(c.season, Season::Spring);
        assert_eq!(
            c.date,
            Date {
                year: 2026,
                month: 3,
                day: 21
            }
        );
    }

    #[test]
    fn fast_days_are_twelve_thousand_ticks() {
        let cfg = TimeConfig::fast();
        let c = WorldClock::default();
        let d0 = c.calendar(0, &cfg).day;
        assert_eq!(c.calendar(12_000, &cfg).day, d0 + 1);
        assert_eq!(c.calendar(12_000, &cfg).minute_of_day, 480);
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn daylight_curve() {
        assert_eq!(daylight(0), 0);
        assert_eq!(daylight(6 * 60), 500);
        assert_eq!(daylight(12 * 60), 1000);
        assert_eq!(daylight(19 * 60), 500);
        assert!(is_night(23 * 60));
        assert!(!is_night(12 * 60));
    }
}
