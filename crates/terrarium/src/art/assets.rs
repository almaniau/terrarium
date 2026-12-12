//! Hand-drawn sprites (A1 phase 2). A family (one atlas row: a building
//! kind or a tree species) may come from Aseprite instead of code: its
//! source `assets/art/<slug>.aseprite` is exported by `scripts/export-art`
//! to a sheet `<slug>.png` (one column per frame, one row per layer, bottom
//! layer first) and a manifest `<slug>.ron`, both committed and built into
//! the game. Frames are named by Aseprite tags, which are the atlas labels
//! ("summer", "winter site", "autumn full 2"); the foot is a one-texel
//! slice named "foot". A frame the asset lacks is baked in code as before.

use std::sync::OnceLock;

use serde::Deserialize;
use terrarium_core::camp::BuildingKind;
use terrarium_core::time::Season;

use super::buildings::{self, BuildingArt};
use super::canvas::{Canvas, luma};
use super::kit::{self, Species, Stage, TreeArt};

/// One exported family.
pub struct Asset {
    pub row: String,
    /// The FNV-1a hash of the `.aseprite` file it was exported from.
    #[cfg_attr(not(test), allow(dead_code))]
    pub source: u64,
    pub size: (i32, i32),
    pub foot: (i32, i32),
    /// Layer names, bottom first.
    pub layers: Vec<String>,
    /// Frame names, in sheet order.
    pub frames: Vec<String>,
    sheet: Canvas,
}

impl std::fmt::Debug for Asset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Asset")
            .field("row", &self.row)
            .field("size", &self.size)
            .field("foot", &self.foot)
            .field("layers", &self.layers)
            .field("frames", &self.frames)
            .finish_non_exhaustive()
    }
}

#[derive(Deserialize)]
struct Manifest {
    source: String,
    size: (i32, i32),
    foot: (i32, i32),
    layers: Vec<String>,
    frames: Vec<String>,
}

impl Asset {
    /// Reads and checks an exported family.
    pub fn parse(row: &str, manifest: &str, png: &[u8]) -> Result<Asset, String> {
        let file = slug(row);
        let m: Manifest = ron::from_str(manifest).map_err(|e| format!("{file}.ron: {e}"))?;
        let source = u64::from_str_radix(&m.source, 16)
            .map_err(|_| format!("{file}.ron: bad source hash {:?}", m.source))?;
        if m.layers.is_empty() {
            return Err(format!("{file}.ron: no layer"));
        }
        if m.frames.is_empty() {
            return Err(format!("{file}.ron: no frame"));
        }
        for (i, f) in m.frames.iter().enumerate() {
            if m.frames[..i].contains(f) {
                return Err(format!("{file}.ron: frame {f:?} is listed twice"));
            }
        }
        let (w, h) = m.size;
        if w <= 0 || h <= 0 {
            return Err(format!("{file}.ron: a {w}x{h} frame"));
        }
        let (fx, fy) = m.foot;
        if !(0..w).contains(&fx) || !(0..h).contains(&fy) {
            return Err(format!(
                "{file}.ron: foot {:?} is outside the {w}x{h} frame",
                m.foot
            ));
        }
        let img = macroquad::texture::Image::from_file_with_format(png, None)
            .map_err(|e| format!("{file}.png: {e}"))?;
        let (iw, ih) = (i32::from(img.width), i32::from(img.height));
        let (nf, nl) = (m.frames.len() as i32, m.layers.len() as i32);
        if (iw, ih) != (w * nf, h * nl) {
            return Err(format!(
                "{file}.png is {iw}x{ih}, but {nf} frames of {w}x{h} in {nl} layers need {}x{}",
                w * nf,
                h * nl
            ));
        }
        let sheet =
            Canvas::from_rgba(iw, ih, &img.bytes).ok_or_else(|| format!("{file}.png: not RGBA"))?;
        Ok(Asset {
            row: row.to_string(),
            source,
            size: m.size,
            foot: m.foot,
            layers: m.layers,
            frames: m.frames,
            sheet,
        })
    }

    /// The frame's layers, bottom first; `None` when the asset lacks it.
    pub fn frame(&self, label: &str) -> Option<Vec<Canvas>> {
        let f = self.frames.iter().position(|x| x == label)? as i32;
        let (w, h) = self.size;
        Some(
            (0..self.layers.len() as i32)
                .map(|l| self.sheet.crop(f * w, l * h, w, h))
                .collect(),
        )
    }

    /// The named layer of a frame.
    fn layer(&self, label: &str, name: &str) -> Option<Canvas> {
        let l = self.layers.iter().position(|x| x == name)?;
        self.frame(label)?.into_iter().nth(l)
    }
}

/// The hand-drawn families the game has, with the bakes as fallback.
pub struct Assets {
    list: Vec<Asset>,
}

impl Assets {
    /// No hand-drawn art: everything is baked.
    pub fn none() -> Assets {
        Assets { list: Vec::new() }
    }

    pub fn from(list: Vec<Asset>) -> Assets {
        Assets { list }
    }

    pub fn get(&self, row: &str) -> Option<&Asset> {
        self.list.iter().find(|a| a.row == row)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn all(&self) -> &[Asset] {
        &self.list
    }

    /// `kind` in `season`, finished or a site: hand-drawn if its family has
    /// the frame, else baked.
    pub fn building(&self, kind: BuildingKind, season: Season, built: bool) -> BuildingArt {
        let drawn = self.get(&kind.name().to_lowercase()).and_then(|a| {
            let layers = a.frame(&building_label(season, built))?;
            Some(BuildingArt {
                canvas: flat(&layers),
                foot: a.foot,
            })
        });
        drawn.unwrap_or_else(|| buildings::bake(kind, season, built))
    }

    /// Look `look` of a tree: hand-drawn (trunk and canopy layers) if its
    /// family has the frame, else baked with the woods' seed for that look.
    pub fn tree(&self, species: Species, season: Season, stage: Stage, look: usize) -> TreeArt {
        let drawn = self.get(&lower(species)).and_then(|a| {
            let label = tree_label(season, stage, look);
            Some(TreeArt {
                trunk: a.layer(&label, "trunk")?,
                canopy: a.layer(&label, "canopy")?,
                foot: a.foot,
            })
        });
        drawn.unwrap_or_else(|| {
            kit::bake_tree(species, season, stage, kit::tree_seed(species, look))
        })
    }
}

/// An exported family in `assets/art`, built into the game.
macro_rules! family {
    ($row:literal, $slug:literal) => {
        (
            $row,
            include_str!(concat!("../../../../assets/art/", $slug, ".ron")),
            include_bytes!(concat!("../../../../assets/art/", $slug, ".png")) as &[u8],
        )
    };
}

/// Exported families, built into the game: (row, manifest, sheet). Add a
/// line here after `scripts/import-art.ps1` makes a new family.
const EMBEDDED: &[(&str, &str, &[u8])] = &[family!("hut", "hut"), family!("pine", "pine")];

/// The game's art: every embedded family, read once.
pub fn embedded() -> &'static Assets {
    static ASSETS: OnceLock<Assets> = OnceLock::new();
    ASSETS.get_or_init(|| {
        Assets::from(
            EMBEDDED
                .iter()
                .map(|(row, ron, png)| {
                    Asset::parse(row, ron, png).expect("assets/art is checked by the tests")
                })
                .collect(),
        )
    })
}

/// The file name of a row: lower case, spaces as dashes.
pub fn slug(row: &str) -> String {
    row.to_lowercase().replace(' ', "-")
}

fn lower(x: impl std::fmt::Debug) -> String {
    format!("{x:?}").to_lowercase()
}

/// The rows that may be hand-drawn: building kinds, then tree species.
pub fn families() -> Vec<String> {
    KINDS
        .iter()
        .map(|k| k.name().to_lowercase())
        .chain(kit::SPECIES.iter().map(|&s| lower(s)))
        .collect()
}

const KINDS: [BuildingKind; 4] = [
    BuildingKind::Hut,
    BuildingKind::Farm,
    BuildingKind::Storehouse,
    BuildingKind::Well,
];

/// A building's frame name: the season, plus " site" while building.
pub fn building_label(season: Season, built: bool) -> String {
    if built {
        lower(season)
    } else {
        format!("{} site", lower(season))
    }
}

/// A tree's frame name: season and stage, plus the look's number after the
/// first ("summer full", "summer full 2").
pub fn tree_label(season: Season, stage: Stage, look: usize) -> String {
    let base = format!("{} {}", lower(season), lower(stage));
    if look == 0 {
        base
    } else {
        format!("{base} {}", look + 1)
    }
}

/// FNV-1a, 64 bits: the export script writes the same hash of the source.
#[cfg_attr(not(test), allow(dead_code))]
pub fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Layers drawn bottom first into one canvas.
pub fn flat(layers: &[Canvas]) -> Canvas {
    match layers {
        [] => Canvas::new(0, 0),
        [one] => one.clone(),
        [first, rest @ ..] => {
            let mut c = first.clone();
            for l in rest {
                c.draw(l, 0, 0);
            }
            c
        }
    }
}

/// What breaks the style guide in a sprite: black (or near-black) texels,
/// or an outline that is not mostly the plum outline color.
#[cfg_attr(not(test), allow(dead_code))]
pub fn style_problems(c: &Canvas) -> Vec<String> {
    let solid = |x: i32, y: i32| c.get(x, y).is_some_and(|p| p[3] == 255);
    let mut out = Vec::new();
    let mut black = Vec::new();
    let (mut edge, mut dark_edge) = (0, 0);
    for y in 0..c.h {
        for x in 0..c.w {
            if !solid(x, y) {
                continue;
            }
            let rgb = c.rgb(x, y);
            if luma(rgb) < BLACK {
                black.push((x, y));
            }
            let on_edge = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|(dx, dy)| !solid(x + dx, y + dy));
            if on_edge {
                edge += 1;
                if luma(rgb) < DARK {
                    dark_edge += 1;
                }
            }
        }
    }
    if let Some(&(x, y)) = black.first() {
        out.push(format!(
            "{} black texels, the first at ({x}, {y}): outlines are plum #3b2a35, never black",
            black.len()
        ));
    }
    if edge > 0 && (dark_edge as f32) < OUTLINED * edge as f32 {
        out.push(format!(
            "only {dark_edge} of {edge} outline texels are dark: outline the sprite in plum #3b2a35"
        ));
    }
    out
}

/// Below this luma a texel reads as black. The darkest color in the style
/// is a villager's outline, #2f2220 (luma 37); plum #3b2a35 is 46.
const BLACK: f32 = 30.0;
/// Outline texels darker than this count as an outline.
const DARK: f32 = 110.0;
/// The share of a sprite's edge that must be dark. Snow and lit stump tops
/// make some edges light: the bakes never fall below 0.53 (a winter birch).
const OUTLINED: f32 = 0.4;

#[cfg(test)]
pub(crate) mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::art::atlas;
    use crate::art::buildings;
    use crate::art::canvas::{Rgb, hex};
    use crate::art::kit::{self, SPECIES, STAGES, TREE_LOOKS, WOOD_SPECIES};
    use crate::art::preview::save_png;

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
    const PLUM: Rgb = hex(0x3b2a35);

    /// PNG bytes of a canvas, written and read back through the game's own
    /// PNG writer.
    pub(crate) fn png_bytes(c: &Canvas) -> Vec<u8> {
        let path = std::env::temp_dir().join(format!(
            "terrarium-asset-{}-{:?}.png",
            std::process::id(),
            std::thread::current().id()
        ));
        save_png(&path, c).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        bytes
    }

    fn manifest(size: (i32, i32), foot: (i32, i32), layers: &[&str], frames: &[&str]) -> String {
        let q = |v: &[&str]| {
            v.iter()
                .map(|s| format!("{s:?}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        format!(
            "(source: \"00000000000000ff\", size: ({}, {}), foot: ({}, {}), layers: [{}], frames: [{}])",
            size.0,
            size.1,
            foot.0,
            foot.1,
            q(layers),
            q(frames)
        )
    }

    /// A sheet of `frames` x `layers` cells, each its own color in one texel.
    fn sheet(size: (i32, i32), frames: &[&str], layers: &[&str]) -> (Canvas, Vec<Vec<Canvas>>) {
        let (w, h) = size;
        let mut s = Canvas::new(w * frames.len() as i32, h * layers.len() as i32);
        let mut cells = Vec::new();
        for f in 0..frames.len() as i32 {
            let mut per_layer = Vec::new();
            for l in 0..layers.len() as i32 {
                let mut c = Canvas::new(w, h);
                let color = [40 + 50 * f as u8, 60 + 70 * l as u8, 90];
                c.rect(1 + l, 1 + f, 2, 2, color);
                s.draw(&c, f * w, l * h);
                per_layer.push(c);
            }
            cells.push(per_layer);
        }
        (s, cells)
    }

    fn opaque_edge(c: &Canvas) -> Vec<Rgb> {
        let solid = |x: i32, y: i32| c.get(x, y).is_some_and(|p| p[3] == 255);
        let mut out = Vec::new();
        for y in 0..c.h {
            for x in 0..c.w {
                if solid(x, y)
                    && [(1, 0), (-1, 0), (0, 1), (0, -1)]
                        .iter()
                        .any(|(dx, dy)| !solid(x + dx, y + dy))
                {
                    out.push(c.rgb(x, y));
                }
            }
        }
        out
    }

    #[test]
    fn slugs_and_frame_names() {
        assert_eq!(slug("hut"), "hut");
        assert_eq!(slug("food pile"), "food-pile");
        assert_eq!(building_label(Season::Winter, true), "winter");
        assert_eq!(building_label(Season::Spring, false), "spring site");
        assert_eq!(tree_label(Season::Summer, Stage::Full, 0), "summer full");
        assert_eq!(tree_label(Season::Autumn, Stage::Full, 2), "autumn full 3");
        assert_eq!(
            tree_label(Season::Winter, Stage::Sapling, 0),
            "winter sapling"
        );
        // The published FNV-1a test vectors.
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn a_sheet_reads_back_frame_by_frame_and_layer_by_layer() {
        let (frames, layers) = (["a", "b", "c"], ["trunk", "canopy"]);
        let (s, cells) = sheet((8, 6), &frames, &layers);
        let a = Asset::parse(
            "pine",
            &manifest((8, 6), (4, 5), &layers, &frames),
            &png_bytes(&s),
        )
        .expect("a good sheet");
        assert_eq!(
            (a.row.as_str(), a.size, a.foot, a.source),
            ("pine", (8, 6), (4, 5), 0xff)
        );
        assert_eq!(a.layers, ["trunk", "canopy"]);
        assert_eq!(a.frames, ["a", "b", "c"]);
        for (f, name) in frames.iter().enumerate() {
            assert_eq!(
                a.frame(name).as_deref(),
                Some(cells[f].as_slice()),
                "frame {name}"
            );
        }
        assert!(a.frame("d").is_none());
        let both = flat(&cells[1]);
        assert_eq!(
            both.rgb(1, 2),
            cells[1][0].rgb(1, 2),
            "the trunk shows where the canopy is clear"
        );
        assert_eq!(
            both.rgb(2, 2),
            cells[1][1].rgb(2, 2),
            "the canopy is drawn over the trunk"
        );
    }

    #[test]
    fn a_bad_sheet_is_refused_with_a_reason() {
        let (frames, layers) = (["a", "b"], ["sprite"]);
        let (s, _) = sheet((8, 6), &frames, &layers);
        let png = png_bytes(&s);
        let good = manifest((8, 6), (4, 5), &layers, &frames);
        assert!(Asset::parse("hut", &good, &png).is_ok());
        let cases = [
            (manifest((8, 5), (4, 4), &layers, &frames), "16x6"),
            (manifest((8, 6), (8, 5), &layers, &frames), "foot"),
            (manifest((8, 6), (4, 5), &layers, &["a", "a"]), "twice"),
            (manifest((8, 6), (4, 5), &[], &frames), "layer"),
            (
                manifest((4, 6), (2, 5), &layers, &["a", "b", "c"]),
                "3 frames",
            ),
            (good.replace("00000000000000ff", "not hex"), "source"),
            ("(size: (8, 6))".to_string(), "hut.ron"),
        ];
        for (m, why) in cases {
            let err = Asset::parse("hut", &m, &png)
                .err()
                .unwrap_or_else(|| panic!("{m} was accepted"));
            assert!(err.contains(why), "{m}: {err:?} should mention {why:?}");
        }
        assert!(
            Asset::parse("hut", &good, b"not a png")
                .unwrap_err()
                .contains("hut.png")
        );
    }

    #[test]
    fn without_an_asset_the_bake_is_drawn() {
        let none = Assets::none();
        for kind in KINDS {
            for season in SEASONS {
                for built in [true, false] {
                    let (a, b) = (
                        none.building(kind, season, built),
                        buildings::bake(kind, season, built),
                    );
                    assert_eq!(
                        (a.canvas, a.foot),
                        (b.canvas, b.foot),
                        "{kind:?} {season:?} {built}"
                    );
                }
            }
        }
        for species in SPECIES {
            for season in SEASONS {
                for stage in STAGES {
                    for look in 0..TREE_LOOKS {
                        let a = none.tree(species, season, stage, look);
                        let b =
                            kit::bake_tree(species, season, stage, kit::tree_seed(species, look));
                        assert_eq!(
                            (a.canopy, a.trunk, a.foot),
                            (b.canopy, b.trunk, b.foot),
                            "{species:?} {season:?} {stage:?} look {look}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn an_asset_replaces_the_bake_frame_by_frame() {
        let hut = buildings::bake(BuildingKind::Hut, Season::Summer, true);
        let size = (hut.canvas.w, hut.canvas.h);
        let (s, cells) = sheet(size, &["summer"], &["sprite"]);
        let m = manifest(size, hut.foot, &["sprite"], &["summer"]);
        let hut_asset = Asset::parse("hut", &m, &png_bytes(&s)).unwrap();
        let tree = kit::bake_tree(Species::Pine, Season::Summer, Stage::Full, 0);
        let tsize = (tree.canopy.w, tree.canopy.h);
        let (ts, tcells) = sheet(tsize, &["summer full 2"], &["trunk", "canopy"]);
        let tm = manifest(tsize, tree.foot, &["trunk", "canopy"], &["summer full 2"]);
        let pine_asset = Asset::parse("pine", &tm, &png_bytes(&ts)).unwrap();
        let art = Assets::from(vec![hut_asset, pine_asset]);

        let drawn = art.building(BuildingKind::Hut, Season::Summer, true);
        assert_eq!(
            (drawn.canvas, drawn.foot),
            (cells[0][0].clone(), hut.foot),
            "hand-drawn summer hut"
        );
        let winter = art.building(BuildingKind::Hut, Season::Winter, true);
        let baked = buildings::bake(BuildingKind::Hut, Season::Winter, true);
        assert_eq!(
            winter.canvas, baked.canvas,
            "a frame the asset lacks is baked"
        );
        let farm = art.building(BuildingKind::Farm, Season::Summer, true);
        assert_eq!(
            farm.canvas,
            buildings::bake(BuildingKind::Farm, Season::Summer, true).canvas
        );

        let t = art.tree(Species::Pine, Season::Summer, Stage::Full, 1);
        assert_eq!(
            (t.trunk, t.canopy, t.foot),
            (tcells[0][0].clone(), tcells[0][1].clone(), tree.foot)
        );
        let first = art.tree(Species::Pine, Season::Summer, Stage::Full, 0);
        let seed = kit::tree_seed(Species::Pine, 0);
        assert_eq!(
            first.canopy,
            kit::bake_tree(Species::Pine, Season::Summer, Stage::Full, seed).canopy
        );
    }

    /// Asset families are the building kinds and the tree species.
    fn family(row: &str) -> Option<Vec<atlas::Entry>> {
        let rows: Vec<String> = KINDS
            .iter()
            .map(|k| k.name().to_lowercase())
            .chain(SPECIES.iter().map(|s| format!("{s:?}").to_lowercase()))
            .collect();
        rows.iter().any(|r| r == row).then(|| {
            atlas::bakes()
                .into_iter()
                .filter(|e| e.row == row)
                .collect()
        })
    }

    #[test]
    fn every_family_has_one_frame_size_and_foot() {
        for kind in KINDS {
            let row = kind.name().to_lowercase();
            let e = family(&row).unwrap();
            assert!(!e.is_empty(), "{row}");
            for x in &e {
                assert_eq!(
                    ((x.canvas.w, x.canvas.h), x.foot),
                    ((e[0].canvas.w, e[0].canvas.h), e[0].foot),
                    "{row} / {}",
                    x.label
                );
            }
        }
        for s in SPECIES {
            let row = format!("{s:?}").to_lowercase();
            let e = family(&row).unwrap();
            let looks = if WOOD_SPECIES.contains(&s) {
                TREE_LOOKS
            } else {
                1
            };
            assert_eq!(
                e.len(),
                SEASONS.len() * STAGES.len() + SEASONS.len() * (looks - 1),
                "{row} frames"
            );
            for x in &e {
                assert_eq!(
                    ((x.canvas.w, x.canvas.h), x.foot),
                    ((32, 48), (16, 46)),
                    "{row} / {}",
                    x.label
                );
                let names: Vec<&str> = x.layers.iter().map(|(n, _)| *n).collect();
                assert_eq!(names, ["trunk", "canopy"], "{row} / {}", x.label);
            }
        }
    }

    #[test]
    fn embedded_assets_fit_their_family() {
        assert_eq!(embedded().all().len(), EMBEDDED.len());
        for a in embedded().all() {
            let e = family(&a.row)
                .unwrap_or_else(|| panic!("{} is not a building kind or tree species", a.row));
            let (size, foot) = ((e[0].canvas.w, e[0].canvas.h), e[0].foot);
            assert_eq!(
                (a.size, a.foot),
                (size, foot),
                "{}: frame size and foot",
                a.row
            );
            for name in &a.frames {
                assert!(
                    e.iter().any(|x| &x.label == name),
                    "{}: no frame is called {name:?}",
                    a.row
                );
            }
            if SPECIES
                .iter()
                .any(|s| format!("{s:?}").to_lowercase() == a.row)
            {
                assert_eq!(a.layers, ["trunk", "canopy"], "{}: tree layers", a.row);
            }
        }
    }

    #[test]
    fn embedded_assets_keep_the_style() {
        for a in embedded().all() {
            for name in &a.frames {
                let p = style_problems(&flat(&a.frame(name).unwrap()));
                assert!(p.is_empty(), "{} / {name}: {p:?}", a.row);
            }
        }
    }

    #[test]
    fn embedded_assets_are_exported_from_their_current_source() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/art");
        for a in embedded().all() {
            let src = dir.join(format!("{}.aseprite", slug(&a.row)));
            let bytes = std::fs::read(&src).unwrap_or_else(|e| panic!("{}: {e}", src.display()));
            assert_eq!(
                a.source,
                fnv1a(&bytes),
                "{}: run scripts/export-art.ps1 after editing {}",
                a.row,
                src.display()
            );
        }
    }

    #[test]
    fn the_bakes_keep_the_style() {
        for e in atlas::bakes() {
            let p = style_problems(&e.canvas);
            assert!(p.is_empty(), "{} / {}: {p:?}", e.row, e.label);
        }
    }

    #[test]
    fn style_checks_catch_black_and_a_missing_outline() {
        let mut good = Canvas::new(8, 8);
        good.rect(1, 1, 6, 6, PLUM);
        good.rect(2, 2, 4, 4, [200, 120, 90]);
        assert!(
            style_problems(&good).is_empty(),
            "{:?}",
            style_problems(&good)
        );
        assert!(opaque_edge(&good).iter().all(|&c| c == PLUM));
        let mut black = good.clone();
        black.put(3, 3, [0, 0, 0]);
        assert!(
            style_problems(&black).iter().any(|p| p.contains("black")),
            "black"
        );
        let mut bare = Canvas::new(8, 8);
        bare.rect(1, 1, 6, 6, [200, 120, 90]);
        assert!(
            style_problems(&bare).iter().any(|p| p.contains("outline")),
            "no outline"
        );
    }
}
