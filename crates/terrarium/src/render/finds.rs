//! What the player earns by hand, on screen: the day's finds, its treasure,
//! and what is planted. How each looks, the white glint on whatever is ready
//! to take, and what a click does.

use macroquad::prelude::*;
use terrarium_core::finds::{FindKind, KINDS};
use terrarium_core::{SimConfig, SimState};

use crate::art::canvas::{Canvas, Rgb, hex};
use crate::art::kit::{O, Stage};
use crate::camera::Camera;
use crate::render::lod::{self, Tier};
use crate::render::paint::{Stand, TILE_PX};

/// How something to find looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Find(FindKind),
    /// The buried treasure after so many digs.
    Mound(u8),
    /// Dug out, with room to plant.
    Hole,
    /// Planted Sprigs, from a shoot (0) to ripe (3).
    Plant(u8),
}

/// Planted Sprigs grow through three stages, then are ripe.
const RIPE: u8 = 3;
/// Digs that each have a picture of their own (the rest look like the last).
const MOUNDS: u8 = 5;

/// Every look, in atlas order.
fn looks() -> Vec<Look> {
    let mut all: Vec<Look> = KINDS.into_iter().map(Look::Find).collect();
    all.extend((0..MOUNDS).map(Look::Mound));
    all.push(Look::Hole);
    all.extend((0..=RIPE).map(Look::Plant));
    all
}

/// Something to draw: its tile, how it looks, and whether it glints because
/// it can be taken now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    pub tile: u32,
    pub look: Look,
    pub ready: bool,
}

/// Everything there is to see.
pub fn marks(sim: &SimState, cfg: &SimConfig) -> Vec<Mark> {
    let mut out: Vec<Mark> = sim
        .finds
        .items()
        .iter()
        .map(|f| Mark {
            tile: f.tile,
            look: Look::Find(f.kind),
            ready: true,
        })
        .collect();
    if let Some(t) = sim.finds.treasure() {
        let open = sim.hole_open(cfg);
        out.push(Mark {
            tile: t.tile,
            look: if open {
                Look::Hole
            } else {
                Look::Mound(t.dug.min(MOUNDS - 1))
            },
            ready: !open,
        });
    }
    for p in sim.finds.plantings() {
        let left = sim.days_to_ripe(p, cfg);
        out.push(Mark {
            tile: p.tile,
            look: Look::Plant(stage(left, cfg.finds.planting.days)),
            ready: left == 0,
        });
    }
    out
}

/// Saplings are only scenery: none is drawn on top of something to find.
pub fn clear_saplings(stands: &mut Vec<Stand>, marks: &[Mark]) {
    stands.retain(|s| s.stage != Stage::Sapling || !marks.iter().any(|m| m.tile == s.tile));
}

/// How far a planting with `left` of `days` to go has grown.
fn stage(left: u32, days: u32) -> u8 {
    if left == 0 {
        return RIPE;
    }
    let grown = days.saturating_sub(left) * u32::from(RIPE) / days.max(1);
    grown.min(u32::from(RIPE) - 1) as u8
}

/// The middle of `tile`, in tiles.
fn center(tile: u32, w: u32) -> Vec2 {
    vec2((tile % w) as f32 + 0.5, (tile / w) as f32 + 0.5)
}

/// What a click landed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Find(u32),
    Treasure,
    Hole,
    Plant(u32),
}

/// The nearest thing to find within `radius` tiles of `at`.
pub fn pick(sim: &SimState, cfg: &SimConfig, at: Vec2, radius: f32) -> Option<Target> {
    let w = sim.world.width();
    let (_, m) = marks(sim, cfg)
        .into_iter()
        .map(|m| (center(m.tile, w).distance_squared(at), m))
        .filter(|&(d, _)| d <= radius * radius)
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.tile.cmp(&b.1.tile)))?;
    Some(match m.look {
        Look::Find(_) => Target::Find(m.tile),
        Look::Mound(_) => Target::Treasure,
        Look::Hole => Target::Hole,
        Look::Plant(_) => Target::Plant(m.tile),
    })
}

/// How near a click has to be, in tiles: on the thing up close, and eight
/// screen pixels from far away.
pub fn reach(scale: f32) -> f32 {
    (8.0 / scale).max(0.6)
}

/// Take, dig, or look at `target`. Returns what to tell the player; nothing
/// for an open hole, which asks first (`hole_lines`).
pub fn act(sim: &mut SimState, cfg: &SimConfig, target: Target) -> Option<String> {
    let name = &cfg.economy.name;
    match target {
        Target::Find(tile) => {
            let favorite = sim.finds.favorite();
            let (kind, paid) = sim.pick_find(tile, cfg)?;
            let what = &cfg.finds.def(kind).name;
            Some(if favorite == Some(kind) {
                format!("{what}: {paid} {name}, today's favorite")
            } else {
                format!("{what}: {paid} {name}")
            })
        }
        Target::Treasure => {
            let paid = sim.dig(cfg)?;
            Some(if sim.hole_open(cfg) {
                format!("The last of the treasure: {paid} {name}")
            } else {
                format!("You dig up {paid} {name}. There is more")
            })
        }
        Target::Hole => None,
        Target::Plant(tile) => {
            if let Some(got) = sim.gather(tile, cfg) {
                return Some(format!("You gather {got} {name}"));
            }
            let p = sim.finds.plantings().iter().find(|p| p.tile == tile)?;
            Some(match sim.days_to_ripe(p, cfg) {
                1 => format!("Planted {name}: ready tomorrow"),
                n => format!("Planted {name}: ready in {n} days"),
            })
        }
    }
}

/// What the panel over an open hole says.
pub fn hole_lines(cfg: &SimConfig) -> Vec<String> {
    let (p, name) = (cfg.finds.planting, &cfg.economy.name);
    vec![
        "An empty hole".into(),
        "Just right for planting.".into(),
        format!("Plant {} {name} here?", p.cost),
        format!("In {} days they give back {}.", p.days, p.gives),
        "They wait for you, however long you take.".into(),
    ]
}

/// What planting in the open hole comes to say.
pub fn plant(sim: &mut SimState, cfg: &SimConfig) -> String {
    let (p, name) = (cfg.finds.planting, &cfg.economy.name);
    if !sim.hole_open(cfg) {
        "The hole has closed".into()
    } else if sim.plant(cfg) {
        format!("You plant {} {name}", p.cost)
    } else {
        format!("Not enough {name}")
    }
}

/// Rows of characters, '.' clear, `o` the dark outline, the rest by `pal`.
fn grid(rows: &[&str], pal: &[(char, u32)]) -> Canvas {
    let w = rows.iter().map(|r| r.len()).max().unwrap_or(1) as i32;
    let mut c = Canvas::new(w, rows.len() as i32);
    for (y, row) in rows.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            let col: Option<Rgb> = match ch {
                'o' => Some(O),
                _ => pal.iter().find(|(k, _)| *k == ch).map(|&(_, v)| hex(v)),
            };
            if let Some(col) = col {
                c.put(x as i32, y as i32, col);
            }
        }
    }
    c
}

/// Loose earth: lit, plain, shaded, and the dark of the hole; Sprigs in it.
const EARTH: [(char, u32); 6] = [
    ('e', 0xc99a6b),
    ('E', 0xa9774d),
    ('D', 0x7f5638),
    ('h', 0x55382c),
    ('l', 0x9edb6b),
    ('d', 0x5ca352),
];

/// The picture of `look`, 16 pixels to a tile.
#[rustfmt::skip]
fn art(look: Look) -> Canvas {
    match look {
        Look::Find(kind) => find_art(kind),
        Look::Mound(0) => grid(&[
            "....oooo....",
            "..ooeeEEoo..",
            ".oeeEEeEEEo.",
            "oeEEeEEEEEEo",
            "oEEEEEEeEEDo",
            ".oDEEEDDDDo.",
            "..oooooooo..",
        ], &EARTH),
        Look::Mound(1) => grid(&[
            "....o..o....",
            "..ooeooeoo..",
            ".oeeEhhEEEo.",
            "oeEEEhhEEEEo",
            "oEEEEEEeEEDo",
            ".oDEEEDDDDo.",
            "..oooooooo..",
        ], &EARTH),
        Look::Mound(2) => grid(&[
            "...o....o...",
            "..oeo..oeo..",
            ".oeEhoohEEo.",
            "oeEEhlhhEEEo",
            "oEEEEhhEEEDo",
            ".oDEEEDDDDo.",
            "..oooooooo..",
        ], &EARTH),
        Look::Mound(3) => grid(&[
            "..ooo..ooo..",
            ".oeeooooEEo.",
            "oeEhhlhhhEEo",
            "oeEhldhlhEEo",
            "oEEEhhhhEEDo",
            ".oDEEEDDDDo.",
            "..oooooooo..",
        ], &EARTH),
        Look::Mound(_) => grid(&[
            "..oooooooo..",
            ".oeehlhheEo.",
            "oeEhldhlhEEo",
            "oeEhhlhldhEo",
            "oEEEhhhhhEDo",
            ".oDEEEDDDDo.",
            "..oooooooo..",
        ], &EARTH),
        Look::Hole => grid(&[
            "..oooooooo..",
            ".oeeeeEEEEo.",
            "oeEoooooohEo",
            "oeohhhhhhoEo",
            "oEohhhhhhoDo",
            ".oEooooooDo.",
            "..oooooooo..",
        ], &EARTH),
        Look::Plant(0) => grid(&[
            "....oo....",
            "...ollo...",
            "...oldo...",
            "..oodooo..",
            ".oeEdEEEo.",
            "oeEEEEEEDo",
            ".oDDDDDDo.",
            "..oooooo..",
        ], &EARTH),
        Look::Plant(1) => grid(&[
            "..oo..oo..",
            ".olloollo.",
            ".oldoodlo.",
            "..oddddo..",
            "...oddo...",
            "..oodooo..",
            ".oeEdEEEo.",
            "oeEEEEEEDo",
            ".oDDDDDDo.",
            "..oooooo..",
        ], &EARTH),
        Look::Plant(2) => grid(&[
            "....oo....",
            "...ollo...",
            ".ooolldoo.",
            "ollooddllo",
            "olldodlldo",
            ".oddddddo.",
            "..ooddoo..",
            "...oddo...",
            "..oodooo..",
            ".oeEdEEEo.",
            "oeEEEEEEDo",
            ".oDDDDDDo.",
            "..oooooo..",
        ], &EARTH),
        Look::Plant(_) => {
            let mut pal = EARTH.to_vec();
            pal.extend([('y', 0xffd85a), ('Y', 0xf0a83a)]);
            grid(&[
                "....oooo....",
                "...oyyYlo...",
                "..oloyYolo..",
                ".oyyolloyyo.",
                "olyYldlldYYo",
                "ollldoyylddo",
                ".olddoyYddo.",
                "..oooddooo..",
                "....oddo....",
                "...oodooo...",
                "..oeEdEEEo..",
                ".oeEEEEEEDo.",
                "..oDDDDDDo..",
                "...oooooo...",
            ], &pal)
        }
    }
}

#[rustfmt::skip]
fn find_art(kind: FindKind) -> Canvas {
    match kind {
        FindKind::Shell => grid(&[
            "..ooooo..",
            ".opwpwpo.",
            "opwpwpwpo",
            "oPwPwPwPo",
            ".oPwPwPo.",
            "..oPPPo..",
            "...ooo...",
        ], &[('p', 0xffa9b8), ('P', 0xee7f96), ('w', 0xfff0ea)]),
        FindKind::SeaGlass => grid(&[
            "..oooo..",
            ".ogwggo.",
            "ogwgggGo",
            "oggggGGo",
            ".ogggGo.",
            "..ogGo..",
            "...oo...",
        ], &[('g', 0x4fd0c0), ('G', 0x2a9c98), ('w', 0xd8fff6)]),
        FindKind::Pearl => grid(&[
            "...ooo...",
            "..owwpo..",
            ".oowppoo.",
            "osoooooSo",
            "osSsSsSSo",
            ".osSsSSo.",
            "..ooooo..",
        ], &[('w', 0xffffff), ('p', 0xd9d4f0), ('s', 0xb8a5d8), ('S', 0x8d78b8)]),
        FindKind::Button => grid(&[
            "..oooo..",
            ".orrrRo.",
            "oroRRoRo",
            "orRRRRRo",
            "oroRRoRo",
            ".oRRRRo.",
            "..oooo..",
        ], &[('r', 0xff6b5e), ('R', 0xd63f48)]),
        FindKind::Clover => grid(&[
            ".oo.oo.",
            "oggoggo",
            "oggwgGo",
            ".owywo.",
            "oggwgGo",
            "ogGogGo",
            ".oogoo.",
            "...oGo.",
            "....o..",
        ], &[('g', 0x2fa65a), ('G', 0x1c7a45), ('w', 0xb6f0a8), ('y', 0xf4ffd0)]),
        FindKind::OldCoin => grid(&[
            "..oooo..",
            ".owwsso.",
            "owsSSsso",
            "owSwsSso",
            "osSssSSo",
            ".ossSSo.",
            "..oooo..",
        ], &[('w', 0xffffff), ('s', 0xcfd8e2), ('S', 0x8f9db0)]),
        FindKind::Pinecone => grid(&[
            "...o...",
            "..obo..",
            ".obBbo.",
            "obBbBbo",
            "oBbBbBo",
            "obBbBbo",
            ".oBbBo.",
            "..ooo..",
        ], &[('b', 0xc98a55), ('B', 0x83512f)]),
        FindKind::Feather => grid(&[
            "......oo.",
            "....oobbo",
            "...obbwbo",
            "..obbwbo.",
            ".obbwbBo.",
            ".obwbBo..",
            ".owBBo...",
            "owooo....",
            ".o.......",
        ], &[('b', 0x4aa8f0), ('B', 0x2b6fc4), ('w', 0xe6f6ff)]),
        FindKind::Amber => grid(&[
            "...oo...",
            "..oaao..",
            ".oawaAo.",
            "oawaaaAo",
            "oaaaoaAo",
            "oaaaaAAo",
            ".oaAAAo.",
            "..oooo..",
        ], &[('a', 0xffb13b), ('A', 0xd9781e), ('w', 0xfff0b8)]),
        FindKind::Pebble => grid(&[
            "..ooooo..",
            ".ollllLo.",
            "olwwwwwLo",
            "ollllLLLo",
            ".olLLLLo.",
            "..ooooo..",
        ], &[('l', 0x8fb0cc), ('L', 0x5f7f9f), ('w', 0xf2f7fb)]),
        FindKind::Quartz => grid(&[
            "...oo....",
            "..owlo...",
            "..owlooo.",
            ".oowlowlo",
            "owowlowLo",
            "olLowLlLo",
            "olLwlLLLo",
            ".ooooooo.",
        ], &[('w', 0xffffff), ('l', 0xf0c4ee), ('L', 0xc588cf)]),
        FindKind::Geode => grid(&[
            "..ooooo..",
            ".ogggggo.",
            "ogvvVvvgo",
            "ogvwVVvGo",
            "ogvVVwvGo",
            "oGvvVvvGo",
            ".oGGGGGo.",
            "..ooooo..",
        ], &[('g', 0x9c9aa6), ('G', 0x6b6878), ('v', 0xb06be0), ('V', 0x6f35ad), ('w', 0xf6dcff)]),
    }
}

/// The glint at `t` for whatever lies on `tile`: 0 none, 1 full. Each has
/// its own beat, and it never goes out altogether.
fn glint(tile: u32, t: f64) -> f32 {
    let beat = f64::from(tile.wrapping_mul(0x9e37_79b1) >> 16) / 65_536.0;
    let wave = ((t * 0.45 + beat) * std::f64::consts::TAU).sin() as f32;
    0.45 + 0.55 * wave.max(0.0).powi(2)
}

/// The glint's arms in screen pixels: the same at every zoom.
const GLINT_PX: f32 = 5.0;

/// The finds' pictures in one texture.
#[derive(Default)]
pub struct FindSprites {
    atlas: Option<Texture2D>,
    /// Per look, in `looks()` order: left edge and size.
    at: Vec<(Look, f32, Vec2)>,
}

impl FindSprites {
    fn prepare(&mut self) {
        if self.atlas.is_some() {
            return;
        }
        let arts: Vec<_> = looks().into_iter().map(|l| (l, art(l))).collect();
        let w: i32 = arts.iter().map(|(_, a)| a.w + 1).sum();
        let h = arts.iter().map(|(_, a)| a.h).max().unwrap_or(1);
        let mut sheet = Canvas::new(w, h);
        let mut x = 0;
        for (look, a) in &arts {
            sheet.draw(a, x, 0);
            self.at
                .push((*look, x as f32, vec2(a.w as f32, a.h as f32)));
            x += a.w + 1;
        }
        let tex = Texture2D::from_rgba8(w as u16, h as u16, &sheet.rgba());
        tex.set_filter(FilterMode::Nearest);
        self.atlas = Some(tex);
    }

    /// Draw the things themselves, on the ground and under whoever walks by.
    /// They never shrink below their own pixels, and the map leaves them out.
    pub fn draw(&mut self, marks: &[Mark], w: u32, cam: &Camera, screen: Vec2) {
        if lod::tier(cam.scale) == Tier::Far {
            return;
        }
        self.prepare();
        let Some(atlas) = &self.atlas else {
            return;
        };
        let texel = (cam.scale / TILE_PX as f32).max(1.0);
        for m in marks {
            let Some(&(_, left, size)) = self.at.iter().find(|(l, _, _)| *l == m.look) else {
                continue;
            };
            let mid = cam.world_to_screen(center(m.tile, w), screen);
            let a = (mid - size * texel * 0.5).round();
            if a.x > screen.x || a.y > screen.y || a.x < -64.0 * texel || a.y < -64.0 * texel {
                continue;
            }
            draw_texture_ex(
                atlas,
                a.x,
                a.y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(size * texel),
                    source: Some(Rect::new(left, 0.0, size.x, size.y)),
                    ..Default::default()
                },
            );
        }
    }
}

/// A small white star over everything that can be taken now, over the night
/// tint. `s` is the display's scale.
pub fn draw_glints(marks: &[Mark], w: u32, cam: &Camera, screen: Vec2, t: f64, s: f32) {
    for m in marks.iter().filter(|m| m.ready) {
        let p = cam.world_to_screen(center(m.tile, w), screen);
        if p.x < 0.0 || p.y < 0.0 || p.x > screen.x || p.y > screen.y {
            continue;
        }
        // At the thing's upper right, or right on it where the map shows none.
        let off = if lod::tier(cam.scale) == Tier::Far {
            0.0
        } else {
            (cam.scale * 0.25).max(GLINT_PX * s)
        };
        let p = (p + vec2(off, -off)).round();
        let shine = glint(m.tile, t);
        let r = (GLINT_PX * s * (0.6 + 0.4 * shine)).round();
        let dark = Color::from_rgba(O[0], O[1], O[2], (130.0 * shine) as u8);
        let light = Color::new(1.0, 1.0, 1.0, 0.5 + 0.5 * shine);
        for (arm, thick, c) in [(r + s, 3.0 * s, dark), (r, s, light)] {
            draw_rectangle(p.x - arm, p.y - thick * 0.5, 2.0 * arm, thick, c);
            draw_rectangle(p.x - thick * 0.5, p.y - arm, thick, 2.0 * arm, c);
        }
        let core = (1.5 * s).round();
        draw_rectangle(p.x - core, p.y - core, 2.0 * core, 2.0 * core, light);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::canvas::delta_e;
    use crate::art::kit;
    use terrarium_core::finds::Land;
    use terrarium_core::time::Season;

    fn today() -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut s = SimState::new(42, &cfg).unwrap();
        s.step(&cfg);
        (cfg, s)
    }

    fn mark_at(s: &SimState, cfg: &SimConfig, tile: u32) -> Mark {
        let found = marks(s, cfg).into_iter().find(|m| m.tile == tile);
        found.expect("something on that tile")
    }

    fn dig_out(s: &mut SimState, cfg: &SimConfig) -> u32 {
        let tile = s.finds.treasure().unwrap().tile;
        while s.dig(cfg).is_some() {}
        tile
    }

    fn next_day(s: &mut SimState, cfg: &SimConfig) {
        s.quiet_day(cfg);
        s.step(cfg);
    }

    #[test]
    fn every_look_is_its_own_small_outlined_picture() {
        let all: Vec<_> = looks().into_iter().map(|l| (l, art(l))).collect();
        assert_eq!(all.len(), 12 + 5 + 1 + 4);
        for (i, (look, a)) in all.iter().enumerate() {
            assert!(a.w <= 16 && a.h <= 16, "{look:?} is over a tile");
            let solid = |x, y| a.get(x, y).is_some_and(|p| p[3] > 0);
            let mut pixels = 0;
            for y in 0..a.h {
                for x in 0..a.w {
                    if !solid(x, y) {
                        continue;
                    }
                    pixels += 1;
                    let edge = [(0, 1), (0, -1), (1, 0), (-1, 0)]
                        .iter()
                        .any(|&(dx, dy)| !solid(x + dx, y + dy));
                    if edge {
                        assert_eq!(a.rgb(x, y), O, "{look:?} open edge at {x},{y}");
                    }
                }
            }
            assert!(pixels >= 30, "{look:?}: {pixels} pixels");
            for (other, b) in &all[..i] {
                assert_ne!(a.rgba(), b.rgba(), "{look:?} looks like {other:?}");
            }
        }
    }

    /// The outline does most of the work; the fill must help on its ground.
    #[test]
    fn finds_stand_out_from_their_ground_in_every_season() {
        let cfg = SimConfig::embedded().unwrap();
        for season in [
            Season::Spring,
            Season::Summer,
            Season::Autumn,
            Season::Winter,
        ] {
            let grass = kit::palette(season).grass;
            for k in KINDS.into_iter() {
                if cfg.finds.def(k).land == Land::Beach {
                    continue;
                }
                let a = find_art(k);
                let far = (0..a.h)
                    .flat_map(|y| (0..a.w).map(move |x| (x, y)))
                    .filter(|&(x, y)| a.get(x, y).is_some_and(|p| p[3] > 0))
                    .filter(|&(x, y)| grass.iter().all(|&g| delta_e(a.rgb(x, y), g) > 15.0))
                    .count();
                assert!(far >= 24, "{k:?} in {season:?}: {far} pixels stand out");
            }
        }
    }

    #[test]
    fn everything_there_is_to_find_is_shown() {
        let (cfg, mut s) = today();
        let all = marks(&s, &cfg);
        assert_eq!(all.len(), 9, "eight finds and the treasure");
        assert!(all.iter().all(|m| m.ready));
        for f in s.finds.items() {
            assert_eq!(mark_at(&s, &cfg, f.tile).look, Look::Find(f.kind));
        }
        let t = s.finds.treasure().unwrap().tile;
        for dug in 0..5 {
            let m = mark_at(&s, &cfg, t);
            assert_eq!((m.look, m.ready), (Look::Mound(dug), true));
            s.dig(&cfg);
        }
        let m = mark_at(&s, &cfg, t);
        assert_eq!(
            (m.look, m.ready),
            (Look::Hole, false),
            "a hole has no glint"
        );
        assert!(s.plant(&cfg));
        for grown in 0..3 {
            let m = mark_at(&s, &cfg, t);
            assert_eq!((m.look, m.ready), (Look::Plant(grown), false));
            next_day(&mut s, &cfg);
        }
        let m = mark_at(&s, &cfg, t);
        assert_eq!((m.look, m.ready), (Look::Plant(RIPE), true));
    }

    #[test]
    fn no_sapling_grows_over_something_to_find() {
        let stand = |tile, stage| Stand {
            tile,
            look: 0,
            stage,
            foot: (0, 0),
        };
        let mark = Mark {
            tile: 7,
            look: Look::Find(FindKind::Pinecone),
            ready: true,
        };
        let mut all = vec![
            stand(6, Stage::Sapling),
            stand(7, Stage::Sapling),
            stand(7, Stage::Full),
        ];
        clear_saplings(&mut all, &[mark]);
        assert_eq!(all, [stand(6, Stage::Sapling), stand(7, Stage::Full)]);
    }

    #[test]
    fn a_click_takes_the_nearest_thing_in_reach() {
        let (cfg, s) = today();
        let w = s.world.width();
        let f = s.finds.items()[0];
        let at = center(f.tile, w);
        for scale in [3.0, 8.0, 24.0, 48.0] {
            let r = reach(scale);
            assert!(r * scale >= 8.0, "a small target at {scale}");
            assert_eq!(pick(&s, &cfg, at, r), Some(Target::Find(f.tile)));
            let off = at + vec2(r + 0.05, 0.0);
            assert_ne!(pick(&s, &cfg, off, r), Some(Target::Find(f.tile)));
        }
        assert!(reach(48.0) <= 0.6, "close up, only the thing itself");
        let t = center(s.finds.treasure().unwrap().tile, w);
        assert_eq!(pick(&s, &cfg, t, 0.6), Some(Target::Treasure));
        assert_eq!(pick(&s, &cfg, vec2(-50.0, -50.0), 0.6), None);
    }

    #[test]
    fn a_click_says_what_it_paid() {
        let (cfg, mut s) = today();
        let best = s.finds.favorite().unwrap();
        for f in s.finds.items().to_vec() {
            let (had, due) = (s.overseer.sprigs(), s.find_pays(f.kind, &cfg));
            let text = act(&mut s, &cfg, Target::Find(f.tile)).unwrap();
            let name = &cfg.finds.def(f.kind).name;
            assert!(text.starts_with(&format!("{name}: {due} Sprigs")), "{text}");
            assert_eq!(text.contains("today's favorite"), f.kind == best);
            assert_eq!(s.overseer.sprigs(), had + due);
            assert!(text.chars().count() <= 51, "fits a small window: {text}");
            assert_eq!(act(&mut s, &cfg, Target::Find(f.tile)), None, "gone");
        }
        let said: Vec<_> = (0..5)
            .map(|_| act(&mut s, &cfg, Target::Treasure).unwrap())
            .collect();
        assert_eq!(said[0], "You dig up 2 Sprigs. There is more");
        assert_eq!(said[4], "The last of the treasure: 12 Sprigs");
    }

    #[test]
    fn a_hole_asks_before_it_takes_your_sprigs() {
        let (cfg, mut s) = today();
        let tile = dig_out(&mut s, &cfg);
        let had = s.overseer.sprigs();
        let at = center(tile, s.world.width());
        assert_eq!(pick(&s, &cfg, at, 0.6), Some(Target::Hole));
        assert_eq!(act(&mut s, &cfg, Target::Hole), None);
        assert_eq!(s.overseer.sprigs(), had, "nothing taken yet");
        let lines = hole_lines(&cfg);
        assert!(lines.iter().any(|l| l == "Plant 20 Sprigs here?"));
        assert!(lines.iter().all(|l| l.chars().count() <= 51));
        assert_eq!(plant(&mut s, &cfg), "You plant 20 Sprigs");
        assert_eq!(s.overseer.sprigs(), had - 20);
        assert_eq!(plant(&mut s, &cfg), "The hole has closed");

        let ask = |s: &mut SimState| act(s, &cfg, Target::Plant(tile)).unwrap();
        assert_eq!(ask(&mut s), "Planted Sprigs: ready in 3 days");
        next_day(&mut s, &cfg);
        next_day(&mut s, &cfg);
        assert_eq!(ask(&mut s), "Planted Sprigs: ready tomorrow");
        next_day(&mut s, &cfg);
        assert_eq!(ask(&mut s), "You gather 40 Sprigs");
    }

    #[test]
    fn glints_twinkle_on_their_own_beat_and_never_go_out() {
        let at = |tile: u32| (0..60).map(move |i| glint(tile, f64::from(i) * 0.1));
        for tile in [5, 6, 70_000] {
            let (lo, hi) = at(tile).fold((1.0f32, 0.0f32), |(l, h), g| (l.min(g), h.max(g)));
            assert!(lo >= 0.4 && hi <= 1.0 && hi > 0.95, "{tile}: {lo} to {hi}");
        }
        assert!(at(5).zip(at(6)).any(|(a, b)| (a - b).abs() > 0.2));
    }
}
