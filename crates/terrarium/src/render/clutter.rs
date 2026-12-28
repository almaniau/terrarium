//! Ground clutter (W2b): flower clusters (densest near town), tall-grass
//! tufts and reeds that sway, rocks, mushrooms in the woods, and lily pads
//! on still water, plus leaves falling from broadleaf trees in autumn.
//!
//! Every bit is a pure function of the world, the worn paths, the camp,
//! and the season (a tile hash places it, jittered inside its tile, so the
//! scatter never shows a grid). Drawing only: nothing here feeds the sim.
//! Still bits (rocks, mushrooms, lilies) are baked into the ground; bits
//! that sway are sprites at full size and baked still when smaller.

use macroquad::prelude::*;
use terrarium_core::time::Season;
use terrarium_core::{Resource, Terrain, World};

use crate::art::canvas::{Canvas, hex};
use crate::art::kit::{self, Flower, O, Stage};
use crate::art::scenery;
use crate::art::year::{Falling, Look};
use crate::camera::Camera;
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
    /// Grass, in one of its shapes.
    Tuft(u8),
    Reed,
    /// Loose stones, in one of their shapes.
    Rock(u8),
    Mushroom,
    Lily,
    Fern(u8),
    /// A fallen log, a stump, or sticks.
    Log(u8),
}

/// Every kind, in atlas order (`Kind::index`).
pub const KINDS: [Kind; 22] = [
    Kind::Flower(Flower::Daisy),
    Kind::Flower(Flower::Buttercup),
    Kind::Flower(Flower::Bluebell),
    Kind::Flower(Flower::Rose),
    Kind::Tuft(0),
    Kind::Tuft(1),
    Kind::Tuft(2),
    Kind::Tuft(3),
    Kind::Tuft(4),
    Kind::Reed,
    Kind::Rock(0),
    Kind::Rock(1),
    Kind::Rock(2),
    Kind::Rock(3),
    Kind::Rock(4),
    Kind::Mushroom,
    Kind::Lily,
    Kind::Fern(0),
    Kind::Fern(1),
    Kind::Log(0),
    Kind::Log(1),
    Kind::Log(2),
];

const BLOOMS: [Flower; 4] = [
    Flower::Daisy,
    Flower::Buttercup,
    Flower::Bluebell,
    Flower::Rose,
];

impl Kind {
    /// Tufts, reeds, and flowers stir in the wind; the rest lie still.
    pub fn sways(self) -> bool {
        matches!(self, Kind::Flower(_) | Kind::Tuft(_) | Kind::Reed)
    }

    /// Where the kind sits in `KINDS`.
    pub fn index(self) -> usize {
        KINDS.iter().position(|&k| k == self).unwrap_or(0)
    }
}

/// One bit of clutter: its tile, kind, and foot in world texels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bit {
    pub tile: u32,
    pub kind: Kind,
    pub foot: (i32, i32),
}

#[inline]
pub(super) fn mix(mut h: u32) -> u32 {
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^ (h >> 16)
}

fn water(t: Terrain) -> bool {
    matches!(
        t,
        Terrain::ShallowWater | Terrain::DeepWater | Terrain::River
    )
}

/// How much of something grows about tile (`x`, `y`): 0 to 999, changing
/// softly over `cell` tiles, so it comes in patches with bare land between.
fn patch(x: i32, y: i32, cell: i32, salt: u32) -> u32 {
    let at = |cx: i32, cy: i32| {
        let h = mix((cx as u32).wrapping_mul(0x9e37_79b1) ^ (cy as u32).wrapping_mul(0x85eb_ca77));
        i64::from(mix(h ^ salt) % 1000)
    };
    let (cx, cy) = (x.div_euclid(cell), y.div_euclid(cell));
    let (fx, fy) = (i64::from(x.rem_euclid(cell)), i64::from(y.rem_euclid(cell)));
    let n = i64::from(cell);
    let row = |cy: i32| at(cx, cy) * (n - fx) + at(cx + 1, cy) * fx;
    ((row(cy) * (n - fy) + row(cy + 1) * fy) / (n * n)) as u32
}

/// Patches of one kind of growth (`patch` salts).
const MEADOW: u32 = 0x3ead_0001;
const TALL_GRASS: u32 = 0x3ead_0002;
const FERNY: u32 = 0x3ead_0003;
const SCREE: u32 = 0x3ead_0004;

/// Loose stones belong here: by a quarry, a cliff, or bare rock.
fn stony(world: &World, i: usize) -> bool {
    let level = world.level_at(i);
    let (x, y) = world.xy(i);
    let (w, h) = (world.width(), world.height());
    (y.saturating_sub(1)..=(y + 1).min(h - 1)).any(|yy| {
        (x.saturating_sub(1)..=(x + 1).min(w - 1)).any(|xx| {
            let n = world.idx(xx, yy);
            matches!(
                world.resource_at(n),
                Resource::Stone | Resource::CopperOre | Resource::IronOre
            ) || (world.terrain_at(n) == Terrain::Mountain && {
                let (mx, my) = world.map_xy(n);
                patch(mx, my, 6, SCREE) > 600
            }) || (yy <= y && !water(world.terrain_at(n)) && world.level_at(n) > level)
        })
    })
}

/// Chances per thousand tiles; `meadow` is where flowers gather.
fn flower_pm(look: Look, near_town: bool, meadow: bool) -> u32 {
    let base = match (near_town, meadow) {
        (true, true) => 210,
        (true, false) => 40,
        (false, true) => 30,
        (false, false) => 2,
    };
    base * look.flowers() / 100
}

/// Bloom offsets in a cluster, two texels apart at least.
const CLUSTER: [(i32, i32); 5] = [(0, 0), (3, 1), (-2, 2), (1, -2), (-3, -1)];

/// The clutter on tiles `tx0..=tx1` x `ty0..=ty1` (clipped to the world),
/// back to front. `paths` has one flag per tile (worn paths stay bare);
/// `town` is the camp.
#[allow(clippy::too_many_arguments)]
pub fn scatter(
    world: &World,
    paths: &[bool],
    town: Option<u32>,
    look: impl Into<Look>,
    tx0: i32,
    ty0: i32,
    tx1: i32,
    ty1: i32,
) -> Vec<Bit> {
    let look = look.into();
    let (ww, wh) = (world.width() as i32, world.height() as i32);
    let mut out = Vec::new();
    for ty in ty0.max(0)..=ty1.min(wh - 1) {
        for tx in tx0.max(0)..=tx1.min(ww - 1) {
            let i = world.idx(tx as u32, ty as u32);
            on_tile(world, paths, town, look, i, &mut |b| out.push(b));
        }
    }
    out.sort_by_key(|b| (b.foot.1, b.foot.0));
    out
}

/// Where a flower blooms on `tile`, if one does: its foot in world texels.
pub fn flower_at(
    world: &World,
    paths: &[bool],
    town: Option<u32>,
    look: impl Into<Look>,
    tile: u32,
) -> Option<(i32, i32)> {
    let mut at = None;
    on_tile(world, paths, town, look.into(), tile as usize, &mut |b| {
        if matches!(b.kind, Kind::Flower(_)) {
            at = at.or(Some(b.foot));
        }
    });
    at
}

/// Hand `put` the clutter on tile `i`.
fn on_tile(
    world: &World,
    paths: &[bool],
    town: Option<u32>,
    look: Look,
    i: usize,
    put: &mut impl FnMut(Bit),
) {
    let season = look.season();
    let (tx, ty) = world.xy(i);
    let (tx, ty) = (tx as i32, ty as i32);
    let ts = TILE_PX as i32;
    let camp = town.map(|c| world.xy(c as usize));
    let t = world.terrain_at(i);
    if paths.get(i).copied().unwrap_or(false)
        || world.object_at(i).is_some()
        || world.decor_at(i)
        || matches!(t, Terrain::Farmland | Terrain::DeepWater | Terrain::River)
    {
        return;
    }
    let r = mix(world.tile_hash_at(i) ^ 0xc107_7e55);
    let pm = |salt: u32| mix(r ^ salt) % 1000;
    // A ledge's face covers the top of the tile below it.
    let under = ty > 0 && {
        let north = world.idx(tx as u32, ty as u32 - 1);
        !water(world.terrain_at(north)) && world.level_at(north) > world.level_at(i)
    };
    let spot = |salt: u32| {
        let q = mix(r ^ salt);
        let y = 4 + ((q >> 8) % 10) as i32;
        (
            tx * ts + 3 + (q % 10) as i32,
            ty * ts + if under { y.max(12) } else { y },
        )
    };
    let bit = |kind, foot| Bit {
        tile: i as u32,
        kind,
        foot,
    };
    if t == Terrain::ShallowWater {
        let by_land = world.neighbors4(i).any(|n| !water(world.terrain_at(n)));
        if season != Season::Winter && by_land && pm(1) < 160 {
            put(bit(Kind::Lily, spot(11)));
        }
        return;
    }
    let by_water = world.neighbors4(i).any(|n| water(world.terrain_at(n)));
    let green = matches!(t, Terrain::Grass | Terrain::Hills | Terrain::Forest);
    // Patches keep to the map, so home looks the same inside the grid of
    // islands.
    let (mx, my) = world.map_xy(i);
    let middle = (tx * ts + 8, ty * ts + 12);
    let near_town = camp.is_some_and(|(cx, cy)| {
        (tx as u32).abs_diff(cx).max((ty as u32).abs_diff(cy)) <= TOWN_RADIUS
    });
    if by_water && (green || t == Terrain::Sand) && pm(2) < 400 {
        put(bit(Kind::Reed, spot(12)));
    } else if t == Terrain::Forest && pm(3) < look.mushrooms() {
        put(bit(Kind::Mushroom, spot(13)));
    } else if t == Terrain::Forest && pm(7) < 20 {
        let k = [0, 1, 2, 2][(mix(r ^ 27) % 4) as usize];
        put(bit(Kind::Log(k), middle));
    // From here on the cheap roll comes first: few tiles pass it, and what
    // lies about them is only looked up for those.
    } else if t == Terrain::Forest && (pm(8) < 15 || pm(8) < 200 && patch(mx, my, 7, FERNY) > 480) {
        put(bit(Kind::Fern((mix(r ^ 28) % 2) as u8), spot(18)));
    } else if !water(t) && t != Terrain::Forest && (pm(6) < 1 || pm(6) < 70 && stony(world, i)) {
        put(bit(Kind::Rock((mix(r ^ 26) % 5) as u8), spot(16)));
    } else if matches!(t, Terrain::Grass | Terrain::Hills)
        && pm(4) < flower_pm(look, near_town, true)
        && pm(4) < flower_pm(look, near_town, patch(mx, my, 8, MEADOW) > 560)
    {
        let q = mix(r ^ 14);
        // Each drift has its own flower, with a stranger here and there.
        let drift = (mx.div_euclid(7) as u32).wrapping_mul(0x9e37_79b1)
            ^ (my.div_euclid(5) as u32).wrapping_mul(0x85eb_ca77);
        let own = if (q >> 12).is_multiple_of(5) {
            q >> 16
        } else {
            mix(drift ^ MEADOW)
        };
        let kind = BLOOMS[(own % 4) as usize];
        let n = 2 + ((q >> 4) % 4) as usize;
        let (cx, cy) = (
            tx * ts + 4 + ((q >> 8) % 8) as i32,
            ty * ts + 4 + ((q >> 12) % 9) as i32,
        );
        for (k, &(dx, dy)) in CLUSTER.iter().take(n).enumerate() {
            // A fifth of the blooms are another kind.
            let other = mix(q ^ k as u32).is_multiple_of(5);
            let f = if other {
                BLOOMS[(mix(q ^ 0x99 ^ k as u32) % 4) as usize]
            } else {
                kind
            };
            put(bit(Kind::Flower(f), (cx + dx, cy + dy)));
        }
    } else if (green || t == Terrain::Sand) && pm(5) < tuft_pm(season, 999) {
        let tall = patch(mx, my, 7, TALL_GRASS);
        if pm(5) >= tuft_pm(season, tall) {
            return;
        }
        // Tall shapes in the thick of a patch, short ones about its edge.
        let shapes: &[u8] = if tall > 680 {
            &[1, 2, 4, 1]
        } else {
            &[0, 3, 0, 2]
        };
        put(bit(
            Kind::Tuft(shapes[(mix(r ^ 25) % 4) as usize]),
            spot(15),
        ));
    }
}

/// Grass by how thick its patch is (`patch`).
fn tuft_pm(season: Season, tall: u32) -> u32 {
    let base = match tall {
        0..=480 => 4,
        481..=600 => 45,
        _ => 170,
    };
    if season == Season::Winter {
        base * 6 / 10
    } else {
        base
    }
}

/// How far a bit's top leans at `t`, in texels (still bits never lean).
pub fn lean(bit: &Bit, t: f32) -> i32 {
    if !bit.kind.sways() {
        return 0;
    }
    kit::canopy_sway(bit.foot.0.div_euclid(8), bit.foot.1.div_euclid(8), t + 0.6)
}

/// A canvas from rows of characters, '.' clear, colors by `pal`.
fn grid(rows: &[&str], pal: &[(char, Rgb)]) -> Canvas {
    let w = rows.iter().map(|r| r.len()).max().unwrap_or(1) as i32;
    let mut c = Canvas::new(w, rows.len() as i32);
    for (y, row) in rows.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if let Some(&(_, col)) = pal.iter().find(|(k, _)| *k == ch) {
                c.put(x as i32, y as i32, col);
            }
        }
    }
    c
}

/// Rows `0..split` of `c` (the part that sways), and the rest.
fn split(c: &Canvas, at: i32) -> (Canvas, Canvas) {
    let (mut base, mut top) = (Canvas::new(c.w, c.h), Canvas::new(c.w, c.h));
    for y in 0..c.h {
        for x in 0..c.w {
            if let Some(p) = c.get(x, y)
                && p[3] > 0
            {
                let into = if y < at { &mut top } else { &mut base };
                into.put(x, y, [p[0], p[1], p[2]]);
            }
        }
    }
    (base, top)
}

fn shade(c: Rgb, d: i32) -> Rgb {
    c.map(|v| (i32::from(v) + d).clamp(0, 255) as u8)
}

/// A look that lies still, on its foot.
fn still(c: Canvas) -> (Canvas, Canvas, (i32, i32)) {
    let foot = (c.w / 2, c.h - 1);
    (c.clone(), Canvas::new(c.w, c.h), foot)
}

/// A bit's look on a day: its base, the part above that sways (empty
/// for still bits), and its foot inside them. Both canvases share a size.
pub fn art(kind: Kind, look: impl Into<Look>) -> (Canvas, Canvas, (i32, i32)) {
    let look = look.into();
    let season = look.season();
    let grass = kit::palette(look).bare_tuft;
    match kind {
        Kind::Flower(f) => {
            let (petal, middle) = kit::flower_colors(f);
            let c = grid(
                &[".p.", "pcp", ".p.", ".g.", ".g."],
                &[('p', petal), ('c', middle), ('g', hex(0x4f8a3c))],
            );
            let (base, top) = split(&c, 3);
            (base, top, (1, 4))
        }
        Kind::Tuft(k) => {
            let c = scenery::tuft(k as usize, grass);
            let (base, top) = split(&c, c.h - 2);
            (base, top, (c.w / 2, c.h - 1))
        }
        Kind::Rock(k) => still(scenery::stones(k as usize, season)),
        Kind::Fern(k) => still(scenery::fern(k as usize, season)),
        Kind::Log(k) => still(scenery::log(k as usize, season)),
        Kind::Reed => {
            let stem = match season {
                Season::Winter => hex(0xb8a47a),
                Season::Autumn => hex(0xa08a4a),
                _ => hex(0x5a8a3c),
            };
            let c = grid(
                &[
                    ".b...", ".b.b.", ".s.b.", ".s.s.", "s.ss.", "s.s.s", "s.s.s", ".sss.", "..d..",
                ],
                &[('b', hex(0x7a4a2a)), ('s', stem), ('d', shade(stem, -40))],
            );
            let (base, top) = split(&c, 6);
            (base, top, (2, 8))
        }
        Kind::Mushroom => {
            let c = grid(
                &[".ooo.", "oRwRo", "ooooo", ".oso.", ".ooo."],
                &[
                    ('o', O),
                    ('R', hex(0xd04848)),
                    ('w', hex(0xfff6e8)),
                    ('s', hex(0xf0e0c8)),
                ],
            );
            (c.clone(), Canvas::new(c.w, c.h), (2, 4))
        }
        Kind::Lily => {
            let bloom = matches!(season, Season::Spring | Season::Summer);
            let rows: &[&str] = if bloom {
                &["..ooo..", ".oGfGo.", "oGGgGGo", ".ooooo."]
            } else {
                &["..ooo..", ".oGGGo.", "oGGgGGo", ".ooooo."]
            };
            let c = grid(
                rows,
                &[
                    ('o', O),
                    ('G', hex(0x6aa84f)),
                    ('g', hex(0x4f8a3c)),
                    ('f', hex(0xf4a6c8)),
                ],
            );
            (c.clone(), Canvas::new(c.w, c.h), (3, 3))
        }
    }
}

/// Petal or leaf `k` falling from a tree at `t`, if it is in the air: where
/// it is in world texels, and its color. Only broadleaf trees (not pines),
/// only full or young ones, only while the year has any (`Falling`),
/// and of leaves only on some trees at a time.
pub fn leaf(stand: &Stand, falling: &Falling, t: f32, k: u32) -> Option<((f32, f32), Rgb)> {
    if !matches!(stand.stage, Stage::Full | Stage::Young) {
        return None;
    }
    let f = falling.from(stand.look).filter(|f| k < f.air)?;
    let own = mix(stand.tile ^ 0x1eaf);
    if !own.is_multiple_of(f.of) {
        return None;
    }
    let r = if k == 0 { own } else { mix(own ^ k) };
    let period = 4.0 + ((r >> 4) % 3) as f32;
    let life = 2.6;
    let phase = ((r >> 8) % 1000) as f32 / 1000.0 * period;
    let u = (t + phase).rem_euclid(period);
    if u > life {
        return None;
    }
    let p = u / life;
    let (fx, fy) = (stand.foot.0 as f32, stand.foot.1 as f32);
    let top = fy
        - if stand.stage == Stage::Full {
            26.0
        } else {
            18.0
        };
    let x = fx + ((r >> 12) % 9) as f32 - 4.0 + 3.0 * (u * 3.0).sin();
    let y = top + p * (fy - top);
    let color = f.colors[((r >> 16) % 3) as usize];
    Some(((x, y), color))
}

/// Swaying clutter as sprites at full size: bases on one atlas row, tops
/// on the next, so a top can lean over a still base.
#[derive(Default)]
pub struct ClutterSprites {
    look: Option<Look>,
    atlas: Option<Texture2D>,
    /// Per kind (`Kind::index`): left edge, size, and foot.
    looks: Vec<(f32, Vec2, (i32, i32))>,
    row: f32,
}

impl ClutterSprites {
    /// Bake the day's looks into one texture, once a day.
    pub fn prepare(&mut self, look: Look) {
        if self.look == Some(look) {
            return;
        }
        let arts: Vec<_> = KINDS.iter().map(|&k| art(k, look)).collect();
        let w: i32 = arts.iter().map(|a| a.0.w + 1).sum();
        let h = arts.iter().map(|a| a.0.h).max().unwrap_or(1);
        let mut sheet = Canvas::new(w, 2 * h);
        let mut x = 0;
        self.looks.clear();
        for (base, top, foot) in arts {
            sheet.draw(&base, x, 0);
            sheet.draw(&top, x, h);
            self.looks
                .push((x as f32, vec2(base.w as f32, base.h as f32), foot));
            x += base.w + 1;
        }
        let tex = Texture2D::from_rgba8(w as u16, (2 * h) as u16, &sheet.rgba());
        tex.set_filter(FilterMode::Nearest);
        self.atlas = Some(tex);
        self.row = h as f32;
        self.look = Some(look);
    }

    /// Draw the swaying bits among `bits` at `t` seconds, at most
    /// `SWAY_BUDGET` of them.
    pub fn draw(&self, bits: &[Bit], t: f32, cam: &Camera, screen: Vec2) {
        let Some(atlas) = &self.atlas else {
            return;
        };
        let tile = TILE_PX as f32;
        let texel = cam.scale / tile;
        for b in bits.iter().filter(|b| b.kind.sways()).take(SWAY_BUDGET) {
            let Some(&(left, size, foot)) = self.looks.get(b.kind.index()) else {
                continue;
            };
            let top_left = vec2(
                (b.foot.0 - foot.0) as f32 / tile,
                (b.foot.1 - foot.1) as f32 / tile,
            );
            let a = cam.on_pixel(top_left, screen);
            for (row, dx) in [(0.0, 0.0), (self.row, lean(b, t) as f32 * texel)] {
                draw_texture_ex(
                    atlas,
                    a.x + cam.pixel(vec2(dx, 0.0)).x,
                    a.y,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(size * texel),
                        source: Some(Rect::new(left, row, size.x, size.y)),
                        ..Default::default()
                    },
                );
            }
        }
    }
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
    use terrarium_core::worldgen::generate;
    use terrarium_core::{SimConfig, SimState};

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

    /// Neither flowers nor saplings push through a path.
    #[test]
    fn nothing_grows_through_what_is_placed() {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        sim.overseer.grant(50_000, &cfg.economy);
        let camp = sim.camp.tile;
        let (cx, cy) = sim.world.xy(camp as usize);
        let (cx, cy) = (cx as i32, cy as i32);
        let (a, b, c, d) = (cx - 24, cy - 24, cx + 24, cy + 24);
        let grown = |w: &World| -> std::collections::BTreeSet<u32> {
            let bits = scatter(w, &[], Some(camp), Season::Summer, a, b, c, d);
            let young = stands(w, Some(camp), a, b, c, d);
            let young = young.iter().filter(|s| s.stage == Stage::Sapling);
            let bits = bits.iter().map(|b| b.tile);
            bits.chain(young.map(|s| s.tile)).collect()
        };
        let before = grown(&sim.world);
        let mut on = Vec::new();
        for &t in &before {
            if on.len() < 60 && sim.place(1, t, 0, &cfg).is_ok() {
                on.push(t);
            }
        }
        assert!(on.len() > 20, "{}", on.len());
        let after = grown(&sim.world);
        assert!(on.iter().all(|t| !after.contains(t)));
        assert_eq!(after.len(), before.len() - on.len(), "the rest still grows");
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
        let stones = |season| (0..5).map(|k| n(season, Kind::Rock(k))).sum::<usize>();
        let tufts = |season| (0..5).map(|k| n(season, Kind::Tuft(k))).sum::<usize>();
        assert!(stones(Season::Winter) > 20);
        assert!(tufts(Season::Summer) > tufts(Season::Winter));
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
    fn loose_stones_gather_by_quarries_and_cliffs() {
        let w = world();
        let bits = everywhere(&w, &vec![false; w.len()], None, Season::Summer);
        // Tiles by whether stone or higher ground lies beside them.
        let near = |i: usize| {
            let (x, y) = w.xy(i);
            (y.saturating_sub(1)..=(y + 1).min(w.height() - 1)).any(|b| {
                (x.saturating_sub(1)..=(x + 1).min(w.width() - 1)).any(|a| {
                    let n = w.idx(a, b);
                    super::super::paint::rocky(w.resource_at(n))
                        || w.terrain_at(n) == Terrain::Mountain
                        || w.level_at(n) != w.level_at(i)
                })
            })
        };
        let open = |i: usize| {
            w.object_at(i).is_none() && matches!(w.terrain_at(i), Terrain::Grass | Terrain::Hills)
        };
        let rate = |by: bool| {
            let of = |i: usize| open(i) && near(i) == by;
            let tiles = (0..w.len()).filter(|&i| of(i)).count();
            let stones = bits
                .iter()
                .filter(|b| matches!(b.kind, Kind::Rock(_)) && of(b.tile as usize))
                .count();
            stones as f64 / tiles as f64
        };
        let (by, away) = (rate(true), rate(false));
        assert!(by > 0.02 && by > 8.0 * away, "by {by:.4}, away {away:.4}");
    }

    #[test]
    fn grass_and_ferns_grow_in_patches_with_bare_land_between() {
        let w = world();
        let bits = everywhere(&w, &vec![false; w.len()], None, Season::Summer);
        // Counts over open 8 x 8 blocks: scattered evenly their variance
        // would be about their mean; patches spread them much wider.
        let spread = |of: &dyn Fn(usize) -> bool, kind: &dyn Fn(Kind) -> bool| {
            let mut n: std::collections::BTreeMap<(u32, u32), (u32, u32)> = Default::default();
            for i in (0..w.len()).filter(|&i| of(i)) {
                let (x, y) = w.xy(i);
                n.entry((x / 8, y / 8)).or_default().0 += 1;
            }
            for b in bits.iter().filter(|b| kind(b.kind)) {
                let (x, y) = w.xy(b.tile as usize);
                if let Some(e) = n.get_mut(&(x / 8, y / 8)) {
                    e.1 += 1;
                }
            }
            let full: Vec<f64> = n
                .values()
                .filter(|e| e.0 >= 48)
                .map(|e| f64::from(e.1))
                .collect();
            assert!(full.len() > 20, "{} open blocks", full.len());
            let mean = full.iter().sum::<f64>() / full.len() as f64;
            assert!(mean > 0.3, "hardly any: {mean:.2} a block");
            full.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / full.len() as f64 / mean
        };
        let grass = spread(&|i| w.terrain_at(i) == Terrain::Grass, &|k| {
            matches!(k, Kind::Tuft(_))
        });
        assert!(grass > 2.0, "grass is spread evenly: {grass:.2}");
        let ferns = spread(&|i| w.terrain_at(i) == Terrain::Forest, &|k| {
            matches!(k, Kind::Fern(_))
        });
        assert!(ferns > 1.5, "ferns are spread evenly: {ferns:.2}");
    }

    #[test]
    fn every_shape_of_every_kind_lies_somewhere() {
        let w = world();
        let bits = everywhere(&w, &vec![false; w.len()], None, Season::Summer);
        for kind in KINDS {
            assert!(bits.iter().any(|b| b.kind == kind), "no {kind:?} anywhere");
        }
        let woods = |k: Kind| matches!(k, Kind::Fern(_) | Kind::Log(_));
        for b in bits.iter().filter(|b| woods(b.kind)) {
            assert_eq!(w.terrain_at(b.tile as usize), Terrain::Forest, "{b:?}");
        }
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
    fn every_kind_has_a_look_in_every_season() {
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
            for kind in KINDS {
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
                let most = if matches!(kind, Kind::Log(_)) { 15 } else { 9 };
                assert!(
                    base.w <= most && base.h <= 10,
                    "{kind:?} too big for clutter"
                );
            }
        }
    }

    #[test]
    fn petals_drift_from_trees_in_blossom_and_only_while_they_blossom() {
        let w = world();
        let town = (w.height() / 2) * w.width() + w.width() / 2;
        let (x1, y1) = (w.width() as i32 - 1, w.height() as i32 - 1);
        let all = stands(&w, Some(town), 0, 0, x1, y1);
        let on = |m, d| Look::on(m, d, terrarium_core::time::Hemisphere::North);
        let aloft = |look: Look| {
            let falling = &Falling::on(look);
            let at = |t: u32| {
                let each = all.iter().flat_map(|s| (0..3).map(move |k| (s, k)));
                let up = each.filter_map(move |(s, k)| {
                    leaf(s, falling, t as f32 * 0.5, k).map(|(_, c)| (s, c))
                });
                up.collect::<Vec<_>>()
            };
            (0..30).flat_map(at).collect::<Vec<_>>()
        };
        let petals = aloft(on(4, 14));
        assert!(!petals.is_empty(), "no petal ever falls");
        for (s, c) in petals {
            assert_ne!(s.look / TREE_LOOKS, 2, "a pine in blossom");
            assert!(c[0] > c[1] && c[2] > c[1], "{c:02x?} is no petal");
        }
        assert!(aloft(on(5, 14)).is_empty() && aloft(on(1, 14)).is_empty());
        assert!(!aloft(on(11, 14)).is_empty(), "no leaf falls in November");
    }

    #[test]
    fn leaves_fall_from_broadleaf_trees_in_autumn_only() {
        let w = world();
        let [summer, autumn] = [Season::Summer, Season::Autumn].map(|s| Falling::on(s.into()));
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
                assert!(leaf(s, &summer, t, 0).is_none(), "a summer leaf");
                if let Some(((x, y), _)) = leaf(s, &autumn, t, 0) {
                    airborne += 1;
                    assert!(
                        (x - s.foot.0 as f32).abs() <= 10.0,
                        "drifted off: {x} vs {:?}",
                        s.foot
                    );
                    let fy = s.foot.1 as f32;
                    assert!(y >= fy - 34.0 && y <= fy + 1.0, "{y} vs foot {fy}");
                    assert_eq!(leaf(s, &autumn, t, 0), leaf(s, &autumn, t, 0));
                }
            }
            airborne_most = airborne_most.max(airborne);
            for s in &pines {
                assert!(leaf(s, &autumn, t, 0).is_none(), "pines keep their needles");
            }
        }
        assert!(airborne_most > 0, "no leaf ever falls");
        assert!(
            airborne_most * 3 <= broad.len(),
            "{airborne_most} leaves at once"
        );
    }
}
