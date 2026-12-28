//! What the player asked for on the land, on screen: a ribbon around a tree
//! that may go, a flag on a rock, a faint sapling where one is to be planted
//! and the stake beside one that was, a string on pegs around what is to be
//! dug, filled in, or leveled, the bare earth where that is worked, and the heaps of earth. Where they are is plain data, so
//! it is tested without a window.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};

use macroquad::prelude::*;
use terrarium_core::SimState;
use terrarium_core::land::{Growth, Job};
use terrarium_core::time::Season;

use crate::art::canvas::{Canvas, Rgb};
use crate::art::kit::{Stage, TREE_LOOKS};
use crate::art::land::{self, Way};
use crate::camera::Camera;
use crate::render::decor::ground_tint;
use crate::render::paint::{GROVE, Stand, TILE_PX, stand_at, tree_on};
use crate::shelf::Shape;

const TILE: f32 = TILE_PX as f32;
/// How much of a sapling to come there is to see.
const FAINT: f32 = 0.55;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum What {
    Ribbon,
    Flag,
    Stake,
    /// A sapling to come, by its look.
    ToCome(usize),
    Peg,
    /// Earth, by how many tiles it came from.
    Heap(u32),
    /// Ground that is worked: its open sides as bits, and its look.
    Bare(usize),
}

/// The biggest heap there is a picture of.
const FULL_HEAP: u32 = 12;

/// A tile that is to be dug, filled in, or leveled, and on which of its sides (north,
/// south, west, and east) the string runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lot {
    pub tile: (i32, i32),
    pub sides: [bool; 4],
    pub job: Job,
    /// It goes up or down, and does not become a pond or fill one.
    pub way: Option<Way>,
    /// It is worked and lies bare, and on which sides that ends.
    pub bare: Option<[bool; 4]>,
}

type Texels = (i32, i32, i32, i32);

impl Lot {
    /// What to paint on the ground, in texels of the world, and how solid.
    pub fn parts(&self) -> impl Iterator<Item = (Texels, Rgb, f32)> + '_ {
        let n = TILE_PX as i32;
        let (x, y) = (self.tile.0 * n, self.tile.1 * n);
        let strings = [
            (x, y, n, 1),
            (x, y + n, n, 1),
            (x, y, 1, n),
            (x + n, y, 1, n),
        ];
        let strings = strings.into_iter().zip(self.sides).filter(|s| s.1);
        let (tint, solid) = self
            .way
            .map_or_else(|| land::wash(self.job), land::way_wash);
        let tint = ((x, y, n, n), tint, solid);
        let strokes = match self.way {
            Some(way) => land::arrow(way),
            None => {
                let ink = land::stroke(self.job);
                land::strokes(self.job).iter().map(|&r| (r, ink)).collect()
            }
        };
        let strokes = strokes.into_iter();
        let strokes = strokes.map(move |((a, b, w, h), ink)| ((x + a, y + b, w, h), ink, 1.0));
        (self.bare.is_none().then_some(tint).into_iter())
            .chain(strokes)
            .chain(strings.map(|(r, _)| (r, land::string(self.job), 1.0)))
    }

    /// The bare earth on it.
    pub fn earth(&self) -> Option<Seen> {
        let open = self.bare?;
        let bits = (0..4).filter(|&k| open[k]).map(|k| 1 << k);
        let (x, y) = self.tile;
        let look = (x * 7 + y * 3 + x * y).rem_euclid(land::BARE_LOOKS as i32) as usize;
        let n = TILE_PX as i32;
        Some(Seen {
            what: What::Bare(look * 16 + bits.sum::<usize>()),
            foot: (x * n, y * n),
            base: y as f32,
        })
    }

    pub fn draw(&self, cam: &Camera, screen: Vec2) {
        for ((x, y, w, h), [r, g, b], solid) in self.parts() {
            let at = cam.on_pixel(vec2(x as f32, y as f32) / TILE, screen);
            let size = vec2(w as f32, h as f32) * cam.scale / TILE;
            let color = Color::from_rgba(r, g, b, (solid * 255.0) as u8);
            draw_rectangle(at.x, at.y, size.x, size.y, color);
        }
    }
}

/// One of them, and where it meets the ground: in texels of the world, and
/// in tiles for the depth order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub what: What,
    pub foot: (i32, i32),
    pub base: f32,
}

impl Seen {
    /// Right in front of the tree `s`.
    fn at(what: What, s: &Stand) -> Seen {
        Seen {
            what,
            foot: s.foot,
            base: s.foot.1 as f32 / TILE + 0.001,
        }
    }

    pub fn x(&self) -> f32 {
        self.foot.0 as f32 / TILE
    }
}

fn sapling(sim: &SimState, tile: u32) -> Stand {
    let (x, y) = sim.world.xy(tile as usize);
    let town = Some(sim.camp.tile);
    tree_on(&sim.world, town, x as i32, y as i32, Stage::Sapling)
}

/// What is to be dug or filled in between `from` and `to` (in tiles).
pub fn lots(sim: &SimState, from: Vec2, to: Vec2) -> Vec<Lot> {
    let w = sim.world.width();
    let marks = sim
        .land
        .marks()
        .iter()
        .filter(|m| is_near(m.tile, w, from, to));
    let marks = marks.filter(|m| matches!(m.job, Job::Dig | Job::Fill | Job::Level));
    marks
        .map(|m| {
            let tile = ((m.tile % w) as i32, (m.tile / w) as i32);
            let sides = [(0, -1), (0, 1), (-1, 0), (1, 0)];
            let by = |(x, y): (i32, i32)| asked(sim, tile.0 + x, tile.1 + y);
            let own = by((0, 0));
            let bare = |a: Option<Asked>| a.is_some_and(|a| a.job == Job::Level && a.worked);
            Lot {
                tile,
                sides: sides.map(|s| !same(by(s), own)),
                job: m.job,
                way: sim
                    .land
                    .height_at(m.tile)
                    .and_then(|to| way(sim, m.tile, to)),
                bare: bare(own).then(|| sides.map(|s| !bare(by(s)))),
            }
        })
        .collect()
}

/// Which way `tile` goes to get to the height `to`.
fn way(sim: &SimState, tile: u32, to: u8) -> Option<Way> {
    match to.cmp(&sim.world.level_at(tile as usize)) {
        Ordering::Greater => Some(Way::Up),
        Ordering::Less => Some(Way::Down),
        Ordering::Equal => None,
    }
}

/// What is asked for on a tile, and to which height it is to go.
#[derive(Clone, Copy)]
struct Asked {
    job: Job,
    height: Option<u8>,
    worked: bool,
}

/// One string goes around both.
fn same(a: Option<Asked>, b: Option<Asked>) -> bool {
    a.map(|a| (a.job, a.height)) == b.map(|b| (b.job, b.height))
}

/// What is asked for on a tile, if it is on the map.
fn asked(sim: &SimState, x: i32, y: i32) -> Option<Asked> {
    let (w, h) = (sim.world.width() as i32, sim.world.height() as i32);
    let on = x >= 0 && y >= 0 && x < w && y < h;
    let tile = on.then_some((y * w + x) as u32)?;
    let marks = sim.land.marks();
    let i = marks.binary_search_by_key(&tile, |m| m.tile).ok()?;
    Some(Asked {
        job: marks[i].job,
        height: sim.land.height_at(tile),
        worked: marks[i].left == 0,
    })
}

/// The corners of the string around `lots`.
fn corners(sim: &SimState, lots: &[Lot]) -> BTreeSet<(i32, i32)> {
    let mut out = BTreeSet::new();
    for lot in lots {
        let (x, y) = lot.tile;
        let job = asked(sim, x, y);
        for (cx, cy) in [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)] {
            // One or three of the tiles around a corner are in.
            let by = [(0, 0), (-1, 0), (0, -1), (-1, -1)];
            let by = by
                .iter()
                .filter(|(a, b)| same(asked(sim, cx + a, cy + b), job));
            if by.count() % 2 == 1 {
                out.insert((cx, cy));
            }
        }
    }
    out
}

fn is_near(tile: u32, w: u32, from: Vec2, to: Vec2) -> bool {
    let at = vec2((tile % w) as f32, (tile / w) as f32);
    at.cmpge(from - 2.0).all() && at.cmple(to + 2.0).all()
}

/// The marks between `from` and `to` (in tiles), the stakes there, and the
/// earth.
pub fn seen(sim: &SimState, from: Vec2, to: Vec2) -> Vec<Seen> {
    let w = sim.world.width();
    let near = |tile: u32| is_near(tile, w, from, to);
    let marks = sim.land.marks().iter().filter(|m| near(m.tile));
    let marks = marks.filter_map(|m| {
        let (x, y) = ((m.tile % w) as i32, (m.tile / w) as i32);
        match m.job {
            Job::Fell => {
                let s = stand_at(&sim.world, Some(sim.camp.tile), x, y)?;
                // It is as good as down.
                (s.stage != Stage::Stump).then(|| Seen::at(What::Ribbon, &s))
            }
            Job::Clear => {
                let tile = TILE_PX as i32;
                // Beside the rock, so it is seen what goes.
                let foot = (x * tile + tile - 4, y * tile + tile - 1);
                Some(Seen {
                    what: What::Flag,
                    foot,
                    base: foot.1 as f32 / TILE,
                })
            }
            Job::Plant => {
                let s = sapling(sim, m.tile);
                Some(Seen::at(What::ToCome(s.look), &s))
            }
            // Drawn on the ground (`lots`), with pegs at the corners.
            Job::Dig | Job::Fill | Job::Level => None,
        }
    });
    let young = sim
        .land
        .planted()
        .filter(|&(t, g)| g == Growth::Sapling && near(t) && sim.land.mark_at(t).is_none());
    let stakes = young.map(|(t, _)| Seen::at(What::Stake, &sapling(sim, t)));
    let n = TILE_PX as i32;
    let pegs = corners(sim, &lots(sim, from, to))
        .into_iter()
        .map(|(x, y)| {
            let foot = (x * n, y * n);
            Seen {
                what: What::Peg,
                foot,
                base: (foot.1 + 2) as f32 / TILE,
            }
        });
    let heaps = sim.digs.heaps().iter().filter(|h| near(h.tile)).map(|h| {
        let foot = ((h.tile % w) as i32 * n + 8, (h.tile / w) as i32 * n + 14);
        Seen {
            what: What::Heap(h.earth.min(FULL_HEAP)),
            foot,
            base: foot.1 as f32 / TILE,
        }
    });
    marks.chain(stakes).chain(pegs).chain(heaps).collect()
}

struct Baked {
    tex: Texture2D,
    size: Vec2,
    foot: (i32, i32),
}

/// The pictures of all that, for one season.
#[derive(Default)]
pub struct MarkSprites {
    season: Option<Season>,
    baked: HashMap<What, Baked>,
}

impl MarkSprites {
    pub fn prepare(&mut self, season: Season) {
        if self.season == Some(season) {
            return;
        }
        self.season = Some(season);
        self.baked.clear();
        let looks = GROVE.iter().enumerate().flat_map(|(k, &species)| {
            let one = move |look| (What::ToCome(k * TREE_LOOKS + look), species, look);
            (0..TREE_LOOKS).map(one)
        });
        for (what, species, look) in looks {
            self.bake(what, land::sapling(species, look, season));
        }
        self.bake(What::Ribbon, land::ribbon());
        self.bake(What::Flag, land::flag());
        self.bake(What::Stake, land::stake());
        self.bake(What::Peg, land::peg());
        for k in 0..16 * land::BARE_LOOKS {
            let open = [0, 1, 2, 3].map(|side| k & (1 << side) != 0);
            self.bake(What::Bare(k), land::bare(open, k / 16));
        }
        for earth in 1..=FULL_HEAP {
            self.bake(What::Heap(earth), land::heap(earth));
        }
    }

    fn bake(&mut self, what: What, (c, foot): (Canvas, (i32, i32))) {
        let tex = Texture2D::from_rgba8(c.w as u16, c.h as u16, &c.rgba());
        tex.set_filter(FilterMode::Nearest);
        let size = vec2(c.w as f32, c.h as f32);
        self.baked.insert(what, Baked { tex, size, foot });
    }

    pub fn draw(&self, s: &Seen, cam: &Camera, screen: Vec2) {
        let solid = if matches!(s.what, What::ToCome(_)) {
            FAINT
        } else {
            1.0
        };
        self.draw_tinted(s, Color::new(1.0, 1.0, 1.0, solid), cam, screen);
    }

    fn draw_tinted(&self, s: &Seen, tint: Color, cam: &Camera, screen: Vec2) {
        let Some(b) = self.baked.get(&s.what) else {
            return;
        };
        let at = vec2((s.foot.0 - b.foot.0) as f32, (s.foot.1 - b.foot.1) as f32);
        let a = cam.on_pixel(at / TILE, screen);
        let params = DrawTextureParams {
            dest_size: Some(b.size * cam.scale / TILE),
            ..Default::default()
        };
        draw_texture_ex(&b.tex, a.x, a.y, tint, params);
    }

    /// What a click would ask for: the ground it is on lights up, red where
    /// it cannot be, and a sapling shows where it would go.
    pub fn draw_shape(&self, shape: &Shape, sim: &SimState, cam: &Camera, screen: Vec2) {
        let w = sim.world.width();
        let nw = vec2((shape.tile % w) as f32, (shape.tile / w) as f32);
        let a = cam.world_to_screen(nw, screen);
        let ok = shape.marked || shape.can.is_ok();
        let tint = match shape.job {
            // As it would look there.
            Job::Dig if ok && shape.to.is_some() => {
                let [r, g, b] = land::way_wash(Way::Down).0;
                Color::from_rgba(r, g, b, 255)
            }
            Job::Dig | Job::Fill | Job::Level if ok => {
                let [r, g, b] = land::string(shape.job);
                Color::from_rgba(r, g, b, 255)
            }
            _ => ground_tint(ok),
        };
        let ground = Color { a: 0.45, ..tint };
        draw_rectangle(a.x, a.y, cam.scale, cam.scale, ground);
        let to = shape.to.filter(|_| ok && !shape.marked);
        if let Some(way) = to.and_then(|to| way(sim, shape.tile, to)) {
            for ((x, y, w, h), [r, g, b]) in land::arrow(way) {
                let at = a + vec2(x as f32, y as f32) * cam.scale / TILE;
                let size = vec2(w as f32, h as f32) * cam.scale / TILE;
                draw_rectangle(at.x, at.y, size.x, size.y, Color::from_rgba(r, g, b, 255));
            }
        }
        if shape.job == Job::Plant && !shape.marked {
            let s = sapling(sim, shape.tile);
            let ok = shape.can.is_ok();
            let tint = if ok {
                Color::new(1.0, 1.0, 1.0, 0.8)
            } else {
                Color::new(1.0, 0.6, 0.6, 0.6)
            };
            self.draw_tinted(&Seen::at(What::ToCome(s.look), &s), tint, cam, screen);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrarium_core::SimConfig;
    use terrarium_core::passage::Object;

    /// A town with a pond of 3 by 2 asked for, and its north-west tile.
    fn with_pond() -> (SimConfig, SimState, u32) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        let (w, camp) = (sim.world.width(), sim.camp.tile);
        let pond = |t: u32| [0, 1, 2, w, w + 1, w + 2].map(|k| t + k);
        let mut near: Vec<u32> = (0..sim.world.len() as u32 - 2 * w).collect();
        near.sort_by_key(|&t| terrarium_core::camp::chebyshev(w, t, camp));
        for t in near {
            if pond(t).iter().all(|&t| sim.mark(t, Job::Dig, &cfg).is_ok()) {
                return (cfg, sim, t);
            }
            for t in pond(t) {
                sim.unmark(t);
            }
        }
        panic!("nowhere for a pond");
    }

    #[test]
    fn a_string_on_pegs_goes_around_what_is_to_be_dug() {
        let (_, mut sim, at) = with_pond();
        let all = (Vec2::ZERO, Vec2::splat(4096.0));
        let (x, y) = sim.world.xy(at as usize);
        let lots = lots(&sim, all.0, all.1);
        assert_eq!(lots.len(), 6);
        // North, south, west, and east: only the outside has a string.
        let sides = |k: usize| lots.iter().filter(|l| l.sides[k]).count();
        assert_eq!([0, 1, 2, 3].map(sides), [3, 3, 2, 2]);
        assert_eq!(lots[0].tile, (x as i32, y as i32));
        // A peg at each of the four corners, and nowhere else.
        let pegs = |sim: &SimState| {
            let seen = seen(sim, all.0, all.1).into_iter();
            let mut at: Vec<_> = seen
                .filter(|s| s.what == What::Peg)
                .map(|s| (s.foot.0 / TILE_PX as i32, s.foot.1 / TILE_PX as i32))
                .collect();
            at.sort_unstable();
            at
        };
        let (x, y) = (x as i32, y as i32);
        let corners = [(x, y), (x, y + 2), (x + 3, y), (x + 3, y + 2)];
        assert_eq!(pegs(&sim), corners);
        // With a corner tile gone there are six, and none of them twice.
        sim.unmark(at);
        assert_eq!(pegs(&sim).len(), 6);
    }

    #[test]
    fn a_heap_is_as_big_as_the_earth_in_it() {
        let (_, mut sim, at) = with_pond();
        let mut wide = 0;
        for _ in 0..6 {
            sim.pile_earth(at, 1);
            let Some(h) = sim.digs.heaps().first() else {
                continue;
            };
            let all = seen(&sim, Vec2::ZERO, Vec2::splat(4096.0));
            let heap = all.iter().find(|s| matches!(s.what, What::Heap(_)));
            let heap = heap.unwrap();
            let (x, y) = sim.world.xy(h.tile as usize);
            assert_eq!((heap.x() as u32, heap.base as u32), (x, y));
            let What::Heap(size) = heap.what else {
                unreachable!()
            };
            assert!(size > wide);
            wide = size;
        }
        assert!(wide > 2 && land::heap_w(wide) > land::heap_w(1));
        assert!((1..=99).all(|e| land::heap_w(e) <= land::HEAP_MOST));
    }

    #[test]
    fn each_mark_shows_where_it_was_made() {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        let all = |sim: &SimState| seen(sim, Vec2::ZERO, Vec2::splat(4096.0));
        assert!(all(&sim).is_empty());
        let w = sim.world.width();
        let camp = sim.camp.tile;
        let mut one = |job| {
            let mut near: Vec<u32> = (0..sim.world.len() as u32).collect();
            near.sort_by_key(|&t| terrarium_core::camp::chebyshev(w, t, camp));
            let t = near.into_iter().find(|&t| sim.mark(t, job, &cfg).is_ok());
            t.unwrap()
        };
        let (tree, rock, new) = (one(Job::Fell), one(Job::Clear), one(Job::Plant));
        let shown = all(&sim);
        assert_eq!(shown.len(), 3);
        for (tile, what) in [(tree, What::Ribbon), (rock, What::Flag)] {
            let s = shown.iter().find(|s| s.what == what).unwrap();
            let x = s.x() - (tile % w) as f32;
            let y = s.base - (tile / w) as f32;
            assert!(
                (0.0..=1.1).contains(&x) && (0.0..=1.1).contains(&y),
                "{s:?}"
            );
        }
        assert_eq!(sim.world.object_at(tree as usize), Some(Object::Tree));
        let to_come = |s: &&Seen| matches!(s.what, What::ToCome(_));
        assert_eq!(shown.iter().filter(to_come).count(), 1);
        // The ribbon hangs on the very tree, in front of it.
        let s = stand_at(&sim.world, Some(camp), (tree % w) as i32, (tree / w) as i32);
        let ribbon = shown.iter().find(|s| s.what == What::Ribbon).unwrap();
        assert_eq!(ribbon.foot, s.unwrap().foot);
        assert!(ribbon.base > s.unwrap().foot.1 as f32 / TILE);
        // Out of view, nothing of it is drawn.
        assert!(seen(&sim, vec2(-90.0, -90.0), vec2(-80.0, -80.0)).is_empty());
        // Planted, it is a real sapling by its stake, where the faint one was.
        let was = shown.iter().find(to_come).unwrap().foot;
        for _ in 0..3 * cfg.time.ticks_per_day {
            sim.camp.food = 400;
            sim.step(&cfg);
            if sim.land.mark_at(new).is_none() {
                break;
            }
        }
        let stake = all(&sim).into_iter().find(|s| s.what == What::Stake);
        assert_eq!(stake.unwrap().foot, was);
        let stood = stand_at(&sim.world, Some(camp), (new % w) as i32, (new / w) as i32);
        assert_eq!(stood.unwrap().stage, Stage::Sapling, "not a stump");
    }

    #[test]
    fn what_is_to_be_leveled_has_a_string_around_each_height_and_turns_bare() {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        let (w, camp) = (sim.world.width(), sim.camp.tile);
        let mut near: Vec<u32> = (0..sim.world.len() as u32 - w).collect();
        near.sort_by_key(|&t| terrarium_core::camp::chebyshev(w, t, camp));
        // Two tiles for the ground two steps down, or one, and one beside
        // them for another height.
        let at = near.into_iter().find(|&t| {
            let high = |t: u32| sim.world.level_at(t as usize) == 2;
            let all = [t, t + 1, t + 2];
            let ok = all.into_iter().all(high)
                && [(t, 0), (t + 1, 0), (t + 2, 1)]
                    .iter()
                    .all(|&(t, to)| sim.mark_level(t, to, &cfg).is_ok());
            if !ok {
                all.iter().for_each(|&t| {
                    sim.unmark(t);
                });
            }
            ok
        });
        let at = at.expect("high ground");
        let all = (Vec2::ZERO, Vec2::splat(4096.0));
        let found = lots(&sim, all.0, all.1);
        assert_eq!(found.len(), 3);
        // A string between the heights, seen from both.
        assert_eq!(found[0].sides, [true, true, true, false]);
        assert_eq!(found[1].sides, [true, true, false, true]);
        assert_eq!(found[2].sides, [true, true, true, true]);
        assert!(found.iter().all(|l| l.bare.is_none()));
        // An arrow on each of them says that they go down.
        assert!(found.iter().all(|l| l.way == Some(Way::Down)));
        let arrow = |l: &Lot| l.parts().filter(|p| p.1 == land::ARROW[0]).count();
        assert!(found.iter().all(|l| arrow(l) == 8));
        // Lighter than what is to be dug: it stays ground.
        let solid = |l: &Lot| l.parts().next().unwrap().2;
        let dig = Lot {
            job: Job::Dig,
            way: None,
            ..found[0]
        };
        assert!(solid(&found[0]) < solid(&dig));
        // Worked, it lies bare, and is no longer tinted.
        for _ in 0..20 * cfg.time.ticks_per_day {
            sim.camp.food = 400;
            sim.step(&cfg);
            let worked = |t| {
                let mark = sim.land.marks().iter().find(|m| m.tile == t);
                mark.is_some_and(|m| m.left == 0)
            };
            if worked(at) || worked(at + 1) {
                let bare = lots(&sim, all.0, all.1);
                let bare: Vec<&Lot> = bare.iter().filter(|l| l.bare.is_some()).collect();
                assert!(!bare.is_empty());
                assert!(bare.iter().all(|l| l.parts().all(|p| p.2 == 1.0)));
                return;
            }
        }
        panic!("nobody was at it");
    }
}
