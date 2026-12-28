//! The world kit: the pieces the cozy world is built from, at 16 art pixels
//! per tile. Ground is soft (smooth patches, no per-pixel dither) with
//! organic edges between terrains, soft ledges where the land steps, and
//! water that deepens away from the shore. Trees come in four species, four
//! seasons, and four stages of growth. Critters are pure functions of time.
//! Everything is drawn in code, deterministic, and testable on the CPU.

use std::f32::consts::TAU;

use terrarium_core::rng::SplitMix64;
use terrarium_core::time::Season;

use super::canvas::{Canvas, Rgb, hex};
use super::preview::Light;
use super::turf;
use super::year::{self, Look, mix};

/// Art pixels per tile.
pub const TILE: i32 = 16;
/// The shadow at the foot of a ledge's face, from the face on.
const SHADE: [i32; 5] = [-50, -40, -28, -16, -7];
/// The shadow high ground throws to its right, from the step on, and to its
/// left, where the light comes from.
const CAST: [i32; 8] = [-62, -52, -44, -36, -28, -20, -13, -7];
const LIT: [i32; 3] = [-34, -18, -8];
/// Height in art pixels of the face under a ledge. With the shadow at its
/// foot it stays within one tile, which `bake_window` counts on.
pub const LEDGE_FACE: i32 = 11;
/// The style's outline: warm plum, never black.
pub const O: Rgb = hex(0x3b2a35);
/// How far (art pixels) an edge between terrains may wander off the grid.
const WOBBLE: f32 = 4.0;
/// How much of that is left along water somebody dug: it has clean, round
/// edges.
const NEAT: f32 = 0.2;
/// How far the corners of the land reach into dug water, rounded off.
const NOOK: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Grass,
    Meadow,
    Sand,
    Path,
    Shallow,
    Deep,
    Rock,
    /// Tilled fields: rows of furrows.
    Soil,
    /// Dug out, and still dry.
    Pit,
}

/// The earth in a pit: its near rim, its floor, and where it is deepest.
const PIT: [Rgb; 3] = [hex(0x9a6b48), hex(0x835840), hex(0x6d4838)];

impl Ground {
    pub fn is_water(self) -> bool {
        matches!(self, Ground::Shallow | Ground::Deep)
    }

    /// Lower than the land around it.
    fn sunk(self) -> bool {
        self.is_water() || self == Ground::Pit
    }

    pub fn green(self) -> bool {
        matches!(self, Ground::Grass | Ground::Meadow)
    }
}

/// Anything that can say which ground and height level a tile has: a
/// hand-made [`TileMap`], or the real world (`render::ground`). Tiles
/// outside the map answer as the nearest edge tile.
pub trait GroundMap {
    fn ground(&self, x: i32, y: i32) -> Ground;
    fn level(&self, x: i32, y: i32) -> u8;
    /// People dug it out: its corners are round.
    fn dug(&self, _x: i32, _y: i32) -> bool {
        false
    }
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
    /// `~` shallow water, `w` deep water, `^` rock, `:` soil; level rows
    /// are digits.
    pub fn parse(ground: &[&str], levels: &[&str]) -> Result<TileMap, String> {
        let h = ground.len();
        let w = ground.first().map_or(0, |r| r.chars().count());
        if h == 0 || w == 0 {
            return Err("the map is empty".into());
        }
        if levels.len() != h {
            return Err(format!("{} ground rows but {} level rows", h, levels.len()));
        }
        let mut g = Vec::with_capacity(w * h);
        let mut l = Vec::with_capacity(w * h);
        for (y, (row, lv)) in ground.iter().zip(levels).enumerate() {
            if row.chars().count() != w || lv.chars().count() != w {
                return Err(format!("row {y} is not {w} tiles wide"));
            }
            for ch in row.chars() {
                g.push(match ch {
                    '.' => Ground::Grass,
                    ',' => Ground::Meadow,
                    's' => Ground::Sand,
                    '=' => Ground::Path,
                    '~' => Ground::Shallow,
                    'w' => Ground::Deep,
                    '^' => Ground::Rock,
                    ':' => Ground::Soil,
                    other => return Err(format!("row {y}: unknown ground '{other}'")),
                });
            }
            for ch in lv.chars() {
                let d = ch
                    .to_digit(10)
                    .ok_or_else(|| format!("row {y}: level '{ch}' is not a digit"))?;
                l.push(d as u8);
            }
        }
        Ok(TileMap {
            w: w as i32,
            h: h as i32,
            ground: g,
            level: l,
        })
    }

    fn idx(&self, x: i32, y: i32) -> usize {
        (y.clamp(0, self.h - 1) * self.w + x.clamp(0, self.w - 1)) as usize
    }

    /// The ground at a tile; outside the map, the nearest edge tile.
    pub fn ground(&self, x: i32, y: i32) -> Ground {
        self.ground[self.idx(x, y)]
    }

    pub fn level(&self, x: i32, y: i32) -> u8 {
        self.level[self.idx(x, y)]
    }
}

impl GroundMap for TileMap {
    fn ground(&self, x: i32, y: i32) -> Ground {
        TileMap::ground(self, x, y)
    }

    fn level(&self, x: i32, y: i32) -> u8 {
        TileMap::level(self, x, y)
    }
}

/// The colors of the land on one day.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// Open ground: snow where any lies.
    pub grass: [Rgb; 3],
    pub tuft: Rgb,
    /// The same where no snow lies.
    pub bare: [Rgb; 3],
    pub bare_tuft: Rgb,
    /// The lit edge of higher ground.
    pub lip: Rgb,
    pub path: Rgb,
    pub water: [Rgb; 3],
    /// The season's typical leaf color.
    pub canopy: Rgb,
}

pub fn palette(look: impl Into<Look>) -> Palette {
    let look = look.into();
    let [a, b, c, bare_tuft] = look.ground();
    let bare = [a, b, c];
    let snow = [hex(0xc7d5e7), hex(0xd6e2f0), hex(0xe1eaf4)];
    let (grass, tuft) = if look.white() {
        (snow, hex(0xb5bcc9))
    } else {
        (bare, bare_tuft)
    };
    let water = [
        (0x3a6fa8, 0x355f8e),
        (0x4f8cc8, 0x4a78a8),
        (0x73b4dc, 0x6a96bf),
    ];
    Palette {
        grass,
        tuft,
        bare,
        bare_tuft,
        lip: mix(bare[2], snow[2], look.cold()),
        path: look.path(),
        water: water.map(|(warm, cold)| mix(hex(warm), hex(cold), look.cold())),
        canopy: hex(match look.season() {
            Season::Spring => 0x5fae5a,
            Season::Summer => 0x4f9a52,
            Season::Autumn => 0xd9822e,
            Season::Winter => 0x3f6a55,
        }),
    }
}

/// The face under a ledge, from its top (lit) to its foot.
pub const FACE: [Rgb; 5] = [
    hex(0xa07656),
    hex(0x8c6448),
    hex(0x7a5640),
    hex(0x684838),
    hex(0x553a34),
];

/// Colors that do not come from the season's palette.
struct Extra {
    sand: [Rgb; 2],
    rock: [Rgb; 3],
    path_edge: Rgb,
    pebble: Rgb,
    face: [Rgb; 5],
    bank: Rgb,
    foam: Rgb,
    /// Tilled soil: the ridge, then the furrow.
    soil: [Rgb; 2],
}

fn extra(look: impl Into<Look>) -> Extra {
    let cold = look.into().cold();
    let by = |warm: u32, winter: u32| mix(hex(warm), hex(winter), cold);
    Extra {
        sand: [by(0xecd8a4, 0xe8e2d6), by(0xe0c890, 0xdcd4c4)],
        rock: [hex(0xb8aa9c), hex(0xa89a8c), hex(0x968a80)],
        path_edge: by(0xc8a474, 0x9a8a7c),
        pebble: by(0xc49a68, 0x8a7a6c),
        face: FACE,
        bank: hex(0x2f4f72),
        foam: hex(0xe8f6f8),
        soil: [by(0xa8754e, 0xb3a090), by(0x8a5c3e, 0x9c8a7c)],
    }
}

pub(super) fn hash(x: i32, y: i32, seed: u64) -> u32 {
    let mut h = (x as u32 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u32 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ seed.wrapping_mul(0x1656_67B1_9E37_79F9);
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 32;
    h as u32
}

fn unit_at(x: i32, y: i32, seed: u64) -> f32 {
    (hash(x, y, seed) >> 8) as f32 / 16_777_216.0
}

/// Smooth value noise, seamless everywhere: one lattice point per unit.
/// (Bakes read it through a [`Lattice`]; this is the reference.)
#[cfg(test)]
fn noise(x: f32, y: f32, seed: u64) -> f32 {
    noise_with(x, y, |i, j| unit_at(i, j, seed))
}

/// Value noise over lattice values from `unit`: the one formula that both
/// [`noise`] and [`Lattice`] use, so they agree exactly.
#[inline]
fn noise_with(x: f32, y: f32, unit: impl Fn(i32, i32) -> f32) -> f32 {
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let s = |f: f32| f * f * (3.0 - 2.0 * f);
    let (u, v) = (s(x - i as f32), s(y - j as f32));
    let (p, q) = (unit(i, j), unit(i + 1, j));
    let (r, t) = (unit(i, j + 1), unit(i + 1, j + 1));
    p + (q - p) * u + (r - p) * v + (p - q - r + t) * u * v
}

/// The lattice values of one noise field, hashed once for a block of
/// pixels read at `pixel / scale`, instead of four hashes per pixel.
struct Lattice {
    i0: i32,
    j0: i32,
    w: i32,
    vals: Vec<f32>,
}

impl Lattice {
    fn cover(seed: u64, scale: f32, x0: i32, y0: i32, w: i32, h: i32) -> Lattice {
        let at = |p: i32| (p as f32 / scale).floor() as i32;
        let (i0, j0) = (at(x0), at(y0));
        let (i1, j1) = (at(x0 + w - 1) + 1, at(y0 + h - 1) + 1);
        let lw = i1 - i0 + 1;
        let vals = (j0..=j1)
            .flat_map(|j| (i0..=i1).map(move |i| unit_at(i, j, seed)))
            .collect();
        Lattice {
            i0,
            j0,
            w: lw,
            vals,
        }
    }

    fn noise(&self, x: f32, y: f32) -> f32 {
        noise_with(x, y, |i, j| {
            self.vals[((j - self.j0) * self.w + (i - self.i0)) as usize]
        })
    }
}

/// Something smooth over a block of texels, worked out at every
/// [`Coarse::STEP`]th one and blended between them. The steps are fixed to
/// the map, so blocks that overlap agree.
struct Coarse {
    i0: i32,
    j0: i32,
    w: i32,
    vals: Vec<f32>,
}

impl Coarse {
    const STEP: i32 = 4;

    fn cover(x0: i32, y0: i32, w: i32, h: i32, f: impl Fn(i32, i32) -> f32) -> Coarse {
        let k = Self::STEP;
        let (i0, j0) = (x0.div_euclid(k), y0.div_euclid(k));
        let (i1, j1) = ((x0 + w).div_euclid(k) + 1, (y0 + h).div_euclid(k) + 1);
        let vals = (j0..=j1)
            .flat_map(|j| (i0..=i1).map(move |i| (i * k, j * k)))
            .map(|(x, y)| f(x, y))
            .collect();
        Coarse {
            i0,
            j0,
            w: i1 - i0 + 1,
            vals,
        }
    }

    fn at(&self, x: i32, y: i32) -> f32 {
        let k = Self::STEP;
        let (i, j) = (x.div_euclid(k) - self.i0, y.div_euclid(k) - self.j0);
        let part = |p: i32| p.rem_euclid(k) as f32 / k as f32;
        let (u, v) = (part(x), part(y));
        let o = (j * self.w + i) as usize;
        let below = o + self.w as usize;
        let row = |o: usize| self.vals[o] + (self.vals[o + 1] - self.vals[o]) * u;
        row(o) + (row(below) - row(o)) * v
    }
}

fn unit(r: &mut SplitMix64) -> f32 {
    (r.next_u32() >> 8) as f32 / 16_777_216.0
}

fn shade(c: Rgb, d: i32) -> Rgb {
    c.map(|v| (i32::from(v) + d).clamp(0, 255) as u8)
}

/// Which ground owns an art pixel once the edges between tiles wobble.
#[cfg(test)]
pub fn owner(map: &impl GroundMap, seed: u64, px: i32, py: i32) -> Ground {
    let (fx, fy) = (px as f32 / 9.0, py as f32 / 9.0);
    wobbled(
        map,
        px,
        py,
        noise(fx, fy, seed),
        noise(fx, fy, seed ^ 0xA5A5),
    )
    .0
}

/// The ground at an art pixel moved by the two wobble noises `na`, `nb`, and
/// the level of the tile it is from.
fn wobbled(map: &impl GroundMap, px: i32, py: i32, na: f32, nb: f32) -> (Ground, u8) {
    let on = (px.div_euclid(TILE), py.div_euclid(TILE));
    let neat = (0..9).any(|k| map.dug(on.0 + k % 3 - 1, on.1 + k / 3 - 1));
    let far = if neat { WOBBLE * NEAT } else { WOBBLE };
    let dx = (na - 0.5) * 2.0 * far;
    let dy = (nb - 0.5) * 2.0 * far;
    let (x, y) = (px as f32 + 0.5 + dx, py as f32 + 0.5 + dy);
    let (tx, ty) = (
        (x / TILE as f32).floor() as i32,
        (y / TILE as f32).floor() as i32,
    );
    if neat {
        // How far into the tile's nearest corner this is, both ways.
        let half = TILE as f32 / 2.0;
        let (u, v) = (
            x - tx as f32 * TILE as f32 - half,
            y - ty as f32 * TILE as f32 - half,
        );
        let (sx, sy) = (if u < 0.0 { -1 } else { 1 }, if v < 0.0 { -1 } else { 1 });
        let (across, down) = ((tx + sx, ty), (tx, ty + sy));
        let is = map.level(tx, ty);
        let of = |t: (i32, i32)| (map.ground(t.0, t.1), map.level(t.0, t.1));
        if map.dug(tx, ty) {
            // Over an edge it falls as wide as it is.
            let shut = |t| !of(t).0.sunk() && of(t).1 >= is;
            if u * u + v * v > half * half && shut(across) && shut(down) {
                return of(across);
            }
        } else if !map.ground(tx, ty).sunk() {
            let wet = |t: (i32, i32)| map.dug(t.0, t.1) && of(t).0.sunk() && of(t).1 == is;
            let (a, b) = (u.abs() - half + NOOK, v.abs() - half + NOOK);
            if a > 0.0 && b > 0.0 && a * a + b * b > NOOK * NOOK && wet(across) && wet(down) {
                return of(across);
            }
        }
    }
    (map.ground(tx, ty), map.level(tx, ty))
}

/// The height level at an art pixel moved sideways by the noise `n`. Ledges
/// wobble a little less than the ground, and beside dug water not at all.
fn leveled(map: &impl GroundMap, px: i32, py: i32, n: f32) -> u8 {
    let (tx, ty) = (px.div_euclid(TILE), py.div_euclid(TILE));
    if (-1..=1).any(|d| map.dug(tx + d, ty)) {
        return map.level(tx, ty);
    }
    let dx = (n - 0.5) * 4.0;
    let x = px as f32 + 0.5 + dx;
    map.level(
        (x / TILE as f32).floor() as i32,
        ((py as f32 + 0.5) / TILE as f32).floor() as i32,
    )
}

/// Water that falls down a ledge, `k` pixels below its edge in column `x`:
/// streaks of light in it, and foam where it lands.
fn fall(water: &[Rgb; 3], foam: Rgb, x: i32, k: i32, seed: u64) -> Rgb {
    let streak = hash(x.div_euclid(2), 0, seed ^ 0xfa11) % 5;
    let ends = 3 + (hash(x, 1, seed ^ 0xfa11) % 5) as i32;
    match streak {
        _ if k == LEDGE_FACE || (k == LEDGE_FACE - 1 && streak.is_multiple_of(2)) => foam,
        0 if k <= ends => foam,
        1 if k > ends => foam,
        0..=2 => shade(water[2], 14),
        3 => water[2],
        _ => water[1],
    }
}

/// The pool where a fall lands, `d` pixels past its foot.
fn splash(water: &[Rgb; 3], foam: Rgb, d: i32, speck: u32) -> Rgb {
    match d {
        1 => foam,
        2 if speck.is_multiple_of(2) => foam,
        4 if speck.is_multiple_of(3) => foam,
        _ => shade(water[2], 10),
    }
}

/// How far the grass on top hangs over a ledge in column `x`: in scallops.
fn fringe(x: i32, seed: u64) -> i32 {
    const HANGS: [i32; 8] = [2, 3, 4, 4, 4, 4, 3, 2];
    let long = hash(x.div_euclid(8), 0, seed ^ 0xd1).is_multiple_of(3);
    HANGS[x.rem_euclid(8) as usize] + i32::from(long)
}

/// The face of a ledge, `k` pixels below its edge, with ground of the color
/// `top` on it: that hangs over it in a fringe, the earth under it is light
/// and then dark, and a line closes it off below.
fn earth(faces: &[Rgb; 5], top: Rgb, (x, y): (i32, i32), k: i32, seed: u64) -> Rgb {
    let hangs = fringe(x, seed);
    let pebble = hash(x.div_euclid(2), y, seed ^ 0x9b).is_multiple_of(17);
    let layer = 7 + i32::from(hash(x.div_euclid(5), 2, seed ^ 0x5e).is_multiple_of(2));
    match k {
        _ if k == LEDGE_FACE => O,
        _ if k < hangs => shade(top, 6),
        _ if k == hangs => shade(top, -34),
        _ if k == hangs + 1 => faces[4],
        _ if k < layer && pebble => shade(faces[0], 16),
        _ if k < layer => faces[0],
        _ if k == layer => faces[1],
        _ if pebble => faces[1],
        _ => faces[3],
    }
}

/// Distance in pixels to the nearest pixel where `target` holds (two-pass
/// chamfer), capped at 255.
fn distance(w: i32, h: i32, target: impl Fn(usize) -> bool) -> Vec<f32> {
    let n = (w * h) as usize;
    let mut d: Vec<f32> = (0..n)
        .map(|i| if target(i) { 0.0 } else { 255.0 })
        .collect();
    let at = |x: i32, y: i32| (y * w + x) as usize;
    for y in 0..h {
        for x in 0..w {
            let mut v = d[at(x, y)];
            for (dx, dy, c) in [(-1, 0, 1.0), (0, -1, 1.0), (-1, -1, 1.4), (1, -1, 1.4)] {
                let (a, b) = (x + dx, y + dy);
                if a >= 0 && b >= 0 && a < w {
                    v = v.min(d[at(a, b)] + c);
                }
            }
            d[at(x, y)] = v;
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let mut v = d[at(x, y)];
            for (dx, dy, c) in [(1, 0, 1.0), (0, 1, 1.0), (1, 1, 1.4), (-1, 1, 1.4)] {
                let (a, b) = (x + dx, y + dy);
                if a < w && b < h && a >= 0 {
                    v = v.min(d[at(a, b)] + c);
                }
            }
            d[at(x, y)] = v;
        }
    }
    d
}

/// Art pixels baked around a window and then dropped, so everything a
/// window's pixels look at (ledges up to 16 px above, the shore's depth
/// bands up to 16 px away, wobbly edges) is the same as in a bigger bake.
const APRON: i32 = 20;

/// Bakes the `w` x `h` art pixels whose top-left is at (`x0`, `y0`), exactly
/// as they look in a bake of the whole map, so windows (the world's chunks)
/// join without a seam.
pub fn bake_window(
    map: &impl GroundMap,
    look: impl Into<Look>,
    seed: u64,
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
) -> Canvas {
    let look = look.into();
    let pal = palette(look);
    let ex = extra(look);
    // Everything below works in absolute art pixels; the apron block holds
    // the window and its apron.
    let (ax, ay) = (x0 - APRON, y0 - APRON);
    let (aw, ah) = (w + 2 * APRON, h + 2 * APRON);
    // Edges wobble at most WOBBLE (ground) or 2 px (levels, sideways only),
    // so a pixel whose tile matches all its neighbors needs no noise: the
    // wobbled point cannot leave that block. Most pixels are like that.
    let (tx0, ty0) = (ax.div_euclid(TILE), ay.div_euclid(TILE));
    let (tw, th) = (
        (ax + aw - 1).div_euclid(TILE) - tx0 + 1,
        (ay + ah - 1).div_euclid(TILE) - ty0 + 1,
    );
    // Per tile: its 3 x 3 block has one ground; its row of 3 has one level;
    // its 3 x 3 block has one level (then no ledge, lip, side, or shadow can
    // reach its pixels: those look at most 16 px up and 11 px across).
    let mut calm = vec![(false, false, false); (tw * th) as usize];
    for ty in 0..th {
        for tx in 0..tw {
            let (x, y) = (tx0 + tx, ty0 + ty);
            let g = map.ground(x, y);
            let same = (0..9).all(|k| map.ground(x + k % 3 - 1, y + k / 3 - 1) == g);
            let l = map.level(x, y);
            let flat = map.level(x - 1, y) == l && map.level(x + 1, y) == l;
            let level = (0..9).all(|k| map.level(x + k % 3 - 1, y + k / 3 - 1) == l);
            calm[(ty * tw + tx) as usize] = (same, flat, level);
        }
    }
    // What a tile is and how high, remembered for the window's tiles.
    let tiles: Vec<(Ground, u8)> = (0..tw * th)
        .map(|i| (tx0 + i % tw, ty0 + i / tw))
        .map(|(x, y)| (map.ground(x, y), map.level(x, y)))
        .collect();
    let tile_at = |tx: i32, ty: i32| tiles[((ty - ty0) * tw + tx - tx0) as usize];
    let calm_at = |x: i32, y: i32| {
        let (tx, ty) = (x.div_euclid(TILE) - tx0, y.div_euclid(TILE) - ty0);
        (
            calm[(ty * tw + tx) as usize],
            (x.div_euclid(TILE), y.div_euclid(TILE)),
        )
    };
    let wob_a = Lattice::cover(seed, 9.0, ax, ay, aw, ah);
    let wob_b = Lattice::cover(seed ^ 0xA5A5, 9.0, ax, ay, aw, ah);
    let wob_l = Lattice::cover(seed ^ 0x5151, 9.0, ax, ay, aw, ah);
    let tones = Lattice::cover(seed ^ 0x77, 15.0, x0, y0, w, h);
    // Broad, soft patches: two sizes of noise, read a little off to the side
    // by a third, so that no patch has straight sides.
    let (bx, by, bw, bh) = (x0 - 64, y0 - 64, w + 128, h + 128);
    let broad = Lattice::cover(seed ^ 0x1b7, 52.0, bx, by, bw, bh);
    let fine = Lattice::cover(seed ^ 0x2c9, 21.0, bx, by, bw, bh);
    let bend_x = Lattice::cover(seed ^ 0x3da, 41.0, bx, by, bw, bh);
    let bend_y = Lattice::cover(seed ^ 0x4eb, 41.0, bx, by, bw, bh);
    // Never further than these reach past the window.
    let bent = |x: i32, y: i32| {
        let (fx, fy) = (x as f32, y as f32);
        let dx = (bend_x.noise(fx / 41.0, fy / 41.0) - 0.5) * 40.0;
        let dy = (bend_y.noise(fx / 41.0, fy / 41.0) - 0.5) * 40.0;
        (fx + dx, fy + dy)
    };
    let patches = Coarse::cover(x0, y0, w, h, |x, y| {
        let (fx, fy) = bent(x, y);
        let n = 0.76 * broad.noise(fx / 52.0, fy / 52.0) + 0.24 * fine.noise(fx / 21.0, fy / 21.0);
        (n - 0.5) * 1.5 + 0.5
    });
    // Where some ground shows through the snow, as far out as a piece of the
    // pattern can reach.
    const PAST: i32 = 3 * turf::STEP.0 + 2;
    let snow = look.snow();
    let melt = (look.white() && snow < year::WHOLE).then(|| {
        let some = Lattice::cover(seed ^ 0x6ed, 23.0, bx, by, bw, bh);
        let edge = Lattice::cover(seed ^ 0x7de, 7.0, bx, by, bw, bh);
        Coarse::cover(
            x0 - PAST,
            y0 - PAST,
            w + 2 * PAST,
            h + 2 * PAST,
            move |x, y| {
                let (fx, fy) = bent(x, y);
                let n = (some.noise(fx / 23.0, fy / 23.0) - 0.5) * 1.6 + 0.5;
                n + (edge.noise(x as f32 / 7.0, y as f32 / 7.0) - 0.5) * 0.3
            },
        )
    });
    // How deep in the snow a texel is: below 0 the ground shows. Its edge is
    // speckled, as thin snow is.
    let (mw, mh) = (w + 2 * PAST, h + 2 * PAST);
    let melt: Option<Vec<f32>> = melt.map(|m| {
        (0..mw * mh)
            .map(|i| (x0 - PAST + i % mw, y0 - PAST + i / mw))
            .map(|(x, y)| {
                let grain = (hash(x.div_euclid(2), y, seed ^ 0x8cf) % 100) as f32 / 100.0;
                m.at(x, y) - (1.0 - snow) + (grain - 0.5) * 0.30
            })
            .collect()
    });
    let depth = |x: i32, y: i32| match &melt {
        Some(m) => {
            let (a, b) = (x - x0 + PAST, y - y0 + PAST);
            debug_assert!((0..mw).contains(&a) && (0..mh).contains(&b));
            m[(b * mw + a) as usize]
        }
        None => 1.0,
    };
    let shows = |x: i32, y: i32| depth(x, y) < 0.0;
    // Which season's pattern and light the ground has: snow, or what is bare.
    let kind = |bare: bool| match bare || !look.white() {
        true => look.bare(),
        false => Season::Winter,
    };
    let own: Vec<Ground> = (0..aw * ah)
        .map(|i| {
            let (x, y) = (ax + i % aw, ay + i / aw);
            match calm_at(x, y) {
                ((true, _, _), (tx, ty)) => tile_at(tx, ty).0,
                _ => {
                    let (fx, fy) = (x as f32 / 9.0, y as f32 / 9.0);
                    let (g, l) = wobbled(map, x, y, wob_a.noise(fx, fy), wob_b.noise(fx, fy));
                    // Higher water does not hang over the edge.
                    let (tx, ty) = (x.div_euclid(TILE), y.div_euclid(TILE));
                    let (own, is) = tile_at(tx, ty);
                    let over = g.sunk() && !own.sunk() && l > is;
                    let under = own.sunk() && !g.sunk() && l < is;
                    if over || under { own } else { g }
                }
            }
        })
        .collect();
    let lvl: Vec<u8> = (0..aw * ah)
        .map(|i| {
            let (x, y) = (ax + i % aw, ay + i / aw);
            match calm_at(x, y) {
                ((_, true, _), (tx, ty)) => tile_at(tx, ty).1,
                _ => leveled(map, x, y, wob_l.noise(x as f32 / 9.0, y as f32 / 9.0)),
            }
        })
        .collect();
    let block =
        |x: i32, y: i32| ((y - ay).clamp(0, ah - 1) * aw + (x - ax).clamp(0, aw - 1)) as usize;
    let at = |x: i32, y: i32| own[block(x, y)];
    let lv = |x: i32, y: i32| lvl[block(x, y)];
    // Only water and pits read the distance to their edge.
    let shore = if own.iter().any(|g| g.sunk()) {
        distance(aw, ah, |i| !own[i].sunk())
    } else {
        Vec::new()
    };
    let mut c = Canvas::filled(w, h, pal.grass[1]);

    for y in y0..y0 + h {
        for x in x0..x0 + w {
            let g = at(x, y);
            let here = lv(x, y);
            // In a calm block every neighbor this pixel looks at (at most 8
            // px across or 16 px up) has its tile's ground and level.
            let ((ground_calm, _, level_calm), _) = calm_at(x, y);
            // The face of a ledge, hanging below higher ground.
            // Only below a tile that is higher than this one: levels wobble
            // sideways, and a side seam that leans is no face (it read as a
            // stick).
            let face = if level_calm {
                None
            } else {
                let (tx, ty) = (x.div_euclid(TILE), y.div_euclid(TILE));
                (1..=LEDGE_FACE).find(|&k| {
                    lv(x, y - k) > here
                        && map.level(tx, (y - k).div_euclid(TILE)) > map.level(tx, ty)
                })
            };
            let wet = |x: i32, y: i32| at(x, y).is_water();
            let speck = hash(x, y, seed ^ 0xfa11);
            if let Some(k) = face {
                let col = if wet(x, y - k) {
                    fall(&pal.water, ex.foam, x, k, seed)
                } else {
                    let top = match at(x, y - k) {
                        Ground::Sand => ex.sand[0],
                        Ground::Rock => ex.rock[0],
                        _ => pal.grass[1],
                    };
                    earth(&ex.face, top, (x, y), k, seed)
                };
                c.put(x - x0, y - y0, col);
                continue;
            }
            // Water that comes down on this from higher up: in front of the
            // fall it makes a pool, and seen from the side it is a narrow
            // slide.
            if !level_calm {
                let high = |x: i32, y: i32| lv(x, y) > here && wet(x, y);
                let foot = |d: i32| {
                    let up = y - LEDGE_FACE - d;
                    let edge = [0, 0, 1, 3][(d - 1) as usize];
                    high(x, up) && high(x - edge, up) && high(x + edge, up)
                };
                if let Some(d) = (1..=4).find(|&d| foot(d)) {
                    c.put(x - x0, y - y0, splash(&pal.water, ex.foam, d, speck));
                    continue;
                }
                let beside = (1..=7).find(|&d| high(x - d, y) || high(x + d, y));
                if let Some(d) = beside {
                    let h = hash(0, y, seed ^ 0xfa12);
                    let streak = h.is_multiple_of(3) && d > (h >> 8) as i32 % 3;
                    let col = match d {
                        1..=5 if streak => ex.foam,
                        1..=5 => shade(pal.water[2], if h & 64 == 0 { 14 } else { -8 }),
                        _ => splash(&pal.water, ex.foam, d - 5, speck),
                    };
                    c.put(x - x0, y - y0, col);
                    continue;
                }
            }
            let n = match g {
                Ground::Grass | Ground::Meadow => patches.at(x, y),
                _ => tones.noise(x as f32 / 15.0, y as f32 / 15.0),
            };
            let tone = |cols: &[Rgb; 3], bias: f32| {
                let v = n + bias;
                if v < 0.3 {
                    cols[0]
                } else if v < 0.7 {
                    cols[1]
                } else {
                    cols[2]
                }
            };
            let near = |f: &dyn Fn(Ground) -> bool| {
                !ground_calm
                    && (f(at(x - 1, y)) || f(at(x + 1, y)) || f(at(x, y - 1)) || f(at(x, y + 1)))
            };
            let bare = g.green() && shows(x, y);
            let mut col = match g {
                Ground::Grass | Ground::Meadow if bare => tone(&pal.bare, 0.0),
                // It is thin toward its edge.
                Ground::Grass | Ground::Meadow if depth(x, y) < 0.10 => pal.grass[0],
                Ground::Grass => tone(&pal.grass, 0.0),
                Ground::Meadow => tone(&pal.grass, 0.14),
                Ground::Sand => ex.sand[usize::from(n > 0.62)],
                Ground::Rock => tone(&ex.rock, 0.0),
                // Rows of ridges and furrows, one furrow every 4 px.
                Ground::Soil => ex.soil[usize::from(y.rem_euclid(4) == 3)],
                Ground::Path => {
                    if near(&|o| o != Ground::Path) {
                        ex.path_edge
                    } else {
                        pal.path
                    }
                }
                Ground::Pit => {
                    let d = shore[block(x, y)];
                    let wall = (1..=5).find(|&k| !ground_calm && !at(x, y - k).sunk());
                    let clod = hash(x, y, seed ^ 0x3d).is_multiple_of(23);
                    match wall {
                        Some(k) => ex.face[((k - 1) as usize + 1).min(4)],
                        None if near(&|o| o.is_water()) => ex.foam,
                        None if d <= 1.5 => shade(PIT[0], 14),
                        None if clod => shade(PIT[1], 18),
                        None if d < 6.0 => PIT[0],
                        None if d < 13.0 => PIT[1],
                        None => PIT[2],
                    }
                }
                Ground::Shallow | Ground::Deep => {
                    let d = shore[block(x, y)];
                    let north = if ground_calm {
                        None
                    } else {
                        (1..=3).find(|&k| !at(x, y - k).is_water() && lv(x, y - k) >= here)
                    };
                    match north {
                        Some(1 | 2) => ex.bank,
                        Some(_) => ex.foam,
                        None if d <= 1.5 => ex.foam,
                        None if d < 6.0 && g == Ground::Shallow => pal.water[2],
                        None if d < 16.0 => pal.water[1],
                        None => pal.water[0],
                    }
                }
            };
            if g.green()
                && near(&|o| matches!(o, Ground::Sand | Ground::Path | Ground::Soil | Ground::Pit))
            {
                col = shade(if bare { pal.bare[0] } else { pal.grass[0] }, -10);
            }
            if g.is_water() && !level_calm {
                let low = |x: i32, y: i32| lv(x, y) < here;
                let high = |y: i32| lv(x, y) > here && wet(x, y);
                if low(x, y + 1) || low(x, y - 1) || low(x - 1, y) || low(x + 1, y) {
                    // It bends over the edge.
                    col = shade(pal.water[2], 26);
                } else if high(y + 1) || (high(y + 2) && speck.is_multiple_of(2)) {
                    // Behind higher water only a little spray shows.
                    col = ex.foam;
                }
            }
            let steps = !g.is_water() && !level_calm;
            // The lit lip on top of a ledge.
            if steps && lv(x, y + 1) < here {
                col = shade(pal.lip, 25);
            }
            // A side of a step, with the low ground (`is` high) on the left
            // (-1) or right: there that runs on south, or the high ground
            // `deep` texels the other way runs on north. Looked up clear of
            // the edge, which wobbles.
            let runs_on = |out: i32, deep: i32, is: u8| {
                lv(x + 5 * out, y + TILE) <= is || lv(x - deep * out, y - TILE) > is
            };
            // On the high side of a step, the same lit lip as on top, where
            // the low ground beside it runs on south (a riser in the back
            // edge of higher ground is no side).
            let side = |d: i32| lv(x + d, y) < here && runs_on(d, 4, lv(x + d, y));
            if steps && (side(-1) || side(1)) {
                col = shade(pal.lip, 25);
            }
            // Higher ground is a touch brighter, and casts a soft shadow
            // at the foot of its face.
            if !g.is_water() {
                col = if g.green() {
                    turf::raise(col, here, kind(bare))
                } else {
                    turf::raise_bare(col, here)
                };
            }
            if steps {
                let foot = (1..=SHADE.len() as i32).find(|&k| lv(x, y - LEDGE_FACE - k) > here);
                if let Some(k) = foot {
                    col = shade(col, SHADE[(k - 1) as usize]);
                }
            }
            let mut dim = 0.0;
            // The side of a raised step, seen from above: no face, only a
            // soft shadow on the low ground beside it, darkest at the step.
            // The light comes from the upper left, so what is high throws a
            // wide shadow to its right and only a thin one to its left:
            // that is what tells a mound from a hollow
            // (a face on a short side reads as a post standing in the field).
            // Only where the low ground runs on south past it: a notch cut
            // into the back of higher ground shows no side at all.
            if steps && lv(x, y + 1) >= here {
                let west = (1..=CAST.len() as i32).find(|&d| lv(x - d, y) > here);
                let west = west.filter(|_| runs_on(1, 11, here));
                let east = (1..=LIT.len() as i32).find(|&d| lv(x + d, y) > here);
                let east = east.filter(|_| runs_on(-1, 11, here));
                match (west, east) {
                    // The line at its foot, as in front.
                    (Some(1), _) | (_, Some(1)) => dim = 0.78,
                    (Some(2), _) | (_, Some(2)) => dim = 0.45,
                    (Some(d), _) => col = shade(col, CAST[(d - 1) as usize]),
                    (_, Some(d)) => col = shade(col, LIT[(d - 1) as usize]),
                    _ => {}
                }
            }
            // The edge of higher ground seen from behind: a lit lip, and the
            // shadow just past it. It wavers by a pixel, as a cut edge does.
            if steps {
                let up = i32::from(hash(x.div_euclid(5), 0, seed ^ 0x3b).is_multiple_of(3));
                let (tx, ty) = (x.div_euclid(TILE), y.div_euclid(TILE));
                let rises = |k: i32| {
                    let to = (y + k).div_euclid(TILE);
                    lv(x, y + k) > here && map.level(tx, to) > map.level(tx, ty)
                };
                let falls = lv(x, y - 1) < here
                    && map.level(tx, (y - 1).div_euclid(TILE)) < map.level(tx, ty)
                    && !at(x, y - 1).sunk();
                match (1..=4).find(|&k| rises(k)).map(|k| k - up) {
                    Some(0) => col = shade(pal.lip, 26),
                    Some(1) => dim = 0.72,
                    Some(2) => dim = 0.34,
                    Some(3) => dim = 0.18,
                    _ if falls && up == 0 => col = shade(pal.lip, 26),
                    _ => {}
                }
            }
            c.put(x - x0, y - y0, col);
            if dim > 0.0 {
                c.rect_a(x - x0, y - y0, 1, 1, BEHIND, dim);
            }
        }
    }

    // The pattern worked into open ground.
    let (dx, dy) = turf::STEP;
    let thick = Lattice::cover(seed ^ 0x5fc, 46.0, bx, by, bw, bh);
    for cy in (y0 - dy).div_euclid(dy)..=(y0 + h).div_euclid(dy) {
        for cx in (x0 - dx).div_euclid(dx) - 1..=(x0 + w).div_euclid(dx) {
            let x = cx * dx + if cy.rem_euclid(2) == 0 { 0 } else { dx / 2 };
            let y = cy * dy;
            let (fx, fy) = bent(x, y);
            let much = thick.noise(fx / 46.0, fy / 46.0);
            // Spread evenly, so that a share of the land is that share.
            let much = ((much - 0.5) * 1.7 + 0.5).clamp(0.0, 1.0);
            if !turf::piece(cx, cy, much, seed) {
                continue;
            }
            // Whole or not at all: clear of edges, ledges, and shadows, and
            // either on the snow or on what is bare.
            let bare = shows(x + 2, y + 2);
            let rows = turf::shape(kind(bare));
            let (sw, sh) = (rows[0].len() as i32, rows.len() as i32);
            let here = lv(x, y);
            let clear = (-1..=sh)
                .flat_map(|b| (-1..=sw).map(move |a| (x + a, y + b)))
                .all(|(a, b)| at(a, b).green() && lv(a, b) == here && shows(a, b) == bare);
            let shaded = (1..=LEDGE_FACE + 5).any(|k| lv(x, y - k) > here)
                || (1..=8).any(|k| lv(x - k, y) > here || lv(x + sw + k, y) > here)
                || (1..=5).any(|k| lv(x, y + sh + k) > here);
            if !clear || shaded {
                continue;
            }
            for (b, row) in rows.iter().enumerate() {
                for (a, p) in row.bytes().enumerate() {
                    let a = if cy.rem_euclid(2) == 0 {
                        a as i32
                    } else {
                        sw - 1 - a as i32
                    };
                    let (px, py) = (x - x0 + a, y - y0 + b as i32);
                    if p == b'#' && px >= 0 && py >= 0 && px < w && py < h {
                        let own = c.rgb(px, py);
                        c.put(px, py, turf::ink(own, kind(bare)));
                    }
                }
            }
        }
    }

    // Sparse grass tufts and path pebbles, one chance per small cell (fixed
    // to the map, not the window), so the ground keeps plenty of calm space.
    const CELL: i32 = 9;
    for cy in (y0 - CELL).div_euclid(CELL)..=(y0 + h + CELL).div_euclid(CELL) {
        for cx in (x0 - CELL).div_euclid(CELL)..=(x0 + w + CELL).div_euclid(CELL) {
            let r = hash(cx, cy, seed ^ 0x7f7f);
            let (x, y) = (
                cx * CELL + 1 + (r % 7) as i32,
                cy * CELL + 2 + ((r >> 4) % 6) as i32,
            );
            let g = at(x, y);
            let flat = (-1..=1).all(|dx| at(x + dx, y) == g && at(x + dx, y - 1) == g);
            // None on the face of a ledge, or where water comes down.
            let under = (1..=LEDGE_FACE + 4).any(|k| lv(x, y - k) > lv(x, y));
            let beside = |d: i32| lv(x + d, y) > lv(x, y) && at(x + d, y).is_water();
            if !flat || under || (-8..=8).any(beside) {
                continue;
            }
            let (px, py) = (x - x0, y - y0);
            // Sprigs of grass come in patches, too.
            let thick = hash(cx.div_euclid(5), cy.div_euclid(4), seed ^ 0x51ab).is_multiple_of(4);
            if g.green() && (r >> 12) % 100 < if thick { 24 } else { 3 } {
                let tuft = if shows(x, y) { pal.bare_tuft } else { pal.tuft };
                c.put(px - 1, py - 1, tuft);
                c.put(px + 1, py - 1, tuft);
                c.put(px, py, tuft);
            } else if g == Ground::Path && (r >> 12) % 100 < 30 {
                c.put(px, py, ex.pebble);
            } else if g == Ground::Rock && (r >> 12) % 100 < 30 {
                c.rect(px - 1, py, 3, 1, shade(ex.rock[2], -26));
            }
        }
    }
    c
}

/// Bakes the whole map's ground.
pub fn bake_ground(map: &TileMap, look: impl Into<Look>, seed: u64) -> Canvas {
    bake_window(map, look, seed, 0, 0, map.w * TILE, map.h * TILE)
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

/// The shadow behind an edge that is seen from its high side.
const BEHIND: Rgb = hex(0x2c3a5a);

/// The species of the woods in W1 (fruit trees come with the town, in W2).
pub const WOOD_SPECIES: [Species; 3] = [Species::Oak, Species::Birch, Species::Pine];
/// Looks baked per species, so neighboring trees differ.
pub const TREE_LOOKS: usize = 3;

/// The seed of a species' look `look` in the woods (and in the atlas and
/// the hand-drawn art pipeline, so all three show the same trees).
pub fn tree_seed(species: Species, look: usize) -> u64 {
    let k = match species {
        Species::Oak => 0,
        Species::Birch => 1,
        Species::Pine => 2,
        Species::Fruit => 3,
    };
    0x0700 + (k * 16 + look) as u64
}

#[cfg(test)]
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

const FRAME: (i32, i32) = (32, 48);
const FOOT: (i32, i32) = (16, 46);
const BARK: [Rgb; 3] = [hex(0xa8694a), hex(0x8a5a44), hex(0x6b4434)];
const BIRCH_BARK: [Rgb; 3] = [hex(0xf2ede4), hex(0xd8d0c4), hex(0x4f4048)];
const SNOW: Rgb = hex(0xf4f8fc);
const APPLE: [Rgb; 3] = [hex(0xe0473f), hex(0xff8a70), hex(0xa8303a)];

/// A pine's needles, dark edge to highlight.
fn needles(season: Season) -> [Rgb; 5] {
    match season {
        Season::Spring => [0x24503e, 0x34694c, 0x46865a, 0x62a46c, 0x96cc8c],
        _ => [0x1f4a3a, 0x2f6048, 0x3f7a55, 0x5a9a68, 0x8cc488],
    }
    .map(hex)
}

/// Round leafy lumps, lit from the top left, with a dark leafy edge.
fn lumps(c: &mut Canvas, blobs: &[(f32, f32, f32)], ramp: &[Rgb; 5], r: &mut SplitMix64) {
    let inside = |x: i32, y: i32| {
        blobs.iter().any(|&(a, b, s)| {
            let (dx, dy) = (x as f32 - a, y as f32 - b);
            dx * dx + dy * dy <= s * s + s * 0.5
        })
    };
    let top = blobs.iter().map(|b| b.1 - b.2).fold(f32::MAX, f32::min);
    let bottom = blobs.iter().map(|b| b.1 + b.2).fold(f32::MIN, f32::max);
    let span = (bottom - top).max(1.0);
    for y in 0..c.h {
        for x in 0..c.w {
            if inside(x, y) {
                let mut best = blobs[0];
                let mut depth = f32::MIN;
                for &l in blobs {
                    let d = l.2 - (x as f32 - l.0).hypot(y as f32 - l.1);
                    if d > depth {
                        depth = d;
                        best = l;
                    }
                }
                let (ox, oy) = ((x as f32 - best.0) / best.2, (y as f32 - best.1) / best.2);
                let b = -(ox * 0.55 + oy * 0.85) - ((y as f32 - top) / span - 0.5) * 0.7
                    + (unit(r) - 0.5) * 0.3;
                let col = if b > 0.8 {
                    ramp[4]
                } else if b > 0.3 {
                    ramp[3]
                } else if b > -0.3 {
                    ramp[2]
                } else {
                    ramp[1]
                };
                c.put(x, y, col);
            } else if inside(x + 1, y) || inside(x - 1, y) || inside(x, y + 1) || inside(x, y - 1) {
                c.put(x, y, ramp[0]);
            }
        }
    }
    // A few leaf ticks for texture inside the crown.
    for _ in 0..(span as i32) {
        let x = (unit(r) * c.w as f32) as i32;
        let y = (unit(r) * c.h as f32) as i32;
        if inside(x, y) && inside(x + 1, y) && inside(x, y - 1) && inside(x, y + 2) {
            c.put(x, y, ramp[1]);
            c.put(x + 1, y, ramp[1]);
            c.put(x, y - 1, ramp[3]);
        }
    }
}

/// A trunk from the foot up: plum outline, lit left side, shaded right.
fn trunk(c: &mut Canvas, width: i32, height: i32, bark: &[Rgb; 3], flare: bool) {
    let (fx, fy) = FOOT;
    let x0 = fx - width / 2;
    c.rect(x0 - 1, fy - height, width + 2, height + 1, O);
    c.rect(x0, fy - height, width, height, bark[1]);
    c.rect(x0, fy - height, 1, height, bark[0]);
    if width > 2 {
        c.rect(x0 + width - 1, fy - height, 1, height, bark[2]);
    }
    if flare {
        c.rect(x0 - 2, fy - 1, width + 4, 2, O);
        c.rect(x0 - 1, fy - 1, width + 2, 1, bark[2]);
    }
}

/// Bare crowns: muted twigs, dark at the edge to lit at the top left.
const TWIGS: [Rgb; 4] = [hex(0x5a4048), hex(0x76585a), hex(0x93746e), hex(0xb09286)];
const BIRCH_TWIGS: [Rgb; 4] = [hex(0x5e5058), hex(0x7e6e74), hex(0x9e9094), hex(0xbdb2b0)];

/// A winter crown: the leafy crown's shape as a mesh of outlined twigs with
/// sky showing through, limbs reaching up from the trunk, and snow lying
/// along the top.
fn twigs(
    c: &mut Canvas,
    blobs: &[(f32, f32, f32)],
    tones: &[Rgb; 4],
    from: (i32, i32),
    snow: f32,
    r: &mut SplitMix64,
) {
    let inside = |x: i32, y: i32| {
        blobs.iter().any(|&(a, b, s)| {
            let (dx, dy) = (x as f32 - a, y as f32 - b);
            dx * dx + dy * dy <= s * s + s * 0.5
        })
    };
    let top = blobs.iter().map(|b| b.1 - b.2).fold(f32::MAX, f32::min);
    let bottom = blobs.iter().map(|b| b.1 + b.2).fold(f32::MIN, f32::max);
    let span = (bottom - top).max(1.0);
    for y in 0..c.h {
        for x in 0..c.w {
            if inside(x, y) {
                let edge = !inside(x - 1, y) || !inside(x + 1, y) || !inside(x, y + 1);
                // Small gaps of sky between the twigs, never at the rim.
                if !edge && unit(r) < 0.18 {
                    continue;
                }
                let lx = (x as f32 - from.0 as f32) / span;
                let b = -lx * 0.8 - ((y as f32 - top) / span - 0.5) * 1.2 + (unit(r) - 0.5) * 0.5;
                let col = if edge {
                    tones[1]
                } else if b > 0.55 {
                    tones[3]
                } else if b > -0.1 {
                    tones[2]
                } else {
                    tones[1]
                };
                c.put(x, y, col);
            } else if inside(x + 1, y) || inside(x - 1, y) || inside(x, y + 1) || inside(x, y - 1) {
                c.put(x, y, O);
            }
        }
    }
    // Limbs from the top of the trunk out to each lump.
    for &(a, b, _) in blobs {
        let (dx, dy) = (a - from.0 as f32, b - from.1 as f32);
        let n = dx.abs().max(dy.abs()).max(1.0) as i32;
        for i in 0..=n * 3 / 4 {
            let t = i as f32 / n as f32;
            let (x, y) = (
                (from.0 as f32 + dx * t).round() as i32,
                (from.1 as f32 + dy * t).round() as i32,
            );
            if inside(x, y) {
                c.put(x, y, tones[0]);
            }
        }
    }
    // Snow resting along the top of the crown.
    for x in 0..c.w {
        if let Some(y) = (0..c.h).find(|&y| inside(x, y)) {
            let (lies, deep) = (unit(r), unit(r));
            if lies < snow {
                c.put(x, y, SNOW);
                if inside(x, y + 1) && deep < 0.5 * snow {
                    c.put(x, y + 1, SNOW);
                }
            }
        }
    }
}

/// Pine tiers: stacked triangles, lit on the left, snow on top in winter.
fn pine(c: &mut Canvas, base: i32, s: f32, ramp: &[Rgb; 5], snowy: bool) {
    let fx = FOOT.0 as f32;
    let tiers = [(10.0, 9.0), (8.0, 8.0), (6.5, 8.0), (4.0, 7.0)];
    let bottom = |i: usize| base as f32 - i as f32 * 6.0 * s;
    // The tier a texel shows (the highest one over it), how far down that
    // tier it is (0 at the tip, 1 at the skirt), and how far across (-1 at
    // the left edge, 1 at the right).
    let tier = |x: i32, y: i32| {
        tiers.iter().enumerate().rev().find_map(|(i, &(hw, ht))| {
            let (hw, ht) = (hw * s, ht * s);
            let f = (y as f32 + 0.5 - (bottom(i) - ht)) / ht;
            let dx = x as f32 + 0.5 - fx;
            let reach = hw * f + 0.5;
            ((0.0..=1.0).contains(&f) && dx.abs() <= reach).then_some((i, f, dx / reach))
        })
    };
    let inside = |x: i32, y: i32| tier(x, y).is_some();
    let shadow = (2.0 * s).round().max(1.0);
    for y in 0..c.h {
        for x in 0..c.w {
            if let Some((i, f, u)) = tier(x, y) {
                // Each skirt shades the boughs just under it.
                let under = i + 1 < tiers.len() && {
                    let d = y as f32 + 0.5 - bottom(i + 1);
                    d > 0.0 && d <= shadow
                };
                let below = !inside(x, y + 1);
                // Lit from the upper left, darker down each tier, with a
                // little grain so the tones meet in a ragged line.
                let grain = ((x * 7 + y * 13).rem_euclid(5) as f32 / 4.0 - 0.5) * 0.2;
                let b = -0.8 * u - 0.4 * f + 0.5 + grain;
                let col = if below || under || b < -0.2 {
                    ramp[1]
                } else if b > 0.55 {
                    ramp[3]
                } else {
                    ramp[2]
                };
                let top = !inside(x, y - 1);
                c.put(x, y, if snowy && top { SNOW } else { col });
                if !snowy && top && u < 0.0 {
                    c.put(x, y, ramp[4]);
                }
            } else if inside(x + 1, y) || inside(x - 1, y) || inside(x, y + 1) || inside(x, y - 1) {
                c.put(x, y, ramp[0]);
            }
        }
    }
}

/// How soon the leaf at a texel comes out, and how late it falls: 0 to 1, in
/// clumps, and never the same all over.
fn clump(x: i32, y: i32, seed: u64) -> f32 {
    let of = |x: i32, y: i32, salt: u64| (hash(x, y, seed ^ salt) % 1000) as f32 / 1000.0;
    0.55 * of(x.div_euclid(3), y.div_euclid(2), 0x1ea) + 0.45 * of(x, y, 0x2fb)
}

/// Whether the clumps of a crown that is `full` (0 to 1) reach a texel.
fn grown(full: f32, x: i32, y: i32, seed: u64) -> bool {
    // The mean of two throws gathers about a half: spread it out again.
    let n = clump(x, y, seed);
    let even = if n < 0.5 {
        2.0 * n * n
    } else {
        1.0 - 2.0 * (1.0 - n) * (1.0 - n)
    };
    full >= 1.0 || even < full
}

/// Small accents (blossoms, fruit) on leafy pixels of a canopy.
fn dots(c: &mut Canvas, r: &mut SplitMix64, ramp: &[Rgb; 5], n: usize, cols: &[Rgb]) {
    let mut put = 0;
    for _ in 0..n * 40 {
        if put == n {
            break;
        }
        let x = (unit(r) * c.w as f32) as i32;
        let y = (unit(r) * c.h as f32) as i32;
        let leafy = |c: &Canvas, x, y| {
            c.get(x, y).is_some_and(|p| p[3] > 0) && ramp[1..].contains(&c.rgb(x, y))
        };
        if leafy(c, x, y) && leafy(c, x + 1, y + 1) && leafy(c, x - 1, y - 1) {
            c.put(x, y, cols[0]);
            if cols.len() > 1 {
                c.put(x + 1, y, cols[1]);
            }
            if cols.len() > 2 {
                c.put(x, y + 1, cols[2]);
                c.put(x + 1, y + 1, cols[0]);
            }
            put += 1;
        }
    }
}

pub fn bake_tree(species: Species, look: impl Into<Look>, stage: Stage, seed: u64) -> TreeArt {
    let look = look.into();
    dress_tree(
        species,
        look,
        stage,
        seed,
        &year::crown(species, seed, look),
    )
}

/// The same, with a crown of its own (pines keep their needles).
pub fn dress_tree(
    species: Species,
    look: Look,
    stage: Stage,
    seed: u64,
    crown: &year::Crown,
) -> TreeArt {
    let season = look.season();
    let mut r = SplitMix64::new(seed ^ 0x7f3e);
    let mut canopy = Canvas::new(FRAME.0, FRAME.1);
    let mut stem = Canvas::new(FRAME.0, FRAME.1);
    let bark = if species == Species::Birch {
        &BIRCH_BARK
    } else {
        &BARK
    };
    let (fx, fy) = (FOOT.0 as f32, FOOT.1 as f32);
    let s: f32 = match stage {
        Stage::Sapling => 0.35,
        Stage::Young => 0.7,
        Stage::Full | Stage::Stump => 1.0,
    };

    if stage == Stage::Stump {
        stem.rect(FOOT.0 - 4, FOOT.1 - 5, 9, 6, O);
        stem.rect(FOOT.0 - 3, FOOT.1 - 4, 7, 4, bark[1]);
        stem.rect(FOOT.0 - 3, FOOT.1 - 4, 1, 4, bark[0]);
        stem.rect(FOOT.0 - 3, FOOT.1 - 5, 7, 1, hex(0xe0bc8a));
        stem.put(FOOT.0, FOOT.1 - 5, hex(0xb8915f));
        return TreeArt {
            canopy,
            trunk: stem,
            foot: FOOT,
        };
    }

    if species == Species::Pine {
        let th = (6.0 * s).round().max(3.0) as i32;
        trunk(&mut stem, if s < 0.5 { 1 } else { 3 }, th, bark, s >= 1.0);
        pine(
            &mut canopy,
            FOOT.1 - th + 1,
            s,
            &needles(season),
            season == Season::Winter,
        );
        return TreeArt {
            canopy,
            trunk: stem,
            foot: FOOT,
        };
    }

    let (th, blobs): (f32, &[(f32, f32, f32)]) = match species {
        Species::Oak => (
            12.0,
            &[
                (0.0, 0.0, 9.0),
                (-6.0, 2.0, 7.0),
                (6.0, 2.0, 7.0),
                (0.0, -6.0, 7.0),
                (-5.0, -4.0, 5.0),
                (5.0, -4.0, 5.0),
            ],
        ),
        Species::Fruit => (
            9.0,
            &[
                (0.0, 0.0, 8.0),
                (-5.0, 1.0, 6.0),
                (5.0, 1.0, 6.0),
                (0.0, -5.0, 6.0),
            ],
        ),
        _ => (
            20.0,
            &[
                (0.0, 0.0, 6.0),
                (-4.0, 3.0, 5.0),
                (4.0, 2.0, 5.0),
                (0.0, -5.0, 5.0),
                (-3.0, -8.0, 4.0),
                (3.0, -7.0, 4.0),
            ],
        ),
    };
    let th_px = (th * s).round().max(5.0) as i32;
    let width = if s < 0.5 {
        1
    } else if species == Species::Birch {
        3
    } else {
        5
    };
    trunk(
        &mut stem,
        width,
        th_px,
        bark,
        s >= 1.0 && species != Species::Birch,
    );
    if species == Species::Birch && s >= 0.5 {
        for k in (2..th_px).step_by(4) {
            stem.put(FOOT.0 - 1 + (k / 4) % 2, FOOT.1 - k, bark[2]);
        }
    }
    let top = fy - th_px as f32;
    let lift = blobs.iter().map(|b| b.1 + b.2).fold(f32::MIN, f32::max) * s;
    let center = (fx, top - lift + 3.0 * s);
    let placed: Vec<(f32, f32, f32)> = blobs
        .iter()
        .map(|&(a, b, rad)| {
            let jx = ((unit(&mut r) - 0.5) * 2.0).round();
            let jy = ((unit(&mut r) - 0.5) * 2.0).round();
            (
                center.0 + (a + jx) * s,
                center.1 + (b + jy) * s,
                (rad * s).max(2.0),
            )
        })
        .collect();
    let leafy = |ramp: &[Rgb; 5], r: &mut SplitMix64| {
        let mut c = Canvas::new(FRAME.0, FRAME.1);
        lumps(&mut c, &placed, ramp, r);
        if s >= 0.7 && crown.apples > 0 {
            dots(&mut c, r, ramp, crown.apples, &APPLE);
        }
        c
    };
    if crown.full < 1.0 {
        let tones = if species == Species::Birch {
            &BIRCH_TWIGS
        } else {
            &TWIGS
        };
        let from = (FOOT.0, FOOT.1 - th_px);
        twigs(
            &mut canopy,
            &placed,
            tones,
            from,
            crown.snow,
            &mut r.clone(),
        );
    }
    // The same crown in leaf and in blossom, and of each what is out.
    for (ramp, part, salt) in [
        (&crown.leaves, crown.full, 0),
        (&crown.blossom, crown.full.min(crown.bloom), 0x3b1),
    ] {
        if part <= 0.0 {
            continue;
        }
        let whole = leafy(ramp, &mut r.clone());
        for (x, y) in (0..FRAME.1).flat_map(|y| (0..FRAME.0).map(move |x| (x, y))) {
            if whole.get(x, y).is_some_and(|p| p[3] > 0) && grown(part, x, y, seed ^ salt) {
                canopy.put(x, y, whole.rgb(x, y));
            }
        }
    }
    TreeArt {
        canopy,
        trunk: stem,
        foot: FOOT,
    }
}

/// How far a canopy at (x, y) leans at `t`: a gust wave that rolls across
/// the land, so neighbors never move in step.
pub fn canopy_sway(x: i32, y: i32, t: f32) -> i32 {
    let gust = (t * 1.3 - x as f32 * 0.035 - y as f32 * 0.02).sin();
    let flutter = 0.45 * (t * 2.1 + x as f32 * 0.11 + y as f32 * 0.07).sin();
    let v = gust + flutter;
    if v > 0.85 {
        1
    } else if v < -0.85 {
        -1
    } else {
        0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Flower {
    Daisy,
    Buttercup,
    Bluebell,
    Rose,
}

const FLOWERS: [Flower; 4] = [
    Flower::Daisy,
    Flower::Buttercup,
    Flower::Bluebell,
    Flower::Rose,
];

/// Petal and heart colors of a flower.
pub fn flower_colors(f: Flower) -> (Rgb, Rgb) {
    match f {
        Flower::Daisy => (hex(0xfffaf0), hex(0xffd25e)),
        Flower::Buttercup => (hex(0xffd75e), hex(0xf0a040)),
        Flower::Bluebell => (hex(0x8fa8f0), hex(0xfffaf0)),
        Flower::Rose => (hex(0xf49ac1), hex(0xffe0ea)),
    }
}

/// Flowers for the map: in clusters, never crowded, mostly on meadows.
pub fn flowers(map: &TileMap, seed: u64) -> Vec<(i32, i32, Flower)> {
    let (w, h) = (map.w * TILE, map.h * TILE);
    let mut out: Vec<(i32, i32, Flower)> = Vec::new();
    let free = |out: &[(i32, i32, Flower)], x: i32, y: i32| {
        out.iter()
            .all(|&(a, b, _)| (a - x).abs().max((b - y).abs()) >= 3)
    };
    let mut r = SplitMix64::new(seed ^ 0xf10e);
    for cy in 0..h / 12 {
        for cx in 0..w / 12 {
            let x = cx * 12 + 2 + r.below(8) as i32;
            let y = cy * 12 + 3 + r.below(8) as i32;
            let chance = match map.ground(x / TILE, y / TILE) {
                Ground::Meadow => 0.75,
                Ground::Grass => 0.10,
                _ => 0.0,
            };
            if unit(&mut r) >= chance {
                continue;
            }
            let kind = FLOWERS[r.below(4) as usize];
            let n = 3 + r.below(3);
            for k in 0..n {
                let (fx, fy) = if k == 0 {
                    (x, y)
                } else {
                    (x + r.below(11) as i32 - 5, y + r.below(9) as i32 - 4)
                };
                let mixed = if unit(&mut r) < 0.2 {
                    FLOWERS[r.below(4) as usize]
                } else {
                    kind
                };
                let green = map.ground(fx / TILE, fy / TILE).green();
                let inside = fx > 1 && fy > 3 && fx < w - 2 && fy < h - 1;
                if green && inside && free(&out, fx, fy) {
                    out.push((fx, fy, mixed));
                }
            }
        }
    }
    // No lonely flowers: every one has company within a few pixels.
    loop {
        let before = out.len();
        let keep: Vec<bool> = out
            .iter()
            .enumerate()
            .map(|(i, &(x, y, _))| {
                out.iter()
                    .enumerate()
                    .any(|(j, &(a, b, _))| i != j && (a - x).abs().max((b - y).abs()) <= 9)
            })
            .collect();
        let mut it = keep.into_iter();
        out.retain(|_| it.next().unwrap_or(false));
        if out.len() == before {
            break;
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Critter {
    Butterfly,
    Bird,
    Fish,
    Dragonfly,
    Firefly,
    Crab,
    Owl,
}

pub const CRITTERS: [Critter; 7] = [
    Critter::Butterfly,
    Critter::Bird,
    Critter::Fish,
    Critter::Dragonfly,
    Critter::Firefly,
    Critter::Crab,
    Critter::Owl,
];

/// Whether a critter is out in this season and light.
pub fn critter_awake(c: Critter, season: Season, light: Light) -> bool {
    let warm = matches!(season, Season::Spring | Season::Summer);
    let night = light == Light::Night;
    match c {
        Critter::Butterfly | Critter::Dragonfly => warm && !night,
        Critter::Bird => !night,
        Critter::Fish => true,
        Critter::Crab => season != Season::Winter && !night,
        Critter::Owl => night,
        Critter::Firefly => season == Season::Summer && night,
    }
}

fn phase(seed: u32, k: u32) -> f32 {
    unit_at(seed as i32, k as i32, 0xc0ffee) * TAU
}

/// Where a wandering critter is at `t`, around its home.
pub fn critter_pos(c: Critter, home: (f32, f32), seed: u32, t: f32) -> (f32, f32) {
    let (p, q) = (phase(seed, 1), phase(seed, 2));
    let (dx, dy) = match c {
        Critter::Butterfly => (
            22.0 * (0.7 * t + p).sin() + 6.0 * (1.9 * t + q).sin(),
            12.0 * (1.1 * t + q).sin() + 1.5 * (9.0 * t).sin(),
        ),
        Critter::Bird => return bird_at(home, seed, t, None).pos,
        Critter::Fish => (
            18.0 * (0.4 * t + p).sin() + 4.0 * (1.3 * t + q).sin().powi(3),
            6.0 * (0.6 * t + q).sin(),
        ),
        Critter::Dragonfly => (
            20.0 * (0.9 * t + p).sin().powi(3) + 4.0 * (0.3 * t).sin(),
            8.0 * (0.7 * t + q).sin().powi(3) - 6.0,
        ),
        Critter::Firefly => (14.0 * (0.5 * t + p).sin(), 8.0 * (0.7 * t + q).sin() - 4.0),
        // Sideways, with rests at both ends.
        Critter::Crab => (12.0 * (1.6 * (0.5 * t + p).sin()).clamp(-1.0, 1.0), 0.0),
        Critter::Owl => (0.0, 0.0),
    };
    (home.0 + dx, home.1 + dy)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BirdPose {
    pub pos: (f32, f32),
    pub flying: bool,
}

/// How close someone must come before a bird takes off, and how close
/// before it is fully away.
const FLEE_FROM: f32 = 40.0;
const FLEE_ALL: f32 = 16.0;

/// A bird hopping about its home, taking off away from anyone close.
pub fn bird_at(home: (f32, f32), seed: u32, t: f32, threat: Option<(f32, f32)>) -> BirdPose {
    let p = phase(seed, 3);
    // Little hops: a slow wander with a bounce.
    let x = home.0 + 4.0 * (0.5 * t + p).sin();
    let hop = 1.5 * (7.0 * t + p).sin().max(0.0);
    let base = (x, home.1 - hop);
    let fear = threat.map_or(0.0, |(tx, ty)| {
        let d = (home.0 - tx).hypot(home.1 - ty);
        let f = ((FLEE_FROM - d) / (FLEE_FROM - FLEE_ALL)).clamp(0.0, 1.0);
        f * f * (3.0 - 2.0 * f)
    });
    if fear <= 0.0 {
        return BirdPose {
            pos: base,
            flying: false,
        };
    }
    let (tx, ty) = threat.unwrap_or(home);
    let (ax, ay) = (home.0 - tx, home.1 - ty);
    let len = ax.hypot(ay);
    let (ux, uy) = if len > 0.01 {
        (ax / len, ay / len)
    } else {
        (-1.0, 0.0)
    };
    BirdPose {
        pos: (
            base.0 + ux * 36.0 * fear,
            base.1 + uy * 36.0 * fear - 24.0 * fear,
        ),
        flying: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_seeds_are_the_woods_seeds() {
        // Unchanged from the woods' bakes before the seeds moved here (W1).
        assert_eq!(tree_seed(Species::Oak, 0), 0x0700);
        assert_eq!(tree_seed(Species::Oak, 2), 0x0702);
        assert_eq!(tree_seed(Species::Birch, 1), 0x0711);
        assert_eq!(tree_seed(Species::Pine, 2), 0x0722);
        assert_eq!(tree_seed(Species::Fruit, 0), 0x0730);
    }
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
    fn ground_is_much_softer_than_the_old_dither() {
        let rows = vec!["........"; 8];
        let c = bake_ground(&flat(&rows), Season::Summer, 1);
        let soft = speckle(&c, 0, 0, c.w, c.h);
        // The 8 px ground before W1: the grass color plus a per-texel dither
        // of -6 to +8 (the old `paint.rs` formula), kept here as the bar.
        let mut old = Canvas::new(c.w, c.h);
        for y in 0..c.h {
            for x in 0..c.w {
                let d = (hash(x, y, 3) & 7) as i32 * 2 - 6;
                old.put(x, y, shade(palette(Season::Summer).grass[1], d));
            }
        }
        let today = speckle(&old, 0, 0, old.w, old.h);
        // Three times without the pattern, which is there to be seen.
        assert!(soft * 2.0 < today, "soft {soft:.1} vs the old {today:.1}");
    }

    fn sample() -> TileMap {
        use crate::art::world_sample::{LEVELS, MAP};
        map(&MAP, &LEVELS)
    }

    #[test]
    fn lattice_noise_is_exactly_the_reference_noise() {
        // Bakes read noise from a precomputed lattice for speed; it must be
        // the same noise, bit for bit, wherever the block lies.
        for (scale, x0, y0) in [(9.0, -37, -20), (15.0, 500, 1023), (9.0, 4096, 77)] {
            let lat = Lattice::cover(42, scale, x0, y0, 120, 90);
            for y in y0..y0 + 90 {
                for x in x0..x0 + 120 {
                    let (fx, fy) = (x as f32 / scale, y as f32 / scale);
                    assert_eq!(lat.noise(fx, fy).to_bits(), noise(fx, fy, 42).to_bits());
                }
            }
        }
    }

    #[test]
    fn overlapping_windows_agree_pixel_for_pixel() {
        // Chunks are windows: wherever two overlap they must match, so
        // neighboring chunks join without a seam. The sample has water,
        // ledges, sand, paths, and rock.
        let m = sample();
        for season in SEASONS {
            let a = bake_window(&m, season, 9, 0, 0, 200, 150);
            let (ox, oy) = (73, 41);
            let b = bake_window(&m, season, 9, ox, oy, 200, 150);
            assert_eq!((b.w, b.h), (200, 150));
            for y in oy..150 {
                for x in ox..200 {
                    assert_eq!(a.rgb(x, y), b.rgb(x - ox, y - oy), "{season:?} ({x}, {y})");
                }
            }
        }
    }

    #[test]
    fn a_window_of_the_whole_map_is_the_whole_bake() {
        let m = sample();
        let whole = bake_ground(&m, Season::Autumn, 2);
        let win = bake_window(&m, Season::Autumn, 2, 0, 0, whole.w, whole.h);
        assert_eq!(whole.rgba(), win.rgba());
    }

    #[test]
    fn shores_show_on_exactly_the_sides_that_touch_water_in_all_16_cases() {
        let (pal, ex) = (palette(Season::Summer), extra(Season::Summer));
        let wet = |c: Rgb| pal.water.contains(&c) || c == ex.foam || c == ex.bank;
        // North, east, south, west of the center tile (2, 2).
        let sides = [(2, 1), (3, 2), (2, 3), (1, 2)];
        let mid = 2 * TILE + TILE / 2;
        for mask in 0..16u32 {
            let mut rows = vec![String::from("....."); 5];
            for (k, &(x, y)) in sides.iter().enumerate() {
                if mask >> k & 1 == 1 {
                    rows[y as usize].replace_range(x as usize..x as usize + 1, "w");
                }
            }
            let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
            let c = bake_window(&flat(&rows), Season::Summer, 4, 0, 0, 5 * TILE, 5 * TILE);
            for (k, &(x, y)) in sides.iter().enumerate() {
                let (tx, ty) = (x * TILE + TILE / 2, y * TILE + TILE / 2);
                let touched = (0..=TILE).any(|i| {
                    let p = c.rgb(mid + (tx - mid) * i / TILE, mid + (ty - mid) * i / TILE);
                    wet(p)
                });
                assert_eq!(touched, mask >> k & 1 == 1, "mask {mask:04b}, side {k}");
            }
        }
    }

    #[test]
    fn soil_parses_and_is_tilled_in_rows() {
        let m = flat(&[":::", ":::", ":::"]);
        assert_eq!(m.ground(1, 1), Ground::Soil);
        let c = bake_window(&m, Season::Summer, 1, 0, 0, 3 * TILE, 3 * TILE);
        let row = |y: i32| (TILE..2 * TILE).map(|x| luma(c.rgb(x, y))).sum::<f32>() / TILE as f32;
        let rows: Vec<f32> = (TILE..2 * TILE).map(row).collect();
        let spread = rows.iter().cloned().fold(f32::MIN, f32::max)
            - rows.iter().cloned().fold(f32::MAX, f32::min);
        assert!(spread > 12.0, "no furrows: {rows:?}");
        let mid = c.rgb(TILE + 8, TILE + 8);
        assert!(mid[0] > mid[1] && mid[1] > mid[2], "soil is brown: {mid:?}");
        assert!(!pal_has(mid), "soil is not a grass color: {mid:?}");
    }

    fn pal_has(c: Rgb) -> bool {
        SEASONS.iter().any(|&s| palette(s).grass.contains(&c))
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
                (44..=56).contains(&face_at),
                "column {x}: face at {face_at}"
            );
            let lip = (face_at - 7..face_at).any(|y| luma(c.rgb(x, y)) > top + 8.0);
            assert!(lip, "column {x}: no lit lip");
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

    /// Whether ground was dug, as a map: every water on it.
    struct Dug(TileMap);

    impl GroundMap for Dug {
        fn ground(&self, x: i32, y: i32) -> Ground {
            self.0.ground(x, y)
        }

        fn level(&self, x: i32, y: i32) -> u8 {
            self.0.level(x, y)
        }

        fn dug(&self, x: i32, y: i32) -> bool {
            self.0.ground(x, y).is_water()
        }
    }

    #[test]
    fn water_falls_wherever_it_ends_at_an_edge() {
        // Two tiles wide it comes from the high ground to the west, and
        // ends at its south edge and at its east one.
        let rows = ["......", "..~~..", "..~~..", "......", "......", "......"];
        let levels = ["111100", "111100", "111100", "000000", "000000", "000000"];
        for season in SEASONS {
            let m = Dug(map(&rows, &levels));
            let c = bake_window(&m, season, 2, 0, 0, 6 * TILE, 6 * TILE);
            let (pal, ex) = (palette(season), extra(season));
            let earth = |c: Rgb| ex.face.contains(&c) || c == O;
            // In front there is water and foam in all of its width, down to
            // a pool on the dry ground, and earth beside it.
            let edge = 3 * TILE;
            let all = |x0: i32, x1: i32, y0: i32, y1: i32| {
                let row = move |y| (x0..x1).map(move |x| (x, y));
                (y0..y1).flat_map(row).map(|(x, y)| c.rgb(x, y))
            };
            let face = || all(2 * TILE, 4 * TILE, edge, edge + LEDGE_FACE);
            assert!(!face().any(earth), "{season:?}");
            let foam = face().filter(|&c| c == ex.foam).count();
            assert!((40..160).contains(&foam), "{season:?}: {foam} of 352");
            let pool = edge + LEDGE_FACE;
            let wet = [ex.foam, shade(pal.water[2], 10)];
            let foot = || all(2 * TILE + 4, 4 * TILE - 4, pool, pool + 3);
            assert!(foot().all(|c| wet.contains(&c)), "{season:?}: no pool");
            assert!(all(8, 24, edge, pool).filter(|&c| earth(c)).count() > 60);
            // To the east it runs down the side.
            let slide = || all(4 * TILE, 4 * TILE + 5, TILE + 2, edge - 2);
            let blue = |c: Rgb| c == ex.foam || c[2] > c[0].saturating_add(20);
            assert!(slide().all(blue), "{season:?}: it stops at the edge");
        }
    }

    #[test]
    fn dug_water_has_clean_edges_and_round_corners() {
        let rows = ["......", "......", ".~~~~.", ".~....", ".~....", "......"];
        let m = Dug(flat(&rows));
        let c = |x, y| {
            let (fx, fy) = (x as f32 / 9.0, y as f32 / 9.0);
            wobbled(&m, x, y, noise(fx, fy, 5), noise(fx, fy, 6))
                .0
                .is_water()
        };
        for x in 2 * TILE + 8..5 * TILE - 8 {
            let top = (TILE..3 * TILE).find(|&y| c(x, y)).unwrap();
            assert!((top - 2 * TILE).abs() <= 1, "column {x}: {top}");
        }
        // Its outer corner is cut, and so is the land in its inner one.
        assert!(!c(TILE + 1, 2 * TILE + 1) && c(TILE + 5, 2 * TILE + 5));
        assert!(c(2 * TILE + 1, 3 * TILE + 1), "a sharp nook");
        assert!(!c(2 * TILE + 5, 3 * TILE + 5));
    }

    #[test]
    fn a_ledge_is_closed_off_by_a_dark_line_on_every_side() {
        let rows = vec!["......"; 6];
        let high = ["000000", "001100", "001100", "001100", "000000", "000000"];
        for season in SEASONS {
            let c = bake_ground(&map(&rows, &high), season, 2);
            let plain = luma(c.rgb(8, 8));
            let dark = |x: i32, y: i32| luma(c.rgb(x, y)) < 0.62 * plain;
            let (n, t) = (TILE, 4);
            for k in 2 * n + t..4 * n - t {
                let foot = 4 * n + LEDGE_FACE - 1;
                assert_eq!(c.rgb(k, foot), O, "{season:?}: in front");
                assert!((n - 4..n + 1).any(|y| dark(k, y)), "{season:?}: behind");
            }
            for y in n + t..4 * n - t {
                assert!((2 * n - 4..2 * n + 4).any(|x| dark(x, y)), "west {y}");
                assert!((4 * n - 4..4 * n + 4).any(|x| dark(x, y)), "east {y}");
            }
        }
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
    fn open_ground_keeps_its_tones_at_every_height_and_is_never_pure_white() {
        let rows = vec!["............"; 12];
        for season in SEASONS {
            for level in 0..=3u8 {
                let row = level.to_string().repeat(12);
                let levels = vec![row.as_str(); 12];
                let p = pixels(&bake_ground(&map(&rows, &levels), season, 7));
                let white = p.iter().filter(|c| c.iter().all(|&v| v >= 254)).count();
                assert_eq!(white, 0, "{season:?}, {level} up: glare");
                let mut l: Vec<f32> = p.iter().map(|&c| luma(c)).collect();
                l.sort_by(f32::total_cmp);
                let (dark, light) = (l[l.len() / 12], l[l.len() * 11 / 12]);
                assert!(
                    light - dark >= 9.0,
                    "{season:?}, {level} up: {dark:.0} to {light:.0} is flat"
                );
            }
        }
    }

    #[test]
    fn higher_ground_is_lighter_in_every_season() {
        let rows = vec!["........"; 8];
        for season in SEASONS {
            let mean = |level: u8| {
                let row = level.to_string().repeat(8);
                let levels = vec![row.as_str(); 8];
                let p = pixels(&bake_ground(&map(&rows, &levels), season, 7));
                p.iter().map(|&c| luma(c)).sum::<f32>() / p.len() as f32
            };
            for k in 0..3 {
                assert!(mean(k + 1) >= mean(k) + 3.0, "{season:?}: {k} and one up");
            }
        }
    }

    /// A field of 24 x 24 tiles with a path through it.
    fn field() -> TileMap {
        let mut rows = vec!["........................"; 24];
        rows[12] = "========================";
        flat(&rows)
    }

    #[test]
    fn a_pattern_grows_on_part_of_the_open_ground_and_leaves_paths_alone() {
        use crate::art::turf;
        for season in SEASONS {
            let c = bake_ground(&field(), season, 7);
            let grass = palette(season).grass;
            let inks = grass.map(|g| turf::ink(g, season));
            assert!(inks.iter().all(|i| !grass.contains(i)), "{season:?}");
            let inked = pixels(&c).iter().filter(|p| inks.contains(p)).count();
            let part = inked as f32 / (c.w * c.h) as f32;
            assert!((0.03..0.14).contains(&part), "{season:?}: {part:.3}");
            // Some of the land is calm: whole tiles of it.
            let calm = |tx: i32, ty: i32| {
                let mut all =
                    (0..TILE * TILE).map(|i| (tx * TILE + i % TILE, ty * TILE + i / TILE));
                !all.any(|(x, y)| inks.contains(&c.rgb(x, y)))
            };
            let tiles = (0..24 * 24).map(|i| (i % 24, i / 24));
            let calm = tiles.filter(|&(x, y)| y != 12 && calm(x, y)).count();
            assert!((60..400).contains(&calm), "{season:?}: {calm} calm tiles");
            let path = (0..c.w).map(|x| c.rgb(x, 12 * TILE + 8));
            assert_eq!(path.filter(|p| inks.contains(p)).count(), 0);
        }
    }

    #[test]
    fn the_pattern_goes_on_across_the_border_of_a_chunk() {
        let m = field();
        for season in SEASONS {
            let all = bake_window(&m, season, 9, 0, 0, 300, 180);
            // Borders through the middle of the pattern's pieces.
            for (ox, oy) in [(37, 22), (98, 51), (131, 3)] {
                let part = bake_window(&m, season, 9, ox, oy, 128, 128);
                for (x, y) in (0..128 * 128).map(|i| (i % 128, i / 128)) {
                    assert_eq!(part.rgb(x, y), all.rgb(x + ox, y + oy), "{season:?}");
                }
            }
        }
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
        let green = |c: &&Rgb| {
            let [r, g, b] = c.map(i32::from);
            g > r + 20 && g > b + 10
        };
        assert_eq!(
            winter.iter().filter(green).count(),
            0,
            "a winter oak is bare"
        );
        assert!(
            winter.len() * 2 >= summer.len(),
            "a winter oak's twigs keep its crown's shape: {} of {}",
            winter.len(),
            summer.len()
        );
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
    fn winter_trees_keep_a_crown_of_twigs() {
        // Bare oaks and birches read as trees beside a villager, not as
        // posts with a scribble on top: a full crown of outlined twigs,
        // with snow along its top.
        for sp in [Species::Oak, Species::Birch, Species::Fruit] {
            let t = bake_tree(sp, Season::Winter, Stage::Full, 9);
            let summer = opaque(&bake_tree(sp, Season::Summer, Stage::Full, 9).canopy);
            let crown = opaque(&t.canopy);
            assert!(crown * 2 >= summer, "{sp:?}: {crown} of {summer}");
            let px = pixels(&t.canopy);
            assert!(px.contains(&O), "{sp:?}: the twigs have no outline");
            let snow = px.iter().filter(|&&c| luma(c) > 225.0).count();
            assert!(snow >= 8, "{sp:?}: only {snow} snow pixels");
        }
    }

    #[test]
    fn ledge_sides_are_soft_and_wider_than_a_hairline() {
        // High ground to the west: seen from above, its side is a soft
        // shadow on the low ground east of the step, several texels wide
        // and darkening toward the step; no cliff face, which on a short
        // side reads as a post standing in the field.
        for season in [Season::Summer, Season::Winter] {
            let rows = vec!["......"; 6];
            let m = map(&rows, &["111000"; 6]);
            let c = bake_ground(&m, season, 2);
            let (mut face, mut dark) = (0, 0);
            let rows_checked = 20..76;
            for y in rows_checked.clone() {
                let plain = luma(c.rgb(80, y));
                face += (40..60).filter(|&x| FACE.contains(&c.rgb(x, y))).count();
                dark += (40..60)
                    .filter(|&x| luma(c.rgb(x, y)) < 0.95 * plain)
                    .count();
            }
            let n = rows_checked.len() as f32;
            let (face, dark) = (face as f32 / n, dark as f32 / n);
            assert!(
                face == 0.0,
                "{season:?}: {face:.2} px of cliff face on the side"
            );
            assert!(
                dark >= 3.5,
                "{season:?}: the side's shadow is {dark:.1} px wide"
            );
        }
    }

    #[test]
    fn a_hollow_has_its_sides_all_the_way_down() {
        let rows = vec!["......"; 6];
        let low = ["111111", "110011", "110011", "110011", "111111", "111111"];
        let c = bake_ground(&map(&rows, &low), Season::Summer, 2);
        let plain = luma(c.rgb(8, 8));
        let dark = |x: i32, y: i32| luma(c.rgb(x, y)) < 0.62 * plain;
        for y in TILE + LEDGE_FACE + 1..4 * TILE - 5 {
            assert!((28..38).any(|x| dark(x, y)), "west {y}");
            assert!((58..68).any(|x| dark(x, y)), "east {y}");
        }
    }

    #[test]
    fn a_notch_in_the_back_of_a_ledge_casts_no_side_shadow() {
        // Higher ground to the south, its back edge facing north, with a
        // one-tile notch of low ground cut into it at (2, 2). Seen from
        // above, a back edge shows no face, so the notch's sides cast no
        // shadow either: alone on plain ground it read as a smudge or a
        // post.
        for season in [Season::Summer, Season::Winter] {
            let rows = vec!["......"; 5];
            let m = map(&rows, &["000000", "000000", "110111", "111111", "111111"]);
            let c = bake_ground(&m, season, 2);
            let plain = luma(c.rgb(40, 8));
            // Above its south end, which is an edge seen from behind.
            let dark = (34..42)
                .flat_map(|y| (34..46).map(move |x| (x, y)))
                .filter(|&(x, y)| luma(c.rgb(x, y)) < 0.93 * plain)
                .count();
            assert!(dark <= 10, "{season:?}: {dark} shaded texels in the notch");
        }
    }

    #[test]
    fn a_ledge_seen_from_behind_has_an_edge_too() {
        // High ground to the south: no face to be seen, but where it ends.
        let ground = [".........."; 8];
        let high = [
            "0000000000",
            "0000000000",
            "0000000000",
            "1111111111",
            "1111111111",
            "1111111111",
            "1111111111",
            "1111111111",
        ];
        for season in SEASONS {
            let c = bake_ground(&map(&ground, &high), season, 7);
            let row = |y: i32| {
                let all = (TILE * 2..TILE * 8).map(|x| luma(c.rgb(x, y)) as f64);
                all.sum::<f64>() / f64::from(TILE * 6)
            };
            let edge = 3 * TILE;
            let (low, dark) = (row(edge - 8), row(edge - 2));
            assert!(low - dark > 12.0, "{season:?}: {low} {dark}");
            assert!(row(edge) - dark > 20.0, "{season:?}: a lit lip past it");
        }
        // Not where the land runs into water.
        let wet = [
            "~~~~~~~~~~",
            "~~~~~~~~~~",
            "~~~~~~~~~~",
            "..........",
            "..........",
            "..........",
            "..........",
            "..........",
        ];
        let flat = bake_ground(&map(&wet, &["0000000000"; 8]), Season::Summer, 7);
        let shore = bake_ground(&map(&wet, &high), Season::Summer, 7);
        for x in TILE * 2..TILE * 8 {
            for y in 0..3 * TILE - 4 {
                assert_eq!(flat.rgb(x, y), shore.rgb(x, y));
            }
        }
    }

    #[test]
    fn a_back_edge_that_steps_shows_no_lone_side_lips() {
        // Higher ground to the south-west whose back edge, facing north,
        // steps down at (2, 1) and (4, 2). Seen from above the risers of
        // such a staircase are not sides: a lit lip or face on each read
        // as sticks standing in the grass.
        let rows = vec!["......"; 5];
        let m = map(&rows, &["000000", "110000", "111100", "111111", "111111"]);
        let c = bake_ground(&m, Season::Summer, 2);
        let lip = shade(shade(palette(Season::Summer).grass[2], 25), 5);
        let marked = |x0: i32, y0: i32| {
            (y0 + 2..y0 + 14)
                .flat_map(|y| (x0 - 4..x0 + 4).map(move |x| (x, y)))
                .filter(|&(x, y)| {
                    let p = c.rgb(x, y);
                    p == lip || FACE.contains(&p)
                })
                .count()
        };
        for (x0, y0) in [(2 * TILE, TILE), (4 * TILE, 2 * TILE)] {
            let n = marked(x0, y0);
            assert_eq!(n, 0, "{n} lip or face texels on the riser at ({x0}, {y0})");
        }
    }

    /// The pine's foliage: opaque texels with foliage on all four sides,
    /// so the plum outline is left out.
    fn needles(c: &Canvas) -> impl Fn(i32, i32) -> bool + '_ {
        let on = |x: i32, y: i32| c.get(x, y).is_some_and(|p| p[3] > 0);
        move |x, y| on(x, y) && on(x - 1, y) && on(x + 1, y) && on(x, y - 1) && on(x, y + 1)
    }

    #[test]
    fn pine_tones_follow_each_tier_not_a_stripe_down_the_tree() {
        // A pine's shading belongs to its tiers: each skirt is lit on its
        // upper left and darkens toward its lower right. Tones split by
        // straight vertical lines down the whole tree read as a flat paper
        // cone, not as boughs.
        for season in [
            Season::Spring,
            Season::Summer,
            Season::Autumn,
            Season::Winter,
        ] {
            for seed in [3, 11] {
                let t = bake_tree(Species::Pine, season, Stage::Full, seed);
                let c = &t.canopy;
                let inner = needles(c);
                let mut longest = 0;
                for x in 0..c.w - 1 {
                    let mut run = 0;
                    for y in 0..c.h {
                        let seam = inner(x, y) && inner(x + 1, y) && c.rgb(x, y) != c.rgb(x + 1, y);
                        run = if seam { run + 1 } else { 0 };
                        longest = longest.max(run);
                    }
                }
                assert!(
                    longest <= 5,
                    "{season:?} seed {seed}: a tone seam runs {longest} rows straight down the pine"
                );
            }
        }
    }

    #[test]
    fn each_pine_tier_shades_the_one_below() {
        // Each tier's skirt casts a shadow on the boughs just under it, so
        // the tiers read as layers.
        for season in [Season::Spring, Season::Summer, Season::Autumn] {
            let t = bake_tree(Species::Pine, season, Stage::Full, 3);
            let c = &t.canopy;
            let inner = needles(c);
            let width = |y: i32| (0..c.w).filter(|&x| inner(x, y)).count() as i32;
            let mean = |rows: &mut dyn Iterator<Item = i32>| {
                let v: Vec<f32> = rows
                    .flat_map(|y| (0..c.w).map(move |x| (x, y)))
                    .filter(|&(x, y)| inner(x, y))
                    .map(|(x, y)| luma(c.rgb(x, y)))
                    .collect();
                (v.iter().sum::<f32>() / v.len().max(1) as f32, v.len())
            };
            let (all, _) = mean(&mut (0..c.h));
            // A skirt's last row: the foliage narrows below it (the first row
            // of the narrowing, as it can take two rows).
            let narrows = |y: i32| width(y) - width(y + 1) >= 2 && width(y + 2) > 0;
            let skirts: Vec<i32> = (1..c.h - 2)
                .filter(|&y| narrows(y) && !narrows(y - 1))
                .collect();
            assert!(
                skirts.len() >= 2,
                "{season:?}: the pine shows {} tiers: {:?}",
                skirts.len() + 1,
                (0..c.h).map(width).collect::<Vec<_>>()
            );
            for y in skirts {
                let (under, n) = mean(&mut (y + 1..=y + 2));
                assert!(n > 0, "{season:?}: nothing under the skirt at row {y}");
                assert!(
                    under < all * 0.9,
                    "{season:?}: under the skirt at row {y} the boughs are {under:.0}, the pine {all:.0}"
                );
            }
        }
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
        assert!(critter_awake(Crab, Season::Autumn, Light::Day));
        assert!(!critter_awake(Crab, Season::Winter, Light::Day));
        assert!(!critter_awake(Crab, Season::Summer, Light::Night));
        assert!(critter_awake(Owl, Season::Winter, Light::Night));
        assert!(!critter_awake(Owl, Season::Summer, Light::Day));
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
