//! Tending a home: what can be done to one stands around it once it is
//! clicked, and the house itself shows what each would change before it is
//! paid for. What the mouse is on has a name and a price, and no more words
//! than that. What a click does is decided here, so it is tested without a window.

use macroquad::prelude::*;
use terrarium_core::build::{Garden, Lot};
use terrarium_core::camp::{Building, BuildingKind};
use terrarium_core::config::HomeConfig;
use terrarium_core::homes::{self, Fine, Next, Upgrade};
use terrarium_core::troubles::Need;
use terrarium_core::{SimConfig, SimState};

use crate::art::canvas::{Canvas, Rgb, hex};
use crate::art::grand::{self, Grand};
use crate::art::homes::{DOORS, Home, ROOFS, Warmth};
use crate::art::kit::O;
use crate::art::trouble;
use crate::art::ui_kit::{self as kit, Icon, Skin};
use crate::hud::{AT, Painted, Part, sheet};
use crate::shelf::{NAME_H, TAG_H, hang, plate, plate_w, tag_w};
use crate::ui::{Area, Frame, Mouse};

/// How long what is known about the ground beside a home holds, in ticks.
const FRESH_TICKS: u64 = 20;
/// How wide a token and a pot of paint are, and how far apart the pots are.
const TOKEN: i32 = 27;
const POT: i32 = 24;
const POT_STEP: i32 = 27;
const BED_STEP: i32 = 18;
/// Room around everything for a name and a price.
const PAD: (i32, i32) = (100, 48);

/// Something to click beside a home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Do(Upgrade),
    /// Take out the paint.
    Brush,
    /// Have the roof mended.
    Mend,
    /// Pick it up, to set it down somewhere else.
    Move,
    /// Save up for its next step.
    Grow(u8),
}

/// How much one click puts towards the next step of a home.
const SAVE: u32 = 250;

impl Button {
    /// What it is called, in a word or two.
    fn name(self) -> &'static str {
        const ROOF: [&str; 5] = [
            "Red roof",
            "Blue roof",
            "Green roof",
            "Purple roof",
            "Yellow roof",
        ];
        const DOOR: [&str; 5] = [
            "Teal door",
            "Red door",
            "Yellow door",
            "Blue door",
            "White door",
        ];
        match self {
            Button::Do(Upgrade::Bigger) => "Bigger home",
            Button::Do(Upgrade::Hearth) => "Fireplace",
            Button::Do(Upgrade::Garden) => "Garden",
            Button::Do(Upgrade::Roof(c)) => ROOF[usize::from(c)],
            Button::Do(Upgrade::Door(c)) => DOOR[usize::from(c)],
            Button::Do(Upgrade::Walls(c)) => grand::WALLS[usize::from(c)],
            Button::Do(Upgrade::Crown(c)) => grand::CROWNS[usize::from(c)],
            Button::Do(Upgrade::Arch(c)) => grand::ARCHES[usize::from(c)],
            Button::Grow(homes::MANOR) => "Manor",
            Button::Grow(_) => "Two floors",
            Button::Brush => "Paint",
            Button::Mend => "Mend roof",
            Button::Move => "Move",
        }
    }
}

/// How home `id` looks.
pub fn home_look(sim: &SimState, id: u32) -> Home {
    look_of(sim.estate.lot(id), sim.fine(id), need_of(sim, id))
}

/// What home `id` lacks.
fn need_of(sim: &SimState, id: u32) -> Option<Need> {
    let t = sim.troubles.now().filter(|t| t.place == Some(id))?;
    Some(t.need)
}

fn look_of(lot: Lot, fine: Fine, need: Option<Need>) -> Home {
    Home {
        big: lot.big,
        warmth: match need {
            _ if lot.hearth => Warmth::Hearth,
            Some(Need::Cold) => Warmth::Cold,
            _ => Warmth::Plain,
        },
        roof: usize::from(lot.roof),
        door: usize::from(lot.door),
        leaks: need == Some(Need::Leak),
        grand: Grand {
            step: fine.step,
            walls: fine.walls,
            crown: fine.crown,
            arch: fine.arch,
        },
        site: fine.building(),
    }
}

/// Whether building `id` is a home people can live in.
pub fn is_home(sim: &SimState, id: u32) -> bool {
    let home = |b: &Building| b.id == id && b.kind == BuildingKind::Hut && b.complete();
    sim.buildings.iter().any(home)
}

/// A home as it would be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preview {
    pub id: u32,
    pub home: Home,
    /// The west tile of a garden that is not there yet.
    pub garden: Option<u32>,
}

/// What there is to know about a building that was clicked.
#[derive(Clone, Debug, PartialEq)]
pub struct Facts {
    id: u32,
    /// People can live there: the rest is about homes.
    home: bool,
    lot: Lot,
    fine: Fine,
    /// What it can become next.
    next: Option<Next>,
    /// Who sleeps in each bed.
    beds: Vec<Option<String>>,
    /// Where a garden would go, if there is room for one.
    garden: Option<u32>,
    need: Option<Need>,
    sprigs: u32,
    cost: HomeConfig,
    /// What it costs to have the roof mended.
    mend: u32,
    /// And to have it moved.
    shift: u32,
}

impl Facts {
    fn price(&self, what: Upgrade) -> u32 {
        what.price(&self.cost)
    }

    /// The home has it already.
    fn has(&self, what: Upgrade) -> bool {
        let l = &self.lot;
        match what {
            Upgrade::Bigger => l.big,
            Upgrade::Hearth => l.hearth,
            Upgrade::Garden => l.garden != Garden::None,
            Upgrade::Roof(c) => l.roof == c,
            Upgrade::Door(c) => l.door == c,
            Upgrade::Walls(c) => self.fine.walls == c,
            Upgrade::Crown(c) => self.fine.crown == c,
            Upgrade::Arch(c) => self.fine.arch == c,
        }
    }

    /// The home with `button`'s change made, if it can be.
    pub fn preview(&self, button: Button) -> Option<Preview> {
        let what = match button {
            Button::Do(what) => what,
            Button::Mend => {
                let need = self.need.filter(|&n| n != Need::Leak);
                return Some(Preview {
                    id: self.id,
                    home: look_of(self.lot, self.fine, need),
                    garden: None,
                });
            }
            Button::Grow(step) => {
                let mut fine = self.fine;
                fine.step = step;
                return Some(Preview {
                    id: self.id,
                    home: look_of(self.lot, fine, self.need),
                    garden: None,
                });
            }
            Button::Brush | Button::Move => return None,
        };
        let none_yet = match what {
            Upgrade::Garden => self.garden.is_none(),
            Upgrade::Walls(_) => self.fine.step < homes::TWO_FLOORS,
            Upgrade::Crown(_) | Upgrade::Arch(_) => self.fine.step < homes::MANOR,
            _ => false,
        };
        if self.has(what) || none_yet {
            return None;
        }
        let (mut lot, mut fine) = (self.lot, self.fine);
        match what {
            Upgrade::Bigger => lot.big = true,
            Upgrade::Hearth => lot.hearth = true,
            Upgrade::Garden => {}
            Upgrade::Roof(c) => lot.roof = c,
            Upgrade::Door(c) => lot.door = c,
            Upgrade::Walls(c) => fine.walls = c,
            Upgrade::Crown(c) => fine.crown = c,
            Upgrade::Arch(c) => fine.arch = c,
        }
        Some(Preview {
            id: self.id,
            home: look_of(lot, fine, self.need),
            garden: self.garden.filter(|_| what == Upgrade::Garden),
        })
    }
}

/// The home being tended.
#[derive(Debug, Default)]
pub struct Tend {
    paint: bool,
    /// Which home, as it was when there was room for this garden.
    known: Option<(u32, Lot, u64, Option<u32>)>,
}

impl Tend {
    /// What there is to know about building `id`; None if there is none.
    pub fn facts(&mut self, id: u32, sim: &mut SimState, cfg: &SimConfig) -> Option<Facts> {
        let home = is_home(sim, id);
        if self.known.is_some_and(|(of, ..)| of != id) {
            self.put_away();
        }
        let lot = sim.estate.lot(id);
        let garden = match self.known {
            Some((_, was, since, garden))
                if was == lot && sim.tick.abs_diff(since) < FRESH_TICKS =>
            {
                garden
            }
            _ => {
                let garden = home.then(|| sim.garden_site(id, cfg)).flatten();
                self.known = Some((id, lot, sim.tick, garden));
                garden
            }
        };
        let b = sim.buildings.iter().find(|b| b.id == id)?;
        let mut beds: Vec<Option<String>> = Vec::new();
        if home {
            beds = b
                .residents
                .iter()
                .map(|&who| sim.villager(who).map(|v| v.name.clone()))
                .collect();
            beds.resize(beds.len().max(b.capacity as usize), None);
        }
        Some(Facts {
            id,
            home,
            lot,
            fine: sim.fine(id),
            next: sim.next_step(id, cfg).filter(|_| home),
            beds,
            garden,
            need: need_of(sim, id),
            sprigs: sim.overseer.sprigs(),
            cost: cfg.buildings.homes.clone(),
            mend: cfg.troubles.mend_price,
            shift: cfg.buildings.move_price,
        })
    }

    pub fn painting(&self) -> bool {
        self.paint
    }

    pub fn put_away(&mut self) {
        *self = Tend::default();
    }

    /// Esc or a right click. False if there was no paint to put away.
    pub fn back(&mut self) -> bool {
        std::mem::take(&mut self.paint)
    }

    /// A click on something beside home `id`.
    pub fn press(&mut self, id: u32, button: Button, sim: &mut SimState, cfg: &SimConfig) {
        match button {
            Button::Brush => self.paint = true,
            // What it cannot be, or what cannot be paid, takes nothing.
            Button::Do(what) => drop(sim.improve(id, what, cfg)),
            Button::Mend => drop(sim.mend_roof(id, cfg)),
            // Bit by bit, as much as there is.
            Button::Grow(_) => {
                let n = SAVE.min(sim.overseer.sprigs());
                let _ = sim.save_for(id, n, cfg);
            }
            // It goes in hand, and the shelf has that.
            Button::Move => {}
        }
        self.known = None;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Item {
    button: Button,
    area: Area,
    price: Option<u32>,
    /// There are Sprigs for it, and room.
    can: bool,
}

/// The name of what the mouse is on, and its price if it has one: where the
/// top middle of each is, and whether the price is out of reach.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Label {
    name: &'static str,
    at: (i32, i32),
    price: Option<(i32, i32, u32, bool)>,
}

/// Where everything around a home is on the screen.
#[derive(Clone, Debug)]
pub struct Yard {
    f: Frame,
    items: Vec<Item>,
    beds: Vec<(Area, Option<String>)>,
    screen: Vec2,
}

impl Yard {
    /// Around a home that stands on `foot` of the screen, where a texel of
    /// it is `texel` pixels wide.
    pub fn new(
        facts: &Facts,
        paint: bool,
        (foot, texel): (Vec2, f32),
        screen: Vec2,
        s: f32,
    ) -> Yard {
        let z = texel / s;
        let far = |texels: f32| (texels * z).round() as i32;
        let item = |button, area| {
            let price = match button {
                Button::Do(what) if !facts.has(what) => Some(facts.price(what)),
                Button::Mend => Some(facts.mend),
                Button::Move => Some(facts.shift).filter(|&n| n > 0),
                // What is still missing.
                Button::Grow(_) => facts.next.map(|n| n.missing),
                _ => None,
            };
            let room = button != Button::Do(Upgrade::Garden) || facts.garden.is_some();
            Item {
                button,
                area,
                price,
                can: match button {
                    Button::Grow(_) => facts.sprigs > 0,
                    _ => room && price.is_none_or(|n| n <= facts.sprigs),
                },
            }
        };
        // All from the foot of the house, in font pixels.
        let mut items = Vec::new();
        let mut beds = Vec::new();
        if paint {
            // Roofs beside the roof, and doors beside the door; between them
            // the walls, and over them the shapes, once there are those.
            let step = facts.fine.step;
            let (walls, shapes) = (step >= homes::TWO_FLOORS, step >= homes::MANOR);
            let across = if walls { i32::from(homes::WALLS) } else { 5 };
            let wide = (across - 1) * POT_STEP + POT;
            let from = far(18.0) + 12;
            let fits = foot.x + (from + wide) as f32 * s <= screen.x;
            let x = if fits { from } else { -from - wide };
            let roofs = if walls { -78 } else { far(-33.0).min(-66) };
            for c in 0..5 {
                let area = |y| (x + i32::from(c) * POT_STEP, y, POT, POT);
                items.push(item(Button::Do(Upgrade::Roof(c)), area(roofs)));
                items.push(item(Button::Do(Upgrade::Door(c)), area(-24)));
            }
            let mut row = |n: u8, x0: i32, y: i32, what: fn(u8) -> Upgrade| {
                for c in 0..n {
                    let area = (x + x0 + i32::from(c) * POT_STEP, y, POT, POT);
                    items.push(item(Button::Do(what(c)), area));
                }
            };
            if walls {
                row(homes::WALLS, 0, -51, Upgrade::Walls);
            }
            if shapes {
                row(homes::CROWNS, 0, -105, Upgrade::Crown);
                row(homes::ARCHES, 4 * POT_STEP, -105, Upgrade::Arch);
            }
        } else {
            let x = (far(20.0) + 8).max(2 * BED_STEP + TOKEN / 2 + 3);
            for (side, y, button) in [
                (-x, -40, Button::Do(Upgrade::Bigger)),
                (-x, -6, Button::Do(Upgrade::Hearth)),
                (-x, -40, Button::Grow(facts.next.map_or(0, |n| n.step))),
                (x, -40, Button::Do(Upgrade::Garden)),
                (x, -6, Button::Brush),
                (-x, -74, Button::Mend),
                (x, -74, Button::Move),
            ] {
                let had = match button {
                    Button::Do(what) => facts.has(what),
                    Button::Mend => facts.need != Some(Need::Leak),
                    Button::Grow(_) => facts.next.is_none(),
                    Button::Brush | Button::Move => false,
                };
                if !had && (facts.home || button == Button::Move) {
                    let half = TOKEN / 2;
                    items.push(item(button, (side - half, y - half, TOKEN, TOKEN)));
                }
            }
            let (w, h) = kit::icon_size(Icon::Bed);
            let n = facts.beds.len() as i32;
            for (i, who) in facts.beds.iter().enumerate() {
                let x = -n * BED_STEP / 2 + i as i32 * BED_STEP + (BED_STEP - w) / 2;
                beds.push(((x, 4, w, h), who.clone()));
            }
        }

        // The whole of it, moved so that nothing is off the screen.
        let areas = || items.iter().map(|i| i.area).chain(beds.iter().map(|b| b.0));
        let x0 = areas().map(|a| a.0).min().unwrap_or(0);
        let y0 = areas().map(|a| a.1).min().unwrap_or(0);
        let x1 = areas().map(|a| a.0 + a.2).max().unwrap_or(0);
        let y1 = areas().map(|a| a.1 + a.3).max().unwrap_or(0);
        let size = vec2((x1 - x0) as f32, (y1 - y0) as f32) * s;
        let at = foot + vec2(x0 as f32, y0 as f32) * s;
        let at = at.min(screen - size).max(Vec2::ZERO).floor();
        let pad = vec2(PAD.0 as f32, PAD.1 as f32) * s;
        let shift = |a: &mut Area| {
            a.0 += PAD.0 - x0;
            a.1 += PAD.1 - y0;
        };
        items.iter_mut().for_each(|i| shift(&mut i.area));
        beds.iter_mut().for_each(|b| shift(&mut b.0));
        Yard {
            f: Frame {
                at: at - pad,
                w: x1 - x0 + 2 * PAD.0,
                h: y1 - y0 + 2 * PAD.1,
                s,
            },
            items,
            beds,
            screen,
        }
    }

    /// Where `what` is on the screen.
    pub fn spot(&self, what: Button) -> Option<Rect> {
        let i = self.items.iter().find(|i| i.button == what)?;
        Some(self.f.sub(i.area))
    }

    pub fn bed(&self, i: usize) -> Rect {
        self.f.sub(self.beds[i].0)
    }

    fn item(&self, p: Vec2) -> Option<&Item> {
        self.items.iter().find(|i| self.f.sub(i.area).contains(p))
    }

    /// What the mouse is on.
    pub fn pointed(&self, p: Vec2) -> Option<Button> {
        self.item(p).map(|i| i.button)
    }

    fn bed_at(&self, p: Vec2) -> Option<&(Area, Option<String>)> {
        self.beds.iter().find(|b| self.f.sub(b.0).contains(p))
    }

    /// Whether a click there is for the home, and not for the map.
    pub fn contains(&self, p: Vec2) -> bool {
        self.item(p).is_some() || self.bed_at(p).is_some()
    }

    /// The name and price of `i`: beside a token, or over and under a pot,
    /// wherever there is room on the screen.
    fn label(&self, i: &Item) -> Label {
        let (x, y, w, h) = i.area;
        let mid = x + w / 2;
        let name = i.button.name();
        let half = plate_w(name).max(i.price.map_or(0, tag_w)) / 2 + 1;
        let tall = NAME_H + i.price.map_or(0, |_| TAG_H);
        // The screen, as the sheet counts.
        let edge = |at: f32| at / self.f.s;
        let x0 = edge(-self.f.at.x).ceil() as i32;
        let y0 = edge(-self.f.at.y).ceil() as i32;
        let x1 = edge(self.screen.x - self.f.at.x).floor() as i32;
        let y1 = edge(self.screen.y - self.f.at.y).floor() as i32;
        let across = |at: i32| at.min(x1 - half).max(x0 + half);
        let down = |at: i32| at.min(y1 - tall).max(y0);

        // The middle, the top of the name, and the top of the price.
        let stack = |mid: i32, top: i32| (mid, top, top + NAME_H);
        let out = w / 2 + 5 + half;
        let beside = |at: i32| stack(at, down(y - 5));
        let over = stack(across(mid), y - 5 - tall);
        let under = stack(across(mid), y + h + 2);
        let around = (across(mid), y - 5 - NAME_H, y + h - 3);
        let (near, far) = if mid < self.f.w / 2 {
            (beside(mid - out), beside(mid + out))
        } else {
            (beside(mid + out), beside(mid - out))
        };
        let tries = if w == POT {
            [around, over, under, near, far]
        } else {
            [near, far, over, under, around]
        };
        let fits = |&(mid, name, price): &(i32, i32, i32)| {
            let end = i.price.map_or(name + NAME_H, |_| price + TAG_H);
            mid - half >= x0 && mid + half <= x1 && name >= y0 && end <= y1
        };
        let (mid, top, hung) = tries.into_iter().find(fits).unwrap_or(tries[0]);
        Label {
            name,
            at: (mid, top),
            price: i.price.map(|n| (mid, hung, n, !i.can)),
        }
    }

    fn show(&self, facts: &Facts, mouse: Vec2, night: bool) -> Show {
        let on = self.item(mouse);
        let mut beds: Vec<Area> = self.beds.iter().map(|b| b.0).collect();
        if on.is_some_and(|i| i.button == Button::Do(Upgrade::Bigger)) {
            // As many as there would be.
            let (n, want) = (beds.len() as i32, facts.cost.beds as i32);
            if let Some(&(x, y, w, h)) = beds.first() {
                let from = x - (want - n).max(0) * BED_STEP / 2;
                let row = 0..want.max(n);
                beds = row.map(|i| (from + i * BED_STEP, y, w, h)).collect();
            }
        }
        let bed = self.bed_at(mouse);
        let name = bed.and_then(|(a, who)| Some((a.0 + a.2 / 2, a.1 + a.3 + 3, who.clone()?)));
        Show {
            size: (self.f.w, self.f.h),
            items: self
                .items
                .iter()
                .map(|i| (*i, on.is_some_and(|o| o == i)))
                .collect(),
            beds,
            label: on.map(|i| self.label(i)),
            name,
            night,
        }
    }
}

/// What stands around a home, as it is now.
#[derive(Clone, Debug, PartialEq)]
struct Show {
    size: (i32, i32),
    /// Each, and whether the mouse is on it.
    items: Vec<(Item, bool)>,
    beds: Vec<Area>,
    /// The name and price of what the mouse is on.
    label: Option<Label>,
    /// Who sleeps in the bed the mouse is on.
    name: Option<(i32, i32, String)>,
    night: bool,
}

impl Part for Show {
    fn paint(&self) -> Canvas {
        let k = kit::skin(self.night);
        let mut c = sheet(self.size.0, self.size.1);
        for (i, on) in &self.items {
            let (x, y) = (AT + i.area.0, AT + i.area.1);
            let a = match i.button {
                Button::Do(Upgrade::Bigger) => token(Icon::Bed, *on, &k),
                Button::Do(Upgrade::Hearth) => token(Icon::Hearth, *on, &k),
                Button::Do(Upgrade::Garden) => token(Icon::Sprout, *on, &k),
                Button::Brush => token(Icon::Brush, *on, &k),
                Button::Mend => mend(*on, &k),
                Button::Move => token(Icon::Move, *on, &k),
                Button::Do(Upgrade::Roof(n)) => pot(ROOFS[usize::from(n)][1]).scaled(2),
                Button::Do(Upgrade::Door(n)) => pot(DOORS[usize::from(n)][0]).scaled(2),
                Button::Do(Upgrade::Walls(n)) => grand::wall_card(n).scaled(2),
                Button::Do(Upgrade::Crown(n)) => grand::crown_card(n).scaled(2),
                Button::Do(Upgrade::Arch(n)) => grand::arch_card(n).scaled(2),
                Button::Grow(_) => token(Icon::Build, *on, &k),
            };
            // The color it has is not for sale, and neither is what there
            // are no Sprigs for.
            let new = i.price.is_some() || matches!(i.button, Button::Brush | Button::Move);
            let up = if *on && new && i.can { 3 } else { 0 };
            c.draw_a(&a, x, y - up, if new && i.can { 1.0 } else { 0.45 });
        }
        let (w, h) = kit::icon_size(Icon::Bed);
        let mut bed = Canvas::new(w, h);
        kit::icon(&mut bed, Icon::Bed, 0, 0);
        for a in &self.beds {
            c.draw(&bed, AT + a.0, AT + a.1);
        }
        if let Some(l) = &self.label {
            if let Some((x, y, n, short)) = l.price {
                hang(&mut c, AT + x, AT + y, n, short, &k);
            }
            plate(&mut c, AT + l.at.0, AT + l.at.1, l.name, &k);
        }
        if let Some((mid, y, name)) = &self.name {
            plate(&mut c, AT + mid, AT + y, name, &k);
        }
        c
    }
}

/// A round token with a picture.
fn token(i: Icon, on: bool, k: &Skin) -> Canvas {
    let mut c = blank(on, k);
    kit::icon_mid(&mut c, i, 13, 12);
    c
}

/// A hammer on one.
fn mend(on: bool, k: &Skin) -> Canvas {
    let mut c = blank(on, k);
    let a = trouble::hammer();
    c.draw(&a, 13 - a.w / 2, 12 - a.h / 2);
    c
}

fn blank(on: bool, k: &Skin) -> Canvas {
    let mut c = Canvas::new(TOKEN + 1, TOKEN + 3);
    let p = if on {
        kit::Press::Hover
    } else {
        kit::Press::Normal
    };
    kit::knob(&mut c, 0, 0, k, p);
    c
}

/// A pot of paint.
pub fn pot(col: Rgb) -> Canvas {
    let mut c = Canvas::new(12, 12);
    c.rect(1, 1, 10, 10, O);
    c.rect(2, 4, 8, 6, hex(0xc4cdd8));
    c.rect(8, 4, 2, 6, hex(0x8e9aac));
    c.rect(2, 2, 8, 3, col);
    c.rect(4, 5, 2, 3, col);
    c
}

/// What stands around a home as it was last painted.
#[derive(Default)]
pub struct Tokens(Painted<Show>);

impl Tokens {
    pub fn draw(&mut self, yard: &Yard, facts: &Facts, mouse: Mouse, night: bool) {
        let show = yard.show(facts, mouse.at, night);
        self.0.draw(show, yard.f, Vec2::ZERO, 1.0);
    }
}

/// It and where it goes, for a picture.
pub fn picture(yard: &Yard, facts: &Facts, mouse: Mouse) -> (Canvas, Frame) {
    (yard.show(facts, mouse.at, false).paint(), yard.f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{WINDOWS, inside};
    use terrarium_core::build::Garden;
    use terrarium_core::camp;

    /// A town with a finished home there is room for a garden by, and its id.
    fn town() -> (SimConfig, SimState, u32) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        for _ in 0..100_000 {
            sim.step(&cfg);
            let home = |b: &&Building| b.kind == BuildingKind::Hut && b.complete();
            let id = sim.buildings.iter().find(home).map(|b| b.id);
            if let Some(id) = id
                && sim.garden_site(id, &cfg).is_some()
            {
                sim.overseer.grant(5_000, &cfg.economy);
                return (cfg, sim, id);
            }
        }
        panic!("no home was built");
    }

    impl Yard {
        fn price(&self, what: Button) -> Option<(u32, bool)> {
            let i = self.items.iter().find(|i| i.button == what)?;
            Some((i.price?, i.can))
        }

        fn sleeper(&self, p: Vec2) -> Option<&str> {
            self.bed_at(p)?.1.as_deref()
        }

        fn spots(&self) -> Vec<Rect> {
            let beds = self.beds.iter().map(|b| b.0);
            let all = self.items.iter().map(|i| i.area).chain(beds);
            all.map(|a| self.f.sub(a)).collect()
        }
    }

    impl Label {
        fn areas(&self) -> Vec<Area> {
            let w = plate_w(self.name);
            let mut all = vec![(self.at.0 - w / 2, self.at.1, w, NAME_H)];
            all.extend(self.price.map(|(x, y, n, _)| {
                let w = tag_w(n);
                (x - w / 2, y, w, TAG_H)
            }));
            all
        }
    }

    const SCREEN: Vec2 = vec2(1280.0, 720.0);

    fn yard(t: &mut Tend, id: u32, sim: &mut SimState, cfg: &SimConfig) -> Yard {
        let f = t.facts(id, sim, cfg).unwrap();
        Yard::new(&f, t.painting(), (vec2(640.0, 400.0), 4.0), SCREEN, 2.0)
    }

    fn click(t: &mut Tend, what: Button, id: u32, sim: &mut SimState, cfg: &SimConfig) {
        let y = yard(t, id, sim, cfg);
        let at = y.spot(what).unwrap().center();
        assert_eq!(y.pointed(at), Some(what));
        t.press(id, what, sim, cfg);
    }

    /// Pay for the next step of home `id` and let it be built.
    fn grow(id: u32, sim: &mut SimState, cfg: &SimConfig) {
        sim.save_for(id, u32::MAX, cfg).unwrap();
        for _ in 0..cfg.time.ticks_per_day + 5 {
            sim.step(cfg);
        }
    }

    #[test]
    fn the_next_step_is_paid_for_click_by_click() {
        let (cfg, mut sim, id) = town();
        let mut t = Tend::default();
        let (two, manor) = (Button::Grow(1), Button::Grow(2));
        assert!(yard(&mut t, id, &mut sim, &cfg).spot(two).is_none());
        sim.improve(id, Upgrade::Bigger, &cfg).unwrap();
        let mut left = cfg.buildings.homes.two_floors;
        let was = home_look(&sim, id);
        while left > 0 {
            let y = yard(&mut t, id, &mut sim, &cfg);
            assert_eq!(y.price(two), Some((left, true)));
            assert!(y.spot(manor).is_none(), "one after another");
            let had = sim.overseer.sprigs();
            click(&mut t, two, id, &mut sim, &cfg);
            left -= had - sim.overseer.sprigs();
        }
        // It goes up around the home, and there is nothing to click.
        assert!(yard(&mut t, id, &mut sim, &cfg).spot(two).is_none());
        assert_eq!(home_look(&sim, id), Home { site: true, ..was });
        for _ in 0..cfg.time.ticks_per_day + 5 {
            sim.step(&cfg);
        }
        let now = home_look(&sim, id);
        assert_eq!((now.grand.step, now.site), (1, false));
        let y = yard(&mut t, id, &mut sim, &cfg);
        assert_eq!(y.price(manor).unwrap().0, cfg.buildings.homes.manor);
        assert_eq!((two.name(), manor.name()), ("Two floors", "Manor"));
    }

    #[test]
    fn a_click_takes_no_more_than_there_is() {
        let (cfg, mut sim, id) = town();
        let mut t = Tend::default();
        sim.improve(id, Upgrade::Bigger, &cfg).unwrap();
        sim.overseer = SimState::new(1, &cfg).unwrap().overseer;
        let had = sim.overseer.sprigs();
        assert!(had > 0 && had < 250);
        click(&mut t, Button::Grow(1), id, &mut sim, &cfg);
        assert_eq!((sim.overseer.sprigs(), sim.fine(id).paid), (0, had));
        let y = yard(&mut t, id, &mut sim, &cfg);
        assert_eq!(y.price(Button::Grow(1)), Some((1_200 - had, false)));
    }

    #[test]
    fn the_mouse_on_the_next_step_shows_it() {
        let (cfg, mut sim, id) = town();
        sim.improve(id, Upgrade::Bigger, &cfg).unwrap();
        let mut t = Tend::default();
        let f = t.facts(id, &mut sim, &cfg).unwrap();
        let p = f.preview(Button::Grow(1)).unwrap();
        assert_eq!((p.id, p.home.grand.step), (id, 1));
        assert!(f.preview(Button::Do(Upgrade::Walls(1))).is_none());
    }

    #[test]
    fn the_paint_has_walls_with_two_floors_and_shapes_with_a_manor() {
        let (cfg, mut sim, id) = town();
        sim.overseer.grant(5_000, &cfg.economy);
        sim.improve(id, Upgrade::Bigger, &cfg).unwrap();
        let mut t = Tend::default();
        t.press(id, Button::Brush, &mut sim, &cfg);
        let count = |t: &mut Tend, sim: &mut SimState| {
            for (screen, s) in WINDOWS {
                let f = t.facts(id, sim, &cfg).unwrap();
                let y = Yard::new(&f, true, (screen * 0.5, 4.0), screen, s);
                let spots = y.spots();
                let whole = Rect::new(0.0, 0.0, screen.x, screen.y);
                for (i, a) in spots.iter().enumerate() {
                    assert!(inside(a, &whole), "{a:?} on {screen:?}");
                    assert!(spots[..i].iter().all(|b| !a.overlaps(b)));
                }
            }
            yard(t, id, sim, &cfg).items.len()
        };
        assert_eq!(count(&mut t, &mut sim), 10);
        grow(id, &mut sim, &cfg);
        assert_eq!(count(&mut t, &mut sim), 17);
        click(&mut t, Button::Do(Upgrade::Walls(3)), id, &mut sim, &cfg);
        assert_eq!(home_look(&sim, id).grand.walls, 3);
        grow(id, &mut sim, &cfg);
        assert_eq!(count(&mut t, &mut sim), 23);
        click(&mut t, Button::Do(Upgrade::Crown(2)), id, &mut sim, &cfg);
        click(&mut t, Button::Do(Upgrade::Arch(1)), id, &mut sim, &cfg);
        let g = home_look(&sim, id).grand;
        assert_eq!((g.step, g.walls, g.crown, g.arch), (2, 3, 2, 1));
    }

    #[test]
    fn each_thing_beside_a_home_does_what_it_shows_and_then_is_gone() {
        for what in [Upgrade::Bigger, Upgrade::Hearth, Upgrade::Garden] {
            let (cfg, mut sim, id) = town();
            let mut t = Tend::default();
            let shown = t
                .facts(id, &mut sim, &cfg)
                .unwrap()
                .preview(Button::Do(what))
                .unwrap();
            let had = sim.overseer.sprigs();
            click(&mut t, Button::Do(what), id, &mut sim, &cfg);
            assert_eq!(
                sim.overseer.sprigs(),
                had - what.price(&cfg.buildings.homes)
            );
            let now = home_look(&sim, id);
            assert_eq!(now, shown.home, "what was shown is what was bought");
            let plot = sim.garden_tiles(id).first().copied();
            assert_eq!(plot, shown.garden, "and where it was shown");
            let y = yard(&mut t, id, &mut sim, &cfg);
            assert!(y.spot(Button::Do(what)).is_none());
            assert!(y.spot(Button::Brush).is_some());
        }
    }

    #[test]
    fn the_brush_opens_the_paint_and_esc_closes_it() {
        let (cfg, mut sim, id) = town();
        let mut t = Tend::default();
        click(&mut t, Button::Brush, id, &mut sim, &cfg);
        assert!(t.painting());
        let y = yard(&mut t, id, &mut sim, &cfg);
        let pots = (0..5).map(|c| Button::Do(Upgrade::Roof(c)));
        let pots = pots.chain((0..5).map(|c| Button::Do(Upgrade::Door(c))));
        assert!(pots.into_iter().all(|p| y.spot(p).is_some()));
        assert!(y.spot(Button::Do(Upgrade::Bigger)).is_none());
        click(&mut t, Button::Do(Upgrade::Roof(3)), id, &mut sim, &cfg);
        click(&mut t, Button::Do(Upgrade::Door(1)), id, &mut sim, &cfg);
        assert_eq!((sim.estate.lot(id).roof, sim.estate.lot(id).door), (3, 1));
        assert!(t.painting(), "the pots stay out");
        let had = sim.overseer.sprigs();
        click(&mut t, Button::Do(Upgrade::Roof(3)), id, &mut sim, &cfg);
        assert_eq!(sim.overseer.sprigs(), had, "the color it has is free");
        assert!(t.back());
        assert!(!t.painting());
        assert!(!t.back());
    }

    /// A town with a home that has just come to have `need`.
    fn needing(need: Need) -> (SimConfig, SimState, u32) {
        let (cfg, sim) = crate::render::needs::tests::town(need);
        let id = sim.troubles.now().unwrap().place.unwrap();
        (cfg, sim, id)
    }

    #[test]
    fn a_leaking_roof_shows_and_the_hammer_mends_it() {
        let (cfg, mut sim, id) = needing(Need::Leak);
        assert!(home_look(&sim, id).leaks);
        let mut t = Tend::default();
        let y = yard(&mut t, id, &mut sim, &cfg);
        assert_eq!(y.price(Button::Mend), Some((30, true)));
        let i = y.items.iter().find(|i| i.button == Button::Mend).unwrap();
        assert_eq!(y.label(i).name, "Mend roof");
        let f = t.facts(id, &mut sim, &cfg).unwrap();
        assert!(!f.preview(Button::Mend).unwrap().home.leaks);
        assert!(f.preview(Button::Do(Upgrade::Bigger)).unwrap().home.leaks);
        let had = sim.overseer.sprigs();
        click(&mut t, Button::Mend, id, &mut sim, &cfg);
        assert_eq!(sim.overseer.sprigs(), had - 30);
        assert!(!home_look(&sim, id).leaks && sim.needs().is_none());
        let y = yard(&mut t, id, &mut sim, &cfg);
        assert!(y.spot(Button::Mend).is_none(), "there is nothing to mend");
    }

    #[test]
    fn a_cold_home_looks_cold_until_it_has_a_fire() {
        let (cfg, mut sim, id) = needing(Need::Cold);
        assert_eq!(home_look(&sim, id).warmth, Warmth::Cold);
        let mut t = Tend::default();
        assert!(
            yard(&mut t, id, &mut sim, &cfg)
                .spot(Button::Mend)
                .is_none()
        );
        let f = t.facts(id, &mut sim, &cfg).unwrap();
        let warm = f.preview(Button::Do(Upgrade::Hearth)).unwrap();
        assert_eq!(warm.home.warmth, Warmth::Hearth);
        let big = f.preview(Button::Do(Upgrade::Bigger)).unwrap();
        assert_eq!(big.home.warmth, Warmth::Cold);
        click(&mut t, Button::Do(Upgrade::Hearth), id, &mut sim, &cfg);
        assert_eq!(home_look(&sim, id).warmth, Warmth::Hearth);
    }

    #[test]
    fn what_cannot_be_paid_is_shown_but_not_done() {
        let (cfg, mut sim, id) = town();
        sim.overseer = SimState::new(42, &cfg).unwrap().overseer;
        let mut t = Tend::default();
        let lot = sim.estate.lot(id);
        let y = yard(&mut t, id, &mut sim, &cfg);
        let bigger = Button::Do(Upgrade::Bigger);
        assert!(cfg.buildings.homes.bigger > sim.overseer.sprigs());
        assert_eq!(y.price(bigger), Some((180, false)));
        assert!(
            t.facts(id, &mut sim, &cfg)
                .unwrap()
                .preview(bigger)
                .is_some()
        );
        click(&mut t, bigger, id, &mut sim, &cfg);
        assert_eq!(sim.estate.lot(id), lot);
    }

    #[test]
    fn every_building_can_be_moved_and_only_a_finished_home_is_tended() {
        let (cfg, mut sim, id) = town();
        let mut t = Tend::default();
        let y = yard(&mut t, id, &mut sim, &cfg);
        assert!(y.spot(Button::Move).is_some() && y.items.len() > 1);
        assert!(t.facts(9_999, &mut sim, &cfg).is_none());
        let only_moved = |t: &mut Tend, sim: &mut SimState| {
            let y = yard(t, id, sim, &cfg);
            let all: Vec<_> = y.items.iter().map(|i| i.button).collect();
            assert_eq!(all, [Button::Move]);
            assert!(y.beds.is_empty());
        };
        let b = sim.buildings.iter_mut().find(|b| b.id == id).unwrap();
        b.progress = 0;
        only_moved(&mut t, &mut sim);
        for kind in [
            BuildingKind::Farm,
            BuildingKind::Storehouse,
            BuildingKind::Well,
        ] {
            b_kind(&mut sim, id, kind);
            only_moved(&mut t, &mut sim);
        }
    }

    fn b_kind(sim: &mut SimState, id: u32, kind: BuildingKind) {
        let b = sim.buildings.iter_mut().find(|b| b.id == id).unwrap();
        (b.kind, b.progress) = (kind, b.required);
    }

    #[test]
    fn beds_show_how_many_sleep_there_and_who() {
        let (cfg, mut sim, id) = town();
        for _ in 0..5_000 {
            sim.step(&cfg);
        }
        let mut t = Tend::default();
        let f = t.facts(id, &mut sim, &cfg).unwrap();
        let b = sim.buildings.iter().find(|b| b.id == id).unwrap();
        assert_eq!(f.beds.len(), 2);
        assert_eq!(f.beds.iter().flatten().count(), b.residents.len());
        let y = yard(&mut t, id, &mut sim, &cfg);
        let first = y.bed(0).center();
        let who = sim.villager(b_first(&sim, id)).unwrap();
        assert_eq!(y.sleeper(first), Some(who.name.as_str()));
        sim.improve(id, Upgrade::Bigger, &cfg).unwrap();
        assert_eq!(t.facts(id, &mut sim, &cfg).unwrap().beds.len(), 4);
    }

    fn b_first(sim: &SimState, id: u32) -> u32 {
        sim.buildings.iter().find(|b| b.id == id).unwrap().residents[0]
    }

    #[test]
    fn everything_stays_on_the_screen_and_apart_wherever_the_home_is() {
        // With one button more than usual.
        let (cfg, mut sim, id) = needing(Need::Leak);
        let mut t = Tend::default();
        for paint in [false, true] {
            if paint {
                click(&mut t, Button::Brush, id, &mut sim, &cfg);
            }
            let f = t.facts(id, &mut sim, &cfg).unwrap();
            for (screen, s) in WINDOWS {
                let whole = Rect::new(0.0, 0.0, screen.x, screen.y);
                for texel in [0.5, 2.0, 4.0, 6.0] {
                    for (fx, fy) in [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0), (0.0, 1.0)] {
                        let foot = screen * vec2(fx, fy);
                        let y = Yard::new(&f, paint, (foot, texel), screen, s);
                        let all = y.spots();
                        assert!(!all.is_empty());
                        for (i, a) in all.iter().enumerate() {
                            assert!(inside(a, &whole), "{screen} {texel} {foot} {a:?}");
                            for b in &all[i + 1..] {
                                assert!(!a.overlaps(b), "{a:?} and {b:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn whatever_the_mouse_is_on_has_a_short_name() {
        let (cfg, mut sim, id) = town();
        let mut t = Tend::default();
        let named = |y: &Yard, what| {
            let i = y.items.iter().find(|i| i.button == what).unwrap();
            let l = y.label(i);
            (l.name, l.price.map(|p| p.2))
        };
        let y = yard(&mut t, id, &mut sim, &cfg);
        for (what, name, price) in [
            (Button::Do(Upgrade::Bigger), "Bigger home", Some(180)),
            (Button::Do(Upgrade::Hearth), "Fireplace", Some(90)),
            (Button::Do(Upgrade::Garden), "Garden", Some(60)),
            (Button::Brush, "Paint", None),
            (Button::Move, "Move", None),
        ] {
            assert_eq!(named(&y, what), (name, price));
            let f = t.facts(id, &mut sim, &cfg).unwrap();
            let show = y.show(&f, y.spot(what).unwrap().center(), false);
            assert_eq!(show.label.map(|l| l.name), Some(name), "it is shown");
        }
        let f = t.facts(id, &mut sim, &cfg).unwrap();
        let off = y.show(&f, vec2(-50.0, -50.0), false);
        assert_eq!(off.label, None, "only what the mouse is on");

        click(&mut t, Button::Brush, id, &mut sim, &cfg);
        let y = yard(&mut t, id, &mut sim, &cfg);
        let lot = sim.estate.lot(id);
        let mut names = Vec::new();
        for i in &y.items {
            let l = y.label(i);
            let has = match i.button {
                Button::Do(Upgrade::Roof(c)) => c == lot.roof,
                Button::Do(Upgrade::Door(c)) => c == lot.door,
                _ => false,
            };
            assert_eq!(l.price.is_none(), has, "{} has a price to pay", l.name);
            assert!(l.name.split(' ').count() <= 2, "a name, not a sentence");
            names.push(l.name);
        }
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 10, "every color has its own");
    }

    #[test]
    fn names_and_prices_stay_on_the_screen_and_off_what_they_name() {
        let (cfg, mut sim, id) = needing(Need::Leak);
        sim.overseer.grant(10_000, &cfg.economy);
        let _ = sim.improve(id, Upgrade::Bigger, &cfg);
        let mut t = Tend::default();
        for (paint, manor) in [(false, false), (true, false), (true, true)] {
            if manor {
                grow(id, &mut sim, &cfg);
                grow(id, &mut sim, &cfg);
            } else if paint {
                click(&mut t, Button::Brush, id, &mut sim, &cfg);
            }
            let f = t.facts(id, &mut sim, &cfg).unwrap();
            for (screen, s) in WINDOWS {
                let whole = Rect::new(0.0, 0.0, screen.x, screen.y);
                for texel in [0.5, 2.0, 4.0, 6.0] {
                    for (fx, fy) in [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0), (0.0, 1.0), (1.0, 0.0)] {
                        let foot = screen * vec2(fx, fy);
                        let y = Yard::new(&f, paint, (foot, texel), screen, s);
                        for i in &y.items {
                            let l = y.label(i);
                            let all = l.areas();
                            for &a in &all {
                                let r = y.f.sub(a);
                                let what = format!("{screen} {s} {texel} {foot} {}", l.name);
                                assert!(inside(&r, &whole), "{what}: {r:?}");
                                assert!(inside(&r, &y.f.rect()), "{what} is cut off");
                                let on = y.f.sub(i.area).center();
                                assert!(!r.contains(on), "{what} covers it");
                            }
                            if let [a, b] = all[..] {
                                assert!(b.1 >= a.1 + a.3, "{} is over its price", l.name);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_garden_is_shown_where_it_will_be_dug() {
        let (cfg, mut sim, id) = town();
        let mut t = Tend::default();
        let f = t.facts(id, &mut sim, &cfg).unwrap();
        let p = f.preview(Button::Do(Upgrade::Garden)).unwrap();
        let b = sim.buildings.iter().find(|b| b.id == id).unwrap();
        let near = camp::chebyshev(sim.world.width(), p.garden.unwrap(), b.tile);
        assert!(near <= 2);
        assert_eq!(sim.estate.lot(id).garden, Garden::None, "only shown");
    }
}
