//! Fixed-timestep accumulator that decouples sim ticks from frame rate.

use std::time::{Duration, Instant};

use terrarium_core::sim::TICKS_PER_SECOND;
use terrarium_core::time::{TimeConfig, WorldClock};

pub const TICK: Duration = Duration::from_nanos(1_000_000_000 / TICKS_PER_SECOND as u64);

pub struct SimClock {
    acc: Duration,
    last: Instant,
    max_ticks_per_frame: u32,
    speed: u32,
    pub paused: bool,
}

impl SimClock {
    pub fn new(now: Instant, max_ticks_per_frame: u32) -> Self {
        Self {
            acc: Duration::ZERO,
            last: now,
            max_ticks_per_frame,
            speed: 1,
            paused: false,
        }
    }

    /// Sim ticks per real tick (1 = real time).
    pub fn set_speed(&mut self, speed: u32) {
        self.speed = speed.max(1);
    }

    /// Ticks to run this frame. If the backlog exceeds `max_ticks_per_frame`
    /// (a stall, or the OS suspended us), the excess is dropped instead of
    /// spiraling. Long absences are handled by offline catch-up (M5), not here.
    pub fn advance(&mut self, now: Instant) -> u32 {
        let elapsed = now.saturating_duration_since(self.last);
        self.last = now;
        if self.paused {
            return 0;
        }
        self.acc += elapsed * self.speed;
        let max = self.max_ticks_per_frame * self.speed;
        let mut n = 0;
        while self.acc >= TICK && n < max {
            self.acc -= TICK;
            n += 1;
        }
        if n == max {
            self.acc = self.acc.min(TICK);
        }
        n
    }

    /// Fraction of the way to the next tick, for render interpolation.
    pub fn alpha(&self) -> f32 {
        self.acc.as_secs_f32() / TICK.as_secs_f32()
    }
}

/// What a frame does to keep the world on the player's clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeepUp {
    /// Jump the world forward to this tick first (`SimState::rest_until`).
    pub rest_to: Option<u64>,
    /// Ticks to step this frame.
    pub steps: u32,
}

/// Plan a frame: `planned` ticks from the frame clock, plus up to
/// `max_extra` more while the world trails the real clock by at most `gap`
/// ticks. Further behind (an old save, a sleeping computer), the world
/// rests up to the clock instead. A world ahead of the clock (developer
/// speed-up) is never pulled back.
pub fn keep_up(sim_tick: u64, real_tick: u64, planned: u32, gap: u64, max_extra: u32) -> KeepUp {
    let behind = real_tick.saturating_sub(sim_tick + u64::from(planned));
    if behind > gap {
        return KeepUp {
            rest_to: Some(real_tick - u64::from(planned)),
            steps: planned,
        };
    }
    KeepUp {
        rest_to: None,
        steps: planned + behind.min(u64::from(max_extra)) as u32,
    }
}

/// The tick the world's clock reads at Unix time `now_ms` (milliseconds).
pub fn real_tick(clock: &WorldClock, now_ms: i64, t: &TimeConfig) -> u64 {
    let ms = now_ms - clock.epoch_unix * 1000;
    if ms <= 0 {
        return 0;
    }
    (ms as u128 * u128::from(t.ticks_per_day) / 86_400_000) as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrarium_core::SimConfig;
    use terrarium_core::time::Hemisphere;

    const GAP: u64 = 600;
    const EXTRA: u32 = 50;

    #[test]
    fn on_time_the_frame_runs_as_planned() {
        let k = keep_up(1_000, 1_002, 2, GAP, EXTRA);
        assert_eq!(
            k,
            KeepUp {
                rest_to: None,
                steps: 2
            }
        );
    }

    #[test]
    fn a_little_behind_catches_up_over_a_few_frames() {
        let k = keep_up(1_000, 1_300, 2, GAP, EXTRA);
        assert_eq!(
            k,
            KeepUp {
                rest_to: None,
                steps: 2 + EXTRA
            }
        );
        let k = keep_up(1_000, 1_010, 2, GAP, EXTRA);
        assert_eq!(k.steps, 10, "never past the clock");
    }

    #[test]
    fn far_behind_rests_up_to_the_clock() {
        // A save from yesterday, or the computer slept.
        let k = keep_up(1_000, 900_000, 2, GAP, EXTRA);
        assert_eq!(
            k,
            KeepUp {
                rest_to: Some(899_998),
                steps: 2
            }
        );
    }

    #[test]
    fn ahead_of_the_clock_runs_as_planned() {
        // Developer speed-up runs the world into the future.
        let k = keep_up(5_000, 1_000, 8, GAP, EXTRA);
        assert_eq!(
            k,
            KeepUp {
                rest_to: None,
                steps: 8
            }
        );
    }

    #[test]
    fn real_ticks_count_milliseconds() {
        let cfg = SimConfig::embedded().unwrap();
        let c = WorldClock::starting_at(1_000_000, 0, Hemisphere::North);
        assert_eq!(real_tick(&c, 1_000_000_000, &cfg.time), 0);
        assert_eq!(real_tick(&c, 1_000_000_250, &cfg.time), 2);
        assert_eq!(real_tick(&c, 1_000_003_600, &cfg.time), 36);
        assert_eq!(real_tick(&c, 999_000_000, &cfg.time), 0);
    }

    #[test]
    fn ticks_at_fixed_rate_regardless_of_frame_rate() {
        let t0 = Instant::now();
        let mut c = SimClock::new(t0, 100);
        // 60 frames over one second.
        let total: u32 = (1..=60)
            .map(|i| c.advance(t0 + Duration::from_micros(1_000_000 * i / 60)))
            .sum();
        assert_eq!(total, TICKS_PER_SECOND);
    }

    #[test]
    fn slow_frames_run_multiple_ticks() {
        let t0 = Instant::now();
        let mut c = SimClock::new(t0, 100);
        // One frame at 5 FPS = 200 ms = 2 ticks.
        assert_eq!(c.advance(t0 + Duration::from_millis(200)), 2);
    }

    #[test]
    fn drops_backlog_beyond_cap() {
        let t0 = Instant::now();
        let mut c = SimClock::new(t0, 5);
        assert_eq!(c.advance(t0 + Duration::from_secs(60)), 5);
        assert!(c.alpha() <= 1.0);
        assert_eq!(c.advance(t0 + Duration::from_secs(60)), 1);
    }

    #[test]
    fn speed_multiplies_and_pause_stops_time() {
        let t0 = Instant::now();
        let mut c = SimClock::new(t0, 100);
        c.set_speed(4);
        assert_eq!(c.advance(t0 + Duration::from_secs(1)), 4 * TICKS_PER_SECOND);
        c.paused = true;
        assert_eq!(c.advance(t0 + Duration::from_secs(5)), 0);
        c.paused = false;
        // Time spent paused is not owed afterwards.
        assert_eq!(c.advance(t0 + Duration::from_secs(5) + TICK / 4), 1);
    }

    #[test]
    fn alpha_tracks_partial_tick() {
        let t0 = Instant::now();
        let mut c = SimClock::new(t0, 10);
        c.advance(t0 + TICK / 2);
        assert!((c.alpha() - 0.5).abs() < 1e-3);
    }
}
