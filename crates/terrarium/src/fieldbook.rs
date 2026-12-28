//! The villagers' book, open over the town: four painted pages by their
//! ribbons, who drew what, and a red ring around what they should look for.
//! What the mouse is on has a short name. What a click does is decided here,
//! so it is tested without a window.

use macroquad::prelude::*;
use terrarium_core::notes::Page;
use terrarium_core::{SimConfig, SimState};

use crate::art::canvas::Canvas;
use crate::art::notes::{self, BOOK, INSIDE, LABEL_H, PAGE, PAGES, Wild};
use crate::art::ui_kit as kit;
use crate::hud::{AT, POP, Painted, Part, Since, settle, sheet};
use crate::shelf::{NAME_H, Plate};
use crate::ui::{Area, Frame, fitting};

/// How far it slides in, in font pixels.
const SLIDE: f32 = 14.0;
/// Clear room around it, in font pixels.
const ROOM: i32 = 8;

pub fn page_name(p: Page) -> &'static str {
    match p {
        Page::Meadow => "Meadow",
        Page::Water => "Water",
        Page::Woods => "Woods",
        Page::Night => "Night",
    }
}

/// Whether `id` is what the book lies on.
pub fn is_stand(sim: &SimState, cfg: &SimConfig, id: u32) -> bool {
    let thing = sim.overseer.placed.iter().find(|p| p.id == id);
    let thing = thing.and_then(|p| cfg.catalog.thing(p.item));
    thing.is_some_and(|t| t.key == cfg.notes.stand)
}

/// What a point on the screen is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    Ribbon(Page),
    Animal(Wild),
    Paper,
    /// Beside the book.
    Away,
}

/// The two open pages as they are painted.
#[derive(Clone, Debug, PartialEq)]
struct Spread {
    page: Page,
    drawn: Vec<Wild>,
    wanted: Option<Wild>,
    /// The pages with everything on them, as in `PAGES`.
    done: [bool; 4],
}

impl Spread {
    fn new(sim: &SimState, page: Page) -> Spread {
        let on = |w: &Wild| notes::page_of(*w) == page;
        let drawn = sim.notes.entries().iter().map(|e| e.species);
        Spread {
            page,
            drawn: drawn.filter(on).collect(),
            wanted: sim.notes.wanted().filter(on),
            done: PAGES.map(|p| {
                let mut all = notes::on_page(p).iter();
                all.all(|x| sim.notes.entry(x.0).is_some())
            }),
        }
    }
}

impl Part for Spread {
    fn paint(&self) -> Canvas {
        let k = kit::skin(false);
        let mut c = sheet(BOOK.0, BOOK.1);
        notes::open_book(&mut c, (AT, AT), self.page, &self.drawn, self.wanted, &k);
        notes::stars(&mut c, (AT, AT), self.page, self.done);
        c
    }
}

/// The name of an animal, its hours, and who drew it.
#[derive(Clone, Debug, PartialEq)]
struct Label {
    what: Wild,
    /// Their ways, and their soul.
    by: Option<(terrarium_core::neighbors::Personality, u32)>,
}

impl Label {
    fn new(sim: &SimState, what: Wild) -> Label {
        let e = sim.notes.entry(what);
        let who = |soul| terrarium_core::neighbors::personality(sim.seed, soul);
        Label {
            what,
            by: e.map(|e| (who(e.soul), e.soul)),
        }
    }

    /// Over it, or under it where that would hide the ribbons.
    fn frame(&self, book: Frame, screen: Vec2) -> Frame {
        let (x, y, w, h) = notes::spot(self.what);
        let over = y - LABEL_H - 7;
        let y = if over >= 0 { over } else { y + h + 6 };
        let mine = notes::label_w(self.what, self.by.is_some());
        let at = (INSIDE.0 + x + w / 2 - mine / 2, INSIDE.1 + y);
        beside(book, (at.0, at.1, mine, LABEL_H), screen)
    }
}

impl Part for Label {
    fn paint(&self) -> Canvas {
        let k = kit::skin(false);
        let by = self.by.map(|(who, soul)| notes::head(who, soul));
        let mut c = sheet(notes::label_w(self.what, by.is_some()), LABEL_H);
        notes::label(&mut c, (AT, AT), self.what, by.as_ref(), &k);
        c
    }
}

/// A box by its place on the book, kept on the screen.
fn beside(book: Frame, a: Area, screen: Vec2) -> Frame {
    let r = book.sub(a);
    let most = vec2(screen.x - r.w, screen.y - r.h);
    Frame {
        at: r.point().min(most).max(Vec2::ZERO).floor(),
        w: a.2,
        h: a.3,
        s: book.s,
    }
}

fn inside((x, y, w, h): Area, p: (i32, i32)) -> bool {
    (x..x + w).contains(&p.0) && (y..y + h).contains(&p.1)
}

/// Where the book lies: in the middle, as large as there is room for.
fn frame(screen: Vec2, s: f32) -> Frame {
    let s = fitting(s, BOOK.0 + 2 * ROOM, BOOK.1 + 2 * ROOM, screen);
    let size = vec2(BOOK.0 as f32, BOOK.1 as f32) * s;
    Frame {
        at: ((screen - size) * 0.5).max(Vec2::ZERO).floor(),
        w: BOOK.0,
        h: BOOK.1,
        s,
    }
}

/// What `at` is on, with the book open on `page`.
fn on(page: Page, f: Frame, at: Vec2) -> On {
    let p = ((at - f.at) / f.s).floor();
    let p = (p.x as i32, p.y as i32);
    let ribbon = |i: &usize| inside(notes::ribbon(*i, PAGES[*i] == page), p);
    let (x, y) = INSIDE;
    if inside((x, y, PAGE.0, PAGE.1), p)
        && let Some(w) = notes::pointed(page, (p.0 - x, p.1 - y))
    {
        On::Animal(w)
    } else if inside((0, y - 11, BOOK.0, BOOK.1 - (y - 11)), p) {
        On::Paper
    } else if let Some(i) = (0..PAGES.len()).find(ribbon) {
        On::Ribbon(PAGES[i])
    } else {
        On::Away
    }
}

/// The book, and where it was last open.
pub struct FieldBook {
    open: bool,
    page: Page,
    since: Since<()>,
    spread: Painted<Spread>,
    label: Painted<Label>,
    name: Painted<Plate>,
}

impl Default for FieldBook {
    fn default() -> Self {
        FieldBook {
            open: false,
            page: Page::Meadow,
            since: Since::default(),
            spread: Painted::default(),
            label: Painted::default(),
            name: Painted::default(),
        }
    }
}

impl FieldBook {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The page that is open.
    pub fn page(&self) -> Page {
        self.page
    }

    /// On the page it was on, or the one with what they are looking for.
    pub fn open(&mut self, sim: &SimState) {
        self.open = true;
        if let Some(w) = sim.notes.wanted() {
            self.page = notes::page_of(w);
        }
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// A click at `at`: turn to a page, circle something or take the ring
    /// off again, or close the book.
    pub fn press(
        &mut self,
        at: Vec2,
        (screen, s): (Vec2, f32),
        sim: &mut SimState,
        cfg: &SimConfig,
    ) {
        match on(self.page, frame(screen, s), at) {
            On::Ribbon(p) => self.page = p,
            On::Animal(w) => {
                let ringed = sim.notes.wanted() == Some(w);
                sim.circle((!ringed).then_some(w), cfg);
            }
            On::Paper => {}
            On::Away => self.close(),
        }
    }

    pub fn draw(&mut self, sim: &SimState, mouse: Vec2, screen: Vec2, s: f32, now: f64) {
        let age = self.since.age(self.open.then_some(()), now);
        if !self.open {
            return;
        }
        let there = (age / POP).clamp(0.0, 1.0);
        let shade = Color::new(0.17, 0.125, 0.19, 0.38 * there);
        draw_rectangle(0.0, 0.0, screen.x, screen.y, shade);
        let f = frame(screen, s);
        let by = vec2(0.0, settle(age, POP) * SLIDE * f.s);
        self.spread.draw(Spread::new(sim, self.page), f, by, there);
        match on(self.page, f, mouse) {
            On::Animal(w) => {
                let l = Label::new(sim, w);
                let f = l.frame(f, screen);
                self.label.draw(l, f, by, there);
            }
            On::Ribbon(p) => {
                let (plate, f) = ribbon_name(p, self.page, f, screen);
                self.name.draw(plate, f, by, there);
            }
            On::Paper | On::Away => {}
        }
    }
}

/// The name over the ribbon to `p`.
fn ribbon_name(p: Page, open: Page, book: Frame, screen: Vec2) -> (Plate, Frame) {
    let plate = Plate::new(page_name(p), false);
    let i = PAGES.iter().position(|&x| x == p).unwrap_or(0);
    let (x, y, w, _) = notes::ribbon(i, p == open);
    let a = (x + w / 2 - plate.w() / 2, y - NAME_H - 3, plate.w(), NAME_H);
    let f = beside(book, a, screen);
    (plate, f)
}

/// The open book and what the mouse is on, for a picture.
pub fn picture(
    sim: &SimState,
    page: Page,
    mouse: Vec2,
    screen: Vec2,
    s: f32,
) -> Vec<(Canvas, Frame)> {
    let f = frame(screen, s);
    let mut out = vec![(Spread::new(sim, page).paint(), f)];
    match on(page, f, mouse) {
        On::Animal(w) => {
            let l = Label::new(sim, w);
            out.push((l.paint(), l.frame(f, screen)));
        }
        On::Ribbon(p) => {
            let (plate, f) = ribbon_name(p, page, f, screen);
            out.push((plate.paint(), f));
        }
        On::Paper | On::Away => {}
    }
    out
}

/// The middle of something on its page, on the screen.
pub fn middle(w: Wild, screen: Vec2, s: f32) -> Vec2 {
    let (x, y, sw, sh) = notes::spot(w);
    let r = frame(screen, s).sub((INSIDE.0 + x, INSIDE.1 + y, sw, sh));
    r.center()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{WINDOWS, inside as within};
    use terrarium_core::notes::SPECIES;

    const SCREEN: Vec2 = Vec2::new(1280.0, 720.0);

    /// A town with a book on its stand.
    fn town() -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        sim.overseer.grant(5_000, &cfg.economy);
        let mut things = cfg.catalog.things.iter();
        let stand = things.find(|t| t.key == cfg.notes.stand).unwrap().id;
        let n = sim.world.width() * sim.world.height();
        let spot = (0..n).find(|&t| sim.can_place(stand, t, 0, None, &cfg).is_ok());
        sim.place(stand, spot.unwrap(), 0, &cfg).unwrap();
        (cfg, sim)
    }

    fn ribbon(i: usize, open: Page) -> Vec2 {
        let (x, y, w, _) = notes::ribbon(i, PAGES[i] == open);
        frame(SCREEN, 2.0).sub((x, y, w, 12)).center()
    }

    #[test]
    fn the_book_and_its_names_are_on_every_screen() {
        let (_, sim) = town();
        for (screen, s) in WINDOWS {
            let whole = Rect::new(0.0, 0.0, screen.x, screen.y);
            let f = frame(screen, s);
            assert!(within(&f.rect(), &whole), "{screen} {s}");
            for w in SPECIES {
                let page = notes::page_of(w);
                let mid = middle(w, screen, s);
                assert_eq!(on(page, f, mid), On::Animal(w), "{screen}");
                let r = Label::new(&sim, w).frame(f, screen).rect();
                assert!(within(&r, &whole), "{w:?} {screen}");
            }
            for p in PAGES {
                let r = ribbon_name(p, Page::Night, f, screen).1.rect();
                assert!(within(&r, &whole), "{p:?} {screen}");
            }
        }
    }

    #[test]
    fn only_the_stand_has_the_book_on_it() {
        let (cfg, sim) = town();
        let stand = sim.overseer.placed.last().unwrap().id;
        assert!(is_stand(&sim, &cfg, stand));
        assert!(!is_stand(&sim, &cfg, stand + 1));
    }

    #[test]
    fn a_click_circles_one_and_another_takes_the_ring_off() {
        let (cfg, mut sim) = town();
        let mut book = FieldBook::default();
        book.open(&sim);
        let all = (SCREEN, 2.0);
        for w in [Wild::Robin, Wild::Bluebird] {
            book.press(middle(w, SCREEN, 2.0), all, &mut sim, &cfg);
            assert_eq!(sim.notes.wanted(), Some(w));
        }
        book.press(middle(Wild::Bluebird, SCREEN, 2.0), all, &mut sim, &cfg);
        assert_eq!(sim.notes.wanted(), None);
        assert!(book.is_open());
    }

    #[test]
    fn ribbons_turn_the_page_and_a_click_beside_it_closes_the_book() {
        let (cfg, mut sim) = town();
        let mut book = FieldBook::default();
        book.open(&sim);
        let all = (SCREEN, 2.0);
        for (i, p) in PAGES.into_iter().enumerate().rev() {
            book.press(ribbon(i, book.page), all, &mut sim, &cfg);
            assert_eq!(book.page, p);
        }
        let paper = frame(SCREEN, 2.0).sub((4, 40, 2, 2)).center();
        book.press(paper, all, &mut sim, &cfg);
        assert!(book.is_open(), "the cover is not beside it");
        book.press(vec2(3.0, 300.0), all, &mut sim, &cfg);
        assert!(!book.is_open());
        assert_eq!(sim.notes.wanted(), None);
    }

    #[test]
    fn a_finished_page_has_a_star_whichever_page_is_open() {
        let (cfg, mut sim) = town();
        let mut days = 0;
        while !sim.notes.finished(Page::Woods, &cfg.notes) {
            let mut left = notes::on_page(Page::Woods).iter().map(|x| x.0);
            let next = left.find(|&w| sim.notes.entry(w).is_none());
            assert!(!Spread::new(&sim, Page::Woods).done[2]);
            sim.circle(next, &cfg);
            sim.quiet_day(&cfg);
            days += 1;
            assert!(days < 400, "{next:?} is never drawn");
        }
        for p in PAGES {
            let with = Spread::new(&sim, p);
            assert!(with.done[2], "{p:?}");
            assert_eq!(with.done, PAGES.map(|p| sim.notes.finished(p, &cfg.notes)));
            let without = Spread {
                done: [false; 4],
                ..with.clone()
            };
            assert_ne!(with.paint(), without.paint(), "{p:?}");
        }
    }

    #[test]
    fn it_opens_where_they_are_looking() {
        let (cfg, mut sim) = town();
        let mut book = FieldBook::default();
        assert!(sim.circle(Some(Wild::Fox), &cfg));
        book.open(&sim);
        assert_eq!(book.page, Page::Woods);
        book.close();
        assert!(sim.circle(None, &cfg));
        book.open(&sim);
        assert_eq!(book.page, Page::Woods, "as it was left");
    }
}
