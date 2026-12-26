//! What is about around the town, on screen: the very animals somebody may be
//! drawing, each at its place, the northern lights over it all, and the pad
//! of whoever draws. They are calm, come and go softly, and are only to look
//! at. Where things are is plain data, so it is tested without a window.

use macroquad::prelude::*;
use terrarium_core::SimState;
use terrarium_core::ai::{Action, Stage};
use terrarium_core::notes::Sight;
use terrarium_core::time::Season;
use terrarium_core::villager::Villager;

use crate::art::canvas::Canvas;
use crate::art::critters::{self, Pose};
use crate::art::kit::{self, Critter, O, Stage as Grown};
use crate::art::notes::{self, Wild};
use crate::camera::Camera;
use crate::render::critters::presence;
use crate::render::facing::Facing;
use crate::render::lod::{self, Tier};
use crate::render::paint::{self, TILE_PX};

const TILE: f32 = TILE_PX as f32;
/// Seconds to come out, and to go.
const FADE: f32 = 1.5;
/// How strongly the northern lights shine at midnight.
const SHINE: f32 = 0.9;

/// Where something is: its foot, how far it is above that, in texels, and
/// where it counts as standing when things are drawn back to front.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub foot: Vec2,
    pub up: f32,
    pub base: f32,
}

/// How it sits there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Stands,
    /// In the air, over its shadow.
    Flies,
    Swims,
    /// Up a tree.
    Perches,
    Shines,
}

fn way(w: Wild) -> Way {
    match w {
        Wild::RoseButterfly
        | Wild::HoneyButterfly
        | Wild::SkyButterfly
        | Wild::CreamButterfly
        | Wild::BlueDragonfly
        | Wild::RedDragonfly
        | Wild::Firefly
        | Wild::Moth
        | Wild::Bat => Way::Flies,
        Wild::Carp => Way::Swims,
        Wild::Owl | Wild::Woodpecker => Way::Perches,
        Wild::NorthernLights => Way::Shines,
        _ => Way::Stands,
    }
}

/// What it was called before there was a book, for its other poses.
fn known(w: Wild) -> Option<(Critter, u8)> {
    Some(match w {
        Wild::RoseButterfly => (Critter::Butterfly, 0),
        Wild::HoneyButterfly => (Critter::Butterfly, 1),
        Wild::SkyButterfly => (Critter::Butterfly, 2),
        Wild::CreamButterfly => (Critter::Butterfly, 3),
        Wild::Robin => (Critter::Bird, 0),
        Wild::Bluebird => (Critter::Bird, 1),
        Wild::Goldfinch => (Critter::Bird, 2),
        Wild::BlueDragonfly => (Critter::Dragonfly, 0),
        Wild::RedDragonfly => (Critter::Dragonfly, 1),
        Wild::Crab => (Critter::Crab, 0),
        Wild::Owl => (Critter::Owl, 0),
        Wild::Firefly => (Critter::Firefly, 0),
        _ => return None,
    })
}

/// Its two pictures: at rest, and the other one.
fn pictures(w: Wild, season: Season) -> [Canvas; 2] {
    let Some((who, look)) = known(w) else {
        return [notes::picture(w), notes::picture(w)];
    };
    let poses = match who {
        Critter::Butterfly | Critter::Dragonfly | Critter::Firefly => [Pose::Up, Pose::Down],
        _ => [Pose::Rest, Pose::Busy],
    };
    poses.map(|p| critters::art(who, look, p, season).canvas)
}

/// Where `s` is in this world.
pub fn place(sim: &SimState, s: &Sight) -> Place {
    let w = sim.world.width();
    let (x, y) = ((s.tile % w) as i32, (s.tile / w) as i32);
    let foot = vec2(x as f32 + 0.5, y as f32 + 0.75);
    let on = |up| Place {
        foot,
        up,
        base: foot.y,
    };
    match way(s.species) {
        Way::Stands | Way::Swims | Way::Shines => on(0.0),
        Way::Flies => on(9.0),
        Way::Perches => {
            let tree = paint::stand_at(&sim.world, Some(sim.camp.tile), x, y);
            let Some(tree) = tree else { return on(0.0) };
            let foot = vec2(tree.foot.0 as f32, tree.foot.1 as f32) / TILE;
            let (side, up) = match (s.species, tree.stage) {
                // Against the trunk, below the crown.
                (Wild::Woodpecker, Grown::Full) => (6.0, 3.0),
                (_, Grown::Full) => (0.0, 14.0),
                (_, Grown::Young) => (0.0, 9.0),
                _ => (0.0, 4.0),
            };
            Place {
                foot: foot + vec2(side / TILE, 0.0),
                up,
                base: foot.y + 0.5 / TILE,
            }
        }
    }
}

/// How something moves: which of its pictures, how far from its place in
/// texels, and whether it is turned around.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Move {
    frame: usize,
    by: Vec2,
    turned: bool,
}

/// What `s` does at `t` seconds. Nothing goes farther than half a tile.
fn moves(s: &Sight, t: f64) -> Move {
    let own = f64::from((s.tile ^ (s.since as u32)).wrapping_mul(2_654_435_761) >> 16) / 655.36;
    let t = t + own;
    // One of every `n` seconds.
    let turn = |n: f64| (t / n).rem_euclid(1.0) as f32;
    let wave = |n: f64| (turn(n) * std::f32::consts::TAU).sin();
    let beat = |per_second: f64| usize::from((t * per_second).rem_euclid(1.0) >= 0.5);
    let turned = turn(19.0) < 0.5;
    match s.species {
        Wild::RoseButterfly
        | Wild::HoneyButterfly
        | Wild::SkyButterfly
        | Wild::CreamButterfly
        | Wild::Moth => Move {
            frame: beat(4.0),
            by: vec2(5.0 * wave(5.3), 2.0 * wave(3.1)),
            turned,
        },
        Wild::BlueDragonfly | Wild::RedDragonfly | Wild::Bat => Move {
            frame: beat(7.0),
            // It darts, and hangs in the air.
            by: vec2(6.0 * wave(6.1).signum() * wave(6.1).abs().powf(0.3), 0.0),
            turned: wave(6.1) < 0.0,
        },
        Wild::Firefly => Move {
            frame: usize::from(wave(2.7) < -0.4),
            by: vec2(5.0 * wave(7.7), 3.0 * wave(5.9)),
            turned: false,
        },
        Wild::Carp => Move {
            frame: 0,
            by: vec2(6.0 * wave(11.0), 0.0),
            // The way it swims.
            turned: turn(11.0) > 0.25 && turn(11.0) < 0.75,
        },
        Wild::Crab => Move {
            frame: usize::from(turn(4.0) < 0.3),
            by: vec2((5.0 * wave(9.0)).round(), 0.0),
            turned: false,
        },
        Wild::Robin | Wild::Bluebird | Wild::Goldfinch => Move {
            frame: usize::from(turn(1.6) < 0.35),
            by: Vec2::ZERO,
            turned,
        },
        // Short bursts against the bark.
        Wild::Woodpecker => Move {
            by: vec2(
                if turn(3.4) < 0.35 {
                    -(beat(6.0) as f32)
                } else {
                    0.0
                },
                0.0,
            ),
            ..Move::default()
        },
        Wild::Owl => Move {
            frame: usize::from(turn(5.0) < 0.05),
            ..Move::default()
        },
        // A small hop now and then.
        Wild::Squirrel | Wild::SnowHare => Move {
            by: vec2(0.0, if turn(6.3) < 0.04 { -2.0 } else { 0.0 }),
            frame: 0,
            turned,
        },
        _ => Move {
            turned,
            ..Move::default()
        },
    }
}

/// Which way somebody drawing looks: at what they draw, from the side, so
/// their pad is seen.
pub fn looks(sim: &SimState, v: &Villager) -> Option<Facing> {
    if v.task.action != Action::Sketch || !matches!(v.task.stage, Stage::Work) {
        return None;
    }
    let a = sim.notes.artist().filter(|a| a.villager == v.id)?;
    let s = sim.notes.sight(a.species)?;
    let w = sim.world.width();
    let left = s.tile % w < v.tile % w;
    Some(if left { Facing::Left } else { Facing::Right })
}

struct Shown {
    sight: Sight,
    /// How much of it there is to see.
    alpha: f32,
}

struct Slot {
    left: f32,
    size: Vec2,
}

/// Everything about, as it is drawn.
#[derive(Default)]
pub struct Sights {
    shown: Vec<Shown>,
    met: bool,
    season: Option<Season>,
    atlas: Option<Texture2D>,
    /// Two for each of `SPECIES`, and the two pads.
    slots: Vec<Slot>,
    curtains: Vec<Texture2D>,
}

impl Sights {
    /// Those that are about come out, and those gone fade. What is about when
    /// the game opens is there already.
    pub fn update(&mut self, sim: &SimState, dt: f32) {
        let step = (dt / FADE).clamp(0.0, 1.0);
        let about = sim.notes.about();
        for s in &mut self.shown {
            let there = about.iter().any(|a| same(a, &s.sight));
            s.alpha = (s.alpha + if there { step } else { -step }).min(1.0);
        }
        self.shown.retain(|s| s.alpha > 0.0);
        for a in about {
            if !self.shown.iter().any(|s| same(a, &s.sight)) {
                let alpha = if self.met { step.max(0.01) } else { 1.0 };
                self.shown.push(Shown { sight: *a, alpha });
            }
        }
        self.met = true;
    }

    pub fn prepare(&mut self, season: Season) {
        if self.season == Some(season) {
            return;
        }
        let all = terrarium_core::notes::SPECIES.into_iter();
        let mut arts: Vec<Canvas> = all.flat_map(|w| pictures(w, season)).collect();
        arts.extend([notes::mirrored(&notes::pad()), notes::pad()]);
        let w = arts.iter().map(|a| a.w + 1).sum();
        let h = arts.iter().map(|a| a.h).max().unwrap_or(1);
        let mut sheet = Canvas::new(w, h);
        let mut x = 0;
        self.slots.clear();
        for a in &arts {
            sheet.draw(a, x, 0);
            self.slots.push(Slot {
                left: x as f32,
                size: vec2(a.w as f32, a.h as f32),
            });
            x += a.w + 1;
        }
        self.atlas = Some(texture(&sheet));
        self.season = Some(season);
    }

    /// Those that stand among everybody else: their number for
    /// [`Self::draw_one`], and their foot and depth in tiles.
    pub fn standing(&self, sim: &SimState) -> Vec<(usize, f32, f32)> {
        let all = self.shown.iter().enumerate();
        all.filter(|(_, s)| !matches!(way(s.sight.species), Way::Swims | Way::Shines))
            .map(|(i, s)| {
                let p = place(sim, &s.sight);
                (i, p.foot.x, p.base)
            })
            .collect()
    }

    /// One of [`Self::standing`], at `t` seconds.
    pub fn draw_one(&self, i: usize, sim: &SimState, t: f64, cam: &Camera, screen: Vec2) {
        let Some(s) = self.shown.get(i) else { return };
        let (p, m) = (place(sim, &s.sight), moves(&s.sight, t));
        let half = self.size(s, m).x * 0.35;
        match way(s.sight.species) {
            Way::Flies => shadow(p.foot, m.by.x, half.min(4.0), 0.16 * s.alpha, cam, screen),
            Way::Stands => shadow(p.foot, m.by.x, half, 0.25 * s.alpha, cam, screen),
            _ => {}
        }
        self.draw(s, p, m, t, 1.0, cam, screen);
    }

    /// Those in the water, right over it.
    pub fn draw_water(&self, sim: &SimState, t: f64, cam: &Camera, screen: Vec2) {
        for s in self.all(Way::Swims) {
            let (p, m) = (place(sim, &s.sight), moves(&s.sight, t));
            self.draw(s, p, m, t, 0.85, cam, screen);
        }
    }

    /// Over the night's dark: a firefly shines, and the northern lights.
    pub fn draw_lights(
        &mut self,
        sim: &SimState,
        t: f64,
        darkness: f32,
        cam: &Camera,
        screen: Vec2,
    ) {
        for s in self.all(Way::Flies) {
            if s.sight.species != Wild::Firefly {
                continue;
            }
            let (p, m) = (place(sim, &s.sight), moves(&s.sight, t));
            let at = p.foot + (m.by - vec2(0.0, p.up + 2.0)) / TILE;
            let on = if m.frame == 0 { 0.7 } else { 0.25 };
            glow(at, 7.0, on * s.alpha * presence(cam.scale), cam, screen);
            self.draw(s, p, m, t, 1.0, cam, screen);
        }
        let shine = self.all(Way::Shines).map(|s| s.alpha).fold(0.0, f32::max);
        if shine == 0.0 || lod::tier(cam.scale) == Tier::Far {
            return;
        }
        if self.curtains.is_empty() {
            self.curtains = (0..2).map(|i| texture(&notes::curtain(i))).collect();
        }
        for (i, tex) in self.curtains.iter().enumerate() {
            let slow = (t * (0.05 + 0.02 * i as f64)).sin() as f32;
            let breath = 0.8 + 0.2 * (t * 0.31 + i as f64 * 2.0).sin() as f32;
            // In whole pixels, and wider than the screen, so it can drift.
            let own = tex.size();
            let k = (screen.x * 1.1 / own.x).max(screen.y / own.y).ceil();
            let spare = own.x * k - screen.x;
            draw_texture_ex(
                tex,
                (spare * 0.5 * (slow - 1.0)).round(),
                0.0,
                Color::new(1.0, 1.0, 1.0, shine * darkness * breath * SHINE),
                DrawTextureParams {
                    dest_size: Some(own * k),
                    ..Default::default()
                },
            );
        }
    }

    /// The pad of somebody drawing, over them.
    pub fn draw_pad(&self, feet: Vec2, unit: f32, left: bool) {
        let n = self.slots.len();
        let (Some(atlas), Some(slot)) = (&self.atlas, n.checked_sub(2)) else {
            return;
        };
        let slot = &self.slots[slot + usize::from(left)];
        let (x, y) = notes::pad_at(left);
        draw_texture_ex(
            atlas,
            feet.x + x as f32 * unit,
            feet.y + y as f32 * unit,
            WHITE,
            DrawTextureParams {
                dest_size: Some(slot.size * unit),
                source: Some(Rect::new(slot.left, 0.0, slot.size.x, slot.size.y)),
                ..Default::default()
            },
        );
    }

    /// What the mouse is on at `at`, in tiles, and the middle of its top.
    pub fn over(&self, sim: &SimState, t: f64, at: Vec2) -> Option<(Wild, Vec2)> {
        let hits = self.shown.iter().filter_map(|s| {
            if way(s.sight.species) == Way::Shines {
                return None;
            }
            let (p, m) = (place(sim, &s.sight), moves(&s.sight, t));
            let size = self.size(s, m) / TILE;
            let foot = p.foot + vec2(m.by.x, m.by.y - p.up) / TILE;
            // A little room around the small ones.
            let room = (vec2(1.0, 1.0) - size).max(Vec2::ZERO) * 0.5;
            let r = Rect::new(
                foot.x - size.x * 0.5 - room.x,
                foot.y - size.y - room.y,
                size.x + 2.0 * room.x,
                size.y + 2.0 * room.y,
            );
            let top = vec2(foot.x, foot.y - size.y);
            r.contains(at)
                .then(|| (r.center().distance(at), s.sight.species, top))
        });
        hits.min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, w, top)| (w, top))
    }

    fn all(&self, how: Way) -> impl Iterator<Item = &Shown> {
        self.shown
            .iter()
            .filter(move |s| way(s.sight.species) == how)
    }

    fn slot(&self, s: &Shown, m: Move) -> Option<&Slot> {
        let mut all = terrarium_core::notes::SPECIES.iter();
        let i = all.position(|&w| w == s.sight.species)?;
        self.slots.get(i * 2 + m.frame)
    }

    fn size(&self, s: &Shown, m: Move) -> Vec2 {
        self.slot(s, m).map_or(Vec2::ONE, |x| x.size)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw(&self, s: &Shown, p: Place, m: Move, t: f64, a: f32, cam: &Camera, screen: Vec2) {
        let (Some(atlas), Some(slot)) = (&self.atlas, self.slot(s, m)) else {
            return;
        };
        let mut by = m.by - vec2((slot.size.x * 0.5).floor(), slot.size.y + p.up);
        if s.sight.species == Wild::Owl {
            // It rides its tree's crown in the wind.
            by.x += kit::canopy_sway(p.foot.x as i32, p.foot.y as i32, t as f32) as f32;
        }
        let at = cam.on_pixel(p.foot + by / TILE, screen);
        let size = slot.size * cam.scale / TILE;
        if at.x > screen.x || at.y > screen.y || at.x + size.x < 0.0 || at.y + size.y < 0.0 {
            return;
        }
        draw_texture_ex(
            atlas,
            at.x,
            at.y,
            Color::new(1.0, 1.0, 1.0, a * s.alpha * presence(cam.scale)),
            DrawTextureParams {
                dest_size: Some(size),
                source: Some(Rect::new(slot.left, 0.0, slot.size.x, slot.size.y)),
                flip_x: m.turned,
                ..Default::default()
            },
        );
    }
}

/// `s` as it is at `t` seconds, and its corner in texels of the world, for a
/// picture.
pub fn picture(sim: &SimState, s: &Sight, t: f64, season: Season) -> (Canvas, (i32, i32)) {
    let (p, m) = (place(sim, s), moves(s, t));
    let [rest, other] = pictures(s.species, season);
    let a = if m.frame == 0 { rest } else { other };
    let a = if m.turned { notes::mirrored(&a) } else { a };
    let at = p.foot * TILE + m.by - vec2((a.w / 2) as f32, a.h as f32 + p.up);
    (a, (at.x.round() as i32, at.y.round() as i32))
}

/// The very same visit of the same animal.
fn same(a: &Sight, b: &Sight) -> bool {
    (a.species, a.tile, a.since) == (b.species, b.tile, b.since)
}

fn texture(c: &Canvas) -> Texture2D {
    let tex = Texture2D::from_rgba8(c.w as u16, c.h as u16, &c.rgba());
    tex.set_filter(FilterMode::Nearest);
    tex
}

fn shadow(foot: Vec2, dx: f32, half: f32, strength: f32, cam: &Camera, screen: Vec2) {
    let texel = cam.scale / TILE;
    let p = cam.world_to_screen(foot + vec2(dx / TILE, 0.0), screen);
    let a = strength * presence(cam.scale);
    let ink = Color::from_rgba(O[0], O[1], O[2], (255.0 * a) as u8);
    draw_ellipse(p.x, p.y, half * texel, 1.3 * texel, 0.0, ink);
}

/// A soft yellow light, `reach` texels wide to each side.
fn glow(at: Vec2, reach: f32, strength: f32, cam: &Camera, screen: Vec2) {
    const RINGS: u32 = 5;
    let p = cam.world_to_screen(at, screen);
    let r = reach * cam.scale / TILE;
    let c = Color::new(1.0, 0.89, 0.35, strength / RINGS as f32);
    for i in 1..=RINGS {
        draw_circle(p.x, p.y, r * i as f32 / RINGS as f32, c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrarium_core::SimConfig;
    use terrarium_core::notes::SPECIES;

    /// A town, stepped until something is about.
    fn town() -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        while sim.notes.about().is_empty() {
            assert!(sim.tick < 40_000, "nothing is ever about");
            sim.step(&cfg);
        }
        (cfg, sim)
    }

    fn sight(species: Wild, tile: u32) -> Sight {
        Sight {
            species,
            tile,
            since: 7,
            until: 9,
        }
    }

    #[test]
    fn whatever_is_about_is_shown_where_it_is() {
        let (cfg, mut sim) = town();
        let mut all = Sights::default();
        all.update(&sim, 0.02);
        assert_eq!(all.shown.len(), sim.notes.about().len());
        assert!(all.shown.iter().all(|s| s.alpha == 1.0), "there already");
        let w = sim.world.width();
        for _ in 0..12_000 {
            sim.step(&cfg);
            for s in sim.notes.about() {
                let p = place(&sim, s);
                let tile = vec2((s.tile % w) as f32 + 0.5, (s.tile / w) as f32 + 0.5);
                assert!((p.foot - tile).abs().max_element() <= 1.0, "{s:?} at {p:?}");
            }
        }
    }

    #[test]
    fn they_come_and_go_softly() {
        let (_, mut sim) = town();
        let mut all = Sights::default();
        all.update(&sim, 0.02);
        let gone = std::mem::take(&mut sim.notes);
        all.update(&sim, FADE / 2.0);
        assert!(all.shown.iter().all(|s| (s.alpha - 0.5).abs() < 0.01));
        all.update(&sim, FADE);
        assert!(all.shown.is_empty());
        sim.notes = gone;
        all.update(&sim, FADE / 2.0);
        assert!(all.shown.iter().all(|s| (s.alpha - 0.5).abs() < 0.01));
        assert!(!all.shown.is_empty());
    }

    #[test]
    fn nothing_strays_from_its_place() {
        for w in SPECIES {
            let mut seen = [false; 2];
            for i in 0..4_000 {
                let m = moves(&sight(w, 4_321), f64::from(i) * 0.05);
                assert!(m.by.abs().max_element() <= 8.0, "{w:?} {m:?}");
                seen[m.frame] = true;
            }
            assert!(seen[0], "{w:?} is never at rest");
        }
    }

    #[test]
    fn a_name_shows_only_over_the_animal() {
        let (_, sim) = town();
        let mut all = Sights::default();
        all.update(&sim, 0.02);
        for s in all.shown.iter().map(|s| s.sight) {
            let (p, m) = (place(&sim, &s), moves(&s, 3.0));
            let mid = p.foot + vec2(m.by.x, m.by.y - p.up) / TILE;
            let hit = all.over(&sim, 3.0, mid).map(|x| x.0);
            assert!(hit.is_some(), "{s:?}");
        }
        assert_eq!(all.over(&sim, 3.0, vec2(-9.0, -9.0)), None);
    }

    #[test]
    fn whoever_draws_looks_at_it_from_the_side() {
        let (cfg, mut sim) = town();
        let stand = cfg.catalog.things.iter().find(|t| t.key == cfg.notes.stand);
        let stand = stand.unwrap().id;
        sim.overseer.grant(5_000, &cfg.economy);
        let n = sim.world.width() * sim.world.height();
        let spot = (0..n).find(|&t| sim.can_place(stand, t, 0, None, &cfg).is_ok());
        assert!(sim.place(stand, spot.unwrap(), 0, &cfg).is_ok());
        let mut looked = 0;
        for _ in 0..12_000 * 12 {
            sim.step(&cfg);
            for v in &sim.villagers {
                let Some(f) = looks(&sim, v) else { continue };
                assert!(matches!(f, Facing::Left | Facing::Right));
                looked += 1;
            }
        }
        assert!(looked > 0, "nobody drew anything");
    }
}
