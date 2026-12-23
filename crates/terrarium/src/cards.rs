//! The day's postcards, over the town: who would like to move in, where they
//! are now, and what they love beside them. The stamp is the fare, and a
//! click on it invites them. What the mouse is on has a short name. What a
//! click does is decided here, so it is tested without a window.

use macroquad::prelude::*;
use terrarium_core::people::Gift;
use terrarium_core::place::Refusal;
use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState};

use crate::art::book::{self, Pose, Variant, WIDTH};
use crate::art::canvas::{Canvas, hex};
use crate::art::decor::{self, Dress, Item};
use crate::art::kit::O;
use crate::art::ui_kit::{self as kit, Icon, Skin};
use crate::friend::{gift_icon, gift_name, sized};
use crate::hud::{AT, Painted, Part, sheet, the_book};
use crate::shelf::{NAME_H, plate, plate_w};
use crate::ui::{Area, Frame, Layout, Mouse, UNDER_SIGN};

/// A card, without its shadow, and all of them.
const CARD: (i32, i32) = (188, 138);
const ALL: (i32, i32) = (393, 155);
/// Where each of the two lies.
const LIES: [(i32, i32); 2] = [(0, 14), (202, 0)];
/// Room around them for a name.
const PAD: (i32, i32) = (70, 24);
const STAMP: Area = (CARD.0 - 42, 12, 31, 34);
/// The sky of a view, and the paper around the picture.
const SKY: u32 = 0x93cbe6;
const BORDER: i32 = 7;

/// A part of a card with a name of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    Stamp,
    Face,
    /// The first or the second thing they love.
    Love(usize),
    Name,
}

const PARTS: [On; 5] = [On::Stamp, On::Face, On::Love(0), On::Love(1), On::Name];

fn area(on: On) -> Area {
    match on {
        On::Stamp => STAMP,
        On::Face => (BORDER + 34, BORDER + 22, 4 * WIDTH, 4 * book::HEIGHT),
        On::Love(i) => (BORDER + 102 + i as i32 * 30, BORDER + 72, 26, 27),
        On::Name => (8, CARD.1 - 25, CARD.0 - 16, 20),
    }
}

/// One card as it is painted.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub look: Variant,
    pub name: String,
    pub loves: [Icon; 2],
    /// By the sea, or in the hills.
    pub sea: bool,
    pub fare: u32,
    pub can: bool,
    /// The mouse is on the stamp.
    pub on: bool,
}

/// What there is to know about one card.
#[derive(Clone, Debug)]
struct Sender {
    slot: u8,
    at: (i32, i32),
    card: Card,
    likes: [Gift; 2],
    who: &'static str,
    traits: String,
    can: Result<(), Refusal>,
}

/// The day's postcards, and where they are on the screen.
#[derive(Clone, Debug)]
pub struct Cards {
    f: Frame,
    all: Vec<Sender>,
    screen: Vec2,
}

impl Cards {
    pub fn new((sim, cfg): (&SimState, &SimConfig), l: &Layout) -> Cards {
        let s = l.s;
        let (w, h) = ((l.screen.x / s) as i32, (l.screen.y / s) as i32);
        let x = (w - ALL.0) / 2;
        let y = ((h - ALL.1) * 45 / 100).max(UNDER_SIGN);
        let at = vec2((x - PAD.0) as f32, (y - PAD.1) as f32) * s;
        let cards = sim.postcards(cfg).into_iter().filter_map(|c| {
            let at = *LIES.get(usize::from(c.slot))?;
            let can = sim.can_invite(c.slot, cfg);
            let traits: Vec<&str> = c.traits.iter().map(|t| t.name()).collect();
            Some(Sender {
                slot: c.slot,
                at,
                card: Card {
                    look: the_book().variant(c.who.name(), c.soul),
                    name: c.name,
                    loves: c.likes.map(gift_icon),
                    sea: c.slot.is_multiple_of(2),
                    fare: cfg.people.invite,
                    can: can.is_ok(),
                    on: false,
                },
                likes: c.likes,
                who: c.who.name(),
                traits: traits.join(", "),
                can,
            })
        });
        Cards {
            f: Frame {
                at,
                w: ALL.0 + 2 * PAD.0,
                h: ALL.1 + 2 * PAD.1,
                s,
            },
            all: cards.collect(),
            screen: l.screen,
        }
    }

    /// `a` of a card, on the sheet.
    fn place(c: &Sender, a: Area) -> Area {
        (PAD.0 + c.at.0 + a.0, PAD.1 + c.at.1 + a.1, a.2, a.3)
    }

    fn rect(&self, c: &Sender) -> Rect {
        self.f.sub(Cards::place(c, (0, 0, CARD.0, CARD.1)))
    }

    fn under(&self, p: Vec2) -> Option<(&Sender, On)> {
        self.all.iter().find_map(|c| {
            let hit = |on: &On| self.f.sub(Cards::place(c, area(*on))).contains(p);
            Some((c, PARTS.into_iter().find(hit)?))
        })
    }

    /// The card a click there is for: the stamp is what sends the answer.
    pub fn press(&self, p: Vec2) -> Option<u8> {
        let (c, on) = self.under(p)?;
        (on == On::Stamp).then_some(c.slot)
    }

    pub fn contains(&self, p: Vec2) -> bool {
        self.all.iter().any(|c| self.rect(c).contains(p))
    }

    /// The name of what is at `p`, and where it goes.
    pub fn label(&self, p: Vec2) -> Option<(String, Frame)> {
        let (c, on) = self.under(p)?;
        let name = match on {
            On::Stamp => match c.can {
                Err(r @ (Refusal::NoBed | Refusal::TownFull)) => r.message().to_string(),
                _ => "Invite".to_string(),
            },
            On::Face => c.who.to_string(),
            On::Love(i) => gift_name(c.likes[i]).to_string(),
            On::Name => c.traits.clone(),
        };
        let r = self.f.sub(Cards::place(c, area(on)));
        let s = self.f.s;
        let size = vec2(plate_w(&name) as f32, NAME_H as f32) * s;
        let y = if on == On::Face {
            r.y - size.y - 2.0 * s
        } else {
            r.bottom() + 3.0 * s
        };
        let x = r.center().x - size.x * 0.5;
        let at = vec2(x, y).min(self.screen - size).max(Vec2::ZERO).round();
        let f = Frame {
            at,
            w: plate_w(&name),
            h: NAME_H,
            s,
        };
        Some((name, f))
    }

    fn show(&self, mouse: Vec2, night: bool) -> Show {
        let stamp = self.press(mouse);
        let card = |c: &Sender| {
            let mut card = c.card.clone();
            card.on = stamp == Some(c.slot);
            (c.at, card)
        };
        Show {
            cards: self.all.iter().map(card).collect(),
            night,
        }
    }

    fn sender(&self, slot: u8) -> Option<&Sender> {
        self.all.iter().find(|c| c.slot == slot)
    }

    #[cfg(test)]
    fn card(&self, slot: u8) -> Option<Rect> {
        self.sender(slot).map(|c| self.rect(c))
    }

    /// Where `on` of card `slot` is on the screen.
    pub fn spot(&self, slot: u8, on: On) -> Option<Rect> {
        let c = self.sender(slot)?;
        Some(self.f.sub(Cards::place(c, area(on))))
    }

    #[cfg(test)]
    fn look(&self, slot: u8) -> Option<Variant> {
        self.sender(slot).map(|c| c.card.look)
    }
}

/// The cards as they are now.
#[derive(Clone, Debug, PartialEq)]
struct Show {
    cards: Vec<((i32, i32), Card)>,
    night: bool,
}

impl Part for Show {
    fn paint(&self) -> Canvas {
        let k = kit::skin(self.night);
        let mut c = sheet(ALL.0 + 2 * PAD.0, ALL.1 + 2 * PAD.1);
        for ((x, y), card) in &self.cards {
            c.draw(&postcard(card, &k), AT + PAD.0 + x, AT + PAD.1 + y);
        }
        c
    }
}

/// A name on its board, by itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Named {
    pub name: String,
    pub night: bool,
}

impl Part for Named {
    fn paint(&self) -> Canvas {
        let k = kit::skin(self.night);
        let w = plate_w(&self.name);
        let mut c = sheet(w, NAME_H);
        plate(&mut c, AT + w / 2, AT, &self.name, &k);
        c
    }
}

/// The postcards as they were last painted.
#[derive(Default)]
pub struct Album {
    cards: Painted<Show>,
    name: Painted<Named>,
}

impl Album {
    pub fn draw(&mut self, cards: &Cards, mouse: Mouse, night: bool) {
        let show = cards.show(mouse.at, night);
        self.cards.draw(show, cards.f, Vec2::ZERO, 1.0);
        if let Some((name, f)) = cards.label(mouse.at) {
            self.name.draw(Named { name, night }, f, Vec2::ZERO, 1.0);
        }
    }
}

/// They and where they go, for a picture.
pub fn picture(cards: &Cards, mouse: Mouse) -> Vec<(Canvas, Frame)> {
    let mut out = vec![(cards.show(mouse.at, false).paint(), cards.f)];
    let label = cards.label(mouse.at);
    out.extend(label.map(|(name, f)| (Named { name, night: false }.paint(), f)));
    out
}

/// The sea with a beach, or hills with pines.
fn view(sea: bool, (w, h): (i32, i32)) -> Canvas {
    let mut v = Canvas::filled(w, h, hex(0xa9d8ea));
    v.rect(0, 0, w, 26, hex(SKY));
    let cloud = hex(0xf4fafc);
    for (x, y) in [(18, 16), (92, 10)] {
        v.disc(x, y, 5, cloud);
        v.disc(x + 8, y - 2, 7, cloud);
        v.disc(x + 17, y, 5, cloud);
        v.rect(x - 4, y + 2, 26, 4, cloud);
    }
    if sea {
        v.rect(0, 46, w, 30, hex(0x4f9fc8));
        for i in 0..13 {
            let (x, y) = (i * 37 % w, 50 + i * 11 % 22);
            v.rect(x, y, 9, 1, hex(0xa6dcec));
        }
        v.rect(0, 74, w, 2, hex(0xe8f6f4));
        v.rect(0, 76, w, h - 76, hex(0xecd6a4));
    } else {
        for (x, r, col) in [(20, 46, 0x86a8b8), (76, 56, 0x7397a4), (150, 50, 0x86a8b8)] {
            v.disc(x, 92, r, hex(col));
        }
        v.rect(0, 68, w, h - 68, hex(0x8cc26a));
        for (x, y) in [(8, 72), (26, 78), (156, 74)] {
            let a = decor::bake(Item::Pine, Dress::new(Season::Summer));
            v.draw(&a.canvas, x - a.foot.0, y - a.foot.1);
        }
    }
    v
}

/// The stamp is the price.
fn stamp(fare: u32, k: &Skin) -> Canvas {
    let (_, _, w, h) = STAMP;
    let mut c = Canvas::filled(w, h, hex(0xfffaeb));
    for d in (0..h).step_by(4) {
        for (x, y) in [(d.min(w - 2), 0), (d.min(w - 2), h - 1)] {
            c.rect(x, y, 2, 1, hex(SKY));
        }
        c.rect(0, d, 1, 2, hex(SKY));
        c.rect(w - 1, d, 1, 2, hex(SKY));
    }
    c.rect(3, 3, w - 6, h - 6, hex(0xe9c46a));
    let n = fare.to_string();
    kit::icon(&mut c, Icon::Sprig, 9, 6);
    kit::text(&mut c, (w - kit::width(&n)) / 2, 20, &n, k.ink);
    c
}

/// A postcard from somebody who would like to move in: where they are now,
/// what they love beside them, and the fare as the stamp.
pub fn postcard(p: &Card, k: &Skin) -> Canvas {
    let (w, h) = CARD;
    let mut c = Canvas::new(w + 3, h + 3);
    c.rect_a(3, 3, w, h, O, 0.3);
    c.rect(0, 0, w, h, O);
    c.rect(1, 1, w - 2, h - 2, k.paper_lit);
    // The view, inside a white border that is wider below.
    let mut v = view(p.sea, (w - 2 * BORDER, h - 34));
    let look = the_book().dressed(p.look);
    let mut who = Canvas::new(WIDTH, book::HEIGHT);
    look.draw(&mut who, 0, 0, Pose::default());
    v.oval_a(62, 97, 24, 4, O, 0.25);
    v.draw(&who.scaled(4), 62 - WIDTH * 2, 98 - book::HEIGHT * 4);
    for (i, love) in p.loves.into_iter().enumerate() {
        let a = sized(love, 2);
        let x = 102 + i as i32 * 30;
        v.oval_a(x + a.w / 2, 96, a.w / 2, 2, O, 0.25);
        v.draw(&a, x, 97 - a.h);
    }
    c.draw(&v, BORDER, BORDER);
    let up = if p.on && p.can { 3 } else { 0 };
    if up > 0 {
        c.rect_a(STAMP.0 + 1, STAMP.1 + 1, STAMP.2, STAMP.3, O, 0.3);
    }
    let solid = if p.can { 1.0 } else { 0.45 };
    c.draw_a(&stamp(p.fare, k), STAMP.0, STAMP.1 - up, solid);
    kit::title(&mut c, 12, h - 23, &p.name, k.ink);
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::look_of;
    use crate::shelf::plate_w;
    use crate::ui::tests::{WINDOWS, inside, parts};
    use terrarium_core::camp::BuildingKind;
    use terrarium_core::homes::Upgrade;

    /// A town with beds to spare and Sprigs.
    fn town() -> (SimConfig, SimState) {
        let mut cfg = SimConfig::embedded().unwrap().with_fast_clock();
        cfg.life.enabled = false;
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.overseer.grant(5_000, &cfg.economy);
        while sim.villagers.iter().any(|v| v.home.is_none()) {
            sim.step(&cfg);
        }
        let homes = sim.buildings.iter();
        let homes = homes.filter(|b| b.kind == BuildingKind::Hut && b.complete());
        let homes: Vec<u32> = homes.map(|b| b.id).collect();
        for id in homes {
            sim.improve(id, Upgrade::Bigger, &cfg).unwrap();
        }
        assert!(sim.free_beds() >= 2);
        (cfg, sim)
    }

    fn cards(sim: &SimState, cfg: &SimConfig, (screen, s): (Vec2, f32)) -> Cards {
        Cards::new((sim, cfg), &Layout::new(screen, s, &parts()))
    }

    const SCREEN: (Vec2, f32) = (Vec2::new(1280.0, 720.0), 2.0);

    #[test]
    fn a_click_on_a_stamp_invites_who_is_on_the_card() {
        let (cfg, mut sim) = town();
        let all = cards(&sim, &cfg, SCREEN);
        let slot = 1;
        let stamp = all.spot(slot, On::Stamp).unwrap().center();
        assert_eq!(all.press(stamp), Some(slot));
        for on in [On::Face, On::Love(0), On::Love(1), On::Name] {
            let at = all.spot(slot, on).unwrap().center();
            assert_eq!(all.press(at), None);
            assert!(all.contains(at));
        }
        assert!(!all.contains(SCREEN.0 - 1.0));
        let look = all.look(slot).unwrap();
        let id = sim.invite(slot, &cfg).unwrap();
        assert_eq!(look_of(&sim, id), look, "the same face");
        let left = cards(&sim, &cfg, SCREEN);
        assert!(left.spot(slot, On::Stamp).is_none());
        let (was, now) = (all.spot(0, On::Stamp), left.spot(0, On::Stamp));
        assert_eq!(was, now, "the other stays where it was");
    }

    #[test]
    fn whatever_the_mouse_is_on_has_a_short_name() {
        let (cfg, mut sim) = town();
        let names = |sim: &SimState, cfg: &SimConfig| {
            let all = cards(sim, cfg, SCREEN);
            [On::Stamp, On::Face, On::Love(0), On::Name].map(|on| {
                let at = all.spot(0, on).unwrap().center();
                all.label(at).unwrap().0
            })
        };
        let card = sim.postcards(&cfg)[0].clone();
        let [stamp, face, love, name] = names(&sim, &cfg);
        assert_eq!((stamp.as_str(), face.as_str()), ("Invite", card.who.name()));
        assert_eq!(love, gift_name(card.likes[0]));
        assert!(name.contains(card.traits[0].name()));
        let mut full = cfg.clone();
        full.neighbors.town_cap = 1;
        full.neighbors.town_most = 1;
        assert_eq!(names(&sim, &full)[0], "Full town");
        for b in &mut sim.buildings {
            b.capacity = b.residents.len() as u32;
        }
        assert_eq!(names(&sim, &cfg)[0], "No free bed");
    }

    #[test]
    fn the_cards_fit_every_window_and_so_do_their_names() {
        let (cfg, sim) = town();
        for (screen, s) in WINDOWS {
            let whole = Rect::new(0.0, 0.0, screen.x, screen.y);
            let all = cards(&sim, &cfg, (screen, s));
            let [a, b] = [0, 1].map(|slot| all.card(slot).unwrap());
            assert!(!a.overlaps(&b));
            let sign = Layout::new(screen, s, &parts()).sign.rect();
            for r in [a, b] {
                assert!(inside(&r, &whole), "{screen} {r:?}");
                assert!(!r.overlaps(&sign), "{screen}");
            }
            for slot in [0, 1] {
                for on in [On::Stamp, On::Face, On::Love(0), On::Love(1), On::Name] {
                    let r = all.spot(slot, on).unwrap();
                    let (name, f) = all.label(r.center()).unwrap();
                    assert!(inside(&f.rect(), &whole), "{screen} {name}");
                    assert_eq!(f.w, plate_w(&name));
                    assert!(!f.contains(r.center()), "{name} hides what it names");
                }
            }
        }
    }

    #[test]
    fn a_card_that_cannot_be_used_looks_it() {
        let (cfg, sim) = town();
        let l = Layout::new(SCREEN.0, SCREEN.1, &parts());
        let paint = |cfg: &SimConfig| {
            let c = Cards::new((&sim, cfg), &l);
            c.show(Mouse::AWAY.at, false).paint()
        };
        let mut full = cfg.clone();
        full.neighbors.town_cap = 1;
        full.neighbors.town_most = 1;
        assert_ne!(paint(&cfg).rgba(), paint(&full).rgba());
    }
}
