//! Recordings of handled objects by Kenney (kenney.nl, CC0), trimmed, as loud
//! as each other, one channel, 16 bits.

use std::f32::consts::TAU;
use std::sync::LazyLock;

use super::Dice;

pub const RATE: u32 = 22_050;
/// How much moving air there is to cut from (s).
pub const AIR_SECS: f32 = 14.0;

macro_rules! clips {
    ($($name:ident = $file:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Clip { $($name,)* Air }

        impl Clip {
            #[cfg(test)]
            pub const ALL: &[Clip] = &[$(Clip::$name),*];

            fn file(self) -> &'static [u8] {
                match self {
                    $(Clip::$name => include_bytes!(concat!("../../../../assets/sound/", $file, ".wav")),)*
                    Clip::Air => &[],
                }
            }
        }

        static SAMPLES: LazyLock<Vec<Vec<f32>>> =
            LazyLock::new(|| vec![$(samples(Clip::$name.file())),*]);
    };
}

clips! {
BookFlip2 = "book_flip2",
BookFlip3 = "book_flip3", BookOpen = "book_open", BookPlace1 = "book_place1",
BookPlace2 = "book_place2", BookPlace3 = "book_place3", Chop = "chop",
Cloth1 = "cloth1", Cloth2 = "cloth2", Cloth3 = "cloth3", Cloth4 = "cloth4",
Leather = "drop_leather",
Step1 = "footstep04", Step2 = "footstep07", SmallLeather1 = "handle_small_leather",
SmallLeather2 = "handle_small_leather2", }

const HEADER: usize = 44;

fn samples(file: &[u8]) -> Vec<f32> {
    let one = |b: &[u8; 2]| f32::from(i16::from_le_bytes(*b)) / 32_768.0;
    file[HEADER..].as_chunks::<2>().0.iter().map(one).collect()
}

impl Clip {
    pub fn samples(self) -> &'static [f32] {
        match self {
            Clip::Air => &AIR,
            _ => &SAMPLES[self as usize],
        }
    }
}

/// Moving air, even all through: hundreds of short strokes of cloth, one into
/// the other and all as loud, so that no single one can be told apart. Slowed
/// down strokes would roll like thunder.
static AIR: LazyLock<Vec<f32>> = LazyLock::new(|| {
    const STROKE: usize = RATE as usize / 20;
    const LAYERS: usize = 36;
    let cloth = [Clip::Cloth1, Clip::Cloth2, Clip::Cloth3, Clip::Cloth4];
    let all = (AIR_SECS * RATE as f32) as usize;
    let mut out = vec![0.0; all + STROKE];
    let mut dice = Dice::new(77);
    let open = |i: usize| 0.5 - 0.5 * (TAU * i as f32 / STROKE as f32).cos();
    let open: Vec<f32> = (0..STROKE).map(open).collect();
    for at in (0..all).step_by(STROKE / LAYERS) {
        let clip = cloth[dice.below(cloth.len())].samples();
        let from = dice.below(clip.len() - STROKE);
        let stroke = &clip[from..from + STROKE];
        let loud = (stroke.iter().map(|v| v * v).sum::<f32>() / STROKE as f32).sqrt();
        let sign = if dice.roll() < 0.5 { -1.0 } else { 1.0 };
        for (i, v) in stroke.iter().enumerate() {
            out[at + i] += sign * v * open[i] / loud.max(0.01);
        }
    }
    out.drain(..STROKE);
    let loud = (out.iter().map(|v| v * v).sum::<f32>() / out.len() as f32).sqrt();
    out.iter_mut().for_each(|v| *v *= 0.25 / loud);
    out
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_recording_is_plain_and_as_loud_as_the_others() {
        for &c in Clip::ALL {
            let f = c.file();
            assert_eq!((&f[..4], &f[8..12]), (&b"RIFF"[..], &b"WAVE"[..]), "{c:?}");
            let word = |i: usize| u32::from_le_bytes(f[i..i + 4].try_into().unwrap());
            assert_eq!(
                (word(20), word(24)),
                (0x0001_0001, RATE),
                "{c:?}: one channel"
            );
            assert_eq!(word(40) as usize, f.len() - HEADER, "{c:?}");
            let top = c.samples().iter().fold(0.0f32, |a, s| a.max(s.abs()));
            assert!((0.95..=1.0).contains(&top), "{c:?}: {top}");
        }
    }
}
