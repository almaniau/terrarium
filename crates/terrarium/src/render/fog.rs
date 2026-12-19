//! The fog over land nobody has seen yet (explore and fog, P3).

use terrarium_core::World;

/// Tiles into the fog at which it is as thick as it gets.
pub const THICK: u8 = 8;

/// How deep in the fog each tile of a block lies: 0 on known land, else the
/// tiles to the nearest known one, up to [`THICK`]. `x0`, `y0` is the block's
/// top-left tile.
pub fn depths(_world: &World, _x0: u32, _y0: u32, w: u32, h: u32) -> Vec<u8> {
    vec![0; (w * h) as usize]
}

/// What the fog looks like now: depths that ease toward the true ones, so
/// land is uncovered gently.
pub struct FogField {
    size: (u32, u32),
    /// Depth in steps of 1 / [`FINE`] tile, as shown.
    shown: Vec<u8>,
}

/// Steps per tile of depth in what is shown.
pub const FINE: u8 = 30;

impl FogField {
    pub fn new(world: &World) -> FogField {
        FogField {
            size: (world.width(), world.height()),
            shown: vec![0; world.len()],
        }
    }

    /// Follow the known land and ease by `dt` seconds. Returns the chunks
    /// whose look changed.
    pub fn update(&mut self, _world: &World, _dt: f32) -> Vec<(u32, u32)> {
        Vec::new()
    }

    /// Whether any fog lies over the tiles from (`x0`, `y0`) up to (`x1`,
    /// `y1`), that row and column left out.
    pub fn over(&self, _x0: u32, _y0: u32, _x1: u32, _y1: u32) -> bool {
        let _ = (self.size, &self.shown);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrarium_core::{CHUNK_SIZE, SimConfig, SimState};

    fn sim() -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let sim = SimState::new(42, &cfg).unwrap();
        (cfg, sim)
    }

    /// The distance to the nearest known tile, looked up the slow way.
    fn slow(w: &World, x: u32, y: u32) -> f32 {
        let r = i64::from(THICK) + 1;
        let mut best = f32::from(THICK);
        for dy in -r..=r {
            for dx in -r..=r {
                let (nx, ny) = (i64::from(x) + dx, i64::from(y) + dy);
                let on =
                    nx >= 0 && ny >= 0 && nx < i64::from(w.width()) && ny < i64::from(w.height());
                if on && w.is_known(w.idx(nx as u32, ny as u32)) {
                    best = best.min(((dx * dx + dy * dy) as f32).sqrt());
                }
            }
        }
        best
    }

    #[test]
    fn fog_never_lies_on_known_land_and_is_thick_away_from_it() {
        let (_, s) = sim();
        let w = &s.world;
        let d = depths(w, 0, 0, w.width(), w.height());
        let mut deep = 0;
        for (i, &d) in d.iter().enumerate() {
            assert_eq!(d == 0, w.is_known(i), "tile {i}");
            deep += usize::from(d == THICK * FINE);
        }
        assert!(deep > w.len() / 2, "{deep} tiles in thick fog");
    }

    #[test]
    fn the_fog_thickens_evenly_in_every_direction() {
        let (_, s) = sim();
        let w = &s.world;
        let (ox, oy) = w.origin();
        // Around a corner of the home island, where a lazy distance shows.
        let d = depths(w, ox - 12, oy - 12, 24, 24);
        for y in 0..24 {
            for x in 0..24 {
                let got = f32::from(d[(y * 24 + x) as usize]) / f32::from(FINE);
                let want = slow(w, ox - 12 + x, oy - 12 + y);
                assert!((got - want).abs() < 0.6, "({x}, {y}): {got}, not {want}");
            }
        }
    }

    #[test]
    fn a_block_of_fog_is_its_window_of_the_whole() {
        let (_, s) = sim();
        let w = &s.world;
        let all = depths(w, 0, 0, w.width(), w.height());
        let (ox, oy) = w.origin();
        let (x0, y0) = (ox - 20, oy + 90);
        let part = depths(w, x0, y0, 32, 32);
        for y in 0..32 {
            for x in 0..32 {
                let whole = all[w.idx(x0 + x, y0 + y)];
                assert_eq!(part[(y * 32 + x) as usize], whole, "({x}, {y})");
            }
        }
    }

    #[test]
    fn a_world_with_nothing_hidden_has_no_fog() {
        let cfg = SimConfig::embedded().unwrap();
        let w = terrarium_core::worldgen::generate(42, &cfg.worldgen).unwrap();
        let f = FogField::new(&w);
        assert!(!f.over(0, 0, w.width(), w.height()));
    }

    #[test]
    fn found_land_is_uncovered_gently_and_then_matches_the_known_land() {
        let (cfg, mut s) = sim();
        let mut f = FogField::new(&s.world);
        let (ww, wh) = (s.world.width(), s.world.height());
        assert!(f.over(0, 0, ww, wh), "a new world starts under fog");
        let (ox, oy) = s.world.origin();
        assert!(!f.over(ox, oy, ox + ww / 3, oy + wh / 3), "home is clear");
        assert!(f.update(&s.world, 1.0).is_empty(), "nothing has changed");

        let before = s.world.clone();
        s.quiet_day(&cfg);
        let first = f.update(&s.world, 0.05);
        assert!(!first.is_empty(), "explorers found land");
        let found: Vec<usize> = (0..s.world.len())
            .filter(|&i| s.world.is_known(i) && !before.is_known(i))
            .collect();
        assert!(!found.is_empty());
        assert!(
            found.iter().any(|&i| f.shown[i] > 0),
            "the fog does not vanish at once"
        );
        for _ in 0..200 {
            f.update(&s.world, 0.05);
        }
        assert_eq!(
            f.shown,
            depths(&s.world, 0, 0, ww, wh),
            "and then it is gone"
        );
        assert!(f.update(&s.world, 0.05).is_empty(), "nothing left to do");
        for (cx, cy) in first {
            assert!(cx * CHUNK_SIZE < ww && cy * CHUNK_SIZE < wh);
        }
    }
}
