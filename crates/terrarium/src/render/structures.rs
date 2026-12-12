//! The buildings, campfire, and stockpiles as textures (W1c), baked once a
//! season from `art::buildings` and drawn standing on their footprints.

use macroquad::prelude::*;
use terrarium_core::camp::BuildingKind;
use terrarium_core::time::Season;
use terrarium_core::villager::Good;

use crate::art::buildings::{self, FIRE_FRAMES, PILE_LEVELS};
use crate::art::canvas::Canvas;
use crate::camera::Camera;
use crate::render::paint::TILE_PX;

const KINDS: [BuildingKind; 4] = [
    BuildingKind::Hut,
    BuildingKind::Farm,
    BuildingKind::Storehouse,
    BuildingKind::Well,
];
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
        cam.world_to_screen(at - self.foot / t, screen).round()
    }

    /// Draw with the foot at world point `at` (in tiles).
    fn draw(&self, at: Vec2, cam: &Camera, screen: Vec2) {
        let a = self.corner(at, cam, screen);
        draw_texture_ex(
            &self.tex,
            a.x,
            a.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(self.size * cam.scale / TILE_PX as f32),
                ..Default::default()
            },
        );
    }
}

#[derive(Default)]
pub struct StructureSprites {
    season: Option<Season>,
    /// Per kind (in `KINDS` order): built, then site.
    buildings: Vec<(Piece, Piece)>,
    fire: Vec<Piece>,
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
                    buildings::bake(k, season, true),
                    buildings::bake(k, season, false),
                );
                (Piece::new(&a.canvas, a.foot), Piece::new(&b.canvas, b.foot))
            })
            .collect();
        let bottom = |c: &Canvas| (c.w / 2, c.h - 1);
        self.fire = (0..FIRE_FRAMES)
            .map(|f| {
                let c = buildings::bake_campfire(f);
                Piece::new(&c, bottom(&c))
            })
            .collect();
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

    /// The camp whose fire is on the tile centered at `center`: food,
    /// wood, and stone piled behind the fire, then the fire, flickering
    /// with `t`.
    pub fn draw_camp(&self, center: Vec2, stock: [u32; 3], t: f64, cam: &Camera, screen: Vec2) {
        for (i, &n) in stock.iter().enumerate() {
            let level = n.div_ceil(10).min(PILE_LEVELS);
            if level == 0 {
                continue;
            }
            if let Some(p) = self.piles.get(i).and_then(|v| v.get(level as usize - 1)) {
                let dx = (i as f32 - 1.0) * 0.6;
                p.draw(center + vec2(dx, -0.1), cam, screen);
            }
        }
        let f = (t * 8.0) as usize % FIRE_FRAMES;
        if let Some(p) = self.fire.get(f) {
            p.draw(center + vec2(0.0, 0.45), cam, screen);
        }
    }
}
