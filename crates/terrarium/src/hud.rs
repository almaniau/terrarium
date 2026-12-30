//! Paints the interface: each part on its own little canvas, one pixel per
//! font pixel, sent to the GPU only when what it shows changes. What a part
//! shows is plain data, so it is tested without a window; `ui` says where it
//! goes.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::OnceLock;

use macroquad::prelude::*;
use terrarium_core::camp::Building;
use terrarium_core::finds::Loot;
use terrarium_core::troubles::Need;
use terrarium_core::villager::{NEED_MAX, NEEDS, NeedKind, Villager};
use terrarium_core::{SimConfig, SimState};

use crate::art::book::{self, Book, HEAD_ROWS, Pose, Variant, WIDTH};
use crate::art::canvas::{Canvas, Rgb, hex};
use crate::art::kit::O;
use crate::art::trouble;
use crate::art::ui_kit::{self as ui, Icon, LINE, Press, Skin};
use crate::art::visitor::hat_icon;
use crate::naming::NameEntry;
use crate::sound::music::SONGS;
use crate::story;
use crate::ui::{
    Area, CHRONICLE_HEAD, CHRONICLE_LINE, DOCK_W, Dock as Docked, Frame, KNOB, Layout, Modal,
    Mouse, PLAYER_H, PLAYER_W, Parts, SIGN_H, SPEED_W, Side, chronicle_window, close_area,
    dock_room, modal_room, player_areas, speed_areas, villager_areas,
};

/// Clear pixels around every part, for its shadow and what sticks out.
const M: i32 = 4;
/// How long a panel takes to open, a note to slide in, and the mail to stop
/// wiggling, in seconds.
pub const POP: f32 = 0.18;
const SLIDE: f32 = 0.25;
const WIGGLE: f32 = 0.6;
/// Where a villager's facts start, after their labels, and how wide they are.
const FACT_X: i32 = 48;
const FACT_W: i32 = DOCK_W - 20 - FACT_X;
/// The same for their needs.
const NEED_X: i32 = 62;
const NEED_W: i32 = DOCK_W - 20 - NEED_X;
/// A warning, on paper.
const BAD_INK: Rgb = hex(0x94252f);
/// The widest a town's name is written large.
const TITLE_MOST: i32 = 220;

/// How far a thing that opens still has to go after `age` seconds, 1 to 0:
/// it goes a touch too far and settles.
pub fn settle(age: f32, over: f32) -> f32 {
    let u = (age / over).clamp(0.0, 1.0) - 1.0;
    if u == 0.0 {
        return 0.0;
    }
    -(2.70158 * u + 1.70158) * u * u
}

/// How far to the side something shaken is after `age` seconds, -1 to 1.
fn wiggle(age: f32) -> f32 {
    if age >= WIGGLE {
        return 0.0;
    }
    (age * 30.0).sin() * (1.0 - age / WIGGLE)
}

/// The interface is lit by lamps once the world is this dark.
pub fn by_night(darkness: f32) -> bool {
    darkness > 0.5
}

/// When what is open now opened.
#[derive(Debug)]
pub struct Since<K> {
    open: Option<(K, f64)>,
}

impl<K> Default for Since<K> {
    fn default() -> Self {
        Since { open: None }
    }
}

impl<K: PartialEq> Since<K> {
    /// How long `key` has been open.
    pub fn age(&mut self, key: Option<K>, now: f64) -> f32 {
        let same = self.open.as_ref().map(|(k, _)| k) == key.as_ref();
        if !same {
            self.open = key.map(|k| (k, now));
        }
        self.open.as_ref().map_or(0.0, |(_, t)| (now - t) as f32)
    }
}

/// When the last new letter came.
#[derive(Debug, Default)]
struct Mail {
    unread: Option<usize>,
    came: Option<f64>,
}

impl Mail {
    fn age(&mut self, unread: usize, now: f64) -> f32 {
        if self.unread.is_some_and(|n| unread > n) {
            self.came = Some(now);
        }
        self.unread = Some(unread);
        self.came.map_or(f32::INFINITY, |t| (now - t) as f32)
    }
}

/// Something with a picture of its own.
pub trait Part: PartialEq {
    /// Its picture, with `M` clear pixels on every side.
    fn paint(&self) -> Canvas;
}

/// A part as it was last painted.
pub struct Painted<D> {
    last: Option<D>,
    size: (i32, i32),
    texture: Option<Texture2D>,
}

impl<D> Default for Painted<D> {
    fn default() -> Self {
        Painted {
            last: None,
            size: (0, 0),
            texture: None,
        }
    }
}

impl<D: Part> Painted<D> {
    /// The new picture of `data`, if it is not the one there is.
    fn repaint(&mut self, data: D) -> Option<Canvas> {
        if self.last.as_ref() == Some(&data) {
            return None;
        }
        let c = data.paint();
        self.last = Some(data);
        Some(c)
    }

    /// Draw `data` at `f`, moved by `by` and faded to `alpha`.
    pub fn draw(&mut self, data: D, f: Frame, by: Vec2, alpha: f32) {
        if let Some(c) = self.repaint(data) {
            let bytes = c.rgba();
            match &self.texture {
                Some(t) if self.size == (c.w, c.h) => {
                    t.update_from_bytes(c.w as u32, c.h as u32, &bytes);
                }
                _ => {
                    let t = Texture2D::from_rgba8(c.w as u16, c.h as u16, &bytes);
                    t.set_filter(FilterMode::Nearest);
                    self.texture = Some(t);
                    self.size = (c.w, c.h);
                }
            }
        }
        let Some(tex) = &self.texture else {
            return;
        };
        let at = (f.at + by - M as f32 * f.s).round();
        draw_texture_ex(
            tex,
            at.x,
            at.y,
            Color::new(1.0, 1.0, 1.0, alpha),
            DrawTextureParams {
                dest_size: Some(vec2(self.size.0 as f32, self.size.1 as f32) * f.s),
                ..Default::default()
            },
        );
    }
}

/// A clear canvas for a part `w` by `h`.
pub fn sheet(w: i32, h: i32) -> Canvas {
    Canvas::new(w + 2 * M, h + 2 * M)
}

/// Where a part's own corner is on its canvas.
pub const AT: i32 = M;

fn rule(c: &mut Canvas, x: i32, y: i32, w: i32, k: &Skin) {
    for dx in (0..w - 2).step_by(5) {
        c.rect(x + dx, y, 3, 1, k.paper_edge);
    }
}

/// The close button of a panel, its corner at (x, y) on the canvas.
pub fn close(c: &mut Canvas, (x, y): (i32, i32), a: Area, k: &Skin, p: Press) {
    let (x, y) = (x + a.0, y + a.1);
    let dip = ui::button(c, (x, y, a.2, a.3), k, p);
    ui::icon(c, Icon::Close, x + 6, y + 5 + dip / 2);
}

/// A button with a word on it.
pub fn press(c: &mut Canvas, (x, y): (i32, i32), a: Area, s: &str, k: &Skin, p: Press) {
    let (x, y) = (x + a.0, y + a.1);
    let dip = ui::button(c, (x, y, a.2, a.3), k, p);
    let ink = if p == Press::Off { k.chalk } else { k.ink };
    let tx = x + (a.2 - ui::width(s)) / 2;
    ui::text(c, tx, y + (a.3 - 8) / 2 + dip / 2, s, ink);
}

/// A button with an arrow on it.
pub fn arrow(c: &mut Canvas, (x, y): (i32, i32), a: Area, i: Icon, k: &Skin, p: Press) {
    let (x, y) = (x + a.0, y + a.1);
    let dip = ui::button(c, (x, y, a.2, a.3), k, p);
    ui::icon_mid(c, i, x + a.2 / 2, y + a.3 / 2 - 1 + dip / 2);
}

/// Something painted differently for each state of the mouse on it.
fn pressed(m: Mouse, f: &Frame, a: Area) -> Press {
    m.on(f.sub(a))
}

/// From the straw hat on the sign to the number beside it.
const HAT_W: i32 = 17;

/// The town's name, its Sprigs, and its people.
#[derive(Clone, Debug, PartialEq)]
struct Sign {
    name: String,
    sprigs: u32,
    people: usize,
    /// Over for the day.
    visitors: usize,
    need: Option<Need>,
    tier: &'static str,
    press: Press,
    night: bool,
}

impl Sign {
    fn new(sim: &SimState, press: Press, night: bool) -> Self {
        Sign {
            name: sim.settlement.name.clone(),
            sprigs: sim.overseer.sprigs(),
            people: sim.villagers.len(),
            visitors: sim.visitors.here().len(),
            need: sim.needs(),
            tier: sim.settlement.tier.name(),
            press,
            night,
        }
    }

    fn large(&self) -> bool {
        ui::title_width(&self.name) <= TITLE_MOST
    }

    fn w(&self) -> i32 {
        let name = if self.large() {
            ui::title_width(&self.name)
        } else {
            ui::width(&self.name)
        };
        let row = self.tier_at() + ui::width(self.tier) - 10;
        (name.max(row) + 20).max(126)
    }

    /// Where the count of its people ends.
    fn people_end(&self) -> i32 {
        let sprigs = 24 + ui::width(&self.sprigs.to_string());
        sprigs + 27 + ui::width(&self.people.to_string())
    }

    /// The straw hat and how many visitors there are, while there are some.
    fn hat(&self) -> Option<Area> {
        let w = HAT_W + ui::width(&self.visitors.to_string());
        (self.visitors > 0).then(|| (self.people_end() + 12, 26, w, 14))
    }

    /// A small picture of what the town needs, while it needs something.
    fn need_at(&self) -> Option<Area> {
        let a = trouble::icon(self.need?);
        let x = self.hat().map_or(self.people_end(), |a| a.0 + a.2) + 12;
        Some((x, 32 - a.h / 2, a.w, a.h))
    }

    fn tier_at(&self) -> i32 {
        let last = self.need_at().or(self.hat());
        last.map_or(self.people_end(), |a| a.0 + a.2) + 12
    }
}

impl Part for Sign {
    fn paint(&self) -> Canvas {
        let k = ui::skin(self.night);
        let (x, y, w) = (AT, AT, self.w());
        let mut c = sheet(w, SIGN_H);
        ui::wood(&mut c, x, y, w, SIGN_H, &k);
        let ink = match self.press {
            Press::Normal => k.chalk,
            _ => k.button[0],
        };
        if self.large() {
            ui::title(&mut c, x + 10, y + 6, &self.name, ink);
        } else {
            ui::text(&mut c, x + 10, y + 12, &self.name, ink);
        }
        ui::icon(&mut c, Icon::Sprig, x + 9, y + 26);
        let end = ui::text(&mut c, x + 24, y + 29, &self.sprigs.to_string(), k.chalk);
        ui::icon(&mut c, Icon::People, end + 12, y + 26);
        ui::text(&mut c, end + 27, y + 29, &self.people.to_string(), k.chalk);
        if let Some(a) = self.hat() {
            c.draw(&hat_icon(), x + a.0, y + 29);
            let n = self.visitors.to_string();
            ui::text(&mut c, x + a.0 + HAT_W, y + 29, &n, k.chalk);
        }
        if let (Some(a), Some(n)) = (self.need_at(), self.need) {
            c.draw(&trouble::icon(n), x + a.0, y + a.1);
        }
        ui::text(&mut c, x + self.tier_at(), y + 29, self.tier, k.button[0]);
        c
    }
}

/// The sign as it is now, for a picture.
pub fn sign_picture(sim: &SimState) -> Canvas {
    Sign::new(sim, Press::Normal, false).paint()
}

/// The time of day; for developers also pause and speeds.
#[derive(Clone, Debug, PartialEq)]
struct Clock {
    time: String,
    moon: bool,
    /// The speed that is on (none while paused), and the mouse on each.
    speeds: Option<(Option<usize>, [Press; 4])>,
    night: bool,
}

/// As wide as any time needs, so it never jumps.
fn clock_w(dev: bool) -> i32 {
    28 + ui::width("10:00 AM").max(ui::width("12:44 PM")) + 9 + if dev { SPEED_W } else { 0 }
}

impl Part for Clock {
    fn paint(&self) -> Canvas {
        let k = ui::skin(self.night);
        let (x, y, w) = (AT, AT, clock_w(self.speeds.is_some()));
        let mut c = sheet(w, 25);
        ui::wood(&mut c, x, y, w, 25, &k);
        let (sky, icon) = if self.moon {
            (hex(0x4a5a94), Icon::Moon)
        } else {
            (hex(0x9fd4ee), Icon::Sun)
        };
        ui::slab(&mut c, x + 5, y + 4, 17, 17, sky);
        ui::icon_mid(&mut c, icon, x + 13, y + 12);
        ui::text(&mut c, x + 28, y + 9, &self.time, k.chalk);
        if let Some((on, all)) = self.speeds {
            for (i, a) in speed_areas(w).into_iter().enumerate() {
                let lit = if i == 0 {
                    on.is_none()
                } else {
                    on == Some(i - 1)
                };
                let p = if lit { Press::Down } else { all[i] };
                match i {
                    0 => arrow(&mut c, (x, y), a, Icon::Pause, &k, p),
                    _ => press(&mut c, (x, y), a, ["1", "2", "4"][i - 1], &k, p),
                }
            }
        }
        c
    }
}

/// What the music player tells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playing {
    /// One of `SONGS`.
    pub song: usize,
    pub on: bool,
    /// How far it has come, 0 to 1.
    pub share: f32,
    /// How well the player is seen, 0 to 1.
    pub seen: f32,
}

/// The music player is only there for a mouse that rests where it is.
#[derive(Default)]
pub struct Peek {
    open: bool,
    /// How long the mouse has said otherwise (s).
    wait: f32,
    seen: f32,
}

impl Peek {
    /// How long the mouse rests before it comes, how long it stays when the
    /// mouse has left, and how long both take (s).
    const REST: f32 = 0.25;
    const STAY: f32 = 0.6;
    const FADE: f32 = 0.15;

    /// `dt` later, with the mouse `over` its place, and `free`: not busy with
    /// anything else.
    pub fn turn(&mut self, over: bool, free: bool, dt: f32) {
        let want = over && (free || self.open);
        if want == self.open {
            self.wait = 0.0;
        } else {
            self.wait += dt;
            if self.wait >= if want { Self::REST } else { Self::STAY } {
                (self.open, self.wait) = (want, 0.0);
            }
        }
        let to = if self.open { 1.0 } else { 0.0 };
        let step = dt / Self::FADE;
        self.seen += (to - self.seen).clamp(-step, step);
    }

    pub fn seen(&self) -> f32 {
        self.seen
    }
}

/// Where its words start, and how wide they are.
const PLAYER_X: i32 = 75;
const PLAYER_TEXT: i32 = PLAYER_W - PLAYER_X - 8;

/// The music player.
#[derive(Clone, Debug, PartialEq)]
struct Player {
    song: usize,
    on: bool,
    /// How much of its line is full, in pixels.
    done: i32,
    /// The mouse on its three buttons.
    press: [Press; 3],
    night: bool,
}

impl Player {
    fn new(p: Playing, press: [Press; 3], night: bool) -> Self {
        Player {
            song: p.song,
            on: p.on,
            done: (p.share.clamp(0.0, 1.0) * PLAYER_TEXT as f32) as i32,
            press,
            night,
        }
    }
}

impl Part for Player {
    fn paint(&self) -> Canvas {
        let k = ui::skin(self.night);
        let mut c = sheet(PLAYER_W, PLAYER_H);
        ui::wood(&mut c, AT, AT, PLAYER_W, PLAYER_H, &k);
        let play = if self.on { Icon::Pause } else { Icon::Play };
        let all = player_areas().into_iter().zip(self.press);
        for ((a, p), i) in all.zip([Icon::Before, play, Icon::Next]) {
            arrow(&mut c, (AT, AT), a, i, &k, p);
        }
        let s = &SONGS[self.song];
        let x = AT + PLAYER_X;
        ui::text(&mut c, x, AT + 6, s.name, k.chalk);
        ui::text(&mut c, x, AT + 17, s.by, k.button[0]);
        c.rect(x, AT + PLAYER_H - 6, PLAYER_TEXT, 1, k.wood[2]);
        c.rect(x, AT + PLAYER_H - 6, self.done, 1, k.button[0]);
        c
    }
}

/// The player as it is in `l` with the mouse at `mouse`, and the name of the
/// button under it, for a picture.
pub fn player_picture(l: &Layout, p: Playing, mouse: Mouse, night: bool) -> Vec<(Canvas, Frame)> {
    let Some(f) = l.player else {
        return Vec::new();
    };
    let press = player_areas().map(|a| pressed(mouse, &f, a));
    let mut all = vec![(Player::new(p, press, night).paint(), f)];
    if let Some((name, about)) = song_tip(l, mouse.at, p) {
        let n = Note::new(None, vec![(name.into(), Ink::Plain)], night);
        all.push((n.paint(), tip_frame(l, n.w(), n.h(), about)));
    }
    all
}

/// What the button of the player at `p` is called.
fn song_tip(l: &Layout, p: Vec2, now: Playing) -> Option<(&'static str, Frame)> {
    let f = l.player.filter(|_| now.seen >= 1.0)?;
    let i = player_areas().iter().position(|a| f.sub(*a).contains(p))?;
    let play = if now.on { "Pause" } else { "Play" };
    Some((["Previous song", play, "Next song"][i], f))
}

/// Where a name `w` by `h` goes: under what it is about, or over it where
/// there is no room.
fn tip_frame(l: &Layout, w: i32, h: i32, about: Frame) -> Frame {
    let s = l.s;
    let r = about.rect();
    let (wide, tall) = (w as f32 * s, h as f32 * s);
    let under = r.bottom() + 5.0 * s;
    let y = if under + tall <= l.screen.y {
        under
    } else {
        r.y - 5.0 * s - tall
    };
    let x = r.x.min(l.screen.x - wide - 8.0 * s);
    Frame {
        at: vec2(x, y),
        w,
        h,
        s,
    }
}

/// A round button in the corner, with how many letters wait.
#[derive(Clone, Debug, PartialEq)]
pub struct Round {
    icon: Icon,
    badge: usize,
    press: Press,
    night: bool,
}

impl Round {
    pub fn plain(icon: Icon, press: Press, night: bool) -> Round {
        Round {
            icon,
            badge: 0,
            press,
            night,
        }
    }
}

impl Part for Round {
    fn paint(&self) -> Canvas {
        let k = ui::skin(self.night);
        let mut c = sheet(KNOB, KNOB);
        ui::knob(&mut c, AT, AT, &k, self.press);
        ui::icon_mid(&mut c, self.icon, AT + 13, AT + 12);
        if self.badge > 0 {
            let n = if self.badge > 9 {
                "9+".to_string()
            } else {
                self.badge.to_string()
            };
            let (x, y) = (AT + 24, AT + 3);
            let wide = if self.badge > 9 { 5 } else { 0 };
            for (r, col) in [(6, O), (5, hex(0xc9413c))] {
                c.disc(x, y, r, col);
                c.disc(x - wide, y, r, col);
                c.rect(x - wide, y - r, wide, 2 * r + 1, col);
            }
            let tx = x - (wide + ui::width(&n) - 1) / 2;
            ui::text(&mut c, tx, y - 3, &n, hex(0xffffff));
        }
        c
    }
}

pub fn the_book() -> &'static Book {
    static BOOK: OnceLock<Book> = OnceLock::new();
    BOOK.get_or_init(book::embedded_book)
}

/// What villager `id` looks like: the one on their postcard, if they came by
/// one.
pub fn look_of(sim: &SimState, id: u32) -> Variant {
    the_book().variant(sim.personality(id).name(), sim.soul(id))
}

/// What the panel about a villager shows.
#[derive(Clone, Debug, PartialEq)]
struct Person {
    name: String,
    under: [String; 2],
    look: Variant,
    blink: bool,
    hearts: (u32, u32),
    said: Vec<String>,
    wish: Vec<String>,
    facts: Vec<(String, String)>,
    /// How full each need's bar is, in pixels.
    needs: [i32; 4],
    following: bool,
}

/// From the top of a villager's panel to what is under the picture.
const FACE_H: i32 = 76;

impl Person {
    /// `v` as their panel shows them, leaving out what matters least until
    /// it is no taller than `room`.
    fn new(
        (sim, cfg): (&SimState, &SimConfig),
        v: &Villager,
        following: bool,
        t: f64,
        room: i32,
    ) -> Self {
        let who = sim.personality(v.id);
        let mut look = look_of(sim, v.id);
        let age = v.age_years(sim.tick, &cfg.time);
        look.elder = age >= cfg.life.elder_age;
        let w = DOCK_W - 20;
        let mut lines = story::neighbor_lines(sim, v, cfg).into_iter();
        let said = lines.next().map_or(Vec::new(), |s| ui::wrap(&s, w));
        let wish: Vec<String> = lines.flat_map(|s| ui::wrap(&s, w)).collect();

        let mut facts: Vec<(String, String)> = Vec::new();
        let mut fact = |label: &str, value: &str| {
            for (i, l) in ui::wrap(value, FACT_W).into_iter().take(2).enumerate() {
                facts.push((if i == 0 { label.into() } else { String::new() }, l));
            }
        };
        let doing = if v.sleeping {
            "Sleeping"
        } else {
            v.task.action.name()
        };
        fact("Doing", doing);
        let found = sim.finds.held_by(v.id).map(|what| match what {
            Loot::Find(kind) => cfg.finds.def(kind).name.clone(),
            Loot::Treasure => "Treasure".into(),
        });
        let holds = v.carrying.map(|(g, n)| format!("{n} {}", g.name()));
        let holds = found.or(holds);
        fact("Holds", holds.as_deref().unwrap_or("Nothing"));
        let home = v.home.map(|id| format!("Hut {}", id + 1));
        fact("Home", home.as_deref().unwrap_or("None yet"));
        for l in story::lineage_lines(sim, v, cfg) {
            if let Some((label, value)) = l.split_once(": ")
                && (label, value) != ("Children", "none")
                && value.is_char_boundary(1)
            {
                let (first, rest) = value.split_at(1);
                fact(label, &(first.to_uppercase() + rest));
            }
        }
        let traits: Vec<&str> = v.traits.iter().map(|t| t.name()).collect();
        if !traits.is_empty() {
            fact("Traits", &traits.join(", "));
        }

        let seed = f64::from(v.id % 7) * 0.6;
        let mut p = Person {
            name: v.name.clone(),
            under: [format!("Age {age}"), who.name().to_string()],
            look,
            blink: v.sleeping || (t + seed) % 4.2 < 0.15,
            hearts: (sim.hearts(v.id, cfg), cfg.neighbors.max_hearts),
            said,
            wish,
            facts,
            needs: NEEDS.map(|n| {
                let full = v.need(n) as f32 / NEED_MAX as f32;
                (full * (NEED_W - 2) as f32).round() as i32
            }),
            following,
        };
        for label in ["Traits", "Children", "Parents", "", "Partner"] {
            if p.height() <= room {
                return p;
            }
            match label {
                "" => p.said.clear(),
                _ => p.forget(label),
            }
        }
        if p.height() > room {
            p.wish.clear();
        }
        p
    }

    /// Leave out the fact called `label`, all its lines.
    fn forget(&mut self, label: &str) {
        let mut inside = false;
        self.facts.retain(|(l, _)| {
            inside = l == label || (inside && l.is_empty());
            !inside
        });
    }

    fn height(&self) -> i32 {
        let block = |n: usize| if n == 0 { 0 } else { n as i32 * LINE + 9 };
        FACE_H
            + block(self.said.len())
            + block(self.wish.len())
            + block(self.facts.len())
            + 4 * 13
            + 6
            + 36
    }

    fn paint(&self, c: &mut Canvas, h: i32, press_on: [Press; 3], k: &Skin) {
        portrait(c, AT + 9, AT + 9, self.look, self.blink);
        let tx = AT + 77;
        let room = DOCK_W - 77 - 8;
        // Beside the close button, or under it if long.
        if ui::title_width(&self.name) <= room - 20 {
            ui::title(c, tx, AT + 10, &self.name, k.ink);
        } else {
            let lines = ui::wrap(&self.name, room - 20);
            for (i, l) in lines.iter().take(2).enumerate() {
                ui::text(c, tx, AT + 9 + i as i32 * LINE, l, k.ink);
            }
        }
        for (i, l) in self.under.iter().enumerate() {
            ui::text(c, tx, AT + 33 + i as i32 * LINE, l, k.soft);
        }
        for i in 0..self.hearts.1 {
            let on = i < self.hearts.0;
            let icon = if on { Icon::Heart } else { Icon::NoHeart };
            ui::icon(c, icon, tx + i as i32 * 10, AT + 58);
        }

        let (x, w) = (AT + 10, DOCK_W - 20);
        let mut y = AT + FACE_H;
        for (lines, ink) in [(&self.said, k.soft), (&self.wish, k.ink)] {
            if lines.is_empty() {
                continue;
            }
            rule(c, x, y, w, k);
            for (i, l) in lines.iter().enumerate() {
                ui::text(c, x, y + 6 + i as i32 * LINE, l, ink);
            }
            y += lines.len() as i32 * LINE + 9;
        }
        rule(c, x, y, w, k);
        for (i, (label, value)) in self.facts.iter().enumerate() {
            let y = y + 6 + i as i32 * LINE;
            ui::text(c, x, y, label, k.soft);
            ui::text(c, x + FACT_X, y, value, k.ink);
        }
        y += self.facts.len() as i32 * LINE + 9;
        rule(c, x, y, w, k);
        y += 6;
        for (i, n) in NEEDS.into_iter().enumerate() {
            let (icon, label) = need(n);
            ui::icon(c, icon, x, y);
            ui::text(c, x + 14, y + 1, label, k.ink);
            let full = self.needs[i] as f32 / (NEED_W - 2) as f32;
            ui::bar(c, x + NEED_X, y, NEED_W, full, k);
            y += 13;
        }
        let [follow, rename] = villager_areas(DOCK_W, h);
        let word = if self.following {
            "Stop (F)"
        } else {
            "Follow (F)"
        };
        press(c, (AT, AT), follow, word, k, press_on[1]);
        press(c, (AT, AT), rename, "Name (N)", k, press_on[2]);
    }
}

fn need(n: NeedKind) -> (Icon, &'static str) {
    match n {
        NeedKind::Food => (Icon::Food, "Food"),
        NeedKind::Rest => (Icon::Rest, "Rest"),
        NeedKind::Shelter => (Icon::Shelter, "Shelter"),
        NeedKind::Social => (Icon::Company, "Company"),
    }
}

/// A face in a frame, three times its size in the world.
fn portrait(c: &mut Canvas, x: i32, y: i32, who: Variant, blink: bool) {
    let look = the_book().dressed(who);
    let (w, h) = (WIDTH + 4, HEAD_ROWS + 5);
    let mut face = Canvas::filled(w, h, hex(0xa9d8ea));
    face.disc(3, h + 3, 7, hex(0x8fc46a));
    face.disc(w - 4, h + 4, 9, hex(0x7ab35a));
    let pose = Pose {
        blink,
        ..Pose::default()
    };
    look.draw(&mut face, 2, 2, pose);
    let face = face.scaled(3);
    ui::slab(c, x, y, face.w + 6, face.h + 6, hex(0xfffaeb));
    c.draw(&face, x + 3, y + 3);
}

/// What the panel at the side is about.
#[derive(Clone, Debug, PartialEq)]
enum Card {
    Person(Box<Person>),
    /// A building's name and what there is to say about it.
    Building(String, Vec<String>),
}

impl Card {
    fn building((sim, cfg): (&SimState, &SimConfig), b: &Building) -> Self {
        let w = DOCK_W - 20;
        let mut all = story::building_lines(sim, b, cfg).into_iter();
        let name = all.next().unwrap_or_default();
        let (name, rest) = match name.split_once(" (") {
            Some((name, more)) => {
                let more = more.trim_end_matches(')');
                (
                    name.to_string(),
                    vec![more.replace("building", "Being built")],
                )
            }
            None => (name, Vec::new()),
        };
        let lines = rest.into_iter().chain(all);
        Card::Building(name, lines.flat_map(|l| ui::wrap(&l, w)).collect())
    }

    fn height(&self) -> i32 {
        match self {
            Card::Person(p) => p.height(),
            Card::Building(_, lines) => 32 + lines.len() as i32 * LINE + 10,
        }
    }

    fn kind(&self) -> Docked {
        match self {
            Card::Person(_) => Docked::Villager,
            Card::Building(..) => Docked::Building,
        }
    }
}

/// The panel at the side.
#[derive(Clone, Debug, PartialEq)]
struct Dock {
    card: Card,
    h: i32,
    /// The mouse on close, Follow, and Rename.
    press: [Press; 3],
    night: bool,
}

impl Part for Dock {
    fn paint(&self) -> Canvas {
        let k = ui::skin(self.night);
        let mut c = sheet(DOCK_W, self.h);
        ui::paper(&mut c, AT, AT, DOCK_W, self.h, &k);
        match &self.card {
            Card::Person(p) => p.paint(&mut c, self.h, self.press, &k),
            Card::Building(name, lines) => {
                ui::title(&mut c, AT + 10, AT + 8, name, k.ink);
                for (i, l) in lines.iter().enumerate() {
                    let y = AT + 32 + i as i32 * LINE;
                    ui::text(&mut c, AT + 10, y, l, k.soft);
                }
            }
        }
        let a = close_area(DOCK_W);
        close(&mut c, (AT, AT), a, &k, self.press[0]);
        c
    }
}

/// The chronicle, as a page of a journal.
#[derive(Clone, Debug, PartialEq)]
struct Journal {
    town: String,
    /// Dates and what happened, newest first.
    lines: Vec<(String, String)>,
    size: (i32, i32),
    night: bool,
}

/// Where what happened starts, after its date.
const DATE_W: i32 = 72;

impl Journal {
    fn new((sim, cfg): (&SimState, &SimConfig), scroll: usize, f: &Frame, rows: usize) -> Self {
        let all: Vec<_> = sim.chronicle.entries().collect();
        let shown = chronicle_window(all.len(), scroll, rows).into_iter();
        let lines = shown.map(|i| {
            let e = all[i];
            let text = story::event_text(&e.event);
            (
                story::date_label(e.tick, &sim.clock, &cfg.time),
                ui::fit(&text, f.w - 20 - DATE_W),
            )
        });
        Journal {
            town: sim.settlement.name.clone(),
            lines: lines.collect(),
            size: (f.w, f.h),
            night: false,
        }
    }
}

impl Part for Journal {
    fn paint(&self) -> Canvas {
        let k = ui::skin(self.night);
        let (w, h) = self.size;
        let mut c = sheet(w, h);
        ui::paper(&mut c, AT, AT, w, h, &k);
        let x = AT + 10;
        let end = ui::title(&mut c, x, AT + 8, "Chronicle", k.ink);
        let more = ui::fit(&format!("of {}. C closes", self.town), w - 24 - (end - x));
        ui::text(&mut c, end + 7, AT + 15, &more, k.soft);
        rule(&mut c, x, AT + CHRONICLE_HEAD - 5, w - 20, &k);
        for (i, (date, text)) in self.lines.iter().enumerate() {
            let y = AT + CHRONICLE_HEAD + i as i32 * CHRONICLE_LINE;
            ui::text(&mut c, x, y, date, k.soft);
            ui::text(&mut c, x + DATE_W, y, text, k.ink);
        }
        c
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Line {
    Text(String),
    /// A label and two amounts; is it the heading?
    Row(String, String, String),
    Gap,
}

/// The centered panel: letters, the ledger, the day's card.
#[derive(Clone, Debug, PartialEq)]
struct Page {
    kind: Modal,
    title: Vec<String>,
    under: String,
    lines: Vec<Line>,
    sign: Option<String>,
    /// Which letter it is.
    count: String,
    /// How much of the time away is caught up, in percent.
    done: Option<i32>,
    w: i32,
    h: i32,
}

/// From one line of a letter to the next, and what its buttons take.
const RULED: i32 = 13;
const FOOT: i32 = 40;

impl Page {
    /// `lines` as a page no taller than `room`: wider if they are many, and
    /// cut only if they still do not fit.
    fn new(kind: Modal, lines: &[String], progress: Option<f32>, room: i32) -> Self {
        let mut p = Page::of_width(kind, lines, progress, 268);
        for w in [340, 420] {
            if p.h > room {
                p = Page::of_width(kind, lines, progress, w);
            }
        }
        while p.h > room && p.lines.len() > 1 {
            p.lines.pop();
            p.h -= RULED;
        }
        p
    }

    fn of_width(kind: Modal, all: &[String], progress: Option<f32>, w: i32) -> Self {
        let mut all = all.iter().map(String::as_str);
        let (mut count, mut under) = (String::new(), String::new());
        if kind == Modal::Letter
            && let Some((n, date)) = all.next().and_then(|l| l.split_once('\t'))
        {
            (count, under) = (n.to_string(), date.to_string());
        }
        let mut title = all.next().unwrap_or_default().to_string();
        match kind {
            Modal::Ledger => under = std::mem::replace(&mut title, "Ledger".into()),
            Modal::CatchingUp => {
                let what = title.split("...").next().unwrap_or_default();
                title = what.to_string();
            }
            Modal::Letter => {}
        }
        if let Some((what, how_long)) = title.clone().split_once(" (") {
            let how_long = how_long.trim_end_matches(')');
            under = format!("{how_long}, until {under}");
            title = what.to_string();
        }
        let mut rest: Vec<&str> = all.collect();
        let signed = rest
            .last()
            .filter(|n| title.ends_with(&format!(" from {n}")));
        let sign = signed.map(|n| n.to_string());
        if sign.is_some() {
            rest.pop();
        }
        let mut lines = Vec::new();
        for l in rest {
            let mut cells = l.split('\t');
            match (cells.next(), cells.next(), cells.next()) {
                (Some(a), Some(b), Some(c)) => {
                    lines.push(Line::Row(a.into(), b.into(), c.into()));
                }
                _ if l.is_empty() => lines.push(Line::Gap),
                _ => lines.extend(ui::wrap(l, w - 34).into_iter().map(Line::Text)),
            }
        }
        let mut p = Page {
            kind,
            title: ui::wrap(&title, (w - 32 - stamp_w(kind)) / 2),
            under,
            lines,
            sign,
            count,
            done: progress.map(|p| (p.clamp(0.0, 1.0) * 100.0) as i32),
            w,
            h: 0,
        };
        p.h = p.body() + p.lines.len() as i32 * RULED + p.after() + FOOT;
        p
    }

    /// Where its lines start.
    fn body(&self) -> i32 {
        let mut y = 12 + self.title.len() as i32 * 21;
        if !self.under.is_empty() {
            y += 15;
        }
        if self.done.is_some() {
            y += 14;
        }
        let least = if stamp_w(self.kind) > 0 { 60 } else { 0 };
        (y + 4).max(least)
    }

    /// Is there no older letter, and no newer one?
    fn at_end(&self) -> [bool; 2] {
        let (i, n) = self.count.split_once(" of ").unwrap_or(("1", "1"));
        [i == "1", i == n]
    }

    fn after(&self) -> i32 {
        if self.sign.is_some() { 18 } else { 4 }
    }
}

/// The room for the stamp on what came by mail.
fn stamp_w(kind: Modal) -> i32 {
    match kind {
        Modal::Letter => 44,
        _ => 0,
    }
}

/// The stamp of a letter: a tree in a field, with toothed edges and half a
/// postmark.
fn stamp(c: &mut Canvas, x: i32, y: i32, k: &Skin) {
    c.rect(x, y, 34, 40, hex(0xfffaeb));
    for d in (0..34).step_by(4) {
        c.rect(x + d, y, 2, 1, k.paper);
        c.rect(x + d, y + 39, 2, 1, k.paper);
    }
    for d in (0..40).step_by(4) {
        c.rect(x, y + d, 1, 2, k.paper);
        c.rect(x + 33, y + d, 1, 2, k.paper);
    }
    c.rect(x + 4, y + 4, 26, 32, hex(0x9fd4ee));
    c.rect(x + 4, y + 26, 26, 10, hex(0x8fc46a));
    ui::icon(c, Icon::Forest, x + 11, y + 15);
    for r in [6.0_f32, 9.0] {
        for a in 0..48 {
            let t = a as f32 * std::f32::consts::TAU / 48.0;
            let px = x as f32 + 1.0 + r * t.cos();
            let py = (y + 28) as f32 + r * t.sin();
            c.blend(px.round() as i32, py.round() as i32, k.soft, 0.6);
        }
    }
}

/// The centered panel as it is now.
#[derive(Clone, Debug, PartialEq)]
struct Leaf {
    page: Page,
    /// The mouse on each of its buttons.
    press: Vec<Press>,
    h: i32,
    night: bool,
}

impl Part for Leaf {
    fn paint(&self) -> Canvas {
        let k = ui::skin(self.night);
        let (p, w, h) = (&self.page, self.page.w, self.h);
        let mut c = sheet(w, h);
        ui::paper(&mut c, AT, AT, w, h, &k);
        let x = AT + 16;
        let mut y = AT + 12;
        if stamp_w(p.kind) > 0 {
            stamp(&mut c, AT + w - 48, AT + 12, &k);
        }
        for t in &p.title {
            ui::title(&mut c, x, y, t, k.ink);
            y += 21;
        }
        let mut ux = x;
        if p.kind == Modal::Ledger {
            ui::icon(&mut c, Icon::Sprig, x, y - 2);
            ux += 15;
        }
        ui::text(&mut c, ux, y + 1, &p.under, k.soft);
        if let Some(done) = p.done {
            let bw = w - 32 - 34;
            // Always the color of a full bar: it is not a need.
            let full = bw * done / 100;
            ui::bar(&mut c, x, y + 3, bw, 1.0, &k);
            c.rect(x + 1 + full, y + 4, (bw - 2 - full).max(0), 6, k.paper_edge);
            let pct = format!("{done}%");
            ui::text(&mut c, x + w - 32 - ui::width(&pct), y + 3, &pct, k.ink);
        }
        let ruled: Rgb = std::array::from_fn(|i| {
            ((u16::from(k.paper[i]) * 2 + u16::from(k.paper_edge[i])) / 3) as u8
        });
        let mut y = AT + p.body();
        for (i, l) in p.lines.iter().enumerate() {
            match l {
                Line::Text(s) => {
                    if p.kind == Modal::Letter {
                        c.rect(x - 2, y + 10, w - 28, 1, ruled);
                    }
                    ui::text(&mut c, x, y, s, k.ink);
                }
                Line::Row(label, now, then) => {
                    let ink = if label.is_empty() { k.soft } else { k.ink };
                    if i > 0 {
                        c.rect(x - 2, y - 3, w - 28, 1, ruled);
                    }
                    ui::text(&mut c, x, y, label, ink);
                    let right = AT + w - 16;
                    let mid = right - 76;
                    ui::text(&mut c, mid - ui::width(now), y, now, ink);
                    ui::text(&mut c, right - ui::width(then), y, then, k.soft);
                }
                Line::Gap => {}
            }
            y += RULED;
        }
        if let Some(name) = &p.sign {
            let sx = AT + w - 18 - ui::width(name);
            ui::text(&mut c, sx, y + 5, name, k.ink);
        }
        let all = p.kind.buttons(w, h);
        for (i, (a, label, _)) in all.iter().enumerate() {
            let end = p.kind == Modal::Letter && i < 2 && p.at_end()[i];
            let on = if end { Press::Off } else { self.press[i] };
            match (p.kind, i) {
                (Modal::Letter, 0) => arrow(&mut c, (AT, AT), *a, Icon::Left, &k, on),
                (Modal::Letter, 1) => arrow(&mut c, (AT, AT), *a, Icon::Right, &k, on),
                _ => press(&mut c, (AT, AT), *a, label, &k, on),
            }
        }
        if p.kind == Modal::Letter {
            let (from, to) = (all[0].0.0 + all[0].0.2, all[1].0.0);
            let cx = AT + (from + to - ui::width(&p.count)) / 2;
            ui::text(&mut c, cx, AT + all[0].0.1 + 6, &p.count, k.soft);
        }
        c
    }
}

/// How a line of a note is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Plain,
    Soft,
    Bad,
}

/// A slip of paper with a few words on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    icon: Option<Icon>,
    lines: Vec<(String, Ink)>,
    night: bool,
}

impl Note {
    pub fn new(icon: Option<Icon>, lines: Vec<(String, Ink)>, night: bool) -> Self {
        Note { icon, lines, night }
    }

    /// `text` on lines at most `w` wide in all.
    fn wrapped(icon: Option<Icon>, text: &str, w: i32, night: bool) -> Self {
        let room = w - 20 - if icon.is_some() { 15 } else { 0 };
        let lines = ui::wrap(text, room).into_iter();
        Note::new(icon, lines.map(|l| (l, Ink::Plain)).collect(), night)
    }

    pub fn w(&self) -> i32 {
        let widest = self.lines.iter().map(|(l, _)| ui::width(l)).max();
        widest.unwrap_or(0) + 20 + if self.icon.is_some() { 15 } else { 0 }
    }

    pub fn h(&self) -> i32 {
        self.lines.len() as i32 * LINE + 12
    }

    pub fn frame(&self, at: Vec2, s: f32) -> Frame {
        Frame {
            at,
            w: self.w(),
            h: self.h(),
            s,
        }
    }
}

impl Part for Note {
    fn paint(&self) -> Canvas {
        let k = ui::skin(self.night);
        let (w, h) = (self.w(), self.h());
        let mut c = sheet(w, h);
        ui::paper(&mut c, AT, AT, w, h, &k);
        let mut x = AT + 10;
        if let Some(i) = self.icon {
            ui::icon_mid(&mut c, i, AT + 14, AT + h / 2);
            x += 15;
        }
        for (i, (l, ink)) in self.lines.iter().enumerate() {
            let col = match ink {
                Ink::Plain => k.ink,
                Ink::Soft => k.soft,
                Ink::Bad => BAD_INK,
            };
            ui::text(&mut c, x, AT + 7 + i as i32 * LINE, l, col);
        }
        c
    }
}

/// The rename box.
#[derive(Clone, Debug, PartialEq)]
struct NameBox {
    prompt: String,
    text: String,
    night: bool,
}

const NAME_BOX: (i32, i32) = (220, 66);

impl Part for NameBox {
    fn paint(&self) -> Canvas {
        let k = ui::skin(self.night);
        let (w, h) = NAME_BOX;
        let mut c = sheet(w, h);
        ui::paper(&mut c, AT, AT, w, h, &k);
        let x = AT + 12;
        ui::text(&mut c, x, AT + 9, &ui::fit(&self.prompt, w - 24), k.ink);
        ui::slab(&mut c, x, AT + 22, w - 24, 20, k.paper_lit);
        let end = ui::text(&mut c, x + 7, AT + 28, &self.text, k.ink);
        c.rect(end.max(x + 6) + 2, AT + 26, 1, 11, k.ink);
        let how = "Enter saves, Esc cancels";
        ui::text(&mut c, x, AT + 49, how, k.soft);
        c
    }
}

/// What there is to show besides the town itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct View<'a> {
    /// Index into `SPEEDS`, or None while paused.
    pub speed: Option<usize>,
    pub selected: Option<&'a Villager>,
    pub building: Option<&'a Building>,
    pub following: bool,
    pub chronicle: bool,
    /// Newest chronicle entries skipped (scrolled past).
    pub scroll: usize,
    pub naming: Option<&'a NameEntry>,
    pub shop: bool,
    /// How many things stand on the shelf.
    pub shelf: usize,
    /// The buttons for who was clicked.
    pub friend: bool,
    pub dev: bool,
    /// The centered panel, its lines, and the progress of catching up.
    pub modal: Option<(Modal, &'a [String], Option<f32>)>,
    /// What the music player shows while it is out.
    pub player: Option<Playing>,
}

/// Where everything is this frame, and what the larger panels say.
pub struct Plan {
    pub layout: Layout,
    card: Option<Card>,
    page: Option<Page>,
}

impl Plan {
    pub fn new(
        screen: Vec2,
        want: f32,
        side: Side,
        (sim, cfg): (&SimState, &SimConfig),
        v: &View,
        t: f64,
    ) -> Self {
        let room = dock_room(screen, want);
        let person = v.selected.map(|who| {
            let p = Person::new((sim, cfg), who, v.following, t, room);
            Card::Person(Box::new(p))
        });
        let card = person.or(v.building.map(|b| Card::building((sim, cfg), b)));
        let page = v.modal.map(|(kind, lines, progress)| {
            Page::new(kind, lines, progress, modal_room(screen, want))
        });
        let parts = Parts {
            sign: Sign::new(sim, Press::Normal, false).w(),
            clock: clock_w(v.dev),
            dock: card.as_ref().map(|c| (c.kind(), c.height(), side)),
            chronicle: v.chronicle,
            modal: page.as_ref().map(|p| (p.kind, p.w, p.h)),
            shelf: v.shelf,
            friend: v.friend,
            shop: v.shop,
            dev: v.dev,
            player: v.player.is_some(),
        };
        Plan {
            layout: Layout::new(screen, want, &parts),
            card,
            page,
        }
    }
}

/// What pointing at `p` tells, and the part it is about.
fn tip_at(
    l: &Layout,
    p: Vec2,
    (sim, cfg): (&SimState, &SimConfig),
) -> Option<(Vec<String>, Frame)> {
    let one = |s: &str| vec![s.to_string()];
    let sign = Sign::new(sim, Press::Normal, false);
    let on = |a: Option<Area>| a.is_some_and(|a| l.sign.sub(a).contains(p));
    if on(sign.hat()) {
        Some((one("Visitors"), l.sign))
    } else if let Some(n) = sign.need.filter(|_| on(sign.need_at())) {
        Some((one(n.name()), l.sign))
    } else if l.sign.contains(p) {
        let c = &sim.camp;
        let housed = sim.villagers.iter().filter(|v| v.home.is_some()).count();
        let lines = vec![
            format!("Food {}, wood {}, stone {}", c.food, c.wood, c.stone),
            format!("{housed} of {} have a home", sim.villagers.len()),
        ];
        Some((lines, l.sign))
    } else if l.clock.contains(p) {
        let cal = sim.calendar(cfg);
        Some((one(&story::day_text(&cal)), l.clock))
    } else if l.shop.contains(p) {
        Some((one("Shop (B)"), l.shop))
    } else if l.mail.contains(p) {
        Some((one("Mail (M)"), l.mail))
    } else if l.ledger.contains(p) {
        Some((one("Ledger (L)"), l.ledger))
    } else {
        None
    }
}

/// Everything painted, and when it opened.
#[derive(Default)]
pub struct Hud {
    sign: Painted<Sign>,
    clock: Painted<Clock>,
    player: Painted<Player>,
    knobs: [Painted<Round>; 3],
    dock: Painted<Dock>,
    journal: Painted<Journal>,
    leaf: Painted<Leaf>,
    name: Painted<NameBox>,
    tip: Painted<Note>,
    note: Painted<Note>,
    debug: Painted<Note>,
    docked: Since<(Docked, u32)>,
    opened: Since<Modal>,
    unrolled: Since<bool>,
    said: Since<u64>,
    mail: Mail,
}

impl Hud {
    pub fn draw(
        &mut self,
        plan: &Plan,
        (sim, cfg): (&SimState, &SimConfig),
        v: &View,
        mouse: Mouse,
        night: bool,
        now: f64,
    ) {
        let l = &plan.layout;
        let (still, s) = (Vec2::ZERO, l.s);
        // The centered panel has the mouse to itself.
        let over = mouse;
        let mouse = if l.modal.is_some() {
            Mouse::AWAY
        } else {
            mouse
        };

        let sign = Sign::new(sim, mouse.on(l.sign.rect()), night);
        self.sign.draw(sign, l.sign, still, 1.0);
        let minute = sim.calendar(cfg).minute_of_day;
        let areas = speed_areas(l.clock.w);
        let clock = Clock {
            time: story::time_label(minute),
            moon: !(6 * 60..18 * 60).contains(&minute),
            speeds: v
                .dev
                .then(|| (v.speed, areas.map(|a| pressed(mouse, &l.clock, a)))),
            night,
        };
        self.clock.draw(clock, l.clock, still, 1.0);

        if let (Some(f), Some(p)) = (l.player, v.player) {
            let press = player_areas().map(|a| pressed(mouse, &f, a));
            self.player
                .draw(Player::new(p, press, night), f, still, p.seen);
        }

        let unread = sim.mailbox.unread();
        let shaken = (wiggle(self.mail.age(unread, now)) * 2.0).round() * s;
        let open = |m: Modal| l.modal.is_some_and(|(k, _)| k == m);
        for (i, (icon, f, on)) in [
            (Icon::Shop, l.shop, v.shop),
            (Icon::Mail, l.mail, open(Modal::Letter)),
            (Icon::Ledger, l.ledger, open(Modal::Ledger)),
        ]
        .into_iter()
        .enumerate()
        {
            let mail = icon == Icon::Mail;
            let round = Round {
                icon,
                badge: if mail { unread } else { 0 },
                press: if on { Press::Down } else { mouse.on(f.rect()) },
                night,
            };
            let by = if mail { vec2(shaken, 0.0) } else { still };
            self.knobs[i].draw(round, f, by, 1.0);
        }

        let id = v.selected.map(|w| w.id).or(v.building.map(|b| b.id));
        let key = l.dock.map(|(kind, _)| (kind, id.unwrap_or(0)));
        let age = self.docked.age(key, now);
        if let (Some((_, f)), Some(card)) = (l.dock, &plan.card) {
            let [follow, rename] = villager_areas(f.w, f.h);
            let on = [close_area(f.w), follow, rename].map(|a| pressed(mouse, &f, a));
            let dock = Dock {
                card: card.clone(),
                h: f.h,
                press: on,
                night,
            };
            let from = if f.at.x < l.screen.x * 0.5 { -1.0 } else { 1.0 };
            let by = vec2(from * settle(age, POP) * 24.0 * s, 0.0);
            self.dock.draw(dock, f, by, shown(age));
        }
        let age = self.unrolled.age(l.chronicle.map(|_| true), now);
        if let Some(f) = l.chronicle {
            let rows = l.chronicle_rows();
            let page = Journal {
                night,
                ..Journal::new((sim, cfg), v.scroll, &f, rows)
            };
            let by = vec2(0.0, settle(age, POP) * 16.0 * s);
            self.journal.draw(page, f, by, shown(age));
        }

        let age = self.opened.age(l.modal.map(|(k, _)| k), now);
        if let (Some((kind, f)), Some(page)) = (l.modal, &plan.page) {
            let dim = Color::new(0.08, 0.05, 0.08, 0.35 * shown(age));
            draw_rectangle(0.0, 0.0, l.screen.x, l.screen.y, dim);
            let all = kind.buttons(f.w, f.h);
            let leaf = Leaf {
                page: page.clone(),
                press: all.iter().map(|(a, _, _)| pressed(over, &f, *a)).collect(),
                h: f.h,
                night,
            };
            let by = vec2(0.0, settle(age, POP) * 16.0 * s);
            self.leaf.draw(leaf, f, by, shown(age));
        }
        if let Some(n) = v.naming {
            let size = vec2(NAME_BOX.0 as f32, NAME_BOX.1 as f32) * s;
            let f = Frame {
                at: ((l.screen - size) * 0.5).round(),
                w: NAME_BOX.0,
                h: NAME_BOX.1,
                s,
            };
            let name = NameBox {
                prompt: n.prompt(),
                text: n.text().to_string(),
                night,
            };
            self.name.draw(name, f, still, 1.0);
        }
        let song = v.player.and_then(|p| song_tip(l, mouse.at, p));
        let song = song.map(|(name, f)| (vec![name.to_string()], f));
        if let Some((lines, about)) = tip_at(l, mouse.at, (sim, cfg)).or(song) {
            let lines = lines.into_iter().map(|t| (t, Ink::Plain)).collect();
            let n = Note::new(None, lines, night);
            let f = tip_frame(l, n.w(), n.h(), about);
            self.tip.draw(n, f, still, 1.0);
        }
    }

    /// Something that just happened, until `until`: it slides in at the left
    /// and out again. `sprigs` is what the money is called.
    pub fn note(
        &mut self,
        l: &Layout,
        (text, until): (&str, f64),
        sprigs: &str,
        night: bool,
        now: f64,
    ) {
        let mut h = DefaultHasher::new();
        (text, until.to_bits()).hash(&mut h);
        let age = self.said.age(Some(h.finish()), now);
        let icon = text.contains(sprigs).then_some(Icon::Sprig);
        let (at, most) = l.note();
        let n = Note::wrapped(icon, text, most, night);
        let left = ((until - now) as f32).max(0.0);
        let away = settle(age, SLIDE).max(1.0 - (left / SLIDE).min(1.0));
        let f = n.frame(at, l.s);
        let by = vec2(-away * 24.0 * l.s, 0.0);
        self.note
            .draw(n, f, by, shown(age).min(left / SLIDE).min(1.0));
    }

    /// Lines for developers, at the top right.
    pub fn debug(&mut self, l: &Layout, text: &str) {
        let lines = text.lines().map(|t| (t.to_string(), Ink::Plain));
        let n = Note::new(None, lines.collect(), false);
        let x = l.screen.x - (n.w() + 8) as f32 * l.s;
        let f = n.frame(vec2(x, l.right_top), l.s);
        self.debug.draw(n, f, Vec2::ZERO, 1.0);
    }
}

/// How solid something is `age` seconds after it opened.
pub fn shown(age: f32) -> f32 {
    (age / (POP * 0.6)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{WINDOWS, inside};
    use crate::ui::{dock_room, modal_room};
    use terrarium_core::away::{AwayReport, Letter, LetterBody};
    use terrarium_core::chronicle::{Entry, Event};
    use terrarium_core::settlement::{NAME_MAX_CHARS, Tier};

    fn town() -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap();
        let sim = SimState::new(42, &cfg).unwrap();
        (cfg, sim)
    }

    /// A town where every name is as long as names get.
    fn long_names() -> (SimConfig, SimState) {
        let (cfg, mut sim) = town();
        let long = "Wilhelmina Montgomeryham";
        assert_eq!(long.len(), NAME_MAX_CHARS);
        sim.rename_settlement(long).unwrap();
        for i in 0..sim.villagers.len() {
            let id = sim.villagers[i].id;
            sim.rename_villager(id, long).unwrap();
        }
        let ids: Vec<u32> = sim.villagers.iter().map(|v| v.id).collect();
        sim.villagers[0].partner = Some(ids[1]);
        sim.villagers[0].parents = [Some(ids[1]), Some(ids[2])];
        for v in &mut sim.villagers[3..6] {
            v.parents = [Some(ids[0]), Some(ids[1])];
        }
        sim.visit(ids[0], &cfg);
        (cfg, sim)
    }

    fn quiet<'a>() -> View<'a> {
        View {
            speed: Some(0),
            ..View::default()
        }
    }

    /// The panels, each in turn, with real texts.
    fn pages(cfg: &SimConfig, sim: &SimState) -> Vec<(Modal, Vec<String>, Option<f32>)> {
        let t = &cfg.time;
        let name = "Wilhelmina Montgomeryham".to_string();
        let highlight = |i: u64| Entry {
            tick: i * t.ticks_per_hour(),
            event: Event::Partnered {
                a: name.clone(),
                b: name.clone(),
            },
        };
        let away = AwayReport {
            from_tick: 0,
            to_tick: 75 * t.ticks_per_hour(),
            rested_ticks: 39 * t.ticks_per_hour(),
            quiet_days: 12,
            simulated_ticks: 12 * t.ticks_per_hour(),
            population_before: 19,
            population_after: 114,
            food_before: 1_050,
            food_after: 1_084,
            tier_before: Tier::Camp,
            tier_after: Tier::Hamlet,
            born: 14,
            died: 11,
            left: 10,
            arrived: 11,
            partnered: 12,
            built: 13,
            birthdays: 22,
            highlights: (0..8).map(highlight).collect(),
        };
        let farewell = LetterBody::Farewell {
            id: 1,
            name: name.clone(),
            age: 82,
            hearts: 3,
        };
        let letter = |body: LetterBody| {
            let l = Letter {
                tick: 0,
                read: false,
                body,
            };
            let mut lines = vec!["40 of 40\tDec 21, 2026".to_string()];
            lines.extend(story::letter_lines(&l, &sim.clock, cfg));
            (Modal::Letter, lines, None)
        };
        let busy = vec![
            story::catch_up_text(0.42),
            "Skip lets the rest of the time pass quietly.".into(),
        ];
        vec![
            (Modal::CatchingUp, busy, Some(0.42)),
            letter(LetterBody::Away(away)),
            letter(farewell),
            (Modal::Ledger, story::ledger_lines(sim, cfg), None),
        ]
    }

    #[test]
    fn the_same_thing_is_painted_once() {
        let mut p: Painted<Round> = Painted::default();
        let round = Round {
            icon: Icon::Shop,
            badge: 0,
            press: Press::Normal,
            night: false,
        };
        let first = p.repaint(round.clone());
        assert!(first.is_some_and(|c| c.rgba().iter().any(|&b| b > 0)));
        assert!(p.repaint(round.clone()).is_none(), "nothing changed");
        let night = Round {
            night: true,
            ..round
        };
        assert!(p.repaint(night).is_some());
    }

    #[test]
    fn the_real_interface_fits_every_window() {
        for (cfg, sim) in [town(), long_names()] {
            for (screen, want) in WINDOWS {
                let whole = Rect::new(0.0, 0.0, screen.x, screen.y);
                for selected in [None, sim.villagers.first()] {
                    for (chronicle, dev) in [(false, true), (true, false)] {
                        let v = View {
                            selected,
                            chronicle,
                            dev,
                            ..quiet()
                        };
                        let p = Plan::new(screen, want, Side::Right, (&sim, &cfg), &v, 0.0);
                        let all = p.layout.frames();
                        for (i, a) in all.iter().enumerate() {
                            assert!(inside(&a.rect(), &whole), "{screen} {a:?}");
                            for b in &all[..i] {
                                let apart = !a.rect().overlaps(&b.rect());
                                assert!(apart, "{screen} {a:?} over {b:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_villagers_panel_fits_and_always_shows_the_needs() {
        let (cfg, mut sim) = long_names();
        sim.villagers[0].carrying = Some((terrarium_core::villager::Good::Food, 12));
        for (screen, want) in WINDOWS {
            let room = dock_room(screen, want);
            let p = Person::new((&sim, &cfg), &sim.villagers[0], false, 0.0, room);
            assert!(p.height() <= room, "{screen}: {} in {room}", p.height());
            for (label, value) in &p.facts {
                assert!(ui::width(label) < FACT_X, "{label}");
                assert!(ui::width(value) <= FACT_W, "{value}");
            }
            for l in p.said.iter().chain(&p.wish) {
                assert!(ui::width(l) <= DOCK_W - 20, "{l}");
            }
            let has = |l: &str| p.facts.iter().any(|(x, _)| x == l);
            assert!(has("Doing") && has("Holds") && has("Home"));
        }
        let all = Person::new((&sim, &cfg), &sim.villagers[0], false, 0.0, 999);
        let least = Person::new((&sim, &cfg), &sim.villagers[0], false, 0.0, 0);
        assert!(least.height() < all.height());
        assert_eq!(least.needs, all.needs);
        assert!(all.facts.iter().any(|(l, _)| l == "Children"));
        let lone = Person::new((&sim, &cfg), &sim.villagers[7], false, 0.0, 999);
        let small = |v: &String| v.starts_with(|c: char| c.is_lowercase());
        assert!(
            !lone.facts.iter().any(|(_, v)| small(v)),
            "{:?}",
            lone.facts
        );
    }

    #[test]
    fn a_sleeper_has_closed_eyes_and_others_blink() {
        let (cfg, mut sim) = town();
        let blinks = |sim: &SimState, t: f64| {
            Person::new((sim, &cfg), &sim.villagers[0], false, t, 999).blink
        };
        let shut = (0..400).filter(|i| blinks(&sim, f64::from(*i) * 0.05));
        assert!((1..80).contains(&shut.count()), "now and then");
        sim.villagers[0].sleeping = true;
        assert!((0..400).all(|i| blinks(&sim, f64::from(i) * 0.05)));
    }

    #[test]
    fn every_page_fits_its_panel_in_every_window() {
        let (cfg, sim) = long_names();
        for (kind, lines, progress) in pages(&cfg, &sim) {
            for (screen, want) in WINDOWS {
                let room = modal_room(screen, want);
                let p = Page::new(kind, &lines, progress, room);
                assert!(p.h <= room, "{kind:?} at {screen}: {} in {room}", p.h);
                for l in &p.lines {
                    if let Line::Text(s) = l {
                        assert!(ui::width(s) <= p.w - 32, "{s}");
                    }
                }
                for t in &p.title {
                    assert!(ui::title_width(t) <= p.w - 32, "{t}");
                }
                assert!(!p.title.is_empty() && !p.lines.is_empty());
            }
        }
    }

    #[test]
    fn a_villagers_letter_is_signed_and_the_ledger_has_columns() {
        let (cfg, sim) = town();
        let all = pages(&cfg, &sim);
        let page = |i: usize| Page::new(all[i].0, &all[i].1, all[i].2, 292);
        assert_eq!(page(1).sign, None, "nobody signs the news from away");
        let bye = page(2);
        assert_eq!(bye.sign.as_deref(), Some("Wilhelmina Montgomeryham"));
        assert_eq!(bye.count, "40 of 40");
        assert_eq!(bye.at_end(), [false, true], "none newer");
        assert_eq!(bye.under, "Dec 21, 2026");
        let rows = page(3).lines;
        let row = |l: &&Line| matches!(l, Line::Row(..));
        assert!(rows.iter().filter(row).count() >= 8);
    }

    #[test]
    fn what_moves_comes_to_rest() {
        assert_eq!(settle(0.0, POP), 1.0);
        for t in [POP, POP * 2.0, 1e4] {
            assert_eq!(settle(t, POP), 0.0, "at rest from then on");
        }
        for i in 0..=20 {
            let x = settle(POP * i as f32 / 20.0, POP);
            assert!((-0.15..=1.0).contains(&x), "{x}");
        }
        assert!(wiggle(0.1) != 0.0 && wiggle(WIGGLE) == 0.0 && wiggle(1e4) == 0.0);
    }

    #[test]
    fn each_thing_that_opens_starts_its_own_clock() {
        let mut s: Since<u32> = Since::default();
        assert_eq!(s.age(None, 1.0), 0.0);
        assert_eq!(s.age(Some(1), 2.0), 0.0);
        assert_eq!(s.age(Some(1), 2.5), 0.5);
        assert_eq!(s.age(Some(2), 3.0), 0.0, "somebody else");
        s.age(None, 4.0);
        assert_eq!(s.age(Some(2), 5.0), 0.0, "opened again");
    }

    #[test]
    fn the_mail_wiggles_once_for_a_new_letter() {
        let mut m = Mail::default();
        assert_eq!(m.age(2, 0.0), f32::INFINITY, "old news at the start");
        assert_eq!(m.age(3, 1.0), 0.0);
        assert_eq!(m.age(3, 1.5), 0.5);
        assert_eq!(m.age(0, 2.0), 1.0, "reading them starts nothing");
    }

    #[test]
    fn pointing_at_a_sign_tells_more() {
        let (cfg, sim) = town();
        let l = Plan::new(
            vec2(1280.0, 720.0),
            2.0,
            Side::Right,
            (&sim, &cfg),
            &quiet(),
            0.0,
        )
        .layout;
        let says = |f: crate::ui::Frame| {
            let tip = tip_at(&l, f.rect().center(), (&sim, &cfg));
            tip.map(|(lines, _)| lines.join("; ")).unwrap_or_default()
        };
        assert!(says(l.sign).contains("Food") && says(l.sign).contains("home"));
        assert!(says(l.clock).contains("Mar 21, 2026"), "{}", says(l.clock));
        for (f, key) in [(l.shop, "(B)"), (l.mail, "(M)"), (l.ledger, "(L)")] {
            assert!(says(f).contains(key), "{}", says(f));
        }
        assert_eq!(tip_at(&l, vec2(640.0, 300.0), (&sim, &cfg)), None);
    }

    #[test]
    fn the_sign_counts_visitors_only_while_there_are_some_and_names_them() {
        let (cfg, mut sim) = crate::render::visitors::tests::town(&["lamp"]);
        let sign = |sim: &SimState| Sign::new(sim, Press::Normal, false);
        let (before, w) = (sign(&sim), sign(&sim).w());
        assert_eq!(before.hat(), None);
        while sim.visitors.here().is_empty() {
            sim.step(&cfg);
        }
        let now = sign(&sim);
        let hat = now.hat().expect("somebody is here");
        assert!(now.w() > w && hat.0 + hat.2 < now.w());
        let l = Plan::new(
            vec2(1280.0, 720.0),
            2.0,
            Side::Right,
            (&sim, &cfg),
            &quiet(),
            0.0,
        )
        .layout;
        let says = |p: Vec2| tip_at(&l, p, (&sim, &cfg)).map(|t| t.0.join("; "));
        let on = l.sign.sub(hat).center();
        assert_eq!(says(on).as_deref(), Some("Visitors"));
        let name = l.sign.sub((10, 6, 10, 10)).center();
        assert!(says(name).unwrap().contains("Food"));
    }

    #[test]
    fn the_sign_shows_what_the_town_needs_and_names_it() {
        for need in terrarium_core::troubles::NEEDS {
            let (cfg, mut sim) = crate::render::needs::tests::town(need);
            let sign = |sim: &SimState| Sign::new(sim, Press::Normal, false);
            let now = sign(&sim);
            let a = now.need_at().expect("something is needed");
            assert!(a.0 >= now.people_end() && a.0 + a.2 < now.w());
            assert!(now.tier_at() >= a.0 + a.2, "the words are clear of it");
            let l = Plan::new(
                vec2(1280.0, 720.0),
                2.0,
                Side::Right,
                (&sim, &cfg),
                &quiet(),
                0.0,
            )
            .layout;
            let tip = tip_at(&l, l.sign.sub(a).center(), (&sim, &cfg));
            assert_eq!(tip.unwrap().0, [need.name()]);
            let with = now.paint().rgba();
            sim.set_needs(false);
            assert_eq!(sign(&sim).need_at(), None);
            assert_ne!(with, sign(&sim).paint().rgba());
        }
    }

    #[test]
    fn the_player_has_room_for_every_song() {
        for s in &SONGS {
            for t in [s.name, s.by] {
                assert_eq!(ui::fit(t, PLAYER_TEXT), t);
            }
        }
        let bar = |on, share| {
            Player::new(
                Playing {
                    song: 2,
                    on,
                    share,
                    seen: 1.0,
                },
                [Press::Normal; 3],
                false,
            )
        };
        assert_ne!(
            bar(true, 0.0).paint().rgba(),
            bar(false, 0.0).paint().rgba()
        );
        assert_ne!(bar(true, 0.0).paint().rgba(), bar(true, 0.5).paint().rgba());
        assert!(
            bar(true, 0.5) == bar(true, 0.5001),
            "it is not painted for nothing"
        );
    }

    #[test]
    fn the_players_buttons_have_names() {
        let (cfg, sim) = town();
        let playing = Playing {
            song: 0,
            on: true,
            share: 0.0,
            seen: 1.0,
        };
        let v = View {
            player: Some(playing),
            ..quiet()
        };
        let size = vec2(1280.0, 720.0);
        let l = Plan::new(size, 2.0, Side::Right, (&sim, &cfg), &v, 0.0).layout;
        let f = l.player.expect("it is there");
        let says = |i: usize, on: bool| {
            let p = f.sub(player_areas()[i]).center();
            song_tip(&l, p, Playing { on, ..playing }).map(|t| t.0)
        };
        assert_eq!(says(0, true), Some("Previous song"));
        assert_eq!(says(1, true), Some("Pause"));
        assert_eq!(says(1, false), Some("Play"));
        assert_eq!(says(2, true), Some("Next song"));
        assert!(song_tip(&l, size * 0.5, playing).is_none());
        // There is no room for a name under it.
        let r = tip_frame(&l, 60, 23, f);
        assert!(r.rect().bottom() <= f.rect().y && r.at.x >= 0.0);
        let r = tip_frame(&l, 60, 23, l.mail);
        assert!(r.at.y >= l.mail.rect().bottom());
        assert!(r.rect().right() <= size.x);
    }

    /// How well it is seen after `secs` of the mouse `over` its place.
    fn peek(p: &mut Peek, over: bool, free: bool, secs: f32) -> f32 {
        for _ in 0..(secs * 60.0).round() as i32 {
            p.turn(over, free, 1.0 / 60.0);
        }
        p.seen()
    }

    #[test]
    fn the_player_comes_when_the_mouse_rests_there_and_goes_again() {
        let mut p = Peek::default();
        assert_eq!(p.seen(), 0.0, "nobody asked for it");
        assert_eq!(peek(&mut p, false, true, 60.0), 0.0);
        for _ in 0..20 {
            assert_eq!(peek(&mut p, true, true, 0.1), 0.0, "just passing");
            assert_eq!(peek(&mut p, false, true, 0.1), 0.0);
        }
        let mut last = 0.0;
        for _ in 0..60 {
            let now = peek(&mut p, true, true, 1.0 / 60.0);
            assert!((last..=last + 0.2).contains(&now), "it does not pop up");
            last = now;
        }
        assert_eq!(last, 1.0);
        assert_eq!(peek(&mut p, true, true, 60.0), 1.0, "as long as wanted");
        assert_eq!(peek(&mut p, false, true, 0.2), 1.0, "a slip is forgiven");
        assert_eq!(peek(&mut p, true, true, 0.1), 1.0);
        assert_eq!(peek(&mut p, false, true, 1.5), 0.0);
    }

    #[test]
    fn the_player_stays_away_while_something_else_is_done() {
        let mut p = Peek::default();
        assert_eq!(peek(&mut p, true, false, 10.0), 0.0, "digging there");
        assert_eq!(peek(&mut p, true, true, 1.0), 1.0);
        assert_eq!(peek(&mut p, true, false, 5.0), 1.0, "a press on it");
    }

    #[test]
    fn the_player_that_is_not_seen_has_no_names() {
        let (cfg, sim) = town();
        let l = |player| {
            let v = View { player, ..quiet() };
            let size = vec2(1280.0, 720.0);
            Plan::new(size, 2.0, Side::Right, (&sim, &cfg), &v, 0.0).layout
        };
        let now = Playing {
            song: 0,
            on: true,
            share: 0.0,
            seen: 0.5,
        };
        let shown = l(Some(now));
        let on = shown.player.unwrap().sub(player_areas()[2]).center();
        assert!(
            song_tip(&shown, on, now).is_none(),
            "not before it is there"
        );
        assert!(song_tip(&shown, on, Playing { seen: 1.0, ..now }).is_some());
        assert!(l(None).player.is_none());
    }

    #[test]
    fn lamplight_comes_with_the_dark() {
        assert!(!by_night(0.0) && !by_night(0.3));
        assert!(by_night(0.7) && by_night(1.0));
    }

    #[test]
    fn a_warning_can_be_read() {
        for night in [false, true] {
            let k = ui::skin(night);
            assert!(ui::contrast(BAD_INK, k.paper) >= 4.5, "night {night}");
        }
    }
}
