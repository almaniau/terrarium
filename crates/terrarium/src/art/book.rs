//! The villager look book: hand-placed sprites from `data/art/looks.ron`.

use std::collections::HashMap;

use serde::Deserialize;

use super::canvas::{Canvas, Rgb};
use super::sprite::Grid;

pub const LOOKS_RON: &str = include_str!("../../../../data/art/looks.ron");

/// Every villager sprite is this wide.
pub const WIDTH: i32 = 14;
pub const TOP_ROWS: usize = 6;
pub const FACE_ROWS: usize = 7;
pub const HEAD_ROWS: i32 = 13;
pub const BODY_ROWS: i32 = 4;
pub const LEG_ROWS: i32 = 2;
/// A standing villager, head to feet.
pub const HEIGHT: i32 = HEAD_ROWS + BODY_ROWS + LEG_ROWS;

#[derive(Deserialize)]
struct BookFile {
    colors: HashMap<char, String>,
    faces: HashMap<String, FaceFile>,
    body: Vec<String>,
    legs: Vec<Vec<String>>,
    villagers: Vec<VillagerFile>,
}

#[derive(Deserialize)]
struct FaceFile {
    open: Vec<String>,
    blink: Vec<String>,
}

#[derive(Deserialize)]
struct VillagerFile {
    name: String,
    personality: String,
    top: Vec<String>,
    face: String,
    #[serde(default)]
    body: Option<Vec<String>>,
    colors: HashMap<char, String>,
}

/// How a villager is posed this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// Walk frame: 0 standing, 1 and 2 strides.
    pub leg: usize,
    pub blink: bool,
    /// Rows the head sinks on an out-breath (0 or 1).
    pub breath: i32,
    /// Sitting: the legs are hidden by whatever they sit on.
    pub seated: bool,
}

/// One villager's sprites and colors, checked and ready to draw.
#[derive(Clone, Debug)]
pub struct Look {
    pub name: String,
    pub personality: String,
    head_open: Grid,
    head_blink: Grid,
    body: Grid,
    legs: Vec<Grid>,
    pal: HashMap<char, Rgb>,
}

impl Look {
    pub fn color(&self, ch: char) -> Option<Rgb> {
        let _ = ch;
        todo!()
    }

    pub fn head(&self, blink: bool) -> &Grid {
        if blink {
            &self.head_blink
        } else {
            &self.head_open
        }
    }

    pub fn body(&self) -> &Grid {
        &self.body
    }

    pub fn legs(&self) -> &[Grid] {
        &self.legs
    }

    /// Every color this look uses.
    pub fn colors(&self) -> Vec<Rgb> {
        todo!()
    }

    /// Draws the villager with the top-left of the head at (x, y).
    pub fn draw(&self, c: &mut Canvas, x: i32, y: i32, pose: Pose) {
        let _ = (c, x, y, pose);
        todo!()
    }

    /// Where a standing villager has pixels, for comparing silhouettes.
    pub fn silhouette(&self) -> Vec<bool> {
        todo!()
    }
}

/// Reads and checks a look book.
pub fn load(text: &str) -> Result<Vec<Look>, String> {
    let _ = text;
    todo!()
}

/// The built-in look book (checked by the tests below).
pub fn embedded() -> Vec<Look> {
    load(LOOKS_RON).expect("data/art/looks.ron is checked by the tests")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::canvas::luma;

    #[test]
    fn the_book_has_its_three_villagers() {
        let names: Vec<String> = embedded().into_iter().map(|l| l.name).collect();
        assert_eq!(names, ["Pip", "Rook", "Mabel"]);
    }

    #[test]
    fn every_sprite_has_the_standard_shape() {
        for l in embedded() {
            for blink in [false, true] {
                assert_eq!((l.head(blink).w(), l.head(blink).h()), (WIDTH, HEAD_ROWS));
            }
            assert_eq!((l.body().w(), l.body().h()), (WIDTH, BODY_ROWS));
            assert_eq!(l.legs().len(), 3);
            for g in l.legs() {
                assert_eq!((g.w(), g.h()), (WIDTH, LEG_ROWS));
            }
        }
    }

    #[test]
    fn a_character_without_a_color_is_reported() {
        let bad = LOOKS_RON.replacen("ohsewssssewsHo", "ohsewssssewsZo", 1);
        let err = load(&bad).unwrap_err();
        assert!(err.contains('Z'), "{err}");
    }

    #[test]
    fn a_ragged_row_is_reported() {
        let bad = LOOKS_RON.replacen("\"...oooooooo...\"", "\"...ooooooo...\"", 1);
        let err = load(&bad).unwrap_err();
        assert!(err.contains("wide"), "{err}");
    }

    #[test]
    fn an_unknown_face_is_reported() {
        let bad = LOOKS_RON.replacen("face: \"glasses\"", "face: \"monocle\"", 1);
        assert!(load(&bad).unwrap_err().contains("monocle"));
    }

    #[test]
    fn silhouettes_are_distinct() {
        let looks = embedded();
        for i in 0..looks.len() {
            for j in i + 1..looks.len() {
                let (a, b) = (looks[i].silhouette(), looks[j].silhouette());
                let diff = a.iter().zip(&b).filter(|(x, y)| x != y).count();
                assert!(
                    diff >= 6,
                    "{} and {} differ in only {diff} pixels",
                    looks[i].name,
                    looks[j].name
                );
            }
        }
    }

    #[test]
    fn outlines_are_warm_not_black_or_gray() {
        for l in embedded() {
            for c in l.colors() {
                assert_ne!(c, [0, 0, 0], "{} uses pure black", l.name);
            }
            let o = l.color('o').unwrap();
            let chroma = o.iter().max().unwrap() - o.iter().min().unwrap();
            assert!(chroma >= 8, "outline must carry a hue");
            assert!(luma(o) < 70.0, "outline must stay dark");
        }
    }

    #[test]
    fn blinking_only_touches_the_eyes() {
        for l in embedded() {
            let (a, b) = (l.head(false), l.head(true));
            let mut ca = Canvas::new(WIDTH, HEAD_ROWS);
            let mut cb = Canvas::new(WIDTH, HEAD_ROWS);
            a.draw(&mut ca, 0, 0, &|ch| l.color(ch));
            b.draw(&mut cb, 0, 0, &|ch| l.color(ch));
            let changed: Vec<i32> = (0..HEAD_ROWS)
                .filter(|&y| (0..WIDTH).any(|x| ca.get(x, y) != cb.get(x, y)))
                .collect();
            assert!(!changed.is_empty(), "{} never blinks", l.name);
            assert!(
                changed.iter().all(|y| (8..=9).contains(y)),
                "{} blink touches rows {changed:?}",
                l.name
            );
        }
    }

    #[test]
    fn seated_villagers_hide_their_legs() {
        let l = &embedded()[0];
        let mut c = Canvas::new(WIDTH, HEIGHT);
        l.draw(
            &mut c,
            0,
            0,
            Pose {
                seated: true,
                ..Pose::default()
            },
        );
        let legs = (HEAD_ROWS + BODY_ROWS..HEIGHT)
            .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
            .filter(|&(x, y)| c.get(x, y).unwrap()[3] > 0)
            .count();
        assert_eq!(legs, 0);
        let mut s = Canvas::new(WIDTH, HEIGHT);
        l.draw(&mut s, 0, 0, Pose::default());
        assert!(s.get(4, HEIGHT - 2).unwrap()[3] > 0, "standing shows legs");
    }

    #[test]
    fn a_breath_lowers_the_head_one_row() {
        let l = &embedded()[0];
        let mut a = Canvas::new(WIDTH, HEIGHT);
        let mut b = Canvas::new(WIDTH, HEIGHT);
        l.draw(&mut a, 0, 0, Pose::default());
        l.draw(
            &mut b,
            0,
            0,
            Pose {
                breath: 1,
                ..Pose::default()
            },
        );
        assert_eq!(a.get(6, 0), b.get(6, 1));
        assert_eq!(b.get(6, 0).unwrap()[3], 0);
    }
}
