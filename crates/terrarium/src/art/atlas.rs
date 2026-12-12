//! The sprite atlas (`--atlas`): every baked sprite on one labeled sheet, so
//! the whole art set can be reviewed (and later redrawn in Aseprite) at a
//! glance. Each row is one family member (a building kind, a tree species,
//! a villager look), its sprites standing on one ground line with the foot
//! marked, each labeled underneath. Pure, so it is checked without a window.

use std::path::Path;

use super::canvas::{Canvas, Rgb, hex};

/// One sprite: the row it belongs to, its label, and the texel it stands on.
pub struct Entry {
    pub row: String,
    pub label: String,
    pub canvas: Canvas,
    pub foot: (i32, i32),
}

/// Where an entry sits on the atlas, in image pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub entry: usize,
    /// The cell's box.
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// Top-left of the scaled sprite.
    pub sprite: (i32, i32),
    /// The image row just below the foot texel: the row's ground line.
    pub ground: i32,
}

pub struct Layout {
    pub w: i32,
    pub h: i32,
    pub cells: Vec<Cell>,
}

/// Page, cell, label, and ground-mark colors. The label is the plum outline.
pub const PAGE: Rgb = hex(0xcfc8b8);
pub const CELL: Rgb = hex(0xe8e4d8);
pub const INK: Rgb = hex(0x3b2a35);
pub const MARK: Rgb = hex(0xe05a4f);

/// Labels grow with the art: one font pixel per 4 art pixels, at least 1.
pub fn label_scale(k: i32) -> i32 {
    (k / 4).max(1)
}

/// Every sprite the game bakes, row by row.
pub fn entries() -> Vec<Entry> {
    todo!()
}

/// Where each entry goes at `k` image pixels per art pixel.
pub fn layout(entries: &[Entry], k: i32) -> Layout {
    let _ = (entries, k);
    todo!()
}

/// The atlas image at `k` image pixels per art pixel.
pub fn render(entries: &[Entry], k: i32) -> (Canvas, Layout) {
    let _ = (entries, k);
    todo!()
}

/// Writes the atlas to a PNG; returns how many sprites it holds.
pub fn shot(path: &Path, k: i32) -> Result<usize, String> {
    let _ = (path, k);
    todo!()
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use super::*;
    use crate::art::acts::{EMOTES, PROPS};
    use crate::art::buildings::{FIRE_FRAMES, PILE_LEVELS};
    use crate::art::kit::{SPECIES, STAGES};
    use crate::art::{book, props};
    use crate::font;

    const KINDS: usize = 4;
    const SEASONS: usize = 4;
    const GOODS: usize = 3;

    fn expected_count() -> usize {
        let b = book::embedded_book();
        let villagers: usize = b
            .looks
            .iter()
            .map(|l| l.legs().len() + 1) // each stride frame, plus a blink
            .sum();
        let p = props::embedded();
        let prop_frames: usize = PROPS.iter().map(|&x| p.frames(x).len()).sum();
        KINDS * SEASONS * 2
            + SPECIES.len() * SEASONS * STAGES.len()
            + FIRE_FRAMES
            + GOODS * PILE_LEVELS as usize
            + villagers
            + prop_frames
            + EMOTES.len()
    }

    #[test]
    fn the_atlas_holds_one_cell_per_sprite() {
        let e = entries();
        assert_eq!(e.len(), expected_count(), "sprites on the atlas");
        let mut names = HashSet::new();
        for x in &e {
            let name = format!("{} / {}", x.row, x.label);
            assert!(names.insert(name.clone()), "{name} is listed twice");
            let (fx, fy) = x.foot;
            assert!(
                (0..x.canvas.w).contains(&fx) && (0..x.canvas.h).contains(&fy),
                "{name}: foot {:?} outside its {}x{} canvas",
                x.foot,
                x.canvas.w,
                x.canvas.h
            );
            let opaque = (0..x.canvas.h)
                .flat_map(|y| (0..x.canvas.w).map(move |x| (x, y)))
                .filter(|&(px, py)| x.canvas.get(px, py).unwrap()[3] > 0)
                .count();
            assert!(opaque > 0, "{name} is blank");
        }
        let lay = layout(&e, 2);
        assert_eq!(lay.cells.len(), e.len(), "cells");
        let mut seen: Vec<usize> = lay.cells.iter().map(|c| c.entry).collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..e.len()).collect::<Vec<_>>(), "one cell each");
    }

    #[test]
    fn cells_never_overlap_and_stay_on_the_image() {
        let e = entries();
        let lay = layout(&e, 3);
        for c in &lay.cells {
            let x = &e[c.entry];
            assert!(
                c.x >= 0 && c.y >= 0 && c.x + c.w <= lay.w && c.y + c.h <= lay.h,
                "{} / {}: cell {c:?} off a {}x{} image",
                x.row,
                x.label,
                lay.w,
                lay.h
            );
            let (sx, sy) = c.sprite;
            let (sw, sh) = (x.canvas.w * 3, x.canvas.h * 3);
            assert!(
                sx >= c.x && sy >= c.y && sx + sw <= c.x + c.w && sy + sh <= c.y + c.h,
                "{} / {}: sprite at {:?} ({sw}x{sh}) spills out of {c:?}",
                x.row,
                x.label,
                c.sprite
            );
        }
        for (i, a) in lay.cells.iter().enumerate() {
            for b in &lay.cells[i + 1..] {
                let apart =
                    a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                assert!(apart, "{a:?} overlaps {b:?}");
            }
        }
    }

    #[test]
    fn the_image_size_matches_the_grid_and_the_scale() {
        let e = entries();
        let (img, lay) = render(&e, 2);
        assert_eq!((img.w, img.h), (lay.w, lay.h), "image vs layout");
        let right = lay.cells.iter().map(|c| c.x + c.w).max().unwrap();
        let bottom = lay.cells.iter().map(|c| c.y + c.h).max().unwrap();
        let margin = 4 * label_scale(2);
        assert_eq!(
            (lay.w, lay.h),
            (right + margin, bottom + margin),
            "the image ends one margin past the last cells"
        );
        // Twice the scale: every sprite is twice the size, and so is the image
        // (labels grow only from 4 up, so compare at 4 and 8).
        let (a, b) = (layout(&e, 4), layout(&e, 8));
        assert_eq!(b.w, a.w * 2, "width at 8 vs 4");
        assert_eq!(b.h, a.h * 2, "height at 8 vs 4");
    }

    #[test]
    fn each_sprite_is_drawn_whole_in_its_cell() {
        let e = entries();
        let k = 2;
        let (img, lay) = render(&e, k);
        for c in &lay.cells {
            let x = &e[c.entry];
            for ty in 0..x.canvas.h {
                for tx in 0..x.canvas.w {
                    let p = x.canvas.get(tx, ty).unwrap();
                    if p[3] != 255 {
                        continue;
                    }
                    for (dx, dy) in [(0, 0), (k - 1, k - 1)] {
                        let (ix, iy) = (c.sprite.0 + tx * k + dx, c.sprite.1 + ty * k + dy);
                        assert_eq!(
                            img.rgb(ix, iy),
                            [p[0], p[1], p[2]],
                            "{} / {}: texel ({tx}, {ty}) at image ({ix}, {iy})",
                            x.row,
                            x.label
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn sprites_in_a_row_stand_on_one_ground_line() {
        let e = entries();
        let k = 3;
        let lay = layout(&e, k);
        let mut ground: HashMap<&str, i32> = HashMap::new();
        for c in &lay.cells {
            let x = &e[c.entry];
            assert_eq!(
                c.sprite.1 + (x.foot.1 + 1) * k,
                c.ground,
                "{} / {}: the foot texel ends on the ground line",
                x.row,
                x.label
            );
            let g = *ground.entry(&x.row).or_insert(c.ground);
            assert_eq!(c.ground, g, "{} / {}: ground line", x.row, x.label);
        }
        // Rows go down the page in the order they are listed.
        let mut rows: Vec<&str> = Vec::new();
        for x in &e {
            if rows.last() != Some(&x.row.as_str()) {
                assert!(!rows.contains(&x.row.as_str()), "{} is split", x.row);
                rows.push(&x.row);
            }
        }
        for pair in rows.windows(2) {
            assert!(ground[pair[0]] < ground[pair[1]], "{pair:?} out of order");
        }
    }

    #[test]
    fn every_label_is_written_under_its_sprite() {
        let e = entries();
        let k = 8;
        let l = label_scale(k);
        let (img, lay) = render(&e, k);
        for c in &lay.cells {
            let x = &e[c.entry];
            let lit: usize = x
                .label
                .chars()
                .map(|ch| {
                    font::glyph(ch)
                        .iter()
                        .map(|r| r.count_ones() as usize)
                        .sum::<usize>()
                })
                .sum();
            let below = c.sprite.1 + x.canvas.h * k;
            let mut ink = 0;
            for iy in below..c.y + c.h {
                for ix in c.x..c.x + c.w {
                    if img.rgb(ix, iy) == INK {
                        ink += 1;
                    }
                }
            }
            assert_eq!(
                ink,
                lit * (l * l) as usize,
                "{} / {}: ink pixels under the sprite",
                x.row,
                x.label
            );
        }
    }

    #[test]
    fn the_atlas_writes_a_png_of_its_size() {
        let path = std::env::temp_dir().join(format!("terrarium-atlas-{}.png", std::process::id()));
        let n = shot(&path, 2).expect("written");
        assert_eq!(n, expected_count());
        let bytes = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        // The game's own decoder reads it back without a window (Phase 2
        // loads hand-drawn sprites the same way).
        let img = macroquad::texture::Image::from_file_with_format(&bytes, None).expect("a PNG");
        let lay = layout(&entries(), 2);
        assert_eq!((img.width as i32, img.height as i32), (lay.w, lay.h));
        let ink = lay.cells[0].sprite;
        let (canvas, _) = render(&entries(), 2);
        for (x, y) in [(0, 0), ink] {
            let p = canvas.rgb(x, y);
            assert_eq!(
                img.get_pixel(x as u32, y as u32),
                macroquad::color::Color::from_rgba(p[0], p[1], p[2], 255),
                "pixel ({x}, {y}) as rendered, top row up (not flipped)"
            );
        }
    }
}
