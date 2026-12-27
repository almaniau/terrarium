//! Chunk texture cache: bake each 32x32-tile chunk once, re-bake only when
//! its look changes (its revision, the season, or the land and worn paths
//! around it), draw only chunks on screen. Each chunk has a full, a half,
//! and a quarter-size texture so it is never shrunk on screen; far out,
//! [`MapView`] draws the whole world instead. Full-size textures (1 MiB
//! each) are capped, least recently drawn dropped first.

use macroquad::prelude::*;
use terrarium_core::time::Season;
use terrarium_core::{CHUNK_SIZE, World};

use super::ground::margin_key;
use super::lod::{self, Level};
use super::paint::{
    CHUNK_BYTES, CHUNK_PX, Field, MAP_PX, Painter, map_side, paint_map, paint_map_chunk,
};
use crate::camera::Camera;

#[derive(Clone, Copy, Debug, Default)]
pub struct ChunkStats {
    pub drawn: u32,
    pub baked_this_frame: u32,
    pub resident: u32,
}

/// Everything a baked chunk's look depends on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BakeKey {
    rev: u32,
    season: Season,
    margin: u64,
    /// The fields in it that look different this week.
    fields: u64,
}

pub struct ChunkCache {
    chunks_x: u32,
    chunks_y: u32,
    /// Full size, 16 texels per tile; capped at [`FULL_CAP`].
    fulls: Vec<Option<Texture2D>>,
    /// The same chunks at half and quarter size, box-filtered.
    halves: Vec<Option<Texture2D>>,
    quarters: Vec<Option<Texture2D>>,
    baked: Vec<Option<BakeKey>>,
    /// The frame each chunk was last on screen, for eviction.
    last_used: Vec<u64>,
    frame: u64,
    painter: Option<Painter>,
    /// The camp, for the fruit trees around it (W2).
    town: Option<u32>,
    /// What a dry week does to the fields, by tile.
    fields: Vec<Field>,
    /// Reused for every bake: no per-bake allocation.
    scratch: Vec<u8>,
    /// The same chunk with tree bodies, for the half and quarter sizes.
    wooded: Vec<u8>,
    pub stats: ChunkStats,
}

/// Full-size chunk textures (1 MiB each) kept at most, least recently drawn
/// evicted first: about 24 MiB of terrain (SPEC: under 150 MB in all).
pub const FULL_CAP: usize = 24;

/// Which full-size textures to drop so at most `cap` stay: the least
/// recently used first (`last_used`, a frame number per chunk), never one
/// in `keep` (what is on screen), even if that leaves more than `cap`.
pub fn evict(last_used: &[u64], resident: &[bool], keep: &[bool], cap: usize) -> Vec<usize> {
    let mut held: Vec<usize> = (0..resident.len()).filter(|&i| resident[i]).collect();
    let over = held.len().saturating_sub(cap);
    held.retain(|&i| !keep[i]);
    held.sort_by_key(|&i| (last_used[i], i));
    held.truncate(over);
    held
}

/// What the fields in and right around chunk `(cx, cy)` look like: 0 for
/// the way they always do.
fn fields_key(fields: &[Field], w: u32, (cx, cy): (u32, u32)) -> u64 {
    let near = |v: u32, c: u32| (c * CHUNK_SIZE..(c + 1) * CHUNK_SIZE + 2).contains(&(v + 1));
    let here = |f: &&Field| near(f.tile % w, cx) && near(f.tile / w, cy);
    let mix = |key: u64, f: &Field| {
        let one = u64::from(f.tile) << 1 | u64::from(f.dry) | 1 << 40;
        (key ^ one)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .rotate_left(23)
    };
    fields.iter().filter(here).fold(0, mix)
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
            fulls: vec![None; n],
            halves: vec![None; n],
            quarters: vec![None; n],
            baked: vec![None; n],
            last_used: vec![0; n],
            frame: 0,
            painter: None,
            town: None,
            fields: Vec::new(),
            scratch: vec![0; CHUNK_BYTES],
            wooded: vec![0; CHUNK_BYTES],
            stats: ChunkStats::default(),
        }
    }

    /// Where the camp is, so the woods around it bear fruit. A change
    /// repaints with a new painter on the next `update`.
    pub fn set_town(&mut self, town: Option<u32>) {
        if self.town != town {
            self.town = town;
            // Every chunk was painted for the old town.
            self.baked.fill(None);
        }
    }

    /// The fields that look different this week, by tile. The chunks they
    /// are in are painted again when they change.
    pub fn set_fields(&mut self, fields: Vec<Field>) {
        if self.fields != fields {
            self.fields = fields;
            if let Some(p) = &mut self.painter {
                p.set_fields(&self.fields);
            }
        }
    }

    /// Bake missing or stale chunks that are on screen, at most `budget` per
    /// call so a burst of terrain changes cannot cause a frame hitch.
    pub fn update(
        &mut self,
        world: &World,
        season: Season,
        paths: &[bool],
        cam: &Camera,
        screen: Vec2,
        budget: u32,
    ) {
        self.frame += 1;
        self.stats.baked_this_frame = 0;
        // Far out the map covers the terrain: nothing to bake.
        if lod::map_alpha(cam.scale) >= 1.0 {
            return;
        }
        if self
            .painter
            .as_ref()
            .is_none_or(|p| p.season() != season || p.town() != self.town)
        {
            let mut p = Painter::with_town(season, self.town);
            p.set_fields(&self.fields);
            self.painter = Some(p);
        }
        let Some(painter) = &self.painter else {
            return;
        };
        let level = lod::chunk_level(cam.real_scale());
        let mut baked = 0;
        let mut keep = vec![false; self.fulls.len()];
        let (x0, y0, x1, y1) = visible_chunks(cam, screen, self.chunks_x, self.chunks_y);
        for cy in y0..y1 {
            for cx in x0..x1 {
                let i = (cy * self.chunks_x + cx) as usize;
                self.last_used[i] = self.frame;
                keep[i] = level == Level::Full;
                let key = BakeKey {
                    rev: world.chunk_revision(cx, cy),
                    season,
                    margin: margin_key(world, paths, cx, cy),
                    fields: fields_key(&self.fields, world.width(), (cx, cy)),
                };
                let stale = self.baked[i] != Some(key);
                let wants_full = level == Level::Full && self.fulls[i].is_none();
                if !(stale || wants_full) || baked >= budget {
                    continue;
                }
                // Full size leaves the trees to sprites; the small sizes,
                // where villagers are too small to hide, keep them baked.
                painter.paint_chunk(world, paths, cx, cy, &mut self.scratch, &mut self.wooded);
                let half = lod::box_half(&self.wooded, CHUNK_PX, CHUNK_PX);
                let quarter = lod::box_half(&half, CHUNK_PX / 2, CHUNK_PX / 2);
                if level == Level::Full {
                    upload(
                        &mut self.fulls[i],
                        CHUNK_PX,
                        &self.scratch,
                        FilterMode::Nearest,
                    );
                } else {
                    // Not drawn at this zoom: drop it rather than keep it stale.
                    self.fulls[i] = None;
                }
                // The smaller sizes are drawn magnified up to 2x: smooth them.
                upload(&mut self.halves[i], CHUNK_PX / 2, &half, FilterMode::Linear);
                upload(
                    &mut self.quarters[i],
                    CHUNK_PX / 4,
                    &quarter,
                    FilterMode::Linear,
                );
                self.baked[i] = Some(key);
                baked += 1;
            }
        }
        let resident: Vec<bool> = self.fulls.iter().map(Option::is_some).collect();
        for i in evict(&self.last_used, &resident, &keep, FULL_CAP) {
            self.fulls[i] = None;
        }
        self.stats.baked_this_frame = baked;
        self.stats.resident = self.fulls.iter().flatten().count() as u32;
    }

    pub fn draw(&mut self, cam: &Camera, screen: Vec2) {
        self.stats.drawn = 0;
        if lod::map_alpha(cam.scale) >= 1.0 {
            return;
        }
        let level = lod::chunk_level(cam.real_scale());
        let (x0, y0, x1, y1) = visible_chunks(cam, screen, self.chunks_x, self.chunks_y);
        let cs = CHUNK_SIZE as f32;
        let mut drawn = 0;
        for cy in y0..y1 {
            for cx in x0..x1 {
                let i = (cy * self.chunks_x + cx) as usize;
                // The size for this zoom; while it waits to be baked, a
                // smaller one stands in rather than a hole.
                let tex = match level {
                    Level::Full => self.fulls[i].as_ref().or(self.halves[i].as_ref()),
                    Level::Half => self.halves[i].as_ref(),
                    Level::Quarter => self.quarters[i].as_ref(),
                };
                let Some(tex) = tex.or(self.quarters[i].as_ref()) else {
                    continue;
                };
                // Round both edges to whole pixels so neighbors share a seam
                // exactly and no gaps flicker during pan/zoom.
                let a = cam.on_pixel(vec2(cx as f32 * cs, cy as f32 * cs), screen);
                let b = cam.on_pixel(vec2((cx + 1) as f32 * cs, (cy + 1) as f32 * cs), screen);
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

fn upload(slot: &mut Option<Texture2D>, side: u32, bytes: &[u8], filter: FilterMode) {
    match slot {
        Some(t) => t.update_from_bytes(side, side, bytes),
        None => {
            let t = Texture2D::from_rgba8(side as u16, side as u16, bytes);
            t.set_filter(filter);
            *slot = Some(t);
        }
    }
}

/// The far view: the whole world as one hand-styled map, faded in over the
/// terrain as the camera zooms out (see [`lod::map_alpha`]).
pub struct MapView {
    pixels: Vec<u8>,
    texture: Option<Texture2D>,
    season: Option<Season>,
    revs: Vec<u32>,
    chunks_x: u32,
    size: Vec2,
}

impl MapView {
    pub fn new(world: &World) -> Self {
        let side = map_side(world);
        Self {
            pixels: vec![0; (side * world.height() * MAP_PX * 4) as usize],
            texture: None,
            season: None,
            revs: vec![0; (world.chunks_x() * world.chunks_y()) as usize],
            chunks_x: world.chunks_x(),
            size: vec2(world.width() as f32, world.height() as f32),
        }
    }

    /// Keeps the map current, only while it can be seen: a new season
    /// repaints it all, a changed chunk repaints just that chunk.
    pub fn update(&mut self, world: &World, season: Season, cam: &Camera) {
        if lod::map_alpha(cam.scale) <= 0.0 {
            return;
        }
        let mut changed = false;
        if self.season != Some(season) {
            paint_map(world, season, &mut self.pixels);
            for (i, r) in self.revs.iter_mut().enumerate() {
                let i = i as u32;
                *r = world.chunk_revision(i % self.chunks_x, i / self.chunks_x);
            }
            self.season = Some(season);
            changed = true;
        } else {
            for (i, r) in self.revs.iter_mut().enumerate() {
                let (cx, cy) = (i as u32 % self.chunks_x, i as u32 / self.chunks_x);
                let now = world.chunk_revision(cx, cy);
                if *r != now {
                    paint_map_chunk(world, season, cx, cy, &mut self.pixels);
                    *r = now;
                    changed = true;
                }
            }
        }
        if changed || self.texture.is_none() {
            let (w, h) = (map_side(world), world.height() * MAP_PX);
            match &self.texture {
                Some(t) => t.update_from_bytes(w, h, &self.pixels),
                None => {
                    let t = Texture2D::from_rgba8(w as u16, h as u16, &self.pixels);
                    // Drawn between 3 and 6 px per tile from 4 texels per
                    // tile: close to 1:1, so smoothing keeps it calm.
                    t.set_filter(FilterMode::Linear);
                    self.texture = Some(t);
                }
            }
        }
    }

    pub fn draw(&self, cam: &Camera, screen: Vec2) {
        let alpha = lod::map_alpha(cam.scale);
        let Some(tex) = &self.texture else {
            return;
        };
        if alpha <= 0.0 {
            return;
        }
        let a = cam.on_pixel(Vec2::ZERO, screen);
        let b = cam.on_pixel(self.size, screen);
        draw_texture_ex(
            tex,
            a.x,
            a.y,
            Color::new(1.0, 1.0, 1.0, alpha),
            DrawTextureParams {
                dest_size: Some(b - a),
                ..Default::default()
            },
        );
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
    fn eviction_drops_the_least_recently_used_first() {
        let used = [5, 1, 9, 3, 7, 2];
        let resident = [true; 6];
        let keep = [false; 6];
        assert_eq!(evict(&used, &resident, &keep, 6), Vec::<usize>::new());
        assert_eq!(evict(&used, &resident, &keep, 4), vec![1, 5]);
        assert_eq!(evict(&used, &resident, &keep, 2), vec![1, 5, 3, 0]);
    }

    #[test]
    fn eviction_skips_chunks_that_are_not_resident() {
        let used = [5, 1, 9, 3];
        let resident = [true, false, true, true];
        assert_eq!(evict(&used, &resident, &[false; 4], 2), vec![3]);
    }

    #[test]
    fn eviction_keeps_the_visible_set_even_over_the_cap() {
        let used = [5, 1, 9, 3, 7, 2];
        let resident = [true; 6];
        let keep = [false, true, true, true, false, false];
        assert_eq!(evict(&used, &resident, &keep, 2), vec![5, 0, 4]);
        assert_eq!(evict(&used, &resident, &[true; 6], 2), Vec::<usize>::new());
    }

    #[test]
    fn zoomed_in_view_covers_few_chunks() {
        let cam = Camera::new(vec2(128.0, 128.0), 40.0);
        let (x0, y0, x1, y1) = visible_chunks(&cam, vec2(1280.0, 720.0), 8, 8);
        assert!((x1 - x0) * (y1 - y0) <= 4);
    }
}
