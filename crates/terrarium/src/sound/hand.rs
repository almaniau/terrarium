//! Every sound is something handled: cloth, a book, leather, wood. It is
//! slowed down and muffled until it is round and soft, and no two takes are
//! alike. No squeaks and no jingle, and no tunes or chimes either: those
//! sound like every game made by a machine.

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
    Fire,
    Wave,
    Wind,
}

impl Sound {
    pub fn group(self) -> Group {
        match self {
            Sound::Fire | Sound::Wave | Sound::Wind => Group::Ambience,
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
        Sound::Place => 0.43,
        Sound::Mark => 0.29,
        Sound::Coins => 0.67,
        Sound::Treasure => 0.58,
        Sound::Cart => 0.28,
        Sound::Page => 1.45,
        Sound::Chop => 0.35,
        Sound::Hammer => 0.20,
        Sound::Dig => 0.60,
        Sound::Fire => 3.09,
        Sound::Wave => 0.92,
        Sound::Wind => 0.82,
    }
}

/// A tap on wood that rings for a moment at about `hz`: round and soft, the
/// way things sound in a toy town. With `bend` it slides, like a bubble.
fn tok(d: &mut Dice, hz: (f32, f32), level: f32, at: f32, bend: f32) -> Grain {
    use Clip::*;
    let hz = d.between(hz.0, hz.1);
    Grain {
        len: 0.16,
        ring: 9.0,
        bend,
        ..grain(d, &[BookPlace1, BookPlace3], (1.1, 1.3), level, at, hz)
    }
}

/// One take of `sound`. Nothing in it is higher than `HIGHEST`: what squeaks,
/// creaks, or jingles is no company for a whole day.
pub fn take(sound: Sound, d: &mut Dice) -> Vec<Grain> {
    use Clip::*;
    let mut out = match sound {
        // It is set down, and the wood says so.
        Sound::Place => vec![
            grain(
                d,
                &[BookPlace1, BookPlace2],
                (0.62, 0.74),
                0.5,
                0.0,
                1_100.0,
            ),
            tok(d, (330.0, 400.0), 0.2, 0.01, 1.0),
        ],
        // A bubble.
        Sound::Mark => vec![tok(d, (430.0, 520.0), 0.3, 0.0, 1.7)],
        // Two beads into a purse.
        Sound::Coins => {
            let next = d.between(0.08, 0.12);
            vec![
                tok(d, (760.0, 900.0), 0.24, 0.0, 1.0),
                tok(d, (760.0, 900.0), 0.17, next, 1.0),
                grain(d, &[SmallLeather1], (0.7, 0.85), 0.14, next + 0.08, 1_300.0),
            ]
        }
        // Cloth is lifted, a lid thuds back, and there it lies.
        Sound::Treasure => {
            let mut all = vec![
                grain(d, &[Cloth2, Cloth4], (0.6, 0.75), 0.2, 0.0, 1_500.0),
                grain(d, &[BookPlace2], (0.55, 0.6), 0.42, 0.45, 1_000.0),
            ];
            let mut at = 0.75;
            for _ in 0..4 {
                all.push(tok(d, (560.0, 940.0), 0.2, at, 1.0));
                at += d.between(0.09, 0.17);
            }
            all
        }
        // Hooves that slow down and stop, and a sack that settles.
        Sound::Cart => {
            let (mut all, mut at, mut gap) = (Vec::new(), 0.0, d.between(0.2, 0.23));
            for i in 0..6 {
                let hz = if i % 2 == 0 { 390.0 } else { 480.0 };
                all.push(tok(d, (hz, hz * 1.06), 0.24 - 0.02 * i as f32, at, 1.0));
                at += gap;
                gap *= 1.13;
            }
            all.push(grain(d, &[Leather], (0.6, 0.7), 0.3, at + 0.15, 900.0));
            all
        }
        Sound::Page => {
            let clips = [BookFlip2, BookFlip3];
            vec![grain(d, &clips, (0.62, 0.74), 0.24, 0.0, 2_000.0)]
        }
        Sound::Chop => {
            let level = d.between(0.3, 0.42);
            vec![
                grain(d, &[Clip::Chop], (0.55, 0.66), level, 0.0, 1_100.0),
                tok(d, (290.0, 340.0), 0.5 * level, 0.0, 1.0),
            ]
        }
        Sound::Hammer => {
            let level = d.between(0.2, 0.3);
            vec![tok(d, (560.0, 640.0), level, 0.0, 1.0)]
        }
        // The spade goes in, and the earth lands.
        Sound::Dig => {
            let (cuts, falls) = (d.between(0.26, 0.36), d.between(0.24, 0.34));
            let lands = d.between(0.5, 0.64);
            vec![
                grain(d, &[Cloth1, Cloth3], (0.6, 0.75), cuts, 0.0, 1_300.0),
                grain(d, &[Step1, Step2], (0.55, 0.7), falls, lands, 800.0),
            ]
        }
        // A soft pop in the embers.
        Sound::Fire => {
            let (level, hz) = (d.between(0.03, 0.08), d.between(500.0, 1_300.0));
            let clips = [BookFlip2, BookOpen, SmallLeather2];
            let g = grain(d, &clips, (0.5, 0.9), level, 0.0, hz);
            vec![Grain {
                from: d.between(0.0, 0.03),
                len: d.between(0.03, 0.08),
                ..g
            }]
        }
        Sound::Wave => {
            let foam = d.between(0.7, 1.1);
            let (sea, wash) = ([Cloth1, Cloth3], [Cloth4, Cloth2]);
            vec![
                swell(grain(d, &sea, (0.14, 0.19), 0.5, 0.0, 620.0), 0.45),
                swell(grain(d, &wash, (0.16, 0.2), 0.12, foam, 1_100.0), 0.4),
            ]
        }
        Sound::Wind => {
            let hz = d.between(420.0, 640.0);
            vec![swell(
                grain(d, &[Cloth4, Cloth3], (0.13, 0.18), 0.34, 0.0, hz),
                0.5,
            )]
        }
    };
    for g in &mut out {
        g.level *= trim(sound);
    }
    out
}

/// The highest pitch any sound lets through (Hz).
#[cfg(test)]
const HIGHEST: f32 = 2_000.0;

fn swell(g: Grain, share: f32) -> Grain {
    Grain {
        swell: Some(share),
        ..g
    }
}

#[cfg(test)]
pub(super) const ALL: [Sound; 12] = [
    Sound::Place,
    Sound::Mark,
    Sound::Coins,
    Sound::Treasure,
    Sound::Cart,
    Sound::Page,
    Sound::Chop,
    Sound::Hammer,
    Sound::Dig,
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
            let alone = matches!(s, Fire | Wave | Wind);
            assert_eq!(s.group() == Group::Ambience, alone, "{s:?}");
        }
    }
}
