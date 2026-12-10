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

    #[test]
    fn icon_has_transparent_corners_and_opaque_center() {
        let icon: [u8; 32 * 32 * 4] = icon_rgba(32);
        assert_eq!(icon[3], 0);
        let center = ((16 * 32 + 16) * 4) as usize;
        assert_eq!(icon[center + 3], 255);
    }
}
