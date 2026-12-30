//! What the player placed, on screen: which picture each thing gets, how it
//! joins its neighbors, its shadow and its light at night, and the thing in
//! hand. Every picture sits on one sheet, so a busy town draws from a single
//! texture.

use std::collections::HashMap;

use macroquad::prelude::*;
use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState};

use crate::art::bridges::{self, Style};
use crate::art::decor::{self, BEATS, DONE, Dress, E, FACE, Item, Light, N, S, W};
use crate::art::homes;
use crate::art::sheet::{Sheet, Slot};
use crate::art::stairs;
use crate::art::year::Look;
use crate::camera::{Camera, tile_at};
use crate::render::lod;
use crate::render::paint::TILE_PX;

const SHEET_SIZE: i32 = 1024;
const SHADOW: Color = Color::new(0.157, 0.243, 0.282, 0.2);
const GOOD: Color = Color::new(0.557, 0.878, 0.478, 1.0);
/// Seconds each picture of turning sails and running water shows.
const BEAT_SECONDS: f64 = 0.18;
pub const BAD: Color = Color::new(0.941, 0.416, 0.353, 1.0);

/// Something placed, ready to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    /// The placed thing's id (0 for the one in hand).
    pub id: u32,
    pub item: Item,
    /// The north-west tile it covers.
    pub tile: u32,
    pub turn: u8,
    pub joins: u8,
    /// How far along a town project, a bridge, or stairs are; `DONE` for all
    /// else.
    pub stage: u8,
    /// Tiles of water under a bridge.
    pub long: u8,
    /// Which picture of those that move.
    pub beat: u8,
    /// What a clock shows.
    pub time: (u8, u8),
    /// The middle of its south edge, in tiles.
    pub foot: Vec2,
}

impl Piece {
    pub fn new(id: u32, item: Item, tile: u32, turn: u8, w: u32) -> Piece {
        Piece {
            id,
            item,
            tile,
            turn,
            joins: 0,
            stage: DONE,
            long: 1,
            beat: 0,
            time: (0, 0),
            foot: Vec2::ZERO,
        }
        .over(1, w)
    }

    /// A bridge over `long` tiles of water.
    fn over(mut self, long: u8, w: u32) -> Piece {
        self.long = long;
        let (wide, deep) = self.size();
        let at = vec2((self.tile % w) as f32, (self.tile / w) as f32);
        self.foot = at + vec2(wide as f32 * 0.5, deep as f32);
        self
    }

    /// Tiles wide and deep.
    pub fn size(&self) -> (i32, i32) {
        let long = i32::from(self.long);
        match self.item.size(self.turn) {
            _ if !self.item.bridge() => self.item.size(self.turn),
            (1, wide) => (long, wide),
            (wide, _) => (wide, long),
        }
    }

    fn dress(&self, look: Look) -> Dress {
        Dress {
            turn: self.turn,
            joins: self.joins,
            stage: self.stage,
            long: self.long,
            beat: self.beat,
            ..Dress::new(look)
        }
    }

    fn key(&self) -> Key {
        // Nothing that joins is a bridge.
        let joins = if self.item.bridge() {
            self.long
        } else {
            self.joins
        };
        Key::Placed(self.item, self.turn, joins, self.stage, self.beat)
    }

    /// What stands before those on a bridge or stairs.
    fn over_key(&self) -> Key {
        Key::Over(self.item, self.turn, self.long, self.stage)
    }

    /// Where on the ground what stands before those on a way stands: in
    /// front of anybody on it, and behind whoever passes south of it.
    pub fn over_base(&self) -> f32 {
        self.foot.y + 0.1
    }

    fn moves(&self) -> bool {
        self.stage == DONE && self.item.moves()
    }

    fn tells_time(&self) -> bool {
        self.stage == DONE && self.item == Item::ClockTower
    }
}

/// What a clock shows `minute` minutes into the day: the hour (0 to 11) and
/// the last five minutes gone by.
fn clock(minute: u32) -> (u8, u8) {
    ((minute / 60 % 12) as u8, (minute % 60 / 5 * 5) as u8)
}

/// How far along a project is that cost `paid` so far.
fn stage(item: u16, paid: u32, cfg: &SimConfig) -> u8 {
    let thing = cfg.catalog.thing(item);
    let Some(t) = thing.filter(|t| t.in_parts()) else {
        return DONE;
    };
    let part = u64::from(paid) * u64::from(DONE) / u64::from(t.price.max(1));
    part.min(u64::from(DONE)) as u8
}

/// The thing in hand (an item, tile, and turn) as it would stand: a new
/// project as it will be one day, a site being moved (`moving`) as it is.
pub fn held(
    sim: &SimState,
    cfg: &SimConfig,
    (item, tile, turn): (u16, u32, u8),
    moving: Option<u32>,
) -> Option<Piece> {
    let was = sim.overseer.placed.iter().find(|p| Some(p.id) == moving);
    let w = sim.world.width();
    // Where it cannot go it looks as if it went over a small river.
    let long = sim.bridge_long(item, tile, turn, cfg).unwrap_or(HELD);
    let mut p = Piece::new(0, Item::of(item)?, tile, turn, w).over(long, w);
    p.stage = was.map_or(DONE, |w| stage(w.item, w.paid, cfg));
    p.time = clock(sim.calendar(cfg).minute_of_day);
    Some(p)
}

/// A bridge in hand is this long where there is nothing for it to go over.
pub const HELD: u8 = 3;

/// Keep the sails turning and the water running.
pub fn stir(pieces: &mut [Piece], t: f64) {
    let beat = ((t / BEAT_SECONDS) as u64 % u64::from(BEATS)) as u8;
    for p in pieces.iter_mut().filter(|p| p.moves()) {
        p.beat = beat;
    }
}

/// Everything placed, in the order it was, except `hidden` (the thing being
/// moved). `hand` (an item, tile, and turn) joins in as if it were there, so
/// its neighbors reach out to it; it comes last, with id 0.
pub fn pieces(
    sim: &SimState,
    cfg: &SimConfig,
    hidden: Option<u32>,
    hand: Option<(u16, u32, u8)>,
) -> Vec<Piece> {
    let w = sim.world.width();
    let time = clock(sim.calendar(cfg).minute_of_day);
    let mut out: Vec<Piece> = sim
        .overseer
        .placed
        .iter()
        .filter(|p| Some(p.id) != hidden && cfg.catalog.thing(p.item).is_some())
        .filter_map(|p| {
            let long = sim.bridge_long(p.item, p.tile, p.turn, cfg).unwrap_or(1);
            Some(Piece {
                stage: stage(p.item, p.paid, cfg),
                time,
                ..Piece::new(p.id, Item::of(p.item)?, p.tile, p.turn, w).over(long, w)
            })
        })
        .collect();
    out.extend(hand.and_then(|hand| held(sim, cfg, hand, hidden)));
    let joining = out.iter().filter(|p| p.item.joins());
    let on: HashMap<u32, Item> = joining.map(|p| (p.tile, p.item)).collect();
    for p in out.iter_mut().filter(|p| p.item.joins()) {
        let x = p.tile % w;
        // Nothing goes on across a ledge nobody can step over.
        let meets = |t: Option<u32>| {
            t.is_some_and(|t| {
                on.get(&t).is_some_and(|&o| p.item.meets(o))
                    && sim.world.step_ok(p.tile as usize, t as usize)
            })
        };
        let sides = [
            (N, p.tile.checked_sub(w)),
            (E, (x + 1 < w).then(|| p.tile + 1)),
            (S, Some(p.tile + w)),
            (W, (x > 0).then(|| p.tile - 1)),
        ];
        let met = sides.into_iter().filter(|&(_, t)| meets(t));
        p.joins = met.map(|(side, _)| side).sum();
    }
    out
}

/// A picture on the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Key {
    /// An item, its turn and joins (how long a bridge is), its stage, and its
    /// beat.
    Placed(Item, u8, u8, u8, u8),
    /// What is before those on a bridge: its turn, how long it is, and its
    /// stage.
    Over(Item, u8, u8, u8),
    /// What the clock tower shows.
    Face((u8, u8)),
}

#[derive(Clone, Debug, Default)]
struct Extra {
    foot: (i32, i32),
    tall: i32,
    lights: Vec<Light>,
}

/// Where on the screen the picture of `p` goes: `foot` is the texel of the
/// last row of its footprint, `size` the picture in texels.
fn on_screen(p: &Piece, foot: (i32, i32), size: Vec2, cam: &Camera, screen: Vec2) -> Rect {
    let foot = vec2(foot.0 as f32, foot.1 as f32 + 1.0);
    let t = TILE_PX as f32;
    // Both corners land on whole pixels, so neighbors share an edge.
    let a = p.foot - foot / t;
    let b = cam.on_pixel(a + size / t, screen);
    let a = cam.on_pixel(a, screen);
    Rect::new(a.x, a.y, b.x - a.x, b.y - a.y)
}

/// The light around `p`, whose own picture has this `foot` and `size`.
fn rim_on_screen(p: &Piece, foot: (i32, i32), size: Vec2, cam: &Camera, screen: Vec2) -> Rect {
    let rim = homes::RIM;
    let foot = (foot.0 + rim, foot.1 + rim);
    on_screen(p, foot, size + 2.0 * rim as f32, cam, screen)
}

pub struct DecorSprites {
    look: Option<Look>,
    sheet: Sheet<Key>,
    extra: HashMap<Key, Extra>,
    texture: Option<Texture2D>,
    /// Whether they are drawn smoothly.
    soft: bool,
    /// The light around what was asked for.
    rims: HashMap<Key, Texture2D>,
}

impl Default for DecorSprites {
    fn default() -> Self {
        DecorSprites {
            look: None,
            sheet: Sheet::new(SHEET_SIZE, SHEET_SIZE),
            extra: HashMap::new(),
            texture: None,
            soft: false,
            rims: HashMap::new(),
        }
    }
}

impl DecorSprites {
    /// Put every picture `pieces` need on the sheet.
    pub fn prepare(&mut self, look: Look, pieces: &[Piece]) {
        if self.look != Some(look) {
            self.sheet = Sheet::new(SHEET_SIZE, SHEET_SIZE);
            self.extra.clear();
            self.rims.clear();
            self.look = Some(look);
        }
        for p in pieces {
            let face = Key::Face(p.time);
            if p.tells_time() && self.sheet.get(&face).is_none() {
                let c = decor::clock_face(look.season(), p.time);
                self.sheet
                    .insert_with(face, c.w, c.h, |s, x, y| s.draw(&c, x, y));
            }
            if self.extra.contains_key(&p.key()) {
                continue;
            }
            // Every picture of what moves at once, so none is late.
            let beats = if p.moves() { BEATS } else { 1 };
            let dress = p.dress(look);
            // What is being built counts as whole, so its panel stays put.
            let whole = Dress {
                stage: DONE,
                ..dress
            };
            let tall = decor::tall(p.item, whole);
            if let Some(all) = decor::halves(p.item, dress) {
                let keys = [p.key(), p.over_key()];
                for (key, a) in keys.into_iter().zip(all) {
                    let c = &a.canvas;
                    self.sheet
                        .insert_with(key, c.w, c.h, |s, x, y| s.draw(c, x, y));
                    let extra = Extra {
                        foot: a.foot,
                        tall,
                        lights: a.lights,
                    };
                    self.extra.insert(key, extra);
                }
                continue;
            }
            for beat in 0..beats {
                let p = Piece { beat, ..*p };
                let a = decor::bake(p.item, Dress { beat, ..dress });
                let c = &a.canvas;
                self.sheet
                    .insert_with(p.key(), c.w, c.h, |s, x, y| s.draw(c, x, y));
                let extra = Extra {
                    foot: a.foot,
                    tall,
                    lights: a.lights,
                };
                self.extra.insert(p.key(), extra);
            }
        }
    }

    /// Paint the light around `p`, once a day.
    pub fn prepare_rim(&mut self, p: &Piece) {
        let Some(look) = self.look else { return };
        self.rims.entry(p.key()).or_insert_with(|| {
            let c = homes::rim(&decor::bake(p.item, p.dress(look)).canvas);
            let t = Texture2D::from_rgba8(c.w as u16, c.h as u16, &c.rgba());
            t.set_filter(FilterMode::Nearest);
            t
        });
    }

    /// The light around `p`, to stand behind it.
    pub fn draw_rim(&self, p: &Piece, cam: &Camera, screen: Vec2) {
        let key = p.key();
        let (Some(tex), Some(slot)) = (self.rims.get(&key), self.sheet.get(&key)) else {
            return;
        };
        let Some(extra) = self.extra.get(&key) else {
            return;
        };
        let size = vec2(slot.w as f32, slot.h as f32);
        let r = rim_on_screen(p, extra.foot, size, cam, screen);
        let params = DrawTextureParams {
            dest_size: Some(r.size()),
            ..Default::default()
        };
        draw_texture_ex(tex, r.x, r.y, WHITE, params);
    }

    /// Send new pictures to the GPU.
    pub fn upload(&mut self) {
        if !self.sheet.take_dirty() {
            return;
        }
        let c = self.sheet.canvas();
        let bytes = c.rgba();
        match &self.texture {
            Some(t) => t.update_from_bytes(c.w as u32, c.h as u32, &bytes),
            None => {
                let t = Texture2D::from_rgba8(c.w as u16, c.h as u16, &bytes);
                t.set_filter(FilterMode::Nearest);
                self.texture = Some(t);
            }
        }
    }

    /// As sharp or as smooth as the ground they are on.
    pub fn soften(&mut self, cam: &Camera) {
        if let Some(t) = &self.texture {
            t.set_filter(lod::filter(cam.real_scale()));
            self.soft = lod::is_soft(cam.real_scale());
        }
    }

    fn blit(&self, slot: Slot, r: Rect, tint: Color) {
        let Some(tex) = &self.texture else {
            return;
        };
        // Smoothed, the outermost texels would mix with the gap around them,
        // and paths come apart.
        let k = if self.soft { 0.5 } else { 0.0 };
        let own = source(slot);
        let own = Rect::new(own.x + k, own.y + k, own.w - 2.0 * k, own.h - 2.0 * k);
        draw_texture_ex(
            tex,
            r.x,
            r.y,
            tint,
            DrawTextureParams {
                dest_size: Some(r.size()),
                source: Some(own),
                ..Default::default()
            },
        );
    }

    /// Of a bridge or stairs, what people walk on: the rest is drawn by `draw_over`,
    /// after them.
    pub fn draw(&self, p: &Piece, tint: Color, cam: &Camera, screen: Vec2) {
        self.draw_key(p, p.key(), tint, cam, screen);
    }

    /// What stands before those on a bridge or stairs.
    pub fn draw_over(&self, p: &Piece, tint: Color, cam: &Camera, screen: Vec2) {
        self.draw_key(p, p.over_key(), tint, cam, screen);
    }

    fn draw_key(&self, p: &Piece, key: Key, tint: Color, cam: &Camera, screen: Vec2) {
        let (Some(slot), Some(extra)) = (self.sheet.get(&key), self.extra.get(&key)) else {
            return;
        };
        let size = vec2(slot.w as f32, slot.h as f32);
        let r = on_screen(p, extra.foot, size, cam, screen);
        self.blit(slot, r, tint);
        if p.tells_time()
            && let Some(face) = self.sheet.get(&Key::Face(p.time))
        {
            let (unit, (x, y, size)) = (r.size() / size, FACE);
            let at = r.point() + vec2(x as f32, y as f32) * unit;
            let size = Vec2::splat(size as f32) * unit;
            self.blit(face, Rect::new(at.x, at.y, size.x, size.y), tint);
        }
    }

    /// The middle of the top of the picture of `p`, in tiles; of a project,
    /// where it will be once it is done.
    pub fn top(&self, p: &Piece) -> Vec2 {
        let up = self.extra.get(&p.key()).map_or(0, |e| e.tall);
        p.foot - vec2(0.0, up as f32 / TILE_PX as f32)
    }

    /// The thing in hand where it would go, over the tiles it would cover.
    pub fn draw_ghost(&self, p: &Piece, ok: bool, cam: &Camera, screen: Vec2) {
        draw_ground(p, ok, cam, screen);
        let tint = if ok { GOOD } else { BAD };
        let ink = |c: f32| 0.7 + 0.3 * c;
        let tint = Color::new(ink(tint.r), ink(tint.g), ink(tint.b), 0.8);
        self.draw(p, tint, cam, screen);
        if p.item.way() {
            self.draw_over(p, tint, cam, screen);
        }
    }

    /// The lights `p` gives off: where, in tiles, and how far they reach.
    pub fn lights(&self, p: &Piece) -> Vec<(Vec2, f32)> {
        let key = if p.item.way() { p.over_key() } else { p.key() };
        let Some(extra) = self.extra.get(&key) else {
            return Vec::new();
        };
        let (t, (fx, fy)) = (TILE_PX as f32, extra.foot);
        let at = |x: i32, y: i32| p.foot + vec2((x - fx) as f32, (y - fy) as f32) / t;
        let lights = extra.lights.iter();
        lights.map(|&(x, y, r)| (at(x, y), r as f32 / t)).collect()
    }
}

/// The texels of `slot`, a hair inside its edges: where the edge of a
/// picture falls on the middle of a pixel, the next texel over must not show.
fn source(slot: Slot) -> Rect {
    let hair = 0.02;
    Rect::new(
        slot.x as f32 + hair,
        slot.y as f32 + hair,
        slot.w as f32 - 2.0 * hair,
        slot.h as f32 - 2.0 * hair,
    )
}

/// The shadow of a piece of fence or hedge: one strip that runs on from
/// piece to piece. Left, top, right, and bottom, in texels from its foot.
fn strip(joins: u8) -> [f32; 4] {
    let (west, east) = (joins & W != 0, joins & E != 0);
    let left = if west { -8.0 } else { -3.0 };
    let right = if east { 8.0 } else { 5.0 };
    [left, -4.0, right, 1.0]
}

/// The soft shadow under whatever stands, drawn before anything that does.
pub fn draw_shadow(p: &Piece, cam: &Camera, screen: Vec2) {
    let t = TILE_PX as f32;
    if p.item.joins() {
        let [x0, y0, x1, y1] = strip(p.joins);
        let at = |x: f32, y: f32| cam.on_pixel(p.foot + vec2(x, y) / t, screen);
        let (a, b) = (at(x0, y0), at(x1, y1));
        draw_rectangle(a.x, a.y, b.x - a.x, b.y - a.y, SHADOW);
        return;
    }
    let unit = cam.scale / t;
    let (wide, _) = p.size();
    let c = cam.world_to_screen(p.foot, screen) + vec2(2.0, -3.0) * unit;
    let most = if p.item.stall() { 22.0 } else { 14.0 };
    let half = (wide as f32 * 8.0 - 1.0).min(most) * unit;
    draw_ellipse(c.x, c.y, half, 3.0 * unit, 0.0, SHADOW);
}

/// How far from where they are somebody at `p` (in tiles) is drawn because
/// they walk over one of the bridges among `placed`: between its rails, and as
/// high as its deck is there. So with stairs that go east or west.
pub fn on_deck(placed: &[Piece], p: Vec2) -> Vec2 {
    /// Tiles of either bank over which they fall in.
    const EASE: f32 = 0.75;
    let done = || placed.iter().filter(|b| b.stage == DONE);
    let sideways = done().filter(|b| b.item.stairs() && b.turn % 2 == 1);
    for s in sideways {
        // Out from the lip, which is in the middle of it.
        let out = p.x - s.foot.x;
        let out = if s.turn == 1 { -out } else { out };
        if (0.0..1.0).contains(&(s.foot.y - p.y)) && out.abs() < 2.5 {
            let up = stairs::lift(out * TILE_PX as f32) / TILE_PX as f32;
            return vec2(0.0, -up);
        }
    }
    let bridges = done();
    for (b, style) in bridges.filter_map(|b| Some((b, Style::of(b.item)?))) {
        let (wide, deep) = b.size();
        let half = vec2(wide as f32, deep as f32) * 0.5;
        // From the middle of the deck.
        let off = p - (b.foot - vec2(0.0, half.y));
        let ns = b.turn % 2 == 1;
        let (along, across) = if ns { (off.y, off.x) } else { (off.x, off.y) };
        let (long, lane) = if ns {
            (half.y, half.x)
        } else {
            (half.x, half.y)
        };
        let past = along.abs() - long;
        if past >= EASE || across.abs() > lane {
            continue;
        }
        let on = (1.0 - past.max(0.0) / EASE).min(1.0);
        if ns {
            return vec2(-0.36 * across * on, 0.0);
        }
        let x = ((along + long) * TILE_PX as f32) as i32 + bridges::LAND;
        let up = bridges::lift(style, b.long.into(), x) as f32 / TILE_PX as f32;
        return vec2(0.0, (-0.4 * across - 0.15) * on - up);
    }
    Vec2::ZERO
}

/// No picture is taller than this many tiles: the windmill's sails.
const TALLEST: f32 = 5.5;

/// Whether any of `p` can be seen between `min` and `max` (in tiles).
pub fn in_view(p: &Piece, min: Vec2, max: Vec2) -> bool {
    // A bridge reaches onto both banks, and stairs out from their ledge.
    let (wide, deep) = p.size();
    let side = (wide as f32 * 0.5 + 1.0).max(2.0);
    let (up, down) = if p.item.way() {
        (deep as f32 + 2.5, 1.0)
    } else {
        (TALLEST, 0.0)
    };
    p.foot.x + side >= min.x
        && p.foot.x - side <= max.x
        && p.foot.y + down >= min.y
        && p.foot.y - up <= max.y
}

/// The placed thing a click at `at` (in tiles) means: what is on that tile,
/// or else the nearest one to the south whose picture reaches up that far.
pub fn pick(sim: &SimState, cfg: &SimConfig, at: Vec2) -> Option<u32> {
    let (w, h) = (sim.world.width(), sim.world.height());
    let tile = tile_at(at, w, h)?;
    if let Some(p) = sim.placed_at(tile, cfg) {
        return Some(p.id);
    }
    // What stands deeper than its first row reaches up from farther south.
    let south = (1..=TALLEST as u32)
        .map(|d| tile + d * w)
        .filter(|&t| t < w * h);
    south.into_iter().find_map(|t| {
        let p = sim.placed_at(t, cfg)?;
        let item = Item::of(p.item).filter(|i| !i.flat())?;
        let foot = Piece::new(p.id, item, p.tile, p.turn, w).foot;
        let dress = Dress {
            turn: p.turn,
            stage: stage(p.item, p.paid, cfg),
            ..Dress::new(Season::Summer)
        };
        let tall = decor::tall(item, dress);
        let up = (foot.y - at.y) * TILE_PX as f32;
        (up <= tall as f32).then_some(p.id)
    })
}

/// The color of ground where something can go, or cannot.
pub fn ground_tint(ok: bool) -> Color {
    if ok { GOOD } else { BAD }
}

/// The tiles under `p`, tinted to show whether it can go there.
fn draw_ground(p: &Piece, ok: bool, cam: &Camera, screen: Vec2) {
    let (wide, deep) = p.size();
    let size = vec2(wide as f32, deep as f32);
    let a = cam.world_to_screen(p.foot - vec2(size.x * 0.5, size.y), screen);
    let tint = if ok { GOOD } else { BAD };
    let (w, h) = (size.x * cam.scale, size.y * cam.scale);
    draw_rectangle(a.x, a.y, w, h, Color { a: 0.45, ..tint });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;
    use terrarium_core::catalog::Sale;
    use terrarium_core::overseer::Placed;

    /// A town with a full wallet, and everything for sale.
    #[test]
    fn a_picture_shows_none_of_its_neighbors_on_the_sheet() {
        let (x, y, w, h) = (32, 64, 16, 24);
        let r = source(Slot { x, y, w, h });
        assert!(r.x > 32.0 && r.y > 64.0 && r.right() < 48.0 && r.bottom() < 88.0);
        assert!(r.w > 15.9 && r.h > 23.9);
    }

    #[test]
    fn the_shadow_of_a_fence_runs_on_from_piece_to_piece() {
        let t = TILE_PX as f32;
        let [.., right, bottom] = strip(E);
        let [left, top, ..] = strip(W);
        assert_eq!(right, left + t, "no gap and no overlap");
        assert_eq!(strip(E | W), [left, top, right, bottom]);
        // An end stops about where its post does.
        assert!(strip(W)[2] < right && strip(E)[0] > left);
        // Up and down, each post has its own.
        let [x0, y0, x1, y1] = strip(N | S);
        assert!(x1 - x0 < t * 0.6 && y1 - y0 < t);
    }

    #[test]
    fn the_top_of_a_picture_is_its_own() {
        let mut d = DecorSprites::default();
        let [path, lamp] = [1, 8].map(|id| {
            let p = Piece::new(0, Item::of(id).unwrap(), 4050, 0, 100);
            d.prepare(Season::Summer.into(), &[p]);
            p.foot.y - d.top(&p).y
        });
        assert!((0.9..=1.0).contains(&path), "{path}");
        assert!((1.75..3.0).contains(&lamp), "{lamp}");
    }

    /// A project's panel stays where it is while the building grows.
    #[test]
    fn the_top_of_a_project_is_where_it_will_be_when_it_is_done() {
        let mut d = DecorSprites::default();
        for item in decor::PROJECTS {
            let tops = (0..=DONE).map(|stage| {
                let p = Piece {
                    stage,
                    ..Piece::new(1, item, 4050, 0, 100)
                };
                d.prepare(Season::Summer.into(), &[p]);
                d.top(&p)
            });
            let tops: Vec<Vec2> = tops.collect();
            assert!(tops.iter().all(|&t| t == tops[3]), "{item:?} {tops:?}");
        }
    }

    #[test]
    fn the_light_around_a_thing_stands_right_behind_it() {
        let p = Piece::new(1, Item::Swing, 100, 0, 64);
        let cam = Camera {
            center: p.foot,
            scale: 32.0,
            dpi: 1.0,
        };
        let screen = vec2(800.0, 600.0);
        let a = decor::bake(p.item, Dress::new(Season::Summer));
        let size = vec2(a.canvas.w as f32, a.canvas.h as f32);
        let own = on_screen(&p, a.foot, size, &cam, screen);
        let rim = rim_on_screen(&p, a.foot, size, &cam, screen);
        assert!(own.center().distance(rim.center()) <= 1.0);
        let texel = cam.scale / TILE_PX as f32;
        assert!((rim.w - own.w - 2.0 * homes::RIM as f32 * texel).abs() <= 1.0);
    }

    /// Tiles of a path side by side meet on the same pixel at every zoom:
    /// no line of ground shows between them.
    #[test]
    fn neighbors_meet_without_a_gap() {
        let screen = vec2(1919.0, 1080.0);
        let size = vec2(16.0, 16.0);
        for k in 0..400 {
            let k = k as f32;
            let at = vec2(50.0 + k * 0.013, 40.0 + k * 0.029);
            let cam = Camera::new(at, 8.0 + k * 0.17);
            let [a, east, south] = [0, 1, 100].map(|d| {
                let p = Piece::new(0, Item::of(1).unwrap(), 4050 + d, 0, 100);
                on_screen(&p, (8, 15), size, &cam, screen)
            });
            assert_eq!(a.right(), east.x, "scale {}", cam.scale);
            assert_eq!(a.bottom(), south.y, "scale {}", cam.scale);
            assert!((a.w - cam.scale).abs() <= 1.0);
        }
    }

    fn town() -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        sim.overseer.grant(90_000, &cfg.economy);
        sim.overseer.owned = cfg.catalog.things.iter().map(|t| t.id).collect();
        (cfg, sim)
    }

    /// The first of `n` tiles in a row where `item` can go.
    fn row(sim: &mut SimState, cfg: &SimConfig, item: u16, n: u32) -> u32 {
        let (camp, w) = (sim.camp.tile, sim.world.width());
        (0..40 * w)
            .map(|k| camp - 20 * w + k)
            .find(|&t| (0..n).all(|d| sim.can_place(item, t + d, 0, None, cfg).is_ok()))
            .unwrap()
    }

    fn id(cfg: &SimConfig, key: &str) -> u16 {
        cfg.catalog.things.iter().find(|t| t.key == key).unwrap().id
    }

    #[test]
    fn paths_reach_out_to_their_neighbors_and_to_the_one_in_hand() {
        let (cfg, mut sim) = town();
        let (dirt, brick) = (id(&cfg, "dirt_path"), id(&cfg, "brick_path"));
        let t = row(&mut sim, &cfg, dirt, 3);
        let a = sim.place(dirt, t, 0, &cfg).unwrap();
        sim.place(brick, t + 1, 0, &cfg).unwrap();
        let joins = |v: &[Piece]| v.iter().map(|p| p.joins).collect::<Vec<_>>();
        assert_eq!(joins(&pieces(&sim, &cfg, None, None)), [E, W]);
        let with = pieces(&sim, &cfg, None, Some((dirt, t + 2, 0)));
        assert_eq!(joins(&with), [E, W | E, W]);
        assert_eq!((with[2].id, with[2].tile), (0, t + 2));
        let moving = pieces(&sim, &cfg, Some(a), None);
        assert_eq!(joins(&moving), [0], "the one being moved is not there");
    }

    /// Where nobody can step from one to the other, a path does not go on.
    #[test]
    fn paths_do_not_reach_across_a_ledge() {
        let (cfg, mut sim) = town();
        let w = sim.world.width();
        let camp = sim.camp.tile;
        let ledge = (0..60 * 60)
            .map(|k| camp - 30 * w - 30 + k / 60 * w + k % 60)
            .find(|&t| {
                let (a, b) = (t as usize, t as usize + 1);
                sim.world.level_at(a) != sim.world.level_at(b)
                    && [t, t + 1]
                        .iter()
                        .all(|&t| sim.can_place(1, t, 0, None, &cfg).is_ok())
            });
        let t = ledge.expect("a ledge with room on both sides");
        sim.place(1, t, 0, &cfg).unwrap();
        sim.place(1, t + 1, 0, &cfg).unwrap();
        let joins: Vec<u8> = pieces(&sim, &cfg, None, None)
            .iter()
            .map(|p| p.joins)
            .collect();
        assert_eq!(joins, [0, 0]);
    }

    #[test]
    fn a_thing_stands_on_the_middle_of_its_south_edge() {
        let (cfg, mut sim) = town();
        let table = id(&cfg, "picnic_table");
        let t = row(&mut sim, &cfg, table, 1);
        sim.place(table, t, 0, &cfg).unwrap();
        let w = sim.world.width();
        let (x, y) = ((t % w) as f32, (t / w) as f32);
        let p = pieces(&sim, &cfg, None, None)[0];
        let want = (Item::PicnicTable, vec2(x + 1.0, y + 2.0));
        assert_eq!((p.item, p.foot), want);
    }

    #[test]
    fn a_click_picks_what_is_under_it_and_the_tops_of_tall_things() {
        let (cfg, mut sim) = town();
        let (lamp, path) = (id(&cfg, "lamp"), id(&cfg, "dirt_path"));
        let w = sim.world.width();
        let t = row(&mut sim, &cfg, lamp, 1);
        let n = sim.place(lamp, t, 0, &cfg).unwrap();
        let at = vec2((t % w) as f32 + 0.5, (t / w) as f32 + 0.5);
        assert_eq!(pick(&sim, &cfg, at), Some(n));
        assert_eq!(pick(&sim, &cfg, at - vec2(0.0, 1.0)), Some(n), "its top");
        assert_eq!(pick(&sim, &cfg, at + vec2(0.0, 1.0)), None);
        assert_eq!(pick(&sim, &cfg, at - vec2(0.0, 4.0)), None);
        assert_eq!(pick(&sim, &cfg, vec2(-3.0, -3.0)), None);
        sim.take_away(n, &cfg);
        let p = sim.place(path, t, 0, &cfg).unwrap();
        assert_eq!(pick(&sim, &cfg, at), Some(p));
        assert_eq!(pick(&sim, &cfg, at - vec2(0.0, 1.0)), None, "lies flat");
    }

    #[test]
    fn everything_for_sale_fits_on_the_sheet_in_every_season() {
        let cfg = SimConfig::embedded().unwrap();
        let mut all = Vec::new();
        for item in cfg.catalog.things.iter().filter_map(|t| Item::of(t.id)) {
            let joins = if item.joins() { 16 } else { 1 };
            for turn in 0..item.turns() {
                all.extend((0..joins).map(|joins| Piece {
                    joins,
                    ..Piece::new(1, item, 0, turn, 10)
                }));
            }
        }
        // Everything a town project can look like, and the clock all day.
        for item in decor::PROJECTS {
            for stage in 0..decor::DONE {
                all.push(Piece {
                    stage,
                    ..Piece::new(1, item, 0, 0, 10)
                });
            }
        }
        for minute in (0..720).step_by(5) {
            all.push(Piece {
                time: clock(minute),
                ..Piece::new(1, Item::ClockTower, 0, 0, 10)
            });
        }
        assert!(all.len() > 270, "{}", all.len());
        for season in crate::art::kit::SEASONS {
            let mut d = DecorSprites::default();
            d.prepare(season.into(), &all);
            let there = |p: &Piece| d.sheet.get(&p.key());
            assert!(all.iter().all(|p| there(p).is_some()), "{season:?}");
            let face = |p: &Piece| d.sheet.get(&Key::Face(p.time)).is_some();
            assert!(all.iter().all(|p| !p.tells_time() || face(p)), "{season:?}");
            for beat in 0..decor::BEATS {
                for item in [Item::Windmill, Item::Fountain] {
                    let p = Piece {
                        beat,
                        ..Piece::new(1, item, 0, 0, 10)
                    };
                    assert!(there(&p).is_some(), "{item:?} {beat} {season:?}");
                }
            }
        }
    }

    #[test]
    fn a_project_looks_as_far_along_as_it_is_paid() {
        let (cfg, mut sim) = town();
        let fountain = id(&cfg, "fountain");
        let t = row(&mut sim, &cfg, fountain, 1);
        let n = sim.place(fountain, t, 0, &cfg).unwrap();
        let stage = |sim: &SimState| pieces(sim, &cfg, None, None)[0].stage;
        assert_eq!(stage(&sim), 0, "only the site");
        for (pay, want) in [(166, 0), (1, 1), (166, 1), (1, 2), (165, 2), (1, 3)] {
            sim.pay_towards(n, pay, &cfg).unwrap();
            assert_eq!(stage(&sim), want, "after {pay} more");
        }
        // Everything bought outright is whole.
        let lamp = id(&cfg, "lamp");
        let t = row(&mut sim, &cfg, lamp, 1);
        sim.place(lamp, t, 0, &cfg).unwrap();
        assert_eq!(pieces(&sim, &cfg, None, None)[1].stage, decor::DONE);
    }

    /// In hand, a new project shows what it will be, and a site being moved
    /// what it is.
    #[test]
    fn a_project_in_hand_shows_how_far_along_it_is() {
        let (cfg, mut sim) = town();
        let fountain = id(&cfg, "fountain");
        let new = held(&sim, &cfg, (fountain, 4050, 0), None).unwrap();
        assert_eq!((new.id, new.stage), (0, decor::DONE));
        let t = row(&mut sim, &cfg, fountain, 1);
        let n = sim.place(fountain, t, 0, &cfg).unwrap();
        sim.pay_towards(n, 200, &cfg).unwrap();
        let moved = held(&sim, &cfg, (fountain, t + 1, 0), Some(n)).unwrap();
        assert_eq!((moved.stage, moved.tile), (1, t + 1));
        let with = pieces(&sim, &cfg, Some(n), Some((fountain, t + 1, 0)));
        assert_eq!(with, [moved]);
    }

    #[test]
    fn finished_sails_turn_and_the_clock_follows_the_day() {
        assert_eq!(clock(0), (0, 0));
        assert_eq!(clock(9 * 60 + 44), (9, 40));
        assert_eq!(clock(13 * 60 + 5), (1, 5));
        assert_eq!(clock(1_439), (11, 55));
        let at = |item, stage| Piece {
            stage,
            ..Piece::new(1, item, 5, 0, 100)
        };
        let mut all = [
            at(Item::Windmill, 3),
            at(Item::Windmill, 2),
            at(Item::Lamp, 3),
        ];
        let mut beats = std::collections::HashSet::new();
        for k in 0..200 {
            stir(&mut all, f64::from(k) * 0.05);
            assert_eq!((all[1].beat, all[2].beat), (0, 0), "nothing to move");
            assert!(all[0].beat < decor::BEATS);
            beats.insert(all[0].beat);
        }
        assert_eq!(beats.len(), usize::from(decor::BEATS));
        assert!(at(Item::ClockTower, 3).tells_time());
        assert!(!at(Item::ClockTower, 2).tells_time() && !at(Item::Lamp, 3).tells_time());
    }

    #[test]
    fn whoever_crosses_a_bridge_walks_between_its_rails() {
        for item in decor::BRIDGES {
            for (turn, long) in [(0, 1), (0, 3), (1, 3), (0, 5)] {
                let at = 20 * 64 + 20;
                let whole = Piece::new(1, item, at, turn, 64).over(long, 64);
                assert_eq!(
                    whole.size(),
                    [(long.into(), 2), (2, long.into())][usize::from(turn)]
                );
                let (wide, deep) = whole.size();
                let on = |x: f32, y: f32| on_deck(&[whole], vec2(20.0 + x, 20.0 + y));
                // Along either lane from bank to bank, in small steps.
                for lane in [0.5, 1.5] {
                    let n = i32::from(long);
                    let along: Vec<Vec2> = (-20..=(n + 2) * 10)
                        .map(|k| k as f32 * 0.1)
                        .map(|k| if turn == 1 { on(lane, k) } else { on(k, lane) })
                        .collect();
                    assert_eq!((along[0], along[along.len() - 1]), (Vec2::ZERO, Vec2::ZERO));
                    let jump = along
                        .windows(2)
                        .map(|p| p[0].distance(p[1]))
                        .fold(0.0, f32::max);
                    assert!(jump < 0.2, "{item:?} {turn} {long}: jumps by {jump}");
                    // Their feet are on the deck, before the far rail and
                    // behind the near one.
                    let mid = along[along.len() / 2];
                    if turn == 1 {
                        assert!((lane + mid.x - 1.0).abs() < 0.45);
                    } else {
                        assert!(lane + mid.y + 0.35 < 2.0 && lane + mid.y > -0.3, "{mid}");
                    }
                }
                // Nobody beside it is moved, nor anybody at its site.
                assert_eq!(on(-0.5, -0.8), Vec2::ZERO);
                assert_eq!(on(wide as f32 + 0.5, deep as f32 + 0.8), Vec2::ZERO);
                let site = Piece { stage: 2, ..whole };
                assert_eq!(on_deck(&[site], vec2(21.0, 21.0)), Vec2::ZERO);
                // What is before them is drawn after those on it, and before
                // whoever walks south of it.
                let feet = |y: f32| 20.0 + y + crate::render::folk::FEET;
                let near = if turn == 1 { deep as f32 - 0.5 } else { 1.5 };
                assert!(whole.over_base() > feet(near + on(0.5, near).y));
                assert!(whole.over_base() < feet(deep as f32 + 0.5));
            }
        }
    }

    /// They walk straight on to the top step and go down, without a jump, and
    /// nobody beside the stairs is moved.
    #[test]
    fn whoever_climbs_stairs_goes_up_and_down_with_the_steps() {
        for item in decor::STAIRS {
            for turn in 0..4 {
                let p = Piece::new(1, item, 20 * 64 + 20, turn, 64);
                let sideways = turn % 2 == 1;
                assert_eq!(p.size(), if sideways { (2, 1) } else { (1, 2) });
                let on = |x: f32, y: f32| on_deck(&[p], vec2(20.0 + x, 20.0 + y));
                if !sideways {
                    assert_eq!(on(0.5, 0.5), Vec2::ZERO, "they are drawn upright");
                    assert_eq!(on(0.5, 1.5), Vec2::ZERO);
                    continue;
                }
                // From well up on the ledge to well out from its foot.
                let along = (-10..=30).map(|k| on(k as f32 * 0.1, 0.5));
                let mut along: Vec<Vec2> = along.collect();
                if turn == 1 {
                    along.reverse();
                }
                assert!(along.iter().all(|o| o.x == 0.0));
                assert_eq!((along[0], along[40]), (Vec2::ZERO, Vec2::ZERO));
                let jump = along.windows(2).map(|p| p[0].distance(p[1]));
                let jump = jump.fold(0.0, f32::max);
                assert!(jump < 0.2, "{item:?} {turn}: jumps by {jump}");
                let most = |down: f32| along.iter().map(|o| o.y * down).fold(0.0, f32::max);
                assert!(most(-1.0) < 0.2, "{} above the ledge", most(-1.0));
                assert!((0.3..0.5).contains(&most(1.0)), "{} down", most(1.0));
                assert_eq!(on(1.0, -0.5), Vec2::ZERO);
                assert_eq!(on(1.0, 1.5), Vec2::ZERO);
                let site = Piece { stage: 2, ..p };
                assert_eq!(on_deck(&[site], vec2(21.0, 20.5)), Vec2::ZERO);
                // The near rail is drawn after them, and before whoever walks
                // south of it.
                let feet = |y: f32| 20.0 + y + crate::render::folk::FEET;
                assert!(p.over_base() > feet(0.5) && p.over_base() < feet(1.5));
            }
        }
    }

    /// The tallest thing there is can be clicked up to its top, and shows
    /// while any of it is in view.
    #[test]
    fn a_tall_project_can_be_clicked_all_the_way_up() {
        let (mut cfg, mut sim) = town();
        let windmill = id(&cfg, "windmill");
        // Straight to the windmill.
        cfg.catalog
            .things
            .retain(|t| t.sale != Sale::Project || t.id == windmill);
        let t = row(&mut sim, &cfg, windmill, 1);
        let w = sim.world.width();
        let n = sim.place(windmill, t, 0, &cfg).unwrap();
        sim.pay_towards(n, 2_500, &cfg).unwrap();
        let top = vec2((t % w) as f32 + 0.5, (t / w) as f32 + 2.0 - 4.9);
        assert_eq!(pick(&sim, &cfg, top), Some(n));
        assert_eq!(pick(&sim, &cfg, top - vec2(0.0, 1.0)), None);
        // Half way up, where a half-built one does not reach yet.
        sim.overseer.placed[0].paid = 0;
        assert_eq!(pick(&sim, &cfg, top), None);
        let p = Piece::new(1, Item::Windmill, t, 0, w);
        assert!(in_view(
            &p,
            p.foot - vec2(9.0, 15.0),
            p.foot - vec2(-9.0, 5.0)
        ));
    }

    #[test]
    fn lamps_shine_and_benches_do_not() {
        let mut d = DecorSprites::default();
        let at = |item| Piece::new(1, item, 5, 0, 100);
        d.prepare(Season::Summer.into(), &[at(Item::Lamp), at(Item::Bench)]);
        assert!(d.lights(&at(Item::Bench)).is_empty());
        let (p, reach) = d.lights(&at(Item::Lamp))[0];
        assert!(p.y < 0.5 && p.y > -2.5 && reach > 1.0, "{p:?} {reach}");
    }

    /// Going over a thousand placed things takes a small part of a frame
    /// (16.7 ms).
    #[test]
    fn a_thousand_things_are_ready_in_a_fraction_of_a_frame() {
        let (cfg, mut sim) = town();
        let keys = ["dirt_path", "hedge", "oak", "gravel_path"];
        let w = sim.world.width();
        let corner = sim.camp.tile - 20 * w - 20;
        sim.overseer.placed = (0..1_000)
            .map(|k| Placed {
                id: k + 1,
                item: id(&cfg, keys[k as usize / 7 % 4]),
                tile: corner + k / 40 * w + k % 40,
                turn: 0,
                paid: 4,
            })
            .collect();
        let best = (0..20)
            .map(|_| {
                let t0 = Instant::now();
                assert_eq!(pieces(&sim, &cfg, None, None).len(), 1_000);
                t0.elapsed()
            })
            .min()
            .unwrap();
        // Debug builds are many times slower.
        let limit = if cfg!(debug_assertions) {
            20_000
        } else {
            1_000
        };
        assert!(best.as_micros() < limit, "{best:?}");
    }
}
