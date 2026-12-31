//! What the town sounds like: handled objects, never tones (see `hand`), at
//! a pace the ear can rest in (see `scene`), mixed here without a library.

pub mod around;
mod clips;
mod hand;
mod mixer;
pub mod music;
mod qoa;
pub mod scene;
mod speaker;
mod struck;

pub use hand::Sound;
pub use speaker::Speaker;

/// Which volume a sound goes by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// What the world does by itself.
    Ambience,
    /// People at work, and what the player does.
    Effects,
}

/// A sound to play: how loud (1 as it was made), how far to the left (-1) or
/// right (1), and in how many seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub sound: Sound,
    pub vol: f32,
    pub pan: f32,
    pub delay: f32,
}

/// Chance for the ear only: it never touches the world.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// From 0 up to 1.
    pub fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn between(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.roll()
    }

    /// Below `n`, which is not 0.
    pub fn below(&mut self, n: usize) -> usize {
        ((self.roll() * n as f32) as usize).min(n - 1)
    }
}
