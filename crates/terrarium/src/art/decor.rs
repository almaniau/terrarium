//! Pictures of everything the shop sells and the town projects (shop plan,
//! S1): outlined in plum, lit from the top left, 16 art pixels a tile, and
//! sized against the villagers. Paths lie flat and join their neighbors;
//! fences and hedges join too. Winter lays snow on whatever stands.

use terrarium_core::time::Season;

use super::buildings::{line, outline};
use super::canvas::{Canvas, Rgb, hex, luma};
use super::kit::{self, O, Species, Stage, TILE};

/// Everything that can be bought or built, in the shop's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    // Always for sale.
    DirtPath,
    GravelPath,
    StonePath,
    RailFence,
    PicketFence,
    FlowerBed,
    Bench,
    Lamp,
    Oak,
    Pine,
    Birch,
    // Today's specials.
    SteppingStones,
    BrickPath,
    Hedge,
    Signpost,
    FruitTree,
    Birdbath,
    Swing,
    PicnicTable,
    // For a season.
    BlossomTree,
    PaperLanterns,
    PumpkinStack,
    CandleArch,
    // Town projects.
    Fountain,
    Pavilion,
    Windmill,
    ClockTower,
}

use Item::*;

pub const ALWAYS: [Item; 11] = [
    DirtPath,
    GravelPath,
    StonePath,
    RailFence,
    PicketFence,
    FlowerBed,
    Bench,
    Lamp,
    Oak,
    Pine,
    Birch,
];
pub const SPECIALS: [Item; 8] = [
    SteppingStones,
    BrickPath,
    Hedge,
    Signpost,
    FruitTree,
    Birdbath,
    Swing,
    PicnicTable,
];
pub const SEASONAL: [Item; 4] = [BlossomTree, PaperLanterns, PumpkinStack, CandleArch];
pub const PROJECTS: [Item; 4] = [Fountain, Pavilion, Windmill, ClockTower];

/// Which sides carry on into the next tile.
pub const N: u8 = 1;
pub const E: u8 = 1 << 1;
pub const S: u8 = 1 << 2;
pub const W: u8 = 1 << 3;

/// A finished town project; below it are the marked-out site and two
/// stages of building.
pub const DONE: u8 = 3;

/// How an item is dressed where it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dress {
    pub season: Season,
    /// Which way it faces, or which color a flower bed has.
    pub turn: u8,
    pub joins: u8,
    /// 0 to `DONE`, for town projects.
    pub stage: u8,
}

impl Dress {
    pub fn new(season: Season) -> Dress {
        Dress {
            season,
            turn: 0,
            joins: 0,
            stage: DONE,
        }
    }
}

/// A light a picture gives off at night: where (in its canvas), and how far.
pub type Light = (i32, i32, i32);

/// `foot` is the texel under the middle of the footprint's south edge.
pub struct DecorArt {
    pub canvas: Canvas,
    pub foot: (i32, i32),
    pub lights: Vec<Light>,
}

impl Item {
    /// Lies on the ground, under whoever walks there.
    pub fn flat(self) -> bool {
        matches!(
            self,
            DirtPath | GravelPath | StonePath | BrickPath | SteppingStones
        )
    }

    /// Carries on into the same thing next to it.
    pub fn joins(self) -> bool {
        matches!(
            self,
            DirtPath | GravelPath | StonePath | BrickPath | RailFence | PicketFence | Hedge
        )
    }

    /// How many ways R turns it: directions, or a flower bed's colors.
    pub fn turns(self) -> u8 {
        match self {
            FlowerBed => 4,
            Bench | RailFence | PicketFence => 2,
            _ => 1,
        }
    }

    /// Tiles wide and deep.
    pub fn size(self, turn: u8) -> (i32, i32) {
        match self {
            Bench if turn % 2 == 1 => (1, 2),
            Bench | Swing | PaperLanterns | CandleArch => (2, 1),
            PicnicTable | Fountain | Pavilion | Windmill | ClockTower => (2, 2),
            _ => (1, 1),
        }
    }

    pub fn project(self) -> bool {
        PROJECTS.contains(&self)
    }
}

const SNOW: Rgb = hex(0xf4f8fc);

pub fn bake(item: Item, dress: Dress) -> DecorArt {
    let _ = (item, dress);
    DecorArt {
        canvas: Canvas::new(1, 1),
        foot: (0, 0),
        lights: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::canvas::delta_e;
    use crate::art::kit::SEASONS;

    fn all() -> impl Iterator<Item = super::Item> {
        ALWAYS
            .into_iter()
            .chain(SPECIALS)
            .chain(SEASONAL)
            .chain(PROJECTS)
    }

    fn solid(c: &Canvas, x: i32, y: i32) -> bool {
        c.get(x, y).is_some_and(|p| p[3] > 0)
    }

    fn pixels(c: &Canvas) -> Vec<(i32, i32)> {
        (0..c.h)
            .flat_map(|y| (0..c.w).map(move |x| (x, y)))
            .filter(|&(x, y)| solid(c, x, y))
            .collect()
    }

    fn top(c: &Canvas) -> i32 {
        pixels(c).iter().map(|p| p.1).min().unwrap_or(c.h)
    }

    #[test]
    fn everything_has_its_own_picture_in_every_season_and_turn() {
        assert_eq!(all().count(), 27);
        for season in SEASONS {
            let mut seen: Vec<(Item, u8, Canvas)> = Vec::new();
            for item in all() {
                for turn in 0..item.turns() {
                    let d = Dress {
                        turn,
                        ..Dress::new(season)
                    };
                    let a = bake(item, d);
                    let n = pixels(&a.canvas).len();
                    assert!(n >= 60, "{item:?} {turn} {season:?}: {n} pixels");
                    let twin = seen.iter().find(|s| s.2 == a.canvas);
                    assert!(twin.is_none(), "{item:?} looks like {:?}", twin.unwrap().0);
                    seen.push((item, turn, a.canvas));
                }
            }
        }
    }

    #[test]
    fn a_picture_fits_the_tiles_it_stands_on() {
        for item in all() {
            for turn in 0..item.turns() {
                let d = Dress {
                    turn,
                    ..Dress::new(Season::Summer)
                };
                let a = bake(item, d);
                let (w, h) = item.size(turn);
                let (fx, fy) = a.foot;
                // Crowns, roofs, and sails may reach over the sides; what
                // meets the ground may not.
                let ground = pixels(&a.canvas).into_iter().filter(|p| p.1 > fy - 5);
                for (x, y) in ground {
                    let dx = x - fx;
                    assert!(
                        dx >= -w * TILE / 2 && dx < w * TILE / 2 && y <= fy,
                        "{item:?} {turn}: foot at {fx},{fy} but ground pixel {x},{y}"
                    );
                }
                let tall = fy - top(&a.canvas);
                assert!(tall <= h * TILE + 48, "{item:?} is {tall} tall");
                if item.flat() {
                    assert!(tall <= TILE, "{item:?} lies flat");
                }
            }
        }
    }

    #[test]
    fn what_stands_is_outlined_and_what_lies_flat_shows_on_the_ground() {
        for season in SEASONS {
            let grass = kit::palette(season).grass;
            for item in all() {
                let a = bake(item, Dress::new(season)).canvas;
                assert!(!pixels(&a).is_empty(), "{item:?}");
                if item.flat() {
                    let off = pixels(&a)
                        .iter()
                        .filter(|p| grass.iter().all(|&g| delta_e(a.rgb(p.0, p.1), g) > 8.0))
                        .count();
                    assert!(
                        off * 10 >= pixels(&a).len() * 6,
                        "{item:?} fades in {season:?}"
                    );
                    continue;
                }
                // Trees keep the woods' own soft edge.
                if matches!(item, Oak | Pine | Birch | FruitTree | BlossomTree) {
                    continue;
                }
                for (x, y) in pixels(&a) {
                    let open = [(0, 1), (0, -1), (1, 0), (-1, 0)]
                        .iter()
                        .any(|&(dx, dy)| a.get(x + dx, y + dy).is_some_and(|p| p[3] == 0));
                    assert!(
                        !open || a.rgb(x, y) == O,
                        "{item:?} open edge at {x},{y} in {season:?}"
                    );
                }
            }
        }
    }

    /// A joined side reaches the tile's edge, and an open one stops short.
    #[test]
    fn paths_fences_and_hedges_join_their_neighbors() {
        for item in all().filter(|i| i.joins()) {
            for joins in 0..16u8 {
                let d = Dress {
                    joins,
                    ..Dress::new(Season::Summer)
                };
                let a = bake(item, d);
                let c = &a.canvas;
                assert_eq!(c.w, TILE, "{item:?}");
                let column = |x: i32| (0..c.h).any(|y| solid(c, x, y));
                if joins != 0 || item.flat() {
                    assert_eq!(column(0), joins & W != 0, "{item:?} {joins:04b} west");
                    assert_eq!(column(15), joins & E != 0, "{item:?} {joins:04b} east");
                }
                let south = (0..c.w).any(|x| solid(c, x, a.foot.1));
                assert_eq!(south, joins & S != 0, "{item:?} {joins:04b} south");
            }
        }
    }

    #[test]
    fn lamps_lanterns_and_candles_give_light_and_benches_do_not() {
        for item in all() {
            let a = bake(item, Dress::new(Season::Winter));
            let lit = matches!(
                item,
                Lamp | PaperLanterns | CandleArch | Pavilion | ClockTower
            );
            assert_eq!(!a.lights.is_empty(), lit, "{item:?}");
            for (x, y, r) in a.lights {
                assert!(solid(&a.canvas, x, y), "{item:?} light off its picture");
                assert!((8..=48).contains(&r), "{item:?} light reaches {r}");
            }
        }
    }

    #[test]
    fn a_project_rises_stage_by_stage() {
        for item in PROJECTS {
            let at = |stage| {
                let d = Dress {
                    stage,
                    ..Dress::new(Season::Summer)
                };
                bake(item, d)
            };
            let tall: Vec<i32> = (0..=DONE)
                .map(|s| at(s).foot.1 - top(&at(s).canvas))
                .collect();
            assert!(tall.windows(2).all(|t| t[0] < t[1]), "{item:?} {tall:?}");
            assert!((0..DONE).all(|s| at(s).lights.is_empty()), "{item:?}");
        }
    }

    #[test]
    fn winter_lays_snow_on_what_stands() {
        for item in all().filter(|i| !i.flat()) {
            let white = |season| {
                let a = bake(item, Dress::new(season)).canvas;
                pixels(&a)
                    .iter()
                    .filter(|p| a.rgb(p.0, p.1) == SNOW)
                    .count()
            };
            assert!(
                white(Season::Winter) >= white(Season::Summer) + 4,
                "{item:?} has no snow on it"
            );
        }
    }
}
