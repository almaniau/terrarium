//! The villager look book: hand-placed sprites from `data/art/looks.ron`.

use std::collections::HashMap;

use serde::Deserialize;

use super::canvas::{Canvas, Rgb, parse_hex};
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
    /// Each face kind from the side, facing right.
    side_faces: HashMap<String, FaceFile>,
    /// The lower head from behind: hair and the nape.
    back_face: Vec<String>,
    body: Vec<String>,
    side_body: Vec<String>,
    legs: Vec<Vec<String>>,
    side_legs: Vec<Vec<String>>,
    villagers: Vec<VillagerFile>,
    variants: VariantsFile,
}

#[derive(Deserialize)]
struct VariantsFile {
    elder_hair: HashMap<char, String>,
    skin: Vec<HashMap<char, String>>,
    hair: Vec<HashMap<char, String>>,
    cloth: Vec<HashMap<char, String>>,
}

fn every_group() -> Vec<Group> {
    GROUPS.to_vec()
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
    side_top: Vec<String>,
    back_top: Vec<String>,
    face: String,
    #[serde(default)]
    back_face: Option<Vec<String>>,
    #[serde(default)]
    body: Option<Vec<String>>,
    #[serde(default)]
    side_body: Option<Vec<String>>,
    #[serde(default)]
    back_body: Option<Vec<String>>,
    #[serde(default = "every_group")]
    vary: Vec<Group>,
    colors: HashMap<char, String>,
}

/// Which way a villager is seen. The side view faces right; facing left
/// is the side view mirrored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum View {
    #[default]
    Front,
    Back,
    Side,
}

/// Every view, in the order a look keeps them.
pub const VIEWS: [View; 3] = [View::Front, View::Back, View::Side];

impl View {
    fn index(self) -> usize {
        match self {
            View::Front => 0,
            View::Back => 1,
            View::Side => 2,
        }
    }
}

/// What somebody sits on, and so what of their legs there is to see.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Seat {
    /// Behind a table, which hides their legs.
    Behind,
    /// On the edge of a log, the feet on the ground.
    Edge,
    /// On the ground or a blanket, the legs out to both sides.
    Ground,
}

/// Rows from the ground up to the top of a log somebody sits on.
const SEAT_UP: i32 = 4;

impl Seat {
    /// The legs of who sits here facing us.
    #[rustfmt::skip]
    fn legs(self) -> &'static [&'static str] {
        match self {
            Seat::Behind => &[],
            Seat::Edge => &[
                "..oPPpooPPpo..",
                "..oppo..oppo..",
                "..oooo..oooo..",
            ],
            Seat::Ground => &[
                "ooPPPpooPPPpoo",
                "oooPPpooPPpooo",
            ],
        }
    }

    /// The legs in `view`, and the row under the head they begin on: the
    /// lap is before the body.
    fn lap(self, view: View) -> Option<(&'static [&'static str], i32)> {
        let shown = view == View::Front && self != Seat::Behind;
        let first = if self == Seat::Edge { 1 } else { 2 };
        shown.then(|| (self.legs(), BODY_ROWS - first))
    }

    /// Whether the legs show in `view`.
    pub fn shows_legs(self, view: View) -> bool {
        self.lap(view).is_some()
    }

    /// Rows of body and legs under the head.
    pub fn rows(self, view: View) -> i32 {
        self.lap(view)
            .map_or(BODY_ROWS, |(legs, from)| from + legs.len() as i32)
    }

    /// Up on a log from behind: the log shows under them, and no shadow.
    pub fn up_on_it(self, view: View) -> bool {
        self.down(view) < 0
    }

    /// Rows the head is lower than when they stand; less than none up on a
    /// log.
    pub fn down(self, view: View) -> i32 {
        match (self, view) {
            (Seat::Edge, View::Front) => 0,
            (Seat::Edge, _) => LEG_ROWS - SEAT_UP,
            _ => LEG_ROWS,
        }
    }
}

/// How a villager is posed this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// Walk frame: 0 standing, 1 and 2 strides.
    pub leg: usize,
    pub blink: bool,
    /// Rows the head and body sink together on an out-breath (0 or 1); the
    /// feet stay planted.
    pub breath: i32,
    /// What they sit on, if they do.
    pub seat: Option<Seat>,
    /// Which way they are seen.
    pub view: View,
}

/// A look's parts in one view.
#[derive(Clone, Debug)]
struct Parts {
    head_open: Grid,
    head_blink: Grid,
    body: Grid,
    legs: Vec<Grid>,
}

/// One villager's sprites and colors, checked and ready to draw.
#[derive(Clone, Debug)]
pub struct Look {
    pub name: String,
    pub personality: String,
    /// Front, back, and side, in `VIEWS` order.
    views: [Parts; 3],
    pal: HashMap<char, Rgb>,
    vary: Vec<Group>,
}

impl Look {
    pub fn color(&self, ch: char) -> Option<Rgb> {
        self.pal.get(&ch).copied()
    }

    pub fn head(&self, blink: bool) -> &Grid {
        self.head_in(View::Front, blink)
    }

    pub fn body(&self) -> &Grid {
        self.body_in(View::Front)
    }

    pub fn legs(&self) -> &[Grid] {
        self.legs_in(View::Front)
    }

    pub fn head_in(&self, view: View, blink: bool) -> &Grid {
        let p = &self.views[view.index()];
        if blink { &p.head_blink } else { &p.head_open }
    }

    pub fn body_in(&self, view: View) -> &Grid {
        &self.views[view.index()].body
    }

    pub fn legs_in(&self, view: View) -> &[Grid] {
        &self.views[view.index()].legs
    }

    /// Every color this look uses.
    #[cfg(test)]
    pub fn colors(&self) -> Vec<Rgb> {
        self.pal.values().copied().collect()
    }

    /// Draws the villager with the top-left of the head at (x, y).
    pub fn draw(&self, c: &mut Canvas, x: i32, y: i32, pose: Pose) {
        let pal = |ch| self.color(ch);
        let view = pose.view;
        if pose.seat.is_none() {
            let legs = self.legs_in(view);
            let leg = legs.get(pose.leg).unwrap_or(&legs[0]);
            leg.draw(c, x, y + HEAD_ROWS + BODY_ROWS, &pal);
        }
        // On an out-breath head and body dip together; the feet stay.
        self.body_in(view)
            .draw(c, x, y + HEAD_ROWS + pose.breath, &pal);
        if let Some(seat) = pose.seat {
            self.draw_lap(seat, view, c, x, y + HEAD_ROWS);
        }
        self.head_in(view, pose.blink)
            .draw(c, x, y + pose.breath, &pal);
    }

    /// The bent legs of who sits, with the first row of the body at (x, y).
    pub fn draw_lap(&self, seat: Seat, view: View, c: &mut Canvas, x: i32, y: i32) {
        let Some((legs, from)) = seat.lap(view) else {
            return;
        };
        for (dy, row) in legs.iter().enumerate() {
            for (dx, ch) in row.chars().enumerate() {
                if let Some(col) = self.color(ch) {
                    c.put(x + dx as i32, y + from + dy as i32, col);
                }
            }
        }
    }

    /// Where a standing villager has pixels, for comparing silhouettes.
    #[cfg(test)]
    pub fn silhouette(&self) -> Vec<bool> {
        let p = &self.views[0];
        let mut m = p.head_open.mask();
        m.extend(p.body.mask());
        m.extend(p.legs[0].mask());
        m
    }
}

/// Color groups a look may vary in, so a town of many villagers shares a few
/// hand-placed looks without turning into a row of clones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum Group {
    Skin,
    Hair,
    Cloth,
}

pub const GROUPS: [Group; 3] = [Group::Skin, Group::Hair, Group::Cloth];

impl Group {
    /// The characters every swap in this group must color.
    pub fn chars(self) -> &'static [char] {
        match self {
            Group::Skin => &['s', 'S', 'b'],
            Group::Hair => &['h', 'H', 'j'],
            Group::Cloth => &['c', 'C'],
        }
    }

    fn name(self) -> &'static str {
        match self {
            Group::Skin => "skin",
            Group::Hair => "hair",
            Group::Cloth => "cloth",
        }
    }
}

/// Which look and which color swaps one villager wears.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Variant {
    pub look: u8,
    /// One swap index per group, in `GROUPS` order; 0 for a group the look
    /// keeps fixed (Mabel's white hair).
    pub swaps: [u8; 3],
    /// Elders' hair goes gray (unless the look keeps its hair fixed).
    pub elder: bool,
}

/// The looks plus the color swaps they can wear.
pub struct Book {
    pub looks: Vec<Look>,
    swaps: [Vec<HashMap<char, Rgb>>; 3],
    elder: HashMap<char, Rgb>,
}

impl Book {
    /// The look for a personality (case ignored) and colors picked from `id`:
    /// the same villager always wears the same thing.
    pub fn variant(&self, personality: &str, id: u32) -> Variant {
        let wanted = personality.to_lowercase();
        let mut h = u64::from(id)
            .wrapping_add(0x9E37_79B9_7F4A_7C15)
            .wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 29;
        h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 32;
        let look = self
            .looks
            .iter()
            .position(|l| l.personality == wanted)
            .unwrap_or(id as usize % self.looks.len());
        let mut swaps = [0u8; 3];
        for (g, group) in GROUPS.iter().enumerate() {
            let n = self.swaps[g].len() as u64;
            if n > 0 && self.looks[look].vary.contains(group) {
                swaps[g] = ((h >> (g * 16)) % n) as u8;
            }
        }
        Variant {
            look: look as u8,
            swaps,
            elder: false,
        }
    }

    /// The look with this variant's colors swapped in.
    pub fn dressed(&self, v: Variant) -> Look {
        let mut look = self.looks[v.look as usize].clone();
        for (g, group) in GROUPS.iter().enumerate() {
            if look.vary.contains(group)
                && let Some(swap) = self.swaps[g].get(v.swaps[g] as usize)
            {
                look.pal.extend(swap.iter().map(|(k, c)| (*k, *c)));
            }
        }
        if v.elder && look.vary.contains(&Group::Hair) {
            look.pal.extend(self.elder.iter().map(|(k, c)| (*k, *c)));
        }
        look
    }

    /// The gray an elder's hair turns.
    #[cfg(test)]
    pub fn elder_hair(&self, ch: char) -> Option<Rgb> {
        self.elder.get(&ch).copied()
    }

    /// The color a swap gives a character.
    #[cfg(test)]
    pub fn swap_color(&self, g: Group, i: usize, ch: char) -> Option<Rgb> {
        let g = GROUPS.iter().position(|x| *x == g)?;
        self.swaps[g].get(i)?.get(&ch).copied()
    }
}

/// Reads and checks a look book with its color swaps.
pub fn load_book(text: &str) -> Result<Book, String> {
    let f: BookFile = ron::from_str(text).map_err(|e| format!("looks.ron: {e}"))?;
    let looks = looks(&f)?;
    let groups = [&f.variants.skin, &f.variants.hair, &f.variants.cloth];
    let mut swaps: [Vec<HashMap<char, Rgb>>; 3] = Default::default();
    for (g, group) in GROUPS.iter().enumerate() {
        for (i, swap) in groups[g].iter().enumerate() {
            let what = format!("{} swap {i}", group.name());
            for ch in group.chars() {
                if !swap.contains_key(ch) {
                    return Err(format!("{what}: no color for '{ch}'"));
                }
            }
            swaps[g].push(colors(&what, swap)?);
        }
    }
    for ch in Group::Hair.chars() {
        if !f.variants.elder_hair.contains_key(ch) {
            return Err(format!("elder_hair: no color for '{ch}'"));
        }
    }
    let elder = colors("elder_hair", &f.variants.elder_hair)?;
    Ok(Book {
        looks,
        swaps,
        elder,
    })
}

/// The built-in look book with its swaps.
pub fn embedded_book() -> Book {
    load_book(LOOKS_RON).expect("data/art/looks.ron is checked by the tests")
}

fn colors(name: &str, m: &HashMap<char, String>) -> Result<HashMap<char, Rgb>, String> {
    m.iter()
        .map(|(ch, s)| {
            parse_hex(s)
                .map(|c| (*ch, c))
                .ok_or_else(|| format!("{name}: '{ch}' has a bad color \"{s}\""))
        })
        .collect()
}

fn grid(what: &str, rows: &[String], n: i32) -> Result<Grid, String> {
    if rows.len() != n as usize {
        return Err(format!("{what}: {} rows, expected {n}", rows.len()));
    }
    let g = Grid::parse(rows).map_err(|e| format!("{what}: {e}"))?;
    if g.w() != WIDTH {
        return Err(format!("{what}: {} wide, expected {WIDTH}", g.w()));
    }
    Ok(g)
}

/// Reads and checks a look book.
pub fn load(text: &str) -> Result<Vec<Look>, String> {
    load_book(text).map(|b| b.looks)
}

fn looks(f: &BookFile) -> Result<Vec<Look>, String> {
    let base = colors("looks.ron", &f.colors)?;
    for (what, legs) in [("legs", &f.legs), ("side_legs", &f.side_legs)] {
        if legs.len() != 3 {
            return Err(format!(
                "looks.ron: {} {what} frames, expected 3",
                legs.len()
            ));
        }
    }
    let mut looks = Vec::with_capacity(f.villagers.len());
    for v in &f.villagers {
        let mut pal = base.clone();
        pal.extend(colors(&v.name, &v.colors)?);
        let unknown = || format!("{}: unknown face \"{}\"", v.name, v.face);
        let face = f.faces.get(&v.face).ok_or_else(unknown)?;
        let side_face = f.side_faces.get(&v.face).ok_or_else(unknown)?;
        let back_face = v.back_face.as_ref().unwrap_or(&f.back_face);
        let parts = |what: &str,
                     top: &[String],
                     open: &[String],
                     blink: &[String],
                     body: &[String],
                     legs: &[Vec<String>]|
         -> Result<Parts, String> {
            let name = format!("{} {what}", v.name);
            if top.len() != TOP_ROWS || open.len() != FACE_ROWS || blink.len() != FACE_ROWS {
                return Err(format!(
                    "{name}: a head is {TOP_ROWS} rows of top and {FACE_ROWS} of face"
                ));
            }
            let head = |face_rows: &[String]| {
                let rows: Vec<String> = top.iter().chain(face_rows).cloned().collect();
                grid(&format!("{name} head"), &rows, HEAD_ROWS)
            };
            Ok(Parts {
                head_open: head(open)?,
                head_blink: head(blink)?,
                body: grid(&format!("{name} body"), body, BODY_ROWS)?,
                legs: legs
                    .iter()
                    .enumerate()
                    .map(|(i, l)| grid(&format!("{name} legs {i}"), l, LEG_ROWS))
                    .collect::<Result<Vec<_>, _>>()?,
            })
        };
        let body = v.body.as_deref().unwrap_or(&f.body);
        let views = [
            parts("front", &v.top, &face.open, &face.blink, body, &f.legs)?,
            parts(
                "back",
                &v.back_top,
                back_face,
                back_face,
                v.back_body.as_deref().unwrap_or(body),
                &f.legs,
            )?,
            parts(
                "side",
                &v.side_top,
                &side_face.open,
                &side_face.blink,
                v.side_body.as_deref().unwrap_or(&f.side_body),
                &f.side_legs,
            )?,
        ];
        let look = Look {
            name: v.name.clone(),
            personality: v.personality.clone(),
            views,
            pal,
            vary: v.vary.clone(),
        };
        for p in &look.views {
            for g in [&p.head_open, &p.head_blink, &p.body]
                .into_iter()
                .chain(&p.legs)
            {
                g.check(&|ch| look.color(ch))
                    .map_err(|e| format!("{}: {e}", look.name))?;
            }
        }
        looks.push(look);
    }
    Ok(looks)
}

/// The built-in look book (checked by the tests below).
pub fn embedded() -> Vec<Look> {
    load(LOOKS_RON).expect("data/art/looks.ron is checked by the tests")
}

#[cfg(test)]
mod tests {
    use crate::art::canvas::delta_e;
    use std::collections::HashSet;

    use crate::art::kit;
    use crate::art::year;
    use terrarium_core::time::Hemisphere;

    /// Every color the ground wears on any day: grass, snow, and tufts.
    fn ground() -> Vec<[u8; 3]> {
        (1..=12)
            .flat_map(|m| (1..=31).step_by(5).map(move |d| (m, d)))
            .flat_map(|(m, d)| {
                let p = kit::palette(year::Look::on(m, d, Hemisphere::North));
                let ground = p.grass.into_iter().chain(p.bare);
                ground.chain([p.tuft, p.bare_tuft])
            })
            .collect()
    }

    #[test]
    fn no_clothes_are_the_color_of_the_ground() {
        let book = embedded_book();
        let ground = ground();
        let mut clothes = Vec::new();
        for look in &book.looks {
            for ch in Group::Cloth.chars() {
                if let Some(c) = look.color(*ch) {
                    clothes.push((format!("{} '{ch}'", look.name), c));
                }
            }
        }
        for i in 0.. {
            let Some(c) = book.swap_color(Group::Cloth, i, 'c') else {
                break;
            };
            clothes.push((format!("cloth swap {i} 'c'"), c));
            let shade = book.swap_color(Group::Cloth, i, 'C').unwrap();
            clothes.push((format!("cloth swap {i} 'C'"), shade));
        }
        assert!(clothes.len() > 20);
        for (what, c) in clothes {
            let near = ground
                .iter()
                .map(|&g| delta_e(c, g))
                .fold(f32::MAX, f32::min);
            assert!(near >= 24.0, "{what} {c:02x?} is {near:.1} from the ground");
        }
    }

    use super::*;
    use crate::art::canvas::luma;

    #[test]
    fn the_book_has_a_villager_per_personality() {
        let names: Vec<String> = embedded().into_iter().map(|l| l.name).collect();
        assert_eq!(names, ["Pip", "Rook", "Mabel", "Bram", "Juniper", "Tove"]);
    }

    #[test]
    fn every_personality_has_a_look() {
        let book = embedded_book();
        for p in terrarium_core::neighbors::PERSONALITIES {
            for id in [0, 7, 1234] {
                let v = book.variant(p.name(), id);
                assert_eq!(
                    book.looks[v.look as usize].personality,
                    p.name().to_lowercase()
                );
            }
        }
    }

    #[test]
    fn a_villager_always_wears_the_same_variant() {
        let book = embedded_book();
        for id in 0..50 {
            assert_eq!(book.variant("Cheery", id), book.variant("cheery", id));
        }
    }

    #[test]
    fn a_town_is_not_a_row_of_clones() {
        let book = embedded_book();
        let vs: Vec<Variant> = (0..120).map(|id| book.variant("cheery", id)).collect();
        for (g, group) in GROUPS.iter().enumerate() {
            let mut seen: Vec<u8> = vs.iter().map(|v| v.swaps[g]).collect();
            seen.sort_unstable();
            seen.dedup();
            assert!(seen.len() >= 4, "{group:?} only has {} choices", seen.len());
        }
        let mut all = vs.clone();
        all.sort_by_key(|v| v.swaps);
        all.dedup();
        assert!(all.len() >= 60, "only {} different villagers", all.len());
    }

    #[test]
    fn dressing_swaps_only_the_groups_a_look_varies() {
        let book = embedded_book();
        let find = |n: &str| book.looks.iter().position(|l| l.name == n).unwrap();
        let (mabel, pip) = (find("Mabel"), find("Pip"));
        for id in 0..50 {
            let v = book.variant("bookish", id);
            assert_eq!(v.swaps[1], 0, "Mabel keeps her white hair");
            let d = book.dressed(v);
            assert_eq!(d.color('h'), book.looks[mabel].color('h'));
            assert_eq!(
                d.color('s'),
                book.swap_color(Group::Skin, v.swaps[0] as usize, 's')
            );
        }
        let v = Variant {
            look: pip as u8,
            swaps: [0, 2, 3],
            elder: false,
        };
        let d = book.dressed(v);
        assert_eq!(d.color('h'), book.swap_color(Group::Hair, 2, 'h'));
        assert_eq!(d.color('C'), book.swap_color(Group::Cloth, 3, 'C'));
        assert_eq!(
            d.color('o'),
            book.looks[pip].color('o'),
            "outlines never swap"
        );
    }

    #[test]
    fn elders_go_gray_unless_their_hair_is_fixed() {
        let book = embedded_book();
        let pip = book.variant("cheery", 3);
        let old = book.dressed(Variant { elder: true, ..pip });
        assert_eq!(old.color('h'), book.elder_hair('h'));
        assert_eq!(old.color('j'), book.elder_hair('j'));
        assert_ne!(book.dressed(pip).color('h'), old.color('h'));
        assert_eq!(
            old.color('s'),
            book.dressed(pip).color('s'),
            "only hair grays"
        );
        let mabel = book.variant("bookish", 3);
        assert_eq!(
            book.dressed(Variant {
                elder: true,
                ..mabel
            })
            .color('h'),
            book.dressed(mabel).color('h')
        );
    }

    #[test]
    fn a_swap_missing_a_color_is_reported() {
        let bad = LOOKS_RON.replacen("cloth: [", "cloth: [ {'c': \"#ffffff\"},", 1);
        let err = load_book(&bad)
            .err()
            .expect("a cloth swap without 'C' is an error");
        assert!(err.contains("cloth") && err.contains('C'), "{err}");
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

    /// A whole villager in one view and walk frame.
    fn figure(l: &Look, view: View, leg: usize, blink: bool) -> Canvas {
        let mut c = Canvas::new(WIDTH, HEIGHT);
        let pose = Pose {
            leg,
            blink,
            view,
            ..Pose::default()
        };
        l.draw(&mut c, 0, 0, pose);
        c
    }

    fn opaque(c: &Canvas) -> Vec<(i32, i32)> {
        (0..c.h)
            .flat_map(|y| (0..c.w).map(move |x| (x, y)))
            .filter(|&(x, y)| c.get(x, y).unwrap()[3] > 0)
            .collect()
    }

    #[test]
    fn every_look_is_drawn_in_three_views() {
        for l in embedded() {
            for view in VIEWS {
                for blink in [false, true] {
                    let h = l.head_in(view, blink);
                    assert_eq!((h.w(), h.h()), (WIDTH, HEAD_ROWS), "{} {view:?}", l.name);
                }
                let b = l.body_in(view);
                assert_eq!((b.w(), b.h()), (WIDTH, BODY_ROWS), "{} {view:?}", l.name);
                assert_eq!(l.legs_in(view).len(), 3, "{} {view:?}", l.name);
                for g in l.legs_in(view) {
                    assert_eq!((g.w(), g.h()), (WIDTH, LEG_ROWS), "{} {view:?}", l.name);
                }
            }
        }
    }

    #[test]
    fn each_view_is_its_own_picture() {
        for l in embedded() {
            let [front, back, side] = VIEWS.map(|v| figure(&l, v, 0, false));
            assert_ne!(front, back, "{}: back is the front", l.name);
            assert_ne!(front, side, "{}: side is the front", l.name);
            assert_ne!(back, side, "{}: side is the back", l.name);
        }
    }

    #[test]
    fn every_view_is_one_piece_on_the_same_feet() {
        for l in embedded() {
            for view in VIEWS {
                for leg in 0..3 {
                    let c = figure(&l, view, leg, false);
                    let px = opaque(&c);
                    let set: HashSet<(i32, i32)> = px.iter().copied().collect();
                    let mut seen = HashSet::from([px[0]]);
                    let mut todo = vec![px[0]];
                    while let Some((x, y)) = todo.pop() {
                        for n in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                            if set.contains(&n) && seen.insert(n) {
                                todo.push(n);
                            }
                        }
                    }
                    assert_eq!(seen.len(), px.len(), "{} {view:?} {leg}: in pieces", l.name);
                    let feet: Vec<i32> = px
                        .iter()
                        .filter(|p| p.1 == HEIGHT - 1)
                        .map(|p| p.0)
                        .collect();
                    assert!(!feet.is_empty(), "{} {view:?} {leg}: no feet", l.name);
                    // Standing, the feet are under the middle; mid-stride one
                    // foot is up, and the other stays under the body.
                    let mid = feet.iter().sum::<i32>() as f32 / feet.len() as f32;
                    let room = if leg == 0 { 2.0 } else { 4.0 };
                    assert!(
                        (mid - WIDTH as f32 / 2.0).abs() <= room,
                        "{} {view:?} {leg}: feet at {mid}",
                        l.name
                    );
                }
            }
        }
    }

    #[test]
    fn walking_moves_the_legs_in_every_view() {
        for l in embedded() {
            for view in VIEWS {
                let [a, b, c] = [0, 1, 2].map(|leg| figure(&l, view, leg, false));
                assert!(a != b && b != c && a != c, "{} {view:?}", l.name);
            }
        }
    }

    #[test]
    fn side_and_back_silhouettes_are_distinct() {
        let looks = embedded();
        for view in [View::Back, View::Side] {
            for i in 0..looks.len() {
                for j in i + 1..looks.len() {
                    let a = opaque(&figure(&looks[i], view, 0, false));
                    let b = opaque(&figure(&looks[j], view, 0, false));
                    let (a, b): (HashSet<_>, HashSet<_>) =
                        (a.into_iter().collect(), b.into_iter().collect());
                    let diff = a.symmetric_difference(&b).count();
                    assert!(
                        diff >= 4,
                        "{view:?}: {} and {} differ in {diff} pixels",
                        looks[i].name,
                        looks[j].name
                    );
                }
            }
        }
    }

    #[test]
    fn from_the_side_only_the_eye_blinks_and_from_behind_nothing() {
        for l in embedded() {
            let (a, b) = (
                figure(&l, View::Side, 0, false),
                figure(&l, View::Side, 0, true),
            );
            let changed: Vec<i32> = (0..HEIGHT)
                .filter(|&y| (0..WIDTH).any(|x| a.get(x, y) != b.get(x, y)))
                .collect();
            assert!(!changed.is_empty(), "{} never blinks from the side", l.name);
            assert!(
                changed.iter().all(|y| (8..=9).contains(y)),
                "{}: {changed:?}",
                l.name
            );
            assert_eq!(
                figure(&l, View::Back, 0, false),
                figure(&l, View::Back, 0, true),
                "{}: no eyes from behind",
                l.name
            );
        }
    }

    #[test]
    fn a_look_without_its_side_view_is_reported() {
        let bad = LOOKS_RON.replacen("side_top:", "sidetop:", 1);
        assert!(load(&bad).is_err());
    }

    #[test]
    fn who_sits_facing_us_shows_bent_legs_and_two_feet() {
        let sit = |l: &Look, seat, view| {
            let mut c = Canvas::new(WIDTH, HEIGHT);
            let seat = Some(seat);
            let pose = Pose {
                seat,
                view,
                ..Pose::default()
            };
            l.draw(&mut c, 0, 0, pose);
            c
        };
        let solid = |c: &Canvas, y| {
            let on = |&x: &i32| c.get(x, y).unwrap()[3] > 0;
            (0..WIDTH).filter(on).collect::<Vec<i32>>()
        };
        for l in &embedded() {
            for seat in [Seat::Edge, Seat::Ground] {
                let c = sit(l, seat, View::Front);
                let trousers = [l.color('p').unwrap(), l.color('P').unwrap()];
                let rows = HEAD_ROWS..HEIGHT;
                let legs = rows
                    .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
                    .filter(|&(x, y)| c.get(x, y).unwrap()[3] > 0)
                    .filter(|&(x, y)| trousers.contains(&c.rgb(x, y)));
                assert!(legs.count() >= 6, "{} {seat:?}", l.name);
                // From behind they are out of sight.
                let back = sit(l, seat, View::Back);
                assert!(solid(&back, HEIGHT - 1).is_empty());
            }
            // On an edge the feet are apart and on the ground.
            let feet = solid(&sit(l, Seat::Edge, View::Front), HEIGHT - 1);
            assert_eq!(feet, [2, 3, 4, 5, 8, 9, 10, 11], "{}", l.name);
            // On the ground they are lower, with the legs out to both sides.
            let low = sit(l, Seat::Ground, View::Front);
            assert!(solid(&low, HEIGHT - 2).is_empty());
            assert_eq!(solid(&low, HEIGHT - 3).len() as i32, WIDTH);
        }
    }

    #[test]
    fn who_sits_behind_something_hides_their_legs() {
        let l = &embedded()[0];
        let mut c = Canvas::new(WIDTH, HEIGHT);
        l.draw(
            &mut c,
            0,
            0,
            Pose {
                seat: Some(Seat::Behind),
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
    fn a_breath_lowers_head_and_body_one_row_and_the_feet_stay() {
        for l in &embedded() {
            let mut rest = Canvas::new(WIDTH, HEIGHT);
            let mut out = Canvas::new(WIDTH, HEIGHT);
            l.draw(&mut rest, 0, 0, Pose::default());
            let breath = Pose {
                breath: 1,
                ..Pose::default()
            };
            l.draw(&mut out, 0, 0, breath);
            for x in 0..WIDTH {
                assert_eq!(
                    out.get(x, 0).unwrap()[3],
                    0,
                    "{}: the top row empties",
                    l.name
                );
                // Head and body drop together: nothing opens between them.
                for y in 0..HEAD_ROWS + BODY_ROWS - 1 {
                    assert_eq!(
                        rest.get(x, y),
                        out.get(x, y + 1),
                        "{} at ({x}, {y})",
                        l.name
                    );
                }
                let feet = HEIGHT - 1;
                assert_eq!(
                    rest.get(x, feet),
                    out.get(x, feet),
                    "{}: the feet stay",
                    l.name
                );
            }
        }
    }
}
