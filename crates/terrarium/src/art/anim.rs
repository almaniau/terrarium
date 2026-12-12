//! Small timing helpers that give the art its life. All are pure functions
//! of time in seconds, so a frame at a given time always looks the same.

/// Walk frames per second.
pub const WALK_FPS: f32 = 8.0;

/// The leg frame of the walk cycle: stride, together, other stride, together.
pub fn walk_leg(t: f32) -> usize {
    let frame = (t * WALK_FPS).floor() as i64;
    [1, 0, 2, 0][frame.rem_euclid(4) as usize]
}

/// Rows the body lifts during a stride (squash and stretch in pixels).
pub fn step_bob(t: f32) -> i32 {
    if walk_leg(t) == 0 { 0 } else { -1 }
}

/// True while the eyes are shut: `len_ms` out of every `period_ms`.
pub fn blink(t: f32, period_ms: u32, len_ms: u32) -> bool {
    let ms = (t.max(0.0) * 1000.0) as u64;
    ms % u64::from(period_ms.max(1)) < u64::from(len_ms)
}

/// Sideways lean of grass and flowers at column `x`: a wave that rolls
/// across the field, -1, 0, or 1 pixel.
pub fn wind(x: i32, t: f32) -> i32 {
    ((t * 1.7 - x as f32 * 0.06).sin() * 0.9).round() as i32
}

/// Sideways sway of a tree crown with its own `phase`.
pub fn sway(t: f32, phase: f32) -> i32 {
    (((t * 1.3 + phase).sin() * 1.1).round() as i32).clamp(-1, 1)
}

/// A slow breath: 0 or 1 row, `rate` breaths per second.
pub fn breath(t: f32, rate: f32) -> i32 {
    ((t * rate).floor() as i64).rem_euclid(2) as i32
}

/// Vertical offset of a speech bubble `age` seconds after it appears:
/// it pops in low, overshoots, then settles.
pub fn pop(age: f32) -> i32 {
    if age < 0.12 {
        2
    } else if age < 0.22 {
        -1
    } else {
        0
    }
}

/// Back and forth along `0..=len` at `speed` per second.
pub fn ping_pong(t: f32, speed: f32, len: f32) -> f32 {
    if len <= 0.0 {
        return 0.0;
    }
    let d = (t * speed).rem_euclid(2.0 * len);
    if d <= len { d } else { 2.0 * len - d }
}

/// The frame of a looping animation `t` seconds in, where frame `i` shows
/// for `durations_ms[i]` milliseconds (Aseprite's frame durations).
pub fn frame_at(durations_ms: &[u32], t: f64) -> usize {
    let total: u64 = durations_ms.iter().map(|&d| u64::from(d)).sum();
    if total == 0 {
        return 0;
    }
    let ms = ((t * 1000.0).floor() as i64).rem_euclid(total as i64) as u64;
    let mut end = 0;
    for (i, &d) in durations_ms.iter().enumerate() {
        end += u64::from(d);
        if ms < end {
            return i;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_follow_their_durations_and_loop() {
        let d = [100, 200, 100];
        for (t, f) in [
            (0.0, 0),
            (0.099, 0),
            (0.1, 1),
            (0.299, 1),
            (0.3, 2),
            (0.399, 2),
            (0.4, 0),
            (0.55, 1),
            (-0.05, 2),
        ] {
            assert_eq!(frame_at(&d, t), f, "at {t} s");
        }
        assert_eq!(frame_at(&[], 3.0), 0, "no frames: the first");
        assert_eq!(frame_at(&[0, 0], 3.0), 0, "no time: the first");
    }

    #[test]
    fn eight_frames_a_second_is_the_old_campfire_flicker() {
        for i in 0..400 {
            let t = i as f64 * 0.0137 + 0.003;
            assert_eq!(frame_at(&[125; 4], t), (t * 8.0) as usize % 4, "at {t} s");
        }
    }

    #[test]
    fn walk_cycle_is_stride_together_stride_together() {
        let legs: Vec<usize> = (0..8)
            .map(|i| walk_leg(i as f32 / WALK_FPS + 0.01))
            .collect();
        assert_eq!(legs, vec![1, 0, 2, 0, 1, 0, 2, 0]);
    }

    #[test]
    fn body_lifts_on_strides_only() {
        for i in 0..8 {
            let t = i as f32 / WALK_FPS + 0.01;
            assert_eq!(step_bob(t), if walk_leg(t) == 0 { 0 } else { -1 });
        }
    }

    #[test]
    fn blinks_are_brief() {
        let n = 3000;
        let shut = (0..n)
            .filter(|i| blink(*i as f32 * 0.01, 3000, 130))
            .count();
        let frac = shut as f32 / n as f32;
        assert!((0.03..0.06).contains(&frac), "{frac}");
    }

    #[test]
    fn wind_is_a_small_rolling_wave() {
        let mut seen = std::collections::BTreeSet::new();
        for x in 0..200 {
            let w = wind(x, 1.0);
            assert!((-1..=1).contains(&w));
            seen.insert(w);
        }
        assert_eq!(
            seen.len(),
            3,
            "the wave reaches every lean across the field"
        );
        assert_ne!(
            (0..50).map(|x| wind(x, 0.0)).collect::<Vec<_>>(),
            (0..50).map(|x| wind(x, 0.5)).collect::<Vec<_>>()
        );
    }

    #[test]
    fn sway_and_breath_stay_small() {
        for i in 0..400 {
            let t = i as f32 * 0.05;
            assert!((-1..=1).contains(&sway(t, 1.7)));
            assert!((0..=1).contains(&breath(t, 0.8)));
        }
        assert_ne!(sway(0.0, 0.0), sway(0.0, 1.6));
    }

    #[test]
    fn bubbles_pop_then_settle() {
        assert_eq!(pop(0.0), 2);
        assert_eq!(pop(0.15), -1);
        assert_eq!(pop(0.5), 0);
    }

    #[test]
    fn ping_pong_turns_at_the_ends() {
        assert_eq!(ping_pong(0.0, 10.0, 50.0), 0.0);
        assert_eq!(ping_pong(5.0, 10.0, 50.0), 50.0);
        assert_eq!(ping_pong(7.0, 10.0, 50.0), 30.0);
        assert_eq!(ping_pong(10.0, 10.0, 50.0), 0.0);
    }
}
