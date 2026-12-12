//! The woods' trees as sprites at full size (W1b), so a villager walking
//! behind a tree goes behind its canopy. One atlas per season holds every
//! baked look; the half and quarter sizes keep their trees baked in.

use macroquad::prelude::*;
use terrarium_core::time::Season;

use crate::camera::Camera;
use crate::render::paint::{Painter, Stand, TILE_PX};

/// How far a tree's crown leans at `t`, in texels: a gust wave rolling
/// across the land plus a flutter, so neighbors never move in step.
/// Stumps have no crown to lean.
pub fn lean(s: &Stand, t: f32) -> i32 {
    let _ = (s, t);
    todo!()
}

pub struct TreeSprites {
    season: Option<Season>,
    atlas: Option<Texture2D>,
    /// Per look: its frame's left edge in the atlas, size, and foot.
    looks: Vec<(f32, Vec2, (i32, i32))>,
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
        let mut sheet = crate::art::canvas::Canvas::new(w, h);
        let mut x = 0;
        self.looks.clear();
        for a in arts {
            sheet.draw(&a.trunk, x, 0);
            sheet.draw(&a.canopy, x, 0);
            self.looks
                .push((x as f32, vec2(a.canopy.w as f32, a.canopy.h as f32), a.foot));
            x += a.canopy.w;
        }
        let tex = Texture2D::from_rgba8(w as u16, h as u16, &sheet.rgba());
        tex.set_filter(FilterMode::Nearest);
        self.atlas = Some(tex);
        self.season = Some(season);
    }

    pub fn draw(&self, s: &Stand, cam: &Camera, screen: Vec2) {
        let (Some(atlas), Some(&(left, size, foot))) = (&self.atlas, self.looks.get(s.look)) else {
            return;
        };
        let t = TILE_PX as f32;
        let top_left = vec2(
            (s.foot.0 - foot.0) as f32 / t,
            (s.foot.1 - foot.1) as f32 / t,
        );
        let a = cam.world_to_screen(top_left, screen).round();
        draw_texture_ex(
            atlas,
            a.x,
            a.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(size * cam.scale / t),
                source: Some(Rect::new(left, 0.0, size.x, size.y)),
                ..Default::default()
            },
        );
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
