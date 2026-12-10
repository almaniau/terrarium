//! Uniform-grid spatial hash for "who is near this tile" queries. Rebuilt
//! every tick from villager positions; results come back in a fixed order
//! (cell row-major, then insertion order) so callers stay deterministic.

pub struct SpatialHash {
    cell: u32,
    cols: u32,
    rows: u32,
    world_w: u32,
    /// Per cell: (villager index, tile).
    cells: Vec<Vec<(u32, u32)>>,
}

impl SpatialHash {
    pub fn new(world_w: u32, world_h: u32, cell: u32) -> Self {
        let cols = world_w.div_ceil(cell);
        let rows = world_h.div_ceil(cell);
        Self {
            cell,
            cols,
            rows,
            world_w,
            cells: (0..cols * rows).map(|_| Vec::new()).collect(),
        }
    }

    /// Replace contents. Inner vectors keep their capacity, so steady-state
    /// rebuilds do not allocate.
    pub fn rebuild(&mut self, items: impl Iterator<Item = (u32, u32)>) {
        for c in &mut self.cells {
            c.clear();
        }
        for (index, tile) in items {
            let c = self.cell_of(tile);
            self.cells[c].push((index, tile));
        }
    }

    fn cell_of(&self, tile: u32) -> usize {
        let (x, y) = (tile % self.world_w, tile / self.world_w);
        ((y / self.cell) * self.cols + x / self.cell) as usize
    }

    /// Append (index, tile) of everything within Chebyshev `radius` tiles.
    pub fn query(&self, tile: u32, radius: u32, out: &mut Vec<(u32, u32)>) {
        let (x, y) = (tile % self.world_w, tile / self.world_w);
        let cx0 = x.saturating_sub(radius) / self.cell;
        let cy0 = y.saturating_sub(radius) / self.cell;
        let cx1 = ((x + radius) / self.cell).min(self.cols - 1);
        let cy1 = ((y + radius) / self.cell).min(self.rows - 1);
        for cy in cy0..=cy1 {
            for cx in cx0..=cx1 {
                for &(i, t) in &self.cells[(cy * self.cols + cx) as usize] {
                    let (tx, ty) = (t % self.world_w, t / self.world_w);
                    if tx.abs_diff(x) <= radius && ty.abs_diff(y) <= radius {
                        out.push((i, t));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::SplitMix64;

    #[test]
    fn matches_brute_force() {
        let (w, h) = (64u32, 48u32);
        let mut rng = SplitMix64::new(11);
        let items: Vec<(u32, u32)> = (0..200).map(|i| (i, rng.below(w * h))).collect();
        let mut s = SpatialHash::new(w, h, 16);
        s.rebuild(items.iter().copied());
        for probe in [0u32, 5 * w + 5, 30 * w + 40, w * h - 1] {
            for r in [0u32, 1, 3, 20] {
                let mut got = Vec::new();
                s.query(probe, r, &mut got);
                let (px, py) = (probe % w, probe / w);
                let mut want: Vec<_> = items
                    .iter()
                    .copied()
                    .filter(|&(_, t)| (t % w).abs_diff(px) <= r && (t / w).abs_diff(py) <= r)
                    .collect();
                got.sort();
                want.sort();
                assert_eq!(got, want, "probe {probe} r {r}");
            }
        }
    }
}
