//! The shop (B): a panel of things to buy, the thing in hand, and the small
//! bubble over a placed thing. What a click or a drag does is decided here,
//! so it is tested without a window.

use macroquad::prelude::*;
use terrarium_core::catalog::Thing;
use terrarium_core::place::Refusal;
use terrarium_core::{SimConfig, SimState};

use crate::art::decor::Item;
use crate::ui::Layout;

/// A card with the gap after it, in font pixels.
const CARD: Vec2 = Vec2::new(60.0, 66.0);
const CARD_GAP: f32 = 3.0;
/// Above the cards (tabs and page buttons), and below them (two lines and
/// Close).
const HEAD: f32 = 22.0;
const FOOT: f32 = 26.0;
const EDGE: f32 = 5.0;
const MOST_COLS: f32 = 6.0;
const MOST_ROWS: f32 = 2.0;
const BUTTON_H: f32 = 13.0;
/// Characters on a line of the tag by the thing in hand.
const TAG_CHARS: usize = 18;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Always,
    Today,
    Yours,
}

const TABS: [(Tab, &str); 3] = [
    (Tab::Always, "Always"),
    (Tab::Today, "Today"),
    (Tab::Yours, "Yours"),
];

/// What is in hand, waiting for a spot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hand {
    pub item: u16,
    pub turn: u8,
    /// The placed thing being moved; none for a new one.
    pub moving: Option<u32>,
}

/// The thing in hand over the map: where it would go, and whether it can.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aim {
    pub hand: Hand,
    pub tile: u32,
    pub can: Result<(), Refusal>,
}

/// What can be clicked in the shop's panel and bubble.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Tab(Tab),
    Card(u16),
    Earlier,
    Later,
    Close,
    Move,
    TakeAway,
    /// The panel itself.
    Nothing,
}

#[derive(Debug, Default)]
pub struct Shop {
    pub open: bool,
    pub tab: Tab,
    page: usize,
    hand: Option<Hand>,
    /// The placed thing whose bubble is open.
    picked: Option<u32>,
    /// The last tile of the line being drawn.
    line: Option<u32>,
}

/// What `tab` offers, in the shop's order.
pub fn goods(tab: Tab, sim: &SimState, cfg: &SimConfig) -> Vec<u16> {
    let _ = (tab, sim, cfg);
    Vec::new()
}

/// Things that make lines: drawn by dragging.
fn lines(item: u16) -> bool {
    Item::of(item).is_some_and(|i| i.flat() || i.joins())
}

/// The north-west tile of something `size` tiles wide and deep held over
/// `at` (in tiles), centered on it, if all of it is on the map.
pub fn corner(at: Vec2, size: (u32, u32), map: (u32, u32)) -> Option<u32> {
    let _ = (at, size, map);
    None
}

/// The tiles after `a` on the way to `b`, one straight step at a time, so a
/// path drawn with a quick hand has no gaps.
pub fn steps(a: u32, b: u32, w: u32) -> Vec<u32> {
    let _ = (a, b, w);
    Vec::new()
}

impl Shop {
    pub fn hand(&self) -> Option<Hand> {
        self.hand
    }

    pub fn picked(&self) -> Option<u32> {
        self.picked
    }

    /// The mouse draws lines now: it does not move the view.
    pub fn drawing(&self) -> bool {
        self.hand
            .is_some_and(|h| h.moving.is_none() && lines(h.item))
    }

    pub fn toggle(&mut self) {
        self.put_away();
        self.open = !self.open;
    }

    /// Nothing in hand, no line, and no bubble.
    pub fn put_away(&mut self) {
        self.hand = None;
        self.picked = None;
        self.line = None;
    }

    /// Esc or a right click: close the last thing opened. False if there was
    /// nothing to close.
    pub fn back(&mut self) -> bool {
        false
    }

    pub fn show(&mut self, tab: Tab) {
        self.tab = tab;
        self.page = 0;
    }

    /// Take a new thing in hand, or say why not.
    pub fn take(&mut self, item: u16, sim: &SimState, cfg: &SimConfig) -> Option<String> {
        let _ = (item, sim, cfg);
        None
    }

    pub fn turn(&mut self, cfg: &SimConfig) {
        let _ = cfg;
    }

    /// Open the bubble over a placed thing.
    pub fn pick(&mut self, id: u32) {
        self.put_away();
        self.picked = Some(id);
    }

    /// Where the thing in hand would go with the mouse at `at` (in tiles).
    pub fn aim(&mut self, at: Vec2, sim: &mut SimState, cfg: &SimConfig) -> Option<Aim> {
        let _ = (at, sim, cfg);
        None
    }

    /// A click on the map with something in hand. Returns what to say.
    pub fn put(&mut self, at: Vec2, sim: &mut SimState, cfg: &SimConfig) -> Option<String> {
        let _ = (at, sim, cfg);
        None
    }

    /// The mouse moved with the button down, drawing a line.
    pub fn draw_to(&mut self, at: Vec2, sim: &mut SimState, cfg: &SimConfig) -> Option<String> {
        let _ = (at, sim, cfg);
        None
    }

    /// The button came up.
    pub fn end_line(&mut self) {
        self.line = None;
    }

    /// Do what was clicked in the panel or the bubble. Returns what to say.
    pub fn press(&mut self, p: Press, sim: &mut SimState, cfg: &SimConfig) -> Option<String> {
        let _ = (p, sim, cfg);
        None
    }

    /// Forget a picked thing that is gone.
    pub fn tidy(&mut self, sim: &SimState) {
        let _ = sim;
    }
}

/// Undo, and what to say about it.
pub fn undo(sim: &mut SimState, cfg: &SimConfig) -> String {
    let _ = (sim, cfg);
    String::new()
}

/// What the line under the cards says about `t`.
pub fn about(t: &Thing, sim: &SimState, cfg: &SimConfig) -> String {
    let _ = (t, sim, cfg);
    String::new()
}

/// Cut `s` into lines of at most `most` characters, between words.
fn wrap(s: &str, most: usize) -> Vec<String> {
    let _ = most;
    vec![s.into()]
}

/// What the tag by the thing in hand says.
pub fn tag(aim: &Aim, sim: &SimState, cfg: &SimConfig) -> Vec<String> {
    let _ = (aim, sim, cfg, TAG_CHARS);
    Vec::new()
}

/// Where everything in the shop's panel is.
#[derive(Clone, Debug)]
pub struct Panel {
    s: f32,
    pub rect: Rect,
    tabs: [Rect; 3],
    cards: Vec<(u16, Rect)>,
    earlier: Option<Rect>,
    later: Option<Rect>,
    close: Rect,
}

impl Panel {
    pub fn new(shop: &Shop, l: &Layout, screen: Vec2, sim: &SimState, cfg: &SimConfig) -> Panel {
        let _ = (shop, screen, sim, cfg);
        Panel {
            s: l.s,
            rect: Rect::default(),
            tabs: [Rect::default(); 3],
            cards: Vec::new(),
            earlier: None,
            later: None,
            close: Rect::default(),
        }
    }

    pub fn press(&self, p: Vec2) -> Option<Press> {
        let _ = p;
        None
    }
}

/// The bubble over a picked thing: its name, Move, and Take away.
#[derive(Clone, Debug)]
pub struct Bubble {
    s: f32,
    title: String,
    pub rect: Rect,
    go: Rect,
    away: Rect,
}

impl Bubble {
    /// Above `top` (a point on screen), but never off it.
    pub fn new(title: String, top: Vec2, l: &Layout, screen: Vec2) -> Bubble {
        let _ = (top, screen);
        Bubble {
            s: l.s,
            title,
            rect: Rect::default(),
            go: Rect::default(),
            away: Rect::default(),
        }
    }

    pub fn press(&self, p: Vec2) -> Option<Press> {
        let _ = p;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [Vec2; 3] = [
        Vec2::new(640.0, 360.0),
        Vec2::new(1280.0, 720.0),
        Vec2::new(2560.0, 1440.0),
    ];

    fn town() -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        sim.overseer.grant(5_000, &cfg.economy);
        (cfg, sim)
    }

    fn id(cfg: &SimConfig, key: &str) -> u16 {
        cfg.catalog.things.iter().find(|t| t.key == key).unwrap().id
    }

    /// The middle of `tile`.
    fn over(sim: &SimState, tile: u32) -> Vec2 {
        let w = sim.world.width();
        vec2((tile % w) as f32 + 0.5, (tile / w) as f32 + 0.5)
    }

    /// The first of `n` tiles in a row where `item` can go.
    fn row(sim: &mut SimState, cfg: &SimConfig, item: u16, n: u32) -> u32 {
        let (camp, w) = (sim.camp.tile, sim.world.width());
        (0..40 * w)
            .map(|k| camp - 20 * w + k)
            .find(|&t| (0..n).all(|d| sim.can_place(item, t + d, 0, None, cfg).is_ok()))
            .unwrap()
    }

    #[test]
    fn the_tabs_show_what_is_for_sale() {
        let (cfg, mut sim) = town();
        assert_eq!(goods(Tab::Always, &sim, &cfg).len(), 11);
        let today = goods(Tab::Today, &sim, &cfg);
        assert_eq!(today.len(), 4, "three specials and the season's");
        assert!(today.iter().all(|&i| sim.for_sale(i, &cfg)));
        assert!(goods(Tab::Yours, &sim, &cfg).is_empty());
        let (swing, bench) = (id(&cfg, "swing"), id(&cfg, "bench"));
        sim.overseer.owned = vec![swing, bench];
        assert_eq!(goods(Tab::Yours, &sim, &cfg), [bench, swing]);
    }

    #[test]
    fn the_panel_fits_a_small_window_and_every_card_can_be_reached() {
        let (cfg, mut sim) = town();
        sim.overseer.owned = cfg.catalog.things.iter().map(|t| t.id).collect();
        let inside = |a: &Rect, b: &Rect| {
            a.x >= b.x && a.y >= b.y && a.right() <= b.right() && a.bottom() <= b.bottom()
        };
        for screen in SIZES {
            let l = Layout::new(screen, 2.0, false);
            let whole = Rect::new(0.0, l.bar.h, screen.x, screen.y - l.bar.h);
            for (tab, _) in TABS {
                let mut shop = Shop::default();
                shop.show(tab);
                let mut seen = Vec::new();
                for _ in 0..20 {
                    let p = Panel::new(&shop, &l, screen, &sim, &cfg);
                    assert!(inside(&p.rect, &whole), "{screen} {tab:?}");
                    let mut parts: Vec<Rect> = p.cards.iter().map(|c| c.1).collect();
                    parts.extend(p.tabs);
                    parts.extend(p.earlier);
                    parts.extend(p.later);
                    parts.push(p.close);
                    for (i, a) in parts.iter().enumerate() {
                        assert!(a.w > 0.0 && inside(a, &p.rect), "{screen} {tab:?} {i}");
                        assert!(parts[..i].iter().all(|b| !a.overlaps(b)), "{tab:?} {i}");
                    }
                    seen.extend(p.cards.iter().map(|c| c.0));
                    let Some(later) = p.later else {
                        break;
                    };
                    assert_eq!(p.press(later.center()), Some(Press::Later));
                    shop.press(Press::Later, &mut sim, &cfg);
                }
                assert_eq!(seen, goods(tab, &sim, &cfg), "{screen} {tab:?}");
            }
        }
    }

    #[test]
    fn the_panel_takes_its_clicks_and_leaves_the_rest() {
        let (cfg, sim) = town();
        let screen = SIZES[1];
        let l = Layout::new(screen, 2.0, false);
        let p = Panel::new(&Shop::default(), &l, screen, &sim, &cfg);
        assert_eq!(p.press(p.tabs[1].center()), Some(Press::Tab(Tab::Today)));
        let (item, r) = p.cards[6];
        assert_eq!(p.press(r.center()), Some(Press::Card(item)));
        assert_eq!(p.press(p.close.center()), Some(Press::Close));
        let edge = p.rect.point() + 1.0;
        assert_eq!(p.press(edge), Some(Press::Nothing), "not the world");
        assert_eq!(p.press(p.rect.point() - 2.0), None);
    }

    #[test]
    fn what_is_said_about_a_thing_fits_under_the_cards() {
        let (cfg, sim) = town();
        for t in &cfg.catalog.things {
            let s = about(t, &sim, &cfg);
            assert!(!s.is_empty());
            assert!(t.name.len() + 1 + s.len() <= 48, "{}: {s}", t.name);
        }
        let says = |key: &str| about(cfg.catalog.thing(id(&cfg, key)).unwrap(), &sim, &cfg);
        assert_eq!(says("bench"), "2 by 1 tiles, R turns it");
        assert_eq!(says("flower_bed"), "R changes its color");
        assert_eq!(says("dirt_path"), "Drag to draw a line");
        assert_eq!(says("swing"), "2 by 1 tiles, today only");
        assert_eq!(says("paper_lanterns"), "In season until autumn");
        assert_eq!(says("candle_arch"), "In season until spring");
    }

    #[test]
    fn a_card_puts_the_thing_in_hand_if_you_can_pay() {
        let (cfg, mut sim) = town();
        let bench = id(&cfg, "bench");
        let mut shop = Shop {
            open: true,
            ..Shop::default()
        };
        assert_eq!(shop.press(Press::Card(bench), &mut sim, &cfg), None);
        assert_eq!(shop.hand().map(|h| h.item), Some(bench));
        assert!(!shop.open, "out of the way");
        shop.turn(&cfg);
        assert_eq!(shop.hand().map(|h| h.turn), Some(1));
        shop.turn(&cfg);
        assert_eq!(shop.hand().map(|h| h.turn), Some(0));

        let mut cfg = cfg;
        cfg.catalog.things[0].price = sim.overseer.sprigs() + 7;
        let mut shop = Shop::default();
        let says = shop.press(Press::Card(1), &mut sim, &cfg);
        assert_eq!(says.as_deref(), Some("You need 7 more Sprigs for that"));
        assert_eq!(shop.hand(), None);
    }

    #[test]
    fn the_thing_in_hand_is_centered_on_the_mouse() {
        let map = (100, 100);
        assert_eq!(corner(vec2(5.2, 3.9), (1, 1), map), Some(305));
        assert_eq!(corner(vec2(5.2, 3.9), (2, 1), map), Some(304));
        assert_eq!(corner(vec2(5.8, 3.9), (2, 1), map), Some(305));
        assert_eq!(corner(vec2(5.8, 3.2), (2, 2), map), Some(205));
        assert_eq!(corner(vec2(-0.1, 3.0), (1, 1), map), None);
        assert_eq!(corner(vec2(99.9, 3.0), (2, 1), map), None);
        assert_eq!(corner(vec2(3.0, 100.0), (1, 1), map), None);
    }

    #[test]
    fn a_click_buys_and_the_thing_stays_in_hand() {
        let (cfg, mut sim) = town();
        let (bench, had) = (id(&cfg, "bench"), sim.overseer.sprigs());
        let mut shop = Shop::default();
        shop.take(bench, &sim, &cfg);
        let t = row(&mut sim, &cfg, bench, 1);
        let at = over(&sim, t) + vec2(0.5, 0.0);
        let aim = shop.aim(at, &mut sim, &cfg).unwrap();
        assert_eq!((aim.tile, aim.can), (t, Ok(())));
        let left = format!("{} left", had - 60);
        assert_eq!(tag(&aim, &sim, &cfg), ["Bench 60", &left]);
        assert_eq!(sim.overseer.sprigs(), had, "looking is free");
        assert_eq!(shop.put(at, &mut sim, &cfg), None);
        assert_eq!(sim.overseer.sprigs(), had - 60);
        assert_eq!(shop.hand().map(|h| h.item), Some(bench), "for the next one");
        // A spot that is taken says why, and nothing is paid.
        let aim = shop.aim(at, &mut sim, &cfg).unwrap();
        assert_eq!(aim.can, Err(Refusal::Taken));
        assert_eq!(tag(&aim, &sim, &cfg).join(" "), Refusal::Taken.message());
        let says = shop.put(at, &mut sim, &cfg);
        assert_eq!(says.as_deref(), Some(Refusal::Taken.message()));
        assert_eq!(sim.overseer.sprigs(), had - 60);
        assert_eq!(
            undo(&mut sim, &cfg),
            "Took back the bench: 60 Sprigs returned"
        );
        assert_eq!(sim.overseer.sprigs(), had);
        assert_eq!(undo(&mut sim, &cfg), Refusal::NothingToUndo.message());
    }

    #[test]
    fn dragging_draws_a_line_without_gaps() {
        let w = 10;
        assert_eq!(steps(11, 11, w), Vec::<u32>::new());
        assert_eq!(steps(11, 14, w), [12, 13, 14]);
        assert_eq!(steps(14, 11, w), [13, 12, 11]);
        let bent = steps(11, 33, w);
        assert_eq!(bent.last(), Some(&33));
        let mut last = 11_u32;
        for t in bent {
            let (dx, dy) = ((t % w).abs_diff(last % w), (t / w).abs_diff(last / w));
            assert_eq!(dx + dy, 1, "one straight step at a time");
            last = t;
        }

        let (cfg, mut sim) = town();
        let path = id(&cfg, "dirt_path");
        let had = sim.overseer.sprigs();
        let t = row(&mut sim, &cfg, path, 5);
        let mut shop = Shop::default();
        assert!(!shop.drawing());
        shop.take(path, &sim, &cfg);
        assert!(shop.drawing());
        assert_eq!(shop.put(over(&sim, t), &mut sim, &cfg), None);
        assert_eq!(shop.draw_to(over(&sim, t + 4), &mut sim, &cfg), None);
        assert_eq!(sim.overseer.placed.len(), 5);
        // Going back over it costs nothing and says nothing.
        assert_eq!(shop.draw_to(over(&sim, t), &mut sim, &cfg), None);
        assert_eq!(sim.overseer.sprigs(), had - 20);
        shop.end_line();
        shop.draw_to(over(&sim, t) - vec2(0.0, 1.0), &mut sim, &cfg);
        assert_eq!(sim.overseer.placed.len(), 5, "the button is up");
        // A line can carry on from one that is there.
        assert_eq!(shop.put(over(&sim, t), &mut sim, &cfg), None);
        assert_eq!(shop.draw_to(over(&sim, t + 1), &mut sim, &cfg), None);
        assert_eq!(sim.overseer.placed.len(), 5);
    }

    #[test]
    fn a_line_stops_when_the_sprigs_run_out() {
        let (mut cfg, mut sim) = town();
        let path = id(&cfg, "dirt_path");
        cfg.catalog.things[0].price = sim.overseer.sprigs() / 3;
        let t = row(&mut sim, &cfg, path, 6);
        let mut shop = Shop::default();
        shop.take(path, &sim, &cfg);
        shop.put(over(&sim, t), &mut sim, &cfg);
        let says = shop.draw_to(over(&sim, t + 5), &mut sim, &cfg);
        assert_eq!(says.as_deref(), Some(Refusal::NotEnoughSprigs.message()));
        assert_eq!(sim.overseer.placed.len(), 3);
        assert_eq!(shop.draw_to(over(&sim, t), &mut sim, &cfg), None, "once");
    }

    #[test]
    fn a_placed_thing_can_be_moved_or_taken_away() {
        let (cfg, mut sim) = town();
        let (lamp, had) = (id(&cfg, "lamp"), sim.overseer.sprigs());
        let t = row(&mut sim, &cfg, lamp, 1);
        let n = sim.place(lamp, t, 0, &cfg).unwrap();
        let mut shop = Shop::default();
        shop.pick(n);
        assert_eq!(shop.picked(), Some(n));
        shop.press(Press::Move, &mut sim, &cfg);
        assert_eq!(shop.hand().and_then(|h| h.moving), Some(n));
        assert!(sim.placed_at(t, &cfg).is_some(), "there until put down");
        let to = row(&mut sim, &cfg, lamp, 1);
        let aim = shop.aim(over(&sim, to), &mut sim, &cfg).unwrap();
        assert_eq!(tag(&aim, &sim, &cfg), ["Lamp", "Moving is free"]);
        assert_eq!(shop.put(over(&sim, to), &mut sim, &cfg), None);
        assert_eq!(shop.hand(), None, "put down");
        assert_eq!(sim.placed_at(to, &cfg).map(|p| p.id), Some(n));
        assert_eq!(undo(&mut sim, &cfg), "Put the lamp back where it was");
        shop.pick(n);
        let says = shop.press(Press::TakeAway, &mut sim, &cfg);
        let want = "Took away the lamp: 90 Sprigs returned";
        assert_eq!(says.as_deref(), Some(want));
        assert_eq!((shop.picked(), sim.overseer.sprigs()), (None, had));
        assert_eq!(undo(&mut sim, &cfg), "Put back the lamp for 90 Sprigs");
        let n = sim.overseer.placed[0].id;
        sim.take_away(n, &cfg);
        shop.pick(n);
        shop.tidy(&sim);
        assert_eq!(shop.picked(), None);
    }

    #[test]
    fn esc_closes_one_thing_at_a_time() {
        let (cfg, sim) = town();
        let mut shop = Shop::default();
        assert!(!shop.back(), "nothing to close");
        shop.toggle();
        shop.take(id(&cfg, "oak"), &sim, &cfg);
        assert!(shop.hand().is_some());
        assert!(shop.back());
        assert_eq!((shop.hand(), shop.open), (None, false));
        assert!(!shop.back());
        shop.pick(4);
        assert!(shop.back());
        assert_eq!(shop.picked(), None);
        shop.toggle();
        assert!(shop.open && shop.back());
        assert!(!shop.open);
    }

    #[test]
    fn the_tag_and_the_bubble_fit() {
        use Refusal::*;
        for r in [
            NotForSale,
            NotEnoughSprigs,
            OffTheMap,
            Unseen,
            Water,
            Ground,
            Field,
            Wild,
            Taken,
            Dug,
            Somebody,
            CutsOff,
            TownNeedsIt,
            Crowded,
            TooMany,
        ] {
            let lines = wrap(r.message(), TAG_CHARS);
            assert!(lines.len() <= 3, "{r:?}: {lines:?}");
            assert!(lines.iter().all(|l| l.len() <= TAG_CHARS), "{lines:?}");
        }
        for screen in SIZES {
            let l = Layout::new(screen, 2.0, false);
            for top in [Vec2::ZERO, screen, screen * 0.5, vec2(screen.x, 0.0)] {
                let b = Bubble::new("Stepping stones".into(), top, &l, screen);
                let r = b.rect;
                assert!(r.x >= 0.0 && r.y >= l.bar.h && r.right() <= screen.x);
                assert!(r.bottom() <= screen.y, "{screen} {top}");
                assert!(!b.go.overlaps(&b.away));
                assert_eq!(b.press(b.go.center()), Some(Press::Move));
                assert_eq!(b.press(b.away.center()), Some(Press::TakeAway));
                assert_eq!(b.press(r.point() + 1.0), Some(Press::Nothing));
            }
        }
    }
}
