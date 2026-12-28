//! Every sound is something handled: cloth, a book, leather, wood. It is
//! slowed down and muffled until it is round and soft, or rings for a moment
//! like a little wooden bar, and no two takes are alike. Cheery, but with no
//! squeaks, no jingle, and no tunes: the dice pick the pitch.

use super::clips::Clip;
use super::{Dice, Group};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Place,
    Mark,
    Coins,
    Treasure,
    Cart,
    Page,
    Chop,
    Hammer,
    Dig,
    Bird,
    Fire,
    Wave,
    Wind,
}

impl Sound {
    pub fn group(self) -> Group {
        match self {
            Sound::Bird | Sound::Fire | Sound::Wave | Sound::Wind => Group::Ambience,
            _ => Group::Effects,
        }
    }
}

/// A piece of a recording: how fast, how loud, when (s), from where and for
/// how long (s of the recording), the highest pitch let through (Hz), and the
/// share of it that it swells for (none: it starts at once).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grain {
    pub clip: Clip,
    pub rate: f32,
    pub level: f32,
    pub at: f32,
    pub from: f32,
    pub len: f32,
    pub hz: f32,
    pub swell: Option<f32>,
    /// How much it rings at `hz` (1: not at all), and what `hz` has slid to
    /// by its end, as a factor.
    pub ring: f32,
    pub bend: f32,
}

/// To the end of the recording.
const ALL_OF_IT: f32 = 9.0;

/// One of `clips` at a speed, a level, a time, and up to a pitch.
fn grain(d: &mut Dice, clips: &[Clip], rate: (f32, f32), level: f32, at: f32, hz: f32) -> Grain {
    Grain {
        clip: clips[d.below(clips.len())],
        rate: d.between(rate.0, rate.1),
        level,
        at,
        from: 0.0,
        len: ALL_OF_IT,
        hz,
        swell: None,
        ring: 1.0,
        bend: 1.0,
    }
}

/// How loud each sound is, so that none stands out.
fn trim(sound: Sound) -> f32 {
    match sound {
        Sound::Place => 0.464,
        Sound::Mark => 0.400,
        Sound::Coins => 0.489,
        Sound::Treasure => 0.493,
        Sound::Cart => 0.336,
        Sound::Page => 1.696,
        Sound::Chop => 0.182,
        Sound::Hammer => 0.200,
        Sound::Dig => 0.450,
        Sound::Bird => 0.375,
        Sound::Fire => 2.587,
        Sound::Wave => 0.754,
        Sound::Wind => 0.566,
    }
}

/// Pitches that go together in any order (Hz), so that whatever is heard next
/// to each other sounds friendly. Which one comes is up to the dice: no tunes.
const NOTES: [f32; 9] = [
    392.0, 440.0, 523.0, 587.0, 659.0, 784.0, 880.0, 1_047.0, 1_175.0,
];

/// Some of `NOTES`.
type Notes = std::ops::Range<usize>;
const LOW: Notes = 0..3;
const MIDDLE: Notes = 2..6;
const HIGH: Notes = 5..9;

fn note(d: &mut Dice, of: Notes) -> f32 {
    NOTES[of.start + d.below(of.len())] * d.between(0.992, 1.008)
}

/// A tap that rings at `hz` for a moment. With `bend` it slides, like a bubble.
fn tok(d: &mut Dice, hz: f32, ring: f32, level: f32, at: f32, bend: f32) -> Grain {
    use Clip::*;
    Grain {
        len: 0.2,
        ring,
        bend,
        ..grain(d, &[BookPlace1, BookPlace3], (1.1, 1.3), level, at, hz)
    }
}

/// A little wooden bar that is struck: its own pitch, and the higher one that
/// wood has on top.
fn bar(d: &mut Dice, hz: f32, level: f32, at: f32) -> [Grain; 2] {
    let low = tok(d, hz, 24.0, level, at, 1.0);
    let top = (hz * 2.76).min(HIGHEST);
    [low, tok(d, top, 12.0, 0.3 * level, at, 1.0)]
}

/// The highest pitch any sound lets through (Hz). Above it things squeak.
const HIGHEST: f32 = 3_000.0;

/// One take of `sound`.
pub fn take(sound: Sound, d: &mut Dice) -> Vec<Grain> {
    use Clip::*;
    let mut out = match sound {
        // It is set down, and gives a little hop.
        Sound::Place => {
            let (a, b) = (note(d, MIDDLE), note(d, MIDDLE));
            let hop = d.between(0.085, 0.11);
            let mut all = vec![grain(
                d,
                &[BookPlace1, BookPlace2],
                (0.7, 0.8),
                0.4,
                0.0,
                1_300.0,
            )];
            all.extend(bar(d, a, 0.16, 0.005));
            all.extend(bar(d, b, 0.1, hop));
            all
        }
        // A bubble, on another pitch each time.
        Sound::Mark => {
            let hz = note(d, MIDDLE);
            vec![tok(d, hz, 12.0, 0.3, 0.0, 1.6)]
        }
        // Beads hop into a purse.
        Sound::Coins => {
            let (mut all, mut at) = (Vec::new(), 0.0);
            for i in 0..3 {
                let hz = note(d, HIGH);
                all.extend(bar(d, hz, 0.2 - 0.04 * i as f32, at));
                at += d.between(0.06, 0.09);
            }
            all.push(grain(d, &[SmallLeather1], (0.8, 0.95), 0.12, at, 1_800.0));
            all
        }
        // A lid goes up, and beads bounce about, closer and closer.
        Sound::Treasure => {
            let mut all = vec![
                grain(d, &[Cloth2, Cloth4], (0.8, 0.95), 0.18, 0.0, 2_200.0),
                grain(d, &[BookPlace2], (0.7, 0.75), 0.3, 0.3, 1_200.0),
            ];
            let (mut at, mut gap) = (0.42, d.between(0.17, 0.2));
            for i in 0..8 {
                let hz = note(d, 3..9);
                all.extend(bar(d, hz, 0.2 - 0.015 * i as f32, at));
                at += gap;
                gap *= d.between(0.8, 0.88);
            }
            all
        }
        // Hooves at a trot that slow down and stop, and a hop of the load.
        Sound::Cart => {
            let (mut all, mut at, mut gap) = (Vec::new(), 0.0, d.between(0.13, 0.15));
            for i in 0..8 {
                let hz = [523.0, 659.0][i % 2] * d.between(0.98, 1.02);
                all.push(tok(d, hz, 10.0, 0.24 - 0.012 * i as f32, at, 1.0));
                at += gap;
                gap *= 1.1;
            }
            let hz = note(d, MIDDLE);
            all.push(grain(d, &[Leather], (0.8, 0.9), 0.2, at + 0.05, 1_300.0));
            all.extend(bar(d, hz, 0.16, at + 0.12));
            all
        }
        Sound::Page => {
            let clips = [BookFlip2, BookFlip3];
            vec![grain(d, &clips, (0.8, 0.95), 0.24, 0.0, 2_800.0)]
        }
        // The axe bites, and a chip hops away.
        Sound::Chop => {
            let level = d.between(0.3, 0.42);
            let (hz, chip) = (note(d, LOW), note(d, HIGH));
            let hops = d.between(0.1, 0.15);
            vec![
                grain(d, &[Clip::Chop], (0.7, 0.8), 0.7 * level, 0.0, 1_600.0),
                tok(d, hz, 12.0, 0.7 * level, 0.0, 1.0),
                tok(d, chip, 9.0, 0.14 * level, hops, 1.0),
            ]
        }
        Sound::Hammer => {
            let (hz, level) = (note(d, 4..7), d.between(0.2, 0.28));
            bar(d, hz, level, 0.0).to_vec()
        }
        // The spade goes in, and the earth plops down.
        Sound::Dig => {
            let (cuts, falls) = (d.between(0.2, 0.28), d.between(0.24, 0.34));
            let (lands, hz) = (d.between(0.4, 0.5), note(d, LOW));
            vec![
                grain(d, &[Cloth1, Cloth3], (0.8, 0.95), cuts, 0.0, 1_900.0),
                grain(d, &[Step1, Step2], (0.7, 0.85), falls, lands, 1_100.0),
                tok(d, hz, 8.0, 0.4 * falls, lands, 0.7),
            ]
        }
        // Two to four quick pips, each sliding up a little.
        Sound::Bird => {
            let (hz, level) = (d.between(1_250.0, 1_750.0), d.between(0.1, 0.2));
            let (mut all, mut at) = (Vec::new(), 0.0);
            for _ in 0..2 + d.below(3) {
                let (hz, bend) = (hz * d.between(0.9, 1.12), d.between(1.15, 1.4));
                all.push(tok(d, hz, 16.0, level, at, bend));
                at += d.between(0.09, 0.16);
            }
            all
        }
        // A soft pop in the embers, now and then a round one.
        Sound::Fire => {
            let level = d.between(0.03, 0.08);
            if d.roll() < 0.2 {
                let hz = note(d, MIDDLE);
                vec![tok(d, hz, 6.0, 0.25 * level, 0.0, 1.2)]
            } else {
                let hz = d.between(800.0, 2_200.0);
                let clips = [BookFlip2, BookOpen, SmallLeather2];
                let g = grain(d, &clips, (0.7, 1.2), level, 0.0, hz);
                vec![Grain {
                    from: d.between(0.0, 0.03),
                    len: d.between(0.03, 0.08),
                    ..g
                }]
            }
        }
        Sound::Wave => {
            let foam = d.between(0.6, 0.9);
            let (sea, wash) = ([Cloth1, Cloth3], [Cloth4, Cloth2]);
            vec![
                swell(grain(d, &sea, (0.2, 0.26), 0.4, 0.0, 900.0), 0.4),
                swell(grain(d, &wash, (0.22, 0.28), 0.2, foam, 2_000.0), 0.35),
            ]
        }
        Sound::Wind => {
            let hz = d.between(800.0, 1_200.0);
            vec![swell(
                grain(d, &[Cloth4, Cloth3], (0.2, 0.26), 0.34, 0.0, hz),
                0.5,
            )]
        }
    };
    for g in &mut out {
        g.level *= trim(sound);
    }
    out
}

fn swell(g: Grain, share: f32) -> Grain {
    Grain {
        swell: Some(share),
        ..g
    }
}

#[cfg(test)]
pub(super) const ALL: [Sound; 13] = [
    Sound::Place,
    Sound::Mark,
    Sound::Coins,
    Sound::Treasure,
    Sound::Cart,
    Sound::Page,
    Sound::Chop,
    Sound::Hammer,
    Sound::Dig,
    Sound::Bird,
    Sound::Fire,
    Sound::Wave,
    Sound::Wind,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_take_is_a_little_different() {
        for s in ALL {
            let mut dice = Dice::new(7);
            let takes: Vec<_> = (0..12).map(|_| take(s, &mut dice)).collect();
            for (i, t) in takes.iter().enumerate() {
                assert!(!t.is_empty(), "{s:?}");
                assert!(!takes[..i].contains(t), "{s:?} repeats itself");
            }
        }
    }

    #[test]
    fn grains_are_playable() {
        let mut dice = Dice::new(3);
        for s in ALL {
            for g in (0..200).flat_map(|_| take(s, &mut dice)) {
                assert!((0.1..=4.0).contains(&g.rate), "{s:?} {g:?}");
                assert!(g.level > 0.0 && g.level < 1.0, "{s:?} {g:?}");
                assert!(g.at >= 0.0 && g.from >= 0.0 && g.len > 0.0, "{s:?} {g:?}");
                assert!((250.0..=HIGHEST).contains(&g.hz), "{s:?} {g:?}");
                let whole = g.clip.samples().len() as f32 / super::super::clips::RATE as f32;
                assert!(g.from < whole, "{s:?} starts past the end of {:?}", g.clip);
            }
        }
    }

    #[test]
    fn what_the_world_does_by_itself_is_ambience() {
        for s in ALL {
            use Sound::*;
            let alone = matches!(s, Bird | Fire | Wave | Wind);
            assert_eq!(s.group() == Group::Ambience, alone, "{s:?}");
        }
    }
}
