//! Levels of detail by zoom, so the world stays readable however far out the
//! camera goes. Close up, everything is drawn in full. In the middle, the
//! terrain uses a half- or quarter-size texture so no texture is ever
//! shrunk (shrinking pixel art without mipmaps is what made it speckle). Far out, a hand-styled
//! map of the whole world fades in over the terrain. Pure math, no GPU.

use macroquad::prelude::FilterMode;

#[cfg(test)]
use super::paint::TILE_PX;

/// Screen pixels per tile from which the full diorama is drawn.
pub const CLOSE_FROM: f32 = 12.0;
/// Below this, the map view takes over.
pub const FAR_BELOW: f32 = 5.0;
/// The map fades in from here down...
pub const FADE_FROM: f32 = 6.0;
/// ...and is fully shown from here down.
pub const FADE_TO: f32 = 4.0;
/// Below this many real pixels per tile, terrain chunks draw from their
/// half-size texture: the full
/// one has 16 texels per tile.
pub const HALF_BELOW: f32 = 16.0;
/// Below this, terrain chunks draw from their quarter-size texture.
pub const QUARTER_BELOW: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Close,
    Middle,
    Far,
}

pub fn tier(scale: f32) -> Tier {
    if scale >= CLOSE_FROM {
        Tier::Close
    } else if scale >= FAR_BELOW {
        Tier::Middle
    } else {
        Tier::Far
    }
}

/// How opaque the map view is at this zoom: 0 close up, 1 far out, eased
/// in between so it never pops.
pub fn map_alpha(scale: f32) -> f32 {
    let t = ((FADE_FROM - scale) / (FADE_FROM - FADE_TO)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Which baked size of a terrain chunk to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Full,
    Half,
    Quarter,
}

/// Texels per tile in each level.
#[cfg(test)]
pub fn texels_per_tile(level: Level) -> f32 {
    match level {
        Level::Full => TILE_PX as f32,
        Level::Half => TILE_PX as f32 * 0.5,
        Level::Quarter => TILE_PX as f32 * 0.25,
    }
}

/// The size for `real` pixels of the display per tile
/// ([`Camera::real_scale`](crate::camera::Camera::real_scale)): counted in
/// units of the screen, the ground was blurred on a scaled display while
/// everybody on it stayed sharp.
pub fn chunk_level(real: f32) -> Level {
    if real >= HALF_BELOW {
        Level::Full
    } else if real >= QUARTER_BELOW {
        Level::Half
    } else {
        Level::Quarter
    }
}

/// Whether what stands on the ground is drawn smoothly, at `real` pixels per
/// tile: as soon as the ground is. Sharp things on blurred ground look pasted
/// on it.
pub fn is_soft(real: f32) -> bool {
    chunk_level(real) != Level::Full
}

/// How the pictures of what stands on the ground are sampled at `real`
/// pixels per tile.
pub fn filter(real: f32) -> FilterMode {
    if is_soft(real) {
        FilterMode::Linear
    } else {
        FilterMode::Nearest
    }
}

/// Halves an RGBA image by averaging each 2 x 2 block (a box filter), so
/// every texel counts, unlike sampling, which skips most of them.
pub fn box_half(src: &[u8], w: u32, h: u32) -> Vec<u8> {
    assert_eq!(src.len(), (w * h * 4) as usize);
    let (hw, hh) = (w / 2, h / 2);
    let mut out = vec![0u8; (hw * hh * 4) as usize];
    for y in 0..hh {
        for x in 0..hw {
            let at = |dx: u32, dy: u32| (((2 * y + dy) * w + 2 * x + dx) * 4) as usize;
            let o = ((y * hw + x) * 4) as usize;
            for c in 0..4 {
                let sum: u32 = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)]
                    .iter()
                    .map(|&i| u32::from(src[i + c]))
                    .sum();
                out[o + c] = ((sum + 2) / 4) as u8;
            }
        }
    }
    out
}

/// Radius in screen pixels of the soft marker that stands for a town's
/// people when villagers are too small to draw one by one.
pub fn town_marker_radius(pop: u32, scale: f32) -> f32 {
    // Area grows with population, so the radius goes with its square root.
    (6.0 + 2.0 * (pop as f32).sqrt()) * scale / 3.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps() -> impl Iterator<Item = f32> {
        (300..4800).map(|i| i as f32 * 0.01)
    }

    #[test]
    fn tiers_follow_the_zoom() {
        assert_eq!(tier(20.0), Tier::Close);
        assert_eq!(tier(12.0), Tier::Close);
        assert_eq!(tier(8.0), Tier::Middle);
        assert_eq!(tier(5.0), Tier::Middle);
        assert_eq!(tier(4.9), Tier::Far);
        assert_eq!(tier(3.0), Tier::Far);
    }

    #[test]
    fn the_map_fades_in_without_a_pop() {
        assert_eq!(map_alpha(3.0), 1.0);
        assert_eq!(map_alpha(FADE_TO), 1.0);
        assert_eq!(map_alpha(FADE_FROM), 0.0);
        assert_eq!(map_alpha(20.0), 0.0);
        assert!((map_alpha(5.0) - 0.5).abs() < 0.01);
        let mut last = 1.0;
        for s in steps() {
            let a = map_alpha(s);
            assert!(a <= last, "the map got more opaque zooming in at {s}");
            assert!(last - a < 0.02, "the map jumped at {s}");
            last = a;
        }
    }

    #[test]
    fn terrain_is_never_shrunk_where_it_is_drawn() {
        // Below FADE_TO the map covers the terrain, so chunks are not drawn.
        for s in steps().filter(|&s| s >= FADE_TO) {
            let level = chunk_level(s);
            assert!(
                texels_per_tile(level) <= s,
                "{level:?} is shrunk at {s} px per tile"
            );
        }
        assert_eq!(chunk_level(HALF_BELOW), Level::Full);
        assert_eq!(chunk_level(20.0), Level::Full);
        assert_eq!(
            texels_per_tile(Level::Half) * 2.0,
            texels_per_tile(Level::Full)
        );
    }

    #[test]
    fn each_level_covers_its_band_of_zoom() {
        assert_eq!(texels_per_tile(Level::Full), 16.0);
        assert_eq!(chunk_level(48.0), Level::Full);
        assert_eq!(chunk_level(16.0), Level::Full);
        assert_eq!(chunk_level(15.9), Level::Half);
        assert_eq!(chunk_level(8.0), Level::Half);
        assert_eq!(chunk_level(7.9), Level::Quarter);
        assert_eq!(chunk_level(FADE_TO), Level::Quarter);
        // The default zoom of 20 px per tile draws the full texture.
        assert_eq!(chunk_level(20.0), Level::Full);
    }

    #[test]
    fn a_scaled_display_keeps_the_ground_as_sharp_as_it_can_show() {
        use crate::camera::Camera;
        use macroquad::prelude::Vec2;
        // At 150% a tile has half again as many real pixels.
        let level = |scale: f32, dpi: f32| {
            let mut cam = Camera::new(Vec2::ZERO, scale);
            cam.dpi = dpi;
            chunk_level(cam.real_scale())
        };
        assert_eq!(level(15.0, 1.0), Level::Half);
        assert_eq!(level(15.0, 1.5), Level::Full);
        assert_eq!(level(10.7, 1.5), Level::Full);
        assert_eq!(level(10.6, 1.5), Level::Half);
        assert_eq!(level(8.0, 2.0), Level::Full);
        // Whoever stands on it is as sharp as it is.
        assert_eq!(filter(16.0), FilterMode::Nearest);
        assert_eq!(filter(15.9), FilterMode::Linear);
    }

    #[test]
    fn box_half_averages_each_two_by_two_block() {
        let (k, wh) = ([0, 0, 0, 255], [255, 255, 255, 255]);
        let c = [10, 20, 30, 255];
        // 4 x 2: a checkered block, then a flat one.
        let src: Vec<u8> = [k, wh, c, c, wh, k, c, c].concat();
        let out = box_half(&src, 4, 2);
        assert_eq!(out.len(), 2 * 4);
        assert_eq!(&out[0..4], &[128, 128, 128, 255]);
        assert_eq!(&out[4..8], &c);
    }

    #[test]
    fn the_town_marker_grows_gently_and_stays_visible() {
        let r = |p| town_marker_radius(p, 3.0);
        assert!(r(1) >= 6.0, "too small to see");
        assert!(r(10) > r(1) && r(100) > r(10));
        assert!(r(100) < 10.0 * r(1), "a big town would swamp the map");
        assert!(town_marker_radius(20, 4.0) > town_marker_radius(20, 3.0));
    }
}
