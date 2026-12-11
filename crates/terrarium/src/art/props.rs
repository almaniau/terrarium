//! Hand-held props (tools, a basket, a book, a snack, a cane) and emote
//! bubbles, hand-placed in `data/art/props.ron`.

use std::collections::HashMap;

use serde::Deserialize;

use super::acts::{EMOTES, Emote, PROPS, Prop};
use super::canvas::{Rgb, parse_hex};
use super::sprite::Grid;

pub const PROPS_RON: &str = include_str!("../../../../data/art/props.ron");

/// Where emote bubbles sit, relative to the top-left of a villager sprite.
pub const EMOTE_AT: (i32, i32) = (9, -9);

#[derive(Deserialize)]
struct PropsFile {
    colors: HashMap<char, String>,
    props: HashMap<String, Vec<FrameFile>>,
    emotes: HashMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct FrameFile {
    at: (i32, i32),
    rows: Vec<String>,
}

/// One frame of a prop: its grid and where its top-left sits relative to
/// the top-left of the villager sprite.
#[derive(Clone, Debug)]
pub struct PropFrame {
    pub at: (i32, i32),
    pub grid: Grid,
}

pub struct Props {
    props: HashMap<Prop, Vec<PropFrame>>,
    emotes: HashMap<Emote, Grid>,
    pal: HashMap<char, Rgb>,
}

impl Props {
    pub fn frames(&self, p: Prop) -> &[PropFrame] {
        let _ = (p, &self.props);
        todo!()
    }

    pub fn emote(&self, e: Emote) -> &Grid {
        let _ = (e, &self.emotes);
        todo!()
    }

    pub fn color(&self, ch: char) -> Option<Rgb> {
        let _ = (ch, &self.pal);
        todo!()
    }
}

pub fn prop_name(p: Prop) -> &'static str {
    let _ = p;
    todo!()
}

pub fn emote_name(e: Emote) -> &'static str {
    let _ = e;
    todo!()
}

/// Reads and checks the props file.
pub fn load(text: &str) -> Result<Props, String> {
    let _ = (text, parse_hex, PROPS, EMOTES);
    let _: Option<PropsFile> = None;
    let _: Option<FrameFile> = None;
    todo!()
}

pub fn embedded() -> Props {
    load(PROPS_RON).expect("data/art/props.ron is checked by the tests")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_prop_and_emote_is_drawn() {
        let p = embedded();
        for prop in PROPS {
            assert!(!p.frames(prop).is_empty(), "{prop:?}");
        }
        for tool in [Prop::Axe, Prop::Pick, Prop::Hammer, Prop::Food] {
            assert_eq!(p.frames(tool).len(), 2, "{tool:?} needs two frames");
        }
        let (w, h) = (p.emote(Emote::Heart).w(), p.emote(Emote::Heart).h());
        for e in EMOTES {
            assert_eq!((p.emote(e).w(), p.emote(e).h()), (w, h), "{e:?}");
        }
    }

    #[test]
    fn props_stay_near_the_villager() {
        let p = embedded();
        for prop in PROPS {
            for f in p.frames(prop) {
                let (x, y) = f.at;
                assert!((-4..=18).contains(&x) && x + f.grid.w() <= 22, "{prop:?} x");
                assert!((-2..=19).contains(&y) && y + f.grid.h() <= 20, "{prop:?} y");
            }
        }
    }

    #[test]
    fn every_pixel_has_a_color_and_none_is_black() {
        let p = embedded();
        for prop in PROPS {
            for f in p.frames(prop) {
                f.grid.check(&|ch| p.color(ch)).unwrap();
            }
        }
        for e in EMOTES {
            p.emote(e).check(&|ch| p.color(ch)).unwrap();
        }
        for ch in ['o', 'w', 'm', 'y'] {
            assert_ne!(p.color(ch), Some([0, 0, 0]));
        }
    }

    #[test]
    fn a_missing_prop_is_reported() {
        let bad = PROPS_RON.replacen("\"cane\":", "\"walking_stick\":", 1);
        let err = load(&bad).err().expect("cane is missing");
        assert!(err.contains("cane"), "{err}");
    }
}
