//! The village's buildings and camp in the kit's style (W1c): outlined in
//! plum, lit from the top left, and sized against the villagers. A hut,
//! barn, or store stands on 2 x 2 tiles and rises well above a villager's
//! head; a well is one tile and about a villager's height. Sites under
//! construction show their frame.

use terrarium_core::camp::BuildingKind;
use terrarium_core::time::Season;
use terrarium_core::villager::Good;

use super::canvas::Canvas;

/// How many frames the campfire's flame cycles through.
pub const FIRE_FRAMES: usize = 4;
/// The tallest a stockpile grows.
pub const PILE_LEVELS: u32 = 3;

/// A baked building: `foot` is the texel (in `canvas`) under the middle of
/// its footprint's south edge, where it meets the ground.
pub struct BuildingArt {
    pub canvas: Canvas,
    pub foot: (i32, i32),
}

/// `kind` in `season`, finished (`built`) or as a site with its frame up.
pub fn bake(kind: BuildingKind, season: Season, built: bool) -> BuildingArt {
    let _ = (kind, season, built);
    todo!("W1c: bake a building")
}

/// The campfire (stone ring, crossed logs, flame) at flame frame `frame`.
/// Its foot is the middle of its bottom row.
pub fn bake_campfire(frame: usize) -> Canvas {
    let _ = frame;
    todo!("W1c: bake the campfire")
}

/// A stockpile of `good`, `level` 0 (empty) to `PILE_LEVELS` high.
pub fn bake_pile(good: Good, level: u32) -> Canvas {
    let _ = (good, level);
    todo!("W1c: bake a pile")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::book::HEIGHT;
    use crate::art::canvas::{Rgb, luma};
    use crate::art::kit::{O, TILE};

    const KINDS: [BuildingKind; 4] = [
        BuildingKind::Hut,
        BuildingKind::Farm,
        BuildingKind::Storehouse,
        BuildingKind::Well,
    ];
    const SEASONS: [Season; 4] = [
        Season::Spring,
        Season::Summer,
        Season::Autumn,
        Season::Winter,
    ];

    fn pixels(c: &Canvas) -> Vec<Rgb> {
        (0..c.h)
            .flat_map(|y| (0..c.w).map(move |x| (x, y)))
            .filter_map(|(x, y)| c.get(x, y).filter(|p| p[3] > 0).map(|p| [p[0], p[1], p[2]]))
            .collect()
    }

    /// (left, top, width, height) of the opaque texels.
    fn bounds(c: &Canvas) -> (i32, i32, i32, i32) {
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for y in 0..c.h {
            for x in 0..c.w {
                if c.get(x, y).is_some_and(|p| p[3] > 0) {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                }
            }
        }
        assert!(x0 <= x1, "an empty sprite");
        (x0, y0, x1 - x0 + 1, y1 - y0 + 1)
    }

    #[test]
    fn every_building_bakes_outlined_in_every_season_and_stage() {
        for kind in KINDS {
            for season in SEASONS {
                for built in [true, false] {
                    let a = bake(kind, season, built);
                    let px = pixels(&a.canvas);
                    assert!(!px.is_empty(), "{kind:?} {season:?} {built}");
                    assert!(px.iter().all(|&c| c != [0, 0, 0]), "pure black");
                    assert!(
                        px.contains(&O),
                        "{kind:?} {season:?} {built}: no plum outline"
                    );
                    let (x, y, w, h) = bounds(&a.canvas);
                    assert!(
                        (x..x + w).contains(&a.foot.0)
                            && (y + h - 3..=y + h + 1).contains(&a.foot.1),
                        "{kind:?}: the foot {:?} is not under the sprite",
                        a.foot
                    );
                }
            }
        }
    }

    #[test]
    fn houses_are_two_tiles_wide_and_taller_than_a_villager() {
        for kind in [
            BuildingKind::Hut,
            BuildingKind::Farm,
            BuildingKind::Storehouse,
        ] {
            let a = bake(kind, Season::Summer, true);
            let (x, _, w, h) = bounds(&a.canvas);
            assert!(
                (2 * TILE - 4..=2 * TILE + 4).contains(&w),
                "{kind:?} is {w} wide"
            );
            assert!(h >= HEIGHT + 8, "{kind:?} is only {h} tall");
            let mid = x + w / 2;
            assert!((mid - a.foot.0).abs() <= 2, "{kind:?}: foot off center");
        }
        let well = bake(BuildingKind::Well, Season::Summer, true);
        let (_, _, w, h) = bounds(&well.canvas);
        assert!((TILE - 4..=TILE + 4).contains(&w), "the well is {w} wide");
        assert!(
            (HEIGHT - 4..=HEIGHT + 10).contains(&h),
            "the well is {h} tall"
        );
    }

    #[test]
    fn winter_roofs_hold_snow() {
        for kind in [
            BuildingKind::Hut,
            BuildingKind::Farm,
            BuildingKind::Storehouse,
        ] {
            let snow = |s: Season| {
                let a = bake(kind, s, true);
                let (_, y, _, h) = bounds(&a.canvas);
                (0..a.canvas.w)
                    .flat_map(|x| (y..y + h / 2).map(move |y| (x, y)))
                    .filter(|&(x, y)| a.canvas.get(x, y).is_some_and(|p| p[3] > 0))
                    .filter(|&(x, y)| luma(a.canvas.rgb(x, y)) > 225.0)
                    .count()
            };
            assert!(snow(Season::Winter) >= 12, "{kind:?}: no snow on the roof");
            assert!(snow(Season::Summer) < 4, "{kind:?}: snow in summer");
        }
    }

    #[test]
    fn a_site_shows_its_frame_until_it_is_built() {
        for kind in KINDS {
            let n = |built| pixels(&bake(kind, Season::Summer, built).canvas).len();
            let (site, done) = (n(false), n(true));
            assert!(
                site * 10 < done * 8 && site * 5 > done,
                "{kind:?}: site {site} vs built {done}"
            );
        }
    }

    #[test]
    fn the_fire_flickers_and_piles_grow() {
        let frames: Vec<Vec<Rgb>> = (0..FIRE_FRAMES)
            .map(|f| pixels(&bake_campfire(f)))
            .collect();
        assert!(frames.iter().all(|f| f.contains(&O)), "an unoutlined fire");
        assert!(
            frames.windows(2).any(|p| p[0] != p[1]),
            "the flame stands still"
        );
        let fire = bake_campfire(0);
        let (_, _, w, h) = bounds(&fire);
        assert!(
            w >= TILE - 4 && h >= TILE / 2,
            "a {w} x {h} fire is too small"
        );
        for good in [Good::Food, Good::Wood, Good::Stone] {
            assert!(
                pixels(&bake_pile(good, 0)).is_empty(),
                "{good:?}: an empty pile shows"
            );
            let sizes: Vec<usize> = (1..=PILE_LEVELS)
                .map(|l| pixels(&bake_pile(good, l)).len())
                .collect();
            assert!(sizes.windows(2).all(|p| p[0] < p[1]), "{good:?}: {sizes:?}");
            assert!(
                pixels(&bake_pile(good, 1)).contains(&O),
                "{good:?}: no outline"
            );
        }
    }
}
