//! Villagers in the world, drawn with the hand-placed looks from the look
//! book. Each villager's parts (head open and blinking, body with each walk
//! frame), every prop, and every emote bubble are baked once into a shared
//! sprite sheet, then drawn from one texture. What a villager is doing comes
//! from [`crate::art::acts`], a pure function of who they are and the time.

use std::f32::consts::FRAC_PI_2;

use macroquad::prelude::*;

use crate::art::acts::{EMOTES, Emote, Frame, PROPS, Prop};
use crate::art::book::{self, BODY_ROWS, Book, HEAD_ROWS, HEIGHT, Variant, WIDTH};
use crate::art::props::{self, EMOTE_AT, Props};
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

/// Everything on the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Key {
    Part(Variant, Part),
    Prop(Prop, u8),
    Emote(Emote),
}

pub struct Folk {
    book: Book,
    props: Props,
    sheet: Sheet<Key>,
    texture: Option<Texture2D>,
}

impl Folk {
    pub fn new() -> Self {
        let mut f = Self {
            book: book::embedded_book(),
            props: props::embedded(),
            sheet: Sheet::new(SHEET_SIZE, SHEET_SIZE),
            texture: None,
        };
        // Props and bubbles are shared by everyone: bake them up front.
        let pal = |ch| f.props.color(ch);
        for p in PROPS {
            for (i, fr) in f.props.frames(p).iter().enumerate() {
                let g = &fr.grid;
                f.sheet
                    .insert_with(Key::Prop(p, i as u8), g.w(), g.h(), |c, x, y| {
                        g.draw(c, x, y, &pal)
                    });
            }
        }
        for e in EMOTES {
            let g = f.props.emote(e);
            f.sheet
                .insert_with(Key::Emote(e), g.w(), g.h(), |c, x, y| g.draw(c, x, y, &pal));
        }
        f
    }

    /// The variant a villager wears.
    pub fn variant(&self, personality: &str, id: u32) -> Variant {
        self.book.variant(personality, id)
    }

    /// Bakes every part of `v` onto the sheet; false when the sheet is full
    /// (the villager then draws as a dot).
    pub fn prepare(&mut self, v: Variant) -> bool {
        // Parts go on in order, so the last one says they all did.
        if self
            .sheet
            .get(&Key::Part(v, Part::Lower { leg: 2 }))
            .is_some()
        {
            return true;
        }
        let look = self.book.dressed(v);
        let pal = |ch| look.color(ch);
        for blink in [false, true] {
            let head = look.head(blink);
            let key = Key::Part(v, Part::Head { blink });
            if self
                .sheet
                .insert_with(key, WIDTH, HEAD_ROWS, |c, x, y| head.draw(c, x, y, &pal))
                .is_none()
            {
                return false;
            }
        }
        for (leg, legs) in look.legs().iter().enumerate() {
            let body = look.body();
            let key = Key::Part(v, Part::Lower { leg: leg as u8 });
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

    /// Sprites on the sheet.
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
    pub fn draw(&self, v: Variant, f: Frame, feet: Vec2, unit: f32, asleep: bool) {
        let Some(tex) = &self.texture else {
            return;
        };
        let pose = f.pose;
        let head = self
            .sheet
            .get(&Key::Part(v, Part::Head { blink: pose.blink }));
        let leg = pose.leg as u8;
        let lower = self.sheet.get(&Key::Part(v, Part::Lower { leg }));
        let (Some(head), Some(lower)) = (head, lower) else {
            return;
        };
        // Top-left of the whole sprite, after the hop and sway.
        let left = feet.x + (f.shift as f32 - WIDTH as f32 * 0.5) * unit;
        let top = feet.y + (f.lift - HEIGHT) as f32 * unit;
        let (rotation, pivot) = if asleep {
            (-FRAC_PI_2, Some(feet))
        } else {
            (0.0, None)
        };
        let blit = |slot: Slot, x: f32, y: f32, rotation: f32, pivot: Option<Vec2>| {
            draw_texture_ex(
                tex,
                x,
                y,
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
        blit(lower, left, top + HEAD_ROWS as f32 * unit, rotation, pivot);
        blit(head, left, top + pose.breath as f32 * unit, rotation, pivot);
        if let Some((p, i)) = f.prop
            && let (Some(fr), Some(slot)) = (
                self.props.frames(p).get(i),
                self.sheet.get(&Key::Prop(p, i as u8)),
            )
        {
            let (x, y) = fr.at;
            blit(
                slot,
                left + x as f32 * unit,
                top + y as f32 * unit,
                0.0,
                None,
            );
        }
        if let Some(e) = f.emote
            && let Some(slot) = self.sheet.get(&Key::Emote(e))
        {
            // Bubbles stay upright, even over someone lying down.
            let (x, y) = if asleep {
                (feet.x + 2.0 * unit, feet.y - 16.0 * unit)
            } else {
                (
                    left + EMOTE_AT.0 as f32 * unit,
                    top + EMOTE_AT.1 as f32 * unit,
                )
            };
            blit(slot, x, y, 0.0, None);
        }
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

    #[test]
    fn props_and_emotes_are_baked_up_front() {
        let f = Folk::new();
        let p = props::embedded();
        let frames: usize = PROPS.iter().map(|&x| p.frames(x).len()).sum();
        assert_eq!(f.baked(), frames + EMOTES.len());
    }

    #[test]
    fn a_variant_is_baked_once() {
        let mut f = Folk::new();
        let before = f.baked();
        let v = f.variant("gentle", 9);
        assert!(f.prepare(v));
        assert_eq!(f.baked() - before, 5, "two heads and three walk frames");
        assert!(f.prepare(v));
        assert_eq!(f.baked() - before, 5);
        let old = Variant { elder: true, ..v };
        assert!(f.prepare(old));
        assert_eq!(f.baked() - before, 10, "an elder is a variant of their own");
    }

    #[test]
    fn a_town_fits_on_the_sheet() {
        let mut f = Folk::new();
        let names = ["cheery", "bookish", "gruff", "dreamy", "sporty", "gentle"];
        for id in 0..500u32 {
            let mut v = f.variant(names[id as usize % 6], id);
            v.elder = id % 5 == 0;
            assert!(f.prepare(v), "villager {id} did not fit");
        }
    }
}
