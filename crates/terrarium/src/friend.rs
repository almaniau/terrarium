//! Who was clicked: what they are thinking of, how good a friend they are,
//! and their name, around them where they stand. What the mouse is on has a
//! short name. Where it all goes is decided here, so it is tested without a
//! window.

use macroquad::prelude::*;
use terrarium_core::neighbors::RequestKind;
use terrarium_core::people::{Gift, Job};
use terrarium_core::{SimConfig, SimState};

use crate::art::canvas::Canvas;
use crate::art::gather;
use crate::art::ui_kit::{self as kit, Icon};
use crate::cards::Named;
use crate::hud::{AT, Painted, Part, Round, sheet};
use crate::shelf::{NAME_H, plate, plate_w};
use crate::ui::{Area, Frame, Layout, Mouse};

/// How long each thought lasts, in seconds.
const THINKS: f64 = 3.0;
/// A thought, the row of hearts, and from one heart to the next.
const BUBBLE: (i32, i32) = (42, 48);
const ROW_H: i32 = 12;
const HEART: i32 = 10;
const TAG_H: i32 = ROW_H + 1 + NAME_H;

pub fn gift_name(g: Gift) -> &'static str {
    match g {
        Gift::Flowers => "Flowers",
        Gift::Cake => "Cake",
        Gift::Book => "Book",
        Gift::Kite => "Kite",
        Gift::Tools => "Tools",
        Gift::Scarf => "Scarf",
    }
}

pub fn gift_icon(g: Gift) -> Icon {
    match g {
        Gift::Flowers => Icon::Flowers,
        Gift::Cake => Icon::Treat,
        Gift::Book => Icon::Book,
        Gift::Kite => Icon::Toy,
        Gift::Tools => Icon::Tools,
        Gift::Scarf => Icon::Scarf,
    }
}

pub fn wish_icon(k: RequestKind) -> Icon {
    match k {
        RequestKind::Tree | RequestKind::Trees => Icon::Forest,
        RequestKind::Bench => Icon::Bench,
        RequestKind::Hearth => Icon::Hearth,
        RequestKind::Neighbor | RequestKind::Company => Icon::Invite,
        RequestKind::Food => Icon::Food,
        RequestKind::Land => Icon::Land,
    }
}

fn job_name(j: Job) -> &'static str {
    match j {
        Job::Waters => "Waters fields",
        Job::Cooks => "Cooks",
    }
}

pub fn sized(i: Icon, z: i32) -> Canvas {
    let (w, h) = kit::icon_size(i);
    let mut c = Canvas::new(w, h);
    kit::icon(&mut c, i, 0, 0);
    c.scaled(z)
}

/// What somebody has in mind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thought {
    Wants(RequestKind),
    Likes(Gift),
    /// There is something they like that the player does not know yet.
    Unknown,
    /// They were just given something, and love it or not.
    Thanks(bool),
}

impl Thought {
    fn icon(self) -> Icon {
        match self {
            Thought::Wants(k) => wish_icon(k),
            Thought::Likes(g) => gift_icon(g),
            Thought::Unknown => Icon::Dots,
            Thought::Thanks(true) => Icon::Heart,
            Thought::Thanks(false) => Icon::Company,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Thought::Wants(k) => match k {
                RequestKind::Tree | RequestKind::Trees => "Wants a tree",
                RequestKind::Bench => "Wants a bench",
                RequestKind::Hearth => "Wants a fireplace",
                RequestKind::Neighbor | RequestKind::Company => "Wants a neighbor",
                RequestKind::Food => "Wants food",
                RequestKind::Land => "Wants land",
            },
            Thought::Likes(g) => match g {
                Gift::Flowers => "Likes flowers",
                Gift::Cake => "Likes cake",
                Gift::Book => "Likes books",
                Gift::Kite => "Likes kites",
                Gift::Tools => "Likes tools",
                Gift::Scarf => "Likes scarves",
            },
            Thought::Unknown => "Not known yet",
            Thought::Thanks(true) => "Loves it",
            Thought::Thanks(false) => "Thanks you",
        }
    }
}

/// What villager `id` thinks of, in turn: a wish first, then what the player
/// knows they like.
fn thoughts(sim: &SimState, cfg: &SimConfig, id: u32) -> Vec<Thought> {
    let wish = sim.neighbors.request_of(id);
    let known = sim.known_likes(id, cfg);
    let more = wish.is_none() && known.len() < sim.likes(id).len();
    let wish = wish.map(|r| Thought::Wants(r.kind)).into_iter();
    wish.chain(known.into_iter().map(Thought::Likes))
        .chain(more.then_some(Thought::Unknown))
        .collect()
}

/// Who was clicked, as they are now.
#[derive(Clone, Debug, PartialEq)]
pub struct Friend {
    name: String,
    hearts: (u32, u32),
    job: Option<Job>,
    thought: Thought,
}

/// Where the thought is, and the hearts and the name.
#[derive(Clone, Copy, Debug)]
pub struct Places {
    pub bubble: Frame,
    pub tag: Frame,
}

impl Places {
    pub fn contains(&self, p: Vec2) -> bool {
        self.bubble.contains(p) || self.tag.contains(p)
    }
}

impl Friend {
    /// `thanks`: whether they love what they were given a moment ago.
    pub fn new(
        (sim, cfg): (&SimState, &SimConfig),
        id: u32,
        thanks: Option<bool>,
        now: f64,
    ) -> Option<Friend> {
        let v = sim.villager(id)?;
        let all = thoughts(sim, cfg, id);
        let turn = (now / THINKS) as usize % all.len();
        Some(Friend {
            name: v.name.clone(),
            hearts: (sim.hearts(id, cfg), cfg.neighbors.max_hearts),
            job: sim.job(id),
            thought: thanks.map_or(all[turn], Thought::Thanks),
        })
    }

    /// How wide the hearts are, and with what they took on.
    fn row(&self) -> (i32, i32) {
        let hearts = self.hearts.1 as i32 * HEART;
        (hearts, hearts + self.job.map_or(0, |_| 16))
    }

    fn tag_w(&self) -> i32 {
        plate_w(&self.name).max(self.row().1)
    }

    fn hearts_area(&self) -> Area {
        let (hearts, all) = self.row();
        ((self.tag_w() - all) / 2, 0, hearts, ROW_H)
    }

    fn job_area(&self) -> Area {
        let (x, y, w, h) = self.hearts_area();
        (x + w + 3, y, 13, h)
    }

    /// Around somebody whose feet are at `feet` and whose head reaches up to
    /// `head`, inside `room`.
    pub fn places(&self, feet: Vec2, head: f32, room: Rect, s: f32) -> Places {
        let frame = |(w, h): (i32, i32), y: f32| {
            let size = vec2(w as f32, h as f32) * s;
            let at = vec2(feet.x - size.x * 0.5, y);
            let most = vec2(room.right(), room.bottom()) - size;
            Frame {
                at: at.min(most).max(room.point()).round(),
                w,
                h,
                s,
            }
        };
        let (gap, tall) = (2.0 * s, BUBBLE.1 as f32 * s);
        let size = (self.tag_w(), TAG_H);
        let tag = frame(size, feet.y + gap);
        let bubble = frame(BUBBLE, (head - gap).min(tag.at.y - gap) - tall);
        let tag = frame(size, tag.at.y.max(bubble.rect().bottom() + gap));
        Places { bubble, tag }
    }

    /// The name of what is at `p`, and where it goes.
    pub fn label(&self, at: &Places, p: Vec2, room: Rect) -> Option<(String, Frame)> {
        let part = |a: Area| at.tag.sub(a).contains(p);
        let (name, r, over) = if at.bubble.contains(p) {
            (self.thought.name().to_string(), at.bubble.rect(), true)
        } else if part(self.hearts_area()) {
            let n = self.hearts.0;
            let s = if n == 1 { "" } else { "s" };
            (format!("{n} heart{s}"), at.tag.rect(), false)
        } else if let Some(j) = self.job.filter(|_| part(self.job_area())) {
            (job_name(j).to_string(), at.tag.rect(), false)
        } else {
            return None;
        };
        let (w, s) = (plate_w(&name), at.tag.s);
        let size = vec2(w as f32, NAME_H as f32) * s;
        let y = if over {
            r.y - size.y - 2.0 * s
        } else {
            r.bottom() + 2.0 * s
        };
        let most = vec2(room.right(), room.bottom()) - size;
        let corner = vec2(r.center().x - size.x * 0.5, y);
        let f = Frame {
            at: corner.min(most).max(room.point()).round(),
            w,
            h: NAME_H,
            s,
        };
        Some((name, f))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Bubble(Icon);

impl Part for Bubble {
    fn paint(&self) -> Canvas {
        let mut c = sheet(BUBBLE.0, BUBBLE.1);
        c.draw(&gather::mark(self.0).scaled(2), AT, AT);
        c
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Tag {
    who: Friend,
    night: bool,
}

impl Part for Tag {
    fn paint(&self) -> Canvas {
        let k = kit::skin(self.night);
        let f = &self.who;
        let w = f.tag_w();
        let mut c = sheet(w, TAG_H);
        let (x, y, _, _) = f.hearts_area();
        for i in 0..f.hearts.1 {
            let full = i < f.hearts.0;
            let icon = if full { Icon::Heart } else { Icon::NoHeart };
            kit::icon(&mut c, icon, AT + x + i as i32 * HEART, AT + y + 2);
        }
        if let Some(j) = f.job {
            let icon = match j {
                Job::Waters => Icon::Water,
                Job::Cooks => Icon::Food,
            };
            let (x, y, w, h) = f.job_area();
            kit::icon_mid(&mut c, icon, AT + x + w / 2, AT + y + h / 2);
        }
        plate(&mut c, AT + w / 2, AT + ROW_H + 1, &f.name, &k);
        c
    }
}

/// The three buttons beside the presents, and what each is called.
fn knobs(following: bool) -> [(Icon, &'static str); 3] {
    let follow = if following { "Stop" } else { "Follow" };
    [
        (Icon::Eye, follow),
        (Icon::Pen, "Rename"),
        (Icon::People, "About"),
    ]
}

/// Around who was clicked, as it was last painted.
#[derive(Default)]
pub struct Portrait {
    bubble: Painted<Bubble>,
    tag: Painted<Tag>,
    knobs: [Painted<Round>; 3],
    name: Painted<Named>,
}

impl Portrait {
    pub fn draw(&mut self, who: &Friend, at: &Places, room: Rect, mouse: Mouse, night: bool) {
        let bubble = Bubble(who.thought.icon());
        self.bubble.draw(bubble, at.bubble, Vec2::ZERO, 1.0);
        let tag = Tag {
            // Only what the tag shows: thoughts come and go.
            who: Friend {
                thought: Thought::Unknown,
                ..who.clone()
            },
            night,
        };
        self.tag.draw(tag, at.tag, Vec2::ZERO, 1.0);
        if let Some((name, f)) = who.label(at, mouse.at, room) {
            self.name.draw(Named { name, night }, f, Vec2::ZERO, 1.0);
        }
    }

    pub fn draw_knobs(&mut self, l: &Layout, following: bool, mouse: Mouse, night: bool) {
        for (i, (a, f)) in buttons(l, following, mouse, night).into_iter().enumerate() {
            self.knobs[i].draw(a, f, Vec2::ZERO, 1.0);
        }
        if let Some((name, f)) = knob_name(l, following, mouse.at) {
            self.name.draw(Named { name, night }, f, Vec2::ZERO, 1.0);
        }
    }
}

fn buttons(l: &Layout, following: bool, mouse: Mouse, night: bool) -> Vec<(Round, Frame)> {
    let all = l.friend.into_iter().flatten().zip(knobs(following));
    all.map(|(f, (icon, _))| (Round::plain(icon, mouse.on(f.rect()), night), f))
        .collect()
}

/// The name of the button at `p`, over it.
fn knob_name(l: &Layout, following: bool, p: Vec2) -> Option<(String, Frame)> {
    let mut all = l.friend?.into_iter().zip(knobs(following));
    let (f, (_, name)) = all.find(|(f, _)| f.contains(p))?;
    let w = plate_w(name);
    let size = vec2(w as f32, NAME_H as f32) * l.s;
    let x = f.rect().center().x - size.x * 0.5;
    let at = vec2(x.min(l.screen.x - size.x), f.at.y - size.y - 4.0 * l.s);
    let f = Frame {
        at: at.round(),
        w,
        h: NAME_H,
        s: l.s,
    };
    Some((name.to_string(), f))
}

/// All of it and where it goes, for a picture.
pub fn picture(
    who: &Friend,
    at: &Places,
    l: &Layout,
    room: Rect,
    mouse: Mouse,
) -> Vec<(Canvas, Frame)> {
    let night = false;
    let tag = Tag {
        who: who.clone(),
        night,
    };
    let mut out = vec![
        (Bubble(who.thought.icon()).paint(), at.bubble),
        (tag.paint(), at.tag),
    ];
    let all = buttons(l, false, mouse, night).into_iter();
    out.extend(all.map(|(a, f)| (a.paint(), f)));
    let label = who.label(at, mouse.at, room);
    let label = label.or_else(|| knob_name(l, false, mouse.at));
    out.extend(label.map(|(name, f)| (Named { name, night }.paint(), f)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{WINDOWS, inside};
    use terrarium_core::people::GIFTS;

    const WISHES: [RequestKind; 4] = [
        RequestKind::Tree,
        RequestKind::Bench,
        RequestKind::Hearth,
        RequestKind::Neighbor,
    ];

    fn town() -> (SimConfig, SimState, u32) {
        let mut cfg = SimConfig::embedded().unwrap().with_fast_clock();
        cfg.neighbors.request_daily_ppm = 0;
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        sim.overseer.grant(5_000, &cfg.economy);
        let id = sim.villagers[0].id;
        (cfg, sim, id)
    }

    #[test]
    fn they_think_of_what_they_like_once_you_know_it() {
        let (cfg, mut sim, id) = town();
        assert_eq!(thoughts(&sim, &cfg, id), [Thought::Unknown]);
        let likes = sim.likes(id);
        sim.give(id, likes[0], &cfg).unwrap();
        let known = thoughts(&sim, &cfg, id);
        assert_eq!(known[0], Thought::Likes(likes[0]));
        let mut fond = cfg.clone();
        fond.people.tells_hearts = 0;
        let all = thoughts(&sim, &fond, id);
        assert_eq!(all, likes.map(Thought::Likes), "a friend tells you both");
    }

    #[test]
    fn a_wish_comes_first() {
        let (mut cfg, mut sim, _) = town();
        cfg.neighbors.request_daily_ppm = 1_000_000;
        while sim.neighbors.requests().is_empty() {
            sim.step(&cfg);
        }
        let r = sim.neighbors.requests()[0].clone();
        let all = thoughts(&sim, &cfg, r.villager);
        assert_eq!(all[0], Thought::Wants(r.kind));
        let f = Friend::new((&sim, &cfg), r.villager, None, 0.0).unwrap();
        assert_eq!(f.thought, Thought::Wants(r.kind));
    }

    #[test]
    fn a_present_is_thanked_for_and_hearts_show() {
        let (cfg, mut sim, id) = town();
        let f = Friend::new((&sim, &cfg), id, Some(true), 0.0).unwrap();
        assert_eq!(f.thought, Thought::Thanks(true));
        assert_eq!(f.hearts, (0, cfg.neighbors.max_hearts));
        let mut much = cfg.clone();
        much.neighbors.visit_points = 300;
        sim.visit(id, &much);
        sim.take_on(id, Job::Cooks);
        let f = Friend::new((&sim, &cfg), id, None, 0.0).unwrap();
        assert_eq!((f.hearts.0, f.job), (3, Some(Job::Cooks)));
        assert_eq!(f.name, sim.villager(id).unwrap().name);
        assert!(Friend::new((&sim, &cfg), 9_999, None, 0.0).is_none());
    }

    #[test]
    fn everything_somebody_can_think_of_has_its_own_picture_and_a_short_name() {
        let gifts = GIFTS.map(Thought::Likes);
        let wants = WISHES.map(Thought::Wants);
        let thanks = [true, false].map(Thought::Thanks);
        let mut all = vec![Thought::Unknown];
        all.extend(gifts.into_iter().chain(wants).chain(thanks));
        let mut seen: Vec<Vec<u8>> = Vec::new();
        let mut names = Vec::new();
        for t in all {
            let c = gather::mark(t.icon()).rgba();
            assert!(!seen.contains(&c), "{t:?}");
            seen.push(c);
            let n = t.name();
            assert!(n.split(' ').count() <= 3 && !names.contains(&n), "{n}");
            names.push(n);
        }
        for j in [Job::Waters, Job::Cooks] {
            assert!(job_name(j).split(' ').count() <= 2);
        }
    }

    #[test]
    fn the_thought_and_the_name_stay_on_the_screen_and_apart() {
        let (cfg, mut sim, id) = town();
        sim.take_on(id, Job::Waters);
        for name in ["Wren", "Wilhelmina Montgomeryham"] {
            sim.rename_villager(id, name).unwrap();
            let f = Friend::new((&sim, &cfg), id, None, 0.0).unwrap();
            for (screen, s) in WINDOWS {
                let (s, floor) = (s.min(screen.x / 480.0).floor().max(1.0), screen.y * 0.75);
                let room = Rect::new(0.0, 0.0, screen.x, floor);
                for (x, y) in (0..=10).flat_map(|x| (0..=10).map(move |y| (x, y))) {
                    let feet = screen * vec2(x as f32, y as f32) / 10.0;
                    for tall in [20.0, 90.0] {
                        let at = f.places(feet, feet.y - tall, room, s);
                        let (a, b) = (at.bubble.rect(), at.tag.rect());
                        assert!(inside(&a, &room) && inside(&b, &room), "{screen} {feet}");
                        assert!(!a.overlaps(&b), "{screen} {feet}");
                    }
                }
                let at = f.places(screen * 0.5, screen.y * 0.4, room, s);
                let off = at.bubble.rect().center().x - screen.x * 0.5;
                assert!(off.abs() <= 1.0, "over their head");
                let (name, _) = f.label(&at, at.bubble.rect().center(), room).unwrap();
                assert_eq!(name, f.thought.name());
                let heart = at.tag.rect().point() + vec2(at.tag.w as f32 * 0.5, 4.0) * s;
                assert_eq!(f.label(&at, heart, room).unwrap().0, "0 hearts");
                assert!(f.label(&at, vec2(1.0, 1.0), room).is_none());
            }
        }
    }
}
