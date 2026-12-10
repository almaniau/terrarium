//! Tile grid stored as struct-of-arrays, chunked for rendering invalidation.

use serde::{Deserialize, Serialize};

use crate::hash::Fnv64;
use crate::terrain::{Resource, Terrain};

/// Tiles per chunk side.
pub const CHUNK_SIZE: u32 = 32;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World {
    width: u32,
    height: u32,
    /// 0..=255, quantized at generation time so the sim never touches floats.
    elevation: Vec<u8>,
    moisture: Vec<u8>,
    terrain: Vec<Terrain>,
    resource: Vec<Resource>,
    /// Bumped whenever a chunk's tiles change. Render-side invalidation only:
    /// not saved and not part of the world hash.
    #[serde(skip)]
    chunk_rev: Vec<u32>,
}

#[derive(Debug, thiserror::Error)]
#[error("invalid world data: {0}")]
pub struct WorldError(String);

impl World {
    pub fn new(
        width: u32,
        height: u32,
        elevation: Vec<u8>,
        moisture: Vec<u8>,
        terrain: Vec<Terrain>,
        resource: Vec<Resource>,
    ) -> Result<Self, WorldError> {
        let mut w = Self {
            width,
            height,
            elevation,
            moisture,
            terrain,
            resource,
            chunk_rev: Vec::new(),
        };
        w.validate()?;
        Ok(w)
    }

    /// Check invariants and rebuild derived state. Call after deserializing.
    pub fn validate(&mut self) -> Result<(), WorldError> {
        if self.width == 0 || self.height == 0 {
            return Err(WorldError("zero dimension".into()));
        }
        if !self.width.is_multiple_of(CHUNK_SIZE) || !self.height.is_multiple_of(CHUNK_SIZE) {
            return Err(WorldError(format!(
                "{}x{} is not a multiple of chunk size {CHUNK_SIZE}",
                self.width, self.height
            )));
        }
        let n = (self.width as usize) * (self.height as usize);
        let lens = [
            self.elevation.len(),
            self.moisture.len(),
            self.terrain.len(),
            self.resource.len(),
        ];
        if lens.iter().any(|&l| l != n) {
            return Err(WorldError(format!("layer lengths {lens:?}, expected {n}")));
        }
        self.chunk_rev = vec![0; (self.chunks_x() * self.chunks_y()) as usize];
        Ok(())
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn len(&self) -> usize {
        self.terrain.len()
    }

    pub fn is_empty(&self) -> bool {
        self.terrain.is_empty()
    }

    pub fn chunks_x(&self) -> u32 {
        self.width / CHUNK_SIZE
    }

    pub fn chunks_y(&self) -> u32 {
        self.height / CHUNK_SIZE
    }

    #[inline]
    pub fn idx(&self, x: u32, y: u32) -> usize {
        debug_assert!(x < self.width && y < self.height);
        (y as usize) * (self.width as usize) + x as usize
    }

    #[inline]
    pub fn xy(&self, idx: usize) -> (u32, u32) {
        let w = self.width as usize;
        ((idx % w) as u32, (idx / w) as u32)
    }

    pub fn terrain_at(&self, idx: usize) -> Terrain {
        self.terrain[idx]
    }

    pub fn elevation_at(&self, idx: usize) -> u8 {
        self.elevation[idx]
    }

    pub fn moisture_at(&self, idx: usize) -> u8 {
        self.moisture[idx]
    }

    pub fn resource_at(&self, idx: usize) -> Resource {
        self.resource[idx]
    }

    pub fn terrain(&self, x: u32, y: u32) -> Terrain {
        self.terrain[self.idx(x, y)]
    }

    pub fn set_terrain(&mut self, idx: usize, t: Terrain) {
        if self.terrain[idx] != t {
            self.terrain[idx] = t;
            self.touch(idx);
        }
    }

    pub fn set_resource(&mut self, idx: usize, r: Resource) {
        if self.resource[idx] != r {
            self.resource[idx] = r;
            self.touch(idx);
        }
    }

    fn touch(&mut self, idx: usize) {
        let (x, y) = self.xy(idx);
        let c = ((y / CHUNK_SIZE) * self.chunks_x() + x / CHUNK_SIZE) as usize;
        self.chunk_rev[c] = self.chunk_rev[c].wrapping_add(1);
    }

    pub fn chunk_revision(&self, cx: u32, cy: u32) -> u32 {
        self.chunk_rev[(cy * self.chunks_x() + cx) as usize]
    }

    /// 4-neighborhood indices in fixed order (N, E, S, W). Fixed order keeps
    /// tie-breaking deterministic.
    pub fn neighbors4(&self, idx: usize) -> impl Iterator<Item = usize> + use<> {
        let (x, y) = self.xy(idx);
        let (w, h) = (self.width, self.height);
        let width = w as usize;
        [
            (y > 0).then(|| idx - width),
            (x + 1 < w).then(|| idx + 1),
            (y + 1 < h).then(|| idx + width),
            (x > 0).then(|| idx - 1),
        ]
        .into_iter()
        .flatten()
    }

    pub fn hash_into(&self, h: &mut Fnv64) {
        h.u32(self.width);
        h.u32(self.height);
        h.bytes(&self.elevation);
        h.bytes(&self.moisture);
        for &t in &self.terrain {
            h.bytes(&[t as u8]);
        }
        for &r in &self.resource {
            h.bytes(&[r as u8]);
        }
    }

    pub fn hash(&self) -> u64 {
        let mut h = Fnv64::new();
        self.hash_into(&mut h);
        h.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(w: u32, h: u32) -> World {
        let n = (w * h) as usize;
        World::new(
            w,
            h,
            vec![0; n],
            vec![0; n],
            vec![Terrain::Grass; n],
            vec![Resource::None; n],
        )
        .unwrap()
    }

    #[test]
    fn rejects_mismatched_layers() {
        let r = World::new(32, 32, vec![0; 10], vec![], vec![], vec![]);
        assert!(r.is_err());
    }

    #[test]
    fn set_terrain_bumps_only_its_chunk() {
        let mut w = flat(64, 64);
        let i = w.idx(40, 5); // chunk (1, 0)
        w.set_terrain(i, Terrain::Forest);
        assert_eq!(w.chunk_revision(1, 0), 1);
        assert_eq!(w.chunk_revision(0, 0), 0);
        // No-op writes do not invalidate.
        w.set_terrain(i, Terrain::Forest);
        assert_eq!(w.chunk_revision(1, 0), 1);
    }

    #[test]
    fn neighbors_respect_edges() {
        let w = flat(32, 32);
        assert_eq!(w.neighbors4(w.idx(0, 0)).count(), 2);
        assert_eq!(w.neighbors4(w.idx(5, 0)).count(), 3);
        assert_eq!(w.neighbors4(w.idx(5, 5)).count(), 4);
    }
}
