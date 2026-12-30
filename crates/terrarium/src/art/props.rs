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
        self.props.get(&p).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn emote(&self, e: Emote) -> &Grid {
        &self.emotes[&e]
    }

    pub fn color(&self, ch: char) -> Option<Rgb> {
        self.pal.get(&ch).copied()
    }
}

pub fn prop_name(p: Prop) -> &'static str {
    match p {
        Prop::Axe => "axe",
        Prop::Pick => "pick",
        Prop::Hammer => "hammer",
        Prop::Basket => "basket",
        Prop::Book => "book",
        Prop::Food => "food",
        Prop::Cane => "cane",
        Prop::Spade => "spade",
    }
}

pub fn emote_name(e: Emote) -> &'static str {
    match e {
        Emote::Heart => "heart",
        Emote::Note => "note",
        Emote::Dots => "dots",
        Emote::Star => "star",
        Emote::Sleep => "sleep",
    }
}

/// Reads and checks the props file.
pub fn load(text: &str) -> Result<Props, String> {
    let f: PropsFile = ron::from_str(text).map_err(|e| format!("props.ron: {e}"))?;
    let mut pal = HashMap::new();
    for (ch, hex) in &f.colors {
        let c = parse_hex(hex).ok_or_else(|| format!("props.ron: '{ch}' has a bad color"))?;
        pal.insert(*ch, c);
    }
    let check = |what: &str, g: &Grid| {
        g.check(&|ch| pal.get(&ch).copied())
            .map_err(|e| format!("props.ron {what}: {e}"))
    };
    let mut props = HashMap::new();
    for p in PROPS {
        let name = prop_name(p);
        let frames = f
            .props
            .get(name)
            .ok_or_else(|| format!("props.ron: no prop \"{name}\""))?;
        let mut out = Vec::with_capacity(frames.len());
        for (i, fr) in frames.iter().enumerate() {
            let grid = Grid::parse(&fr.rows).map_err(|e| format!("props.ron {name} {i}: {e}"))?;
            check(name, &grid)?;
            out.push(PropFrame { at: fr.at, grid });
        }
        props.insert(p, out);
    }
    let mut emotes = HashMap::new();
    for e in EMOTES {
        let name = emote_name(e);
        let rows = f
            .emotes
            .get(name)
            .ok_or_else(|| format!("props.ron: no emote \"{name}\""))?;
        let grid = Grid::parse(rows).map_err(|e| format!("props.ron {name}: {e}"))?;
        check(name, &grid)?;
        emotes.insert(e, grid);
    }
    Ok(Props { props, emotes, pal })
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
        for tool in [Prop::Axe, Prop::Pick, Prop::Hammer, Prop::Spade] {
            assert_eq!(p.frames(tool).len(), 3, "{tool:?}: held, down, and high");
        }
        assert_eq!(p.frames(Prop::Food).len(), 2, "held, and a bite");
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
