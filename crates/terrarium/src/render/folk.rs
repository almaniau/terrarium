//! Villagers in the world, drawn with the hand-placed looks from the look
//! book. Each villager's parts (head open and blinking, body with each walk
//! frame) are baked once into a shared sprite sheet, then drawn from one
//! texture. Poses are pure functions of id and time, so every villager
//! blinks and breathes on their own rhythm.

use macroquad::prelude::*;

use crate::art::anim;
use crate::art::book::{self, Book, HEAD_ROWS, HEIGHT, Pose, Variant, WIDTH};
use crate::art::sheet::Sheet;

/// Art pixels per world tile: a villager is a little over a tile tall.
pub const ART_PER_TILE: f32 = 16.0;
/// Where the feet stand, in tiles below the villager's center.
pub const FEET: f32 = 0.35;
/// Rows in the lower part: the body and a walk frame of legs.
pub const LOWER_ROWS: i32 = HEIGHT - HEAD_ROWS;
const SHEET_SIZE: i32 = 1024;

/// One baked piece of a villager.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Head { blink: bool },
    Lower { leg: u8 },
}

/// How a villager stands this frame: a pure function of who they are,
/// whether they walk, and the time.
pub fn pose(id: u32, moving: bool, t: f64) -> Pose {
    let _ = (id, moving, t);
    todo!()
}

pub struct Folk {
    book: Book,
    sheet: Sheet<(Variant, Part)>,
    texture: Option<Texture2D>,
}

impl Folk {
    pub fn new() -> Self {
        todo!()
    }

    /// The variant a villager wears.
    pub fn variant(&self, personality: &str, id: u32) -> Variant {
        let _ = (personality, id, &self.book);
        todo!()
    }

    /// Bakes every part of `v` onto the sheet; false when the sheet is full
    /// (the villager then draws as a dot).
    pub fn prepare(&mut self, v: Variant) -> bool {
        let _ = (v, &mut self.sheet);
        todo!()
    }

    /// Parts on the sheet.
    pub fn baked(&self) -> usize {
        todo!()
    }

    /// Sends newly baked parts to the GPU.
    pub fn upload(&mut self) {
        let _ = &mut self.texture;
        todo!()
    }

    /// Draws a villager with feet at screen point `feet`, `unit` screen
    /// pixels per art pixel. Asleep, they lie on their side.
    pub fn draw(&self, v: Variant, pose: Pose, feet: Vec2, unit: f32, asleep: bool) {
        let _ = (v, pose, feet, unit, asleep, WIDTH, anim::WALK_FPS);
        todo!()
    }
}

impl Default for Folk {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples(id: u32, moving: bool, secs: f64) -> Vec<Pose> {
        (0..(secs * 50.0) as u32)
            .map(|i| pose(id, moving, f64::from(i) * 0.02))
            .collect()
    }

    #[test]
    fn walkers_stride_and_idlers_stand() {
        let walk = samples(3, true, 1.0);
        assert!(walk.iter().any(|p| p.leg == 1) && walk.iter().any(|p| p.leg == 2));
        assert!(samples(3, false, 4.0).iter().all(|p| p.leg == 0));
    }

    #[test]
    fn idlers_breathe() {
        let idle = samples(5, false, 6.0);
        assert!(idle.iter().any(|p| p.breath == 0) && idle.iter().any(|p| p.breath == 1));
        assert!(
            samples(5, true, 2.0).iter().all(|p| p.breath == 0),
            "no breath mid-stride"
        );
    }

    #[test]
    fn blinks_are_brief_and_not_in_unison() {
        let a = samples(1, false, 20.0);
        let b = samples(2, false, 20.0);
        let blinking = a.iter().filter(|p| p.blink).count();
        assert!(blinking > 0, "never blinks");
        assert!(
            blinking * 10 < a.len(),
            "blinks {blinking} of {} frames",
            a.len()
        );
        let apart = a.iter().zip(&b).filter(|(x, y)| x.blink != y.blink).count();
        assert!(apart > 0, "two villagers blink in perfect unison");
    }

    #[test]
    fn a_variant_is_baked_once() {
        let mut f = Folk::new();
        let v = f.variant("gentle", 9);
        assert!(f.prepare(v));
        let n = f.baked();
        assert_eq!(n, 5, "two heads and three walk frames");
        assert!(f.prepare(v));
        assert_eq!(f.baked(), n);
    }

    #[test]
    fn a_town_fits_on_the_sheet() {
        let mut f = Folk::new();
        let names = ["cheery", "bookish", "gruff", "dreamy", "sporty", "gentle"];
        for id in 0..500u32 {
            let v = f.variant(names[id as usize % 6], id);
            assert!(f.prepare(v), "villager {id} did not fit");
        }
    }
}
