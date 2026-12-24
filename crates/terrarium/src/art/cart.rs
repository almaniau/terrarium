//! The trader's cart: a painted cart behind a donkey, the crates on it, the
//! trader who leads it, and what villagers carry over to fill a crate.

use terrarium_core::villager::Good;

use super::book::{self, HEIGHT, Pose, View, WIDTH};
use super::buildings::{BRASS, STONE, WOOD, line, outline};
use super::canvas::{Canvas, Rgb, hex};
use super::kit::O;

const TEAL: [Rgb; 3] = [hex(0x6fc0b4), hex(0x4a9c94), hex(0x33736f)];
const RED: [Rgb; 3] = [hex(0xe87a62), hex(0xc4524a), hex(0x93393f)];
const CREAM: [Rgb; 2] = [hex(0xfdf3dc), hex(0xe2d0ae)];
const COAT: [Rgb; 3] = [hex(0xb7a79c), hex(0x968478), hex(0x75655e)];
const LOG: [Rgb; 2] = [hex(0xecc994), hex(0xc99a64)];
const BERRY: [Rgb; 3] = [hex(0xf2667a), hex(0xd8344e), hex(0x9a2440)];
const LEAF: Rgb = hex(0x6fae58);
const GLOW: [Rgb; 2] = [hex(0xfff0b4), hex(0xffcf6a)];

pub const GOODS: [Good; 3] = [Good::Food, Good::Wood, Good::Stone];
/// How far up a crate is filled: 0 is empty.
pub const FULL: u8 = 3;

fn grid(c: &mut Canvas, x: i32, y: i32, rows: &[&str], color: impl Fn(char) -> Option<Rgb>) {
    for (dy, row) in rows.iter().enumerate() {
        for (dx, ch) in row.chars().enumerate() {
            if let Some(p) = color(ch) {
                c.put(x + dx as i32, y + dy as i32, p);
            }
        }
    }
}

/// A heap of `good` in a crate `w` wide, standing on row `y`.
fn heap(c: &mut Canvas, good: Good, x: i32, y: i32, w: i32, level: u8) {
    let rows = i32::from(level.min(FULL));
    for row in 0..rows {
        let inset = row * 2 - 1;
        let y = y - 4 - row * 3;
        match good {
            Good::Food => {
                for i in 0..(w - 2 * inset) / 4 {
                    let x = x + inset + i * 4;
                    c.rect(x, y, 4, 4, BERRY[1]);
                    c.put(x + 1, y + 1, BERRY[0]);
                    c.rect(x + 3, y, 1, 4, BERRY[2]);
                    c.rect(x, y + 3, 4, 1, BERRY[2]);
                    if (i + row) % 2 == 0 {
                        c.rect(x + 1, y - 1, 2, 1, LEAF);
                    }
                }
            }
            Good::Wood => {
                for i in 0..(w - 2 * inset) / 5 {
                    let x = x + inset + 1 + i * 5;
                    c.rect(x, y, 5, 4, WOOD[2]);
                    c.rect(x, y, 4, 4, LOG[0]);
                    c.rect(x + 1, y + 1, 2, 2, LOG[1]);
                }
            }
            Good::Stone => {
                for i in 0..(w - 2 * inset) / 5 {
                    let x = x + inset + i * 5 + row % 2;
                    c.rect(x, y, 5, 4, STONE[1]);
                    c.rect(x, y, 4, 1, STONE[0]);
                    c.rect(x + 4, y + 1, 1, 3, STONE[2]);
                    c.rect(x, y + 3, 5, 1, STONE[2]);
                }
            }
        }
    }
}

/// A crate of slats, 18 wide, with `good` in it up to `level`.
pub fn crate_of(good: Good, level: u8) -> Canvas {
    let mut c = Canvas::new(18, 24);
    if level > 0 {
        heap(&mut c, good, 2, 16, 14, level);
    } else {
        // Straw, so an empty crate is not a hole.
        c.rect(2, 13, 14, 2, hex(0xd9b25e));
        c.rect(3, 12, 3, 1, hex(0xf2cf6c));
        c.rect(9, 12, 4, 1, hex(0xf2cf6c));
    }
    c.rect(1, 14, 16, 9, WOOD[1]);
    for y in [14, 19] {
        c.rect(1, y, 16, 3, WOOD[0]);
        c.rect(1, y + 3, 16, 1, WOOD[2]);
    }
    for x in [1, 15] {
        c.rect(x, 14, 2, 9, WOOD[1]);
        c.put(x, 15, WOOD[2]);
        c.put(x, 20, WOOD[2]);
    }
    outline(&mut c);
    c
}

fn wheel(c: &mut Canvas, x: i32, y: i32, r: i32, turn: f32) {
    c.disc(x, y, r, O);
    c.disc(x, y, r - 1, RED[1]);
    c.disc(x, y, r - 3, hex(0x4a3540));
    for i in 0..4 {
        let a = turn + i as f32 * std::f32::consts::FRAC_PI_4;
        let (dx, dy) = (a.cos() * (r - 2) as f32, a.sin() * (r - 2) as f32);
        let end = |k: f32| (x + (dx * k).round() as i32, y + (dy * k).round() as i32);
        line(c, end(-1.0), end(1.0), 1, RED[0]);
    }
    c.disc(x, y, 2, O);
    c.disc(x, y, 1, BRASS);
    // Lit from the top left.
    for (dx, dy) in [(-5, -6), (-6, -5), (-4, -7), (-7, -4)] {
        if dx * dx + dy * dy <= (r - 1) * (r - 1) {
            c.put(x + dx, y + dy, RED[0]);
        }
    }
}

/// How wide and tall the cart's picture is, and the middle of its wheels'
/// lowest row.
pub const CART: (i32, i32) = (78, 50);

/// The cart by itself, facing right, its shafts reaching out to the donkey.
/// `crates` are what stands on it, each with how full it is.
pub fn cart(crates: &[(Good, u8)], turn: f32, lit: bool) -> Canvas {
    let mut c = Canvas::new(CART.0, CART.1);
    // The shaft, and the far rail.
    line(&mut c, (54, 34), (76, 31), 2, WOOD[1]);
    line(&mut c, (54, 34), (76, 31), 1, WOOD[0]);
    // The lantern's post at the back.
    c.rect(4, 8, 2, 26, WOOD[1]);
    c.rect(4, 8, 1, 26, WOOD[0]);
    c.rect(1, 7, 6, 2, WOOD[1]);
    // The body: painted boards that curve up at both ends.
    for x in 3..58 {
        let lift = match x {
            3..=5 | 55..=57 => 3,
            6..=9 | 51..=54 => 1,
            _ => 0,
        };
        c.rect(x, 28 - lift, 1, 2, BRASS);
        c.rect(x, 30 - lift, 1, 7, TEAL[1]);
        c.rect(x, 30 - lift, 1, 1, TEAL[0]);
        c.rect(x, 36 - lift, 1, 2, TEAL[2]);
    }
    // Painted diamonds along it.
    for x in [6, 30, 55] {
        for (dy, half) in [(0, 0), (1, 1), (2, 2), (3, 1), (4, 0)] {
            c.rect(x - half, 31 + dy, 2 * half + 1, 1, CREAM[0]);
        }
        c.put(x, 33, RED[1]);
    }
    outline(&mut c);
    // Pots and a rolled blanket hang where nothing is in their way.
    c.rect(1, 9, 1, 2, O);
    c.rect(-1, 11, 5, 8, O);
    c.rect(0, 11, 3, 1, WOOD[2]);
    let light = if lit {
        GLOW
    } else {
        [hex(0xd8f2fa), hex(0x8fd0e8)]
    };
    c.rect(0, 12, 3, 6, light[0]);
    c.rect(2, 12, 1, 6, light[1]);
    // The crates, behind the painted side.
    let mut load = Canvas::new(c.w, c.h);
    for (i, &(good, level)) in crates.iter().enumerate() {
        load.draw(&crate_of(good, level), 6 + i as i32 * 16, 7);
    }
    let front = c.clone();
    c.draw(&load, 0, 0);
    c.draw_region(&front, 0, 27, c.w, c.h - 27, 0, 27);
    wheel(&mut c, 16, 39, 10, turn);
    wheel(&mut c, 45, 39, 10, turn + 0.3);
    c
}

/// Where the lantern hangs in the cart's picture.
pub const LANTERN: (i32, i32) = (1, 15);

fn coat(ch: char) -> Option<Rgb> {
    Some(match ch {
        'o' => O,
        'a' => COAT[0],
        'b' => COAT[1],
        'c' => COAT[2],
        'w' => CREAM[0],
        'W' => CREAM[1],
        'm' => hex(0x5a4a50),
        'p' => hex(0xe3a9a0),
        'r' => RED[1],
        'R' => RED[0],
        'y' => BRASS,
        'e' => hex(0x3b2a35),
        _ => return None,
    })
}

const DONKEY: [&str; 17] = [
    "......................oo..oo....",
    ".....................oapooapo...",
    ".....................oapoapo....",
    "......................oaoaao....",
    "....................mmoaaaaao...",
    "...................mmaaaaaeaao..",
    "..................mmaaaaaaeabWo.",
    "...oooooooooooo..omaaaarraabWWWo",
    ".ooaaaaaaRRRRaaooaaaaaobrabWWeWo",
    "omoaaaaaarRRraaaaaaaabo.orwWWWo.",
    "omobaaaaarrrraaaaaaabo...oooooo.",
    "om.obaaaayyyyaaaaaabo...........",
    "om.obbaaarrrraaaaaabo...........",
    "omoobbbbbbbbbbbbbbbbo...........",
    ".o.obbbbbbbbbbbbbbbbo...........",
    "...obbbcoooooooobbbco...........",
    "...obbcoo......obbbco...........",
];
const LEGS: [[&str; 6]; 3] = [
    [
        "...obbcoo......obbcoo...........",
        "...obbcbo......obbcbo...........",
        "...obbobo......obbobo...........",
        "...obbobo......obbobo...........",
        "...ommomo......ommomo...........",
        "...oooooo......oooooo...........",
    ],
    [
        "...obbocbo.....obbocbo..........",
        "..obbo.obo....obbo.obo..........",
        "..obbo..obo...obbo..obo.........",
        ".obbo...obo..obbo...obo.........",
        ".ommo...omo..ommo...omo.........",
        ".oooo...ooo..oooo...ooo.........",
    ],
    [
        "...obbcoo......obbcoo...........",
        "....obbco.......obbco...........",
        "....obbbo.......obbbo...........",
        "....ocbbo.......ocbbo...........",
        "....ommmo.......ommmo...........",
        "....ooooo.......ooooo...........",
    ],
];

/// The donkey, facing right: 0 standing, 1 and 2 walking.
pub fn donkey(step: usize) -> Canvas {
    let mut c = Canvas::new(32, 23);
    grid(&mut c, 0, 0, &DONKEY, coat);
    grid(&mut c, 0, 17, &LEGS[step % 3], coat);
    c
}

/// The cart and the donkey before it: `foot` is the middle of its lowest row.
pub fn team(crates: &[(Good, u8)], step: usize, lit: bool) -> (Canvas, (i32, i32)) {
    team_as(crates, step, step as f32 * 0.4, lit)
}

fn team_as(crates: &[(Good, u8)], step: usize, turn: f32, lit: bool) -> (Canvas, (i32, i32)) {
    let mut c = Canvas::new(TEAM.0.0, TEAM.0.1);
    c.draw(&donkey(step), 66, CART.1 - 23);
    c.draw(&cart(crates, turn, lit), 0, 0);
    // The harness over the donkey's back.
    line(&mut c, (72, 32), (78, 34), 1, WOOD[2]);
    (c, TEAM.1)
}

/// The whole team's size, and its foot.
pub const TEAM: ((i32, i32), (i32, i32)) = ((CART.0 + 24, CART.1), (51, CART.1 - 1));

/// The team on its way: 8 pictures, in which the donkey takes four steps and
/// the wheels turn from one spoke to the next.
pub fn rolling(crates: &[(Good, u8)], step: u8, lit: bool) -> (Canvas, (i32, i32)) {
    let legs = [0, 1, 1, 0, 0, 2, 2, 0][usize::from(step % 8)];
    let turn = f32::from(step % 8) / 8.0 * std::f32::consts::FRAC_PI_4;
    team_as(crates, legs, turn, lit)
}

/// The trader's hat, coat, and pack, over somebody's face.
fn dress(ch: char) -> Option<Rgb> {
    Some(match ch {
        'o' => O,
        'h' => hex(0x9c7a4e),
        'H' => hex(0x77583a),
        'l' => hex(0xc4a06a),
        'y' => BRASS,
        'Y' => hex(0xffe9a0),
        'f' => RED[0],
        'F' => RED[1],
        'c' => hex(0x5f7fb4),
        'C' => hex(0x44608f),
        'p' => WOOD[0],
        'P' => WOOD[1],
        't' => TEAL[1],
        'T' => TEAL[2],
        'w' => CREAM[0],
        _ => return None,
    })
}

/// 20 wide: a brim reaches out over the ears.
const HAT: [&str; 9] = [
    "....................",
    "....................",
    ".......oooooo.......",
    ".....oollhhhhoo.....",
    "....ollhhhhhhHHo....",
    "....olhhhhhhhHHo....",
    "..ooottttyttttTooo..",
    ".olllhhhhhhhhhHHHHo.",
    "..oooooooooooooooo..",
];
const HAT_SIDE: [&str; 9] = [
    "....................",
    "....................",
    ".......oooooo.......",
    ".....oollhhhhoo.....",
    "....ollhhhhhhHHo....",
    "....olhhhhhhhHHo....",
    "..ooottttyttttTooo..",
    ".olllhhhhhhhhhHHHHo.",
    "..oooooooooooooooo..",
];
/// The coat from the front: a scarf, and a strap over the shoulder.
const FRONT: [&str; 4] = [
    "....owwwwwwwwCo.....",
    "....occwwcccpCCo....",
    "....occccyccpCCo....",
    "....oPcccyccpCPo....",
];
const PACK_BACK: [&str; 10] = [
    ".....oooooooooo.....",
    "....otttttttttTo....",
    "....otttttttttTo....",
    "....oooooooooooo....",
    "....oppppyyppPPo....",
    "....opppppppPPPo....",
    "....opooooooooPo....",
    "....opppppppPPPo....",
    "....oPPPPPPPPPPo....",
    ".....oooooooooo.....",
];
const PACK_SIDE: [&str; 9] = [
    ".oooo...", "ottTTo..", "ottTTo..", "oooooo..", "opppPo..", "opyyPo..", "opppPo..", "oPPPPo..",
    ".oooo...",
];

/// The trader. The feet are on the lowest row, in the middle.
pub fn trader(view: View, leg: usize) -> Canvas {
    let book = book::embedded_book();
    let look = book.dressed(book.variant("gruff", 4));
    let mut c = Canvas::new(20, HEIGHT + 3);
    let mut body = Canvas::new(WIDTH, HEIGHT);
    let pose = Pose {
        leg,
        view,
        ..Pose::default()
    };
    look.draw(&mut body, 0, 0, pose);
    if view == View::Side {
        grid(&mut c, 0, 11, &PACK_SIDE, dress);
    }
    c.draw_region(&body, 0, 5, WIDTH, HEIGHT - 5, 3, 8);
    let coat: [&str; 4] = match view {
        View::Front => FRONT,
        View::Back => ["....occcccccccCo...."; 4],
        View::Side => [
            ".....owwwwwwCo......",
            ".....occpccCCo......",
            ".....occcpcCCo......",
            ".....occcccCCo......",
        ],
    };
    grid(&mut c, 0, 16, &coat, dress);
    if view == View::Back {
        grid(&mut c, 0, 10, &PACK_BACK, dress);
    }
    let hat = if view == View::Side { &HAT_SIDE } else { &HAT };
    grid(&mut c, 0, 0, hat, dress);
    c
}

/// What somebody carries over, in both hands.
pub fn load(good: Good) -> Canvas {
    let mut c = Canvas::new(14, 10);
    match good {
        Good::Wood => {
            for (x, y) in [(1, 5), (1, 1)] {
                c.rect(x, y, 12, 4, WOOD[1]);
                c.rect(x, y, 12, 1, WOOD[0]);
                c.rect(x, y + 3, 12, 1, WOOD[2]);
                c.rect(x, y, 3, 4, LOG[0]);
                c.rect(x + 1, y + 1, 1, 2, LOG[1]);
            }
        }
        Good::Stone => {
            c.rect(2, 2, 10, 7, STONE[1]);
            c.rect(4, 1, 6, 1, STONE[0]);
            c.rect(3, 2, 5, 2, STONE[0]);
            c.rect(9, 5, 3, 4, STONE[2]);
            c.rect(3, 7, 9, 2, STONE[2]);
        }
        Good::Food => {
            for (i, x) in [2, 5, 8].into_iter().enumerate() {
                c.rect(x, 2 - i as i32 % 2, 4, 4, BERRY[1]);
                c.put(x + 1, 3 - i as i32 % 2, BERRY[0]);
                c.put(x + 3, 4, BERRY[2]);
            }
            c.rect(1, 5, 12, 4, WOOD[0]);
            for x in (2..12).step_by(2) {
                c.rect(x, 6, 1, 3, WOOD[1]);
            }
        }
    }
    outline(&mut c);
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::book::VIEWS;

    #[test]
    fn hand_drawn_pieces_have_even_rows() {
        let legs = LEGS.iter().map(|l| &l[..]);
        let all = [
            &DONKEY[..],
            &HAT[..],
            &HAT_SIDE[..],
            &FRONT[..],
            &PACK_BACK[..],
            &PACK_SIDE[..],
        ];
        for rows in all.into_iter().chain(legs) {
            assert!(rows.iter().all(|r| r.len() == rows[0].len()), "{rows:?}");
        }
    }

    #[test]
    fn a_crate_fills_up_and_each_good_is_told_apart() {
        for good in GOODS {
            let all: Vec<Canvas> = (0..=FULL).map(|n| crate_of(good, n)).collect();
            assert!(
                all.windows(2).all(|w| w[0].rgba() != w[1].rgba()),
                "{good:?}"
            );
        }
        let full = GOODS.map(|g| crate_of(g, FULL).rgba());
        assert!(full[0] != full[1] && full[1] != full[2] && full[0] != full[2]);
        let carried = GOODS.map(|g| load(g).rgba());
        assert!(carried[0] != carried[1] && carried[1] != carried[2]);
    }

    #[test]
    fn the_donkey_walks_the_wheels_turn_and_the_lantern_glows() {
        assert!(donkey(0).rgba() != donkey(1).rgba() && donkey(1).rgba() != donkey(2).rgba());
        assert_ne!(cart(&[], 0.0, false).rgba(), cart(&[], 0.4, false).rgba());
        assert_ne!(cart(&[], 0.0, false).rgba(), cart(&[], 0.0, true).rgba());
    }

    #[test]
    fn the_trader_is_drawn_from_every_side() {
        let all = VIEWS.map(|v| trader(v, 0).rgba());
        assert!(all[0] != all[1] && all[1] != all[2] && all[0] != all[2]);
    }
}
