//! The style sample (`--art-preview`, `--art-shot`): one small corner of a
//! village drawn in the pocket diorama style, alive at any time of day.
//! Everything is a pure function of time, so a frame can be checked in tests
//! and exported to PNG without a window.

use std::path::Path;

use super::canvas::Canvas;

/// The scene in art pixels.
pub const W: i32 = 200;
pub const H: i32 = 130;

/// Top-left of each house window pane (5 x 4 pixels).
pub const WINDOW_GLASS: [(i32, i32); 2] = [(29, 37), (54, 37)];
/// A pixel of plain house wall, for comparing with the windows.
pub const WALL_PROBE: (i32, i32) = (38, 46);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Day,
    Gold,
    Night,
}

impl Light {
    pub fn parse(s: &str) -> Option<Light> {
        let _ = s;
        todo!()
    }

    pub fn next(self) -> Light {
        todo!()
    }
}

/// The baked parts of the scene (ground, house, trees) and where things go.
pub struct Scene {}

impl Scene {
    pub fn new() -> Scene {
        todo!()
    }

    /// The scene at `t` seconds under `light`.
    pub fn render(&self, t: f32, light: Light) -> Canvas {
        let _ = (t, light);
        todo!()
    }

    /// Where the walking villager's feet are at `t`.
    pub fn walker(&self, t: f32) -> (i32, i32) {
        let _ = t;
        todo!()
    }

    /// The footpath, one point per pixel of length.
    pub fn path(&self) -> &[(f32, f32)] {
        todo!()
    }
}

/// Writes the scene at `t` to a PNG, each art pixel `scale` screen pixels.
pub fn shot(path: &Path, t: f32, light: Light, scale: i32) -> Result<(), String> {
    let _ = (path, t, light, scale);
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::canvas::luma;

    fn mean(c: &Canvas, f: impl Fn([u8; 3]) -> f32) -> f32 {
        let mut s = 0.0;
        for y in 0..c.h {
            for x in 0..c.w {
                s += f(c.rgb(x, y));
            }
        }
        s / (c.w * c.h) as f32
    }

    #[test]
    fn light_parses_and_cycles() {
        assert_eq!(Light::parse("day"), Some(Light::Day));
        assert_eq!(Light::parse("gold"), Some(Light::Gold));
        assert_eq!(Light::parse("night"), Some(Light::Night));
        assert_eq!(Light::parse("noon"), None);
        assert_eq!(Light::Day.next().next().next(), Light::Day);
    }

    #[test]
    fn render_fills_the_scene() {
        let c = Scene::new().render(1.0, Light::Day);
        assert_eq!((c.w, c.h), (W, H));
        assert!(c.rgba().chunks(4).all(|p| p[3] == 255));
    }

    #[test]
    fn a_moment_always_looks_the_same() {
        let s = Scene::new();
        assert_eq!(s.render(3.3, Light::Gold), s.render(3.3, Light::Gold));
        assert_eq!(
            Scene::new().render(3.3, Light::Gold),
            s.render(3.3, Light::Gold)
        );
    }

    #[test]
    fn the_scene_is_alive() {
        let s = Scene::new();
        let (a, b) = (s.render(1.0, Light::Day), s.render(1.25, Light::Day));
        let changed = (0..H)
            .flat_map(|y| (0..W).map(move |x| (x, y)))
            .filter(|&(x, y)| a.rgb(x, y) != b.rgb(x, y))
            .count();
        assert!(
            changed >= 40,
            "only {changed} pixels moved in a quarter second"
        );
    }

    #[test]
    fn night_is_darker_and_golden_hour_is_warmer() {
        let s = Scene::new();
        let day = s.render(2.0, Light::Day);
        let gold = s.render(2.0, Light::Gold);
        let night = s.render(2.0, Light::Night);
        assert!(mean(&night, luma) < 0.6 * mean(&day, luma));
        let warmth = |c: [u8; 3]| c[0] as f32 - c[2] as f32;
        assert!(mean(&gold, warmth) > mean(&day, warmth) + 10.0);
    }

    #[test]
    fn windows_glow_at_night() {
        let s = Scene::new();
        let day = s.render(2.0, Light::Day);
        let night = s.render(2.0, Light::Night);
        let (wx, wy) = WALL_PROBE;
        for (gx, gy) in WINDOW_GLASS {
            let g = day.rgb(gx, gy + 1);
            assert!(g[2] > g[0], "daytime glass reflects the sky");
            assert!(
                luma(night.rgb(gx, gy + 1)) > 1.5 * luma(night.rgb(wx, wy)),
                "lit windows outshine the wall at night"
            );
        }
    }

    #[test]
    fn the_walker_stays_on_the_path() {
        let s = Scene::new();
        for i in 0..80 {
            let (x, y) = s.walker(i as f32 * 0.37);
            let near = s
                .path()
                .iter()
                .any(|&(px, py)| (px - x as f32).abs() <= 1.5 && (py - y as f32).abs() <= 1.5);
            assert!(near, "({x}, {y}) is off the path");
        }
    }

    #[test]
    fn daylight_has_no_pure_black() {
        let c = Scene::new().render(4.0, Light::Day);
        assert!(c.rgba().chunks(4).all(|p| p[..3] != [0, 0, 0]));
    }

    #[test]
    fn shot_writes_a_scaled_png() {
        let path = std::env::temp_dir().join(format!("terrarium-shot-{}.png", std::process::id()));
        shot(&path, 1.0, Light::Night, 3).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
        assert_eq!((width, height), (W as u32 * 3, H as u32 * 3));
    }
}
