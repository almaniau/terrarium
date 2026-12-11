//! The world kit: the pieces the cozy world is built from, at 16 art pixels
//! per tile. Ground is soft (smooth patches, no per-pixel dither) with
//! organic edges between terrains, soft ledges where the land steps, and
//! water that deepens away from the shore. Trees come in four species, four
//! seasons, and four stages of growth. Critters are pure functions of time.
//! Everything is drawn in code, deterministic, and testable on the CPU.

use terrarium_core::time::Season;

use super::canvas::{Canvas, Rgb};
use super::preview::Light;

/// Art pixels per tile.
pub const TILE: i32 = 16;
/// Height in art pixels of the face under a ledge.
pub const LEDGE_FACE: i32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Grass,
    Meadow,
    Sand,
    Path,
    Shallow,
    Deep,
    Rock,
}

/// A small map of ground tiles, each with a height level.
pub struct TileMap {
    pub w: i32,
    pub h: i32,
    ground: Vec<Ground>,
    level: Vec<u8>,
}

impl TileMap {
    /// Ground rows use `.` grass, `,` meadow, `s` sand, `=` path,
    /// `~` shallow water, `w` deep water, `^` rock; level rows are digits.
    pub fn parse(ground: &[&str], levels: &[&str]) -> Result<TileMap, String> {
        let _ = (ground, levels);
        todo!()
    }

    /// The ground at a tile; outside the map, the nearest edge tile.
    pub fn ground(&self, x: i32, y: i32) -> Ground {
        let _ = (x, y, &self.ground);
        todo!()
    }

    pub fn level(&self, x: i32, y: i32) -> u8 {
        let _ = (x, y, &self.level);
        todo!()
    }
}

/// A season's colors.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub grass: [Rgb; 3],
    pub tuft: Rgb,
    pub path: Rgb,
    pub water: [Rgb; 3],
    pub canopy: Rgb,
}

pub fn palette(season: Season) -> Palette {
    let _ = season;
    todo!()
}

/// Which ground owns an art pixel once the edges between tiles wobble.
pub fn owner(map: &TileMap, seed: u64, px: i32, py: i32) -> Ground {
    let _ = (map, seed, px, py);
    todo!()
}

/// Bakes the whole map's ground.
pub fn bake_ground(map: &TileMap, season: Season, seed: u64) -> Canvas {
    let _ = (map, season, seed);
    todo!()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Species {
    Oak,
    Pine,
    Birch,
    Fruit,
}

pub const SPECIES: [Species; 4] = [Species::Oak, Species::Pine, Species::Birch, Species::Fruit];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Sapling,
    Young,
    Full,
    Stump,
}

pub const STAGES: [Stage; 4] = [Stage::Sapling, Stage::Young, Stage::Full, Stage::Stump];

pub const SEASONS: [Season; 4] = [
    Season::Spring,
    Season::Summer,
    Season::Autumn,
    Season::Winter,
];

/// A tree in two parts: the canopy sways, the trunk does not. Both share
/// one frame; `foot` is where the trunk meets the ground.
pub struct TreeArt {
    pub canopy: Canvas,
    pub trunk: Canvas,
    pub foot: (i32, i32),
}

pub fn bake_tree(species: Species, season: Season, stage: Stage, seed: u64) -> TreeArt {
    let _ = (species, season, stage, seed);
    todo!()
}

/// How far a canopy at (x, y) leans at `t`: a gust wave that rolls across
/// the land, so neighbors never move in step.
pub fn canopy_sway(x: i32, y: i32, t: f32) -> i32 {
    let _ = (x, y, t);
    todo!()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Flower {
    Daisy,
    Buttercup,
    Bluebell,
    Rose,
}

/// Flowers for the map: in clusters, never crowded, mostly on meadows.
pub fn flowers(map: &TileMap, seed: u64) -> Vec<(i32, i32, Flower)> {
    let _ = (map, seed);
    todo!()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Critter {
    Butterfly,
    Bird,
    Fish,
    Dragonfly,
    Firefly,
}

pub const CRITTERS: [Critter; 5] = [
    Critter::Butterfly,
    Critter::Bird,
    Critter::Fish,
    Critter::Dragonfly,
    Critter::Firefly,
];

/// Whether a critter is out in this season and light.
pub fn critter_awake(c: Critter, season: Season, light: Light) -> bool {
    let _ = (c, season, light);
    todo!()
}

/// Where a wandering critter is at `t`, around its home.
pub fn critter_pos(c: Critter, home: (f32, f32), seed: u32, t: f32) -> (f32, f32) {
    let _ = (c, home, seed, t);
    todo!()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BirdPose {
    pub pos: (f32, f32),
    pub flying: bool,
}

/// A bird hopping about its home, taking off away from anyone close.
pub fn bird_at(home: (f32, f32), seed: u32, t: f32, threat: Option<(f32, f32)>) -> BirdPose {
    let _ = (home, seed, t, threat);
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::canvas::luma;

    fn map(rows: &[&str], levels: &[&str]) -> TileMap {
        TileMap::parse(rows, levels).unwrap()
    }

    fn flat(rows: &[&str]) -> TileMap {
        let lv: Vec<String> = rows.iter().map(|r| "0".repeat(r.len())).collect();
        let lv: Vec<&str> = lv.iter().map(String::as_str).collect();
        map(rows, &lv)
    }

    /// Mean color change between side-by-side pixels: how speckled it is.
    fn speckle(c: &Canvas, x0: i32, y0: i32, w: i32, h: i32) -> f64 {
        let (mut total, mut n) = (0u64, 0u64);
        for y in y0..y0 + h {
            for x in x0..x0 + w - 1 {
                let (a, b) = (c.rgb(x, y), c.rgb(x + 1, y));
                total += (0..3).map(|i| u64::from(a[i].abs_diff(b[i]))).sum::<u64>();
                n += 1;
            }
        }
        total as f64 / n as f64
    }

    fn opaque(c: &Canvas) -> usize {
        (0..c.h)
            .flat_map(|y| (0..c.w).map(move |x| (x, y)))
            .filter(|&(x, y)| c.get(x, y).is_some_and(|p| p[3] > 0))
            .count()
    }

    fn pixels(c: &Canvas) -> Vec<Rgb> {
        (0..c.h)
            .flat_map(|y| (0..c.w).map(move |x| (x, y)))
            .filter_map(|(x, y)| c.get(x, y).filter(|p| p[3] > 0).map(|p| [p[0], p[1], p[2]]))
            .collect()
    }

    #[test]
    fn a_bad_map_is_reported() {
        let e = TileMap::parse(&["..x."], &["0000"]).err().unwrap();
        assert!(e.contains('x'), "{e}");
        assert!(TileMap::parse(&["...", ".."], &["000", "00"]).is_err());
        assert!(TileMap::parse(&["..."], &["00"]).is_err());
        let m = flat(&[".s", "~w"]);
        assert_eq!(
            (m.ground(1, 0), m.ground(0, 1)),
            (Ground::Sand, Ground::Shallow)
        );
        assert_eq!(
            m.ground(-3, 9),
            Ground::Shallow,
            "outside is the nearest edge"
        );
    }

    #[test]
    fn ground_is_much_softer_than_todays() {
        use crate::render::paint::{CHUNK_BYTES, CHUNK_PX, paint_chunk};
        use terrarium_core::SimConfig;
        use terrarium_core::worldgen::generate;
        let rows = vec!["........"; 8];
        let c = bake_ground(&flat(&rows), Season::Summer, 1);
        let soft = speckle(&c, 0, 0, c.w, c.h);
        // Today's 8 px ground on a central chunk of a real world.
        let w = generate(3, &SimConfig::embedded().unwrap().worldgen).unwrap();
        let mut buf = vec![0u8; CHUNK_BYTES];
        paint_chunk(
            &w,
            Season::Summer,
            w.chunks_x() / 2,
            w.chunks_y() / 2,
            &mut buf,
        );
        let mut old = Canvas::new(CHUNK_PX as i32, CHUNK_PX as i32);
        for (i, p) in buf.as_chunks::<4>().0.iter().enumerate() {
            old.put(i as i32 % old.w, i as i32 / old.w, [p[0], p[1], p[2]]);
        }
        let today = speckle(&old, 0, 0, old.w, old.h);
        assert!(soft * 3.0 < today, "soft {soft:.1} vs today {today:.1}");
    }

    #[test]
    fn edges_wobble_but_stay_near_the_tile_border() {
        let m = flat(&["..ss"; 6]);
        let mut crossings = std::collections::BTreeSet::new();
        for py in TILE..5 * TILE {
            let x = (TILE..4 * TILE)
                .find(|&px| owner(&m, 5, px, py) == Ground::Sand)
                .unwrap();
            assert!(
                (x - 2 * TILE).abs() <= 5,
                "row {py}: the edge strays to {x}"
            );
            crossings.insert(x);
        }
        assert!(crossings.len() >= 3, "a straight edge: {crossings:?}");
    }

    #[test]
    fn ledges_have_a_lit_lip_and_a_shaded_face() {
        let rows = vec!["...."; 6];
        let m = map(&rows, &["1111", "1111", "1111", "0000", "0000", "0000"]);
        let c = bake_ground(&m, Season::Summer, 2);
        let mean = |y0: i32, y1: i32, x: i32| {
            (y0..y1).map(|y| luma(c.rgb(x, y))).sum::<f32>() / (y1 - y0) as f32
        };
        for x in [10, 24, 40] {
            let top = mean(20, 36, x);
            let below = mean(64, 90, x);
            let face_at = (36..60)
                .find(|&y| luma(c.rgb(x, y)) < 0.8 * top.min(below))
                .unwrap_or_else(|| panic!("no face in column {x}"));
            assert!(
                (44..=54).contains(&face_at),
                "column {x}: face at {face_at}"
            );
            assert!(luma(c.rgb(x, face_at - 1)) > top, "column {x}: no lit lip");
            assert!(mean(face_at, face_at + 3, x) < below, "column {x}");
        }
    }

    #[test]
    fn water_deepens_away_from_the_shore_and_meets_it_with_foam() {
        let mut rows = vec!["........"; 2];
        rows.extend(vec!["~~~~~~~~"; 2]);
        rows.extend(vec!["wwwwwwww"; 4]);
        let c = bake_ground(&flat(&rows), Season::Summer, 3);
        let row_luma = |y: i32| (8..120).map(|x| luma(c.rgb(x, y))).sum::<f32>() / 112.0;
        assert!(row_luma(110) < row_luma(42), "deep water is darker");
        let foam = (28..40)
            .flat_map(|y| (0..128).map(move |x| (x, y)))
            .filter(|&(x, y)| luma(c.rgb(x, y)) > 200.0)
            .count();
        assert!(foam > 20, "no foam on the shore: {foam}");
    }

    #[test]
    fn seasons_repaint_the_ground() {
        let rows = vec!["......"; 4];
        let m = flat(&rows);
        let mean = |s| {
            let c = bake_ground(&m, s, 4);
            let p = pixels(&c);
            let n = p.len() as f32;
            let r = p.iter().map(|c| c[0] as f32).sum::<f32>() / n;
            let g = p.iter().map(|c| c[1] as f32).sum::<f32>() / n;
            let l = p.iter().map(|&c| luma(c)).sum::<f32>() / n;
            (r, g, l)
        };
        let (sr, sg, sl) = mean(Season::Summer);
        let (ar, ag, _) = mean(Season::Autumn);
        let (_, _, wl) = mean(Season::Winter);
        assert!(ar / ag > sr / sg, "autumn is warmer");
        assert!(wl > sl + 40.0, "winter is snowy");
    }

    #[test]
    fn paths_water_trees_and_grass_read_apart_in_grayscale() {
        for s in SEASONS {
            let p = palette(s);
            let g = luma(p.grass[1]);
            for (what, c) in [
                ("path", p.path),
                ("water", p.water[1]),
                ("canopy", p.canopy),
            ] {
                assert!((luma(c) - g).abs() >= 20.0, "{s:?}: {what} vs grass");
            }
            assert!(
                (luma(p.path) - luma(p.water[1])).abs() >= 20.0,
                "{s:?}: path vs water"
            );
        }
    }

    #[test]
    fn every_tree_bakes_in_every_season_and_stage() {
        for sp in SPECIES {
            for s in SEASONS {
                for st in STAGES {
                    let t = bake_tree(sp, s, st, 9);
                    let all: Vec<Rgb> = pixels(&t.canopy)
                        .into_iter()
                        .chain(pixels(&t.trunk))
                        .collect();
                    assert!(!all.is_empty(), "{sp:?} {s:?} {st:?} is empty");
                    assert!(all.iter().all(|&c| c != [0, 0, 0]), "pure black");
                    assert!(
                        all.contains(&crate::art::canvas::hex(0x3b2a35)),
                        "no plum outline"
                    );
                    assert!(t.foot.0 > 0 && t.foot.1 > 0 && t.foot.1 <= t.trunk.h);
                }
            }
        }
    }

    #[test]
    fn trees_grow_through_their_stages() {
        for sp in SPECIES {
            let size = |st| {
                let t = bake_tree(sp, Season::Summer, st, 9);
                opaque(&t.canopy) + opaque(&t.trunk)
            };
            let (a, b, c) = (size(Stage::Sapling), size(Stage::Young), size(Stage::Full));
            assert!(a < b && b < c, "{sp:?}: {a} {b} {c}");
            let stump = bake_tree(sp, Season::Summer, Stage::Stump, 9);
            assert_eq!(opaque(&stump.canopy), 0, "{sp:?}: a stump has no leaves");
            assert!(opaque(&stump.trunk) > 0);
        }
    }

    #[test]
    fn seasons_dress_the_trees() {
        let leaves = |sp, s| pixels(&bake_tree(sp, s, Stage::Full, 9).canopy);
        let pink = |c: &Rgb| c[0] > c[1] + 40 && c[2] > c[1];
        assert!(
            leaves(Species::Oak, Season::Spring)
                .iter()
                .filter(|c| pink(c))
                .count()
                >= 3
        );
        let autumn = leaves(Species::Oak, Season::Autumn);
        let warm = autumn
            .iter()
            .filter(|c| c[0] > c[1] && c[0] > c[2] + 40)
            .count();
        assert!(warm * 2 > autumn.len(), "autumn oak is not orange");
        let (summer, winter) = (
            leaves(Species::Oak, Season::Summer),
            leaves(Species::Oak, Season::Winter),
        );
        assert!(winter.len() * 10 < summer.len() * 4, "a winter oak is bare");
        let snow = leaves(Species::Pine, Season::Winter)
            .iter()
            .filter(|&&c| luma(c) > 220.0)
            .count();
        assert!(snow >= 5, "no snow on the pine");
        let fruit = leaves(Species::Fruit, Season::Summer)
            .iter()
            .filter(|c| c[0] > 180 && c[1] < 130)
            .count();
        assert!(fruit >= 3, "no fruit in summer");
    }

    #[test]
    fn canopies_sway_one_pixel_out_of_step() {
        let mut apart = 0;
        for i in 0..2000 {
            let t = i as f32 * 0.05;
            let a = canopy_sway(30, 40, t);
            assert!((-1..=1).contains(&a));
            if a != canopy_sway(90, 40, t) {
                apart += 1;
            }
        }
        assert!(apart > 200, "neighbors sway in step");
    }

    #[test]
    fn flowers_grow_in_clusters_mostly_on_meadows() {
        let m = flat(&[",,,,....", ",,,,....", ",,,,....", ",,,,...."]);
        let f = flowers(&m, 6);
        let on_meadow = f.iter().filter(|&&(x, _, _)| x < 4 * TILE).count();
        assert!(
            on_meadow > 2 * (f.len() - on_meadow),
            "{on_meadow} of {}",
            f.len()
        );
        for (i, &(x, y, _)) in f.iter().enumerate() {
            let mut nearest = i32::MAX;
            for (j, &(a, b, _)) in f.iter().enumerate() {
                if i != j {
                    let d = (a - x).abs().max((b - y).abs());
                    assert!(d >= 3, "two flowers on top of each other at ({x}, {y})");
                    nearest = nearest.min(d);
                }
            }
            assert!(nearest <= 9, "a lonely flower at ({x}, {y})");
        }
        let kinds: std::collections::HashSet<_> = f.iter().map(|&(_, _, k)| k).collect();
        assert!(kinds.len() >= 3);
    }

    #[test]
    fn critters_keep_their_hours_and_seasons() {
        use Critter::*;
        assert!(critter_awake(Butterfly, Season::Summer, Light::Day));
        assert!(!critter_awake(Butterfly, Season::Winter, Light::Day));
        assert!(!critter_awake(Butterfly, Season::Summer, Light::Night));
        assert!(critter_awake(Firefly, Season::Summer, Light::Night));
        assert!(!critter_awake(Firefly, Season::Summer, Light::Day));
        assert!(!critter_awake(Firefly, Season::Winter, Light::Night));
        assert!(critter_awake(Bird, Season::Winter, Light::Day));
        assert!(!critter_awake(Bird, Season::Summer, Light::Night));
        assert!(critter_awake(Fish, Season::Winter, Light::Night));
        assert!(!critter_awake(Dragonfly, Season::Autumn, Light::Day));
    }

    #[test]
    fn critters_drift_smoothly_near_home() {
        for c in CRITTERS {
            let home = (50.0, 50.0);
            let mut last = critter_pos(c, home, 3, 0.0);
            for i in 1..1500 {
                let p = critter_pos(c, home, 3, i as f32 * 0.02);
                let step = (p.0 - last.0).hypot(p.1 - last.1);
                assert!(step <= 2.0, "{c:?} jumped {step} px");
                assert!(
                    (p.0 - home.0).hypot(p.1 - home.1) <= 40.0,
                    "{c:?} wandered off"
                );
                last = p;
            }
        }
    }

    #[test]
    fn birds_fly_off_when_someone_comes_close() {
        let home = (100.0, 60.0);
        let calm = bird_at(home, 1, 3.0, None);
        assert!(!calm.flying);
        assert!((calm.pos.0 - home.0).hypot(calm.pos.1 - home.1) <= 6.0);
        assert_eq!(
            bird_at(home, 1, 3.0, Some((300.0, 60.0))),
            calm,
            "far away is no threat"
        );
        let scared = bird_at(home, 1, 3.0, Some((104.0, 60.0)));
        assert!(scared.flying);
        assert!(scared.pos.0 < home.0 - 12.0, "flies away from the threat");
        assert!(scared.pos.1 < home.1, "and up");
        let mut last = bird_at(home, 1, 3.0, Some((160.0, 60.0))).pos;
        for i in 0..120 {
            let p = bird_at(home, 1, 3.0, Some((160.0 - i as f32 * 0.5, 60.0))).pos;
            assert!(
                (p.0 - last.0).hypot(p.1 - last.1) <= 3.0,
                "the bird teleported"
            );
            last = p;
        }
    }
}
