//! Procedural tile art. Pure CPU code (no GPU), so it is unit-testable.
//! Every pixel is drawn in code: no external or third-party assets.

use terrarium_core::time::Season;
use terrarium_core::{CHUNK_SIZE, Resource, Terrain, World};

/// Texels per tile in the baked chunk texture.
pub const TILE_PX: u32 = 8;
/// Chunk texture side in texels (256 => 256 KiB RGBA per chunk).
pub const CHUNK_PX: u32 = CHUNK_SIZE * TILE_PX;
pub const CHUNK_BYTES: usize = (CHUNK_PX * CHUNK_PX * 4) as usize;

type Rgb = [u8; 3];

pub const DEEP: Rgb = [52, 98, 140];
const SHALLOW: Rgb = [84, 146, 176];
const RIVER: Rgb = [92, 158, 190];
const SAND: Rgb = [231, 214, 166];
const GRASS: Rgb = [138, 186, 104];
const FOREST_GROUND: Rgb = [112, 160, 88];
const TREE: Rgb = [64, 118, 72];
const TREE_HIGHLIGHT: Rgb = [96, 150, 90];
const HILLS: Rgb = [164, 172, 114];
const MOUNTAIN: Rgb = [146, 138, 132];
const SNOW: Rgb = [238, 240, 244];
const FOAM: Rgb = [206, 230, 236];
const FLOWER: Rgb = [244, 226, 150];
const SOIL: Rgb = [150, 114, 78];

/// Seasonal colors for vegetation. Summer is the base palette.
#[derive(Clone, Copy)]
struct Palette {
    grass: Rgb,
    forest_ground: Rgb,
    hills: Rgb,
    /// Canopy colors; autumn picks one per tree for a mixed look.
    trees: [Rgb; 3],
    highlight: Rgb,
    flower: Rgb,
    /// One grass texel in `flower_every` is a flower (0 = none).
    flower_every: u32,
}

fn palette(season: Season) -> Palette {
    match season {
        Season::Spring => Palette {
            grass: [132, 194, 100],
            forest_ground: [108, 168, 86],
            hills: [160, 178, 112],
            trees: [[62, 128, 70], [70, 136, 74], [62, 128, 70]],
            highlight: [112, 172, 96],
            flower: [238, 176, 208],
            flower_every: 97,
        },
        Season::Summer => Palette {
            grass: GRASS,
            forest_ground: FOREST_GROUND,
            hills: HILLS,
            trees: [TREE; 3],
            highlight: TREE_HIGHLIGHT,
            flower: FLOWER,
            flower_every: 211,
        },
        Season::Autumn => Palette {
            grass: [170, 178, 98],
            forest_ground: [150, 150, 84],
            hills: [172, 162, 108],
            trees: [[190, 108, 52], [206, 152, 60], [132, 118, 56]],
            highlight: [226, 182, 96],
            flower: [204, 120, 64],
            flower_every: 173,
        },
        Season::Winter => Palette {
            grass: [218, 224, 230],
            forest_ground: [206, 214, 220],
            hills: [198, 202, 204],
            trees: [[46, 90, 70], [46, 90, 70], [52, 96, 74]],
            highlight: [236, 240, 244],
            flower: [240, 244, 248],
            flower_every: 0,
        },
    }
}

fn base_color(t: Terrain, pal: &Palette) -> Rgb {
    match t {
        Terrain::DeepWater => DEEP,
        Terrain::ShallowWater => SHALLOW,
        Terrain::River => RIVER,
        Terrain::Sand => SAND,
        Terrain::Grass => pal.grass,
        Terrain::Forest => pal.forest_ground,
        Terrain::Hills => pal.hills,
        Terrain::Mountain => MOUNTAIN,
        Terrain::Farmland => SOIL,
    }
}

#[inline]
fn hash2(x: u32, y: u32) -> u32 {
    let mut h = x.wrapping_mul(0x8DA6_B343) ^ y.wrapping_mul(0xD816_3841);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^ (h >> 15)
}

#[inline]
fn shade(c: Rgb, delta: i32) -> Rgb {
    c.map(|v| (i32::from(v) + delta).clamp(0, 255) as u8)
}

fn resource_pixel(r: Resource, amount: u8, px: u32, py: u32, th: u32) -> Option<Rgb> {
    // Small pixel motifs, nudged per tile so deposits do not look stamped.
    let (ox, oy) = (th % 3, (th >> 3) % 3);
    let (x, y) = (px.wrapping_sub(ox), py.wrapping_sub(oy));
    let hit = |pts: &[(u32, u32)]| pts.iter().any(|&(a, b)| a == x && b == y);
    match r {
        Resource::None => None,
        Resource::Stone => hit(&[(2, 3), (3, 3), (4, 4), (2, 4)]).then_some([188, 184, 178]),
        Resource::CopperOre => hit(&[(3, 3), (4, 3), (3, 4)]).then_some([214, 128, 66]),
        Resource::IronOre => hit(&[(3, 3), (4, 4), (4, 3)]).then_some([120, 72, 62]),
        Resource::Clay => hit(&[(2, 4), (3, 4), (4, 4)]).then_some([176, 104, 80]),
        // A picked-clean bush keeps its leaves until it regrows.
        Resource::Berries => hit(&[(2, 2), (4, 3), (3, 5)]).then_some(if amount > 0 {
            [206, 64, 92]
        } else {
            [78, 124, 66]
        }),
        // Furrow rows: bare soil, green shoots, then a ripe gold crop.
        Resource::Crop => (py % 3 == 1 && (1..7).contains(&px)).then_some(match amount {
            0 => [112, 82, 56],
            1..=3 => [120, 170, 80],
            _ => [214, 184, 92],
        }),
    }
}

/// Paint chunk (`cx`, `cy`) into `out` as RGBA8, `CHUNK_PX` square.
pub fn paint_chunk(world: &World, season: Season, cx: u32, cy: u32, out: &mut [u8]) {
    assert_eq!(out.len(), CHUNK_BYTES);
    let pal = palette(season);
    let (ww, wh) = (world.width(), world.height());
    let row_bytes = (CHUNK_PX * 4) as usize;

    for ty in 0..CHUNK_SIZE {
        for tx in 0..CHUNK_SIZE {
            let (wx, wy) = (cx * CHUNK_SIZE + tx, cy * CHUNK_SIZE + ty);
            let idx = world.idx(wx, wy);
            let t = world.terrain_at(idx);
            let e = i32::from(world.elevation_at(idx));
            let th = hash2(wx, wy);
            let water = t.is_water();

            // Hillshade, light from the north-west.
            let nw = i32::from(
                world.elevation_at(world.idx(wx.saturating_sub(1), wy.saturating_sub(1))),
            );
            let light = if water {
                0
            } else {
                ((e - nw) * 4).clamp(-28, 28)
            };

            let mut base = base_color(t, &pal);
            // Elevation is rank-equalized, so 255 is the top ~0.4% of tiles.
            if t == Terrain::Mountain && e == 255 {
                base = SNOW;
            }
            if matches!(t, Terrain::DeepWater | Terrain::ShallowWater) {
                base = shade(base, ((e - 100) / 4).clamp(-20, 2));
            }

            let land = |x: i64, y: i64| {
                x >= 0
                    && y >= 0
                    && x < i64::from(ww)
                    && y < i64::from(wh)
                    && !world.terrain(x as u32, y as u32).is_water()
            };
            let (x, y) = (i64::from(wx), i64::from(wy));
            let shore = if water {
                [
                    land(x, y - 1),
                    land(x + 1, y),
                    land(x, y + 1),
                    land(x - 1, y),
                ]
            } else {
                [false; 4]
            };
            let resource = world.resource_at(idx);
            let amount = world.amount_at(idx);
            let tree = pal.trees[(th >> 5) as usize % 3];
            let (canopy_x, canopy_y) = (3 + (th & 1) as i32, 3 + ((th >> 1) & 1) as i32);

            for py in 0..TILE_PX {
                for px in 0..TILE_PX {
                    let (gx, gy) = (wx * TILE_PX + px, wy * TILE_PX + py);
                    let n = hash2(gx, gy);
                    let dither = ((n & 7) as i32 - 3) * 2;
                    let mut c = shade(base, light + dither);

                    match t {
                        Terrain::Forest => {
                            // Round canopy with a top-left highlight and a
                            // soft shadow cast to the bottom-right.
                            let (dx, dy) = (px as i32 - canopy_x, py as i32 - canopy_y);
                            let d2 = dx * dx + dy * dy;
                            let (sx, sy) = (dx - 1, dy - 1);
                            if d2 <= 2 && dx <= 0 && dy <= 0 && d2 > 0 {
                                c = shade(pal.highlight, light + dither);
                            } else if d2 <= 6 {
                                c = shade(tree, light + dither);
                            } else if sx * sx + sy * sy <= 6 {
                                c = shade(c, -24);
                            }
                        }
                        Terrain::Grass if n.is_multiple_of(29) => c = shade(pal.grass, -22),
                        Terrain::Grass
                            if pal.flower_every > 0 && n.is_multiple_of(pal.flower_every) =>
                        {
                            c = pal.flower
                        }
                        Terrain::Sand if n.is_multiple_of(23) => c = shade(SAND, -18),
                        Terrain::DeepWater | Terrain::ShallowWater | Terrain::River
                            if n.is_multiple_of(53) =>
                        {
                            c = shade(c, 16)
                        }
                        _ => {}
                    }

                    let edge = (shore[0] && py == 0)
                        || (shore[1] && px == TILE_PX - 1)
                        || (shore[2] && py == TILE_PX - 1)
                        || (shore[3] && px == 0);
                    if edge {
                        c = FOAM;
                    }
                    if let Some(rc) = resource_pixel(resource, amount, px, py, th) {
                        c = rc;
                    }

                    let o = (ty * TILE_PX + py) as usize * row_bytes
                        + ((tx * TILE_PX + px) * 4) as usize;
                    out[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
                }
            }
        }
    }
}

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
pub fn paint_map(world: &World, season: Season, out: &mut [u8]) {
    for cy in 0..world.chunks_y() {
        for cx in 0..world.chunks_x() {
            paint_map_chunk(world, season, cx, cy, out);
        }
    }
}

/// Repaints one chunk's part of the map (after the world changed there).
pub fn paint_map_chunk(world: &World, season: Season, cx: u32, cy: u32, out: &mut [u8]) {
    let pal = palette(season);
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
            let mut base = base_color(t, &pal);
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
            // Woods: one canopy color per patch of a few tiles.
            let canopy = pal.trees[(hash2(wx / 3, wy / 3) >> 5) as usize % 3];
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
                        Terrain::Forest if corner => c = pal.grass,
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
    use super::*;
    use terrarium_core::SimConfig;
    use terrarium_core::worldgen::generate;

    fn world() -> World {
        generate(3, &SimConfig::embedded().unwrap().worldgen).unwrap()
    }

    #[test]
    fn paints_every_texel_opaque() {
        let w = world();
        let mut buf = vec![0u8; CHUNK_BYTES];
        paint_chunk(&w, Season::Summer, 2, 3, &mut buf);
        assert!(buf.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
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

    fn map_of(w: &World, season: Season) -> (Vec<u8>, u32) {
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
        // The old far view: every other texel of the terrain, i.e. what a
        // shrunk texture without mipmaps shows.
        let raw = speckle(&chunk, CHUNK_PX, CHUNK_PX, CHUNK_PX, 2);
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
    fn icon_has_transparent_corners_and_opaque_center() {
        let icon: [u8; 32 * 32 * 4] = icon_rgba(32);
        assert_eq!(icon[3], 0);
        let center = ((16 * 32 + 16) * 4) as usize;
        assert_eq!(icon[center + 3], 255);
    }
}
