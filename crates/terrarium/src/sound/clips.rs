//! Recordings of handled objects by Kenney (kenney.nl, CC0), trimmed, as loud
//! as each other, one channel, 16 bits.

use std::sync::LazyLock;

pub const RATE: u32 = 22_050;

macro_rules! clips {
    ($($name:ident = $file:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Clip { $($name),* }

        impl Clip {
            #[cfg(test)]
            pub const ALL: &[Clip] = &[$(Clip::$name),*];

            fn file(self) -> &'static [u8] {
                match self {
                    $(Clip::$name => include_bytes!(concat!("../../../../assets/sound/", $file, ".wav"))),*
                }
            }
        }

        static SAMPLES: LazyLock<Vec<Vec<f32>>> =
            LazyLock::new(|| vec![$(samples(Clip::$name.file())),*]);
    };
}

clips! {
    BookClose = "book_close", BookFlip1 = "book_flip1", BookFlip2 = "book_flip2",
    BookFlip3 = "book_flip3", BookOpen = "book_open", BookPlace1 = "book_place1",
    BookPlace2 = "book_place2", BookPlace3 = "book_place3", Chop = "chop",
    Cloth1 = "cloth1", Cloth2 = "cloth2", Cloth3 = "cloth3", Cloth4 = "cloth4",
    ClothBelt1 = "cloth_belt", ClothBelt2 = "cloth_belt2", Creak1 = "creak1",
    Creak2 = "creak2", Creak3 = "creak3", Door = "door_close4", Leather = "drop_leather",
    Step1 = "footstep04", Step2 = "footstep07", Coins1 = "handle_coins",
    Coins2 = "handle_coins2", SmallLeather1 = "handle_small_leather",
    SmallLeather2 = "handle_small_leather2", MetalClick = "metal_click",
    MetalLatch = "metal_latch", MetalPot = "metal_pot2",
}

const HEADER: usize = 44;

fn samples(file: &[u8]) -> Vec<f32> {
    let one = |b: &[u8; 2]| f32::from(i16::from_le_bytes(*b)) / 32_768.0;
    file[HEADER..].as_chunks::<2>().0.iter().map(one).collect()
}

impl Clip {
    pub fn samples(self) -> &'static [f32] {
        &SAMPLES[self as usize]
    }
}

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
