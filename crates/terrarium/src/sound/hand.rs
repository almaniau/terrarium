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
        Group::Effects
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

/// One take of `sound`.
pub fn take(_sound: Sound, _dice: &mut Dice) -> Vec<Grain> {
    Vec::new()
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
