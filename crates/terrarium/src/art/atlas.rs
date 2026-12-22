//! The sprite atlas (`--atlas`): every baked sprite on one labeled sheet, so
//! the whole art set can be reviewed (and later redrawn in Aseprite) at a
//! glance. Each row is one family member (a building kind, a tree species,
//! a villager look), its sprites standing on one ground line with the foot
//! marked, each labeled underneath. Pure, so it is checked without a window.

use std::path::Path;

use terrarium_core::camp::BuildingKind;
use terrarium_core::time::Season;
use terrarium_core::villager::Good;

use super::acts::{EMOTES, PROPS};
use super::assets::{self, Assets};
use super::book::{self, BODY_ROWS, HEAD_ROWS, HEIGHT, WIDTH};
use super::buildings::{self, PILE_LEVELS};
use super::canvas::{Canvas, Rgb, hex};
use super::critters::{self, Pose};
use super::kit::{CRITTERS, Critter, SPECIES, STAGES, Stage, TREE_LOOKS, WOOD_SPECIES};
use super::preview::save_png;
use super::props;
use super::sprite::Grid;
use crate::font;

/// One sprite: the row it belongs to, its label, and the texel it stands on.
pub struct Entry {
    pub row: String,
    pub label: String,
    /// The sprite as drawn: its layers, bottom first, in one canvas.
    pub canvas: Canvas,
    pub foot: (i32, i32),
    /// Its layers, bottom first: a tree's "trunk" and "canopy", else one
    /// "sprite". Each is the size of `canvas`.
    pub layers: Vec<(&'static str, Canvas)>,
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

const KINDS: [BuildingKind; 4] = [
    BuildingKind::Hut,
    BuildingKind::Farm,
    BuildingKind::Storehouse,
    BuildingKind::Well,
];
const SEASONS: [Season; 4] = [
    Season::Spring,
    Season::Summer,
    Season::Autumn,
    Season::Winter,
];
const GOODS: [Good; 3] = [Good::Food, Good::Wood, Good::Stone];

fn lower(x: impl std::fmt::Debug) -> String {
    format!("{x:?}").to_lowercase()
}

/// The middle of the bottom row: where a campfire, pile, or prop stands.
fn bottom(c: &Canvas) -> (i32, i32) {
    (c.w / 2, c.h - 1)
}

fn grid_canvas(g: &Grid, pal: &dyn Fn(char) -> Option<Rgb>) -> Canvas {
    let mut c = Canvas::new(g.w(), g.h());
    g.draw(&mut c, 0, 0, pal);
    c
}

/// Every sprite the game draws, row by row: hand-drawn where an asset has
/// the frame, else baked.
pub fn entries() -> Vec<Entry> {
    catalog(assets::embedded())
}

/// Every sprite as baked in code, before any hand-drawn asset.
pub fn bakes() -> Vec<Entry> {
    catalog(&Assets::none())
}

/// A critter's cell: its coloring, counted from 1, and its pose.
pub fn critter_label(look: u8, pose: Pose) -> String {
    format!("{} {}", look + 1, lower(pose))
}

/// A critter stands just under its picture; the sheet marks its last row.
fn on_canvas(a: &critters::CritterArt) -> (i32, i32) {
    (a.foot.0, a.foot.1.min(a.canvas.h - 1))
}

fn one(c: Canvas) -> Vec<(&'static str, Canvas)> {
    vec![("sprite", c)]
}

fn catalog(art: &Assets) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut push = |row: &str, label: String, layers: Vec<(&'static str, Canvas)>, foot| {
        let flat: Vec<Canvas> = layers.iter().map(|(_, c)| c.clone()).collect();
        out.push(Entry {
            row: row.to_string(),
            label,
            canvas: assets::flat(&flat),
            foot,
            layers,
        });
    };
    for kind in KINDS {
        let row = kind.name().to_lowercase();
        for season in SEASONS {
            for built in [true, false] {
                let a = art.building(kind, season, built);
                push(
                    &row,
                    assets::building_label(season, built),
                    one(a.canvas),
                    a.foot,
                );
            }
        }
    }
    for species in SPECIES {
        let row = lower(species);
        let looks = if WOOD_SPECIES.contains(&species) {
            TREE_LOOKS
        } else {
            1
        };
        for season in SEASONS {
            for stage in STAGES {
                let n = if stage == Stage::Full { looks } else { 1 };
                for look in 0..n {
                    // As the game draws it: the trunk, then the canopy over it.
                    let t = art.tree(species, season, stage, look);
                    push(
                        &row,
                        assets::tree_label(season, stage, look),
                        vec![("trunk", t.trunk), ("canopy", t.canopy)],
                        t.foot,
                    );
                }
            }
        }
    }
    let fire = art.campfire();
    for (i, c) in fire.frames.into_iter().enumerate() {
        push(
            "campfire",
            assets::anim_label("burn", i + 1),
            one(c),
            fire.foot,
        );
    }
    if let Some(smoke) = art.smoke() {
        for (i, c) in smoke.frames.into_iter().enumerate() {
            push(
                "smoke",
                assets::anim_label("rise", i + 1),
                one(c),
                smoke.foot,
            );
        }
    }
    for good in GOODS {
        let row = format!("{} pile", lower(good));
        for level in 1..=PILE_LEVELS {
            let c = buildings::bake_pile(good, level);
            let foot = bottom(&c);
            push(&row, format!("level {level}"), one(c), foot);
        }
    }
    // Each look as authored (before any color swap), every stride frame and
    // a blink, assembled the way the game stacks its parts.
    for look in &book::embedded_book().looks {
        let pal = |ch| look.color(ch);
        let frame = |blink: bool, leg: usize| {
            let mut c = Canvas::new(WIDTH, HEIGHT);
            look.head(blink).draw(&mut c, 0, 0, &pal);
            look.body().draw(&mut c, 0, HEAD_ROWS, &pal);
            look.legs()[leg].draw(&mut c, 0, HEAD_ROWS + BODY_ROWS, &pal);
            c
        };
        let row = look.name.to_lowercase();
        let foot = (WIDTH / 2, HEIGHT - 1);
        for leg in 0..look.legs().len() {
            let label = if leg == 0 {
                "stand".to_string()
            } else {
                format!("step {leg}")
            };
            push(&row, label, one(frame(false, leg)), foot);
        }
        push(&row, "blink".to_string(), one(frame(true, 0)), foot);
        // From behind (no eyes, so no blink) and from the side, facing right.
        for (view, name) in [(book::View::Back, "back"), (book::View::Side, "side")] {
            let drawn = |leg: usize, blink: bool| {
                let mut c = Canvas::new(WIDTH, HEIGHT);
                let pose = book::Pose {
                    leg,
                    blink,
                    view,
                    ..book::Pose::default()
                };
                look.draw(&mut c, 0, 0, pose);
                c
            };
            for leg in 0..look.legs_in(view).len() {
                let label = if leg == 0 {
                    format!("{name} stand")
                } else {
                    format!("{name} step {leg}")
                };
                push(&row, label, one(drawn(leg, false)), foot);
            }
            if view == book::View::Side {
                push(&row, format!("{name} blink"), one(drawn(0, true)), foot);
            }
        }
    }
    let p = props::embedded();
    let pal = |ch| p.color(ch);
    for prop in PROPS {
        for (i, f) in p.frames(prop).iter().enumerate() {
            let c = grid_canvas(&f.grid, &pal);
            let foot = bottom(&c);
            push(
                "props",
                format!("{} {}", props::prop_name(prop), i + 1),
                one(c),
                foot,
            );
        }
    }
    for e in EMOTES {
        let c = grid_canvas(p.emote(e), &pal);
        let foot = bottom(&c);
        push("emotes", props::emote_name(e).to_string(), one(c), foot);
    }
    for who in CRITTERS {
        let row = lower(who);
        for look in 0..critters::looks(who) {
            for &pose in critters::poses(who) {
                let a = critters::art(who, look, pose, Season::Summer);
                let foot = on_canvas(&a);
                push(&row, critter_label(look, pose), one(a.canvas), foot);
            }
        }
        if who == Critter::Bird {
            for look in 0..critters::looks(who) {
                let a = critters::art(who, look, Pose::Rest, Season::Winter);
                let foot = on_canvas(&a);
                push(&row, format!("{} winter", look + 1), one(a.canvas), foot);
            }
        }
        if who == Critter::Owl {
            let c = critters::hoo();
            let foot = bottom(&c);
            push(&row, "hoo".to_string(), one(c), foot);
        }
    }
    out
}

/// Writes the bakes of each family in `rows` (building kinds and tree
/// species) as frames for `scripts/import-art`: `dir/<slug>/frames.txt`
/// (`size W H`, `foot X Y`, `layers ...`, then one `frame NN label` line per
/// frame) and `dir/<slug>/NN-<layer>.png`. Returns the frames written.
pub fn export_bakes(dir: &Path, rows: &[String]) -> Result<usize, String> {
    let families = assets::families();
    let all = bakes();
    let mut written = 0;
    for row in rows {
        if !families.contains(row) {
            return Err(format!(
                "{row} cannot be hand-drawn: only {} can",
                families.join(", ")
            ));
        }
        let es: Vec<&Entry> = all.iter().filter(|x| &x.row == row).collect();
        let first = es[0];
        let size = (first.canvas.w, first.canvas.h);
        if let Some(x) = es
            .iter()
            .find(|x| (x.canvas.w, x.canvas.h) != size || x.foot != first.foot)
        {
            return Err(format!(
                "{row} / {}: frames of one family share a size and foot",
                x.label
            ));
        }
        let sub = dir.join(assets::slug(row));
        std::fs::create_dir_all(&sub).map_err(|e| format!("{}: {e}", sub.display()))?;
        let names: Vec<&str> = first.layers.iter().map(|(n, _)| *n).collect();
        let mut text = format!(
            "size {} {}\nfoot {} {}\nlayers {}\n",
            size.0,
            size.1,
            first.foot.0,
            first.foot.1,
            names.join(" ")
        );
        for (i, x) in es.iter().enumerate() {
            text.push_str(&format!("frame {i:02} {}\n", x.label));
            for (name, layer) in &x.layers {
                save_png(&sub.join(format!("{i:02}-{name}.png")), layer)?;
            }
            written += 1;
        }
        if let Some(name) = assets::animation(row) {
            // Only the campfire is an animated family with a bake.
            let ms: Vec<String> = Assets::none()
                .campfire()
                .durations
                .iter()
                .map(u32::to_string)
                .collect();
            text.push_str(&format!(
                "anim {name} 00 {:02} {}\n",
                es.len() - 1,
                ms.join(" ")
            ));
        }
        let list = sub.join("frames.txt");
        std::fs::write(&list, text).map_err(|e| format!("{}: {e}", list.display()))?;
    }
    Ok(written)
}

/// Width of `text` in image pixels at font scale `l`.
fn text_w(text: &str, l: i32) -> i32 {
    let n = text.chars().count() as i32;
    if n == 0 { 0 } else { (n * ADVANCE - 1) * l }
}

/// Font pixels from one letter to the next.
const ADVANCE: i32 = 6;
/// A line of labels in font pixels: 7 rows of glyph and 2 of space.
const LINE: i32 = 9;
const GLYPH_H: i32 = 7;

/// Where each entry goes at `k` image pixels per art pixel. Every length is
/// a multiple of `k` or of the label scale, so doubling both doubles the page.
pub fn layout(entries: &[Entry], k: i32) -> Layout {
    let k = k.max(1);
    let l = label_scale(k);
    let pad = 4 * l;
    let mut cells = Vec::with_capacity(entries.len());
    let (mut right, mut y) = (0, pad);
    let mut i = 0;
    while i < entries.len() {
        let row = &entries[i].row;
        let n = entries[i..].iter().take_while(|e| &e.row == row).count();
        let group = i..i + n;
        let es = &entries[group.clone()];
        // The row's name goes on its own line, then the cells.
        let top = y + LINE * l;
        let cw = es
            .iter()
            .map(|e| (e.canvas.w * k).max(text_w(&e.label, l)))
            .max()
            .unwrap_or(0)
            + 2 * pad;
        let above = es.iter().map(|e| (e.foot.1 + 1) * k).max().unwrap_or(0);
        let below = es
            .iter()
            .map(|e| (e.canvas.h - e.foot.1 - 1) * k)
            .max()
            .unwrap_or(0);
        // Top pad, the sprites, a foot tick (2 font pixels, 1 above it and
        // a pad below, so it never reads as part of the label), the label,
        // and a bottom pad.
        let ch = pad + above + below + 3 * l + pad + GLYPH_H * l + pad;
        let ground = top + pad + above;
        let mut x = pad;
        for (j, e) in group.zip(es) {
            cells.push(Cell {
                entry: j,
                x,
                y: top,
                w: cw,
                h: ch,
                sprite: (x + (cw - e.canvas.w * k) / 2, ground - (e.foot.1 + 1) * k),
                ground,
            });
            right = right.max(x + cw);
            x += cw + pad;
        }
        y = top + ch + pad;
        i += n;
    }
    Layout {
        w: right + pad,
        h: y,
        cells,
    }
}

/// Writes `text` with its top-left at (x, y), each font pixel `l` wide.
fn write(c: &mut Canvas, text: &str, x: i32, y: i32, l: i32) {
    for (i, ch) in text.chars().enumerate() {
        let gx = x + i as i32 * ADVANCE * l;
        for (ry, bits) in font::glyph(ch).iter().enumerate() {
            for rx in 0..5 {
                if bits & (0x10 >> rx) != 0 {
                    c.rect(gx + rx * l, y + ry as i32 * l, l, l, INK);
                }
            }
        }
    }
}

/// The atlas image at `k` image pixels per art pixel.
pub fn render(entries: &[Entry], k: i32) -> (Canvas, Layout) {
    let k = k.max(1);
    let l = label_scale(k);
    let pad = 4 * l;
    let lay = layout(entries, k);
    let mut c = Canvas::filled(lay.w, lay.h, PAGE);
    let mut last_row: Option<&str> = None;
    for cell in &lay.cells {
        let e = &entries[cell.entry];
        if last_row != Some(e.row.as_str()) {
            write(&mut c, &e.row, pad, cell.y - LINE * l, l);
            last_row = Some(&e.row);
        }
        c.rect(cell.x, cell.y, cell.w, cell.h, CELL);
        // The ground line, marked at both edges of the cell.
        c.rect(cell.x, cell.ground, 2 * l, l, MARK);
        c.rect(cell.x + cell.w - 2 * l, cell.ground, 2 * l, l, MARK);
        let (sx, sy) = cell.sprite;
        c.draw(&e.canvas.scaled(k), sx, sy);
        // A tick under the foot texel, below the row's lowest sprite.
        let bottom = cell.y + cell.h - pad - GLYPH_H * l - pad - 2 * l;
        c.rect(sx + e.foot.0 * k, bottom, k, 2 * l, MARK);
        let label_y = cell.y + cell.h - pad - GLYPH_H * l;
        let tw = text_w(&e.label, l);
        write(&mut c, &e.label, cell.x + (cell.w - tw) / 2, label_y, l);
    }
    (c, lay)
}

/// Writes the atlas to a PNG; returns how many sprites it holds.
pub fn shot(path: &Path, k: i32) -> Result<usize, String> {
    let e = entries();
    let lay = layout(&e, k);
    let max = i32::from(u16::MAX);
    if lay.w > max || lay.h > max {
        return Err(format!(
            "a {}x{} atlas is too big for a PNG here; use a smaller --scale",
            lay.w, lay.h
        ));
    }
    let (img, _) = render(&e, k);
    save_png(path, &img)?;
    Ok(e.len())
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use super::*;
    use crate::art::acts::{EMOTES, PROPS};
    use crate::art::assets::{self, Assets};
    use crate::art::buildings::{FIRE_FRAMES, PILE_LEVELS};
    use crate::art::critters;
    use crate::art::kit::{self, SPECIES, STAGES};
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
            // Front and side: each stride frame and a blink; back: the strides.
            .map(|l| (l.legs().len() + 1) * 2 + l.legs_in(book::View::Back).len())
            .sum();
        let p = props::embedded();
        let prop_frames: usize = PROPS.iter().map(|&x| p.frames(x).len()).sum();
        KINDS * SEASONS * 2
            + SPECIES.len() * SEASONS * STAGES.len()
            // The woods' other looks of each full-grown tree.
            + kit::WOOD_SPECIES.len() * SEASONS * (kit::TREE_LOOKS - 1)
            + FIRE_FRAMES
            // Chimney smoke, which is only hand-drawn.
            + assets::embedded().smoke().map_or(0, |s| s.frames.len())
            + GOODS * PILE_LEVELS as usize
            + villagers
            + prop_frames
            + EMOTES.len()
            + critter_frames()
    }

    /// Every critter's every look and pose, a winter bird, and the owl's call.
    fn critter_frames() -> usize {
        let each = kit::CRITTERS
            .iter()
            .map(|&c| usize::from(critters::looks(c)) * critters::poses(c).len());
        each.sum::<usize>() + usize::from(critters::looks(kit::Critter::Bird)) + 1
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

    #[test]
    fn the_atlas_shows_what_the_game_draws() {
        let art = assets::embedded();
        let e = entries();
        let find = |row: &str, label: &str| {
            e.iter()
                .find(|x| x.row == row && x.label == label)
                .unwrap_or_else(|| panic!("{row} / {label} is missing"))
        };
        for kind in [
            BuildingKind::Hut,
            BuildingKind::Farm,
            BuildingKind::Storehouse,
            BuildingKind::Well,
        ] {
            for season in [
                Season::Spring,
                Season::Summer,
                Season::Autumn,
                Season::Winter,
            ] {
                for built in [true, false] {
                    let x = find(
                        &kind.name().to_lowercase(),
                        &assets::building_label(season, built),
                    );
                    let b = art.building(kind, season, built);
                    assert_eq!(
                        (&x.canvas, x.foot),
                        (&b.canvas, b.foot),
                        "{kind:?} {season:?} {built}"
                    );
                }
            }
        }
        for species in SPECIES {
            let looks = if kit::WOOD_SPECIES.contains(&species) {
                kit::TREE_LOOKS
            } else {
                1
            };
            for season in [
                Season::Spring,
                Season::Summer,
                Season::Autumn,
                Season::Winter,
            ] {
                for stage in STAGES {
                    let n = if stage == kit::Stage::Full { looks } else { 1 };
                    for look in 0..n {
                        let label = assets::tree_label(season, stage, look);
                        let x = find(&format!("{species:?}").to_lowercase(), &label);
                        let t = art.tree(species, season, stage, look);
                        assert_eq!(
                            x.layers[0],
                            ("trunk", t.trunk.clone()),
                            "{species:?} {label}"
                        );
                        assert_eq!(
                            x.layers[1],
                            ("canopy", t.canopy.clone()),
                            "{species:?} {label}"
                        );
                        assert_eq!(
                            x.canvas,
                            assets::flat(&[t.trunk, t.canopy]),
                            "{species:?} {label}"
                        );
                    }
                }
            }
        }
        let fire = art.campfire();
        for (i, f) in fire.frames.iter().enumerate() {
            let x = find("campfire", &assets::anim_label("burn", i + 1));
            assert_eq!(
                (&x.canvas, x.foot),
                (f, fire.foot),
                "campfire burn {}",
                i + 1
            );
        }
        let smoke = art.smoke().expect("smoke");
        for (i, f) in smoke.frames.iter().enumerate() {
            let x = find("smoke", &assets::anim_label("rise", i + 1));
            assert_eq!((&x.canvas, x.foot), (f, smoke.foot), "smoke rise {}", i + 1);
        }
        for c in kit::CRITTERS {
            let row = format!("{c:?}").to_lowercase();
            for look in 0..critters::looks(c) {
                for &pose in critters::poses(c) {
                    let label = critter_label(look, pose);
                    let a = critters::art(c, look, pose, Season::Summer);
                    let x = find(&row, &label);
                    let foot = (a.foot.0, a.foot.1.min(a.canvas.h - 1));
                    assert_eq!((&x.canvas, x.foot), (&a.canvas, foot), "{row} {label}");
                }
            }
        }
        for look in &book::embedded_book().looks {
            let row = look.name.to_lowercase();
            for (view, name) in [(book::View::Back, "back"), (book::View::Side, "side")] {
                for leg in 0..3 {
                    let label = if leg == 0 {
                        format!("{name} stand")
                    } else {
                        format!("{name} step {leg}")
                    };
                    let mut c = Canvas::new(book::WIDTH, book::HEIGHT);
                    let pose = book::Pose {
                        leg,
                        view,
                        ..book::Pose::default()
                    };
                    look.draw(&mut c, 0, 0, pose);
                    assert_eq!(find(&row, &label).canvas, c, "{row} {label}");
                }
            }
            assert!(
                e.iter().any(|x| x.row == row && x.label == "side blink"),
                "{row}"
            );
        }
        let puffed = critters::art(kit::Critter::Bird, 2, critters::Pose::Rest, Season::Winter);
        assert_eq!(find("bird", "3 winter").canvas, puffed.canvas);
        assert_eq!(find("owl", "hoo").canvas, critters::hoo());
        // Without hand-drawn art, the atlas is the bakes, and has no smoke.
        let none = Assets::none();
        assert!(bakes().iter().all(|x| x.row != "smoke"));
        let hut = none.building(BuildingKind::Hut, Season::Summer, true);
        let baked = bakes();
        let x = baked
            .iter()
            .find(|x| x.row == "hut" && x.label == "summer")
            .unwrap();
        assert_eq!(x.canvas, hut.canvas);
    }

    #[test]
    fn bakes_export_as_frames_for_aseprite() {
        let dir = std::env::temp_dir().join(format!("terrarium-bakes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let rows = [
            "hut".to_string(),
            "pine".to_string(),
            "campfire".to_string(),
        ];
        let n = export_bakes(&dir, &rows).expect("exported");
        let all = bakes();
        let mut written = 0;
        for row in &rows {
            let es: Vec<&Entry> = all.iter().filter(|x| &x.row == row).collect();
            let sub = dir.join(assets::slug(row));
            let text = std::fs::read_to_string(sub.join("frames.txt")).unwrap();
            let lines: Vec<&str> = text.lines().collect();
            let first = es[0];
            assert_eq!(
                lines[0],
                format!("size {} {}", first.canvas.w, first.canvas.h),
                "{row}"
            );
            assert_eq!(
                lines[1],
                format!("foot {} {}", first.foot.0, first.foot.1),
                "{row}"
            );
            let names: Vec<&str> = first.layers.iter().map(|(n, _)| *n).collect();
            assert_eq!(lines[2], format!("layers {}", names.join(" ")), "{row}");
            let anim = assets::animation(row).map(|name| {
                let ms = vec!["125"; es.len()].join(" ");
                format!("anim {name} 00 {:02} {ms}", es.len() - 1)
            });
            assert_eq!(
                lines.len(),
                3 + es.len() + usize::from(anim.is_some()),
                "{row}: one line per frame, and one for its animation"
            );
            if let Some(a) = anim {
                assert_eq!(
                    lines[3 + es.len()],
                    a,
                    "{row}: the animation and its timing"
                );
            }
            for (i, x) in es.iter().enumerate() {
                assert_eq!(lines[3 + i], format!("frame {i:02} {}", x.label), "{row}");
                for (name, layer) in &x.layers {
                    let png = sub.join(format!("{i:02}-{name}.png"));
                    let bytes =
                        std::fs::read(&png).unwrap_or_else(|e| panic!("{}: {e}", png.display()));
                    let img =
                        macroquad::texture::Image::from_file_with_format(&bytes, None).unwrap();
                    assert_eq!((img.width as i32, img.height as i32), (layer.w, layer.h));
                    for (py, px) in [(x.foot.1, x.foot.0), (layer.h / 2, layer.w / 2)] {
                        let p = layer.get(px, py).unwrap();
                        let q = img.get_image_data()[(py * layer.w + px) as usize];
                        assert_eq!(q, p, "{row} / {} {name} at ({px}, {py})", x.label);
                    }
                }
                written += 1;
            }
        }
        assert_eq!(n, written);
        let _ = std::fs::remove_dir_all(&dir);
        let err = export_bakes(&dir, &["food pile".to_string()]).unwrap_err();
        assert!(err.contains("food pile"), "{err}");
        assert!(
            export_bakes(&dir, &["smoke".to_string()]).is_err(),
            "smoke has no bake to start from"
        );
        assert!(export_bakes(&dir, &["castle".to_string()]).is_err());
    }
}
