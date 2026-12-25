//! Visitors: people from elsewhere who come over for the day. A traveling
//! cape and something against the sun (or the cold) tells them from the
//! villagers.

use super::book::{self, HEIGHT, Pose, View, WIDTH};
use super::buildings::{BRASS, WOOD};
use super::canvas::{Canvas, Rgb, hex};
use super::kit::O;

const STRAW: [Rgb; 3] = [hex(0xfff0b8), hex(0xf0d080), hex(0xcf9f52)];
const CREAM: [Rgb; 2] = [hex(0xfdf3dc), hex(0xe2d0ae)];

/// The capes and ribbons: lit, then in shade.
pub const COLORS: [[Rgb; 2]; 5] = [
    [hex(0xf0826e), hex(0xc4554e)],
    [hex(0x63bfd0), hex(0x3b8ca4)],
    [hex(0xb98ad0), hex(0x8860a6)],
    [hex(0xf4bd4f), hex(0xcc8a34)],
    [hex(0x6cc3a0), hex(0x3f9479)],
];

/// What a visitor has with them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kit {
    Sunhat,
    Boater,
    Parasol,
    Pinwheel,
    Winter,
}

pub const KITS: [Kit; 5] = [
    Kit::Sunhat,
    Kit::Boater,
    Kit::Parasol,
    Kit::Pinwheel,
    Kit::Winter,
];

/// Somebody from elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guest {
    pub kit: Kit,
    /// Which of `COLORS`.
    pub color: usize,
}

/// 20 wide, over a head that starts 3 to the right and 3 down.
const SUNHAT: [&str; 9] = [
    "....................",
    ".......oooooo.......",
    "......oLLhhhHo......",
    ".....oLLhhhhhHo.....",
    ".....orrrrrrrRo.....",
    "...oohrrrrrrrRHoo...",
    ".ooLLhhhhhhhhhhHHoo.",
    "oLLhhhhhhhhhhhhhHHHo",
    ".oooooooooooooooooo.",
];
const BOATER: [&str; 9] = [
    "....................",
    "....................",
    "....................",
    ".....oooooooooo.....",
    ".....oLLhhhhhHo.....",
    ".....orrrrrrrRo.....",
    "..oooorrrrrrrRoooo..",
    ".oLLLhhhhhhhhhHHHHo.",
    "..oooooooooooooooo..",
];
const KNIT: [&str; 9] = [
    "........oooo........",
    ".......owwwWo.......",
    ".......owwWWo.......",
    ".....oorrrrrRoo.....",
    "....orrrrrrrrrRo....",
    "....orwrrwrrwrRo....",
    "....orrrrrrrrRRo....",
    "...owWwWwWwWwWwWo...",
    "...owWwWwWwWwWwWo...",
];
const CAPE: [&str; 4] = [
    "....orrrryyrrrRo....",
    "...orrrrrwwrrrRRo...",
    "...orrrrwwwwrrRRo...",
    "...oRRRowwwWoRRRo...",
];
const CAPE_BACK: [&str; 4] = [
    "....orrrrrrrrrRo....",
    "...orrrrrrrrrrRRo...",
    "...orrrrRrrrRrRRo...",
    "...oRRRRRRRRRRRRo...",
];
const CAPE_SIDE: [&str; 4] = [
    ".....orrrrrryo......",
    "....orrrrrrrwwo.....",
    "....orrrrrrRwwo.....",
    "....oRRRRRRowWo.....",
];
const BAG: [&str; 5] = [".ooo.", "opppo", "opyPo", "oPPPo", ".ooo."];
/// Two tails of ribbon behind a hat.
const TAILS: [&str; 5] = ["orRo", "orRo", "orRo", "oRoo", ".o.."];
const PARASOL: [&str; 11] = [
    "............o.............",
    "............o.............",
    ".........ooooooo..........",
    "......ooorrwwrrooo........",
    "....oorrrwwwwwrrrRoo......",
    "...orrrrwwwwwwwrrrRRo.....",
    "..orrrrwwwwwwwwwrrrRRo....",
    "..orrrrwwwwwwwwWrrrRRo....",
    "..oRoRRoWWoWWoWWoRRoRo....",
    "...o.oo..oo.oo.oo.oo......",
    "..........................",
];
const WHEEL: [[&str; 7]; 2] = [
    [
        ".oo.oo.", "orrobbo", "orrobbo", ".ooyoo.", "obborro", "obborro", ".oo.oo.",
    ],
    [
        "..ooo..", ".orrro.", "oboroo.", "obbyrro", ".oobobo", ".orbbo.", "..ooo..",
    ],
];

/// The size of every picture of a visitor; the feet are at `FOOT`.
pub const SIZE: (i32, i32) = (42, 32);
pub const FOOT: (i32, i32) = (SIZE.0 / 2, SIZE.1 - 1);

fn grid(c: &mut Canvas, x: i32, y: i32, rows: &[&str], g: Guest) {
    let [lit, dark] = COLORS[g.color % COLORS.len()];
    let [other, _] = COLORS[(g.color + 3) % COLORS.len()];
    for (dy, row) in rows.iter().enumerate() {
        for (dx, ch) in row.chars().enumerate() {
            let p = match ch {
                'o' => O,
                'L' => STRAW[0],
                'h' => STRAW[1],
                'H' => STRAW[2],
                'r' => lit,
                'R' => dark,
                'b' => other,
                'w' => CREAM[0],
                'W' => CREAM[1],
                'y' => BRASS,
                'p' => WOOD[0],
                'P' => WOOD[1],
                _ => continue,
            };
            c.put(x + dx as i32, y + dy as i32, p);
        }
    }
}

/// A visitor with this `face`, seen from `view` and on this `leg`. From the
/// side they face right.
pub fn visitor(g: Guest, face: (&str, u32), view: View, leg: usize) -> Canvas {
    let book = book::embedded_book();
    let look = book.dressed(book.variant(face.0, face.1));
    let mut body = Canvas::new(WIDTH, HEIGHT);
    let pose = Pose {
        leg,
        view,
        ..Pose::default()
    };
    look.draw(&mut body, 0, 0, pose);
    let mut c = Canvas::new(SIZE.0, SIZE.1);
    // The top left of the 20 wide pictures above.
    let (x, y) = (FOOT.0 - 10, SIZE.1 - HEIGHT - 3);
    let (side, back) = (view == View::Side, view == View::Back);
    let bare = matches!(g.kit, Kit::Parasol | Kit::Pinwheel);
    // What is held is in the hand to the right, behind the head.
    match g.kit {
        Kit::Parasol => {
            c.rect(x + 16, 9, 1, 19, O);
            c.rect(x + 17, 9, 1, 19, WOOD[0]);
            c.rect(x + 18, 9, 1, 19, O);
        }
        Kit::Pinwheel => {
            c.rect(x + 18, y + 12, 1, 8, WOOD[2]);
            grid(&mut c, x + 15, y + 6, &WHEEL[leg % 2], g);
        }
        _ => {}
    }
    // Under a hat only what is below its brim shows.
    let cut = if bare { 0 } else { 5 };
    c.draw_region(&body, 0, cut, WIDTH, HEIGHT - cut, x + 3, y + 3 + cut);
    let cape = match view {
        View::Front => &CAPE,
        View::Back => &CAPE_BACK,
        View::Side => &CAPE_SIDE,
    };
    grid(&mut c, x, y + 16, cape, g);
    if g.kit != Kit::Pinwheel {
        let at = match view {
            View::Front => 2,
            View::Back => 13,
            View::Side => 5,
        };
        grid(&mut c, x + at, y + 16, &BAG, g);
    }
    let hat = match g.kit {
        Kit::Sunhat => &SUNHAT,
        Kit::Boater => &BOATER,
        Kit::Winter => &KNIT,
        Kit::Parasol => {
            grid(&mut c, x + 5, 0, &PARASOL, g);
            return c;
        }
        Kit::Pinwheel => return c,
    };
    if g.kit == Kit::Sunhat && (side || back) {
        grid(&mut c, x + if back { 8 } else { 1 }, y + 8, &TAILS, g);
    }
    grid(&mut c, x, y, hat, g);
    c
}

/// A small straw hat: how many visitors there are, or would be.
pub fn hat_icon() -> Canvas {
    let mut c = Canvas::new(14, 9);
    let rows = [
        "....oooooo....",
        "...oLLhhhHo...",
        "...oLhhhhHo...",
        "...orrrrrRo...",
        ".ooorrrrrRooo.",
        "oLLhhhhhhhHHHo",
        "oLhhhhhhhhHHHo",
        ".oooooooooooo.",
    ];
    grid(
        &mut c,
        0,
        0,
        &rows,
        Guest {
            kit: Kit::Sunhat,
            color: 0,
        },
    );
    c
}

#[cfg(test)]
mod tests {
    use super::super::book::VIEWS;
    use super::*;

    #[test]
    fn hand_drawn_pieces_have_even_rows() {
        let all: [&[&str]; 10] = [
            &SUNHAT, &BOATER, &KNIT, &CAPE, &CAPE_BACK, &CAPE_SIDE, &BAG, &PARASOL, &WHEEL[0],
            &WHEEL[1],
        ];
        for rows in all {
            assert!(rows.iter().all(|r| r.len() == rows[0].len()), "{rows:?}");
        }
    }

    #[test]
    fn nothing_they_hold_is_cut_off() {
        for kit in KITS {
            for view in VIEWS {
                let c = visitor(Guest { kit, color: 0 }, ("dreamy", 21), view, 0);
                let edge = |x: i32| (0..c.h).any(|y| c.get(x, y).is_some_and(|p| p[3] > 0));
                assert!(!edge(0) && !edge(c.w - 1), "{kit:?} from the {view:?}");
            }
        }
    }

    #[test]
    fn a_visitor_stands_on_their_feet_and_looks_like_nobody_from_here() {
        for kit in KITS {
            for view in VIEWS {
                let g = Guest { kit, color: 1 };
                let c = visitor(g, ("cheery", 1), view, 0);
                assert_eq!((c.w, c.h), SIZE);
                let low = (0..c.w).any(|x| c.get(x, c.h - 1).is_some_and(|p| p[3] > 0));
                assert!(low, "{kit:?} from the {view:?} floats");
                let has = |p: Rgb| (0..c.w * c.h).any(|i| c.rgb(i % c.w, i / c.w) == p);
                assert!(has(COLORS[1][0]), "{kit:?} from the {view:?} has a cape");
            }
        }
    }
}
