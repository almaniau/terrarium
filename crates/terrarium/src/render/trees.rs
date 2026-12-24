//! The woods' trees as sprites at full size (W1b), so a villager walking
//! behind a tree goes behind its canopy. One atlas per season holds every
//! look at every stage (W2), trunks on one row and crowns on the next, so a
//! crown can lean in the wind over a still trunk. The half and quarter
//! sizes keep their trees baked in, still.

use std::collections::HashMap;

use macroquad::prelude::*;
use terrarium_core::time::Season;

use crate::art::homes;
use crate::art::kit::{self, Stage};
use crate::camera::Camera;
use crate::render::paint::{Painter, Stand, TILE_PX, art_index};

/// How far a tree's crown leans at `t`, in texels: a gust wave rolling
/// across the land plus a flutter, so neighbors never move in step.
/// Stumps have no crown to lean.
pub fn lean(s: &Stand, t: f32) -> i32 {
    if s.stage == Stage::Stump {
        return 0;
    }
    let tile = TILE_PX as i32;
    kit::canopy_sway(s.foot.0.div_euclid(tile), s.foot.1.div_euclid(tile), t)
}

pub struct TreeSprites {
    season: Option<Season>,
    atlas: Option<Texture2D>,
    /// Per tree table entry (`art_index`): its frame's left edge in the
    /// atlas, size, and foot. Trunks are on row 0, crowns below them.
    looks: Vec<(f32, Vec2, (i32, i32))>,
    /// Height of a row.
    row: f32,
    /// The light around each look, once one is needed.
    rims: HashMap<usize, Texture2D>,
}

impl Default for TreeSprites {
    fn default() -> Self {
        Self::new()
    }
}

impl TreeSprites {
    pub fn new() -> TreeSprites {
        TreeSprites {
            season: None,
            atlas: None,
            looks: Vec::new(),
            row: 0.0,
            rims: HashMap::new(),
        }
    }

    /// Bake the season's looks into one texture, once per season.
    pub fn prepare(&mut self, season: Season) {
        if self.season == Some(season) {
            return;
        }
        let painter = Painter::new(season);
        let arts: Vec<_> = (0..Painter::TREE_LOOKS_ALL)
            .map(|k| painter.tree_art(k))
            .collect();
        let w: i32 = arts.iter().map(|a| a.canopy.w).sum();
        let h = arts.iter().map(|a| a.canopy.h).max().unwrap_or(1);
        let mut sheet = crate::art::canvas::Canvas::new(w, 2 * h);
        let mut x = 0;
        self.looks.clear();
        for a in arts {
            sheet.draw(&a.trunk, x, 0);
            sheet.draw(&a.canopy, x, h);
            self.looks
                .push((x as f32, vec2(a.canopy.w as f32, a.canopy.h as f32), a.foot));
            x += a.canopy.w;
        }
        let tex = Texture2D::from_rgba8(w as u16, (2 * h) as u16, &sheet.rgba());
        tex.set_filter(FilterMode::Nearest);
        self.atlas = Some(tex);
        self.row = h as f32;
        self.season = Some(season);
        self.rims.clear();
    }

    /// Paint the light around `s`, once a season.
    pub fn prepare_rim(&mut self, s: &Stand) {
        let Some(season) = self.season else { return };
        let k = art_index(s.look, s.stage);
        self.rims.entry(k).or_insert_with(|| {
            let painter = Painter::new(season);
            let a = painter.tree_art(k);
            let mut whole = a.trunk.clone();
            whole.draw(&a.canopy, 0, 0);
            let c = homes::rim(&whole);
            let tex = Texture2D::from_rgba8(c.w as u16, c.h as u16, &c.rgba());
            tex.set_filter(FilterMode::Nearest);
            tex
        });
    }

    /// The light around a tree, to stand behind it.
    pub fn draw_rim(&self, s: &Stand, t: f32, cam: &Camera, screen: Vec2) {
        let k = art_index(s.look, s.stage);
        let (Some(tex), Some(&(_, size, foot))) = (self.rims.get(&k), self.looks.get(k)) else {
            return;
        };
        let (rim, tile) = (homes::RIM, TILE_PX as f32);
        let at = |at: i32, foot: i32| (at - foot - rim) as f32 / tile;
        let a = cam.on_pixel(vec2(at(s.foot.0, foot.0), at(s.foot.1, foot.1)), screen);
        let texel = cam.scale / tile;
        let dx = cam.pixel(vec2(lean(s, t) as f32 * texel, 0.0)).x;
        let params = DrawTextureParams {
            dest_size: Some((size + 2.0 * rim as f32) * texel),
            ..Default::default()
        };
        draw_texture_ex(tex, a.x + dx, a.y, WHITE, params);
    }

    /// Draw a tree at `t` seconds: its trunk, then its crown leaning with
    /// the wind.
    pub fn draw(&self, s: &Stand, t: f32, cam: &Camera, screen: Vec2) {
        let k = art_index(s.look, s.stage);
        let (Some(atlas), Some(&(left, size, foot))) = (&self.atlas, self.looks.get(k)) else {
            return;
        };
        let tile = TILE_PX as f32;
        let top_left = vec2(
            (s.foot.0 - foot.0) as f32 / tile,
            (s.foot.1 - foot.1) as f32 / tile,
        );
        let a = cam.on_pixel(top_left, screen);
        let texel = cam.scale / tile;
        for (row, dx) in [(0.0, 0.0), (self.row, lean(s, t) as f32 * texel)] {
            draw_texture_ex(
                atlas,
                a.x + cam.pixel(vec2(dx, 0.0)).x,
                a.y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(size * texel),
                    source: Some(Rect::new(left, row, size.x, size.y)),
                    ..Default::default()
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::kit::Stage;

    fn at(x: i32, y: i32, stage: Stage) -> Stand {
        let t = TILE_PX as i32;
        Stand {
            tile: 0,
            look: 0,
            stage,
            foot: (x * t + 8, y * t + 12),
        }
    }

    #[test]
    fn crowns_lean_at_most_a_texel_and_not_in_step() {
        let (mut moved, mut apart) = (false, false);
        for k in 0..400 {
            let t = k as f32 * 0.05;
            for x in 0..24 {
                for stage in [Stage::Sapling, Stage::Young, Stage::Full] {
                    let a = lean(&at(x, 5, stage), t);
                    assert!(a.abs() <= 1, "{a} at x {x}, t {t}");
                    moved |= a != 0;
                }
                let a = lean(&at(x, 5, Stage::Full), t);
                apart |= a != lean(&at(x + 12, 5, Stage::Full), t);
                assert_eq!(lean(&at(x, 5, Stage::Stump), t), 0, "stumps stand still");
            }
        }
        assert!(moved, "the woods never sway");
        assert!(apart, "the whole wood sways in step");
    }
}
