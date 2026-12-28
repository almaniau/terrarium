//! Procedural tile art. Pure CPU code (no GPU), so it is unit-testable.
//! Every pixel is drawn in code: no external or third-party assets.
//!
//! Since W1 the terrain is the cozy world kit at 16 px per tile: soft
//! ground, organic edges, soft ledges where the land steps, worn paths,
//! and the woods' trees, baked chunk by chunk as windows of one big bake.

use terrarium_core::land::Growth;
use terrarium_core::passage;
use terrarium_core::time::Season;
use terrarium_core::{CHUNK_SIZE, Resource, Terrain, World};

use super::clutter;
use super::ground::{GroundRules, MARGIN, WorldGround};
use crate::art::assets;
use crate::art::canvas::{Canvas, hex};
use crate::art::kit::{self, O, STAGES, Species, Stage, TREE_LOOKS, TreeArt};
use crate::art::scenery;
use crate::art::trouble;
use crate::art::turf;
use crate::art::year::{self, Falling, Look};

/// Texels per tile in the baked chunk texture.
pub const TILE_PX: u32 = 16;
/// Chunk texture side in texels (512 => 1 MiB RGBA per chunk).
pub const CHUNK_PX: u32 = CHUNK_SIZE * TILE_PX;
pub const CHUNK_BYTES: usize = (CHUNK_PX * CHUNK_PX * 4) as usize;

type Rgb = [u8; 3];

/// The open sea's color on a day: the terrain's deepest water, the far
/// map's open sea, and the background beyond the world are all this, so
/// the world has no visible edge at any zoom.
pub fn sea(look: impl Into<Look>) -> Rgb {
    kit::palette(look).water[0]
}
const SHALLOW: Rgb = [84, 146, 176];
const RIVER: Rgb = [92, 158, 190];
const SAND: Rgb = [231, 214, 166];
const MOUNTAIN: Rgb = [146, 138, 132];
const SNOW: Rgb = [238, 240, 244];
const FOAM: Rgb = [206, 230, 236];
const SOIL: Rgb = [150, 114, 78];

/// The colors of the map on one day.
#[derive(Clone, Copy)]
struct Palette {
    look: Look,
    sea: Rgb,
    /// The middle tones of open ground: bare, and under snow.
    open: (Rgb, Rgb),
    /// The earth about quarries.
    broken: Rgb,
    /// One canopy color per patch of trees.
    trees: [Rgb; 3],
    highlight: Rgb,
}

fn palette(look: Look) -> Palette {
    // Bare twigs, and the pines among the other trees.
    const TWIGS: Rgb = hex(0x93746e);
    const PINES: Rgb = hex(0x32624a);
    let own = |k: usize| {
        let seed = kit::tree_seed(Species::Oak, k);
        let c = year::crown(Species::Oak, seed, look);
        let leaf = |i: usize| year::mix(c.leaves[i], c.blossom[i], c.bloom);
        (
            year::mix(TWIGS, leaf(2), c.full),
            year::mix(TWIGS, leaf(3), c.full),
        )
    };
    let dim = |c: Rgb| year::mix([0; 3], c, 0.86);
    let light = year::mix(dim(own(0).1), PINES, 0.15);
    let land = kit::palette(look);
    Palette {
        look,
        sea: land.water[0],
        open: (land.bare[1], land.grass[1]),
        broken: broken(look).0,
        trees: [0, 1, 2].map(|k| year::mix(dim(own(k).0), PINES, 0.15)),
        highlight: year::mix(light, SNOW, look.cold()),
    }
}

impl Palette {
    /// Open ground: the middle tone it has close up, `level` steps up.
    fn open_ground(&self, level: u8) -> Rgb {
        let bare = turf::raise(self.open.0, level, self.look.bare());
        if !self.look.white() {
            return bare;
        }
        let snow = turf::raise(self.open.1, level, Season::Winter);
        year::mix(bare, snow, self.look.cover())
    }

    fn base_color(&self, t: Terrain, level: u8) -> Rgb {
        match t {
            Terrain::DeepWater => self.sea,
            Terrain::ShallowWater => SHALLOW,
            Terrain::River => RIVER,
            Terrain::Sand => SAND,
            Terrain::Grass | Terrain::Forest | Terrain::Hills => self.open_ground(level),
            Terrain::Mountain => MOUNTAIN,
            Terrain::Farmland => SOIL,
        }
    }
}

/// The sim's tile hash: trees stand where the sim says they do.
#[inline]
fn hash2(x: u32, y: u32) -> u32 {
    passage::tile_hash(x, y)
}

#[inline]
fn shade(c: Rgb, delta: i32) -> Rgb {
    c.map(|v| (i32::from(v) + delta).clamp(0, 255) as u8)
}

/// The broken ground about quarries: its earth, and the clods in it.
fn broken(look: Look) -> (Rgb, Rgb) {
    let by = |warm: u32, winter: u32| year::mix(hex(warm), hex(winter), look.cold());
    (by(0xb7a98c, 0xc2b8ac), by(0x8f826c, 0x978b7e))
}

/// Paints the world's terrain with the cozy world kit, as it looks on
/// one day.
pub struct Painter {
    look: Look,
    season: Season,
    rules: GroundRules,
    /// Every look of every kind of tree at every stage (`art_index`), and
    /// after them, while there are any, the firs with lights.
    trees: Vec<TreeArt>,
    /// The camp, for the fruit trees around it.
    town: Option<u32>,
    /// What a dry week does to the fields, by tile.
    fields: Vec<Field>,
    /// Every kind of clutter's look (`clutter::KINDS` order): base, top,
    /// and foot.
    clutter: Vec<(Canvas, Canvas, (i32, i32))>,
}

/// Bridge planks over a river.
pub const PLANK: Rgb = hex(0xb98a5e);

/// The kinds of tree the world grows, in look order: the woods' three,
/// then fruit trees near town (W2).
pub const GROVE: [Species; 4] = [Species::Oak, Species::Birch, Species::Pine, Species::Fruit];

/// Lowland trees within this many tiles of camp (Chebyshev) bear fruit.
pub const FRUIT_RADIUS: u32 = 10;

/// How far a tree is felled, from the sim's wood left on its tile: each
/// forest tile starts with 4, and every chop takes one.
pub fn tree_stage(wood: u8) -> Stage {
    match wood {
        0 | 1 => Stage::Stump,
        2 => Stage::Young,
        _ => Stage::Full,
    }
}

/// Where a look at a stage sits in the tree table (`Painter::tree_art`).
pub fn art_index(look: usize, stage: Stage) -> usize {
    let k = STAGES.iter().position(|&s| s == stage).unwrap_or(0);
    k * GROVE.len() * TREE_LOOKS + look
}

/// Where a tree of the world stands: its tile, which look (species *
/// `TREE_LOOKS` + variant, species in `GROVE` order), its stage, and its
/// foot in world texels (`TILE_PX` per tile).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stand {
    pub tile: u32,
    pub look: usize,
    pub stage: Stage,
    pub foot: (i32, i32),
}

/// The trees standing on tiles `tx0..=tx1` x `ty0..=ty1` (clipped to the
/// world), back to front: by foot row, then left to right. Open ground in
/// the woods grows saplings; trees near `town` (the camp) bear fruit.
pub fn stands(
    world: &World,
    town: Option<u32>,
    tx0: i32,
    ty0: i32,
    tx1: i32,
    ty1: i32,
) -> Vec<Stand> {
    let (ww, wh) = (world.width() as i32, world.height() as i32);
    let mut out = Vec::new();
    for ty in ty0.max(0)..=ty1.min(wh - 1) {
        for tx in tx0.max(0)..=tx1.min(ww - 1) {
            out.extend(stand_at(world, town, tx, ty));
        }
    }
    out.sort_by_key(|s| (s.foot.1, s.foot.0));
    out
}

/// Fruit trees near town keep to small orchards, a few tiles across: about
/// a third of the woods there.
fn fruitful(world: &World, i: usize) -> bool {
    let (mx, my) = world.map_xy(i);
    let cell = hash2(mx.div_euclid(4) as u32, my.div_euclid(3) as u32);
    (cell >> 11).is_multiple_of(3)
}

/// The tree standing on tile (`tx`, `ty`) of the world, if there is one.
pub fn stand_at(world: &World, town: Option<u32>, tx: i32, ty: i32) -> Option<Stand> {
    let i = world.idx(tx as u32, ty as u32);
    // Trees (never where a house stands: only an older save's house
    // can), and saplings on the woods' open ground, off the cuts.
    let tree = world.object_at(i) == Some(passage::Object::Tree);
    let sapling = !tree
        && world.terrain_at(i) == Terrain::Forest
        && world.wood_at(i) > 0
        && world.object_at(i).is_none()
        && !world.decor_at(i)
        && !world.cut_at(i);
    if !tree && !sapling {
        return None;
    }
    let r = world.tile_hash_at(i);
    // Every third gap only, so the woods can breathe.
    if sapling && !(r >> 12).is_multiple_of(3) {
        return None;
    }
    let stage = match world.growth_at(i) {
        _ if sapling => Stage::Sapling,
        // A planted one shows how far it has grown.
        Some(Growth::Sapling) => Stage::Sapling,
        Some(Growth::Young) => Stage::Young,
        _ => tree_stage(world.wood_at(i)),
    };
    Some(tree_on(world, town, tx, ty, stage))
}

/// The tree that stands on tile (`tx`, `ty`), or would.
pub fn tree_on(world: &World, town: Option<u32>, tx: i32, ty: i32, stage: Stage) -> Stand {
    let t = TILE_PX as i32;
    let i = world.idx(tx as u32, ty as u32);
    let r = world.tile_hash_at(i);
    let near_town = town.is_some_and(|c| {
        let (cx, cy) = world.xy(c as usize);
        (tx as u32).abs_diff(cx).max((ty as u32).abs_diff(cy)) <= FRUIT_RADIUS
    });
    // Hills grow pines; lowland near town has small orchards; other
    // lowland woods are half oak, a quarter birch, and a quarter pine, so
    // winter woods keep some green.
    let species = if world.level_at(i) >= 2 {
        2
    } else if near_town && fruitful(world, i) {
        3
    } else {
        match (r >> 8) % 100 {
            0..50 => 0,
            50..75 => 1,
            _ => 2,
        }
    };
    Stand {
        tile: i as u32,
        look: species * TREE_LOOKS + ((r >> 16) as usize % TREE_LOOKS),
        stage,
        foot: (
            // Rows half a step apart, so woods show no grid.
            tx * t + t / 2 + stagger(ty) + ((r >> 20) % 5) as i32 - 2,
            ty * t + 10 + ((r >> 24) % 6) as i32,
        ),
    }
}

/// The trees whose look reaches the window of `w` x `h` texels at
/// (`x0`, `y0`): a tile to each side and three tiles up.
fn stands_for(world: &World, town: Option<u32>, x0: i32, y0: i32, w: i32, h: i32) -> Vec<Stand> {
    let t = TILE_PX as i32;
    let (tx0, ty0) = (x0.div_euclid(t), y0.div_euclid(t));
    let (tx1, ty1) = ((x0 + w - 1).div_euclid(t), (y0 + h - 1).div_euclid(t));
    stands(world, town, tx0 - 1, ty0, tx1 + 1, ty1 + 3)
}

/// A field tile in a dry week: cracked, or green with what a well would do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Field {
    pub tile: u32,
    pub dry: bool,
}

impl Painter {
    /// How many tree looks there are (`Stand::look` is below this).
    pub const TREE_LOOKS_ALL: usize = GROVE.len() * TREE_LOOKS * STAGES.len();

    /// Which of the tree table a tree wears on this day.
    pub fn index(world: &World, town: Option<u32>, look: Look, s: &Stand) -> usize {
        if year::lit(world, town, look, s) {
            Painter::TREE_LOOKS_ALL + s.look % TREE_LOOKS
        } else {
            art_index(s.look, s.stage)
        }
    }

    /// The whole tree table.
    pub fn tree_arts(&self) -> &[TreeArt] {
        &self.trees
    }

    /// Entry `k` of the tree table: see `art_index`.
    pub fn tree_art(&self, k: usize) -> &TreeArt {
        &self.trees[k]
    }

    /// Draw the bodies of the trees whose canopies reach the window at
    /// (`x0`, `y0`) onto `c`: for the half and quarter sizes, where trees
    /// are not sprites. Their shadows are already part of the ground.
    pub fn stamp_trees(&self, c: &mut Canvas, world: &World, x0: i32, y0: i32) {
        for s in stands_for(world, self.town, x0, y0, c.w, c.h) {
            let tree = &self.trees[Painter::index(world, self.town, self.look, &s)];
            let (ox, oy) = (s.foot.0 - tree.foot.0 - x0, s.foot.1 - tree.foot.1 - y0);
            c.draw(&tree.trunk, ox, oy);
            c.draw(&tree.canopy, ox, oy);
        }
    }

    pub fn new(look: impl Into<Look>) -> Painter {
        Painter::with_town(look, None)
    }

    /// Draw the clutter reaching the window at (`x0`, `y0`) onto `c`: the
    /// bits that lie still, or (`swaying`) the bits that sway, upright.
    pub fn stamp_clutter(
        &self,
        c: &mut Canvas,
        world: &World,
        paths: &[bool],
        x0: i32,
        y0: i32,
        swaying: bool,
    ) {
        let t = TILE_PX as i32;
        let (tx0, ty0) = (x0.div_euclid(t) - 1, y0.div_euclid(t) - 1);
        let (tx1, ty1) = ((x0 + c.w).div_euclid(t) + 1, (y0 + c.h).div_euclid(t) + 1);
        let bits = clutter::scatter(world, paths, self.town, self.look, tx0, ty0, tx1, ty1);
        for b in bits.iter().filter(|b| b.kind.sways() == swaying) {
            let (base, top, foot) = &self.clutter[b.kind.index()];
            let (ox, oy) = (b.foot.0 - foot.0 - x0, b.foot.1 - foot.1 - y0);
            c.draw(base, ox, oy);
            c.draw(top, ox, oy);
        }
    }

    pub fn look(&self) -> Look {
        self.look
    }

    /// A painter whose woods know where town is, so trees near it bear
    /// fruit.
    pub fn with_town(look: impl Into<Look>, town: Option<u32>) -> Painter {
        let look = look.into();
        // Hand-drawn where the art has the frame, else baked; in
        // `art_index` order: by stage, then species, then variant.
        let art = assets::embedded();
        let mut trees: Vec<TreeArt> = STAGES
            .iter()
            .flat_map(|&st| {
                GROVE
                    .iter()
                    .flat_map(move |&sp| (0..TREE_LOOKS).map(move |v| art.tree(sp, look, st, v)))
            })
            .collect();
        for k in (0..TREE_LOOKS).filter(|_| look.lights) {
            let mut fir = art.tree(Species::Pine, look, Stage::Full, k);
            year::hang(&mut fir.canopy);
            trees.push(fir);
        }
        Painter {
            look,
            season: look.season(),
            rules: GroundRules::embedded(),
            trees,
            town,
            fields: Vec::new(),
            clutter: clutter::KINDS
                .iter()
                .map(|&k| clutter::art(k, look))
                .collect(),
        }
    }

    /// The fields that look different this week, by tile.
    pub fn set_fields(&mut self, fields: &[Field]) {
        self.fields = fields.to_vec();
    }

    fn field(&self, tile: usize) -> Option<bool> {
        let i = self.fields.binary_search_by_key(&(tile as u32), |f| f.tile);
        i.ok().map(|i| self.fields[i].dry)
    }

    /// The soil of a dry week, and its uneven edge on the grass around it.
    fn till(&self, c: &mut Canvas, world: &World, paths: &[bool], x0: i32, y0: i32) {
        let t = TILE_PX as i32;
        let (ww, wh) = (world.width() as i32, world.height() as i32);
        for f in &self.fields {
            let (x, y) = (f.tile as i32 % ww, f.tile as i32 / ww);
            for (tx, ty) in (0..9).map(|i| (x + i % 3 - 1, y + i / 3 - 1)) {
                if tx < 0 || ty < 0 || tx >= ww || ty >= wh {
                    continue;
                }
                let (ox, oy) = (tx * t - x0, ty * t - y0);
                if ox <= -t || oy <= -t || ox >= c.w || oy >= c.h {
                    continue;
                }
                let i = world.idx(tx as u32, ty as u32);
                let edge = || {
                    // Of all the fields it borders, the first sees to it.
                    let around = (0..9).map(|k| (tx + k % 3 - 1, ty + k / 3 - 1));
                    let on = |&(x, y): &(i32, i32)| x >= 0 && y >= 0 && x < ww && y < wh;
                    let mut all = around.filter(on).map(|(x, y)| (y * ww + x) as usize);
                    let first = all.find(|&n| self.field(n).is_some());
                    let grass = world.terrain_at(i) == Terrain::Grass && !paths[i];
                    grass && first == Some(f.tile as usize)
                };
                if i == f.tile as usize || edge() {
                    trouble::shoots(c, (ox, oy), f.dry);
                }
            }
        }
    }

    /// The camp the painter grows fruit trees around.
    pub fn town(&self) -> Option<u32> {
        self.town
    }

    /// The `w` x `h` texels from (`x0`, `y0`) of the whole world's bake,
    /// with worn paths (`paths`, one flag per world tile). Every window of
    /// the same place is identical, so chunks join without a seam.
    pub fn paint_window(
        &self,
        world: &World,
        paths: &[bool],
        x0: i32,
        y0: i32,
        w: i32,
        h: i32,
    ) -> Canvas {
        let t = TILE_PX as i32;
        let (tx0, ty0) = (x0.div_euclid(t), y0.div_euclid(t));
        let (tx1, ty1) = ((x0 + w - 1).div_euclid(t), (y0 + h - 1).div_euclid(t));
        let m = MARGIN as i32;
        let ground = WorldGround::new(
            world,
            &self.rules,
            paths,
            tx0 - m,
            ty0 - m,
            tx1 - tx0 + 1 + 2 * m,
            ty1 - ty0 + 1 + 2 * m,
        );
        // The ground's noise runs from the home island's corner, so the
        // home island looks the same wherever it sits in the world.
        let (mx, my) = world.origin();
        let (px, py) = (mx as i32 * t, my as i32 * t);
        let ground = ground.shifted(-(mx as i32), -(my as i32));
        let mut c = kit::bake_window(&ground, self.look, self.rules.seed, x0 - px, y0 - py, w, h);
        let (ww, wh) = (world.width() as i32, world.height() as i32);
        let inside = |x: i32, y: i32| x >= 0 && y >= 0 && x < ww && y < wh;

        // Ramps and bridges sit on the tiles they join, plus a few texels
        // over the edge, so the window's tiles and one around.
        for ty in ty0 - 1..=ty1 + 1 {
            for tx in tx0 - 1..=tx1 + 1 {
                if !inside(tx, ty) {
                    continue;
                }
                let i = world.idx(tx as u32, ty as u32);
                let bits = world.crossing_at(i);
                let (ox, oy) = (tx * t - x0, ty * t - y0);
                if bits & passage::BRIDGE_EW != 0 {
                    bridge(&mut c, ox, oy, false);
                } else if bits & passage::BRIDGE_NS != 0 {
                    bridge(&mut c, ox, oy, true);
                }
                // Each ramp once, from its northern or western end. A ramp
                // up the back of higher ground (to its south) cuts through
                // no face that shows, so it is drawn as nothing.
                let south = i + world.width() as usize;
                let faces_south = south < world.len() && world.level_at(i) > world.level_at(south);
                if bits & passage::RAMP_S != 0 && faces_south {
                    stairs(&mut c, ox, oy, true);
                }
                if bits & passage::RAMP_E != 0 {
                    stairs(&mut c, ox, oy, false);
                }
            }
        }

        // Quarries stand on their own broken ground.
        self.gravel(&mut c, world, x0, y0);
        self.till(&mut c, world, paths, x0, y0);

        // Big boulders lean a few texels over their tile, so the window's
        // tiles and one around, back to front.
        for ty in ty0 - 1..=ty1 + 1 {
            for tx in tx0 - 1..=tx1 + 1 {
                if !inside(tx, ty) {
                    continue;
                }
                let i = world.idx(tx as u32, ty as u32);
                let (r, n) = (world.resource_at(i), world.amount_at(i));
                if rocky(r) {
                    if let Some(around) = boulder_at(world, i) {
                        let (mx, my) = world.map_xy(i);
                        let (at, h) = ((tx * t - x0, ty * t - y0), hash2(mx as u32, my as u32));
                        boulders(&mut c, self.season, r, around, at, my, h);
                    }
                    continue;
                }
                // What has come up in a dry field hangs its head.
                if r == Resource::Crop && n < RIPE && self.field(i) == Some(true) {
                    continue;
                }
                let (mx, my) = world.map_xy(i);
                resource(&mut c, self.season, r, n, tx * t - x0, ty * t - y0, mx, my);
            }
        }

        // Clutter that lies still (rocks, mushrooms, lilies) is part of the
        // ground; what sways is a sprite at full size (`stamp_swaying` adds
        // it, still, for the small sizes).
        self.stamp_clutter(&mut c, world, paths, x0, y0, false);

        // Trees are sprites at full size (`stamp_trees` adds their bodies
        // for the small sizes), but their shadows lie on the ground.
        let all = stands_for(world, self.town, x0, y0, w, h);
        for s in &all {
            let (rx, ry) = match s.stage {
                Stage::Full => (7, 3),
                Stage::Young => (5, 2),
                Stage::Sapling => (3, 1),
                Stage::Stump => (3, 1),
            };
            c.oval_a(s.foot.0 - x0 + 1, s.foot.1 - y0, rx, ry, O, 0.22);
        }
        let falling = Falling::on(self.look);
        for s in &all {
            year::litter(&mut c, s, &falling, x0, y0, |x, y| {
                let (tx, ty) = (x.div_euclid(t), y.div_euclid(t));
                inside(tx, ty) && {
                    let i = world.idx(tx as u32, ty as u32);
                    !world.terrain_at(i).is_water()
                        && world.level_at(i) == world.level_at(s.tile as usize)
                }
            });
        }
        c
    }

    /// Broken ground under the quarries: one ragged bed under neighboring
    /// boulders, so they read as one outcrop.
    fn gravel(&self, c: &mut Canvas, world: &World, x0: i32, y0: i32) {
        let t = TILE_PX as i32;
        let (ww, wh) = (world.width() as i32, world.height() as i32);
        let (mx, my) = world.origin();
        let (light, dark) = broken(self.look);
        for ty in y0.div_euclid(t)..=(y0 + c.h - 1).div_euclid(t) {
            for tx in x0.div_euclid(t)..=(x0 + c.w - 1).div_euclid(t) {
                // The middles of the quarry tiles about this one, in texels.
                let mut near = Vec::new();
                for ny in (ty - 1).max(0)..=(ty + 1).min(wh - 1) {
                    for nx in (tx - 1).max(0)..=(tx + 1).min(ww - 1) {
                        if rocky(world.resource_at(world.idx(nx as u32, ny as u32))) {
                            near.push((nx * t + 8, ny * t + 10));
                        }
                    }
                }
                if near.is_empty() {
                    continue;
                }
                for (wx, wy) in (0..t * t).map(|k| (tx * t + k % t, ty * t + k / t)) {
                    // Every boulder about adds its pull, so neighbors share
                    // one bed and none stands on a disc of its own.
                    let pull: i32 = near
                        .iter()
                        .map(|&(x, y)| {
                            let d = (wx - x).pow(2) + (wy - y).pow(2) * 3 / 2;
                            10_000 / (d + 20)
                        })
                        .sum();
                    // Worn grass about it, then the bed itself.
                    let worn = match pull {
                        ..88 => continue,
                        88..112 => 0.22,
                        _ => 0.45,
                    };
                    c.blend(wx - x0, wy - y0, light, worn);
                    let (px, py) = (wx - mx as i32 * t, wy - my as i32 * t);
                    if pull > 130 && (hash2(px as u32, py as u32) >> 7).is_multiple_of(90) {
                        c.blend(wx - x0, wy - y0, dark, 0.6);
                    }
                }
            }
        }
    }

    /// Paints chunk (`cx`, `cy`) as RGBA8, `CHUNK_PX` square: `ground` for
    /// full size (trees are sprites there) and `wooded` with the tree
    /// bodies stamped, for the half and quarter sizes.
    pub fn paint_chunk(
        &self,
        world: &World,
        paths: &[bool],
        cx: u32,
        cy: u32,
        ground: &mut [u8],
        wooded: &mut [u8],
    ) {
        assert_eq!(ground.len(), CHUNK_BYTES);
        assert_eq!(wooded.len(), CHUNK_BYTES);
        let side = CHUNK_PX as i32;
        let (x0, y0) = (cx as i32 * side, cy as i32 * side);
        let mut c = self.paint_window(world, paths, x0, y0, side, side);
        ground.copy_from_slice(&c.rgba());
        self.stamp_clutter(&mut c, world, paths, x0, y0, true);
        self.stamp_trees(&mut c, world, x0, y0);
        wooded.copy_from_slice(&c.rgba());
    }
}

/// Planks across a river tile at (`ox`, `oy`), with rails; `ns` runs the
/// deck north to south.
pub(crate) fn bridge(c: &mut Canvas, ox: i32, oy: i32, ns: bool) {
    let t = TILE_PX as i32;
    let gap = shade(PLANK, -34);
    for a in 0..t {
        for b in 3..13 {
            // Planks run across the deck, one gap every 4 texels.
            let col = if a % 4 == 3 { gap } else { PLANK };
            let col = if b == 3 || b == 12 {
                O
            } else if b == 4 {
                shade(PLANK, 18)
            } else {
                col
            };
            let (x, y) = if ns {
                (ox + b, oy + a)
            } else {
                (ox + a, oy + b)
            };
            c.put(x, y, col);
        }
    }
}

/// The tread of a stair, lit along its front, the riser under it, and the
/// stones at its sides.
const STAIR: [Rgb; 4] = [hex(0xd2c8ba), hex(0xeae3d6), hex(0x8a7d76), hex(0x5c4a4c)];

/// Broad stone stairs where a ramp joins tile (`ox`, `oy`) to its south
/// neighbor (`down`), over the ledge's face and a little past it, or to its
/// east neighbor, over the seam: nothing else says so plainly which side is
/// up.
fn stairs(c: &mut Canvas, ox: i32, oy: i32, down: bool) {
    let t = TILE_PX as i32;
    let long = kit::LEDGE_FACE + 4;
    let [tread, lit, riser, side] = STAIR;
    for b in 0..long {
        for a in 0..12 {
            let col = match b % 4 {
                _ if a == 0 || a == 11 => side,
                3 => riser,
                2 => lit,
                _ => tread,
            };
            let (x, y) = if down {
                (ox + 2 + a, oy + t - 2 + b)
            } else {
                (ox + t - long / 2 + b, oy + 2 + a)
            };
            c.put(x, y, col);
        }
    }
}

/// An outlined, filled ellipse with a lit top-left: a pebble, a rock, a
/// mound, or a bush.
fn blob(c: &mut Canvas, cx: i32, cy: i32, rx: i32, ry: i32, fill: Rgb, light: Rgb) {
    let inside = |dx: i32, dy: i32, rx: i32, ry: i32| {
        let (fx, fy) = (dx as f32 / rx as f32, dy as f32 / ry as f32);
        fx * fx + fy * fy <= 1.05
    };
    for dy in -ry - 1..=ry + 1 {
        for dx in -rx - 1..=rx + 1 {
            if inside(dx, dy, rx, ry) {
                let (hx, hy) = (-rx / 2, -ry / 2);
                let lit = dy == hy && (dx == hx || dx == hx + 1);
                c.put(cx + dx, cy + dy, if lit { light } else { fill });
            } else if inside(dx, dy, rx + 1, ry + 1) {
                c.put(cx + dx, cy + dy, O);
            }
        }
    }
}

/// Every other row of a quarry or a berry patch stands half a step over,
/// so neither shows the grid.
fn stagger(row: i32) -> i32 {
    if row.rem_euclid(2) == 0 { -3 } else { 4 }
}

/// Stone or ore: what quarries are made of.
pub fn rocky(r: Resource) -> bool {
    matches!(r, Resource::Stone | Resource::CopperOre | Resource::IronOre)
}

/// Whether a boulder stands on quarry tile `i`, and how many quarry tiles
/// lie beside it. One stands where its tile outranks the four beside it:
/// never two shoulder to shoulder, and every quarry has one.
fn boulder_at(world: &World, i: usize) -> Option<usize> {
    let rank = |j: usize| {
        let (mx, my) = world.map_xy(j);
        (hash2(mx as u32, my as u32), j)
    };
    if !rocky(world.resource_at(i)) {
        return None;
    }
    let mut around = 0;
    for j in world.neighbors4(i).filter(|&j| rocky(world.resource_at(j))) {
        if rank(j) > rank(i) {
            return None;
        }
        around += 1;
    }
    Some(around)
}

/// The boulder on a quarry tile whose top-left is at `at`: big in the
/// middle of an outcrop (`around` counts its neighbors), small at its edge.
#[allow(clippy::too_many_arguments)]
fn boulders(
    c: &mut Canvas,
    season: Season,
    r: Resource,
    around: usize,
    at: (i32, i32),
    row: i32,
    h: u32,
) {
    use scenery::{BIG, MIDDLING, SMALL};
    let (big, middling) = match around {
        3.. => (65, 100),
        2 => (30, 100),
        _ => (0, 70),
    };
    let roll = (h >> 6) as usize % 100;
    let pick = (h >> 13) as usize;
    let shape = if roll < big {
        pick % BIG
    } else if roll < middling {
        BIG + pick % MIDDLING
    } else {
        BIG + MIDDLING + pick % SMALL
    };
    let ore = match r {
        Resource::CopperOre => Some(hex(0xd6803e)),
        Resource::IronOre => Some(hex(0x7a4a40)),
        _ => None,
    };
    let moss = ore.is_none() && (h >> 20).is_multiple_of(4);
    let art = scenery::boulder(shape, h & 1 == 1, season, ore, moss);
    let foot = (
        at.0 + 8 + stagger(row) + ((h >> 2) % 5) as i32 - 2,
        at.1 + 13 + ((h >> 9) % 6) as i32 - 3,
    );
    c.oval_a(foot.0 + 1, foot.1, art.w / 2, 2, O, 0.16);
    c.draw(&art, foot.0 - art.w / 2, foot.1 - art.h + 1);
}

/// A resource drawn inside its tile, whose top-left is at (`ox`, `oy`).
#[allow(clippy::too_many_arguments)]
fn resource(
    c: &mut Canvas,
    season: Season,
    r: Resource,
    amount: u8,
    ox: i32,
    oy: i32,
    tx: i32,
    ty: i32,
) {
    // Nudged per tile so deposits do not look stamped.
    let h = hash2(tx as u32, ty as u32);
    let (jx, jy) = ((h % 3) as i32 - 1, ((h >> 3) % 3) as i32 - 1);
    let (x, y) = (ox + 8 + jx, oy + 9 + jy);
    match r {
        Resource::None => {}
        // `boulders` draws these: they lean over their tile.
        Resource::Stone | Resource::CopperOre | Resource::IronOre => {}
        Resource::Clay => blob(c, x, y + 1, 4, 2, hex(0xb06a50), hex(0xcc8a6c)),
        Resource::Berries => {
            let shape = (h >> 9) as usize % scenery::BUSH_SHAPES;
            let art = scenery::bush(shape, h & 32 != 0, season, amount > 0);
            let (x, foot) = (x + stagger(ty), oy + 13 + ((h >> 14) % 6) as i32 - 3);
            c.oval_a(x + 1, foot, art.w / 2, 2, O, 0.15);
            c.draw(&art, x - art.w / 2, foot + 1 - art.h);
        }
        // Rows of shoots on the ridges, golden once ripe.
        Resource::Crop if amount > 0 => {
            let (stem, head) = if amount >= RIPE {
                (hex(0x9a8a3a), hex(0xe0b85a))
            } else {
                (hex(0x5f9e4f), hex(0x84c266))
            };
            for row in 0..4 {
                let ry = oy + row * 4 + 1;
                for col in 0..4 {
                    let rx = ox + col * 4 + 1 + (row % 2);
                    c.put(rx, ry, head);
                    c.put(rx, ry + 1, stem);
                }
            }
        }
        Resource::Crop => {}
    }
}

/// How much a field tile holds once its rows are golden.
const RIPE: u8 = 4;

/// Map pixels per tile: the far view of the whole world (256 tiles make a
/// 1024 px map, 4 MiB).
pub const MAP_PX: u32 = 4;

/// Side of the map texture in pixels.
pub fn map_side(world: &World) -> u32 {
    world.width() * MAP_PX
}

/// Paints the whole map: flat, calm colors, forests merged into outlined
/// blobs, and one clean line along every shore. No dither, so nothing
/// speckles when it is drawn small.
pub fn paint_map(world: &World, look: impl Into<Look>, out: &mut [u8]) {
    let look = look.into();
    for cy in 0..world.chunks_y() {
        for cx in 0..world.chunks_x() {
            paint_map_chunk(world, look, cx, cy, out);
        }
    }
}

/// Repaints one chunk's part of the map (after the world changed there).
pub fn paint_map_chunk(world: &World, look: impl Into<Look>, cx: u32, cy: u32, out: &mut [u8]) {
    let look = look.into();
    let pal = palette(look);
    let side = map_side(world);
    assert_eq!(out.len(), (side * world.height() * MAP_PX * 4) as usize);
    let (ww, wh) = (world.width(), world.height());
    let at = |x: i64, y: i64| -> Option<Terrain> {
        (x >= 0 && y >= 0 && x < i64::from(ww) && y < i64::from(wh))
            .then(|| world.terrain(x as u32, y as u32))
    };
    let last = MAP_PX - 1;
    for ty in 0..CHUNK_SIZE {
        for tx in 0..CHUNK_SIZE {
            let (wx, wy) = (cx * CHUNK_SIZE + tx, cy * CHUNK_SIZE + ty);
            let idx = world.idx(wx, wy);
            let t = world.terrain_at(idx);
            let e = i32::from(world.elevation_at(idx));
            let (x, y) = (i64::from(wx), i64::from(wy));
            // North, east, south, west.
            let near = [at(x, y - 1), at(x + 1, y), at(x, y + 1), at(x - 1, y)];
            let water = t.is_water();

            // Calm, flat color per tile: shading in a few steps, no dither.
            let level = world.level_at(idx);
            let mut base = pal.base_color(t, level);
            if t == Terrain::Mountain && e == 255 {
                base = SNOW;
            }
            if matches!(t, Terrain::DeepWater | Terrain::ShallowWater) {
                // The open sea is exactly the background sea, so the map
                // has no visible edge; shallower water is a step lighter.
                base = shade(base, ((e - 100) / 4 + 20).clamp(0, 22) / 8 * 8);
            }
            if !water {
                let nw = i32::from(
                    world.elevation_at(world.idx(wx.saturating_sub(1), wy.saturating_sub(1))),
                );
                let step = match e - nw {
                    d if d >= 3 => 10,
                    d if d <= -3 => -10,
                    _ => 0,
                };
                base = shade(base, step);
            }
            if rocky(world.resource_at(idx)) && t != Terrain::Mountain {
                base = year::mix(base, pal.broken, 0.4);
            }
            // Woods: one canopy color per patch of a few tiles.
            let (mx, my) = world.map_xy(idx);
            let patch = hash2(mx.div_euclid(3) as u32, my.div_euclid(3) as u32);
            let canopy = pal.trees[(patch >> 5) as usize % 3];
            let wood = |n: Option<Terrain>| n.is_none_or(|n| n == Terrain::Forest);
            let open = near.map(|n| !wood(n));
            let shore = near.map(|n| water && n.is_some_and(|n| !n.is_water()));

            for py in 0..MAP_PX {
                for px in 0..MAP_PX {
                    let side_of = [py == 0, px == last, py == last, px == 0];
                    let on = |sides: [bool; 4]| (0..4).any(|k| sides[k] && side_of[k]);
                    let corner = (0..4).filter(|&k| side_of[k] && open[k]).count() == 2;
                    let mut c = base;
                    match t {
                        Terrain::Forest if corner => c = pal.open_ground(level),
                        Terrain::Forest if on(open) => c = shade(canopy, -40),
                        Terrain::Forest if px == 1 && py == 1 && open[0] && open[3] => {
                            c = pal.highlight
                        }
                        Terrain::Forest => c = canopy,
                        Terrain::Farmland if py % 2 == 1 => c = shade(base, -14),
                        _ => {}
                    }
                    if on(shore) {
                        c = FOAM;
                    }
                    let o = (((wy * MAP_PX + py) * side + wx * MAP_PX + px) * 4) as usize;
                    out[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
                }
            }
        }
    }
}

/// Procedural window icon: a small island in a calm sea.
pub fn icon_rgba<const N: usize>(size: u32) -> [u8; N] {
    assert_eq!(N, (size * size * 4) as usize);
    let mut out = [0u8; N];
    let s = size as f32;
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = ((x as f32 + 0.5) / s - 0.5, (y as f32 + 0.5) / s - 0.5);
            let r2 = fx * fx + fy * fy;
            let (tx, ty) = (fx + 0.04, fy + 0.06);
            let c: [u8; 4] = if r2 > 0.25 {
                [0, 0, 0, 0]
            } else if r2 > 0.09 {
                [84, 146, 176, 255]
            } else if r2 > 0.06 {
                [231, 214, 166, 255]
            } else if tx * tx + ty * ty < 0.012 {
                [64, 118, 72, 255]
            } else {
                [138, 186, 104, 255]
            };
            let o = ((y * size + x) * 4) as usize;
            out[o..o + 4].copy_from_slice(&c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use terrarium_core::time::Hemisphere;

    use super::*;
    use crate::art::kit::{self, FACE, O};
    use terrarium_core::worldgen::generate;
    use terrarium_core::{Resource, SimConfig};

    fn world() -> World {
        generate(3, &SimConfig::embedded().unwrap().worldgen).unwrap()
    }

    fn no_paths(w: &World) -> Vec<bool> {
        vec![false; w.len()]
    }

    /// A chunk as the small sizes see it, tree bodies included.
    fn paint_chunk(w: &World, season: impl Into<Look>, cx: u32, cy: u32, out: &mut [u8]) {
        let mut ground = vec![0u8; CHUNK_BYTES];
        Painter::new(season).paint_chunk(w, &no_paths(w), cx, cy, &mut ground, out);
    }

    /// A chunk painted with paths, as a canvas.
    fn chunk(w: &World, season: Season, paths: &[bool], cx: u32, cy: u32) -> Canvas {
        let side = CHUNK_PX as i32;
        Painter::new(season).paint_window(w, paths, cx as i32 * side, cy as i32 * side, side, side)
    }

    #[test]
    fn paints_every_texel_opaque() {
        let w = world();
        let mut buf = vec![0u8; CHUNK_BYTES];
        paint_chunk(&w, Season::Summer, 2, 3, &mut buf);
        assert!(buf.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    }

    #[test]
    fn a_dry_field_is_paler_and_only_the_field_changes() {
        let mut w = world();
        let side = CHUNK_PX as i32;
        let (cx, cy) = (4u32, 4u32);
        let mid = w.idx(cx * 32 + 16, cy * 32 + 16);
        let ww = w.width() as usize;
        let tiles: Vec<usize> = (0..9).map(|i| mid + i % 3 + i / 3 * ww).collect();
        let around = (0..81).map(|i| mid + i % 9 + i / 9 * ww - 3 - 3 * ww);
        for i in around {
            w.set_terrain(i, Terrain::Grass);
        }
        for &i in &tiles {
            w.set_terrain(i, Terrain::Farmland);
        }
        let paint = |fields: &[(usize, bool)]| {
            let mut p = Painter::new(Season::Summer);
            let of = |&(t, dry): &(usize, bool)| Field {
                tile: t as u32,
                dry,
            };
            p.set_fields(&fields.iter().map(of).collect::<Vec<_>>());
            let at = (cx as i32 * side, cy as i32 * side);
            p.paint_window(&w, &no_paths(&w), at.0, at.1, side, side)
        };
        let plain = paint(&[]);
        let all = |dry| tiles.iter().map(|&t| (t, dry)).collect::<Vec<_>>();
        let (dry, wet) = (paint(&all(true)), paint(&all(false)));
        let light = |c: &Canvas| -> u32 {
            let t = TILE_PX as i32;
            let at = |i: i32| (17 * t + i % t, 17 * t + i / t);
            let sum = |(x, y)| c.rgb(x, y).iter().map(|&v| u32::from(v)).sum::<u32>();
            (0..t * t).map(|i| sum(at(i))).sum()
        };
        assert!(light(&dry) > light(&plain));
        assert_ne!(wet.rgba(), plain.rgba());
        assert_ne!(wet.rgba(), dry.rgba());
        // Nothing two tiles or more away from the field changes.
        for y in 0..side {
            for x in 0..side {
                let far = |v: i32| !(14 * 16..21 * 16).contains(&v);
                if far(x) || far(y) {
                    assert_eq!(dry.rgb(x, y), plain.rgb(x, y), "{x} {y}");
                }
            }
        }
    }

    #[test]
    fn painting_is_deterministic() {
        let w = world();
        let (mut a, mut b) = (vec![0u8; CHUNK_BYTES], vec![0u8; CHUNK_BYTES]);
        paint_chunk(&w, Season::Autumn, 4, 4, &mut a);
        paint_chunk(&w, Season::Autumn, 4, 4, &mut b);
        assert_eq!(a, b);
    }

    #[test]
    fn a_chunk_is_its_window_of_the_world() {
        let w = world();
        let (cx, cy) = (w.chunks_x() / 2, w.chunks_y() / 2);
        let mut buf = vec![0u8; CHUNK_BYTES];
        paint_chunk(&w, Season::Spring, cx, cy, &mut buf);
        // The small sizes see the window with what stands on it stamped in.
        let paths = no_paths(&w);
        let mut c = chunk(&w, Season::Spring, &paths, cx, cy);
        let side = CHUNK_PX as i32;
        let (x0, y0) = (cx as i32 * side, cy as i32 * side);
        let p = Painter::new(Season::Spring);
        p.stamp_clutter(&mut c, &w, &paths, x0, y0, true);
        p.stamp_trees(&mut c, &w, x0, y0);
        assert_eq!(buf, c.rgba());
    }

    #[test]
    fn neighboring_chunks_join_without_a_seam() {
        // Two chunks side by side, and two stacked, match one wider window
        // texel for texel: no seam where they meet.
        let w = world();
        let p = Painter::new(Season::Summer);
        let paths = no_paths(&w);
        let side = CHUNK_PX as i32;
        let (cx, cy) = (w.chunks_x() / 2 - 1, w.chunks_y() / 2 - 1);
        let (x0, y0) = (cx as i32 * side, cy as i32 * side);
        let wide = p.paint_window(&w, &paths, x0, y0, 2 * side, 2 * side);
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let c = p.paint_window(&w, &paths, x0 + dx * side, y0 + dy * side, side, side);
            for y in 0..side {
                for x in 0..side {
                    let at = (x + dx * side, y + dy * side);
                    assert_eq!(
                        c.rgb(x, y),
                        wide.rgb(at.0, at.1),
                        "chunk +{dx}+{dy} at ({x}, {y})"
                    );
                }
            }
        }
    }

    /// Days when the land is between two looks: petals, leaves on the
    /// ground, a dusting, and thaw.
    fn between() -> [Look; 4] {
        [(4, 14), (11, 14), (12, 3), (2, 20)].map(|(m, d)| Look::on(m, d, Hemisphere::North))
    }

    #[test]
    fn chunks_join_without_a_seam_under_petals_leaves_and_half_melted_snow() {
        let w = world();
        let paths = no_paths(&w);
        let half = CHUNK_PX as i32 / 2;
        let (x0, y0) = (w.width() as i32 * 8 - half, w.height() as i32 * 8 - half);
        for look in between() {
            let p = Painter::new(look);
            let wide = p.paint_window(&w, &paths, x0, y0, 2 * half, 2 * half);
            for (dx, dy) in [(0, 0), (half, 0), (0, half), (half, half)] {
                let c = p.paint_window(&w, &paths, x0 + dx, y0 + dy, half, half);
                for (x, y) in (0..half * half).map(|i| (i % half, i / half)) {
                    let there = wide.rgb(x + dx, y + dy);
                    assert_eq!(c.rgb(x, y), there, "{look:?} +{dx}+{dy} at ({x}, {y})");
                }
            }
        }
    }

    #[test]
    fn the_land_changes_a_little_every_day_and_never_all_at_once() {
        let w = world();
        let paths = no_paths(&w);
        let (x0, y0) = (w.width() as i32 * 8, w.height() as i32 * 8);
        let n = 96;
        let at = |m, d| {
            let p = Painter::new(Look::on(m, d, Hemisphere::North));
            p.paint_window(&w, &paths, x0, y0, n, n)
        };
        // Through the thaw, the greening, the turning, and the first snow.
        let runs = [((2, 14), 14), ((3, 22), 8), ((9, 26), 8), ((11, 26), 5)];
        for ((m, from), days) in runs.into_iter().chain([((12, 1), 10)]) {
            let mut last = at(m, from);
            for d in from + 1..from + days {
                let now = at(m, d);
                let changed = (0..n * n)
                    .map(|i| (i % n, i / n))
                    .filter(|&(x, y)| {
                        let (a, b) = (last.rgb(x, y), now.rgb(x, y));
                        (0..3).any(|k| a[k].abs_diff(b[k]) > 14)
                    })
                    .count() as i32;
                assert!(changed * 4 < n * n, "{m}/{d}: {changed} of {}", n * n);
                last = now;
            }
        }
    }

    #[test]
    fn only_grown_firs_near_town_have_lights_and_only_around_the_new_year() {
        let w = world();
        // A town by the first grown fir there is.
        let fir = |s: &&Stand| s.look / TREE_LOOKS == 2 && s.stage == Stage::Full;
        let town = whole(&w, None).iter().find(fir).unwrap().tile;
        let all = whole(&w, Some(town));
        let on = |m, d| Look::on(m, d, Hemisphere::North);
        let lit = |look: Look| -> Vec<&Stand> {
            let is = |s: &&Stand| year::lit(&w, Some(town), look, s);
            all.iter().filter(is).collect()
        };
        assert!(lit(on(12, 9)).is_empty() && lit(on(1, 6)).is_empty());
        let firs = lit(on(12, 26));
        assert!(!firs.is_empty(), "no fir near town has lights");
        let p = Painter::with_town(on(12, 26), Some(town));
        for s in &firs {
            assert_eq!((s.look / TREE_LOOKS, s.stage), (2, Stage::Full));
            let (a, b) = (w.xy(s.tile as usize), w.xy(town as usize));
            let far = a.0.abs_diff(b.0).max(a.1.abs_diff(b.1));
            assert!(far <= year::LIT_RADIUS);
            // Its picture is the plain fir with bulbs on it, and a star.
            let (plain, dressed) = (
                p.tree_art(art_index(s.look, s.stage)),
                p.tree_art(Painter::index(&w, Some(town), on(12, 26), s)),
            );
            let clear = |c: &Canvas| c.rgba().as_chunks::<4>().0.iter().map(|p| p[3]).collect();
            let (a, b): (Vec<u8>, Vec<u8>) = (clear(&plain.canopy), clear(&dressed.canopy));
            assert!(a.iter().zip(&b).all(|(a, b)| a <= b), "a hole in the fir");
            let more = a.iter().zip(&b).filter(|(a, b)| a != b).count();
            assert!(more <= 5, "{more} texels stand out");
            assert_ne!(plain.canopy.rgba(), dressed.canopy.rgba());
        }
        // Every other tree keeps its own look.
        let same = all
            .iter()
            .filter(|s| Painter::index(&w, Some(town), on(12, 26), s) == art_index(s.look, s.stage))
            .count();
        assert_eq!(same + firs.len(), all.len());
    }

    /// Mean color change between side-by-side texels in a square.
    fn speckle_of(c: &Canvas, x0: i32, y0: i32, n: i32) -> f64 {
        let mut total = 0u64;
        for y in y0..y0 + n {
            for x in x0..x0 + n - 1 {
                let (a, b) = (c.rgb(x, y), c.rgb(x + 1, y));
                total += (0..3).map(|i| u64::from(a[i].abs_diff(b[i]))).sum::<u64>();
            }
        }
        total as f64 / (n * (n - 1)) as f64
    }

    #[test]
    fn open_grass_is_soft_not_dithered() {
        let w = world();
        let paths = no_paths(&w);
        let p = Painter::new(Season::Summer);
        // Grass tiles whose 5 x 5 block is grass on one level: open fields.
        let open: Vec<(u32, u32)> = inland(&w, Terrain::Grass)
            .into_iter()
            .filter(|&(x, y)| {
                x > 2
                    && y > 2
                    && (0..25).all(|k| {
                        let (a, b) = (x + k % 5 - 2, y + k / 5 - 2);
                        w.terrain(a, b) == Terrain::Grass
                            && w.level_at(w.idx(a, b)) == w.level_at(w.idx(x, y))
                    })
            })
            .take(30)
            .collect();
        assert!(open.len() >= 10, "too few open fields");
        let t = TILE_PX as i32;
        let mean = open
            .iter()
            .map(|&(x, y)| {
                let c = p.paint_window(&w, &paths, x as i32 * t, y as i32 * t, t, t);
                speckle_of(&c, 0, 0, t)
            })
            .sum::<f64>()
            / open.len() as f64;
        // The bar: a third of the old ground's speckle, which was the grass
        // color plus a per-texel dither of -6 to +8 (the formula before W1).
        let mut old = Canvas::new(t, t);
        for y in 0..t {
            for x in 0..t {
                let d = (hash2(x as u32, y as u32) & 7) as i32 * 2 - 6;
                old.put(x, y, shade([138, 186, 104], d));
            }
        }
        let bar = speckle_of(&old, 0, 0, t) / 3.0;
        assert!(mean < bar, "open grass speckles: {mean:.2} (bar {bar:.2})");
    }

    fn count(c: &Canvas, f: impl Fn([u8; 3]) -> bool) -> usize {
        (0..c.h)
            .flat_map(|y| (0..c.w).map(move |x| (x, y)))
            .filter(|&(x, y)| f(c.rgb(x, y)))
            .count()
    }

    /// The chunk with the most tiles matching `f`.
    fn chunk_with(w: &World, f: impl Fn(u32, u32) -> bool) -> (u32, u32) {
        let n = |cx: u32, cy: u32| {
            (0..CHUNK_SIZE * CHUNK_SIZE)
                .filter(|k| {
                    f(
                        cx * CHUNK_SIZE + k % CHUNK_SIZE,
                        cy * CHUNK_SIZE + k / CHUNK_SIZE,
                    )
                })
                .count()
        };
        (0..w.chunks_x() * w.chunks_y())
            .map(|i| (i % w.chunks_x(), i / w.chunks_x()))
            .max_by_key(|&(cx, cy)| n(cx, cy))
            .unwrap()
    }

    #[test]
    fn soft_ledges_show_where_the_land_steps() {
        let w = world();
        let steps = |x: u32, y: u32| {
            y + 1 < w.height()
                && !w.terrain(x, y + 1).is_water()
                && w.level_at(w.idx(x, y)) > w.level_at(w.idx(x, y + 1))
        };
        let (cx, cy) = chunk_with(&w, steps);
        let c = chunk(&w, Season::Summer, &no_paths(&w), cx, cy);
        let faces = count(&c, |p| FACE.contains(&p));
        assert!(faces > 400, "only {faces} ledge face texels");
    }

    /// A forest chunk as ground alone, and with the tree bodies stamped.
    fn woods(w: &World, season: Season) -> (Canvas, Canvas) {
        let (cx, cy) = chunk_with(w, |x, y| w.terrain(x, y) == Terrain::Forest);
        let side = CHUNK_PX as i32;
        let (x0, y0) = (cx as i32 * side, cy as i32 * side);
        let p = Painter::new(season);
        let ground = p.paint_window(w, &no_paths(w), x0, y0, side, side);
        let mut wooded = ground.clone();
        p.stamp_trees(&mut wooded, w, x0, y0);
        (ground, wooded)
    }

    #[test]
    fn woods_have_outlined_trees() {
        let w = world();
        let (_, c) = woods(&w, Season::Summer);
        let outline = count(&c, |p| p == O);
        assert!(outline > 1500, "only {outline} outline texels in the woods");
        // Winter woods still have trees (pines keep their needles).
        let (_, c) = woods(&w, Season::Winter);
        assert!(count(&c, |p| p == O) > 1000);
    }

    #[test]
    fn full_size_ground_leaves_tree_bodies_to_sprites_but_keeps_their_shadows() {
        let w = world();
        let (ground, wooded) = woods(&w, Season::Summer);
        let (bare, full) = (count(&ground, |p| p == O), count(&wooded, |p| p == O));
        assert!(
            bare * 5 < full,
            "tree bodies in the ground: {bare} of {full}"
        );
        // The shadows darken the ground under the woods.
        let dark = |p: [u8; 3]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) < 300;
        assert!(count(&ground, dark) > 2000, "no shadows under the trees");
    }

    #[test]
    fn every_tree_of_the_world_stands_once_in_its_tile() {
        let w = world();
        let all: Vec<Stand> = stands(&w, None, 0, 0, w.width() as i32 - 1, w.height() as i32 - 1)
            .into_iter()
            .filter(|s| s.stage != Stage::Sapling)
            .collect();
        let n = (0..w.len()).filter(|&i| w.tree_at(i)).count();
        assert_eq!(all.len(), n);
        let t = TILE_PX as i32;
        for s in &all {
            assert!(w.tree_at(s.tile as usize));
            let (x, y) = w.xy(s.tile as usize);
            let (x, y) = (x as i32 * t, y as i32 * t);
            assert!(
                (x..x + t).contains(&s.foot.0) && (y..y + t).contains(&s.foot.1),
                "{s:?}"
            );
            assert!(s.look < 3 * TREE_LOOKS, "no fruit trees without a town");
        }
        assert!(
            all.windows(2)
                .all(|p| (p[0].foot.1, p[0].foot.0) <= (p[1].foot.1, p[1].foot.0))
        );
    }

    fn whole(w: &World, town: Option<u32>) -> Vec<Stand> {
        stands(w, town, 0, 0, w.width() as i32 - 1, w.height() as i32 - 1)
    }

    #[test]
    fn a_tree_shows_its_stage_by_the_wood_left() {
        assert_eq!(tree_stage(4), Stage::Full);
        assert_eq!(tree_stage(3), Stage::Full);
        assert_eq!(tree_stage(2), Stage::Young);
        assert_eq!(tree_stage(1), Stage::Stump);
        let mut w = world();
        let i = (0..w.len())
            .find(|&i| w.tree_at(i) && w.wood_at(i) == 4)
            .expect("a full tree");
        let (x, y) = w.xy(i);
        let (x, y) = (x as i32, y as i32);
        let at = |w: &World| {
            stands(w, None, x, y, x, y)
                .into_iter()
                .find(|s| s.tile == i as u32)
                .map(|s| s.stage)
        };
        assert_eq!(at(&w), Some(Stage::Full));
        w.chop(i);
        assert_eq!(at(&w), Some(Stage::Full));
        w.chop(i);
        assert_eq!(at(&w), Some(Stage::Young));
        w.chop(i);
        assert_eq!(at(&w), Some(Stage::Stump));
        w.chop(i);
        assert_eq!(at(&w), None, "felled to grass");
    }

    #[test]
    fn open_ground_in_the_woods_grows_saplings_that_never_block() {
        let w = world();
        let all = whole(&w, None);
        let saplings: Vec<&Stand> = all.iter().filter(|s| s.stage == Stage::Sapling).collect();
        let open = (0..w.len())
            .filter(|&i| {
                w.terrain_at(i) == Terrain::Forest
                    && w.wood_at(i) > 0
                    && w.object_at(i).is_none()
                    && !w.cut_at(i)
            })
            .count();
        assert!(open > 100, "the woods have open ground: {open}");
        let n = saplings.len();
        assert!(
            n * 5 > open && n * 5 < open * 2,
            "about a third of the gaps grow one: {n} of {open}"
        );
        for s in &saplings {
            let i = s.tile as usize;
            assert!(w.object_at(i).is_none(), "a sapling never blocks");
            assert!(!w.cut_at(i), "no sapling on a cut through the woods");
        }
    }

    #[test]
    fn no_two_boulders_stand_side_by_side_and_every_quarry_has_one() {
        let w = world();
        let quarry: Vec<usize> = (0..w.len()).filter(|&i| rocky(w.resource_at(i))).collect();
        assert!(quarry.len() > 100);
        let mut stand = 0;
        for &i in &quarry {
            if boulder_at(&w, i).is_none() {
                continue;
            }
            stand += 1;
            let beside = w.neighbors4(i).find(|&j| boulder_at(&w, j).is_some());
            assert_eq!(beside, None, "boulders at {:?} touch", w.xy(i));
        }
        assert!(
            stand * 2 < quarry.len(),
            "{stand} on {} tiles",
            quarry.len()
        );
        // Every quarry, down to a single tile, shows at least one.
        let mut seen = vec![false; w.len()];
        for &i in &quarry {
            if seen[i] {
                continue;
            }
            let (mut todo, mut any) = (vec![i], false);
            seen[i] = true;
            while let Some(j) = todo.pop() {
                any |= boulder_at(&w, j).is_some();
                for k in w.neighbors4(j).filter(|&k| rocky(w.resource_at(k))) {
                    if !std::mem::replace(&mut seen[k], true) {
                        todo.push(k);
                    }
                }
            }
            assert!(any, "the quarry at {:?} shows no boulder", w.xy(i));
        }
        assert!(w.resource_at(quarry[0]) != Resource::None);
        let open = (0..w.len()).find(|&i| !rocky(w.resource_at(i))).unwrap();
        assert_eq!(boulder_at(&w, open), None);
    }

    #[test]
    fn fruit_trees_grow_near_town_and_only_there() {
        let w = world();
        let ww = w.width();
        let cheb = |a: u32, b: u32| {
            let ((ax, ay), (bx, by)) = (w.xy(a as usize), w.xy(b as usize));
            ax.abs_diff(bx).max(ay.abs_diff(by))
        };
        // Town in the lowland woods with the most trees around it.
        let low_trees = |c: u32| {
            (0..w.len() as u32)
                .filter(|&i| w.tree_at(i as usize) && w.level_at(i as usize) < 2)
                .filter(|&i| cheb(i, c) <= FRUIT_RADIUS)
                .count()
        };
        let town = (0..w.len() as u32)
            .step_by(37)
            .filter(|&i| w.level_at(i as usize) < 2)
            .max_by_key(|&i| low_trees(i))
            .unwrap();
        assert!(low_trees(town) > 10);
        let fruit = |s: &Stand| s.look / TREE_LOOKS == 3;
        let all = whole(&w, Some(town));
        let (mut near, mut bearing) = (0, 0);
        for s in &all {
            let i = s.tile as usize;
            let close = cheb(s.tile, town) <= FRUIT_RADIUS && w.level_at(i) < 2;
            assert!(close || !fruit(s), "{:?} at {:?}", s, w.xy(i));
            near += usize::from(close);
            bearing += usize::from(fruit(s));
        }
        // Small orchards among other trees, not a wood of nothing else.
        assert!(
            bearing > 10 && bearing * 2 < near,
            "{bearing} of {near} trees near town bear fruit"
        );
        let _ = ww;
    }

    #[test]
    fn the_tree_table_has_every_kind_at_every_stage() {
        assert_eq!(
            Painter::TREE_LOOKS_ALL,
            GROVE.len() * TREE_LOOKS * STAGES.len()
        );
        let p = Painter::new(Season::Summer);
        let solid = |c: &Canvas| {
            (0..c.h)
                .flat_map(|y| (0..c.w).map(move |x| (x, y)))
                .filter(|&(x, y)| c.get(x, y).is_some_and(|p| p[3] > 0))
                .count()
        };
        for look in 0..GROVE.len() * TREE_LOOKS {
            let full = p.tree_art(art_index(look, Stage::Full));
            let young = p.tree_art(art_index(look, Stage::Young));
            let sapling = p.tree_art(art_index(look, Stage::Sapling));
            let stump = p.tree_art(art_index(look, Stage::Stump));
            assert_eq!(solid(&stump.canopy), 0, "a stump has no crown");
            assert!(solid(&stump.trunk) > 0);
            assert!(solid(&sapling.canopy) < solid(&young.canopy), "look {look}");
            assert!(solid(&young.canopy) < solid(&full.canopy), "look {look}");
        }
        let mut seen = std::collections::HashSet::new();
        for look in 0..GROVE.len() * TREE_LOOKS {
            for st in STAGES {
                assert!(seen.insert(art_index(look, st)), "one slot each");
            }
        }
        assert!(seen.iter().all(|&k| k < Painter::TREE_LOOKS_ALL));
    }

    #[test]
    fn shadows_shrink_with_the_tree() {
        // One tree on open grass, felled step by step.
        let mut w = made(|_, _| (128, Terrain::Grass));
        let (x, y) = (20..44)
            .flat_map(|y| (20..44).map(move |x| (x, y)))
            .find(|&(x, y)| passage::tile_hash(x, y) % 100 < passage::TREE_PCT)
            .unwrap();
        let i = w.idx(x, y);
        w.plant_forest(i, 4);
        assert!(w.tree_at(i));
        let t = TILE_PX as i32;
        let paint = |w: &World| {
            Painter::new(Season::Summer).paint_window(
                w,
                &no_paths(w),
                (x as i32 - 1) * t,
                (y as i32 - 1) * t,
                3 * t,
                3 * t,
            )
        };
        let bare = paint(&made(|_, _| (128, Terrain::Grass)));
        let dark = |w: &World| {
            let c = paint(w);
            let lum = |p: [u8; 3]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
            (0..c.h)
                .flat_map(|yy| (0..c.w).map(move |xx| (xx, yy)))
                .filter(|&(xx, yy)| lum(c.rgb(xx, yy)) + 30 < lum(bare.rgb(xx, yy)))
                .count()
        };
        let full = dark(&w);
        w.chop(i);
        w.chop(i);
        let young = dark(&w);
        w.chop(i);
        let stump = dark(&w);
        assert!(full > young && young > stump, "{full} {young} {stump}");
        assert!(stump > 0, "a stump still casts a little shadow");
    }

    #[test]
    fn ground_bakes_still_clutter_and_leaves_swaying_clutter_to_sprites() {
        use crate::render::clutter::{self, Kind};
        let w = world();
        let paths = no_paths(&w);
        let side = CHUNK_PX as i32;
        let cs = CHUNK_SIZE as i32;
        // A chunk with the most swaying bits and no trees at all.
        let bits_of = |cx: i32, cy: i32| {
            clutter::scatter(
                &w,
                &paths,
                None,
                Season::Summer,
                cx * cs,
                cy * cs,
                cx * cs + cs - 1,
                cy * cs + cs - 1,
            )
        };
        let treeless = |cx: i32, cy: i32| {
            stands(
                &w,
                None,
                cx * cs - 1,
                cy * cs,
                cx * cs + cs,
                cy * cs + cs + 3,
            )
            .is_empty()
        };
        let (cx, cy) = (0..w.chunks_y() as i32)
            .flat_map(|cy| (0..w.chunks_x() as i32).map(move |cx| (cx, cy)))
            .filter(|&(cx, cy)| treeless(cx, cy))
            .max_by_key(|&(cx, cy)| bits_of(cx, cy).iter().filter(|b| b.kind.sways()).count())
            .expect("a treeless chunk");
        let mut ground = vec![0u8; CHUNK_BYTES];
        let mut wooded = vec![0u8; CHUNK_BYTES];
        Painter::new(Season::Summer).paint_chunk(
            &w,
            &paths,
            cx as u32,
            cy as u32,
            &mut ground,
            &mut wooded,
        );
        let differ = ground
            .chunks(4)
            .zip(wooded.chunks(4))
            .filter(|(a, b)| a != b)
            .count();
        assert!(
            differ > 20,
            "the small sizes bake swaying clutter: {differ} texels"
        );
        // Still bits are in the full-size ground: most of each one shows.
        let g = Canvas::from_rgba(side, side, &ground).unwrap();
        let (x0, y0) = (cx * side, cy * side);
        let still: Vec<_> = (0..w.chunks_y() as i32)
            .flat_map(|cy| (0..w.chunks_x() as i32).map(move |cx| (cx, cy)))
            .flat_map(|(cx, cy)| bits_of(cx, cy))
            .filter(|b| {
                matches!(
                    b.kind,
                    Kind::Rock(_) | Kind::Lily | Kind::Mushroom | Kind::Log(_)
                )
            })
            .take(40)
            .collect();
        assert!(!still.is_empty());
        let p = Painter::new(Season::Summer);
        for b in still {
            let (bx, by) = (b.foot.0.div_euclid(side), b.foot.1.div_euclid(side));
            let c = p.paint_window(&w, &paths, bx * side, by * side, side, side);
            let (fx, fy) = (b.foot.0 - bx * side, b.foot.1 - by * side);
            let (look, _, foot) = clutter::art(b.kind, Season::Summer);
            let (mut seen, mut all) = (0, 0);
            for (x, y) in (0..look.h).flat_map(|y| (0..look.w).map(move |x| (x, y))) {
                let Some(q) = c.get(fx - foot.0 + x, fy - foot.1 + y) else {
                    continue;
                };
                if let Some(p) = look.get(x, y).filter(|p| p[3] > 0) {
                    all += 1;
                    seen += usize::from(p[..3] == q[..3]);
                }
            }
            assert!(
                seen * 2 > all,
                "{b:?}: {seen} of {all} texels in the ground"
            );
        }
        let _ = (g, x0, y0);
    }

    /// A 64 x 64 world from `f(x, y) -> (elevation, terrain)`.
    fn made(f: impl Fn(u32, u32) -> (u8, Terrain)) -> World {
        let n = 64 * 64;
        let mut l = terrarium_core::world::Layers {
            elevation: vec![128; n],
            moisture: vec![128; n],
            terrain: vec![Terrain::Grass; n],
            resource: vec![Resource::None; n],
            amount: vec![0; n],
            wood: vec![0; n],
        };
        for i in 0..n {
            let (e, t) = f(i as u32 % 64, i as u32 / 64);
            l.elevation[i] = e;
            l.terrain[i] = t;
        }
        World::new(64, 64, l).unwrap()
    }

    fn tile_canvas(w: &World, x: u32, y: u32, tiles: i32) -> Canvas {
        let t = TILE_PX as i32;
        Painter::new(Season::Summer).paint_window(
            w,
            &no_paths(w),
            x as i32 * t,
            y as i32 * t,
            t,
            t * tiles,
        )
    }

    #[test]
    fn bridges_are_planked_across_the_river() {
        let w = made(|x, _| {
            (
                128,
                if x == 32 {
                    Terrain::River
                } else {
                    Terrain::Grass
                },
            )
        });
        let b = (0..w.len()).find(|&i| w.bridge_at(i)).expect("a bridge");
        let (bx, by) = w.xy(b);
        let planks = count(&tile_canvas(&w, bx, by, 1), |p| p == PLANK);
        assert!(planks >= 40, "only {planks} plank texels on the bridge");
        let far = (0..64)
            .map(|y| w.idx(32, y))
            .find(|&i| {
                (0..w.len())
                    .filter(|&j| w.bridge_at(j))
                    .all(|j| w.xy(j).1.abs_diff(w.xy(i).1) > 3)
            })
            .unwrap();
        let (fx, fy) = w.xy(far);
        assert_eq!(count(&tile_canvas(&w, fx, fy, 1), |p| p == PLANK), 0);
    }

    #[test]
    fn ramps_are_stairs_through_the_ledge() {
        // High land to the north: its face shows on the south side.
        let w = made(|_, y| (if y < 32 { 180 } else { 150 }, Terrain::Grass));
        let ramp = (0..w.len() - 64)
            .find(|&i| w.ramp_between(i, i + 64))
            .expect("a ramp down the ledge");
        let (rx, ry) = w.xy(ramp);
        let is = |p: Rgb| STAIR.contains(&p);
        let slope = tile_canvas(&w, rx, ry, 2);
        let stone = count(&slope, is);
        assert!(stone >= 120, "only {stone} texels of stairs");
        // They cover the ledge's face all the way across.
        let faces = |c: &Canvas, x0: i32, x1: i32| {
            (0..c.h)
                .flat_map(|y| (x0..x1).map(move |x| (x, y)))
                .filter(|&(x, y)| FACE.contains(&c.rgb(x, y)))
                .count()
        };
        let cut = faces(&slope, 5, 11);
        assert!(cut <= 4, "{cut} face texels down the middle of the ramp");
        let plain = (2..62)
            .find(|&x| {
                (0..w.len() - 64)
                    .filter(|&i| w.ramp_between(i, i + 64))
                    .all(|i| w.xy(i).0.abs_diff(x) > 2)
            })
            .unwrap();
        let wall = tile_canvas(&w, plain, ry, 2);
        assert!(faces(&wall, 5, 11) >= 30, "a plain ledge has no face");
        assert_eq!(count(&wall, is), 0, "stairs where no ramp is");
    }

    #[test]
    fn a_ramp_through_the_back_of_a_ledge_draws_no_stairs() {
        // High land to the south: seen from above its edge shows no face,
        // so a slope there cuts through nothing and reads as a puddle.
        let w = made(|_, y| (if y < 32 { 150 } else { 180 }, Terrain::Grass));
        let ramp = (0..w.len() - 64)
            .find(|&i| w.ramp_between(i, i + 64))
            .expect("a ramp up the ledge");
        let (rx, ry) = w.xy(ramp);
        let c = tile_canvas(&w, rx, ry, 2);
        let stone = count(&c, |p| STAIR.contains(&p));
        assert_eq!(stone, 0, "{stone} texels of stairs up a back edge");
    }

    #[test]
    fn ramps_up_a_side_ledge_are_stairs_too() {
        // High land to the west.
        let w = made(|x, _| (if x < 32 { 180 } else { 150 }, Terrain::Grass));
        let ramp = (0..w.len() - 1)
            .find(|&i| w.ramp_between(i, i + 1))
            .expect("a ramp down the side ledge");
        let (rx, ry) = w.xy(ramp);
        let t = TILE_PX as i32;
        let c = Painter::new(Season::Summer).paint_window(
            &w,
            &no_paths(&w),
            rx as i32 * t,
            ry as i32 * t,
            2 * t,
            t,
        );
        let stone = count(&c, |p| STAIR.contains(&p));
        assert!(stone >= 120, "only {stone} texels of stairs on the side");
    }

    #[test]
    fn worn_paths_are_drawn_in_the_path_color() {
        let w = world();
        let (x, y) = inland(&w, Terrain::Grass)[40];
        let mut paths = no_paths(&w);
        for dx in 0..5 {
            paths[w.idx(x + dx - 2, y)] = true;
        }
        let t = TILE_PX as i32;
        let p = Painter::new(Season::Summer);
        let c = p.paint_window(&w, &paths, x as i32 * t, y as i32 * t, t, t);
        let path = kit::palette(Season::Summer).path;
        let n = count(&c, |q| q == path);
        assert!(n > 100, "only {n} path texels on a worn path tile");
        let bare = p.paint_window(&w, &no_paths(&w), x as i32 * t, y as i32 * t, t, t);
        assert_eq!(count(&bare, |q| q == path), 0);
    }

    #[test]
    fn ripe_berries_are_red_and_picked_bushes_are_green() {
        let mut w = world();
        let open = |x: u32, y: u32| {
            (0..4).all(|dy| (0..3).all(|dx| w.terrain(x + dx - 1, y + dy) != Terrain::Forest))
        };
        let i = (0..w.len())
            .find(|&i| {
                let (x, y) = w.xy(i);
                w.resource_at(i) == Resource::Berries
                    && w.amount_at(i) > 0
                    && x > 1
                    && y + 4 < w.height()
                    && open(x, y)
            })
            .expect("a ripe bush in the open");
        let (x, y) = w.xy(i);
        let t = TILE_PX as i32;
        let red = |p: [u8; 3]| p[0] > 170 && p[1] < 110 && p[2] < 130;
        let tile = |w: &World| {
            Painter::new(Season::Summer).paint_window(
                w,
                &no_paths(w),
                x as i32 * t,
                y as i32 * t,
                t,
                t,
            )
        };
        assert!(count(&tile(&w), red) >= 3, "no berries on a ripe bush");
        while w.take_resource(i).is_some() {}
        let picked = tile(&w);
        assert_eq!(count(&picked, red), 0, "a picked bush still has berries");
        let leaf = |p: [u8; 3]| p == hex(0x4f9a52);
        assert!(count(&picked, leaf) >= 6, "the bush itself is gone");
    }

    #[test]
    fn the_open_sea_is_one_color_in_chunks_on_the_map_and_beyond() {
        let w = world();
        for season in kit::SEASONS {
            let c = chunk(&w, season, &no_paths(&w), 0, 0);
            // The world's corner is open sea, far from any shore.
            assert_eq!(c.rgb(4, 4), sea(season), "{season:?} chunk");
            let (m, side) = map_of(&w, season);
            assert_eq!(px(&m, side, 1, 1), sea(season), "{season:?} map");
        }
    }

    #[test]
    fn corner_chunk_is_mostly_water() {
        // Island falloff puts the map corners in the sea.
        let w = world();
        let mut buf = vec![0u8; CHUNK_BYTES];
        paint_chunk(&w, Season::Winter, 0, 0, &mut buf);
        let bluish = buf
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[2] > p[0])
            .count();
        assert!(bluish * 10 > (CHUNK_PX * CHUNK_PX) as usize * 8);
    }

    #[test]
    fn winter_land_is_paler_than_summer() {
        let w = world();
        let (mut s, mut wi) = (vec![0u8; CHUNK_BYTES], vec![0u8; CHUNK_BYTES]);
        // A central chunk: mostly land on an island map.
        let (cx, cy) = (w.chunks_x() / 2, w.chunks_y() / 2);
        paint_chunk(&w, Season::Summer, cx, cy, &mut s);
        paint_chunk(&w, Season::Winter, cx, cy, &mut wi);
        let lum = |b: &[u8]| {
            b.as_chunks::<4>()
                .0
                .iter()
                .map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2]))
                .sum::<u64>()
        };
        assert!(lum(&wi) > lum(&s));
    }

    fn map_of(w: &World, season: impl Into<Look>) -> (Vec<u8>, u32) {
        let side = map_side(w);
        let mut m = vec![0u8; (side * side * 4) as usize];
        paint_map(w, season, &mut m);
        (m, side)
    }

    fn px(m: &[u8], side: u32, x: u32, y: u32) -> [u8; 3] {
        let o = ((y * side + x) * 4) as usize;
        [m[o], m[o + 1], m[o + 2]]
    }

    fn lum(c: [u8; 3]) -> i32 {
        c.iter().map(|&v| i32::from(v)).sum()
    }

    /// Tiles of `t` whose eight neighbors are all `t` too.
    fn inland(w: &World, t: Terrain) -> Vec<(u32, u32)> {
        let mut out = Vec::new();
        for y in 1..w.height() - 1 {
            for x in 1..w.width() - 1 {
                let all = (0..9).all(|k| w.terrain(x + k % 3 - 1, y + k / 3 - 1) == t);
                if all {
                    out.push((x, y));
                }
            }
        }
        out
    }

    /// The mean color of each tile of `of`, close up and on the map.
    fn near_and_far(w: &World, season: Look, of: Terrain) -> ([f64; 3], [f64; 3]) {
        let (m, side) = map_of(w, season);
        let (mut near, mut far, mut n) = ([0.0; 3], [0.0; 3], 0.0);
        let mut chunk = vec![0u8; CHUNK_BYTES];
        let mut spots = inland(w, of);
        spots.sort_by_key(|&(x, y)| (y / CHUNK_SIZE, x / CHUNK_SIZE));
        for s in spots.chunk_by(|a, b| {
            (a.0 / CHUNK_SIZE, a.1 / CHUNK_SIZE) == (b.0 / CHUNK_SIZE, b.1 / CHUNK_SIZE)
        }) {
            let (cx, cy) = (s[0].0 / CHUNK_SIZE, s[0].1 / CHUNK_SIZE);
            paint_chunk(w, season, cx, cy, &mut chunk);
            for &(x, y) in s {
                let (tx, ty) = (x % CHUNK_SIZE * TILE_PX, y % CHUNK_SIZE * TILE_PX);
                for i in 0..TILE_PX * TILE_PX {
                    let c = px(&chunk, CHUNK_PX, tx + i % TILE_PX, ty + i / TILE_PX);
                    (0..3).for_each(|k| near[k] += f64::from(c[k]) / 256.0);
                }
                for i in 0..MAP_PX * MAP_PX {
                    let c = px(&m, side, x * MAP_PX + i % MAP_PX, y * MAP_PX + i / MAP_PX);
                    let all = (MAP_PX * MAP_PX) as f64;
                    (0..3).for_each(|k| far[k] += f64::from(c[k]) / all);
                }
                n += 1.0;
            }
        }
        (near.map(|v| v / n), far.map(|v| v / n))
    }

    #[test]
    fn the_map_has_the_colors_of_the_land_close_up() {
        let w = world();
        let seasons = [
            Season::Spring,
            Season::Summer,
            Season::Autumn,
            Season::Winter,
        ];
        let mut wrong = Vec::new();
        for season in seasons.map(Look::from).into_iter().chain(between()) {
            for t in [Terrain::Grass, Terrain::Hills] {
                let (near, far) = near_and_far(&w, season, t);
                let off = (0..3).map(|k| (near[k] - far[k]).abs()).fold(0.0, f64::max);
                if off > 8.0 {
                    wrong.push(format!("{season:?} {t:?}: {near:.0?} close, {far:.0?} far"));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("; "));
    }

    #[test]
    fn the_map_is_world_sized_and_opaque() {
        let w = world();
        let (m, side) = map_of(&w, Season::Summer);
        assert_eq!(side, w.width() * MAP_PX);
        assert!(m.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    }

    #[test]
    fn the_map_shows_the_terrain() {
        let w = world();
        let (m, side) = map_of(&w, Season::Summer);
        let center = |(x, y): (u32, u32)| px(&m, side, x * MAP_PX + 2, y * MAP_PX + 2);
        let sea = center(inland(&w, Terrain::DeepWater)[0]);
        assert!(sea[2] > sea[0], "deep water is blue: {sea:?}");
        let wood = center(inland(&w, Terrain::Forest)[0]);
        let field = center(inland(&w, Terrain::Grass)[0]);
        assert!(
            wood[1] > wood[0] && wood[1] > wood[2],
            "forest is green: {wood:?}"
        );
        assert!(lum(wood) < lum(field), "the canopy is darker than grass");
    }

    #[test]
    fn forests_merge_into_outlined_blobs() {
        let w = world();
        let (m, side) = map_of(&w, Season::Summer);
        // Deep in a wood the canopy is calm...
        for (x, y) in inland(&w, Terrain::Forest).into_iter().take(40) {
            let l: Vec<i32> = (0..16)
                .map(|k| lum(px(&m, side, x * MAP_PX + k % 4, y * MAP_PX + k / 4)))
                .collect();
            let spread = l.iter().max().unwrap() - l.iter().min().unwrap();
            assert!(spread < 40, "a busy canopy at ({x}, {y}): {spread}");
        }
        // ...and where it meets open ground it gets a dark edge.
        let mut edges = 0;
        for y in 1..w.height() - 1 {
            for x in 1..w.width() - 2 {
                if w.terrain(x, y) == Terrain::Forest && w.terrain(x + 1, y) == Terrain::Grass {
                    let (x0, y0) = (x * MAP_PX, y * MAP_PX);
                    let rim = px(&m, side, x0 + MAP_PX - 1, y0 + 1);
                    let mid = px(&m, side, x0 + 1, y0 + 1);
                    assert!(lum(rim) < lum(mid), "no edge at ({x}, {y})");
                    edges += 1;
                }
            }
        }
        assert!(edges > 10);
    }

    #[test]
    fn shorelines_are_one_clean_line() {
        let w = world();
        let (m, side) = map_of(&w, Season::Summer);
        let mut shores = 0;
        for y in 1..w.height() {
            for x in 0..w.width() {
                if !w.terrain(x, y).is_water() || w.terrain(x, y - 1).is_water() {
                    continue;
                }
                let (x0, y0) = (x * MAP_PX, y * MAP_PX);
                for i in 1..MAP_PX - 1 {
                    assert_eq!(px(&m, side, x0 + i, y0), FOAM, "no shore at ({x}, {y})");
                    assert_ne!(
                        px(&m, side, x0 + i, y0 + 1),
                        FOAM,
                        "a thick shore at ({x}, {y})"
                    );
                }
                shores += 1;
            }
        }
        assert!(shores > 50);
    }

    /// Mean color change between side-by-side pixels: how speckled it looks.
    fn speckle(img: &[u8], w: u32, h: u32, stride: u32, step: u32) -> f64 {
        let mut total = 0u64;
        let mut n = 0u64;
        for y in (0..h).step_by(step as usize) {
            for x in (0..w - step).step_by(step as usize) {
                let a = ((y * stride + x) * 4) as usize;
                let b = a + (step * 4) as usize;
                total += (0..3)
                    .map(|c| img[a + c].abs_diff(img[b + c]) as u64)
                    .sum::<u64>();
                n += 1;
            }
        }
        total as f64 / n as f64
    }

    #[test]
    fn the_map_has_less_speckle_than_shrunk_terrain() {
        let w = world();
        let (cx, cy) = (w.chunks_x() / 2, w.chunks_y() / 2);
        let mut chunk = vec![0u8; CHUNK_BYTES];
        paint_chunk(&w, Season::Summer, cx, cy, &mut chunk);
        // A far view without the map: the terrain sampled at the map's
        // resolution, i.e. what a shrunk texture without mipmaps shows.
        let step = TILE_PX / MAP_PX;
        let raw = speckle(&chunk, CHUNK_PX, CHUNK_PX, CHUNK_PX, step);
        let (m, side) = map_of(&w, Season::Summer);
        let region = CHUNK_SIZE * MAP_PX;
        let o = ((cy * region * side + cx * region) * 4) as usize;
        let map = speckle(&m[o..], region, region, side, 1);
        assert!(map * 2.0 < raw, "map {map:.1} vs shrunk terrain {raw:.1}");
    }

    #[test]
    fn a_refreshed_chunk_matches_the_whole_map() {
        let w = world();
        let (m, side) = map_of(&w, Season::Autumn);
        let mut part = vec![0u8; m.len()];
        let (cx, cy) = (3, 4);
        paint_map_chunk(&w, Season::Autumn, cx, cy, &mut part);
        let region = CHUNK_SIZE * MAP_PX;
        for y in cy * region..(cy + 1) * region {
            let a = ((y * side + cx * region) * 4) as usize;
            let b = a + (region * 4) as usize;
            assert_eq!(&part[a..b], &m[a..b], "row {y}");
        }
    }

    #[test]
    fn the_home_island_draws_the_same_inside_the_grid_of_islands() {
        let cfg = SimConfig::embedded().unwrap();
        let home = generate(42, &cfg.worldgen).unwrap();
        let grid = terrarium_core::SimState::new(42, &cfg).unwrap().world;
        assert!(grid.width() > home.width(), "a grid of islands");
        let (ox, oy) = grid.origin();
        let (dx, dy) = (ox / CHUNK_SIZE, oy / CHUNK_SIZE);
        let side = CHUNK_PX as i32;
        for (cx, cy) in [(3, 3), (4, 4), (3, 4), (4, 3)] {
            for season in [Season::Summer, Season::Winter] {
                let a = chunk(&home, season, &no_paths(&home), cx, cy);
                let b = chunk(&grid, season, &no_paths(&grid), cx + dx, cy + dy);
                for y in 0..side {
                    for x in 0..side {
                        assert_eq!(
                            a.get(x, y),
                            b.get(x, y),
                            "chunk ({cx}, {cy}) texel ({x}, {y})"
                        );
                    }
                }
                let (mut sa, mut sb) = (vec![0u8; CHUNK_BYTES], vec![0u8; CHUNK_BYTES]);
                paint_chunk(&home, season, cx, cy, &mut sa);
                paint_chunk(&grid, season, cx + dx, cy + dy, &mut sb);
                assert!(
                    sa == sb,
                    "chunk ({cx}, {cy}) at the small sizes, trees included"
                );
            }
        }
    }

    #[test]
    fn icon_has_transparent_corners_and_opaque_center() {
        let icon: [u8; 32 * 32 * 4] = icon_rgba(32);
        assert_eq!(icon[3], 0);
        let center = ((16 * 32 + 16) * 4) as usize;
        assert_eq!(icon[center + 3], 255);
    }
}
