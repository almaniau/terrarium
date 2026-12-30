//! Homes that differ (Sprigs rework): a bigger house, a hearth, a garden, and
//! roofs and doors in other colors; and how a cold or a leaking one looks.

use terrarium_core::camp::BuildingKind;
use terrarium_core::time::Season;

use super::assets;
use super::buildings::{
    self, GLASS, GLINT, ROOF, SNOW, SNOW_SHADE, STONE, WALL, WALL_LINE, WALL_SHADE, WOOD, gable,
    outline, window,
};
use super::canvas::{Canvas, Rgb, hex};
use super::grand::{self, Grand};
use super::kit::O;

/// Roofs, each lit to dark: clay, slate blue, moss, plum, and straw.
pub const ROOFS: [[Rgb; 5]; 5] = [
    ROOF,
    ramp(0x9cc0d8, 0x6f9cbc, 0x54799c, 0x42607f, 0x334a66),
    ramp(0xa9c47c, 0x83a35c, 0x64844a, 0x4d6a3e, 0x3b5234),
    ramp(0xc99ac0, 0xa777a2, 0x875d86, 0x6b496d, 0x513856),
    ramp(0xf6dc8e, 0xe2bd64, 0xc39a4a, 0x9f7a3c, 0x7b5c32),
];

/// Doors, each lit and shaded: teal, red, yellow, blue, and cream.
pub const DOORS: [[Rgb; 2]; 5] = [
    [hex(0x4f9a94), hex(0x37706c)],
    [hex(0xc9584c), hex(0x96403c)],
    [hex(0xe8b84c), hex(0xb98a38)],
    [hex(0x5f86c0), hex(0x45638f)],
    [hex(0xf0e2c4), hex(0xcbb592)],
];

const LIT: Rgb = hex(0xffb347);
const GLOW: Rgb = hex(0xfff2c0);
const COLD: Rgb = hex(0x6d86a8);
const ICE: Rgb = hex(0xcfe6f6);

const fn ramp(a: u32, b: u32, c: u32, d: u32, e: u32) -> [Rgb; 5] {
    [hex(a), hex(b), hex(c), hex(d), hex(e)]
}

/// How warm it is inside, as the windows show it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Warmth {
    #[default]
    Plain,
    Hearth,
    Cold,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Home {
    /// Sleeps four, not two.
    pub big: bool,
    pub warmth: Warmth,
    /// Which of [`ROOFS`] and [`DOORS`].
    pub roof: usize,
    pub door: usize,
    /// A storm took some shingles.
    pub leaks: bool,
    /// Taller than those.
    pub grand: Grand,
    /// The next step is going up around it.
    pub site: bool,
}

pub struct HomeArt {
    pub canvas: Canvas,
    pub foot: (i32, i32),
    /// The top middle texel of its chimney.
    pub chimney: (i32, i32),
    /// Where light comes out of the windows.
    pub lights: Vec<(i32, i32, i32)>,
}

/// A home as it stands in the town: small ones without a hearth are the
/// hand-drawn hut, in their own colors.
pub fn look(h: Home, season: Season) -> HomeArt {
    if h.site {
        let mut a = look(Home { site: false, ..h }, season);
        grand::scaffold(&mut a.canvas, a.foot);
        return a;
    }
    if h.grand.step > 0 {
        return grand::bake(h, season);
    }
    if h.big || h.warmth != Warmth::Plain || h.leaks {
        return bake(h, season);
    }
    let hut = assets::embedded().building(BuildingKind::Hut, season, true);
    let mut c = hut.canvas;
    let (roof, door) = (&ROOFS[h.roof % ROOFS.len()], DOORS[h.door % DOORS.len()]);
    for y in 0..c.h {
        for x in 0..c.w {
            let Some([r, g, b, 255]) = c.get(x, y) else {
                continue;
            };
            let same = |p: &Rgb| *p == [r, g, b];
            if let Some(i) = ROOF.iter().position(same) {
                c.put(x, y, roof[i]);
            } else if let Some(i) = DOORS[0].iter().position(same) {
                c.put(x, y, door[i]);
            }
        }
    }
    HomeArt {
        canvas: c,
        foot: hut.foot,
        chimney: buildings::HUT_CHIMNEY,
        lights: vec![(8, 32, 16), (25, 32, 16)],
    }
}

/// Glass in the dark: with nobody up behind it, and with a light on. The
/// second of each is where it glints.
pub const DARK: [Rgb; 2] = [GLASS, GLINT];
pub const BRIGHT: [Rgb; 2] = [hex(0xffc65c), GLOW];
/// A hearth seen through it by day.
pub const HEARTH: [Rgb; 2] = [LIT, GLOW];

impl HomeArt {
    /// The glass of window `i` (as in `lights`): each texel, and whether it
    /// glints.
    pub fn glass(&self, i: usize) -> Vec<((i32, i32), bool)> {
        let (mx, my, _) = self.lights[i];
        let near = (-3..=3).flat_map(|dy| (-3..=3).map(move |dx| (mx + dx, my + dy)));
        near.filter_map(|(x, y)| {
            let Some([r, g, b, 255]) = self.canvas.get(x, y) else {
                return None;
            };
            let is = |all: &[Rgb]| all.contains(&[r, g, b]);
            let glint = is(&[GLINT, GLOW]);
            (glint || is(&[GLASS, LIT])).then_some(((x, y), glint))
        })
        .collect()
    }
}

/// How far the light around a home reaches, in texels.
pub const RIM: i32 = 3;
/// The yellow that marks what was clicked.
pub const PICKED: Rgb = hex(0xffeb4d);

/// Light along the outline of `c`, to stand behind it: a bright edge that
/// fades outward. `RIM` texels larger on every side.
pub fn rim(c: &Canvas) -> Canvas {
    let mut r = Canvas::new(c.w + 2 * RIM, c.h + 2 * RIM);
    let solid = |x: i32, y: i32| c.get(x, y).is_some_and(|p| p[3] == 255);
    let near = || (-RIM..=RIM).flat_map(|dy| (-RIM..=RIM).map(move |dx| (dx, dy)));
    for y in 0..r.h {
        for x in 0..r.w {
            let at = (x - RIM, y - RIM);
            if solid(at.0, at.1) {
                continue;
            }
            let far = near().filter(|d| solid(at.0 + d.0, at.1 + d.1));
            let alpha = match far.map(|(dx, dy)| dx * dx + dy * dy).min() {
                Some(..=2) => 255,
                Some(..=5) => 120,
                Some(..=10) => 50,
                _ => continue,
            };
            let [red, green, blue] = PICKED;
            r.set(x, y, [red, green, blue, alpha]);
        }
    }
    r
}

/// The windows' panes, from day blue to `lit` and `glint`.
fn panes(c: &mut Canvas, lit: Rgb, glint: Rgb) {
    for y in 0..c.h {
        for x in 0..c.w {
            match c.rgb(x, y) {
                p if p == GLASS => c.put(x, y, lit),
                p if p == GLINT => c.put(x, y, glint),
                _ => {}
            }
        }
    }
}

fn door(c: &mut Canvas, x: i32, y: i32, col: [Rgb; 2]) {
    c.rect(x - 1, y - 1, 8, 12, O);
    c.rect(x, y, 6, 11, col[0]);
    c.rect(x + 5, y, 1, 11, col[1]);
    c.put(x - 1, y - 1, WALL);
    c.put(x + 6, y - 1, WALL);
    c.put(x + 4, y + 5, buildings::BRASS);
    c.rect(x, y + 10, 6, 1, col[1]);
}

/// Split logs, stacked against the wall for the hearth.
pub(super) fn logs(c: &mut Canvas, x: i32, y: i32) {
    c.rect(x - 1, y - 1, 11, 5, O);
    for lx in [x, x + 3, x + 6] {
        c.rect(lx, y, 3, 3, WOOD[2]);
        c.rect(lx, y, 2, 2, hex(0xecc994));
        c.put(lx + 1, y + 1, hex(0xc99a64));
    }
}

pub fn bake(h: Home, season: Season) -> HomeArt {
    let roof = &ROOFS[h.roof % ROOFS.len()];
    let paint = DOORS[h.door % DOORS.len()];
    // Walls from `x0`, `wide` across, from row `wall` to the ground.
    let (w, tall, x0, wide, wall) = if h.big {
        (46, 58, 8, 28, 36)
    } else {
        (46, 46, 9, 26, 26)
    };
    let mid = x0 + wide / 2;
    let foot = tall - 2;
    let winter = season == Season::Winter;
    let mut c = Canvas::new(w, tall);
    c.rect(x0, wall, wide, foot - wall, WALL);
    c.rect(x0 + wide - 1, wall, 1, foot - wall, WALL_SHADE);
    for y in (wall + 4..foot - 4).step_by(4) {
        c.rect(x0, y, wide - 1, 1, WALL_LINE);
    }
    c.rect(x0, foot - 3, wide, 3, STONE[1]);
    c.rect(x0, foot - 3, wide, 1, STONE[0]);
    for x in (x0 + 3..x0 + wide - 2).step_by(5) {
        c.put(x, foot - 2, STONE[3]);
    }
    let (top, eave) = if h.big { (9, 37) } else { (9, 27) };
    let ridge = if h.big { 14 } else { 12 };
    // As far as the two tiles it stands on, and no further.
    gable(&mut c, top, eave, mid - 16, mid + 16, ridge, roof);
    outline(&mut c);
    if winter {
        buildings::snow_on(&mut c, roof, top + 9, eave);
    }
    if h.big {
        // A room under the roof looks out through it.
        let mut d = Canvas::new(w, tall);
        d.rect(mid - 5, 23, 10, 9, WALL);
        d.rect(mid + 4, 23, 1, 9, WALL_SHADE);
        gable(&mut d, 17, 23, mid - 8, mid + 8, 5, roof);
        outline(&mut d);
        if winter {
            buildings::snow_on(&mut d, roof, 19, 23);
        }
        c.draw(&d, 0, 0);
    }
    // The chimney stands behind the roof; a hearth's is wider.
    let (cx, cw) = if h.warmth == Warmth::Hearth {
        (mid + 4, 8)
    } else {
        (mid + 6, 5)
    };
    let mut back = Canvas::new(w, tall);
    back.rect(cx, 4, cw, 14, STONE[1]);
    back.rect(cx, 4, 1, 14, STONE[0]);
    back.rect(cx + cw - 1, 4, 1, 14, STONE[2]);
    back.rect(cx - 1, 3, cw + 2, 2, STONE[2]);
    outline(&mut back);
    if winter {
        back.rect(cx - 1, 2, cw + 2, 1, SNOW);
    }
    if h.warmth == Warmth::Hearth {
        back.rect(cx + 1, 6, cw - 2, 1, hex(0xe0a070));
    }
    back.draw(&c, 0, 0);
    let mut c = back;
    c.rect(x0, eave + 1, wide, 1, WALL_SHADE);
    door(&mut c, mid - 3, foot - 11, paint);
    let row = foot - 12;
    let sides = [x0 + 2, x0 + wide - 7];
    for x in sides {
        window(&mut c, x, row, 5, 5);
        buildings::flower_box(&mut c, x, row + 6, 5, season);
    }
    let mut lights: Vec<_> = sides.iter().map(|x| (x + 2, row + 2, 16)).collect();
    if h.big {
        window(&mut c, mid - 3, 25, 5, 5);
        lights.push((mid - 1, 27, 14));
    }
    match h.warmth {
        Warmth::Plain => {}
        Warmth::Hearth => {
            panes(&mut c, LIT, GLOW);
            logs(&mut c, x0 + wide - 10, foot - 3);
        }
        Warmth::Cold => {
            cold(&mut c, x0, wide, eave);
        }
    }
    if h.leaks {
        leak(&mut c, x0, foot, eave, roof);
    }
    HomeArt {
        canvas: c,
        foot: (mid, foot),
        chimney: (cx + cw / 2, 2),
        lights,
    }
}

/// Frost on the panes and ice along the eave.
pub(super) fn cold(c: &mut Canvas, x0: i32, wide: i32, eave: i32) {
    panes(c, COLD, ICE);
    for (i, x) in (x0 - 1..x0 + wide + 1).step_by(3).enumerate() {
        for k in 0..[4, 2, 5, 3][i % 4] {
            c.put(x, eave + 1 + k, if k == 0 { SNOW_SHADE } else { ICE });
        }
    }
}

/// A hole in the roof over the wall at `x0`, and what fell from it.
pub(super) fn leak(c: &mut Canvas, x0: i32, foot: i32, eave: i32, roof: &[Rgb; 5]) {
    let (hx, hy) = (x0 + 1, eave - 10);
    for (y, a, b) in [
        (0, 3, 7),
        (1, 1, 9),
        (2, 0, 9),
        (3, 1, 10),
        (4, 2, 8),
        (5, 4, 7),
    ] {
        c.rect(hx + a, hy + y, b - a, 1, hex(0x3a2a33));
    }
    // Bare laths, and shingles that fell.
    c.rect(hx + 1, hy + 2, 8, 1, WOOD[1]);
    c.rect(hx + 4, hy, 1, 5, WOOD[2]);
    for (x, y) in [(x0 - 3, foot - 1), (x0, foot + 1), (x0 + 5, foot)] {
        c.rect(x, y, 3, 1, roof[1]);
        c.rect(x, y + 1, 3, 1, roof[3]);
    }
}

/// A garden by the door: a tilled bed behind a low fence.
pub fn garden(season: Season) -> Canvas {
    let mut c = Canvas::new(34, 24);
    c.rect(1, 4, 32, 17, hex(0x8a5f45));
    for y in [10, 16] {
        c.rect(1, y, 32, 2, hex(0x6d4838));
    }
    let winter = season == Season::Winter;
    for i in 0..10 {
        let (x, y) = (2 + i % 5 * 6, 5 + i / 5 * 7);
        let (leaf, lit, head) = match (season, i % 2) {
            (Season::Winter, _) => (SNOW_SHADE, SNOW, SNOW),
            (Season::Autumn, 0) => (hex(0x4c8c48), hex(0x7aa84e), hex(0xe88a3a)),
            (_, 0) => (hex(0x4c8c48), hex(0x8cc45c), hex(0xb9de88)),
            _ => (hex(0x4c8c48), hex(0x7ab85a), hex(0xe8505c)),
        };
        // A leafy head, or a bush with something ripe on it.
        c.rect(x, y + 1, 5, 3, leaf);
        c.rect(x + 1, y, 3, 4, leaf);
        c.rect(x + 1, y, 3, 1, lit);
        c.put(x, y + 1, lit);
        if i % 2 == 0 {
            c.rect(x + 1, y + 1, 3, 2, head);
        } else {
            c.put(x + 1, y + 2, head);
            c.put(x + 3, y + 1, head);
            c.put(x + 3, y + 3, head);
        }
    }
    outline(&mut c);
    // A low fence along the front.
    let (post, rail) = (hex(0xfaf2e0), hex(0xdccbb0));
    c.rect(0, 18, 34, 4, O);
    c.rect(1, 19, 32, 2, rail);
    for x in (1..33).step_by(6) {
        c.rect(x - 1, 15, 4, 9, O);
        c.rect(x, 16, 2, 7, post);
        if winter {
            c.rect(x, 15, 2, 1, SNOW);
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::canvas::delta_e;

    fn same(a: &Canvas, b: &Canvas) -> bool {
        (a.w, a.h) == (b.w, b.h) && a.rgba() == b.rgba()
    }

    #[test]
    fn every_improvement_shows_in_every_season() {
        for season in crate::art::kit::SEASONS {
            let plain = bake(Home::default(), season).canvas;
            let changed = [
                Home {
                    big: true,
                    ..Home::default()
                },
                Home {
                    warmth: Warmth::Hearth,
                    ..Home::default()
                },
                Home {
                    warmth: Warmth::Cold,
                    ..Home::default()
                },
                Home {
                    roof: 1,
                    ..Home::default()
                },
                Home {
                    door: 1,
                    ..Home::default()
                },
                Home {
                    leaks: true,
                    ..Home::default()
                },
            ];
            for h in changed {
                assert!(!same(&plain, &bake(h, season).canvas), "{h:?} {season:?}");
            }
        }
    }

    /// Every step, wall, and shape there is, plain, cold, or being built.
    fn every() -> Vec<Home> {
        let mut all = Vec::new();
        for warmth in [Warmth::Plain, Warmth::Hearth, Warmth::Cold] {
            for (big, step) in [(false, 0), (true, 0), (true, 1), (true, 2)] {
                for (leaks, site) in [(false, false), (true, false), (false, true)] {
                    if site && (!big || step == 2) {
                        continue;
                    }
                    let walls = if step > 0 { 7 } else { 1 };
                    let shapes = if step > 0 { 3 } else { 1 };
                    for k in 0..walls * shapes {
                        all.push(Home {
                            big,
                            warmth,
                            leaks,
                            site,
                            grand: Grand {
                                step,
                                walls: k % walls,
                                crown: k / walls,
                                arch: k / walls,
                            },
                            ..Home::default()
                        });
                    }
                }
            }
        }
        all
    }

    /// Two homes side by side, or a home and a bench, do not run into each
    /// other: only the outline of an eave reaches over.
    #[test]
    fn homes_keep_to_the_two_tiles_they_stand_on() {
        for season in crate::art::kit::SEASONS {
            for h in every() {
                let a = look(h, season);
                for y in 0..a.canvas.h {
                    for x in 0..a.canvas.w {
                        let inside = (x - a.foot.0 + 17) >= 0 && x - a.foot.0 < 17;
                        let solid = a.canvas.get(x, y).is_some_and(|p| p[3] > 0);
                        assert!(inside || !solid, "{h:?} {season:?} at {x},{y}");
                    }
                }
                assert!(a.canvas.h <= 70, "{h:?} hides too much behind it");
            }
            assert!(garden(season).w <= 34);
        }
    }

    #[test]
    fn every_step_wall_and_shape_is_told_from_the_others() {
        for season in crate::art::kit::SEASONS {
            let mut seen: Vec<Canvas> = Vec::new();
            for h in every() {
                let c = look(h, season).canvas;
                assert!(!seen.iter().any(|s| same(s, &c)), "{h:?} {season:?}");
                seen.push(c);
            }
        }
    }

    #[test]
    fn every_window_of_a_home_lights_up() {
        for h in every().into_iter().filter(|h| h.warmth != Warmth::Cold) {
            let a = look(h, Season::Summer);
            for i in 0..a.lights.len() {
                assert!(a.glass(i).len() >= 3, "{h:?} window {i}");
            }
        }
    }

    #[test]
    fn roofs_and_doors_are_told_apart() {
        for i in 0..5 {
            for j in 0..i {
                assert!(
                    delta_e(ROOFS[i][1], ROOFS[j][1]) > 12.0,
                    "roofs {i} and {j}"
                );
                assert!(
                    delta_e(DOORS[i][0], DOORS[j][0]) > 12.0,
                    "doors {i} and {j}"
                );
            }
        }
    }

    #[test]
    fn a_house_stands_on_its_foot_inside_its_canvas() {
        for season in crate::art::kit::SEASONS {
            for big in [false, true] {
                for warmth in [Warmth::Plain, Warmth::Hearth, Warmth::Cold] {
                    let h = Home {
                        big,
                        warmth,
                        ..Home::default()
                    };
                    let a = bake(h, season);
                    assert!(a.canvas.get(a.foot.0, a.foot.1 - 1).unwrap()[3] > 0);
                    for y in 0..a.canvas.h {
                        for x in [0, a.canvas.w - 1] {
                            let cut = a.canvas.get(x, y).unwrap()[3] > 0;
                            assert!(!cut, "{h:?} is cut off at {x},{y}");
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod looks {
    use super::*;
    use crate::art::assets;
    use terrarium_core::camp::BuildingKind;

    const SEASONS: [Season; 4] = [
        Season::Spring,
        Season::Summer,
        Season::Autumn,
        Season::Winter,
    ];

    #[test]
    fn a_plain_home_looks_as_it_always_did() {
        for season in SEASONS {
            let was = assets::embedded().building(BuildingKind::Hut, season, true);
            let now = look(Home::default(), season);
            assert_eq!(now.canvas.rgba(), was.canvas.rgba());
            assert_eq!(now.foot, was.foot);
        }
    }

    #[test]
    fn every_color_and_improvement_can_be_told_apart() {
        for season in SEASONS {
            let mut seen: Vec<Vec<u8>> = Vec::new();
            for big in [false, true] {
                for warmth in [Warmth::Plain, Warmth::Hearth] {
                    for i in 0..ROOFS.len() + DOORS.len() - 1 {
                        let (roof, door) = (i.min(4), i.saturating_sub(4));
                        let h = Home {
                            big,
                            warmth,
                            roof,
                            door,
                            leaks: false,
                            ..Home::default()
                        };
                        let c = look(h, season).canvas.rgba();
                        assert!(!seen.contains(&c), "{season:?} {h:?}");
                        seen.push(c);
                    }
                }
            }
        }
    }

    #[test]
    fn smoke_comes_out_of_every_chimney() {
        for season in SEASONS {
            for big in [false, true] {
                for warmth in [Warmth::Plain, Warmth::Hearth] {
                    let a = look(
                        Home {
                            big,
                            warmth,
                            ..Home::default()
                        },
                        season,
                    );
                    let (x, y) = a.chimney;
                    let at = |y| a.canvas.get(x, y).map_or(0, |p| p[3]);
                    assert_eq!(at(y), 255, "{season:?} big {big} {warmth:?}");
                    assert_eq!(at(y - 1), 0, "nothing above the chimney");
                }
            }
        }
    }

    /// Every look a finished home can have in the town, but for its colors.
    fn every_shape() -> Vec<HomeArt> {
        let mut all = Vec::new();
        for season in SEASONS {
            for big in [false, true] {
                for warmth in [Warmth::Plain, Warmth::Hearth] {
                    let h = Home {
                        big,
                        warmth,
                        ..Home::default()
                    };
                    all.push(look(h, season));
                }
            }
        }
        all
    }

    #[test]
    fn the_light_around_a_home_never_covers_it() {
        for a in every_shape() {
            let r = rim(&a.canvas);
            assert_eq!((r.w, r.h), (a.canvas.w + 2 * RIM, a.canvas.h + 2 * RIM));
            for y in 0..a.canvas.h {
                for x in 0..a.canvas.w {
                    if a.canvas.get(x, y).is_some_and(|p| p[3] == 255) {
                        let over = r.get(x + RIM, y + RIM).map_or(0, |p| p[3]);
                        assert_eq!(over, 0, "({x}, {y})");
                    }
                }
            }
        }
    }

    #[test]
    fn the_light_around_a_home_has_no_gaps_and_fades_outward() {
        for a in every_shape() {
            let r = rim(&a.canvas);
            let solid = |x: i32, y: i32| a.canvas.get(x, y).is_some_and(|p| p[3] == 255);
            let light = |x: i32, y: i32| r.get(x + RIM, y + RIM).map_or(0, |p| p[3]);
            for y in -1..=a.canvas.h {
                for x in -1..=a.canvas.w {
                    let beside = solid(x - 1, y) || solid(x + 1, y);
                    let touches = beside || solid(x, y - 1) || solid(x, y + 1);
                    if touches && !solid(x, y) {
                        assert_eq!(light(x, y), 255, "a gap at ({x}, {y})");
                    }
                }
            }
            // Straight down from the door, each step is fainter.
            let x = a.foot.0;
            let ground = (0..a.canvas.h).rev().find(|&y| solid(x, y));
            let y = ground.expect("a home has a front") + 1;
            let down: Vec<u8> = (y..y + RIM).map(|y| light(x, y)).collect();
            assert!(down.is_sorted_by(|a, b| a > b), "{down:?}");
            assert!(down.iter().all(|&p| p > 0), "{down:?}");
        }
    }

    #[test]
    fn there_is_paint_for_every_color_the_town_knows() {
        assert_eq!(ROOFS.len(), usize::from(terrarium_core::homes::ROOFS));
        assert_eq!(DOORS.len(), usize::from(terrarium_core::homes::DOORS));
    }
}
