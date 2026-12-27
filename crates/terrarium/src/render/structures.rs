//! The buildings, campfire, and stockpiles as textures (W1c), baked once a
//! season from `art::buildings` (or hand-drawn, `art::assets`) and drawn
//! standing on their footprints; the campfire burns and huts' chimneys
//! smoke as Aseprite animations, played by `art::anim::frame_at`.

use std::collections::HashMap;

use macroquad::prelude::*;
use terrarium_core::World;
use terrarium_core::camp::{self, BuildingKind};
use terrarium_core::time::Season;
use terrarium_core::villager::Good;

use crate::art::anim;
use crate::art::assets::{self, Animation};
use crate::art::buildings::{self, PILE_LEVELS};
use crate::art::canvas::Canvas;
use crate::art::homes::{self, Home};
use crate::art::trouble;
use crate::camera::Camera;
use crate::render::lod;
use crate::render::paint::TILE_PX;

pub const KINDS: [BuildingKind; 4] = [
    BuildingKind::Hut,
    BuildingKind::Farm,
    BuildingKind::Storehouse,
    BuildingKind::Well,
];
/// How long the ladder is, in texels: up to the hole in the roof.
pub const LADDER: i32 = 30;
const GOODS: [Good; 3] = [Good::Food, Good::Wood, Good::Stone];

/// A texture and the texel in it that stands on the ground.
struct Piece {
    tex: Texture2D,
    size: Vec2,
    foot: Vec2,
}

impl Piece {
    fn new(c: &Canvas, foot: (i32, i32)) -> Piece {
        let tex = Texture2D::from_rgba8(c.w as u16, c.h as u16, &c.rgba());
        tex.set_filter(FilterMode::Nearest);
        Piece {
            tex,
            size: vec2(c.w as f32, c.h as f32),
            foot: vec2(foot.0 as f32, foot.1 as f32),
        }
    }

    /// Where the sprite's top-left lands for a foot at world point `at`.
    fn corner(&self, at: Vec2, cam: &Camera, screen: Vec2) -> Vec2 {
        let t = TILE_PX as f32;
        cam.on_pixel(at - self.foot / t, screen)
    }

    /// Draw with the foot at world point `at` (in tiles).
    fn draw(&self, at: Vec2, cam: &Camera, screen: Vec2) {
        self.tinted(at, WHITE, cam, screen);
    }

    fn tinted(&self, at: Vec2, tint: Color, cam: &Camera, screen: Vec2) {
        let a = self.corner(at, cam, screen);
        self.tex.set_filter(lod::filter(cam.real_scale()));
        draw_texture_ex(
            &self.tex,
            a.x,
            a.y,
            tint,
            DrawTextureParams {
                dest_size: Some(self.size * cam.scale / TILE_PX as f32),
                ..Default::default()
            },
        );
    }
}

/// Where a building on `tile` meets the ground: the middle of its
/// footprint's south edge.
pub fn foot(kind: BuildingKind, tile: u32, w: u32) -> Vec2 {
    let wide = camp::size(kind).0 as f32;
    vec2((tile % w) as f32 + wide / 2.0, (tile / w) as f32 + 1.0)
}

#[derive(Default)]
pub struct StructureSprites {
    season: Option<Season>,
    /// Per kind (in `KINDS` order): built, then site.
    buildings: Vec<(Piece, Piece)>,
    fire: Vec<Piece>,
    fire_ms: Vec<u32>,
    /// Chimney smoke, if it is drawn, and how long each frame shows.
    smoke: Vec<Piece>,
    smoke_ms: Vec<u32>,
    /// Finished homes, each look once it is seen, and from the foot of each
    /// to the top of its chimney, in texels.
    homes: HashMap<Home, (Piece, (i32, i32))>,
    /// The light around a home, each look once it is needed.
    rims: HashMap<Home, Piece>,
    garden: Option<Piece>,
    /// Against the wall while a roof is mended.
    ladder: Option<Piece>,
    /// Per good (in `GOODS` order): levels 1 to `PILE_LEVELS`.
    piles: Vec<Vec<Piece>>,
}

impl StructureSprites {
    pub fn new() -> StructureSprites {
        StructureSprites::default()
    }

    /// Bake the season's look, once per season.
    pub fn prepare(&mut self, season: Season) {
        if self.season == Some(season) {
            return;
        }
        self.buildings = KINDS
            .iter()
            .map(|&k| {
                let (a, b) = (
                    assets::embedded().building(k, season, true),
                    assets::embedded().building(k, season, false),
                );
                (Piece::new(&a.canvas, a.foot), Piece::new(&b.canvas, b.foot))
            })
            .collect();
        self.homes.clear();
        self.rims.clear();
        let garden = homes::garden(season);
        let bottom = |c: &Canvas| (c.w / 2, c.h - 1);
        self.garden = Some(Piece::new(&garden, bottom(&garden)));
        let ladder = trouble::ladder(LADDER);
        self.ladder = Some(Piece::new(&ladder, bottom(&ladder)));
        let pieces = |a: &Animation| -> Vec<Piece> {
            a.frames.iter().map(|c| Piece::new(c, a.foot)).collect()
        };
        let fire = assets::embedded().campfire();
        self.fire = pieces(&fire);
        self.fire_ms = fire.durations;
        if let Some(smoke) = assets::embedded().smoke() {
            self.smoke = pieces(&smoke);
            self.smoke_ms = smoke.durations;
        }
        self.piles = GOODS
            .iter()
            .map(|&g| {
                (1..=PILE_LEVELS)
                    .map(|l| {
                        let c = buildings::bake_pile(g, l);
                        Piece::new(&c, bottom(&c))
                    })
                    .collect()
            })
            .collect();
        self.season = Some(season);
    }

    /// Bake the look of a home, once a season.
    pub fn prepare_home(&mut self, home: Home) {
        let Some(season) = self.season else {
            return;
        };
        self.homes.entry(home).or_insert_with(|| {
            let a = homes::look(home, season);
            let up = (a.chimney.0 - a.foot.0, a.chimney.1 - a.foot.1);
            (Piece::new(&a.canvas, a.foot), up)
        });
    }

    /// Bake the light around a home, once a season.
    pub fn prepare_rim(&mut self, home: Home) {
        let Some(season) = self.season else {
            return;
        };
        self.rims.entry(home).or_insert_with(|| {
            let a = homes::look(home, season);
            let foot = (a.foot.0 + homes::RIM, a.foot.1 + homes::RIM);
            Piece::new(&homes::rim(&a.canvas), foot)
        });
    }

    /// The light around a finished home whose foot is at `at`: behind it.
    pub fn draw_rim(&self, home: Home, at: Vec2, tint: Color, cam: &Camera, screen: Vec2) {
        if let Some(p) = self.rims.get(&home) {
            p.tinted(at, tint, cam, screen);
        }
    }

    /// A finished home standing with its foot at `at`.
    pub fn draw_home(&self, home: Home, at: Vec2, tint: Color, cam: &Camera, screen: Vec2) {
        if let Some((p, _)) = self.homes.get(&home) {
            p.tinted(at, tint, cam, screen);
        }
    }

    /// The garden on the two tiles from `west` eastward.
    pub fn draw_garden(&self, west: u32, w: u32, tint: Color, cam: &Camera, screen: Vec2) {
        if let Some(p) = &self.garden {
            p.tinted(garden_foot(west, w), tint, cam, screen);
        }
    }

    /// The ladder with its foot at `at`.
    pub fn draw_ladder(&self, at: Vec2, cam: &Camera, screen: Vec2) {
        if let Some(p) = &self.ladder {
            p.draw(at, cam, screen);
        }
    }

    /// `kind` (finished, or a site with its frame up) standing with its
    /// foot at `at`. Returns the sprite's top in screen pixels, for a
    /// progress bar above it.
    pub fn draw_building(
        &self,
        kind: BuildingKind,
        built: bool,
        at: Vec2,
        cam: &Camera,
        screen: Vec2,
    ) -> Option<f32> {
        let k = KINDS.iter().position(|&x| x == kind)?;
        let (done, site) = self.buildings.get(k)?;
        let p = if built { done } else { site };
        p.draw(at, cam, screen);
        Some(p.corner(at, cam, screen).y)
    }

    /// A finished `kind` that is not there yet: in hand, over `at`.
    pub fn draw_tinted(
        &self,
        kind: BuildingKind,
        at: Vec2,
        tint: Color,
        cam: &Camera,
        screen: Vec2,
    ) {
        let k = KINDS.iter().position(|&x| x == kind);
        if let Some((done, _)) = k.and_then(|k| self.buildings.get(k)) {
            done.tinted(at, tint, cam, screen);
        }
    }

    /// The camp whose fire is on the tile centered at `center`: food,
    /// wood, and stone piled behind the fire at `spots` (see
    /// `pile_spots`), then the fire, flickering with `t`.
    pub fn draw_camp(
        &self,
        center: Vec2,
        spots: [Vec2; 3],
        stock: [u32; 3],
        // None on a campfire evening: a taller one burns in its place.
        fire: Option<f64>,
        cam: &Camera,
        screen: Vec2,
    ) {
        for (i, &n) in stock.iter().enumerate() {
            let level = n.div_ceil(10).min(PILE_LEVELS);
            if level == 0 {
                continue;
            }
            if let Some(p) = self.piles.get(i).and_then(|v| v.get(level as usize - 1)) {
                p.draw(spots[i], cam, screen);
            }
        }
        let f = fire.map(|t| anim::frame_at(&self.fire_ms, t));
        if let Some(p) = f.and_then(|f| self.fire.get(f)) {
            p.draw(center + vec2(0.0, 0.45), cam, screen);
        }
    }

    /// Smoke rising from the chimney of a home whose foot is at `at`, `t`
    /// seconds into its loop.
    pub fn draw_smoke(&self, home: Home, at: Vec2, t: f64, cam: &Camera, screen: Vec2) {
        let f = anim::frame_at(&self.smoke_ms, t);
        if let (Some(p), Some((_, up))) = (self.smoke.get(f), self.homes.get(&home)) {
            p.draw(smoke_foot(at, *up), cam, screen);
        }
    }
}

/// How far a garden's fence stands in front of its tiles, in texels: taller
/// than a tile, it would cover the front of the house.
pub const FENCE: i32 = 4;

/// Where a garden on the two tiles from `west` eastward meets the ground.
pub fn garden_foot(west: u32, w: u32) -> Vec2 {
    let front = FENCE as f32 / TILE_PX as f32;
    vec2((west % w) as f32 + 1.0, (west / w) as f32 + 1.0 + front)
}

/// Where smoke stands (its foot, in tiles) over a home whose foot is at `at`
/// and whose chimney's top is `up` texels from there: just above it.
pub fn smoke_foot(at: Vec2, up: (i32, i32)) -> Vec2 {
    at + vec2(up.0 as f32, (up.1 - 1) as f32) / TILE_PX as f32
}

/// Where the food, wood, and stone piles stand (their feet, in tiles) for
/// the camp on `camp`: in a row behind the fire, centered on it, or slid
/// away from water so that no pile hangs out over a river or the sea.
pub fn pile_spots(world: &World, camp: u32) -> [Vec2; 3] {
    let w = world.width();
    let c = vec2((camp % w) as f32 + 0.5, (camp / w) as f32 + 0.5);
    // A pile is a tile wide and a tile tall above its foot.
    let dry = |p: Vec2| {
        [p.x - 0.45, p.x + 0.45].into_iter().all(|x| {
            [p.y - 0.95, p.y - 0.05].into_iter().all(|y| {
                x >= 0.0
                    && y >= 0.0
                    && (x as u32) < w
                    && (y as u32) < world.height()
                    && !world.terrain(x as u32, y as u32).is_water()
            })
        })
    };
    let row = |xs: [f32; 3]| xs.map(|dx| c + vec2(dx, -0.1));
    let layouts = [
        row([-0.6, 0.0, 0.6]),
        row([-1.2, -0.6, 0.0]),
        row([0.0, 0.6, 1.2]),
        // Water on both sides: one behind another, back to front.
        [-1.5, -0.8, -0.1].map(|dy| c + vec2(0.0, dy)),
    ];
    layouts
        .into_iter()
        .find(|l| l.iter().all(|&p| dry(p)))
        .unwrap_or_else(|| row([-0.3, 0.0, 0.3]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrarium_core::{Resource, Terrain};

    /// A 32 x 32 grass world with river tiles at `river` columns.
    fn world(river: &[u32]) -> World {
        let n = 32 * 32;
        let terrain: Vec<Terrain> = (0..n)
            .map(|i| {
                if river.contains(&(i as u32 % 32)) {
                    Terrain::River
                } else {
                    Terrain::Grass
                }
            })
            .collect();
        World::new(
            32,
            32,
            terrarium_core::world::Layers {
                elevation: vec![128; n],
                moisture: vec![128; n],
                terrain,
                resource: vec![Resource::None; n],
                amount: vec![0; n],
                wood: vec![0; n],
            },
        )
        .unwrap()
    }

    /// The tiles a pile with its foot at `p` covers: a tile wide, a tile
    /// tall above its foot.
    fn under(p: Vec2) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        for x in [p.x - 0.45, p.x + 0.45] {
            for y in [p.y - 0.95, p.y - 0.05] {
                out.push((x.floor() as i32, y.floor() as i32));
            }
        }
        out
    }

    #[test]
    fn smoke_rises_from_the_top_of_every_hut_chimney() {
        use crate::art::assets;
        use crate::art::buildings::HUT_CHIMNEY;
        for season in [
            Season::Spring,
            Season::Summer,
            Season::Autumn,
            Season::Winter,
        ] {
            let hut = assets::embedded().building(BuildingKind::Hut, season, true);
            let (x, y) = HUT_CHIMNEY;
            let at = |x, y| hut.canvas.get(x, y).map_or(0, |p| p[3]);
            assert_eq!(
                at(x, y),
                255,
                "{season:?}: the chimney top at {HUT_CHIMNEY:?}"
            );
            assert_eq!(at(x, y - 1), 0, "{season:?}: nothing above the chimney");
            for dy in 1..4 {
                assert_eq!(at(x, y + dy), 255, "{season:?}: the chimney below its top");
            }
        }
        let f = smoke_foot(vec2(10.0, 20.0), (7, -42));
        let t = TILE_PX as f32;
        let want = vec2(10.0 + 7.0 / t, 20.0 - 43.0 / t);
        assert!((f - want).length() < 1e-5, "{f:?}, not {want:?}");
    }

    #[test]
    fn camp_piles_stand_on_land_beside_a_river() {
        for river in [vec![17], vec![15], vec![15, 17]] {
            let w = world(&river);
            let camp = w.idx(16, 16) as u32;
            for p in pile_spots(&w, camp) {
                for (x, y) in under(p) {
                    let t = w.terrain(x as u32, y as u32);
                    assert!(
                        !t.is_water(),
                        "river at {river:?}: a pile at {p:?} hangs over {t:?} at ({x}, {y})"
                    );
                }
            }
        }
    }

    #[test]
    fn on_open_ground_the_piles_are_centered_on_the_fire() {
        let w = world(&[]);
        let camp = w.idx(16, 16) as u32;
        let [a, b, c] = pile_spots(&w, camp);
        assert!((b.x - 16.5).abs() < 1e-4, "the middle pile at {b:?}");
        assert!((a.x + c.x - 33.0).abs() < 1e-4, "{a:?} and {c:?}");
        assert!(a.x < b.x && b.x < c.x);
        assert!(a.y == b.y && b.y == c.y && b.y < 17.0, "behind the fire");
    }
}
