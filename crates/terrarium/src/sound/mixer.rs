//! Puts grains together into what goes to the speakers.

use super::hand::Grain;
use super::{Dice, Group};

/// Samples a second, for each ear.
pub const OUT_RATE: u32 = 44_100;

pub struct Mixer {}

impl Mixer {
    pub fn new(_dice: &mut Dice) -> Self {
        Self {}
    }

    pub fn play(&mut self, _grains: &[Grain], _group: Group, _vol: f32, _pan: f32, _delay: f32) {}

    /// How loud the two groups are, 0 to 1. It gets there without a click.
    pub fn volumes(&mut self, _ambience: f32, _effects: f32) {}

    /// Nothing left to hear.
    pub fn silent(&self) -> bool {
        true
    }

    /// The next stretch, left and right by turns.
    pub fn fill(&mut self, out: &mut [i16]) {
        out.fill(0);
    }
}

#[cfg(test)]
mod tests {
    use super::super::hand::{ALL, take};
    use super::super::{Shot, Sound};
    use super::*;

    fn mixer() -> Mixer {
        let mut m = Mixer::new(&mut Dice::new(1));
        m.volumes(1.0, 1.0);
        let mut out = vec![0; 2 * OUT_RATE as usize];
        m.fill(&mut out);
        m
    }

    fn hear(m: &mut Mixer, secs: f32) -> Vec<i16> {
        let mut out = vec![0; 2 * (secs * OUT_RATE as f32) as usize];
        for part in out.chunks_mut(1024) {
            m.fill(part);
        }
        out
    }

    fn play(m: &mut Mixer, s: Shot, dice: &mut Dice) {
        m.play(&take(s.sound, dice), s.sound.group(), s.vol, s.pan, s.delay);
    }

    fn shot(sound: Sound) -> Shot {
        Shot {
            sound,
            vol: 1.0,
            pan: 0.0,
            delay: 0.0,
        }
    }

    fn top(x: &[i16]) -> i32 {
        x.iter().map(|&v| i32::from(v).abs()).max().unwrap_or(0)
    }

    #[test]
    fn every_sound_is_heard_and_ends() {
        let mut dice = Dice::new(5);
        for s in ALL {
            let mut m = mixer();
            assert!(m.silent());
            play(&mut m, shot(s), &mut dice);
            assert!(!m.silent(), "{s:?}");
            let x = hear(&mut m, 9.0);
            assert!((60..26_000).contains(&top(&x)), "{s:?}: {}", top(&x));
            assert!(m.silent(), "{s:?} never ends");
            assert_eq!(top(&hear(&mut m, 0.1)), 0, "{s:?}");
        }
    }

    #[test]
    fn a_crowd_of_sounds_never_breaks_up() {
        let (mut m, mut dice) = (mixer(), Dice::new(9));
        for s in ALL.iter().cycle().take(140) {
            play(&mut m, shot(*s), &mut dice);
        }
        let x = hear(&mut m, 3.0);
        assert!(top(&x) < 32_000, "{}", top(&x));
    }

    #[test]
    fn a_sound_waits_its_time_and_comes_from_its_side() {
        let (mut m, mut dice) = (mixer(), Dice::new(2));
        let left = Shot {
            pan: -0.8,
            delay: 0.5,
            ..shot(Sound::Chop)
        };
        play(&mut m, left, &mut dice);
        assert_eq!(top(&hear(&mut m, 0.45)), 0);
        let x = hear(&mut m, 1.0);
        let ear = |i: usize| x.iter().skip(i).step_by(2).map(|&v| f64::from(v).powi(2));
        let (l, r): (f64, f64) = (ear(0).sum(), ear(1).sum());
        assert!(l > 3.0 * r && r > 0.0, "{l} {r}");
    }

    #[test]
    fn turned_down_it_fades_and_then_nothing_is_kept() {
        let (mut m, mut dice) = (mixer(), Dice::new(4));
        play(&mut m, shot(Sound::Wind), &mut dice);
        hear(&mut m, 0.8);
        m.volumes(0.0, 0.0);
        let x = hear(&mut m, 0.5);
        let steps = x.chunks_exact(2).map(|p| i32::from(p[0]));
        let jump = steps.clone().zip(steps.skip(1)).map(|(a, b)| (a - b).abs());
        assert!(jump.max().unwrap() < 3_000, "a click");
        assert_eq!(top(&x[x.len() - 200..]), 0);
        assert!(m.silent());
        play(&mut m, shot(Sound::Chop), &mut dice);
        assert!(m.silent(), "nothing starts while it is off");
    }

    #[test]
    fn each_group_has_its_own_volume() {
        let (mut m, mut dice) = (mixer(), Dice::new(4));
        m.volumes(0.0, 1.0);
        hear(&mut m, 1.0);
        play(&mut m, shot(Sound::Wave), &mut dice);
        assert!(m.silent());
        play(&mut m, shot(Sound::Place), &mut dice);
        assert!(top(&hear(&mut m, 0.5)) > 60);
    }
}
