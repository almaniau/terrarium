//! What is said about visitors and needs: a name by what the mouse is on, what
//! they just left, and how many more would come for something in hand.

use macroquad::prelude::*;
use terrarium_core::troubles::Need;
use terrarium_core::visitors::Sees;

use crate::art::canvas::Canvas;
use crate::art::ui_kit as kit;
use crate::art::visitor::hat_icon;
use crate::camera::Camera;
use crate::cart::Paid;
use crate::hud::{AT, Painted, Part, sheet};
use crate::render::decor::{DecorSprites, Piece};
use crate::render::visitors::{Gift, Seen, tall};
use crate::shelf::{NAME_H, Plate};
use crate::ui::Frame;

/// How many more would come: a straw hat and a number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct More {
    n: u32,
    night: bool,
}

const MORE_H: i32 = 17;

impl More {
    pub fn new(n: u32, night: bool) -> More {
        More { n, night }
    }

    fn says(self) -> String {
        format!("+{}", self.n)
    }

    fn w(self) -> i32 {
        kit::width(&self.says()) + 25
    }

    /// Over the price at `price`, or under it where there is no room.
    pub fn frame(self, price: Rect, screen: Vec2, s: f32) -> Frame {
        let size = vec2(self.w() as f32, MORE_H as f32) * s;
        let gap = 2.0 * s;
        let over = price.y - size.y - gap;
        let y = if over >= 0.0 {
            over
        } else {
            price.bottom() + gap
        };
        let x = price.center().x - size.x * 0.5;
        let at = vec2(x.clamp(0.0, (screen.x - size.x).max(0.0)), y);
        Frame {
            at: at.floor(),
            w: self.w(),
            h: MORE_H,
            s,
        }
    }
}

impl Part for More {
    fn paint(&self) -> Canvas {
        let k = kit::skin(self.night);
        let mut c = sheet(self.w(), MORE_H);
        kit::slab(&mut c, AT, AT, self.w(), MORE_H, k.paper);
        c.draw(&hat_icon(), AT + 4, AT + 4);
        kit::text(&mut c, AT + 21, AT + 5, &self.says(), k.ink);
        c
    }
}

/// What was left, and the middle of the top of what it was left at, in
/// tiles. Several at one thing make one sum.
pub fn left_at(
    gifts: &[Gift],
    all: &[Seen],
    placed: &[Piece],
    pictures: &DecorSprites,
) -> Vec<(u32, Vec2)> {
    let mut out: Vec<(Sees, u32, Vec2)> = Vec::new();
    for g in gifts {
        if let Some(o) = out.iter_mut().find(|o| o.0 == g.sees) {
            o.1 += g.n;
            continue;
        }
        let thing = placed.iter().find(|p| g.sees == Sees::Thing(p.id));
        let who = || {
            let v = all.iter().find(|v| v.id == g.by)?;
            Some(v.foot - vec2(0.0, tall(v.child) + 0.6))
        };
        if let Some(at) = thing.map(|p| pictures.top(p)).or_else(who) {
            out.push((g.sees, g.n, at));
        }
    }
    out.into_iter().map(|(_, n, at)| (n, at)).collect()
}

/// These as they were last painted.
#[derive(Default)]
pub struct Boards {
    name: Painted<Plate>,
    need: Painted<Plate>,
    animal: Painted<Plate>,
    why: Painted<Plate>,
    left: Vec<Painted<Paid>>,
}

impl Boards {
    /// `on` is the visitor the mouse is on.
    pub fn draw(
        &mut self,
        left: &[(u32, Vec2)],
        on: Option<&Seen>,
        s: f32,
        night: bool,
        (cam, screen): (&Camera, Vec2),
    ) {
        if self.left.len() < left.len() {
            self.left.resize_with(left.len(), Painted::default);
        }
        for (&(n, top), board) in left.iter().zip(&mut self.left) {
            let paid = Paid::new(n, night);
            let f = paid.frame(cam.world_to_screen(top, screen), s);
            board.draw(paid, f, Vec2::ZERO, 1.0);
        }
        if let Some(v) = on {
            let head = v.foot - vec2(0.0, tall(v.child));
            let top = cam.world_to_screen(head, screen);
            hang(&mut self.name, "Visitor", (top, true), (s, night), screen);
        }
    }

    /// An animal, the middle of its top at `top` on the screen.
    pub fn name_animal(
        &mut self,
        name: &'static str,
        top: Vec2,
        (s, night): (f32, bool),
        screen: Vec2,
    ) {
        hang(&mut self.animal, name, (top, true), (s, night), screen);
    }

    /// Why the tile whose top's middle is at `top` cannot be dug.
    pub fn say_why(&mut self, why: &'static str, top: Vec2, (s, night): (f32, bool), screen: Vec2) {
        hang(&mut self.why, why, (top, true), (s, night), screen);
    }

    /// What the town needs, by where it shows: over `at` or under it, in
    /// pixels.
    pub fn name_need(
        &mut self,
        need: Need,
        at: (Vec2, bool),
        (s, night): (f32, bool),
        screen: Vec2,
    ) {
        hang(&mut self.need, need.name(), at, (s, night), screen);
    }
}

/// A name over (`above`) or under `at`, on the screen.
fn hang(
    painted: &mut Painted<Plate>,
    name: &'static str,
    (at, above): (Vec2, bool),
    (s, night): (f32, bool),
    screen: Vec2,
) {
    let plate = Plate::new(name, night);
    let f = beside(&plate, (at, above), s, screen);
    painted.draw(plate, f, Vec2::ZERO, 1.0);
}

fn beside(plate: &Plate, (at, above): (Vec2, bool), s: f32, screen: Vec2) -> Frame {
    let size = vec2(plate.w() as f32, NAME_H as f32) * s;
    let y = if above {
        at.y - size.y - 3.0 * s
    } else {
        at.y + 3.0 * s
    };
    let at = vec2(at.x - size.x * 0.5, y);
    Frame {
        at: at.min(screen - size).max(Vec2::ZERO).floor(),
        w: plate.w(),
        h: NAME_H,
        s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::WINDOWS;

    #[test]
    fn how_many_more_would_come_is_over_the_price_and_on_the_screen() {
        for (screen, s) in WINDOWS {
            let whole = Rect::new(0.0, 0.0, screen.x, screen.y);
            for at in [
                vec2(0.0, 60.0),
                screen * 0.5,
                vec2(screen.x - 90.0 * s, 0.0),
            ] {
                let price = Rect::new(at.x, at.y, 80.0 * s, 30.0 * s);
                let r = More::new(1, false).frame(price, screen, s).rect();
                assert!(crate::ui::tests::inside(&r, &whole), "{screen} {at}");
                assert!(!r.overlaps(&price), "{screen} {at}");
            }
        }
    }

    #[test]
    fn the_little_boards_have_no_holes() {
        for n in [1, 2, 12] {
            let c = More::new(n, false).paint();
            let mid = |x: i32| c.get(x, c.h / 2).is_some_and(|p| p[3] == 255);
            assert!((8..c.w - 8).all(mid), "+{n}");
        }
    }
}
