//! The village's buildings and camp in the kit's style (W1c): outlined in
//! plum, lit from the top left, and sized against the villagers. A hut,
//! barn, or store stands on 2 x 2 tiles and rises well above a villager's
//! head; a well is one tile and about a villager's height. Sites under
//! construction show their frame.

use terrarium_core::camp::BuildingKind;
use terrarium_core::time::Season;
use terrarium_core::villager::Good;

use super::canvas::{Canvas, Rgb, hex};
use super::kit::O;

/// The top middle texel of a hut's chimney, where its smoke starts.
pub const HUT_CHIMNEY: (i32, i32) = (24, 0);
/// How many frames the campfire's flame cycles through.
pub const FIRE_FRAMES: usize = 4;
/// The tallest a stockpile grows.
pub const PILE_LEVELS: u32 = 3;

/// A baked building: `foot` is the texel (in `canvas`) under the middle of
/// its footprint's south edge, where it meets the ground.
pub struct BuildingArt {
    pub canvas: Canvas,
    pub foot: (i32, i32),
}

pub(super) const WALL: Rgb = hex(0xf2deb6);
pub(super) const WALL_SHADE: Rgb = hex(0xd9bf92);
pub(super) const WALL_LINE: Rgb = hex(0xe0c79c);
pub(super) const ROOF: [Rgb; 5] = [
    hex(0xf29478),
    hex(0xd9664e),
    hex(0xb44c44),
    hex(0x923a3c),
    hex(0x6e2c36),
];
const DOOR: [Rgb; 2] = [hex(0x4f9a94), hex(0x37706c)];
pub(super) const BRASS: Rgb = hex(0xf0c060);
pub(super) const GLASS: Rgb = hex(0x8fd0e8);
pub(super) const GLINT: Rgb = hex(0xd8f2fa);
const FRAME: Rgb = hex(0xe8d6b4);
pub(super) const STONE: [Rgb; 4] = [hex(0xc4bab0), hex(0xa49a90), hex(0x857a72), hex(0x6a5e5a)];
pub(super) const WOOD: [Rgb; 3] = [hex(0xc8935e), hex(0xa36d44), hex(0x7c4f34)];
const LEAF: Rgb = hex(0x5a9a52);
const PINK: Rgb = hex(0xf4a0b8);
const GOLD: Rgb = hex(0xf6c64a);
const RUST: Rgb = hex(0xe07a3a);
const BARN: [Rgb; 3] = [hex(0xd0604a), hex(0xae4a3c), hex(0x8a3834)];
const TRIM: Rgb = hex(0xe6d8c0);
const SLATE: [Rgb; 3] = [hex(0x8c7480), hex(0x6c5664), hex(0x54404e)];
const HAY: [Rgb; 2] = [hex(0xf2cf6c), hex(0xc99a3e)];
pub(super) const WATER: [Rgb; 2] = [hex(0x4f8cc8), hex(0x73b4dc)];
pub(super) const SNOW: Rgb = hex(0xf4f8fc);
pub(super) const SNOW_SHADE: Rgb = hex(0xd4e0ee);
const FLAME: [Rgb; 3] = [hex(0xe8552e), hex(0xf6a032), hex(0xffe08a)];
const BERRY: [Rgb; 3] = [hex(0xd8344e), hex(0xf2667a), hex(0x9a2440)];
const END_GRAIN: [Rgb; 2] = [hex(0xecc994), hex(0xc99a64)];

/// A plum line around every opaque shape that does not have one.
pub(super) fn outline(c: &mut Canvas) {
    let solid = |c: &Canvas, x: i32, y: i32| c.get(x, y).is_some_and(|p| p[3] > 0);
    let mut edge = Vec::new();
    for y in 0..c.h {
        for x in 0..c.w {
            if !solid(c, x, y)
                && (solid(c, x - 1, y)
                    || solid(c, x + 1, y)
                    || solid(c, x, y - 1)
                    || solid(c, x, y + 1))
            {
                edge.push((x, y));
            }
        }
    }
    for (x, y) in edge {
        c.put(x, y, O);
    }
}

pub(super) fn line(
    c: &mut Canvas,
    (x0, y0): (i32, i32),
    (x1, y1): (i32, i32),
    thick: i32,
    col: Rgb,
) {
    let n = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    for i in 0..=n {
        let x = x0 + (x1 - x0) * i / n;
        let y = y0 + (y1 - y0) * i / n;
        c.rect(x, y, thick, thick, col);
    }
}

/// A gable roof from row `top` to `bot`, `x0..x1` wide at the eaves and
/// `ridge` wide at the top, shingled in rows of 3 and lit on the left.
pub(super) fn gable(
    c: &mut Canvas,
    top: i32,
    bot: i32,
    x0: i32,
    x1: i32,
    ridge: i32,
    ramp: &[Rgb; 5],
) {
    let mid = (x0 + x1) as f32 / 2.0;
    for y in top..=bot {
        let k = (y - top) as f32 / (bot - top).max(1) as f32;
        let half = ridge as f32 / 2.0 + ((x1 - x0) as f32 / 2.0 - ridge as f32 / 2.0) * k;
        let (a, b) = ((mid - half).round() as i32, (mid + half).round() as i32 - 1);
        let row = (y - top) / 3;
        for x in a..=b {
            let u = (x - a) as f32 / (b - a).max(1) as f32;
            let right = u > 0.66;
            let mut col = if right { ramp[2] } else { ramp[1] };
            if (y - top) % 3 == 2 && (x + row * 2) % 4 != 0 {
                col = if right { ramp[3] } else { ramp[2] };
            }
            if (y - top) % 3 == 0 && u < 0.4 {
                col = ramp[0];
            }
            if y == top {
                col = ramp[0];
            }
            if y == bot {
                col = ramp[4];
            }
            c.put(x, y, col);
        }
    }
}

/// Snow on a roof: a cap over its top rows down to `cap`, three deep along
/// the slopes below that with a soft blue underside, and a few drips at
/// the eave on row `eave`.
pub(super) fn snow_on(c: &mut Canvas, roof: &[Rgb], cap: i32, eave: i32) {
    let color =
        |c: &Canvas, x: i32, y: i32| c.get(x, y).filter(|p| p[3] > 0).map(|p| [p[0], p[1], p[2]]);
    for x in 0..c.w {
        let mut depth = 0;
        for y in 0..=eave {
            match color(c, x, y) {
                Some(col) if col == O => {}
                Some(col) if roof.contains(&col) => {
                    if y <= cap || depth < 3 {
                        let under = y > cap && depth == 2;
                        c.put(x, y, if under { SNOW_SHADE } else { SNOW });
                        depth += 1;
                    } else {
                        break;
                    }
                }
                Some(_) => break,
                None => depth = 0,
            }
        }
        // Drips along the eave.
        if x % 5 == 2 && color(c, x, eave).is_some_and(|col| roof.contains(&col)) {
            c.put(x, eave, SNOW);
        }
    }
}

/// A window `w` x `h` with a cream frame, a cross, and a glint.
pub(super) fn window(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
    c.rect(x - 1, y - 1, w + 2, h + 2, O);
    c.rect(x, y, w, h, FRAME);
    c.rect(x + 1, y + 1, w - 2, h - 2, GLASS);
    c.rect(x + w / 2, y + 1, 1, h - 2, FRAME);
    c.rect(x + 1, y + h / 2, w - 2, 1, FRAME);
    c.put(x + 1, y + 1, GLINT);
}

/// A flower box under a window, dressed for the season.
pub(super) fn flower_box(c: &mut Canvas, x: i32, y: i32, w: i32, season: Season) {
    c.rect(x - 1, y, w + 2, 3, O);
    c.rect(x, y + 1, w, 1, WOOD[1]);
    for i in 0..w {
        let col = match season {
            Season::Winter => SNOW,
            Season::Autumn => {
                if i % 2 == 0 {
                    RUST
                } else {
                    WOOD[0]
                }
            }
            _ => {
                if i % 2 == 1 {
                    LEAF
                } else if i % 4 == 0 {
                    PINK
                } else {
                    GOLD
                }
            }
        };
        c.put(x + i, y - 1, col);
    }
}

fn hut(season: Season) -> BuildingArt {
    let mut c = Canvas::new(34, 44);
    // The chimney first, so the roof covers its foot.
    c.rect(22, 2, 5, 11, STONE[1]);
    c.rect(22, 2, 1, 11, STONE[0]);
    c.rect(26, 2, 1, 11, STONE[2]);
    c.rect(21, 1, 7, 2, STONE[2]);
    // Plank walls on a stone footing, shaded only at the far corner so the
    // front stays even about the door.
    c.rect(4, 24, 26, 18, WALL);
    c.rect(29, 24, 1, 18, WALL_SHADE);
    for y in [28, 32, 36] {
        c.rect(4, y, 25, 1, WALL_LINE);
        c.put(29, y, STONE[1]);
    }
    c.rect(4, 39, 26, 3, STONE[1]);
    c.rect(4, 39, 26, 1, STONE[0]);
    for x in [7, 10, 23, 26] {
        c.put(x, 40, STONE[3]);
    }
    gable(&mut c, 7, 25, 0, 34, 12, &ROOF);
    outline(&mut c);
    // Eaves cast a line on the wall; a round-topped door, a little ajar.
    c.rect(4, 26, 26, 1, WALL_SHADE);
    c.rect(13, 30, 8, 12, O);
    c.rect(14, 31, 6, 11, DOOR[0]);
    c.rect(19, 31, 1, 11, DOOR[1]);
    c.put(13, 30, WALL);
    c.put(20, 30, WALL);
    c.put(18, 36, BRASS);
    c.rect(14, 41, 6, 1, DOOR[1]);
    // Windows mirror each other across the door, a texel from it and from
    // the corners.
    window(&mut c, 6, 30, 5, 5);
    window(&mut c, 23, 30, 5, 5);
    flower_box(&mut c, 6, 36, 5, season);
    flower_box(&mut c, 23, 36, 5, season);
    if season == Season::Winter {
        snow_on(&mut c, &ROOF, 10, 25);
        c.rect(22, 1, 5, 1, SNOW);
    }
    BuildingArt {
        canvas: c,
        foot: (17, 42),
    }
}

fn barn(season: Season) -> BuildingArt {
    let mut c = Canvas::new(34, 42);
    // The gambrel front: red boards up into the gable.
    let half = |y: i32| -> i32 {
        if y < 5 {
            0
        } else if y < 12 {
            4 + (y - 5) * 8 / 7
        } else if y < 20 {
            12 + (y - 12) / 2
        } else {
            14
        }
    };
    for y in 5..40 {
        let h = half(y);
        for x in 17 - h..17 + h {
            let shade = x >= 17 + h - 4;
            let mut col = if shade { BARN[1] } else { BARN[0] };
            if (x - 3) % 3 == 0 {
                col = if shade { BARN[2] } else { BARN[1] };
            }
            c.put(x, y, col);
        }
    }
    // The roof's edge: two slate rows along the slopes.
    for y in 4..21 {
        let h = half(y).max(2);
        for d in 0..3 {
            let col = if d == 0 {
                SLATE[0]
            } else {
                SLATE[1 + (d as usize - 1).min(1)]
            };
            c.put(17 - h - 1 + d, y, col);
            c.put(17 + h - d, y, if d == 0 { SLATE[1] } else { SLATE[2] });
        }
    }
    c.rect(15, 3, 4, 2, SLATE[0]);
    outline(&mut c);
    // Trim: corners, sill, and the big braced door.
    c.rect(3, 20, 1, 20, TRIM);
    c.rect(30, 20, 1, 20, TRIM);
    c.rect(3, 39, 28, 1, TRIM);
    c.rect(10, 26, 14, 14, O);
    c.rect(11, 27, 12, 13, BARN[2]);
    c.rect(11, 27, 12, 1, TRIM);
    c.rect(11, 27, 1, 13, TRIM);
    c.rect(22, 27, 1, 13, TRIM);
    c.rect(16, 27, 1, 13, TRIM);
    line(&mut c, (11, 27), (16, 39), 1, TRIM);
    line(&mut c, (16, 27), (11, 39), 1, TRIM);
    line(&mut c, (17, 27), (22, 39), 1, TRIM);
    line(&mut c, (22, 27), (17, 39), 1, TRIM);
    // The hay loft.
    c.rect(13, 10, 8, 7, O);
    c.rect(14, 11, 6, 5, HAY[0]);
    c.rect(14, 14, 6, 2, HAY[1]);
    c.rect(14, 11, 6, 1, TRIM);
    if season == Season::Winter {
        snow_on(&mut c, &SLATE, 6, 20);
    }
    BuildingArt {
        canvas: c,
        foot: (17, 40),
    }
}

fn store(season: Season) -> BuildingArt {
    let mut c = Canvas::new(34, 40);
    // Stone below, in courses with staggered joints.
    c.rect(4, 23, 26, 15, STONE[1]);
    for y in 23..38 {
        let course = (y - 23) / 4;
        for x in 4..30 {
            let joint = (y - 23) % 4 == 3 || (x + course * 3) % 7 == 0;
            // Joints, darker still on the shaded side.
            let shaded = x >= 25;
            let col = if joint {
                STONE[2 + usize::from(shaded)]
            } else if shaded {
                STONE[2]
            } else if (y - 23) % 4 == 0 {
                STONE[0]
            } else {
                STONE[1]
            };
            c.put(x, y, col);
        }
    }
    // Timber above.
    c.rect(4, 17, 26, 6, WOOD[1]);
    c.rect(4, 17, 26, 1, WOOD[0]);
    c.rect(4, 22, 26, 1, WOOD[2]);
    for x in (6..30).step_by(4) {
        c.rect(x, 18, 1, 4, WOOD[2]);
    }
    // A low plank roof.
    let planks = [WOOD[0], WOOD[1], WOOD[2], hex(0x5e3a2a), hex(0x4a2e26)];
    gable(&mut c, 6, 18, 0, 34, 14, &planks);
    // Crates and a barrel by the door.
    c.rect(3, 31, 7, 7, WOOD[0]);
    c.rect(3, 31, 7, 1, WOOD[1]);
    line(&mut c, (3, 31), (9, 37), 1, WOOD[2]);
    c.rect(25, 31, 6, 7, WOOD[1]);
    c.rect(25, 33, 6, 1, STONE[3]);
    c.rect(25, 36, 6, 1, STONE[3]);
    outline(&mut c);
    // A wide door with iron bands.
    c.rect(12, 25, 10, 13, O);
    c.rect(13, 26, 8, 12, WOOD[2]);
    c.rect(13, 29, 8, 1, STONE[3]);
    c.rect(13, 34, 8, 1, STONE[3]);
    c.rect(17, 26, 1, 12, O);
    if season == Season::Winter {
        snow_on(&mut c, &planks, 9, 18);
    }
    BuildingArt {
        canvas: c,
        foot: (17, 38),
    }
}

fn well(_season: Season) -> BuildingArt {
    let mut c = Canvas::new(18, 26);
    // Posts and a little roof.
    c.rect(3, 6, 2, 12, WOOD[1]);
    c.rect(13, 6, 2, 12, WOOD[2]);
    c.rect(3, 9, 12, 1, WOOD[2]);
    gable(&mut c, 1, 6, 0, 18, 6, &ROOF);
    // The bucket on its rope.
    c.rect(8, 10, 1, 3, WOOD[2]);
    c.rect(7, 13, 3, 3, WOOD[0]);
    // A round stone rim with water inside.
    for y in 15..24 {
        let half = if y < 17 { 6 } else { 7 };
        for x in 9 - half..9 + half {
            let course = (y - 15) / 3;
            let joint = (y - 15) % 3 == 2 || (x + course * 2) % 5 == 0;
            let shaded = x >= 9 + half - 3;
            let col = if joint {
                STONE[2 + usize::from(shaded)]
            } else if shaded {
                STONE[2]
            } else {
                STONE[1]
            };
            c.put(x, y, col);
        }
    }
    c.rect(5, 16, 8, 1, WATER[0]);
    c.rect(6, 16, 3, 1, WATER[1]);
    c.rect(3, 15, 12, 1, STONE[0]);
    outline(&mut c);
    BuildingArt {
        canvas: c,
        foot: (9, 24),
    }
}

/// The frame of a site: footing stones, posts, a beam, rafters, and a
/// stack of planks, in the size of the building it will be.
fn site(kind: BuildingKind) -> BuildingArt {
    let built = bake_built(kind, Season::Summer);
    let (w, h, (fx, fy)) = (built.canvas.w, built.canvas.h, built.foot);
    let mut c = Canvas::new(w, h);
    if kind == BuildingKind::Well {
        for y in fy - 5..fy {
            c.rect(2, y, 14, 1, if y % 2 == 0 { STONE[1] } else { STONE[2] });
        }
        c.rect(3, fy - 14, 2, 9, WOOD[1]);
        c.rect(10, fy - 3, 6, 2, WOOD[0]);
    } else {
        let (x0, x1) = (4, w - 4);
        let top = fy - 20;
        c.rect(x0, fy - 3, x1 - x0, 3, STONE[1]);
        c.rect(x0, fy - 3, x1 - x0, 1, STONE[0]);
        for x in [x0, (x0 + x1) / 2 - 1, x1 - 2] {
            c.rect(x, top, 2, fy - 3 - top, WOOD[1]);
            c.put(x, top, WOOD[0]);
        }
        c.rect(x0, top, x1 - x0, 2, WOOD[0]);
        let peak = ((x0 + x1) / 2, top - 12);
        line(&mut c, (x0, top), peak, 2, WOOD[1]);
        line(&mut c, (x1 - 2, top), peak, 2, WOOD[2]);
        line(
            &mut c,
            (x0 + 2, fy - 4),
            ((x0 + x1) / 2 - 1, top + 2),
            1,
            WOOD[2],
        );
        for k in 0..3 {
            c.rect(x1 - 7 + k, fy - 5 - 2 * k, 9 - k, 2, WOOD[k as usize % 2]);
        }
    }
    outline(&mut c);
    BuildingArt {
        canvas: c,
        foot: (fx, fy),
    }
}

fn bake_built(kind: BuildingKind, season: Season) -> BuildingArt {
    match kind {
        BuildingKind::Hut => hut(season),
        BuildingKind::Farm => barn(season),
        BuildingKind::Storehouse => store(season),
        BuildingKind::Well => well(season),
    }
}

/// `kind` in `season`, finished (`built`) or as a site with its frame up.
pub fn bake(kind: BuildingKind, season: Season, built: bool) -> BuildingArt {
    if built {
        bake_built(kind, season)
    } else {
        site(kind)
    }
}

/// The campfire (stone ring, crossed logs, flame) at flame frame `frame`.
/// Its foot is the middle of its bottom row.
pub fn bake_campfire(frame: usize) -> Canvas {
    let mut c = Canvas::new(18, 16);
    // Crossed logs.
    line(&mut c, (4, 13), (12, 9), 2, WOOD[1]);
    line(&mut c, (4, 9), (12, 13), 2, WOOD[2]);
    c.rect(4, 9, 2, 2, END_GRAIN[0]);
    c.rect(12, 9, 2, 2, END_GRAIN[1]);
    // The flame: taller and leaning a little, frame by frame.
    let (tall, lean) = [(7, 0), (9, 1), (6, -1), (8, 0)][frame % FIRE_FRAMES];
    for k in 0..tall {
        let half = ((tall - k) as f32 * 0.45).ceil() as i32;
        let x = 9 + if k > tall / 2 { lean } else { 0 };
        let y = 12 - k;
        c.rect(x - half, y, 2 * half, 1, FLAME[0]);
        if half > 1 {
            c.rect(x - half + 1, y, 2 * half - 2, 1, FLAME[1]);
        }
        if half > 2 && k < tall - 2 {
            c.rect(x - 1, y, 2, 1, FLAME[2]);
        }
    }
    // The stone ring in front.
    for (x, y) in [(1, 12), (4, 14), (8, 14), (12, 14), (15, 12)] {
        c.rect(x, y, 3, 2, STONE[1]);
        c.put(x, y, STONE[0]);
    }
    outline(&mut c);
    c
}

/// A stockpile of `good`, `level` 0 (empty) to `PILE_LEVELS` high.
pub fn bake_pile(good: Good, level: u32) -> Canvas {
    let mut c = Canvas::new(16, 16);
    let level = level.min(PILE_LEVELS) as i32;
    if level == 0 {
        return c;
    }
    match good {
        Good::Food => {
            // A woven basket heaped with berries.
            let r = 2 + level;
            for dy in -r..=0 {
                for dx in -r - 1..=r + 1 {
                    if dx * dx + dy * dy * 3 <= (r + 1) * (r + 1) {
                        let col = if (dx + dy).rem_euclid(3) == 0 {
                            BERRY[2]
                        } else if dx < 0 && dy < -r / 2 {
                            BERRY[1]
                        } else {
                            BERRY[0]
                        };
                        c.put(8 + dx, 10 + dy, col);
                    }
                }
            }
            c.rect(3, 10, 10, 4, WOOD[0]);
            for x in (3..13).step_by(2) {
                c.rect(x, 11, 1, 3, WOOD[1]);
            }
            c.rect(3, 10, 10, 1, WOOD[2]);
        }
        Good::Wood => {
            // Logs stacked end-on: 2, then 3 and 2, then 3, 2, and 1.
            let rows: &[i32] = match level {
                1 => &[2],
                2 => &[3, 2],
                _ => &[3, 2, 1],
            };
            for (row, &n) in rows.iter().enumerate() {
                let y = 11 - row as i32 * 4;
                let x0 = 8 - n * 2;
                for i in 0..n {
                    let x = x0 + i * 4;
                    c.rect(x, y, 4, 4, END_GRAIN[0]);
                    c.rect(x + 1, y + 1, 2, 2, END_GRAIN[1]);
                    c.put(x, y, WOOD[1]);
                    c.put(x + 3, y + 3, WOOD[2]);
                }
            }
        }
        Good::Stone => {
            let rows: &[i32] = match level {
                1 => &[2],
                2 => &[3, 1],
                _ => &[3, 2, 1],
            };
            for (row, &n) in rows.iter().enumerate() {
                let y = 12 - row as i32 * 3;
                let x0 = 8 - n * 2;
                for i in 0..n {
                    let x = x0 + i * 4;
                    c.rect(x, y, 4, 3, STONE[1]);
                    c.rect(x, y, 2, 1, STONE[0]);
                    c.rect(x + 3, y + 1, 1, 2, STONE[2]);
                }
            }
        }
    }
    outline(&mut c);
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::book::HEIGHT;
    use crate::art::canvas::{Rgb, luma};
    use crate::art::kit::{O, TILE};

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

    fn pixels(c: &Canvas) -> Vec<Rgb> {
        (0..c.h)
            .flat_map(|y| (0..c.w).map(move |x| (x, y)))
            .filter_map(|(x, y)| c.get(x, y).filter(|p| p[3] > 0).map(|p| [p[0], p[1], p[2]]))
            .collect()
    }

    /// (left, top, width, height) of the opaque texels.
    fn bounds(c: &Canvas) -> (i32, i32, i32, i32) {
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for y in 0..c.h {
            for x in 0..c.w {
                if c.get(x, y).is_some_and(|p| p[3] > 0) {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                }
            }
        }
        assert!(x0 <= x1, "an empty sprite");
        (x0, y0, x1 - x0 + 1, y1 - y0 + 1)
    }

    #[test]
    fn a_hut_front_is_symmetric_about_its_door() {
        // The door stands in the middle of the front and the windows mirror
        // each other across it, both on the lit wall. A window a texel out
        // of step, or one sitting on a shaded band, reads as a crooked house.
        for season in SEASONS {
            let art = bake(BuildingKind::Hut, season, true);
            let (c, fx) = (&art.canvas, art.foot.0);
            let is = |x: i32, y: i32, cols: &[Rgb]| {
                c.get(x, y)
                    .is_some_and(|p| p[3] > 0 && cols.contains(&[p[0], p[1], p[2]]))
            };
            let window = [GLASS, FRAME, GLINT];
            let (mut d0, mut d1, mut panes) = (i32::MAX, i32::MIN, 0);
            let (mut w0, mut w1) = (i32::MAX, i32::MIN);
            for y in 0..c.h {
                for x in 0..c.w {
                    if is(x, y, &DOOR) {
                        (d0, d1) = (d0.min(x), d1.max(x));
                    }
                    if is(x, y, &window) {
                        panes += 1;
                        (w0, w1) = (w0.min(y), w1.max(y));
                        let m = 2 * fx - 1 - x;
                        assert!(
                            is(m, y, &window),
                            "{season:?}: the window texel at ({x}, {y}) has no mirror at ({m}, {y})"
                        );
                    }
                }
            }
            assert!(panes > 0, "{season:?}: a hut with no windows");
            assert_eq!(
                d0 + d1 + 1,
                2 * fx,
                "{season:?}: the door spans {d0}..={d1}, off the middle at {fx}"
            );
            let shade = (w0..=w1)
                .map(|y| (0..c.w).filter(|&x| is(x, y, &[WALL_SHADE])).count())
                .max()
                .unwrap_or(0);
            assert!(
                shade <= 1,
                "{season:?}: the shaded side of the wall is {shade} texels wide beside the windows"
            );
        }
    }

    #[test]
    fn every_building_bakes_outlined_in_every_season_and_stage() {
        for kind in KINDS {
            for season in SEASONS {
                for built in [true, false] {
                    let a = bake(kind, season, built);
                    let px = pixels(&a.canvas);
                    assert!(!px.is_empty(), "{kind:?} {season:?} {built}");
                    assert!(px.iter().all(|&c| c != [0, 0, 0]), "pure black");
                    assert!(
                        px.contains(&O),
                        "{kind:?} {season:?} {built}: no plum outline"
                    );
                    let (x, y, w, h) = bounds(&a.canvas);
                    assert!(
                        (x..x + w).contains(&a.foot.0)
                            && (y + h - 3..=y + h + 1).contains(&a.foot.1),
                        "{kind:?}: the foot {:?} is not under the sprite",
                        a.foot
                    );
                }
            }
        }
    }

    #[test]
    fn houses_are_two_tiles_wide_and_taller_than_a_villager() {
        for kind in [
            BuildingKind::Hut,
            BuildingKind::Farm,
            BuildingKind::Storehouse,
        ] {
            let a = bake(kind, Season::Summer, true);
            let (x, _, w, h) = bounds(&a.canvas);
            assert!(
                (2 * TILE - 4..=2 * TILE + 4).contains(&w),
                "{kind:?} is {w} wide"
            );
            assert!(h >= HEIGHT + 8, "{kind:?} is only {h} tall");
            let mid = x + w / 2;
            assert!((mid - a.foot.0).abs() <= 2, "{kind:?}: foot off center");
        }
        let well = bake(BuildingKind::Well, Season::Summer, true);
        let (_, _, w, h) = bounds(&well.canvas);
        assert!((TILE - 4..=TILE + 4).contains(&w), "the well is {w} wide");
        assert!(
            (HEIGHT - 4..=HEIGHT + 10).contains(&h),
            "the well is {h} tall"
        );
    }

    #[test]
    fn winter_roofs_hold_snow() {
        for kind in [
            BuildingKind::Hut,
            BuildingKind::Farm,
            BuildingKind::Storehouse,
        ] {
            let snow = |s: Season| {
                let a = bake(kind, s, true);
                let (_, y, _, h) = bounds(&a.canvas);
                (0..a.canvas.w)
                    .flat_map(|x| (y..y + h / 2).map(move |y| (x, y)))
                    .filter(|&(x, y)| a.canvas.get(x, y).is_some_and(|p| p[3] > 0))
                    .filter(|&(x, y)| luma(a.canvas.rgb(x, y)) > 225.0)
                    .count()
            };
            assert!(snow(Season::Winter) >= 12, "{kind:?}: no snow on the roof");
            assert!(snow(Season::Summer) < 4, "{kind:?}: snow in summer");
        }
    }

    #[test]
    fn a_site_shows_its_frame_until_it_is_built() {
        for kind in KINDS {
            let n = |built| pixels(&bake(kind, Season::Summer, built).canvas).len();
            let (site, done) = (n(false), n(true));
            assert!(
                site * 10 < done * 8 && site * 5 > done,
                "{kind:?}: site {site} vs built {done}"
            );
        }
    }

    #[test]
    fn the_fire_flickers_and_piles_grow() {
        let frames: Vec<Vec<Rgb>> = (0..FIRE_FRAMES)
            .map(|f| pixels(&bake_campfire(f)))
            .collect();
        assert!(frames.iter().all(|f| f.contains(&O)), "an unoutlined fire");
        assert!(
            frames.windows(2).any(|p| p[0] != p[1]),
            "the flame stands still"
        );
        let fire = bake_campfire(0);
        let (_, _, w, h) = bounds(&fire);
        assert!(
            w >= TILE - 4 && h >= TILE / 2,
            "a {w} x {h} fire is too small"
        );
        for good in [Good::Food, Good::Wood, Good::Stone] {
            assert!(
                pixels(&bake_pile(good, 0)).is_empty(),
                "{good:?}: an empty pile shows"
            );
            let sizes: Vec<usize> = (1..=PILE_LEVELS)
                .map(|l| pixels(&bake_pile(good, l)).len())
                .collect();
            assert!(sizes.windows(2).all(|p| p[0] < p[1]), "{good:?}: {sizes:?}");
            assert!(
                pixels(&bake_pile(good, 1)).contains(&O),
                "{good:?}: no outline"
            );
        }
    }
}
