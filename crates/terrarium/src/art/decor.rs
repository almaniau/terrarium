//! Pictures of everything the shop sells and the town projects (shop plan,
//! S1): outlined in plum, lit from the top left, 16 art pixels a tile, and
//! sized against the villagers. Paths lie flat and join their neighbors;
//! fences and hedges join too. Winter lays snow on whatever stands.

use terrarium_core::time::Season;

use super::bridges::{self, Style};
use super::buildings::{BRASS, GLASS, GLINT, ROOF, STONE, WATER, WOOD, gable, line};
use super::canvas::{Canvas, Rgb, hex};
use super::gather::{self, Wares};
use super::kit::{self, O, Species, Stage, TILE};
use super::notes;
use super::stairs;
use super::year::{self, Look};

/// Everything that can be bought or built, in the shop's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
    // Always for sale too, and later than the rest.
    FruitStall,
    FlowerStall,
    CraftStall,
    BookStand,
    // Bridges, paid for bit by bit like the projects.
    LogBridge,
    RopeBridge,
    StoneBridge,
    BrickBridge,
    CoveredBridge,
    // And stairs.
    LogSteps,
    PlankStairs,
    StoneStairs,
    BrickStairs,
    GardenStairs,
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
pub const STALLS: [Item; 3] = [FruitStall, FlowerStall, CraftStall];
/// For sale from later on.
pub const LATER: [Item; 1] = [BookStand];
pub const BRIDGES: [Item; 5] = [
    LogBridge,
    RopeBridge,
    StoneBridge,
    BrickBridge,
    CoveredBridge,
];

pub const STAIRS: [Item; 5] = [
    LogSteps,
    PlankStairs,
    StoneStairs,
    BrickStairs,
    GardenStairs,
];

/// Which sides carry on into the next tile.
pub const N: u8 = 1;
pub const E: u8 = 1 << 1;
pub const S: u8 = 1 << 2;
pub const W: u8 = 1 << 3;

/// The picture on a card in the shop.
pub const CARD: (i32, i32) = (53, 48);

/// A finished town project; below it are the marked-out site and two
/// stages of building.
pub const DONE: u8 = 3;

/// How many pictures what moves goes through before it starts over.
pub const BEATS: u8 = 8;

/// How an item is dressed where it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dress {
    pub season: Season,
    /// The day, for what grows.
    pub look: Look,
    /// Which way it faces, or which color a flower bed has.
    pub turn: u8,
    pub joins: u8,
    /// 0 to `DONE`, for town projects, bridges, and stairs.
    pub stage: u8,
    /// Tiles of water under a bridge.
    pub long: u8,
    /// Where turning sails and running water are, 0 to `BEATS` - 1.
    pub beat: u8,
    /// What a clock shows: the hour (0 to 11) and the minute.
    pub time: (u8, u8),
}

impl Dress {
    pub fn new(look: impl Into<Look>) -> Dress {
        let look = look.into();
        Dress {
            season: look.season(),
            look,
            turn: 0,
            joins: 0,
            stage: DONE,
            long: 3,
            beat: 0,
            time: (10, 10),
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

/// How high an item reaches from its foot, at its highest if it moves. A
/// site is low, though its canvas has room for the whole building.
pub fn tall(item: Item, d: Dress) -> i32 {
    let beats = if d.stage == DONE && item.moves() {
        BEATS
    } else {
        1
    };
    let reach = |beat| {
        let a = bake(item, Dress { beat, ..d });
        let c = &a.canvas;
        let inked = |y: &i32| (0..c.w).any(|x| solid(c, x, *y));
        a.foot.1 + 1 - (0..c.h).find(inked).unwrap_or(0)
    };
    (0..beats).map(reach).max().unwrap_or(0)
}

impl Item {
    /// The picture of the catalog's thing number `id`.
    pub fn of(id: u16) -> Option<Item> {
        let shop = ALWAYS.iter().chain(&SPECIALS).chain(&SEASONAL);
        let all = shop.chain(&PROJECTS).chain(&STALLS);
        all.chain(&LATER)
            .chain(&BRIDGES)
            .chain(&STAIRS)
            .copied()
            .nth(usize::from(id.checked_sub(1)?))
    }

    /// Has sails that turn or water that runs.
    pub fn moves(self) -> bool {
        matches!(self, Windmill | Fountain)
    }

    /// Lies on the ground, under whoever walks there. Of a bridge or stairs
    /// that is what they tread on: what is before those on it stands.
    pub fn flat(self) -> bool {
        let path = matches!(
            self,
            DirtPath | GravelPath | StonePath | BrickPath | SteppingStones
        );
        path || self.way()
    }

    /// A bridge or stairs: it opens a way, and people walk between its halves.
    pub fn way(self) -> bool {
        self.bridge() || self.stairs()
    }

    pub fn stairs(self) -> bool {
        STAIRS.contains(&self)
    }

    pub fn bridge(self) -> bool {
        BRIDGES.contains(&self)
    }

    /// The two run into each other when they lie side by side: any path
    /// into any other, and a fence or hedge into its own kind.
    pub fn meets(self, other: Item) -> bool {
        self.joins() && (self == other || (self.flat() && other.flat() && other.joins()))
    }

    /// Carries on into what it meets next to it.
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
            _ if self.bridge() => 2,
            _ if self.stairs() => 4,
            _ => 1,
        }
    }

    /// Tiles wide and deep. A bridge is as long as the water is wide: this is
    /// one tile of it. Of stairs these are the tiles they join.
    pub fn size(self, turn: u8) -> (i32, i32) {
        match self {
            Bench if turn % 2 == 1 => (1, 2),
            _ if self.way() && turn % 2 == 1 => (2, 1),
            _ if self.way() => (1, 2),
            Bench | Swing | PaperLanterns | CandleArch => (2, 1),
            PicnicTable | Fountain | Pavilion | Windmill | ClockTower => (2, 2),
            FruitStall | FlowerStall | CraftStall => (3, 1),
            _ => (1, 1),
        }
    }

    pub fn stall(self) -> bool {
        STALLS.contains(&self)
    }

    pub fn project(self) -> bool {
        PROJECTS.contains(&self)
    }
}

pub(super) const SNOW: Rgb = hex(0xf4f8fc);
pub(super) const ICE: Rgb = hex(0xcfe4f2);
const IRON: [Rgb; 3] = [hex(0x7d8fa3), hex(0x566679), hex(0x3f4b5d)];
const GLOW: [Rgb; 2] = [hex(0xfff0b4), hex(0xffcf6a)];
const PAINT: [Rgb; 3] = [hex(0xfffaf0), hex(0xe6dccd), hex(0xbfb3a8)];
const GREEN: [Rgb; 4] = [hex(0x9ccf6a), hex(0x5fa653), hex(0x3f8148), hex(0x2c5f40)];
const SOIL: [Rgb; 2] = [hex(0x8a5f45), hex(0x6b4636)];
const TEAL: [Rgb; 5] = [
    hex(0x9be0d0),
    hex(0x5fb8ac),
    hex(0x418f8c),
    hex(0x30706f),
    hex(0x245553),
];
const BLUES: [Rgb; 5] = [
    hex(0xa3bfe6),
    hex(0x6d8fc6),
    hex(0x4f6ea6),
    hex(0x3c5686),
    hex(0x2e4268),
];
const BRICK: [Rgb; 3] = [hex(0xd98a6a), hex(0xbd6a52), hex(0x8f4a42)];
const PUMPKIN: [Rgb; 3] = [hex(0xffb05a), hex(0xea7f2e), hex(0xb9552a)];

/// A stable number for a texel.
fn speck(x: i32, y: i32, salt: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343)
        ^ (y as u32).wrapping_mul(0xD816_3841)
        ^ (salt as u32).wrapping_mul(0xCB1A_B31F);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^ (h >> 15)
}

fn solid(c: &Canvas, x: i32, y: i32) -> bool {
    c.get(x, y).is_some_and(|p| p[3] > 0)
}

/// A box in `ramp` (light, middle, dark), lit on its left and top.
fn block(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, ramp: &[Rgb]) {
    c.rect(x, y, w, h, ramp[1]);
    c.rect(x + w - 1, y, 1, h, ramp[2]);
    c.rect(x, y, 1, h, ramp[0]);
    c.rect(x, y, w, 1, ramp[0]);
}

/// A plum line around whatever has none yet (a shape already edged in plum
/// keeps its thin line).
pub(super) fn edge(c: &mut Canvas) {
    let mut line = Vec::new();
    for y in 0..c.h {
        for x in 0..c.w {
            let bare = |(dx, dy): (i32, i32)| {
                let (p, q) = (x + dx, y + dy);
                solid(c, p, q) && c.rgb(p, q) != O
            };
            if !solid(c, x, y) && [(-1, 0), (1, 0), (0, -1), (0, 1)].into_iter().any(bare) {
                line.push((x, y));
            }
        }
    }
    for (x, y) in line {
        c.put(x, y, O);
    }
}

/// Snow on every top: under each outline that has open air over it.
pub(super) fn snow(c: &mut Canvas) {
    for x in 0..c.w {
        for y in 0..c.h - 1 {
            let top = solid(c, x, y) && !solid(c, x, y - 1) && c.rgb(x, y) == O;
            if top && solid(c, x, y + 1) && c.rgb(x, y + 1) != O {
                c.put(x, y + 1, SNOW);
            }
        }
    }
}

fn unlit(canvas: Canvas, foot: (i32, i32)) -> DecorArt {
    DecorArt {
        canvas,
        foot,
        lights: Vec::new(),
    }
}

/// Outline a standing thing, and lay snow on it in winter.
fn finish(mut c: Canvas, foot: (i32, i32), season: Season) -> DecorArt {
    edge(&mut c);
    if season == Season::Winter {
        snow(&mut c);
    }
    unlit(c, foot)
}

/// The texel lies in a tile-sized patch that reaches the edge where it joins
/// and stops `inset` short, with round corners, where it does not.
fn patch(x: i32, y: i32, joins: u8, inset: i32) -> bool {
    let side = |bit: u8| if joins & bit != 0 { -8 } else { inset };
    let (l, r) = (side(W), 15 - side(E));
    let (t, b) = (side(N), 15 - side(S));
    if x < l || x > r || y < t || y > b {
        return false;
    }
    let dx = (l + 3 - x).max(x - (r - 3)).max(0);
    let dy = (t + 3 - y).max(y - (b - 3)).max(0);
    dx * dx + dy * dy <= 11
}

/// One texel of a path's surface.
fn paving(item: Item, x: i32, y: i32, rim: bool) -> Rgb {
    match item {
        DirtPath => match (rim, speck(x, y, 1) % 16) {
            (true, _) | (_, 0) => hex(0x9a6c47),
            (_, 1 | 2) => hex(0xd8ac78),
            _ => hex(0xc4935f),
        },
        GravelPath => {
            // Pebbles two texels wide, each its own gray.
            match (rim, speck(x / 2 + (y % 2) * 40, y, 7) % 5) {
                (true, _) => hex(0x8c8078),
                (_, 0) => hex(0xe4dcd0),
                (_, 1) => hex(0x9f948a),
                (_, 2) => hex(0xb3a89c),
                _ => hex(0xc8bdb0),
            }
        }
        BrickPath => {
            // Basket weave: pairs of bricks, turned block by block.
            let (u, v) = match (x / 8 + y / 8) % 2 {
                0 => (x % 8, y % 8),
                _ => (y % 8, x % 8),
            };
            if u == 7 || v % 4 == 3 {
                hex(0xa35f50)
            } else {
                let brick = speck(x / 8 * 2 + v / 4, y / 8, 3) % 3;
                [hex(0xcf7f65), hex(0xc4735b), hex(0xd68b6f)][brick as usize]
            }
        }
        _ => {
            // Flagstones of every size, with grass in the joints.
            const SLABS: [(i32, i32, i32, i32); 7] = [
                (0, 0, 9, 7),
                (9, 0, 7, 5),
                (9, 5, 7, 6),
                (0, 7, 5, 9),
                (5, 7, 4, 4),
                (5, 11, 6, 5),
                (11, 11, 5, 5),
            ];
            let on = |&(a, b, w, h): &(i32, i32, i32, i32)| {
                (a..a + w).contains(&x) && (b..b + h).contains(&y)
            };
            let i = SLABS.iter().position(on).unwrap_or(0);
            let (a, b, w, h) = SLABS[i];
            let (u, v) = (x - a, y - b);
            let corner = (u == 0 || u == w - 2) && (v == 0 || v == h - 2);
            if u == w - 1 || v == h - 1 {
                hex(0x8b9276)
            } else if corner {
                hex(0xa3a38f)
            } else {
                [hex(0xc6beb3), hex(0xbab2a8), hex(0xd0c9be)][i % 3]
            }
        }
    }
}

fn path(item: Item, d: Dress) -> DecorArt {
    let mut c = Canvas::new(TILE, TILE);
    let inside = |x: i32, y: i32| patch(x, y, d.joins, 1);
    for y in 0..TILE {
        for x in 0..TILE {
            if !inside(x, y) {
                continue;
            }
            let rim = [(0, 1), (0, -1), (1, 0), (-1, 0)].iter().any(|&(a, b)| {
                let (p, q) = (x + a, y + b);
                (0..TILE).contains(&p) && (0..TILE).contains(&q) && !inside(p, q)
            });
            // Snow lies in drifts along the open edges.
            let drift = rim || speck(x, y, 2).is_multiple_of(12);
            let white = d.season == Season::Winter && drift;
            c.put(x, y, if white { SNOW } else { paving(item, x, y, rim) });
        }
    }
    unlit(c, (8, 15))
}

fn stepping_stones(season: Season) -> DecorArt {
    let mut c = Canvas::new(TILE, TILE);
    for (x, y, rx) in [(5, 3, 4), (11, 8, 4), (5, 12, 4)] {
        c.oval_a(x, y + 1, rx, 2, hex(0x6f6a64), 1.0);
        c.oval_a(x, y, rx, 2, hex(0xc6beb3), 1.0);
        c.rect(x - 2, y - 1, 3, 1, hex(0xece6dc));
        if season == Season::Winter {
            c.rect(x - 2, y - 2, 4, 1, hex(0xdfe9f2));
        }
    }
    unlit(c, (8, 15))
}

/// A run of fence: its tile is rows 12 to 27, its feet at row 22.
fn fence(item: Item, d: Dress) -> DecorArt {
    let mut c = Canvas::new(TILE, 28);
    let picket = item == PicketFence;
    // Seen end on, a run north or south is a narrow strip.
    let strip = |c: &mut Canvas, from: i32, to: i32| {
        for y in from..to {
            let gap = y % 4 == 3;
            let ramp = if picket { &PAINT } else { &WOOD };
            let x = if picket { 6 } else { 7 };
            c.rect(x, y, 9 - x, 1, if gap { ramp[2] } else { ramp[0] });
            c.put(8, y, if gap { ramp[2] } else { ramp[1] });
        }
    };
    let run = |c: &mut Canvas, x0: i32, x1: i32| {
        if picket {
            c.rect(x0, 14, x1 - x0, 2, PAINT[1]);
            c.rect(x0, 19, x1 - x0, 2, PAINT[1]);
            for x in (x0..x1).filter(|x| x % 4 != 3) {
                let tip = if x % 4 == 1 { 11 } else { 12 };
                c.rect(x, tip, 1, 23 - tip, PAINT[usize::from(x % 4 == 2)]);
            }
        } else {
            for y in [13, 18] {
                c.rect(x0, y, x1 - x0, 1, WOOD[0]);
                c.rect(x0, y + 1, x1 - x0, 1, WOOD[1]);
            }
        }
    };
    let post = |c: &mut Canvas, x: i32| {
        block(c, x, 10, 3, 13, if picket { &PAINT } else { &WOOD });
    };
    match (d.joins, d.turn % 2) {
        (0, 0) => {
            run(&mut c, 2, 14);
            post(&mut c, 1);
            post(&mut c, 12);
        }
        (0, _) => {
            strip(&mut c, 8, 23);
            post(&mut c, 6);
        }
        (j, _) => {
            if j & N != 0 {
                strip(&mut c, 0, 22);
            }
            if j & W != 0 {
                run(&mut c, 0, 8);
            }
            if j & E != 0 {
                run(&mut c, 7, 16);
            }
            if j & S != 0 {
                strip(&mut c, 12, 28);
            }
            // A picket run needs no post where it goes straight on.
            if !picket || (j != E | W && j != N | S) {
                post(&mut c, 6);
            }
        }
    }
    finish(c, (8, 27), d.season)
}

/// A clipped hedge: its tile is rows 10 to 25, and it stands 9 high.
fn hedge(d: Dress) -> DecorArt {
    const HIGH: i32 = 9;
    let mut c = Canvas::new(TILE, 26);
    let inside = |x: i32, y: i32| patch(x, y, d.joins, 2);
    for y in 0..TILE {
        for x in (0..TILE).filter(|&x| inside(x, y)) {
            // Its face, then its top over whatever lies behind.
            let (top, base) = (y + 10 - HIGH, y + 10);
            for k in top + 1..=base {
                let leaf = match speck(x, k, 11) % 6 {
                    0 => GREEN[1],
                    1 | 2 => GREEN[3],
                    _ => GREEN[2],
                };
                c.put(x, k, leaf);
            }
            let lit = !inside(x - 2, y) || !inside(x, y - 2);
            // Small clumps of leaves, brighter along the lit edges.
            let col = match speck(x, y / 2, 13) % 8 {
                0 if !lit => GREEN[2],
                0..=2 => GREEN[0],
                _ if lit => GREEN[0],
                _ => GREEN[1],
            };
            c.put(x, top, col);
        }
    }
    let mut a = finish(c, (8, 25), d.season);
    if d.joins & N != 0 {
        // No line where it runs on behind: the top's own color instead.
        for x in (0..TILE).filter(|&x| inside(x, 0)) {
            let leaf = GREEN[usize::from(speck(x / 2, 9, 13).is_multiple_of(3))];
            let white = d.season == Season::Winter;
            a.canvas.put(x, 0, if white { SNOW } else { leaf });
        }
    }
    if d.season == Season::Winter {
        for y in 1..26 - HIGH {
            for x in 0..TILE {
                let drift = !speck(x / 2, y / 2, 17).is_multiple_of(3);
                if inside(x, y - 1) && drift && a.canvas.rgb(x, y) != O {
                    a.canvas.put(x, y, SNOW);
                }
            }
        }
    }
    a
}

/// A boxed bed; R picks its color.
fn flower_bed(d: Dress) -> DecorArt {
    const HEADS: [[Rgb; 2]; 4] = [
        [hex(0xf2667a), hex(0xffe08a)],
        [hex(0xffd24a), hex(0xb9662a)],
        [hex(0x8a8ff0), hex(0xfff0b4)],
        [hex(0xfff6f8), hex(0xf6b03a)],
    ];
    let winter = d.season == Season::Winter;
    let mut c = Canvas::new(TILE, 20);
    block(&mut c, 1, 8, 14, 9, &WOOD);
    c.rect(2, 9, 12, 5, if winter { SNOW } else { SOIL[0] });
    if !winter {
        for (x, y) in [(3, 10), (7, 12), (11, 9), (12, 12), (5, 13)] {
            c.put(x, y, SOIL[1]);
        }
    }
    c.rect(1, 14, 14, 1, WOOD[0]);
    c.rect(1, 16, 14, 1, WOOD[2]);
    edge(&mut c);
    let [petal, heart] = HEADS[usize::from(d.turn % 4)];
    // Back to front, so the near flowers stand over the far ones.
    let spots = [(4, 5), (8, 4), (12, 5), (6, 8), (10, 8), (3, 10), (13, 10)];
    for (i, (x, y)) in spots.into_iter().enumerate() {
        if winter && i % 2 == 0 {
            c.rect(x, y + 1, 1, 3, GREEN[2]);
            c.put(x, y + 1, petal);
            continue;
        }
        c.rect(x, y + 2, 1, 3, GREEN[2]);
        c.put(x - 1, y + 3, GREEN[1]);
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            c.put(x + dx, y + dy, petal);
        }
        c.put(x, y, heart);
    }
    finish(c, (8, 19), d.season)
}

fn bench(d: Dress) -> DecorArt {
    if d.turn.is_multiple_of(2) {
        let mut c = Canvas::new(32, 26);
        // Back legs and slats, the seat, then the front legs.
        for x in [5, 25] {
            c.rect(x, 4, 2, 15, WOOD[2]);
        }
        for y in [4, 8] {
            c.rect(4, y, 24, 3, WOOD[1]);
            c.rect(4, y, 24, 1, WOOD[0]);
        }
        c.rect(3, 12, 26, 4, WOOD[1]);
        c.rect(3, 12, 26, 2, WOOD[0]);
        c.rect(3, 15, 26, 1, WOOD[2]);
        for x in [4, 26] {
            block(&mut c, x, 16, 2, 5, &WOOD);
        }
        return finish(c, (16, 25), d.season);
    }
    let mut c = Canvas::new(TILE, 42);
    // Turned to face east: slats running away, with gaps between them, the
    // back rail raised along the left, and legs showing at the near end.
    c.rect(6, 13, 8, 22, O);
    for (x, w) in [(6, 3), (10, 4)] {
        c.rect(x, 13, w, 21, WOOD[1]);
        c.rect(x, 13, 1, 21, WOOD[0]);
        c.rect(x, 33, w, 2, WOOD[2]);
    }
    for y in [15, 30] {
        c.put(7, y, WOOD[2]);
        c.put(12, y, WOOD[2]);
    }
    c.rect(3, 8, 2, 22, WOOD[0]);
    c.rect(3, 30, 2, 5, WOOD[1]);
    c.rect(5, 9, 1, 26, O);
    for x in [3, 12] {
        block(&mut c, x, 35, 2, 5, &WOOD);
    }
    finish(c, (8, 41), d.season)
}

fn lamp(season: Season) -> DecorArt {
    let mut c = Canvas::new(TILE, 42);
    block(&mut c, 5, 34, 6, 3, &IRON);
    c.rect(6, 33, 4, 1, IRON[0]);
    c.rect(7, 15, 2, 18, IRON[1]);
    c.rect(7, 15, 1, 18, IRON[0]);
    c.rect(6, 23, 4, 1, IRON[0]);
    c.rect(5, 15, 6, 1, IRON[2]);
    c.rect(4, 7, 8, 8, IRON[2]);
    c.rect(5, 7, 6, 8, GLOW[1]);
    c.rect(5, 8, 4, 5, GLOW[0]);
    c.rect(8, 7, 1, 8, IRON[1]);
    c.rect(3, 5, 10, 2, IRON[1]);
    c.rect(3, 5, 10, 1, IRON[0]);
    c.rect(5, 3, 6, 2, IRON[1]);
    c.rect(5, 3, 3, 1, IRON[0]);
    c.rect(7, 1, 2, 2, BRASS);
    let mut a = finish(c, (8, 41), season);
    a.lights.push((7, 10, 44));
    a
}

/// One of the woods' trees, or the blossom tree, full grown.
fn tree(item: Item, on: Look) -> DecorArt {
    let (species, look) = match item {
        Oak => (Species::Oak, 0),
        Pine => (Species::Pine, 0),
        Birch => (Species::Birch, 0),
        FruitTree => (Species::Fruit, 0),
        _ => (Species::Oak, 2),
    };
    let seed = kit::tree_seed(species, look);
    let mut crown = year::crown(species, seed, on);
    if item == BlossomTree {
        crown.leaves = on.pinks();
        crown.bloom = 0.0;
    }
    let t = kit::dress_tree(species, on, Stage::Full, seed, &crown);
    let mut c = Canvas::new(t.trunk.w, t.foot.1 + 4);
    c.draw(&t.trunk, 0, 0);
    c.draw(&t.canopy, 0, 0);
    if item == BlossomTree && on.season() != Season::Winter {
        for (x, y) in [(10, 47), (13, 48), (19, 48), (22, 46), (21, 48)] {
            c.put(x, y, hex(0xf4a6c8));
        }
    }
    unlit(c, (t.foot.0, t.foot.1 + 3))
}

fn signpost(season: Season) -> DecorArt {
    let mut c = Canvas::new(22, 36);
    block(&mut c, 10, 4, 3, 27, &WOOD);
    c.rect(9, 30, 5, 2, STONE[1]);
    // Two boards, one each way, with a line of writing.
    for (y, right, paint) in [(6, true, &TEAL[..3]), (14, false, &BRICK[..])] {
        for k in 0..7i32 {
            let nose = 3 - (k - 3).abs();
            let (a, b) = if right {
                (4, 16 + nose)
            } else {
                (5 - nose, 18)
            };
            c.rect(a, y + k, b - a, 1, paint[usize::from(k > 0)]);
        }
        c.rect(7, y + 3, 3, 1, PAINT[0]);
        c.rect(11, y + 3, 4, 1, PAINT[0]);
    }
    finish(c, (11, 35), season)
}

fn pool(season: Season) -> Rgb {
    if season == Season::Winter {
        ICE
    } else {
        WATER[1]
    }
}

fn birdbath(season: Season) -> DecorArt {
    let mut c = Canvas::new(20, 32);
    c.oval_a(10, 26, 5, 2, STONE[1], 1.0);
    c.rect(6, 25, 8, 1, STONE[0]);
    block(&mut c, 8, 15, 4, 11, &STONE);
    c.oval_a(10, 13, 8, 4, STONE[2], 1.0);
    c.oval_a(10, 11, 8, 4, STONE[0], 1.0);
    c.oval_a(10, 11, 6, 2, pool(season), 1.0);
    c.rect(6, 11, 3, 1, GLINT);
    // A small visitor on the rim.
    c.rect(13, 5, 3, 4, hex(0x4a86d0));
    c.rect(13, 7, 2, 2, hex(0xf2c49a));
    c.rect(16, 6, 2, 1, hex(0x4a86d0));
    c.put(12, 6, hex(0xf0a040));
    c.put(14, 5, O);
    finish(c, (10, 31), season)
}

fn swing(season: Season) -> DecorArt {
    let mut c = Canvas::new(32, 42);
    for (x, lean) in [(5, -2), (26, 2)] {
        line(&mut c, (x, 6), (x + lean, 36), 2, WOOD[1]);
        line(&mut c, (x, 6), (x - lean, 33), 2, WOOD[2]);
    }
    c.rect(3, 5, 27, 3, WOOD[1]);
    c.rect(3, 5, 27, 1, WOOD[0]);
    for x in [11, 20] {
        c.rect(x, 8, 1, 20, hex(0xe8d6b4));
    }
    c.rect(9, 26, 14, 4, O);
    c.rect(10, 27, 12, 1, hex(0xf2a98c));
    c.rect(10, 28, 12, 1, BRICK[1]);
    finish(c, (16, 41), season)
}

fn picnic_table(season: Season) -> DecorArt {
    let mut c = Canvas::new(32, 36);
    // The far bench, the table in its cloth, the near bench.
    block(&mut c, 5, 4, 22, 3, &WOOD);
    for y in 8..24 {
        for x in 3..29 {
            let hang = y >= 20;
            let red = ((x - 3) / 3 + (y - 8) / 3) % 2 == 0;
            let col = match (red, hang) {
                (true, false) => hex(0xe86a5e),
                (true, true) => hex(0xb94a4a),
                (false, false) => PAINT[0],
                (false, true) => PAINT[1],
            };
            c.put(x, y, col);
        }
    }
    c.rect(7, 25, 2, 2, WOOD[2]);
    c.rect(23, 25, 2, 2, WOOD[2]);
    block(&mut c, 5, 27, 22, 3, &WOOD);
    c.rect(7, 30, 2, 2, WOOD[2]);
    c.rect(23, 30, 2, 2, WOOD[2]);
    // A pie, and a jug of something cool.
    c.oval_a(11, 13, 5, 3, O, 1.0);
    c.oval_a(11, 13, 4, 2, hex(0xe0a050), 1.0);
    c.rect(9, 12, 4, 2, hex(0xb83a52));
    c.rect(19, 9, 6, 8, O);
    c.rect(20, 10, 4, 6, hex(0xfbe08a));
    c.rect(20, 10, 1, 6, GLINT);
    c.rect(20, 10, 4, 1, GLINT);
    finish(c, (16, 35), season)
}

fn paper_lanterns(season: Season) -> DecorArt {
    const PAPER: [[Rgb; 3]; 3] = [
        [hex(0xffb09a), hex(0xe8604a), hex(0xb9403c)],
        [hex(0xfff0a8), hex(0xf6c64a), hex(0xd0923a)],
        [hex(0xb8e6f6), hex(0x5ab0d8), hex(0x3a80b0)],
    ];
    let mut c = Canvas::new(32, 42);
    for x in [2, 27] {
        block(&mut c, x, 4, 3, 33, &WOOD);
        c.rect(x, 3, 3, 1, BRASS);
    }
    let sag = |x: i32| 12 - (x - 16) * (x - 16) / 20;
    for x in 5..27 {
        c.put(x, sag(x), O);
    }
    let mut lights = Vec::new();
    for (x, [lit, mid, dark]) in [9, 16, 23].into_iter().zip(PAPER) {
        let y = sag(x) + 7;
        c.oval_a(x, y, 3, 5, mid, 1.0);
        c.rect(x - 2, y - 2, 1, 4, lit);
        c.rect(x - 1, y - 3, 1, 6, lit);
        c.rect(x + 2, y - 2, 1, 5, dark);
        c.rect(x - 1, y - 5, 3, 1, BRASS);
        c.rect(x - 1, y + 5, 3, 1, BRASS);
        c.rect(x, y + 6, 1, 2, BRASS);
        lights.push((x, y, 26));
    }
    let mut a = finish(c, (16, 41), season);
    a.lights = lights;
    a
}

fn pumpkin_stack(season: Season) -> DecorArt {
    let mut c = Canvas::new(20, 28);
    for (x, y) in [(7, 20), (12, 21), (9, 12)] {
        c.disc(x, y, 5, O);
        c.disc(x, y, 4, PUMPKIN[1]);
        for k in [-2, 1] {
            c.rect(x + k, y - 3, 1, 7, PUMPKIN[2]);
        }
        c.rect(x - 3, y - 2, 1, 3, PUMPKIN[0]);
        c.rect(x - 1, y - 3, 2, 3, PUMPKIN[0]);
        c.rect(x, y - 6, 2, 2, GREEN[2]);
        c.put(x + 2, y - 4, GREEN[1]);
    }
    finish(c, (10, 27), season)
}

fn candle_arch(season: Season) -> DecorArt {
    let mut c = Canvas::new(32, 48);
    for x in [2, 26] {
        block(&mut c, x, 22, 4, 21, &WOOD);
    }
    // Evergreen over the top and twined down both posts.
    for k in 0..=64 {
        let a = std::f32::consts::PI * k as f32 / 64.0;
        let x = (15.5 - 12.0 * a.cos()).round() as i32;
        let y = (22.0 - 12.0 * a.sin()).round() as i32;
        c.disc(x, y, 2, GREEN[2]);
    }
    for (x, y) in [(2, 27), (4, 30), (2, 33), (4, 36)] {
        c.disc(x, y, 1, GREEN[2]);
        c.disc(x + 24, y, 1, GREEN[2]);
    }
    for y in 0..c.h {
        for x in 0..c.w {
            if solid(&c, x, y) && c.rgb(x, y) == GREEN[2] {
                match speck(x, y, 23) % 7 {
                    0 | 1 => c.put(x, y, GREEN[1]),
                    2 => c.put(x, y, GREEN[3]),
                    3 if (x + y) % 3 == 0 => c.put(x, y, hex(0xe0473f)),
                    _ => {}
                }
            }
        }
    }
    let mut lights = Vec::new();
    for (x, y) in [(4, 13), (9, 8), (15, 6), (21, 8), (26, 13)] {
        c.rect(x, y, 2, 5, PAINT[0]);
        c.rect(x + 1, y, 1, 5, PAINT[1]);
        c.rect(x, y - 3, 2, 3, GLOW[1]);
        c.put(x, y - 2, GLOW[0]);
        lights.push((x, y - 2, 20));
    }
    // A red bow where it peaks.
    c.rect(12, 12, 3, 3, hex(0xe0473f));
    c.rect(17, 12, 3, 3, hex(0xe0473f));
    c.rect(15, 12, 2, 2, hex(0xa8303a));
    let mut a = finish(c, (16, 47), season);
    a.lights = lights;
    a
}

fn fountain(season: Season, beat: u8) -> DecorArt {
    // In winter it stands frozen.
    let beat = if season == Season::Winter {
        0
    } else {
        i32::from(beat)
    };
    let mut c = Canvas::new(32, 52);
    let water = pool(season);
    // The basin's wall, its rim, and the pool.
    c.oval_a(16, 41, 14, 7, STONE[2], 1.0);
    c.rect(2, 36, 29, 5, STONE[2]);
    c.rect(2, 36, 6, 6, STONE[1]);
    c.oval_a(16, 36, 14, 7, STONE[0], 1.0);
    c.oval_a(16, 36, 12, 5, STONE[3], 1.0);
    c.oval_a(16, 37, 12, 4, water, 1.0);
    for (x, y) in [(6_i32, 37), (9, 39), (22, 38), (25, 36), (19, 40)] {
        // The glints wander out and back.
        let out = (beat - 4).abs() / 2 * (x - 16).signum();
        c.rect(x + out, y, 3, 1, GLINT);
    }
    block(&mut c, 14, 22, 4, 15, &STONE);
    c.oval_a(16, 22, 8, 3, STONE[2], 1.0);
    c.oval_a(16, 20, 8, 3, STONE[0], 1.0);
    c.oval_a(16, 20, 6, 2, water, 1.0);
    // The jet, and the water falling from the bowl on either side.
    c.rect(15, 9, 2, 11, GLINT);
    c.rect(16, 10, 1, 10, water);
    c.oval_a(16, 9, 3, 1, GLINT, 1.0);
    for x in [9, 19] {
        c.rect(x, 23, 4, 13, water);
        c.rect(x + 1, 23, 1, 12, GLINT);
        c.rect(x + 3, 25, 1, 8, GLINT);
        // Gaps in the glints run down with the water.
        for y in (23..35).filter(|y| (y - beat) % 8 == 2) {
            c.rect(x, y, 4, 2, water);
        }
    }
    finish(c, (16, 51), season)
}

fn pavilion(season: Season) -> DecorArt {
    let mut c = Canvas::new(38, 64);
    // A stone floor with a step, posts and rails, and a broad teal roof.
    c.rect(5, 46, 28, 12, STONE[1]);
    c.rect(5, 46, 28, 8, STONE[0]);
    for x in [11, 18, 25] {
        c.rect(x, 46, 1, 8, STONE[1]);
    }
    c.rect(5, 50, 28, 1, STONE[1]);
    c.rect(14, 58, 10, 2, STONE[0]);
    for x in [9, 26] {
        block(&mut c, x, 28, 2, 18, &PAINT);
    }
    c.rect(6, 40, 26, 1, PAINT[0]);
    for x in (7..32).step_by(3) {
        c.rect(x, 41, 1, 6, PAINT[1]);
    }
    for x in [5, 30] {
        block(&mut c, x, 28, 3, 28, &PAINT);
    }
    for (a, b) in [(6, 13), (25, 32)] {
        c.rect(a, 49, b - a, 1, PAINT[0]);
        for x in (a..b).step_by(2) {
            c.rect(x, 50, 1, 5, PAINT[1]);
        }
    }
    c.rect(3, 27, 32, 2, PAINT[1]);
    gable(&mut c, 7, 27, 1, 37, 8, &TEAL);
    c.rect(17, 2, 4, 5, TEAL[2]);
    c.rect(18, 1, 2, 3, BRASS);
    edge(&mut c);
    // Bunting under the eaves, and a lantern in the middle.
    for (i, x) in (6..32).step_by(4).enumerate() {
        let col = [hex(0xf2667a), hex(0xf6c64a), hex(0x8a8ff0)][i % 3];
        c.rect(x, 29, 3, 1, col);
        c.put(x + 1, 30, col);
    }
    c.rect(17, 31, 4, 6, O);
    c.rect(18, 32, 2, 4, GLOW[1]);
    c.rect(18, 32, 1, 3, GLOW[0]);
    let mut a = finish(c, (19, 63), season);
    a.lights.push((18, 33, 44));
    a
}

/// `sails`: the beat they are at, or none yet.
fn windmill(season: Season, sails: Option<u8>) -> DecorArt {
    let mut c = Canvas::new(50, 80);
    for y in 28..74 {
        let h = 8 + (y - 28) * 5 / 44;
        for x in 25 - h..25 + h {
            let k = x - (25 - h);
            let mut col = match k {
                0 | 1 => PAINT[0],
                _ if k >= 2 * h - 3 => hex(0xd9bf92),
                _ => hex(0xf2deb6),
            };
            if y >= 66 {
                let joint = y % 4 == 1 || (x + (y / 4) * 3) % 7 == 0;
                col = STONE[if joint { 2 } else { 0 }];
            }
            c.put(x, y, col);
        }
    }
    // The cap, rounded and shingled.
    for y in 16..28 {
        let up = 27 - y;
        let h = ((144 - up * up) as f32).sqrt() as i32 * 10 / 12;
        for x in 25 - h..25 + h {
            let shade = usize::from((y - 16) % 3 == 2) + usize::from(x > 28);
            c.put(x, y, ROOF[1 + shade]);
        }
    }
    edge(&mut c);
    c.rect(21, 58, 9, 16, O);
    c.rect(22, 59, 7, 15, TEAL[1]);
    c.rect(28, 59, 1, 15, TEAL[2]);
    c.put(27, 67, BRASS);
    c.rect(22, 47, 7, 7, O);
    c.rect(23, 48, 5, 5, GLASS);
    c.rect(25, 48, 1, 5, PAINT[0]);
    c.rect(23, 50, 5, 1, PAINT[0]);
    let mut a = finish(c, (25, 79), season);
    let mut whole = Canvas::new(60, 84);
    whole.draw(&a.canvas, 5, 4);
    if let Some(beat) = sails {
        let mut v = Canvas::new(60, 84);
        // A quarter turn brings the next sail round, so the beats cover that.
        let turn = 0.5 + f32::from(beat) / f32::from(BEATS);
        let (sin, cos) = (turn * std::f32::consts::FRAC_PI_2).sin_cos();
        for (x, y) in (2..59).flat_map(|y| (2..59).map(move |x| (x, y))) {
            let (dx, dy) = ((x - HUB.0) as f32, (y - HUB.1) as f32);
            let (mut u, mut w) = (dx * cos + dy * sin, dy * cos - dx * sin);
            for _ in 0..4 {
                if let Some(col) = sail(u, w) {
                    v.put(x, y, col);
                }
                (u, w) = (w, -u);
            }
        }
        edge(&mut v);
        v.disc(HUB.0, HUB.1, 3, O);
        v.disc(HUB.0, HUB.1, 2, BRASS);
        whole.draw(&v, 0, 0);
    }
    a.canvas = whole;
    a.foot = (30, 83);
    a
}

/// What the windmill's sails turn around.
const HUB: (i32, i32) = (30, 30);

/// A sail lying along `u` from the hub, `w` across it: a spar, with cloth and
/// ribs on one side.
fn sail(u: f32, w: f32) -> Option<Rgb> {
    if (0.0..27.0).contains(&u) && w.abs() < 1.0 {
        return Some(WOOD[2]);
    }
    if !(8.0..26.5).contains(&u) || !(1.0..7.5).contains(&w) {
        return None;
    }
    let rib = (u - 8.0) % 5.8 < 1.2 || w > 6.3;
    Some(match (rib, w < 2.3) {
        (true, _) => WOOD[0],
        (_, true) => PAINT[1],
        _ => PAINT[0],
    })
}

fn clock_tower(season: Season, (hour, minute): (u8, u8)) -> DecorArt {
    let mut c = Canvas::new(36, 80);
    for y in 26..72 {
        for x in 8..28 {
            let row = y / 4;
            let joint = y % 4 == 3 || (x + (row % 2) * 4) % 8 == 7;
            let col = match (joint, x) {
                (true, _) => BRICK[2],
                (_, 8..=9) => BRICK[0],
                (_, 24..) => hex(0xa85c4a),
                _ => BRICK[1],
            };
            c.put(x, y, col);
        }
    }
    // Pale corners, a cornice, and a plinth.
    for y in (27..70).step_by(6) {
        c.rect(8, y, 3, 3, PAINT[1]);
        c.rect(25, y, 3, 3, PAINT[2]);
    }
    block(&mut c, 6, 70, 24, 5, &STONE);
    block(&mut c, 6, 24, 24, 3, &PAINT);
    block(&mut c, 7, 47, 22, 2, &PAINT);
    gable(&mut c, 6, 23, 3, 33, 4, &BLUES);
    c.rect(17, 1, 2, 5, BRASS);
    edge(&mut c);
    // The face.
    c.disc(18, 36, 8, O);
    c.disc(18, 36, 7, BRASS);
    c.disc(18, 36, 6, PAINT[0]);
    for (x, y) in [(18, 31), (18, 41), (13, 36), (23, 36)] {
        c.put(x, y, O);
    }
    let minute = minute / 5 * 5;
    let hand = |turn: f32, long: f32| {
        let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
        (
            18 + (sin * long).round() as i32,
            36 - (cos * long).round() as i32,
        )
    };
    let turn = f32::from(minute) / 60.0;
    line(
        &mut c,
        (18, 36),
        hand((f32::from(hour) + turn) / 12.0, 3.0),
        1,
        O,
    );
    line(&mut c, (18, 36), hand(turn, 5.0), 1, O);
    c.rect(13, 56, 10, 19, O);
    c.rect(14, 58, 8, 17, TEAL[2]);
    c.rect(15, 57, 6, 1, TEAL[2]);
    c.rect(14, 58, 1, 17, TEAL[1]);
    c.rect(18, 58, 1, 17, TEAL[3]);
    c.put(16, 66, BRASS);
    c.put(20, 66, BRASS);
    let mut a = finish(c, (18, 79), season);
    a.lights.push((18, 38, 40));
    a
}

/// A project part way: the marked-out site, then the lower part of it
/// inside its scaffold.
fn under_way(item: Item, season: Season, stage: u8) -> DecorArt {
    const ROPE: Rgb = hex(0xe8d6b4);
    let whole = match item {
        Windmill => windmill(season, None),
        _ => bake(item, Dress::new(season)),
    };
    let (fx, fy) = whole.foot;
    let mut c = Canvas::new(whole.canvas.w, whole.canvas.h);
    let winter = season == Season::Winter;
    c.oval_a(fx, fy - 14, 13, 10, SOIL[0], 1.0);
    for k in 0..60 {
        let x = fx - 12 + (speck(k, 1, 31) % 24) as i32;
        let y = fy - 23 + (speck(k, 2, 31) % 18) as i32;
        if solid(&c, x, y) {
            c.put(x, y, if winter { SNOW } else { SOIL[1] });
        }
    }
    let stake = |c: &mut Canvas, x: i32, y: i32| block(c, x, y - 6, 2, 7, &WOOD);
    let rope = |c: &mut Canvas, y: i32| {
        for x in fx - 12..fx + 12 {
            c.put(x, y - 4 + i32::from((x - fx).abs() < 7), ROPE);
        }
    };
    rope(&mut c, fy - 25);
    for x in [fx - 14, fx + 12] {
        stake(&mut c, x, fy - 25);
        c.rect(x, fy - 28, 1, 20, ROPE);
    }
    if stage == 0 {
        // What it will take: planks, stones, and a sign.
        for (k, y) in [(0, fy - 11), (1, fy - 13)] {
            c.rect(fx - 9 + k, y, 12 - 2 * k, 2, WOOD[0]);
            c.rect(fx - 9 + k, y + 1, 12 - 2 * k, 1, WOOD[1]);
        }
        for (x, y) in [(5, 10), (8, 11), (7, 13)] {
            block(&mut c, fx + x, fy - y, 4, 3, &STONE);
        }
        block(&mut c, fx - 3, fy - 24, 2, 9, &WOOD);
        block(&mut c, fx - 7, fy - 28, 10, 6, &PAINT);
        c.rect(fx - 5, fy - 26, 6, 1, WOOD[2]);
        c.rect(fx - 5, fy - 24, 4, 1, WOOD[2]);
    } else {
        let w = whole.canvas.w;
        let peak = (0..whole.canvas.h)
            .find(|&y| (0..w).any(|x| solid(&whole.canvas, x, y)))
            .unwrap_or(0);
        let share = if stage == 1 { 42 } else { 74 };
        let cut = fy - (fy - peak) * share / 100;
        edge(&mut c);
        c.draw_region(&whole.canvas, 0, cut, w, whole.canvas.h - cut, 0, cut);
        // Two poles and a plank to stand on.
        for x in [fx - 15, fx + 13] {
            block(&mut c, x, cut - 5, 2, fy - cut, &WOOD);
        }
        block(&mut c, fx - 15, cut + 4, 30, 2, &WOOD);
    }
    rope(&mut c, fy - 3);
    for x in [fx - 14, fx + 12] {
        stake(&mut c, x, fy - 3);
    }
    finish(c, whole.foot, season)
}

/// Where the clock tower's face is in its picture: left, top, and size.
pub const FACE: (i32, i32, i32) = (10, 28, 17);

/// The clock tower's face at `time`, to lay over the tower at `FACE`.
pub fn clock_face(season: Season, time: (u8, u8)) -> Canvas {
    let d = Dress {
        time,
        ..Dress::new(season)
    };
    let (x, y, size) = FACE;
    let mut c = Canvas::new(size, size);
    let tower = bake(ClockTower, d).canvas;
    c.draw_region(&tower, x, y, size, size, 0, 0);
    c
}

pub fn bake(item: Item, d: Dress) -> DecorArt {
    if item.project() && d.stage < DONE {
        return under_way(item, d.season, d.stage);
    }
    let season = d.season;
    let bridge = |style| bridges::whole(style, d.turn, d.long.into(), d.stage, season);
    let flight = |style| stairs::whole(style, d.turn, d.stage, season);
    match item {
        DirtPath | GravelPath | StonePath | BrickPath => path(item, d),
        SteppingStones => stepping_stones(season),
        RailFence | PicketFence => fence(item, d),
        Hedge => hedge(d),
        FlowerBed => flower_bed(d),
        Bench => bench(d),
        Lamp => lamp(season),
        Oak | Pine | Birch | FruitTree | BlossomTree => tree(item, d.look),
        Signpost => signpost(season),
        Birdbath => birdbath(season),
        Swing => swing(season),
        PicnicTable => picnic_table(season),
        PaperLanterns => paper_lanterns(season),
        PumpkinStack => pumpkin_stack(season),
        CandleArch => candle_arch(season),
        Fountain => fountain(season, d.beat),
        Pavilion => pavilion(season),
        Windmill => windmill(season, Some(d.beat)),
        ClockTower => clock_tower(season, d.time),
        FruitStall => stall(Wares::Fruit, season),
        FlowerStall => stall(Wares::Flowers, season),
        CraftStall => stall(Wares::Crafts, season),
        BookStand => book_stand(season),
        LogBridge => bridge(Style::Log),
        RopeBridge => bridge(Style::Rope),
        StoneBridge => bridge(Style::Stone),
        BrickBridge => bridge(Style::Brick),
        CoveredBridge => bridge(Style::Covered),
        LogSteps => flight(stairs::Style::Log),
        PlankStairs => flight(stairs::Style::Plank),
        StoneStairs => flight(stairs::Style::Stone),
        BrickStairs => flight(stairs::Style::Brick),
        GardenStairs => flight(stairs::Style::Garden),
    }
}

/// The two pictures of a bridge or stairs: what people walk on with what is
/// behind them, and what is before them.
pub fn halves(item: Item, d: Dress) -> Option<[DecorArt; 2]> {
    if let Some(style) = Style::of(item) {
        return Some(bridges::parts(
            style,
            d.turn,
            d.long.into(),
            d.stage,
            d.season,
        ));
    }
    let style = stairs::Style::of(item)?;
    Some(stairs::parts(style, d.turn, d.stage, d.season))
}

fn book_stand(season: Season) -> DecorArt {
    let a = notes::stand();
    let mut c = Canvas::new(a.w + 2, a.h + 1);
    c.draw(&a, 1, 1);
    let foot = (c.w / 2, c.h - 1);
    finish(c, foot, season)
}

fn stall(w: Wares, season: Season) -> DecorArt {
    finish(gather::stall(w), (25, 53), season)
}

/// Draw `item` around column `mid`, standing on row `base`: three joined
/// pieces of what joins, and several turns of what turns.
pub fn show(c: &mut Canvas, item: Item, season: Season, mid: i32, base: i32) {
    // A card has room for three of the flower bed's four colors.
    let most = if c.w < 60 { 3 } else { u8::MAX };
    let turns = item.turns().min(most);
    let mut stand = |x: i32, turn: u8, joins: u8| {
        let dress = Dress {
            turn,
            joins,
            ..Dress::new(season)
        };
        let a = bake(item, dress);
        c.draw(&a.canvas, x - a.foot.0, base - a.foot.1);
    };
    if item.joins() {
        for (k, joins) in [E, E | W, W].into_iter().enumerate() {
            stand(mid + (k as i32 - 1) * TILE, 0, joins);
        }
        return;
    }
    let (mut x, gap) = match item {
        FlowerBed => (mid - i32::from(turns - 1) * 17 / 2, 17),
        Bench => (mid - 10, 26),
        _ => (mid, 0),
    };
    for turn in 0..turns {
        stand(x, turn, 0);
        x += gap;
    }
}

/// An item as its card in the shop shows it, on a patch of the season's
/// grass: enough of it to see how it looks in use.
pub fn card(item: Item, season: Season) -> Canvas {
    let mut c = Canvas::filled(CARD.0, CARD.1, kit::palette(season).grass[1]);
    if let Some(style) = Style::of(item) {
        // Over a brook from one side of the card to the other.
        let water = kit::palette(season).water;
        c.rect(11, 0, CARD.0 - 22, CARD.1, water[1]);
        for x in [11, CARD.0 - 13] {
            c.rect(x, 0, 2, CARD.1, water[0]);
        }
        let a = bridges::whole(style, 0, 2, DONE, season).canvas;
        let up = if style == Style::Covered { 17 } else { 28 };
        c.draw_a(&a, (CARD.0 - a.w) / 2, -up, 1.0);
        return c;
    }
    if let Some(style) = stairs::Style::of(item) {
        return stairs::card(style, season);
    }
    if item.project() {
        // Too tall for a card: it shows from the top down.
        let a = bake(item, Dress::new(season));
        let w = a.canvas.w;
        let inked = |y: &i32| (0..w).any(|x| solid(&a.canvas, x, *y));
        let top = (0..a.canvas.h).find(inked).unwrap_or(0);
        c.draw(&a.canvas, 26 - a.foot.0, 2 - top);
        return c;
    }
    if item.stall() {
        // Taller than a card by a few rows of boards.
        let a = bake(item, Dress::new(season)).canvas;
        c.draw_region(&a, 0, 0, a.w, 43, 2, 1);
        c.draw_region(&a, 0, 51, a.w, 3, 2, 44);
        return c;
    }
    // The candle arch needs a little more headroom than the rest.
    let base = match item {
        CandleArch => 46,
        _ if item.flat() => 32,
        _ => 44,
    };
    show(&mut c, item, season, 27, base);
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::canvas::delta_e;
    use crate::art::kit::SEASONS;

    /// Everything but bridges and stairs, which are not drawn tile by tile.
    fn all() -> impl Iterator<Item = super::Item> {
        ALWAYS
            .into_iter()
            .chain(LATER)
            .chain(STALLS)
            .chain(SPECIALS)
            .chain(SEASONAL)
            .chain(PROJECTS)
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

    /// The shop file and the pictures say the same about every thing.
    #[test]
    fn everything_for_sale_has_its_picture() {
        use terrarium_core::SimConfig;
        use terrarium_core::catalog::Sale;
        let cfg = SimConfig::embedded().unwrap();
        let things = &cfg.catalog.things;
        let shown: Vec<_> = things.iter().filter_map(|t| Item::of(t.id)).collect();
        let count = |i| shown.iter().filter(|&&x| x == i).count();
        let mut every = all().chain(BRIDGES).chain(STAIRS);
        assert!(every.all(|i| count(i) == 1), "each once");
        assert_eq!(shown.len(), all().count() + BRIDGES.len() + STAIRS.len());
        for t in things {
            let item = Item::of(t.id).unwrap();
            let name: String = format!("{item:?}").to_lowercase();
            assert_eq!(t.key.replace('_', ""), name);
            assert_eq!((t.flat, t.turns), (item.flat(), item.turns()), "{name}");
            for turn in 0..t.turns {
                let (w, h) = item.size(turn);
                assert_eq!(t.size(turn), (w as u32, h as u32), "{name}");
            }
            let list: &[Item] = match t.sale {
                Sale::Always if t.id > 30 => &LATER,
                Sale::Always if t.id > 27 => &STALLS,
                Sale::Always => &ALWAYS,
                Sale::Special => &SPECIALS,
                Sale::Season(_) => &SEASONAL,
                Sale::Project => &PROJECTS,
                Sale::Bridge => &BRIDGES,
                Sale::Stairs => &STAIRS,
            };
            assert!(list.contains(&item), "{name}");
        }
        assert_eq!((Item::of(0), Item::of(42)), (None, None));
    }

    /// Low down, where it would run into its neighbors, a thing keeps to the
    /// tiles it stands on. Leaves, roofs, and sails reach over higher up.
    #[test]
    fn things_keep_to_the_tiles_they_stand_on() {
        for season in SEASONS {
            let tree = |i: &Item| matches!(i, Oak | Pine | Birch | FruitTree | BlossomTree);
            for item in all().filter(|i| !tree(i)) {
                for turn in 0..item.turns() {
                    let a = bake(
                        item,
                        Dress {
                            turn,
                            ..Dress::new(season)
                        },
                    );
                    let half = item.size(turn).0 * 8 + 2;
                    let low = |p: &&(i32, i32)| p.1 > a.foot.1 - 20;
                    for (x, y) in pixels(&a.canvas).iter().filter(low) {
                        let off = x - a.foot.0;
                        assert!(
                            (-half..half).contains(&off),
                            "{item:?} {turn} {season:?} at {x},{y}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn every_card_shows_its_thing_on_the_seasons_grass() {
        for season in SEASONS {
            let grass = kit::palette(season).grass[1];
            let mut seen: Vec<Canvas> = Vec::new();
            for item in all().filter(|i| !i.project()) {
                let c = card(item, season);
                assert_eq!((c.w, c.h), CARD);
                let xy = (0..c.h).flat_map(|y| (0..c.w).map(move |x| (x, y)));
                let drawn = xy.filter(|&(x, y)| c.rgb(x, y) != grass).count();
                assert!(drawn > 100, "{item:?} {season:?}: {drawn}");
                for x in 0..c.w {
                    for y in [0, c.h - 1] {
                        assert_eq!(c.rgb(x, y), grass, "{item:?} is cut off");
                    }
                }
                assert!(!seen.contains(&c), "{item:?} looks like another");
                seen.push(c);
            }
        }
    }

    #[test]
    fn everything_has_its_own_picture_in_every_season_and_turn() {
        assert_eq!(all().count(), 31);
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

    #[test]
    fn nothing_is_cut_off_at_the_edge_of_its_picture() {
        for season in SEASONS {
            for item in all().filter(|i| !i.joins() && !i.flat()) {
                for turn in 0..item.turns() {
                    let d = Dress {
                        turn,
                        ..Dress::new(season)
                    };
                    let c = bake(item, d).canvas;
                    for (x, y) in pixels(&c) {
                        let rim = x == 0 || y == 0 || x == c.w - 1 || y == c.h - 1;
                        assert!(!rim || c.rgb(x, y) == O, "{item:?} cut off at {x},{y}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_hedge_runs_on_without_a_line_between_tiles() {
        for season in SEASONS {
            let d = Dress {
                joins: N | S,
                ..Dress::new(season)
            };
            let c = bake(Hedge, d).canvas;
            let across = (4..12).filter(|&x| solid(&c, x, 0) && c.rgb(x, 0) == O);
            assert_eq!(across.count(), 0, "{season:?}");
            if season == Season::Winter {
                assert!(
                    (4..12).all(|x| c.rgb(x, 0) == SNOW),
                    "a green line in the snow"
                );
            }
        }
    }

    #[test]
    fn paths_of_any_kind_meet_and_unlike_fences_do_not() {
        assert!(DirtPath.meets(BrickPath) && StonePath.meets(GravelPath));
        assert!(Hedge.meets(Hedge) && RailFence.meets(RailFence));
        assert!(!RailFence.meets(PicketFence) && !Hedge.meets(DirtPath));
        assert!(!SteppingStones.meets(StonePath) && !Oak.meets(Oak));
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

    fn at_beat(item: super::Item, beat: u8) -> Canvas {
        let d = Dress {
            beat,
            ..Dress::new(Season::Summer)
        };
        bake(item, d).canvas
    }

    #[test]
    fn sails_turn_and_water_runs_and_nothing_else_moves() {
        for item in all() {
            let frames: Vec<Canvas> = (0..BEATS).map(|b| at_beat(item, b)).collect();
            let same = |a: &Canvas, b: &Canvas| pixels(a) == pixels(b) && a.rgba() == b.rgba();
            let moves = matches!(item, Windmill | Fountain);
            for k in 0..frames.len() {
                let next = &frames[(k + 1) % frames.len()];
                assert_eq!(!same(&frames[k], next), moves, "{item:?} {k}");
                assert_eq!((next.w, next.h), (frames[0].w, frames[0].h));
            }
            if item == Fountain {
                // The stone stays put: only what is wet changes.
                let shape = |c: &Canvas| pixels(c);
                assert!(frames.iter().all(|f| shape(f) == shape(&frames[0])));
            }
        }
        // The sails never leave the picture, and the door stays clear of them.
        for b in 0..BEATS {
            let c = at_beat(Windmill, b);
            assert!(
                pixels(&c)
                    .iter()
                    .all(|&(x, y)| x > 0 && y > 0 && x < c.w - 1)
            );
            let low = |c: &Canvas| -> Vec<(i32, i32)> {
                pixels(c).into_iter().filter(|p| p.1 > c.h - 18).collect()
            };
            assert_eq!(low(&c), low(&at_beat(Windmill, 0)), "{b}");
        }
    }

    /// The tower is drawn once, and its face over it as the time goes by.
    #[test]
    fn only_the_face_of_the_clock_changes_with_the_time() {
        for season in SEASONS {
            let at = |hour, minute| {
                let time = (hour, minute);
                let d = Dress {
                    time,
                    ..Dress::new(season)
                };
                bake(ClockTower, d).canvas
            };
            for (h, m) in [(0, 0), (3, 45), (7, 20), (11, 55)] {
                let mut c = at(10, 10);
                c.draw(&clock_face(season, (h, m)), FACE.0, FACE.1);
                assert!(c.rgba() == at(h, m).rgba(), "{season:?} {h}:{m}");
            }
        }
    }

    #[test]
    fn the_clock_tells_the_time() {
        let at = |hour, minute| {
            let d = Dress {
                time: (hour, minute),
                ..Dress::new(Season::Summer)
            };
            bake(ClockTower, d).canvas.rgba()
        };
        for a in 0..12 {
            for b in 0..a {
                assert!(at(3, a * 5) != at(3, b * 5), "minutes {a} {b}");
                assert!(at(a, 0) != at(b, 0), "hours {a} {b}");
            }
        }
        assert!(at(3, 10) == at(3, 12), "it moves every five minutes");
    }

    /// A card is too small for a whole tower: it shows it from the top down.
    #[test]
    fn a_projects_card_shows_its_top_uncut() {
        for item in PROJECTS {
            for season in SEASONS {
                let c = card(item, season);
                assert_eq!((c.w, c.h), CARD);
                let grass = c.rgb(0, 0);
                let edge = (0..c.h).flat_map(|y| [(0, y), (c.w - 1, y)]);
                let mut edge = edge.chain((0..c.w).map(|x| (x, 0)));
                assert!(
                    edge.all(|(x, y)| c.rgb(x, y) == grass),
                    "{item:?} is cut off"
                );
                let inked = (0..c.w).filter(|&x| c.rgb(x, c.h - 1) != grass).count();
                assert_eq!(inked > 0, item != Fountain, "{item:?}");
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
            // Each stage shows more of the finished picture than the last.
            let whole = at(DONE).canvas;
            let done: Vec<usize> = (0..=DONE)
                .map(|s| {
                    let c = at(s).canvas;
                    let same = |p: &&(i32, i32)| c.get(p.0, p.1) == whole.get(p.0, p.1);
                    pixels(&whole).iter().filter(same).count()
                })
                .collect();
            assert!(
                done.windows(2).all(|t| t[0] * 5 < t[1] * 4),
                "{item:?} {done:?}"
            );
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
