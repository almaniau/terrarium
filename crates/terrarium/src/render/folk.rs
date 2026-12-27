//! Villagers in the world, drawn with the hand-placed looks from the look
//! book. Each villager's parts (head open and blinking, body with each walk
//! frame, from the front, the back, and the side), every prop, and every
//! emote bubble are baked once into a shared sprite sheet, then drawn from
//! one texture. Facing left is the side view mirrored. What a villager is doing comes
//! from [`crate::art::acts`], a pure function of who they are and the time.

use std::collections::HashSet;
use std::f32::consts::FRAC_PI_2;

use macroquad::prelude::*;
use terrarium_core::neighbors::REQUEST_KINDS;
use terrarium_core::troubles::Need;

use crate::art::acts::{EMOTES, Emote, Frame, PROPS, Prop};
use crate::art::book::{self, BODY_ROWS, Book, HEAD_ROWS, HEIGHT, Pose, Seat, Variant, WIDTH};
use crate::art::canvas::Canvas;
use crate::art::gather;
use crate::art::light;
use crate::art::props::{self, EMOTE_AT, Props};
use crate::art::sheet::{Sheet, Slot};
use crate::art::trouble;
use crate::art::ui_kit::Icon;
use crate::camera::Camera;
use crate::friend::wish_icon;
use crate::render::facing::{Facing, Facings};
use crate::render::lod;

/// Art pixels per world tile: a villager is a little over a tile tall.
pub const ART_PER_TILE: f32 = 16.0;
/// Where the feet stand, in tiles below the villager's center.
pub const FEET: f32 = 0.35;
/// Rows in the lower part: the body and a walk frame of legs.
pub const LOWER_ROWS: i32 = HEIGHT - HEAD_ROWS;
/// The sprite sheet: three views of a town of villagers, within the 2048
/// texture size every GPU takes.
const SHEET_W: i32 = 2048;
const SHEET_H: i32 = 1536;
/// Children are drawn at this fraction of adult size.
pub const CHILD_SIZE: f32 = 0.7;

/// Adults are drawn this much bigger than the look book's 16 art pixels a
/// tile, so they read against the ground.
pub const ADULT_SIZE: f32 = 1.25;

/// How big a villager is drawn, against the look book's 16 art pixels a
/// tile: a little bigger than the book, so they stand out from the ground.
pub fn size(child: bool) -> f32 {
    if child {
        ADULT_SIZE * CHILD_SIZE
    } else {
        ADULT_SIZE
    }
}

/// The soft shadow under a villager drawn at `unit` screen pixels per art
/// pixel: its center's offset from the feet, its radii, and its opacity.
/// Lying asleep, the shadow lies along them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub offset: Vec2,
    pub radii: Vec2,
    pub alpha: f32,
}

pub fn shadow(unit: f32, asleep: bool) -> Shadow {
    let thick = 1.5 * unit;
    if asleep {
        // The body lies to the left of the feet (turned a quarter about them).
        Shadow {
            offset: vec2(-0.5 * HEIGHT as f32, 0.3 * WIDTH as f32) * unit,
            radii: vec2(0.45 * HEIGHT as f32 * unit, thick),
            alpha: 0.32,
        }
    } else {
        Shadow {
            offset: Vec2::ZERO,
            radii: vec2(0.35 * WIDTH as f32 * unit, thick),
            alpha: 0.32,
        }
    }
}

/// One baked piece of a villager.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Head {
        blink: bool,
        view: book::View,
    },
    /// The body over a walk frame of legs; on an out-breath the body sits
    /// a row lower over the same legs.
    Lower {
        leg: u8,
        breath: bool,
        view: book::View,
    },
    /// The body and the bent legs of who sits facing us.
    Sit {
        seat: Seat,
        breath: bool,
    },
}

/// The part under the head, and how many rows lower than on their feet
/// somebody in `pose` is.
fn lower_part(pose: Pose) -> (Part, i32) {
    let (breath, view) = (pose.breath > 0, pose.view);
    let down = pose.seat.map_or(0, |s| s.down(view));
    let part = match pose.seat.filter(|s| s.shows_legs(view)) {
        Some(seat) => Part::Sit { seat, breath },
        None => Part::Lower {
            leg: pose.leg as u8,
            breath,
            view,
        },
    };
    (part, down)
}

/// How many rows of that part there are to see.
fn lower_rows(pose: Pose) -> i32 {
    pose.seat.map_or(LOWER_ROWS, |s| s.rows(pose.view))
}

/// The x of something `w` wide drawn at `x` across a villager's sprite,
/// mirrored with the villager when `mirrored`.
pub fn across(x: i32, w: i32, mirrored: bool) -> i32 {
    if mirrored { WIDTH - x - w } else { x }
}

/// One layer of a drawn villager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Lower,
    Head,
    Prop,
}

/// The order a villager's layers are drawn in: seen from behind, what they
/// hold is hidden by their body.
pub fn layers(view: book::View) -> [Layer; 3] {
    match view {
        book::View::Back => [Layer::Prop, Layer::Lower, Layer::Head],
        book::View::Front | book::View::Side => [Layer::Lower, Layer::Head, Layer::Prop],
    }
}

/// Everything on the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Key {
    Part(Variant, Part),
    Prop(Prop, u8),
    Emote(Emote),
    /// What somebody wishes for or lacks, over their head.
    Wish(Icon),
}

pub struct Folk {
    book: Book,
    props: Props,
    sheet: Sheet<Key>,
    texture: Option<Texture2D>,
    /// The same sheet in the colors of the night, from the first dusk on, and
    /// how dark it is.
    night: Option<Texture2D>,
    dark: f32,
    /// Variants with every part baked.
    ready: HashSet<Variant>,
    /// Which way each villager faces.
    pub facings: Facings,
    /// Whether they are drawn smoothly, as the ground is from farther out.
    soft: bool,
}

impl Folk {
    pub fn new() -> Self {
        let mut f = Self {
            book: book::embedded_book(),
            props: props::embedded(),
            sheet: Sheet::new(SHEET_W, SHEET_H),
            texture: None,
            night: None,
            dark: 0.0,
            ready: HashSet::new(),
            facings: Facings::default(),
            soft: false,
        };
        // Props and bubbles are shared by everyone: bake them up front.
        let pal = |ch| f.props.color(ch);
        for p in PROPS {
            for (i, fr) in f.props.frames(p).iter().enumerate() {
                let g = &fr.grid;
                f.sheet
                    .insert_with(Key::Prop(p, i as u8), g.w(), g.h(), |c, x, y| {
                        g.draw(c, x, y, &pal)
                    });
            }
        }
        for e in EMOTES {
            let g = f.props.emote(e);
            f.sheet
                .insert_with(Key::Emote(e), g.w(), g.h(), |c, x, y| g.draw(c, x, y, &pal));
        }
        let lacks = [Icon::Hearth, Icon::Water, Icon::Bed, Icon::Low];
        for i in REQUEST_KINDS.map(wish_icon).into_iter().chain(lacks) {
            if f.sheet.get(&Key::Wish(i)).is_none() {
                // Low spirits are a cloud, not a thought.
                let g = if i == Icon::Low {
                    trouble::icon(Need::Low)
                } else {
                    gather::mark(i)
                };
                f.sheet
                    .insert_with(Key::Wish(i), g.w, g.h, |c, x, y| c.draw(&g, x, y));
            }
        }
        f
    }

    /// The variant a villager wears.
    pub fn variant(&self, personality: &str, id: u32) -> Variant {
        self.book.variant(personality, id)
    }

    /// Bakes every part of `v` in every view onto the sheet; false when the
    /// sheet is full (the villager then draws as a dot).
    pub fn prepare(&mut self, v: Variant) -> bool {
        if self.ready.contains(&v) {
            return true;
        }
        let look = self.book.dressed(v);
        let pal = |ch| look.color(ch);
        for view in book::VIEWS {
            for blink in [false, true] {
                let head = look.head_in(view, blink);
                let key = Key::Part(v, Part::Head { blink, view });
                if self
                    .sheet
                    .insert_with(key, WIDTH, HEAD_ROWS, |c, x, y| head.draw(c, x, y, &pal))
                    .is_none()
                {
                    return false;
                }
            }
            let body = look.body_in(view);
            for breath in [true, false] {
                for (leg, legs) in look.legs_in(view).iter().enumerate() {
                    let key = Key::Part(
                        v,
                        Part::Lower {
                            leg: leg as u8,
                            breath,
                            view,
                        },
                    );
                    let dip = i32::from(breath);
                    let placed = self.sheet.insert_with(key, WIDTH, LOWER_ROWS, |c, x, y| {
                        legs.draw(c, x, y + BODY_ROWS, &pal);
                        body.draw(c, x, y + dip, &pal);
                    });
                    if placed.is_none() {
                        return false;
                    }
                }
            }
        }
        let body = look.body_in(book::View::Front);
        for seat in [Seat::Edge, Seat::Ground] {
            for breath in [false, true] {
                let key = Key::Part(v, Part::Sit { seat, breath });
                let placed = self.sheet.insert_with(key, WIDTH, LOWER_ROWS, |c, x, y| {
                    body.draw(c, x, y + i32::from(breath), &pal);
                    look.draw_lap(seat, book::View::Front, c, x, y);
                });
                if placed.is_none() {
                    return false;
                }
            }
        }
        self.ready.insert(v);
        true
    }

    /// Sprites on the sheet.
    #[cfg(test)]
    pub fn baked(&self) -> usize {
        self.sheet.len()
    }

    /// Sends newly baked parts to the GPU, for when it is `dark` (0 to 1).
    pub fn upload(&mut self, dark: f32) {
        self.dark = dark;
        let fresh = self.sheet.take_dirty();
        if fresh {
            send(&mut self.texture, self.sheet.canvas());
        }
        // The night's sheet is made at dusk, and kept up from then on.
        if self.night.is_some() && fresh || self.night.is_none() && dark > 0.0 {
            send(&mut self.night, &light::by_night(self.sheet.canvas()));
        }
    }

    /// As sharp or as smooth as the ground they are on: sharp people on
    /// blurred ground look pasted on it.
    pub fn soften(&mut self, cam: &Camera) {
        for t in self.texture.iter().chain(&self.night) {
            t.set_filter(lod::filter(cam.real_scale()));
        }
        self.soft = lod::is_soft(cam.real_scale());
    }

    /// What somebody with their feet at `feet` wishes for or lacks, over
    /// their head.
    pub fn draw_wish(&self, i: Icon, feet: Vec2, (unit, dpi): (f32, f32), up: i32) {
        let (Some(tex), Some(slot)) = (&self.texture, self.sheet.get(&Key::Wish(i))) else {
            return;
        };
        let at = (-slot.w / 2, -HEIGHT - 1 - slot.h - up, slot.w, slot.h);
        let r = place(at, feet, unit, dpi);
        let part = [slot.x, slot.y, slot.w, slot.h].map(|n| n as f32);
        let source = Some(Rect::new(part[0], part[1], part[2], part[3]));
        let p = DrawTextureParams {
            dest_size: Some(r.size()),
            source,
            ..Default::default()
        };
        draw_texture_ex(tex, r.x, r.y, WHITE, p);
    }

    /// Draws a villager facing `facing` with feet at screen point `feet`, a
    /// real pixel's edge. `unit` is screen units per art pixel, `dpi` real
    /// pixels per screen unit. Asleep, they lie on their side.
    pub fn draw(
        &self,
        v: Variant,
        f: Frame,
        facing: Facing,
        feet: Vec2,
        (unit, dpi): (f32, f32),
        asleep: bool,
    ) {
        let Some(tex) = &self.texture else {
            return;
        };
        let pose = f.pose;
        let view = facing.view();
        let flip = facing.mirrored();
        let head = self.sheet.get(&Key::Part(
            v,
            Part::Head {
                blink: pose.blink,
                view,
            },
        ));
        // They are seen the way they face.
        let pose = Pose { view, ..pose };
        let (part, down) = lower_part(pose);
        let lower = self.sheet.get(&Key::Part(v, part));
        let (Some(head), Some(lower)) = (head, lower) else {
            return;
        };
        // Top-left of the whole sprite from the feet, after the hop and sway.
        let left = f.shift - WIDTH / 2;
        let top = f.lift - HEIGHT + down;
        let lower = Slot {
            h: lower_rows(pose),
            ..lower
        };
        let lying = if asleep {
            (-FRAC_PI_2, Some(feet))
        } else {
            (0.0, None)
        };
        let blit = |tex: &Texture2D,
                    tint: Color,
                    slot: Slot,
                    (x, y): (i32, i32),
                    (rotation, pivot),
                    flip_x: bool| {
            let r = place((x, y, slot.w, slot.h), feet, unit, dpi);
            // Smoothed, the outermost texels would mix with the gap around
            // them, and the ground show between the head and the body.
            let inset = if self.soft { 0.5 } else { 0.0 };
            draw_texture_ex(
                tex,
                r.x,
                r.y,
                tint,
                DrawTextureParams {
                    dest_size: Some(r.size()),
                    source: Some(Rect::new(
                        slot.x as f32 + inset,
                        slot.y as f32 + inset,
                        slot.w as f32 - 2.0 * inset,
                        slot.h as f32 - 2.0 * inset,
                    )),
                    rotation,
                    pivot,
                    flip_x,
                    ..Default::default()
                },
            );
        };
        // Their own colors, and those of the night over them.
        let (own, k) = light::coats(self.dark);
        let own = own || self.night.is_none();
        let coat = |slot: Slot, at: (i32, i32)| {
            if own {
                blit(tex, WHITE, slot, at, lying, flip);
            }
            if let Some(night) = self.night.as_ref().filter(|_| k > 0.0) {
                let tint = Color::new(1.0, 1.0, 1.0, k);
                blit(night, tint, slot, at, lying, flip);
            }
        };
        for layer in layers(view) {
            match layer {
                Layer::Lower => coat(lower, (left, top + HEAD_ROWS)),
                Layer::Head => coat(head, (left, top + pose.breath)),
                Layer::Prop => {
                    if let Some((p, i)) = f.prop
                        && let (Some(fr), Some(slot)) = (
                            self.props.frames(p).get(i),
                            self.sheet.get(&Key::Prop(p, i as u8)),
                        )
                    {
                        let (x, y) = fr.at;
                        let x = across(x, slot.w, flip);
                        blit(tex, WHITE, slot, (left + x, top + y), (0.0, None), flip);
                    }
                }
            }
        }
        if let Some(e) = f.emote
            && let Some(slot) = self.sheet.get(&Key::Emote(e))
        {
            // Bubbles stay upright and readable, even over someone lying
            // down; facing left, the bubble moves to that side.
            let at = if asleep {
                (2, -16)
            } else {
                (left + across(EMOTE_AT.0, slot.w, flip), top + EMOTE_AT.1)
            };
            blit(tex, WHITE, slot, at, (0.0, None), false);
        }
    }
}

/// Puts `c` on the GPU, in the place of what is there.
fn send(to: &mut Option<Texture2D>, c: &Canvas) {
    let bytes = c.rgba();
    match to {
        Some(t) => t.update_from_bytes(c.w as u32, c.h as u32, &bytes),
        None => {
            let t = Texture2D::from_rgba8(c.w as u16, c.h as u16, &bytes);
            t.set_filter(FilterMode::Nearest);
            *to = Some(t);
        }
    }
}

/// Where a piece of a villager goes on the screen: `x`, `y`, `w`, and `h` in
/// art pixels from the feet. Every edge lands on a real pixel, and pieces
/// that touch share one: where two met inside a pixel, the ground behind
/// showed through between the head and the body.
fn place((x, y, w, h): (i32, i32, i32, i32), feet: Vec2, unit: f32, dpi: f32) -> Rect {
    let edge = |x: i32, y: i32| feet + (vec2(x as f32, y as f32) * unit * dpi).round() / dpi;
    let (a, b) = (edge(x, y), edge(x + w, y + h));
    Rect::new(a.x, a.y, b.x - a.x, b.y - a.y)
}

impl Default for Folk {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::assets;
    use crate::art::book::LEG_ROWS;
    use crate::camera::Camera;
    use terrarium_core::camp::BuildingKind;
    use terrarium_core::time::Season;

    #[test]
    #[ignore = "a measurement, not a check"]
    fn how_long_the_sheet_of_the_night_takes() {
        let mut f = Folk::new();
        for id in 0..40 {
            f.prepare(f.variant("cheery", id));
        }
        let t = std::time::Instant::now();
        for _ in 0..10 {
            std::hint::black_box(light::by_night(f.sheet.canvas()).rgba());
        }
        println!("{:?}", t.elapsed() / 10);
    }

    #[test]
    fn a_walking_villager_never_comes_apart() {
        for dpi in [1.0, 1.25, 1.5, 2.0] {
            for scale in [9.1, 20.0, 27.3, 48.0] {
                for child in [false, true] {
                    let unit = scale * size(child) / ART_PER_TILE;
                    for step in 0..40 {
                        let cam = Camera::new(vec2(10.0, 10.0), scale);
                        let cam = cam.snapped(vec2(1280.0, 720.0), dpi);
                        let p = vec2(10.0 + step as f32 * 0.013, 10.0 + step as f32 * 0.017);
                        let feet = cam.on_pixel(p, vec2(1280.0, 720.0));
                        for (lift, breath) in [(0, 0), (-1, 0), (0, 1)] {
                            let top = lift - HEIGHT;
                            let left = -WIDTH / 2;
                            let head =
                                place((left, top + breath, WIDTH, HEAD_ROWS), feet, unit, dpi);
                            let body =
                                place((left, top + HEAD_ROWS, WIDTH, LOWER_ROWS), feet, unit, dpi);
                            let gap = (body.y - (head.y + head.h)) * dpi;
                            assert!(gap < 0.01, "a gap of {gap} pixels");
                            assert_eq!((head.x, head.w), (body.x, body.w), "one above the other");
                            for edge in [head.x, head.y, head.y + head.h, body.y, body.y + body.h] {
                                let e = edge * dpi;
                                assert!((e - e.round()).abs() < 0.01, "{e} cuts through a pixel");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn villagers_stand_a_little_taller_than_a_tile_and_shorter_than_a_hut() {
        let adult = HEIGHT as f32 * size(false) / ART_PER_TILE;
        assert!((1.4..=1.6).contains(&adult), "{adult} tiles tall");
        let child = size(true) / size(false);
        assert!(
            (child - CHILD_SIZE).abs() < 1e-6,
            "a child is {child} of an adult"
        );
        let hut = assets::embedded().building(BuildingKind::Hut, Season::Summer, true);
        let hut_h = hut.canvas.h as f32 / crate::render::paint::TILE_PX as f32;
        assert!(adult < hut_h, "{adult} tiles against a {hut_h}-tile hut");
    }

    #[test]
    fn every_villager_has_a_soft_shadow_under_their_feet() {
        for unit in [1.0, 1.5, 3.0] {
            let s = shadow(unit, false);
            assert_eq!(s.offset, Vec2::ZERO, "under the feet");
            let wide = 2.0 * s.radii.x / (WIDTH as f32 * unit);
            assert!((0.5..=0.9).contains(&wide), "{wide} of the sprite's width");
            assert!(s.radii.y * 2.0 <= s.radii.x, "flat: {:?}", s.radii);
            assert!(s.radii.y >= unit, "at least a pixel tall");
            assert!((0.2..=0.4).contains(&s.alpha), "soft: {}", s.alpha);
            assert_eq!(shadow(2.0 * unit, false).radii, s.radii * 2.0);
            let lying = shadow(unit, true);
            assert!(
                lying.offset.x < 0.0,
                "along the body, which lies to the left"
            );
            assert!(lying.radii.x >= 1.5 * s.radii.x);
        }
    }

    #[test]
    fn props_and_emotes_are_baked_up_front() {
        let f = Folk::new();
        let p = props::embedded();
        let frames: usize = PROPS.iter().map(|&x| p.frames(x).len()).sum();
        let mut over: HashSet<Icon> = REQUEST_KINDS.map(wish_icon).into_iter().collect();
        over.extend([Icon::Hearth, Icon::Water, Icon::Bed, Icon::Low]);
        assert_eq!(f.baked(), frames + EMOTES.len() + over.len());
    }

    #[test]
    fn a_variant_is_baked_once() {
        let mut f = Folk::new();
        let before = f.baked();
        let v = f.variant("gentle", 9);
        assert!(f.prepare(v));
        let look = f.book.dressed(v);
        let each: usize = book::VIEWS
            .iter()
            .map(|&view| 2 + 2 * look.legs_in(view).len())
            .sum::<usize>()
            + 4;
        assert_eq!(
            f.baked() - before,
            each,
            "in every view two heads and each walk frame, and the two ways to sit, at rest and on an out-breath"
        );
        assert!(f.prepare(v));
        assert_eq!(f.baked() - before, each);
        let old = Variant { elder: true, ..v };
        assert!(f.prepare(old));
        assert_eq!(
            f.baked() - before,
            2 * each,
            "an elder is a variant of their own"
        );
    }

    #[test]
    fn every_view_is_baked_and_differs() {
        let mut f = Folk::new();
        let v = f.variant("bookish", 4);
        assert!(f.prepare(v));
        let crop = |view| {
            let key = Key::Part(v, Part::Head { blink: false, view });
            let s = f.sheet.get(&key).expect("baked");
            f.sheet.canvas().crop(s.x, s.y, s.w, s.h)
        };
        let [front, back, side] = book::VIEWS.map(crop);
        assert_ne!(front, back);
        assert_ne!(front, side);
        assert_ne!(back, side);
        for view in book::VIEWS {
            for leg in 0..f.book.dressed(v).legs_in(view).len() as u8 {
                let key = Key::Part(
                    v,
                    Part::Lower {
                        leg,
                        breath: true,
                        view,
                    },
                );
                assert!(f.sheet.get(&key).is_some(), "{view:?} leg {leg}");
            }
        }
    }

    #[test]
    fn a_prop_is_mirrored_with_the_villager() {
        assert_eq!(across(11, 3, false), 11, "facing right, as drawn");
        assert_eq!(across(11, 3, true), WIDTH - 11 - 3, "facing left");
        assert_eq!(across(0, WIDTH, true), 0);
        for x in -4..WIDTH + 4 {
            assert_eq!(across(across(x, 5, true), 5, true), x, "mirroring twice");
        }
    }

    #[test]
    fn from_behind_the_prop_is_hidden_by_the_body() {
        use book::View::*;
        assert_eq!(layers(Front), [Layer::Lower, Layer::Head, Layer::Prop]);
        assert_eq!(layers(Side), [Layer::Lower, Layer::Head, Layer::Prop]);
        assert_eq!(layers(Back), [Layer::Prop, Layer::Lower, Layer::Head]);
    }

    #[test]
    fn a_breath_dips_the_body_with_the_head_and_keeps_the_feet() {
        let mut f = Folk::new();
        let v = f.variant("cheery", 3);
        assert!(f.prepare(v));
        let crop = |breath| {
            let key = Key::Part(
                v,
                Part::Lower {
                    leg: 0,
                    breath,
                    view: book::View::Front,
                },
            );
            let s = f.sheet.get(&key).expect("baked");
            f.sheet.canvas().crop(s.x, s.y, s.w, s.h)
        };
        let (rest, out) = (crop(false), crop(true));
        for x in 0..WIDTH {
            assert_eq!(
                out.get(x, 0).unwrap()[3],
                0,
                "the body's top row moves down"
            );
            for y in 0..BODY_ROWS - 1 {
                assert_eq!(rest.get(x, y), out.get(x, y + 1), "body at ({x}, {y})");
            }
            let feet = LOWER_ROWS - 1;
            assert_eq!(rest.get(x, feet), out.get(x, feet), "the feet stay");
        }
    }

    #[test]
    fn who_sits_is_drawn_from_the_sheet_as_in_the_look_book() {
        let mut f = Folk::new();
        let v = f.variant("cheery", 3);
        assert!(f.prepare(v));
        let look = f.book.dressed(v);
        for seat in [Seat::Behind, Seat::Edge, Seat::Ground] {
            for view in book::VIEWS {
                for breath in [0, 1] {
                    let pose = book::Pose {
                        seat: Some(seat),
                        view,
                        breath,
                        ..Default::default()
                    };
                    let mut want = Canvas::new(WIDTH, HEIGHT);
                    look.draw(&mut want, 0, 0, pose);
                    let (lower, _) = lower_part(pose);
                    let slot = f.sheet.get(&Key::Part(v, lower)).expect("baked");
                    let h = lower_rows(pose);
                    let got = f.sheet.canvas().crop(slot.x, slot.y, WIDTH, h);
                    for y in 1..h {
                        for x in 0..WIDTH {
                            let w = want.get(x, HEAD_ROWS + y);
                            assert_eq!(got.get(x, y), w, "{pose:?} {x} {y}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn who_sits_on_a_log_from_behind_is_up_on_it() {
        let sat = |seat, view| {
            let pose = book::Pose {
                seat,
                view,
                ..Default::default()
            };
            lower_part(pose).1
        };
        use book::View::{Back, Front};
        assert_eq!(sat(None, Front), 0);
        assert_eq!(sat(Some(Seat::Edge), Front), 0, "the feet are down");
        assert!(sat(Some(Seat::Edge), Back) < 0, "the log shows under them");
        assert_eq!(sat(Some(Seat::Ground), Back), LEG_ROWS);
        assert_eq!(sat(Some(Seat::Behind), Front), LEG_ROWS);
    }

    #[test]
    fn a_town_fits_on_the_sheet() {
        let mut f = Folk::new();
        let names = ["cheery", "bookish", "gruff", "dreamy", "sporty", "gentle"];
        for id in 0..500u32 {
            let mut v = f.variant(names[id as usize % 6], id);
            v.elder = id % 5 == 0;
            assert!(f.prepare(v), "villager {id} did not fit");
        }
    }
}
