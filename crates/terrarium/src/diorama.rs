//! The desktop view: a camera that drifts between the interesting spots of
//! the world on its own, and the small signs that say something is
//! waiting for you.

use macroquad::prelude::Vec2;
use terrarium_core::rng::SplitMix64;

/// Seconds the view stays on one spot before drifting to the next.
pub const DWELL_S: f64 = 40.0;
/// Glide rate toward the spot, per second: slow enough to feel calm.
pub const GLIDE_RATE: f32 = 0.25;

pub struct Diorama {
    target: Option<Vec2>,
    chosen_at: f64,
    last: Option<usize>,
    rng: SplitMix64,
}

impl Diorama {
    pub fn new(seed: u64) -> Self {
        Self {
            target: None,
            chosen_at: 0.0,
            last: None,
            rng: SplitMix64::new(seed),
        }
    }

    /// The spot to look at now. The first spot (the camp) comes first;
    /// after `DWELL_S` a different spot is picked from `spots`.
    pub fn target(&mut self, now: f64, spots: &[Vec2]) -> Option<Vec2> {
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
