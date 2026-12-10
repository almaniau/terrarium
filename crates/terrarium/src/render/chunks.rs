//! Chunk texture cache: bake each 32x32-tile chunk once, re-bake only when the
//! world bumps that chunk's revision, draw only chunks on screen.

use macroquad::prelude::*;
use terrarium_core::time::Season;
use terrarium_core::{CHUNK_SIZE, World};

use super::paint::{CHUNK_BYTES, CHUNK_PX, TILE_PX, paint_chunk};
use crate::camera::Camera;

#[derive(Clone, Copy, Debug, Default)]
pub struct ChunkStats {
    pub drawn: u32,
    pub baked_this_frame: u32,
    pub resident: u32,
}

pub struct ChunkCache {
    chunks_x: u32,
    chunks_y: u32,
    textures: Vec<Option<Texture2D>>,
    baked_rev: Vec<u32>,
    /// Reused for every bake: no per-bake allocation.
    scratch: Vec<u8>,
    filter: FilterMode,
    pub stats: ChunkStats,
}

/// Visible chunk range as (x0, y0, x1, y1), half-open.
pub fn visible_chunks(
    cam: &Camera,
    screen: Vec2,
    chunks_x: u32,
    chunks_y: u32,
) -> (u32, u32, u32, u32) {
    let (min, max) = cam.visible_world(screen);
    let cs = CHUNK_SIZE as f32;
    let lo = |v: f32, n: u32| ((v / cs).floor().max(0.0) as u32).min(n);
    let hi = |v: f32, n: u32| ((v / cs).ceil().max(0.0) as u32).min(n);
    (
        lo(min.x, chunks_x),
        lo(min.y, chunks_y),
        hi(max.x, chunks_x),
        hi(max.y, chunks_y),
    )
}

impl ChunkCache {
    pub fn new(world: &World) -> Self {
        let n = (world.chunks_x() * world.chunks_y()) as usize;
        Self {
            chunks_x: world.chunks_x(),
            chunks_y: world.chunks_y(),
            textures: vec![None; n],
            baked_rev: vec![0; n],
            scratch: vec![0; CHUNK_BYTES],
            filter: FilterMode::Nearest,
            stats: ChunkStats::default(),
        }
    }

    /// Bake missing or stale chunks that are on screen, at most `budget` per
    /// call so a burst of terrain changes cannot cause a frame hitch.
    pub fn update(
        &mut self,
        world: &World,
        season: Season,
        cam: &Camera,
        screen: Vec2,
        budget: u32,
    ) {
        // Minified nearest sampling shimmers; switch to linear below 1:1.
        let want = if cam.scale < TILE_PX as f32 {
            FilterMode::Linear
        } else {
            FilterMode::Nearest
        };
        if want != self.filter {
            self.filter = want;
            for t in self.textures.iter().flatten() {
                t.set_filter(want);
            }
        }

        let mut baked = 0;
        let (x0, y0, x1, y1) = visible_chunks(cam, screen, self.chunks_x, self.chunks_y);
        'outer: for cy in y0..y1 {
            for cx in x0..x1 {
                if baked >= budget {
                    break 'outer;
                }
                let i = (cy * self.chunks_x + cx) as usize;
                let rev = world.chunk_revision(cx, cy);
                if self.textures[i].is_some() && self.baked_rev[i] == rev {
                    continue;
                }
                paint_chunk(world, season, cx, cy, &mut self.scratch);
                match &self.textures[i] {
                    Some(t) => t.update_from_bytes(CHUNK_PX, CHUNK_PX, &self.scratch),
                    None => {
                        let t =
                            Texture2D::from_rgba8(CHUNK_PX as u16, CHUNK_PX as u16, &self.scratch);
                        t.set_filter(self.filter);
                        self.textures[i] = Some(t);
                    }
                }
                self.baked_rev[i] = rev;
                baked += 1;
            }
        }
        self.stats.baked_this_frame = baked;
        self.stats.resident = self.textures.iter().flatten().count() as u32;
    }

    pub fn draw(&mut self, cam: &Camera, screen: Vec2) {
        let (x0, y0, x1, y1) = visible_chunks(cam, screen, self.chunks_x, self.chunks_y);
        let cs = CHUNK_SIZE as f32;
        let mut drawn = 0;
        for cy in y0..y1 {
            for cx in x0..x1 {
                let Some(tex) = &self.textures[(cy * self.chunks_x + cx) as usize] else {
                    continue;
                };
                // Round both edges to whole pixels so neighbors share a seam
                // exactly and no gaps flicker during pan/zoom.
                let a = cam
                    .world_to_screen(vec2(cx as f32 * cs, cy as f32 * cs), screen)
                    .round();
                let b = cam
                    .world_to_screen(vec2((cx + 1) as f32 * cs, (cy + 1) as f32 * cs), screen)
                    .round();
                draw_texture_ex(
                    tex,
                    a.x,
                    a.y,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(b - a),
                        ..Default::default()
                    },
                );
                drawn += 1;
            }
        }
        self.stats.drawn = drawn;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_range_is_clamped_to_world() {
        let cam = Camera::new(vec2(0.0, 0.0), 2.0);
        let r = visible_chunks(&cam, vec2(1280.0, 720.0), 8, 8);
        assert_eq!((r.0, r.1), (0, 0));
        assert!(r.2 <= 8 && r.3 <= 8);
    }

    #[test]
    fn zoomed_in_view_covers_few_chunks() {
        let cam = Camera::new(vec2(128.0, 128.0), 40.0);
        let (x0, y0, x1, y1) = visible_chunks(&cam, vec2(1280.0, 720.0), 8, 8);
        assert!((x1 - x0) * (y1 - y0) <= 4);
    }
}
