//! What the player and the town do is struck: it starts right at the moment a
//! thing hits, with a small crisp edge, and dies at once, in no room at all.
//! Every piece is still cut out of a recording of something handled.

use std::f32::consts::{PI, TAU};

use super::clips::{Clip, RATE};
use super::mixer::OUT_RATE;

const SECOND: f32 = OUT_RATE as f32;
/// A pitch that slides moves on after this many samples, and is there after
/// this long (s).
const SLIDE: usize = 32;
const SLID: f32 = 0.06;
/// A cut starts this long before the hit (s), and ends this softly (s).
const LEAD: f32 = 0.001;
const END: f32 = 0.003;
/// What sets a bar ringing is this short (s), and it rings for this long (s).
const BLOW: f32 = 0.003;
const RINGS: f32 = 0.16;
/// The edge of a hit (s).
const EDGE: f32 = 0.010;
/// The higher pitch that wood has on top, and the highest it may be (Hz).
const TOP: f32 = 2.76;
const HIGHEST: f32 = 3_000.0;

/// What is made of the recording.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// The hit sets a little bar ringing at `hz`. With `bend` the pitch
    /// slides, like a bubble. `top` is how much of the higher one there is.
    Knock {
        hz: f32,
        ring: f32,
        bend: f32,
        top: f32,
    },
    /// Only the first moment, between two pitches: gone before it can ring.
    Edge { low: f32, high: f32 },
    /// The hit itself at a speed, up to `hz`, for `secs`.
    Body { rate: f32, hz: f32, secs: f32 },
    /// A stroke of cloth or paper from `from` (s) on, that swells and goes.
    Brush {
        rate: f32,
        hz: f32,
        secs: f32,
        from: f32,
    },
}

/// A piece of a struck sound: when (s), and how loud.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub kind: Kind,
    pub clip: Clip,
    pub level: f32,
    pub at: f32,
}

/// Where in the recording the thing really hits (s).
fn lands(clip: Clip) -> f32 {
    use Clip::*;
    match clip {
        BookPlace1 => 0.048,
        BookPlace2 => 0.063,
        BookPlace3 => 0.030,
        Chop => 0.007,
        Leather => 0.104,
        Step1 => 0.078,
        Step2 => 0.005,
        SmallLeather1 => 0.064,
        SmallLeather2 => 0.074,
        _ => 0.0,
    }
}

impl Hit {
    /// What it sounds like, at `OUT_RATE`.
    pub fn sound(&self) -> Vec<f32> {
        let mut x = match self.kind {
            Kind::Knock {
                hz,
                ring,
                bend,
                top,
            } => {
                let mut x = self.cut(1.2, BLOW);
                let n = x.len() as f32;
                for (i, v) in x.iter_mut().enumerate() {
                    *v *= 0.5 + 0.5 * (PI * i as f32 / n).cos();
                }
                x.resize(samples(RINGS), 0.0);
                let wood = pass(&x, (hz * TOP).min(HIGHEST), 8.0, 1.0, Side::Low);
                let mut x = pass(&x, hz, ring, bend, Side::Low);
                let (low, high) = (1.0 / most(&x), top / most(&wood));
                for (v, w) in x.iter_mut().zip(&wood) {
                    *v = *v * low + w * high;
                }
                dies(&mut x, 0.0005, 0.05);
                x
            }
            Kind::Edge { low, high } => {
                let x = pass(&self.cut(1.0, EDGE), low, 0.7, 1.0, Side::High);
                let mut x = pass(&x, high, 0.7, 1.0, Side::Low);
                dies(&mut x, 0.0004, 0.0025);
                x
            }
            Kind::Body { rate, hz, secs } => {
                let mut x = pass(&self.cut(rate, secs), hz, 0.75, 1.0, Side::Low);
                dies(&mut x, 0.0008, secs / 3.0);
                x
            }
            Kind::Brush {
                rate,
                hz,
                secs,
                from,
            } => {
                let x = pass(&self.from(from, rate, secs), 350.0, 0.7, 1.0, Side::High);
                let mut x = pass(&x, hz, 0.7, 1.0, Side::Low);
                let n = x.len() as f32;
                for (i, v) in x.iter_mut().enumerate() {
                    *v *= (0.5 - 0.5 * (TAU * i as f32 / n).cos()).powf(0.6);
                }
                x
            }
        };
        let level = self.level / most(&x);
        x.iter_mut().for_each(|v| *v *= level);
        x
    }

    /// `secs` of the recording from the hit on.
    fn cut(&self, rate: f32, secs: f32) -> Vec<f32> {
        self.from((lands(self.clip) - LEAD).max(0.0), rate, secs)
    }

    fn from(&self, from: f32, rate: f32, secs: f32) -> Vec<f32> {
        let clip = self.clip.samples();
        let sample = |i: usize| clip.get(i).copied().unwrap_or(0.0);
        let (from, step) = (from * RATE as f32, rate * RATE as f32 / SECOND);
        let one = |i: usize| {
            let at = from + i as f32 * step;
            let (i, part) = (at as usize, at.fract());
            sample(i) * (1.0 - part) + sample(i + 1) * part
        };
        (0..samples(secs)).map(one).collect()
    }
}

fn samples(secs: f32) -> usize {
    (secs * SECOND) as usize
}

fn most(x: &[f32]) -> f32 {
    x.iter().fold(1e-9, |a, v| a.max(v.abs()))
}

/// There after `up` (s), and then less and less, by `down` (s).
fn dies(x: &mut [f32], up: f32, down: f32) {
    let n = x.len();
    for (i, v) in x.iter_mut().enumerate() {
        let t = i as f32 / SECOND;
        let end = (n - i) as f32 / SECOND / END;
        *v *= (t / up).min(end).min(1.0) * (-t / down).exp();
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Low,
    High,
}

/// Lets through what is lower, or higher, than `hz`, and rings there.
fn pass(x: &[f32], hz: f32, ring: f32, bend: f32, side: Side) -> Vec<f32> {
    let sign = if side == Side::Low { 1.0 } else { -1.0 };
    let (mut b, mut a) = (0.0, [0.0; 2]);
    let (mut was, mut out) = ([0.0f32; 2], [0.0f32; 2]);
    let next = |(i, &v): (usize, &f32)| {
        if i == 0 || bend != 1.0 && i.is_multiple_of(SLIDE) {
            let gone = (i as f32 / SECOND / SLID).min(1.0);
            let (sin, cos) = (TAU * hz * bend.powf(gone) / SECOND).sin_cos();
            let alpha = sin / (2.0 * ring);
            let whole = 1.0 + alpha;
            b = (1.0 - sign * cos) / 2.0 / whole;
            a = [-2.0 * cos / whole, (1.0 - alpha) / whole];
        }
        let y = b * (v + sign * 2.0 * was[0] + was[1]) - a[0] * out[0] - a[1] * out[1];
        (was, out) = ([v, was[0]], [y, out[0]]);
        y
    };
    x.iter().enumerate().map(next).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(kind: Kind) -> Hit {
        Hit {
            kind,
            clip: Clip::BookPlace3,
            level: 0.5,
            at: 0.0,
        }
    }

    #[test]
    fn every_piece_is_as_loud_as_asked_and_ends_without_a_click() {
        let all = [
            Kind::Knock {
                hz: 523.0,
                ring: 20.0,
                bend: 1.6,
                top: 0.25,
            },
            Kind::Edge {
                low: 1_800.0,
                high: 5_200.0,
            },
            Kind::Body {
                rate: 0.9,
                hz: 1_100.0,
                secs: 0.07,
            },
            Kind::Brush {
                rate: 1.1,
                hz: 2_600.0,
                secs: 0.09,
                from: 0.0,
            },
        ];
        for kind in all {
            let x = hit(kind).sound();
            assert!((most(&x) - 0.5).abs() < 1e-3, "{kind:?}");
            let ends = x[0].abs().max(x[x.len() - 1].abs());
            assert!(ends < 0.01, "{kind:?} clicks: {ends}");
        }
    }

    #[test]
    fn a_hit_is_where_the_recording_is_loudest_soon_after() {
        use Clip::*;
        for clip in [BookPlace1, BookPlace2, BookPlace3, Chop, Leather, Step1] {
            let x = clip.samples();
            let at = (lands(clip) * RATE as f32) as usize;
            let power = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32;
            let (before, after) = (power(&x[at.saturating_sub(88)..at]), power(&x[at..at + 88]));
            assert!(after > 2.0 * before, "{clip:?}: {before} {after}");
        }
    }
}
