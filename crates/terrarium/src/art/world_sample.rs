//! The world sample (`--art-preview --scene world`, `--art-shot PATH --scene
//! world`): a small hand-laid island corner built only from the world kit,
//! on the real 16 px tile grid, in any season and light. It is the approval
//! gate for the cozy world (plan W0): what it shows is what the world gets.

use std::path::Path;

use terrarium_core::time::Season;

use super::canvas::Canvas;
use super::kit::{TILE, TileMap};
use super::preview::Light;

/// Ground: `.` grass, `,` meadow, `s` sand, `=` path, `~` shallow water,
/// `w` deep water, `^` rock.
pub const MAP: [&str; 14] = [
    "^^^^^.....,,,,..........",
    "^^^.......,,,,,.........",
    "..........,,,,,,........",
    ".........,,,,,,,........",
    "...........,,,,.........",
    "====........,,..........",
    "...======...............",
    "........=======.........",
    "..............====......",
    ".................===ss..",
    "..,,,............sss~~~s",
    ".,,,,,..........ss~~ww~~",
    "..,,,..........ss~~wwww~",
    ".........sssss~~~wwwwwww",
];

/// Height levels: a raised wood in the top-left corner.
pub const LEVELS: [&str; 14] = [
    "111111111000000000000000",
    "111111111000000000000000",
    "111111110000000000000000",
    "111111100000000000000000",
    "000000000000000000000000",
    "000000000000000000000000",
    "000000000000000000000000",
    "000000000000000000000000",
    "000000000000000000000000",
    "000000000000000000000000",
    "000000000000000000000000",
    "000000000000000000000000",
    "000000000000000000000000",
    "000000000000000000000000",
];

pub const W: i32 = 24 * TILE;
pub const H: i32 = 14 * TILE;
/// A stretch of open pond, in art pixels (x, y, w, h).
pub const POND: (i32, i32, i32, i32) = (19 * TILE, 11 * TILE, 5 * TILE, 3 * TILE);
/// The campfire, in art pixels.
pub const CAMPFIRE: (i32, i32) = (2 * TILE + 8, 7 * TILE + 10);

/// Which style sample to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleScene {
    Cottage,
    World,
}

impl SampleScene {
    pub fn parse(s: &str) -> Option<SampleScene> {
        let _ = s;
        todo!()
    }
}

pub fn parse_season(s: &str) -> Option<Season> {
    let _ = s;
    todo!()
}

pub fn map() -> TileMap {
    TileMap::parse(&MAP, &LEVELS).expect("the sample map is checked by the tests")
}

/// The baked pieces of the sample for one season.
pub struct WorldSample {
    _ground: Canvas,
}

impl WorldSample {
    pub fn new(season: Season) -> WorldSample {
        let _ = season;
        todo!()
    }

    /// The sample at `t` seconds under `light`.
    pub fn render(&self, t: f32, light: Light) -> Canvas {
        let _ = (t, light);
        todo!()
    }
}

/// Writes the sample at `t` to a PNG, each art pixel `scale` screen pixels.
pub fn shot(path: &Path, t: f32, light: Light, season: Season, scale: i32) -> Result<(), String> {
    let _ = (path, t, light, season, scale);
    todo!()
}

/// The sample in a window: 1, 2, 3 or L change the light, S the season,
/// Esc quits.
pub async fn run(light: Light, season: Season) {
    let _ = (light, season);
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::canvas::luma;
    use crate::art::kit::SEASONS;

    const LIGHTS: [Light; 3] = [Light::Day, Light::Gold, Light::Night];

    #[test]
    fn the_map_is_valid() {
        let m = map();
        assert_eq!((m.w * TILE, m.h * TILE), (W, H));
    }

    #[test]
    fn scenes_and_seasons_parse() {
        assert_eq!(SampleScene::parse("world"), Some(SampleScene::World));
        assert_eq!(SampleScene::parse("cottage"), Some(SampleScene::Cottage));
        assert_eq!(SampleScene::parse("castle"), None);
        assert_eq!(parse_season("autumn"), Some(Season::Autumn));
        assert_eq!(parse_season("fall"), Some(Season::Autumn));
        assert_eq!(parse_season("monsoon"), None);
    }

    #[test]
    fn the_same_moment_draws_the_same_frame() {
        let s = WorldSample::new(Season::Summer);
        assert_eq!(
            s.render(2.5, Light::Day).rgba(),
            s.render(2.5, Light::Day).rgba()
        );
    }

    #[test]
    fn every_season_and_light_renders_without_pure_black() {
        for season in SEASONS {
            let s = WorldSample::new(season);
            for light in LIGHTS {
                let c = s.render(1.0, light);
                assert_eq!((c.w, c.h), (W, H));
                for y in 0..H {
                    for x in 0..W {
                        assert_ne!(c.rgb(x, y), [0, 0, 0], "{season:?} {light:?} at ({x}, {y})");
                    }
                }
            }
        }
    }

    #[test]
    fn the_world_is_never_still() {
        let s = WorldSample::new(Season::Summer);
        for t in [0.5, 3.0, 7.0] {
            let (a, b) = (s.render(t, Light::Day), s.render(t + 0.4, Light::Day));
            let changed = |x0: i32, y0: i32, w: i32, h: i32| {
                (y0..y0 + h)
                    .flat_map(|y| (x0..x0 + w).map(move |x| (x, y)))
                    .filter(|&(x, y)| a.rgb(x, y) != b.rgb(x, y))
                    .count()
            };
            let (px, py, pw, ph) = POND;
            assert!(changed(px, py, pw, ph) > 10, "the pond is still at {t}");
            assert!(changed(0, 0, W, H) > 300, "the world is still at {t}");
        }
    }

    #[test]
    fn nights_glow_around_the_campfire() {
        let c = WorldSample::new(Season::Autumn).render(2.0, Light::Night);
        let around = |cx: i32, cy: i32| {
            let mut s = 0.0;
            for y in cy - 6..cy + 6 {
                for x in cx - 6..cx + 6 {
                    s += luma(c.rgb(x, y));
                }
            }
            s / 144.0
        };
        let (fx, fy) = CAMPFIRE;
        assert!(around(fx, fy - 8) > around(12 * TILE, 5 * TILE) + 25.0);
    }
}
