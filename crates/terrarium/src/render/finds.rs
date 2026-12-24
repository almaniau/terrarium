//! What villagers find, on screen: the small things that lie about, the
//! buried treasure, and what somebody is carrying home. All of it is only to
//! look at.

use macroquad::prelude::*;
use terrarium_core::SimState;
use terrarium_core::finds::{FindKind, KINDS, Loot};

use crate::art::book::{HEIGHT, View, WIDTH};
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
    /// The treasure, out of the ground.
    Chest,
}

/// Digs that each have a picture of their own (the rest look like the last).
const MOUNDS: u8 = 5;

/// Every look, in atlas order.
fn looks() -> Vec<Look> {
    let mut all: Vec<Look> = KINDS.into_iter().map(Look::Find).collect();
    all.extend((0..MOUNDS).map(Look::Mound));
    all.push(Look::Chest);
    all
}

impl From<Loot> for Look {
    fn from(what: Loot) -> Self {
        match what {
            Loot::Find(kind) => Look::Find(kind),
            Loot::Treasure => Look::Chest,
        }
    }
}

/// Something to draw: its tile, and how it looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    pub tile: u32,
    pub look: Look,
}

/// Everything there is to see on the ground.
pub fn marks(sim: &SimState) -> Vec<Mark> {
    let lying = sim.finds.items().iter().map(|f| Mark {
        tile: f.tile,
        look: Look::Find(f.kind),
    });
    let buried = sim.finds.treasure().map(|t| Mark {
        tile: t.tile,
        look: Look::Mound(t.dug.min(MOUNDS - 1)),
    });
    lying.chain(buried).collect()
}

/// Where the middle of what somebody carries home is, in their own pixels
/// from the top left: before them, in both hands.
pub fn held_at(view: View, mirrored: bool) -> (i32, i32) {
    let (mid, ahead) = (WIDTH / 2, 5);
    let x = match (view, mirrored) {
        (View::Side, false) => mid + ahead,
        (View::Side, true) => mid - ahead,
        _ => mid,
    };
    (x, HEIGHT - 4)
}

/// Saplings are only scenery: none is drawn on top of something to find.
pub fn clear_saplings(stands: &mut Vec<Stand>, marks: &[Mark]) {
    stands.retain(|s| s.stage != Stage::Sapling || !marks.iter().any(|m| m.tile == s.tile));
}

/// The middle of `tile`, in tiles.
fn center(tile: u32, w: u32) -> Vec2 {
    vec2((tile % w) as f32 + 0.5, (tile / w) as f32 + 0.5)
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
pub fn art(look: Look) -> Canvas {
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
        Look::Chest => grid(&[
            "..ooooooo..",
            ".oBBByBBbo.",
            "oBbbbybbbdo",
            "obbbbybbbdo",
            "ooooyYyoooo",
            "obbboyobbdo",
            "obbbbbbbbdo",
            "odddddddddo",
            ".ooooooooo.",
        ], &[('b', 0xc98a55), ('B', 0xe6b27a), ('d', 0x83512f), ('y', 0xffd85a), ('Y', 0xfff0b8)]),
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

    /// Draw what somebody carries home, its middle at `mid` on the screen, at
    /// `unit` screen pixels to one of its own. `draw` made it ready.
    pub fn draw_held(&self, what: Loot, mid: Vec2, unit: f32) {
        let look = Look::from(what);
        let Some(atlas) = &self.atlas else {
            return;
        };
        let Some(&(_, left, size)) = self.at.iter().find(|(l, _, _)| *l == look) else {
            return;
        };
        let a = mid - (size * 0.5).floor() * unit;
        draw_texture_ex(
            atlas,
            a.x,
            a.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(size * unit),
                source: Some(Rect::new(left, 0.0, size.x, size.y)),
                ..Default::default()
            },
        );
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
            let half = cam.pixel(size * texel * 0.5);
            let a = cam.on_pixel(center(m.tile, w), screen) - half;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::canvas::delta_e;
    use crate::art::kit;
    use terrarium_core::SimConfig;
    use terrarium_core::finds::Land;
    use terrarium_core::time::Season;

    #[test]
    fn every_look_is_its_own_small_outlined_picture() {
        let all: Vec<_> = looks().into_iter().map(|l| (l, art(l))).collect();
        assert_eq!(all.len(), 12 + 5 + 1);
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
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut s = SimState::new(42, &cfg).unwrap();
        let (mut lying, mut dug, mut chests) = (0, [false; MOUNDS as usize], 0);
        for _ in 0..30 * cfg.time.ticks_per_day {
            s.step(&cfg);
            if !s.tick.is_multiple_of(5) {
                continue;
            }
            let all = marks(&s);
            let buried = s.finds.treasure();
            let things = s.finds.items().len() + usize::from(buried.is_some());
            assert_eq!(all.len(), things);
            for (m, f) in all.iter().zip(s.finds.items()) {
                assert_eq!((m.tile, m.look), (f.tile, Look::Find(f.kind)));
                lying += 1;
            }
            if let Some(t) = buried {
                let m = all.last().unwrap();
                assert_eq!((m.tile, m.look), (t.tile, Look::Mound(t.dug)));
                dug[usize::from(t.dug)] = true;
            }
            let held = s.finds.held().iter().map(|h| Look::from(h.what));
            chests += held.filter(|&l| l == Look::Chest).count();
        }
        assert!(lying > 0 && chests > 0);
        assert_eq!(dug, [true; MOUNDS as usize], "every mound is met");
    }

    /// In front of the body, on their own picture, and ahead of them when
    /// they walk to a side.
    #[test]
    fn what_is_carried_is_in_their_hands() {
        for look in looks().into_iter().filter(|l| !matches!(l, Look::Mound(_))) {
            let a = art(look);
            for view in [View::Front, View::Side] {
                for mirrored in [false, true] {
                    let (x, y) = held_at(view, mirrored);
                    assert!(y - a.h / 2 > HEIGHT / 2, "{look:?} covers the face");
                    assert!(y + a.h / 2 <= HEIGHT + 1, "{look:?} drags on the ground");
                    assert!((0..WIDTH).contains(&x));
                }
            }
        }
        let side = |m| held_at(View::Side, m).0;
        assert!(side(true) < WIDTH / 2 && side(false) > WIDTH / 2);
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
        };
        let mut all = vec![
            stand(6, Stage::Sapling),
            stand(7, Stage::Sapling),
            stand(7, Stage::Full),
        ];
        clear_saplings(&mut all, &[mark]);
        assert_eq!(all, [stand(6, Stage::Sapling), stand(7, Stage::Full)]);
    }
}
