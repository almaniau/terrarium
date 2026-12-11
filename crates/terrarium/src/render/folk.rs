//! Villagers in the world, drawn with the hand-placed looks from the look
//! book. Each villager's parts (head open and blinking, body with each walk
//! frame) are baked once into a shared sprite sheet, then drawn from one
//! texture. Poses are pure functions of id and time, so every villager
//! blinks and breathes on their own rhythm.

use std::f32::consts::FRAC_PI_2;

use macroquad::prelude::*;

use crate::art::anim;
use crate::art::book::{self, BODY_ROWS, Book, HEAD_ROWS, HEIGHT, Pose, Variant, WIDTH};
use crate::art::sheet::{Sheet, Slot};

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
    // Each villager runs a little ahead or behind the clock, so a crowd
    // never blinks or breathes in step.
    let phase = f64::from(id.wrapping_mul(2_654_435_761) >> 16) / 65_536.0;
    let tt = (t + phase * 10.0) as f32;
    let blink = anim::blink(tt, 3_000 + (id % 7) * 300, 130);
    if moving {
        Pose {
            leg: anim::walk_leg(tt),
            blink,
            ..Pose::default()
        }
    } else {
        Pose {
            blink,
            breath: anim::breath(tt, 0.55 + phase as f32 * 0.3),
            ..Pose::default()
        }
    }
}

pub struct Folk {
    book: Book,
    sheet: Sheet<(Variant, Part)>,
    texture: Option<Texture2D>,
}

impl Folk {
    pub fn new() -> Self {
        Self {
            book: book::embedded_book(),
            sheet: Sheet::new(SHEET_SIZE, SHEET_SIZE),
            texture: None,
        }
    }

    /// The variant a villager wears.
    pub fn variant(&self, personality: &str, id: u32) -> Variant {
        self.book.variant(personality, id)
    }

    /// Bakes every part of `v` onto the sheet; false when the sheet is full
    /// (the villager then draws as a dot).
    pub fn prepare(&mut self, v: Variant) -> bool {
        // Parts go on in order, so the last one says they all did.
        if self.sheet.get(&(v, Part::Lower { leg: 2 })).is_some() {
            return true;
        }
        let look = self.book.dressed(v);
        let pal = |ch| look.color(ch);
        for blink in [false, true] {
            let key = (v, Part::Head { blink });
            let head = look.head(blink);
            if self
                .sheet
                .insert_with(key, WIDTH, HEAD_ROWS, |c, x, y| head.draw(c, x, y, &pal))
                .is_none()
            {
                return false;
            }
        }
        for (leg, legs) in look.legs().iter().enumerate() {
            let key = (v, Part::Lower { leg: leg as u8 });
            let body = look.body();
            let placed = self.sheet.insert_with(key, WIDTH, LOWER_ROWS, |c, x, y| {
                body.draw(c, x, y, &pal);
                legs.draw(c, x, y + BODY_ROWS, &pal);
            });
            if placed.is_none() {
                return false;
            }
        }
        true
    }

    /// Parts on the sheet.
    #[cfg(test)]
    pub fn baked(&self) -> usize {
        self.sheet.len()
    }

    /// Sends newly baked parts to the GPU.
    pub fn upload(&mut self) {
        if !self.sheet.take_dirty() {
            return;
        }
        let c = self.sheet.canvas();
        let bytes = c.rgba();
        match &self.texture {
            Some(t) => t.update_from_bytes(c.w as u32, c.h as u32, &bytes),
            None => {
                let t = Texture2D::from_rgba8(c.w as u16, c.h as u16, &bytes);
                t.set_filter(FilterMode::Nearest);
                self.texture = Some(t);
            }
        }
    }

    /// Draws a villager with feet at screen point `feet`, `unit` screen
    /// pixels per art pixel. Asleep, they lie on their side.
    pub fn draw(&self, v: Variant, pose: Pose, feet: Vec2, unit: f32, asleep: bool) {
        let Some(tex) = &self.texture else {
            return;
        };
        let head = self.sheet.get(&(v, Part::Head { blink: pose.blink }));
        let lower = self.sheet.get(&(
            v,
            Part::Lower {
                leg: pose.leg as u8,
            },
        ));
        let (Some(head), Some(lower)) = (head, lower) else {
            return;
        };
        let left = feet.x - WIDTH as f32 * unit * 0.5;
        let (rotation, pivot) = if asleep {
            (-FRAC_PI_2, Some(feet))
        } else {
            (0.0, None)
        };
        let part = |slot: Slot, top: f32| {
            draw_texture_ex(
                tex,
                left,
                top,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(slot.w as f32 * unit, slot.h as f32 * unit)),
                    source: Some(Rect::new(
                        slot.x as f32,
                        slot.y as f32,
                        slot.w as f32,
                        slot.h as f32,
                    )),
                    rotation,
                    pivot,
                    ..Default::default()
                },
            );
        };
        part(lower, feet.y - LOWER_ROWS as f32 * unit);
        part(head, feet.y - (HEIGHT - pose.breath) as f32 * unit);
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
