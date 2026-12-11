//! A sprite sheet: small sprites baked once into one big canvas, so the GPU
//! draws a whole town from a single texture. Sprites are packed in shelves
//! (rows) with a 1-pixel gap so neighbors never bleed into each other.

use std::collections::HashMap;
use std::hash::Hash;

use super::canvas::Canvas;

/// Empty pixels between sprites.
pub const GAP: i32 = 1;

/// Where a sprite sits on the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub struct Sheet<K> {
    canvas: Canvas,
    slots: HashMap<K, Slot>,
    /// Next free spot on the current shelf, and the shelf's height so far.
    cursor: (i32, i32),
    shelf_h: i32,
    dirty: bool,
}

impl<K: Hash + Eq> Sheet<K> {
    pub fn new(w: i32, h: i32) -> Self {
        Self {
            canvas: Canvas::new(w, h),
            slots: HashMap::new(),
            cursor: (0, 0),
            shelf_h: 0,
            dirty: false,
        }
    }

    pub fn get(&self, key: &K) -> Option<Slot> {
        self.slots.get(key).copied()
    }

    /// The slot for `key`, painting it with `paint(canvas, x, y)` the first
    /// time. `None` when the sheet is full.
    pub fn insert_with(
        &mut self,
        key: K,
        w: i32,
        h: i32,
        paint: impl FnOnce(&mut Canvas, i32, i32),
    ) -> Option<Slot> {
        if let Some(slot) = self.slots.get(&key) {
            return Some(*slot);
        }
        let (sw, sh) = (self.canvas.w, self.canvas.h);
        if w <= 0 || h <= 0 || w > sw || h > sh {
            return None;
        }
        let (mut x, mut y) = self.cursor;
        let mut shelf_h = self.shelf_h;
        if x + w > sw {
            // Start a new shelf below the tallest sprite on this one.
            x = 0;
            y += shelf_h + GAP;
            shelf_h = 0;
        }
        if y + h > sh {
            // Full: leave the sheet as it was, so a later, smaller sprite
            // can never land on top of one already placed.
            return None;
        }
        paint(&mut self.canvas, x, y);
        let slot = Slot { x, y, w, h };
        self.slots.insert(key, slot);
        self.cursor = (x + w + GAP, y);
        self.shelf_h = shelf_h.max(h);
        self.dirty = true;
        Some(slot)
    }

    /// True once after anything new was painted: time to upload the sheet.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    pub fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.slots.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlaps(a: Slot, b: Slot) -> bool {
        a.x < b.x + b.w + GAP
            && b.x < a.x + a.w + GAP
            && a.y < b.y + b.h + GAP
            && b.y < a.y + a.h + GAP
    }

    #[test]
    fn slots_never_touch_and_stay_on_the_sheet() {
        let mut s = Sheet::new(128, 128);
        let mut placed = Vec::new();
        for i in 0..60u32 {
            let (w, h) = (3 + (i * 7 % 12) as i32, 2 + (i * 5 % 13) as i32);
            if let Some(slot) = s.insert_with(i, w, h, |_, _, _| {}) {
                assert_eq!((slot.w, slot.h), (w, h));
                assert!(slot.x >= 0 && slot.y >= 0);
                assert!(slot.x + w <= 128 && slot.y + h <= 128);
                placed.push(slot);
            }
        }
        assert!(placed.len() >= 40, "only {} fit", placed.len());
        for i in 0..placed.len() {
            for j in i + 1..placed.len() {
                assert!(
                    !overlaps(placed[i], placed[j]),
                    "{:?} {:?}",
                    placed[i],
                    placed[j]
                );
            }
        }
    }

    #[test]
    fn a_sprite_is_painted_once() {
        let mut s = Sheet::new(64, 64);
        let mut calls = 0;
        let a = s.insert_with("pip", 4, 4, |_, _, _| calls += 1);
        let b = s.insert_with("pip", 4, 4, |_, _, _| calls += 1);
        assert_eq!(calls, 1);
        assert_eq!(a, b);
        assert_eq!(s.len(), 1);
        assert_eq!(s.get(&"pip"), a);
        assert_eq!(s.get(&"rook"), None);
    }

    #[test]
    fn painting_lands_inside_the_slot() {
        let mut s = Sheet::new(64, 64);
        s.insert_with(0, 10, 10, |_, _, _| {});
        let slot = s
            .insert_with(1, 3, 2, |c, x, y| c.rect(x, y, 3, 2, [200, 40, 40]))
            .unwrap();
        assert_eq!(s.canvas().get(slot.x, slot.y).unwrap(), [200, 40, 40, 255]);
        assert_eq!(
            s.canvas().get(slot.x + 2, slot.y + 1).unwrap(),
            [200, 40, 40, 255]
        );
        assert_eq!(s.canvas().get(slot.x + 3, slot.y).unwrap()[3], 0);
    }

    #[test]
    fn a_full_sheet_says_so() {
        let mut s = Sheet::new(16, 16);
        assert!(s.insert_with(0, 20, 4, |_, _, _| {}).is_none(), "too wide");
        let fitted = (0..100)
            .filter_map(|i| s.insert_with(i, 7, 7, |_, _, _| {}))
            .count();
        assert_eq!(fitted, 4);
        assert!(s.insert_with(500, 7, 7, |_, _, _| {}).is_none());
    }

    #[test]
    fn only_new_sprites_need_an_upload() {
        let mut s = Sheet::new(32, 32);
        assert!(!s.take_dirty());
        s.insert_with(1, 4, 4, |_, _, _| {});
        assert!(s.take_dirty());
        assert!(!s.take_dirty());
        s.insert_with(1, 4, 4, |_, _, _| {});
        assert!(!s.take_dirty(), "a sprite already on the sheet");
    }
}
