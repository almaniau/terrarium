//! Ground clutter (W2b): flower clusters (densest near town), tall-grass
//! tufts and reeds that sway, rocks, mushrooms in the woods, and lily pads
//! on still water, plus leaves falling from broadleaf trees in autumn.
//!
//! Every bit is a pure function of the world, the worn paths, the camp,
//! and the season (a tile hash places it, jittered inside its tile, so the
//! scatter never shows a grid). Drawing only: nothing here feeds the sim.
//! Still bits (rocks, mushrooms, lilies) are baked into the ground; bits
//! that sway are sprites at full size and baked still when smaller.

use terrarium_core::time::Season;
use terrarium_core::{Terrain, World};

use crate::art::canvas::Canvas;
use crate::art::kit::{Flower, Stage};
use crate::render::paint::{Stand, TILE_PX};

type Rgb = [u8; 3];

/// Flowers grow thickest within this many tiles of camp (Chebyshev).
pub const TOWN_RADIUS: u32 = 12;

/// At most this many swaying bits are drawn in one 1080p frame at the
/// farthest full-size zoom (16 px per tile, about 120 x 68 tiles).
pub const SWAY_BUDGET: usize = 2_000;

/// What a bit of clutter is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Flower(Flower),
    Tuft,
    Reed,
    Rock,
    Mushroom,
    Lily,
}

impl Kind {
    /// Tufts, reeds, and flowers stir in the wind; the rest lie still.
    pub fn sways(self) -> bool {
        matches!(self, Kind::Flower(_) | Kind::Tuft | Kind::Reed)
    }
}

/// One bit of clutter: its tile, kind, and foot in world texels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bit {
    pub tile: u32,
    pub kind: Kind,
    pub foot: (i32, i32),
}

/// The clutter on tiles `tx0..=tx1` x `ty0..=ty1` (clipped to the world),
/// back to front. `paths` has one flag per tile (worn paths stay bare);
/// `town` is the camp.
#[allow(clippy::too_many_arguments)]
pub fn scatter(
    world: &World,
    paths: &[bool],
    town: Option<u32>,
    season: Season,
    tx0: i32,
    ty0: i32,
    tx1: i32,
    ty1: i32,
) -> Vec<Bit> {
    let _ = (world, paths, town, season, tx0, ty0, tx1, ty1);
    todo!()
}

/// How far a bit's top leans at `t`, in texels (still bits never lean).
pub fn lean(bit: &Bit, t: f32) -> i32 {
    let _ = (bit, t);
    todo!()
}

/// A bit's look in `season`: its base, the part above that sways (empty
/// for still bits), and its foot inside them. Both canvases share a size.
pub fn art(kind: Kind, season: Season) -> (Canvas, Canvas, (i32, i32)) {
    let _ = (kind, season);
    todo!()
}

/// A leaf falling from a tree at `t`, if one is in the air: where it is in
/// world texels, and its color. Only broadleaf trees (not pines), only
/// full or young ones, only in autumn, and only some trees at a time.
pub fn leaf(stand: &Stand, season: Season, t: f32) -> Option<((f32, f32), Rgb)> {
    let _ = (stand, season, t, Stage::Full, TILE_PX);
    todo!()
}

/// Every tile of the world as one window.
#[cfg(test)]
fn everywhere(world: &World, paths: &[bool], town: Option<u32>, season: Season) -> Vec<Bit> {
    scatter(
        world,
        paths,
        town,
        season,
        0,
        0,
        world.width() as i32 - 1,
        world.height() as i32 - 1,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::kit::TREE_LOOKS;
    use crate::render::paint::stands;
    use terrarium_core::SimConfig;
    use terrarium_core::worldgen::generate;

    fn world() -> World {
        generate(3, &SimConfig::embedded().unwrap().worldgen).unwrap()
    }

    fn cheb(w: &World, a: u32, b: u32) -> u32 {
        let ((ax, ay), (bx, by)) = (w.xy(a as usize), w.xy(b as usize));
        ax.abs_diff(bx).max(ay.abs_diff(by))
    }

    fn water(t: Terrain) -> bool {
        matches!(
            t,
            Terrain::ShallowWater | Terrain::DeepWater | Terrain::River
        )
    }

    /// A lowland grass tile with plenty of grass around: where a camp goes.
    fn camp(w: &World) -> u32 {
        (0..w.len() as u32)
            .step_by(53)
            .filter(|&i| w.terrain_at(i as usize) == Terrain::Grass)
            .max_by_key(|&i| {
                let (x, y) = w.xy(i as usize);
                (y.saturating_sub(6)..(y + 7).min(w.height()))
                    .flat_map(|yy| {
                        (x.saturating_sub(6)..(x + 7).min(w.width())).map(move |xx| (xx, yy))
                    })
                    .filter(|&(xx, yy)| w.terrain(xx, yy) == Terrain::Grass)
                    .count()
            })
            .unwrap()
    }

    #[test]
    fn clutter_keeps_off_paths_fields_and_anything_standing() {
        let w = world();
        let mut paths = vec![false; w.len()];
        for i in (0..w.len()).step_by(7) {
            paths[i] = true;
        }
        for season in [
            Season::Spring,
            Season::Summer,
            Season::Autumn,
            Season::Winter,
        ] {
            let bits = everywhere(&w, &paths, Some(camp(&w)), season);
            assert!(bits.len() > 500, "{season:?}: only {} bits", bits.len());
            for b in &bits {
                let i = b.tile as usize;
                let t = w.terrain_at(i);
                assert!(!paths[i], "{b:?} on a worn path");
                assert!(w.object_at(i).is_none(), "{b:?} under {:?}", w.object_at(i));
                assert_ne!(t, Terrain::Farmland, "{b:?} in a field");
                let ts = TILE_PX as i32;
                let (x, y) = w.xy(i);
                let (x, y) = (x as i32 * ts, y as i32 * ts);
                assert!(
                    (x..x + ts).contains(&b.foot.0) && (y..y + ts).contains(&b.foot.1),
                    "{b:?} outside its tile"
                );
                let by_water = w.neighbors4(i).any(|n| water(w.terrain_at(n)));
                let by_land = w.neighbors4(i).any(|n| !water(w.terrain_at(n)));
                match b.kind {
                    Kind::Lily => {
                        assert_eq!(t, Terrain::ShallowWater, "{b:?}: lilies on still water");
                        assert!(by_land, "{b:?}: lilies near the shore");
                    }
                    Kind::Reed => {
                        assert!(!water(t) && by_water, "{b:?}: reeds on a bank");
                    }
                    Kind::Mushroom => {
                        assert_eq!(t, Terrain::Forest, "{b:?}: mushrooms in woods")
                    }
                    _ => assert!(!water(t), "{b:?} in the water"),
                }
            }
        }
    }

    #[test]
    fn clutter_is_scattered_not_gridded_and_never_crowded() {
        let w = world();
        let bits = everywhere(&w, &vec![false; w.len()], None, Season::Summer);
        let ts = TILE_PX as i32;
        let offsets: std::collections::HashSet<i32> =
            bits.iter().map(|b| b.foot.0.rem_euclid(ts)).collect();
        assert!(offsets.len() >= 8, "on a grid: x offsets {offsets:?}");
        let mut by_row: std::collections::BTreeMap<i32, Vec<&Bit>> = Default::default();
        for b in &bits {
            by_row.entry(b.foot.1).or_default().push(b);
        }
        for b in &bits {
            for dy in -1..=1 {
                for o in by_row.get(&(b.foot.1 + dy)).into_iter().flatten() {
                    if std::ptr::eq(*o, b) {
                        continue;
                    }
                    let d = (o.foot.0 - b.foot.0).abs().max((o.foot.1 - b.foot.1).abs());
                    assert!(d >= 2, "crowded: {b:?} and {o:?}");
                }
            }
        }
        // Calm ground: on average well under one bit per open tile.
        let open = (0..w.len())
            .filter(|&i| !water(w.terrain_at(i)) && w.object_at(i).is_none())
            .count();
        assert!(
            bits.len() * 10 < open * 6,
            "{} bits on {open} tiles",
            bits.len()
        );
    }

    #[test]
    fn flowers_are_thickest_near_town_and_keep_to_their_seasons() {
        let w = world();
        let town = camp(&w);
        let none = vec![false; w.len()];
        let flowers = |season| {
            everywhere(&w, &none, Some(town), season)
                .into_iter()
                .filter(|b| matches!(b.kind, Kind::Flower(_)))
                .collect::<Vec<_>>()
        };
        let summer = flowers(Season::Summer);
        let grass = |near: bool| {
            (0..w.len() as u32)
                .filter(|&i| {
                    w.terrain_at(i as usize) == Terrain::Grass && w.object_at(i as usize).is_none()
                })
                .filter(|&i| (cheb(&w, i, town) <= TOWN_RADIUS) == near)
                .count() as f64
        };
        let count = |near: bool| {
            summer
                .iter()
                .filter(|b| (cheb(&w, b.tile, town) <= TOWN_RADIUS) == near)
                .count() as f64
        };
        let (near, far) = (count(true) / grass(true), count(false) / grass(false));
        assert!(
            near > 2.0 * far,
            "near town {near:.3} per tile, elsewhere {far:.3}"
        );
        assert!(flowers(Season::Winter).is_empty(), "flowers in the snow");
        let autumn = flowers(Season::Autumn).len();
        assert!(
            autumn > 0 && autumn * 2 < summer.len(),
            "autumn {autumn}, summer {}",
            summer.len()
        );
        // Clusters: almost every bloom has another within a few texels.
        let lonely = summer
            .iter()
            .filter(|b| {
                !summer.iter().any(|o| {
                    o.foot != b.foot
                        && (o.foot.0 - b.foot.0).abs().max((o.foot.1 - b.foot.1).abs()) <= 6
                })
            })
            .count();
        assert!(
            lonely * 10 < summer.len(),
            "{lonely} lonely of {}",
            summer.len()
        );
    }

    #[test]
    fn mushrooms_come_with_autumn_and_lilies_leave_with_winter() {
        let w = world();
        let none = vec![false; w.len()];
        let n = |season, kind: Kind| {
            everywhere(&w, &none, None, season)
                .iter()
                .filter(|b| b.kind == kind)
                .count()
        };
        assert!(n(Season::Autumn, Kind::Mushroom) > n(Season::Summer, Kind::Mushroom));
        assert!(n(Season::Summer, Kind::Mushroom) > 0);
        assert_eq!(n(Season::Winter, Kind::Mushroom), 0);
        assert!(n(Season::Summer, Kind::Lily) > 20);
        assert_eq!(n(Season::Winter, Kind::Lily), 0);
        assert!(n(Season::Winter, Kind::Reed) > 20, "winter keeps its reeds");
        assert!(n(Season::Winter, Kind::Rock) > 20);
        assert!(n(Season::Summer, Kind::Tuft) > n(Season::Winter, Kind::Tuft));
    }

    #[test]
    fn a_1080p_frame_stays_within_the_sway_budget() {
        let w = world();
        let town = camp(&w);
        let (cx, cy) = w.xy(town as usize);
        let (cx, cy) = (cx as i32, cy as i32);
        // The farthest full-size zoom: 16 px per tile.
        let (hw, hh) = (1920 / 16 / 2 + 1, 1080 / 16 / 2 + 1);
        let bits = scatter(
            &w,
            &vec![false; w.len()],
            Some(town),
            Season::Summer,
            cx - hw,
            cy - hh,
            cx + hw,
            cy + hh,
        );
        let swaying = bits.iter().filter(|b| b.kind.sways()).count();
        assert!(swaying > 100, "a meadow has clutter: {swaying}");
        assert!(
            swaying <= SWAY_BUDGET,
            "{swaying} swaying bits in one frame"
        );
    }

    #[test]
    fn swaying_bits_lean_a_texel_at_most_and_still_ones_never() {
        let w = world();
        let bits = everywhere(&w, &vec![false; w.len()], None, Season::Summer);
        let mut moved = false;
        for k in 0..120 {
            let t = k as f32 * 0.1;
            for b in bits.iter().take(400) {
                let a = lean(b, t);
                assert!(a.abs() <= 1);
                if !b.kind.sways() {
                    assert_eq!(a, 0, "{b:?} leans");
                }
                moved |= a != 0;
            }
        }
        assert!(moved);
    }

    #[test]
    fn every_kind_has_an_outlined_look_in_every_season() {
        let kinds = [
            Kind::Flower(Flower::Daisy),
            Kind::Flower(Flower::Rose),
            Kind::Tuft,
            Kind::Reed,
            Kind::Rock,
            Kind::Mushroom,
            Kind::Lily,
        ];
        let solid = |c: &Canvas| {
            (0..c.h)
                .flat_map(|y| (0..c.w).map(move |x| (x, y)))
                .filter(|&(x, y)| c.get(x, y).is_some_and(|p| p[3] > 0))
                .count()
        };
        for season in [
            Season::Spring,
            Season::Summer,
            Season::Autumn,
            Season::Winter,
        ] {
            for kind in kinds {
                let (base, top, foot) = art(kind, season);
                assert_eq!((base.w, base.h), (top.w, top.h));
                assert!((0..base.w).contains(&foot.0) && (0..base.h).contains(&foot.1));
                assert!(
                    solid(&base) + solid(&top) >= 3,
                    "{kind:?} {season:?} is empty"
                );
                assert_eq!(
                    solid(&top) > 0,
                    kind.sways(),
                    "{kind:?}: top only if it sways"
                );
                assert!(base.w <= 9 && base.h <= 10, "{kind:?} too big for clutter");
            }
        }
    }

    #[test]
    fn leaves_fall_from_broadleaf_trees_in_autumn_only() {
        let w = world();
        let all = stands(&w, None, 0, 0, w.width() as i32 - 1, w.height() as i32 - 1);
        let broad: Vec<&Stand> = all
            .iter()
            .filter(|s| s.look / TREE_LOOKS != 2 && matches!(s.stage, Stage::Full | Stage::Young))
            .collect();
        let pines: Vec<&Stand> = all.iter().filter(|s| s.look / TREE_LOOKS == 2).collect();
        assert!(broad.len() > 50 && !pines.is_empty());
        let mut airborne_most = 0;
        for k in 0..60 {
            let t = k as f32 * 0.25;
            let mut airborne = 0;
            for s in &broad {
                assert!(leaf(s, Season::Summer, t).is_none(), "a summer leaf");
                if let Some(((x, y), _)) = leaf(s, Season::Autumn, t) {
                    airborne += 1;
                    assert!(
                        (x - s.foot.0 as f32).abs() <= 10.0,
                        "drifted off: {x} vs {:?}",
                        s.foot
                    );
                    let fy = s.foot.1 as f32;
                    assert!(y >= fy - 34.0 && y <= fy + 1.0, "{y} vs foot {fy}");
                    assert_eq!(leaf(s, Season::Autumn, t), leaf(s, Season::Autumn, t));
                }
            }
            airborne_most = airborne_most.max(airborne);
            for s in &pines {
                assert!(
                    leaf(s, Season::Autumn, t).is_none(),
                    "pines keep their needles"
                );
            }
        }
        assert!(airborne_most > 0, "no leaf ever falls");
        assert!(
            airborne_most * 3 <= broad.len(),
            "{airborne_most} leaves at once"
        );
    }
}
