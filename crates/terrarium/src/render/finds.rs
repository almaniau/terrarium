//! What the player earns by hand, on screen: the day's finds, its treasure,
//! and what is planted. How each looks, the white glint on whatever is ready
//! to take, and what a click does.

use macroquad::prelude::*;
use terrarium_core::finds::{FindKind, KINDS};
use terrarium_core::{SimConfig, SimState};

use crate::art::canvas::{Canvas, Rgb, hex};
use crate::art::kit::O;
use crate::camera::Camera;
use crate::render::lod::{self, Tier};
use crate::render::paint::TILE_PX;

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
    let _ = (sim, cfg);
    Vec::new()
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
    let _ = (sim, cfg, target);
    None
}

/// What the panel over an open hole says.
pub fn hole_lines(cfg: &SimConfig) -> Vec<String> {
    let _ = cfg;
    Vec::new()
}

/// What planting in the open hole comes to say.
pub fn plant(sim: &mut SimState, cfg: &SimConfig) -> String {
    let _ = (sim, cfg);
    String::new()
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
let _ = (look, EARTH, grid); Canvas::new(1, 1)
}

#[rustfmt::skip]
fn find_art(kind: FindKind) -> Canvas {
let _ = kind; Canvas::new(1, 1)
}

/// The glint at `t` for whatever lies on `tile`: 0 none, 1 full. Each has
/// its own beat, and it never goes out altogether.
fn glint(tile: u32, t: f64) -> f32 {
    let _ = (tile, t);
    0.0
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
        // At the thing's upper right, or right on it when it is tiny.
        let off = cam.scale * 0.22;
        let p = (p + vec2(off, -off)).round();
        let shine = glint(m.tile, t);
        let r = (GLINT_PX * s * (0.6 + 0.4 * shine)).round();
        let dark = Color::from_rgba(O[0], O[1], O[2], (150.0 * shine) as u8);
        let light = Color::new(1.0, 1.0, 1.0, shine);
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
