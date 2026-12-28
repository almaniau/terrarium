//! Every sound is something handled: cloth, a book, leather, a creak, a pot.
//! It is slowed down or sped up, and no two takes are alike. No tones, no
//! tunes, and no chimes: those sound like every game made by a machine.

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
    Cricket,
    Fire,
    Wave,
    Wind,
}

impl Sound {
    pub fn group(self) -> Group {
        match self {
            Sound::Bird | Sound::Cricket | Sound::Fire | Sound::Wave | Sound::Wind => {
                Group::Ambience
            }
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
    }
}

/// How loud each sound is, so that none stands out.
fn trim(sound: Sound) -> f32 {
    match sound {
        Sound::Place | Sound::Dig => 0.64,
        Sound::Mark => 2.2,
        Sound::Coins => 3.0,
        Sound::Treasure => 0.61,
        Sound::Cart => 0.73,
        Sound::Page => 1.4,
        Sound::Chop => 0.34,
        Sound::Hammer => 0.46,
        Sound::Bird => 2.6,
        Sound::Cricket => 1.0,
        Sound::Fire => 5.0,
        Sound::Wave => 0.7,
        Sound::Wind => 0.9,
    }
}

/// One take of `sound`.
pub fn take(sound: Sound, d: &mut Dice) -> Vec<Grain> {
    use Clip::*;
    let mut out = match sound {
        Sound::Place => {
            let soft = d.between(0.05, 0.09);
            let books = [BookPlace1, BookPlace2, BookPlace3];
            vec![
                grain(d, &books, (0.72, 0.86), 0.5, 0.0, 3_200.0),
                grain(d, &[Cloth2, Cloth4], (0.9, 1.2), 0.13, soft, 2_600.0),
            ]
        }
        Sound::Mark => {
            let clips = [Leather, SmallLeather1];
            vec![grain(d, &clips, (1.25, 1.5), 0.42, 0.0, 2_800.0)]
        }
        Sound::Coins => {
            let purse = d.between(0.12, 0.2);
            vec![
                grain(d, &[Coins2], (0.72, 0.86), 0.2, 0.0, 4_800.0),
                grain(d, &[SmallLeather1], (0.8, 1.0), 0.2, purse, 2_500.0),
            ]
        }
        // A lid creaks, thuds back, and there it lies.
        Sound::Treasure => vec![
            grain(d, &[Creak1, Creak2], (0.7, 0.8), 0.2, 0.0, 3_000.0),
            grain(d, &[BookPlace2], (0.6, 0.6), 0.42, 0.85, 1_800.0),
            grain(d, &[Coins1], (0.66, 0.75), 0.24, 1.15, 4_600.0),
            grain(d, &[MetalPot], (0.8, 0.8), 0.1, 1.3, 2_200.0),
        ],
        Sound::Cart => {
            let (stops, sways) = (d.between(0.9, 1.1), d.between(1.7, 1.9));
            vec![
                grain(d, &[Creak2], (0.55, 0.65), 0.22, 0.0, 2_600.0),
                grain(d, &[Door], (0.8, 0.8), 0.34, stops, 1_700.0),
                grain(d, &[Creak3], (0.6, 0.7), 0.16, sways, 2_400.0),
                grain(d, &[BookPlace1], (0.6, 0.6), 0.3, 2.3, 1_500.0),
            ]
        }
        Sound::Page => {
            let clips = [BookFlip2, BookFlip3];
            vec![grain(d, &clips, (0.8, 0.95), 0.24, 0.0, 4_600.0)]
        }
        Sound::Chop => {
            let (level, hz) = (d.between(0.26, 0.5), d.between(2_200.0, 3_400.0));
            vec![grain(d, &[Clip::Chop], (0.66, 0.84), level, 0.0, hz)]
        }
        Sound::Hammer => {
            let level = d.between(0.2, 0.36);
            vec![
                grain(d, &[BookClose, BookPlace3], (1.7, 2.0), level, 0.0, 4_200.0),
                grain(d, &[MetalLatch], (0.85, 1.0), 0.05, 0.004, 4_200.0),
            ]
        }
        // The spade goes in, and the earth lands.
        Sound::Dig => {
            let (cuts, falls) = (d.between(0.26, 0.38), d.between(0.2, 0.34));
            let lands = d.between(0.5, 0.68);
            vec![
                grain(d, &[Cloth1, Cloth3], (0.8, 1.0), cuts, 0.0, 2_400.0),
                grain(d, &[Step1, Step2], (0.7, 0.9), falls, lands, 1_500.0),
            ]
        }
        // A creak, three times as fast.
        Sound::Bird => {
            let clip = [Creak1, Creak2, Creak3][d.below(3)];
            let (rate, level) = (d.between(2.6, 3.4), d.between(0.05, 0.15));
            let mut at = 0.0;
            let calls = 1 + d.below(3);
            let call = |i: usize| {
                let level = level * d.between(0.6, 1.0);
                let g = grain(d, &[clip], (rate * 0.94, rate * 1.08), level, at, 7_000.0);
                at += d.between(0.11, 0.3);
                Grain {
                    from: 0.02 + 0.05 * i as f32,
                    len: d.between(0.18, 0.34),
                    ..g
                }
            };
            (0..calls).map(call).collect()
        }
        Sound::Cricket => {
            let (rate, level) = (d.between(1.5, 1.7), d.between(0.2, 0.34));
            let chirps = 2 + d.below(3);
            let chirp = |i: usize| {
                let level = level * d.between(0.6, 1.0);
                let at = i as f32 * d.between(0.062, 0.07);
                Grain {
                    len: 0.07,
                    ..grain(d, &[BookFlip3], (rate, rate), level, at, 7_000.0)
                }
            };
            (0..chirps).map(chirp).collect()
        }
        Sound::Fire => {
            let (level, hz) = (d.between(0.02, 0.075), d.between(1_400.0, 3_600.0));
            let clips = [MetalClick, BookFlip2, BookOpen, SmallLeather2];
            let g = grain(d, &clips, (0.6, 1.5), level, 0.0, hz);
            vec![Grain {
                from: d.between(0.0, 0.03),
                len: d.between(0.03, 0.1),
                ..g
            }]
        }
        Sound::Wave => {
            let foam = d.between(0.7, 1.1);
            let (sea, wash) = ([Cloth1, Cloth3], [ClothBelt2]);
            vec![
                swell(grain(d, &sea, (0.17, 0.23), 0.5, 0.0, 1_000.0), 0.45),
                swell(grain(d, &wash, (0.2, 0.26), 0.1, foam, 2_200.0), 0.4),
            ]
        }
        Sound::Wind => {
            let leaves = d.between(0.4, 1.0);
            let (air, rustle) = ([Cloth4, Cloth3], [ClothBelt1, BookFlip1]);
            vec![
                swell(grain(d, &air, (0.2, 0.28), 0.34, 0.0, 1_100.0), 0.5),
                swell(grain(d, &rustle, (0.35, 0.5), 0.05, leaves, 2_600.0), 0.5),
            ]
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
pub(super) const ALL: [Sound; 14] = [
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
    Sound::Cricket,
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
                assert!((400.0..=7_500.0).contains(&g.hz), "{s:?} {g:?}");
                let whole = g.clip.samples().len() as f32 / super::super::clips::RATE as f32;
                assert!(g.from < whole, "{s:?} starts past the end of {:?}", g.clip);
            }
        }
    }

    #[test]
    fn what_the_world_does_by_itself_is_ambience() {
        for s in ALL {
            use Sound::*;
            let alone = matches!(s, Bird | Cricket | Fire | Wave | Wind);
            assert_eq!(s.group() == Group::Ambience, alone, "{s:?}");
        }
    }
}
