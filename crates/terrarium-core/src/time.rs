//! In-game calendar derived purely from the tick count (no system clock, so
//! it stays deterministic). The real-time clock arrives in M5.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimeConfig {
    /// Sim ticks per in-game day (20 real minutes at 10 Hz = 12_000).
    pub ticks_per_day: u32,
    pub days_per_season: u32,
    /// Clock time at tick 0, in minutes after midnight.
    pub start_minute: u32,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Calendar {
    /// Whole days since the world began (0-based).
    pub day: u64,
    /// 1-based, as players count them.
    pub year: u64,
    pub season: Season,
    /// 1-based day within the season.
    pub day_of_season: u32,
    /// 0..1440.
    pub minute_of_day: u32,
}

pub const MINUTES_PER_DAY: u32 = 1440;

pub fn calendar(tick: u64, cfg: &TimeConfig) -> Calendar {
    let tpd = u64::from(cfg.ticks_per_day);
    let offset = u64::from(cfg.start_minute) * tpd / u64::from(MINUTES_PER_DAY);
    let t = tick + offset;
    let day = t / tpd;
    let minute_of_day = ((t % tpd) * u64::from(MINUTES_PER_DAY) / tpd) as u32;
    let dps = u64::from(cfg.days_per_season);
    let season = match (day / dps) % 4 {
        0 => Season::Spring,
        1 => Season::Summer,
        2 => Season::Autumn,
        _ => Season::Winter,
    };
    Calendar {
        day,
        year: day / (dps * 4) + 1,
        season,
        day_of_season: (day % dps) as u32 + 1,
        minute_of_day,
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

    fn cfg() -> TimeConfig {
        TimeConfig {
            ticks_per_day: 12_000,
            days_per_season: 7,
            start_minute: 480,
        }
    }

    #[test]
    fn tick_zero_is_morning_of_day_zero_spring_year_one() {
        let c = calendar(0, &cfg());
        assert_eq!(c.day, 0);
        assert_eq!(c.minute_of_day, 480);
        assert_eq!(c.season, Season::Spring);
        assert_eq!((c.year, c.day_of_season), (1, 1));
    }

    #[test]
    fn day_rolls_over_at_midnight() {
        let cfg = cfg();
        // 16 hours after 08:00 is midnight.
        let midnight = u64::from(cfg.ticks_per_day) * 16 / 24;
        assert_eq!(calendar(midnight - 1, &cfg).day, 0);
        assert_eq!(calendar(midnight, &cfg).day, 1);
        assert_eq!(calendar(midnight, &cfg).minute_of_day, 0);
    }

    #[test]
    fn seasons_and_years_advance() {
        let cfg = cfg();
        let day = |d: u64| d * u64::from(cfg.ticks_per_day);
        assert_eq!(calendar(day(7), &cfg).season, Season::Summer);
        assert_eq!(calendar(day(14), &cfg).season, Season::Autumn);
        assert_eq!(calendar(day(21), &cfg).season, Season::Winter);
        let next = calendar(day(28), &cfg);
        assert_eq!((next.season, next.year), (Season::Spring, 2));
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
