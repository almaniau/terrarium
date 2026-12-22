//! The desktop view: a camera that drifts between the interesting spots of
//! the world on its own, and the small signs that say something is
//! waiting for you.

use macroquad::prelude::Vec2;
use terrarium_core::rng::SplitMix64;

/// Seconds the view stays on one spot before drifting to the next.
pub const DWELL_S: f64 = 40.0;
/// How fast the view drifts, in tiles a second on average, and the least
/// and most seconds it takes: calm, and never a crawl that will not end.
const DRIFT_SPEED: f32 = 2.5;
pub const LEAST_S: f64 = 3.0;
pub const MOST_S: f64 = 16.0;

/// One drift of the view between two points, soft at both ends.
#[derive(Clone, Copy, Debug)]
pub struct Drift {
    from: Vec2,
    to: Vec2,
    start: f64,
}

impl Drift {
    pub fn new(from: Vec2, to: Vec2, start: f64) -> Self {
        Self { from, to, start }
    }

    pub fn seconds(&self) -> f64 {
        f64::from(self.from.distance(self.to) / DRIFT_SPEED).clamp(LEAST_S, MOST_S)
    }

    /// Where the view is at time `now`.
    pub fn at(&self, now: f64) -> Vec2 {
        let k = ((now - self.start) / self.seconds()).clamp(0.0, 1.0) as f32;
        if k >= 1.0 {
            return self.to;
        }
        self.from + (self.to - self.from) * (k * k * (3.0 - 2.0 * k))
    }
}

pub struct Diorama {
    drift: Option<Drift>,
    target: Option<Vec2>,
    chosen_at: f64,
    last: Option<usize>,
    rng: SplitMix64,
}

impl Diorama {
    pub fn new(seed: u64) -> Self {
        Self {
            drift: None,
            target: None,
            chosen_at: 0.0,
            last: None,
            rng: SplitMix64::new(seed),
        }
    }

    /// The middle of the view at `now`, on its way from `here` to the spot
    /// to look at. `reach` keeps a point where the view can go, inside the
    /// world's edge.
    pub fn view(
        &mut self,
        now: f64,
        spots: &[Vec2],
        here: Vec2,
        reach: impl Fn(Vec2) -> Vec2,
    ) -> Vec2 {
        let before = self.chosen_at;
        let Some(target) = self.target(now, spots) else {
            return here;
        };
        if self.drift.is_none() || self.chosen_at != before {
            self.drift = Some(Drift::new(here, reach(target), now));
        }
        self.drift.map_or(here, |d| d.at(now))
    }

    /// The spot to look at now. The first spot (the camp) comes first;
    /// after `DWELL_S` a different spot is picked from `spots`.
    fn target(&mut self, now: f64, spots: &[Vec2]) -> Option<Vec2> {
        let due = self.target.is_none() || now - self.chosen_at >= DWELL_S;
        if due && !spots.is_empty() {
            let i = match self.last {
                None => 0,
                Some(_) if spots.len() == 1 => 0,
                Some(last) => {
                    // Any spot but the last one, evenly.
                    let others = spots.len() as u64 - u64::from(last < spots.len());
                    let pick = (self.rng.next_u64() % others) as usize;
                    if last < spots.len() && pick >= last {
                        pick + 1
                    } else {
                        pick
                    }
                }
            };
            self.target = Some(spots[i]);
            self.last = Some(i);
            self.chosen_at = now;
        }
        self.target
    }
}

/// Something waiting for the player, shown in the world at the camp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewsMark {
    /// Unread letters: a flag on the mailbox.
    Mail,
    /// The daily gift is ready: a sparkle.
    Gift,
}

pub fn news_marks(unread: usize, gift_ready: bool) -> Vec<NewsMark> {
    let mut marks = Vec::new();
    if unread > 0 {
        marks.push(NewsMark::Mail);
    }
    if gift_ready {
        marks.push(NewsMark::Gift);
    }
    marks
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::prelude::vec2;

    fn spots() -> Vec<Vec2> {
        (0..5).map(|i| vec2(i as f32 * 10.0, 3.0)).collect()
    }

    #[test]
    fn nothing_to_look_at_gives_no_target() {
        assert_eq!(Diorama::new(1).target(0.0, &[]), None);
    }

    #[test]
    fn opens_on_the_first_spot_and_stays_there_a_while() {
        let s = spots();
        let mut d = Diorama::new(1);
        assert_eq!(d.target(0.0, &s), Some(s[0]));
        let moved: Vec<Vec2> = s.iter().map(|p| *p + vec2(1.0, 1.0)).collect();
        assert_eq!(
            d.target(DWELL_S - 0.1, &moved),
            Some(s[0]),
            "holds the spot it chose"
        );
    }

    #[test]
    fn drifts_to_a_different_spot_after_the_dwell() {
        let s = spots();
        let mut d = Diorama::new(1);
        let mut prev = d.target(0.0, &s).unwrap();
        for i in 1..50 {
            let next = d.target(i as f64 * DWELL_S, &s).unwrap();
            assert_ne!(next, prev, "never the same spot twice in a row");
            assert!(s.contains(&next));
            prev = next;
        }
    }

    #[test]
    fn visits_more_than_two_spots() {
        let s = spots();
        let mut d = Diorama::new(9);
        let mut seen = std::collections::HashSet::new();
        for i in 0..40 {
            let p = d.target(i as f64 * DWELL_S, &s).unwrap();
            seen.insert((p.x as i32, p.y as i32));
        }
        assert!(seen.len() >= 4, "saw {seen:?}");
    }

    #[test]
    fn one_spot_stays_put() {
        let s = [vec2(4.0, 4.0)];
        let mut d = Diorama::new(3);
        for i in 0..5 {
            assert_eq!(d.target(i as f64 * DWELL_S, &s), Some(s[0]));
        }
    }

    #[test]
    fn a_drift_starts_and_ends_softly_and_then_holds_still() {
        let (from, to) = (vec2(10.0, 10.0), vec2(40.0, 26.0));
        let d = Drift::new(from, to, 100.0);
        assert_eq!(d.at(99.0), from);
        assert_eq!(d.at(100.0), from);
        let end = 100.0 + d.seconds();
        assert_eq!(d.at(end), to, "it arrives");
        assert_eq!(d.at(end + 500.0), to, "and stays");
        let speed = |t: f64| (d.at(t + 0.05) - d.at(t)).length() / 0.05;
        let middle = speed(100.0 + d.seconds() * 0.5);
        assert!(speed(100.0) < middle * 0.1, "no jerk at the start");
        assert!(speed(end - 0.05) < middle * 0.1, "or at the end");
        let mut last = 0.0;
        for i in 0..=100 {
            let gone = (d.at(100.0 + d.seconds() * f64::from(i) / 100.0) - from).length();
            assert!(gone >= last, "always onward");
            last = gone;
        }
    }

    #[test]
    fn a_drift_is_calm_and_leaves_time_to_look() {
        for far in [0.0, 0.5, 5.0, 30.0, 120.0, 300.0] {
            let d = Drift::new(Vec2::ZERO, vec2(far, 0.0), 0.0);
            assert!((LEAST_S..=MOST_S).contains(&d.seconds()), "{far} tiles");
        }
        const { assert!(MOST_S <= DWELL_S * 0.5) }
        let near = Drift::new(Vec2::ZERO, vec2(5.0, 0.0), 0.0);
        let far = Drift::new(Vec2::ZERO, vec2(30.0, 0.0), 0.0);
        assert!(near.seconds() < far.seconds());
    }

    #[test]
    fn the_view_goes_from_where_it_is_to_each_spot() {
        let s = spots();
        let mut d = Diorama::new(1);
        let here = vec2(7.0, 7.0);
        // The world's edge keeps the view a little inside the spot.
        let reach = |p: Vec2| p.max(vec2(2.0, 4.0));
        assert_eq!(d.view(0.0, &s, here, reach), here, "from where it is");
        assert_eq!(d.view(MOST_S, &s, here, reach), reach(s[0]));
        let left = d.view(DWELL_S, &s, reach(s[0]), reach);
        assert_eq!(left, reach(s[0]), "no jump when it sets off again");
        assert_ne!(d.view(DWELL_S + MOST_S, &s, left, reach), reach(s[0]));
        assert_eq!(Diorama::new(1).view(0.0, &[], here, reach), here);
    }

    #[test]
    fn same_seed_same_tour() {
        let s = spots();
        let (mut a, mut b) = (Diorama::new(5), Diorama::new(5));
        for i in 0..20 {
            let t = i as f64 * DWELL_S;
            assert_eq!(a.target(t, &s), b.target(t, &s));
        }
    }

    #[test]
    fn spots_that_shrink_never_index_out_of_range() {
        let s = spots();
        let mut d = Diorama::new(2);
        d.target(0.0, &s);
        d.target(DWELL_S, &s);
        let few = &s[..1];
        assert_eq!(d.target(2.0 * DWELL_S, few), Some(s[0]));
    }

    #[test]
    fn news_marks_show_what_is_waiting() {
        assert!(news_marks(0, false).is_empty());
        assert_eq!(news_marks(2, false), vec![NewsMark::Mail]);
        assert_eq!(news_marks(0, true), vec![NewsMark::Gift]);
        assert_eq!(news_marks(1, true), vec![NewsMark::Mail, NewsMark::Gift]);
    }
}
