//! Light by the hour, in the game: which windows are lit, every lamp and
//! fire with what it reaches, and the light drawn over the world.
//! `art::light` works out what falls where.

use macroquad::prelude::*;
use terrarium_core::SimState;
use terrarium_core::time::Season;

use crate::art::homes::Home;
use crate::art::light::{Area, Lamp};

/// A window of a home, and what is behind it now.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    /// The building, and where it meets the ground, in tiles.
    pub home: u32,
    pub foot: Vec2,
    /// Its middle, in texels from the foot.
    pub at: (i32, i32),
    pub lit: bool,
    pub hearth: bool,
    /// Its glass, texel by texel from the foot, and which of it glints.
    pub glass: Vec<((i32, i32), bool)>,
}

/// Whether window `i` of home `id` is lit at `minute`.
pub fn lit(_id: u32, _i: usize, _minute: u32, _hearth: bool) -> bool {
    false
}

/// A fire or a lamp: where, in texels of the world, and how large it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Source {
    pub at: (f32, f32),
    pub size: f32,
    pub fire: bool,
}

/// The windows of homes, each look worked out once.
#[derive(Default)]
pub struct Panes;

impl Panes {
    pub fn windows(&mut self, _sim: &SimState, _season: Season, _minute: u32) -> Vec<Window> {
        Vec::new()
    }

    #[cfg(test)]
    fn of(&mut self, _home: Home, _season: Season) -> usize {
        0
    }
}

/// What all of them light up. `flame` is how high the fires burn, about 1.
pub fn lamps(_windows: &[Window], _sources: &[Source], _flame: f32) -> Vec<Lamp> {
    Vec::new()
}

/// Texels to a cell of the light at this zoom: a cell is never smaller than
/// three pixels.
pub fn step(_scale: f32) -> i32 {
    0
}

/// The cells to work out for a view from `min` to `max`, in tiles: some to
/// spare on every side, so that moving a little needs nothing new.
pub fn area(_min: Vec2, _max: Vec2, _scale: f32) -> Area {
    Area {
        x: 0,
        y: 0,
        w: 0,
        h: 0,
        step: 1,
    }
}

/// Whether what stands with its foot at `foot`, `half` a width to each side
/// and `tall`, hides point `p` behind it.
pub fn hides(_foot: Vec2, (_half, _tall): (f32, f32), _p: Vec2) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::homes::Warmth;
    use terrarium_core::camp::BuildingKind;

    #[test]
    fn windows_light_up_at_dusk_and_go_out_one_by_one() {
        let on = |minute: u32, hearth: bool| {
            let all = (0..40).flat_map(|id| [(id, 0), (id, 1)]);
            all.filter(|&(id, i)| lit(id, i, minute, hearth)).count()
        };
        assert_eq!(on(12 * 60, true), 0);
        assert_eq!(on(20 * 60, false), 80);
        assert_eq!(on(3 * 60, false), 0);
        // One window of every home with a hearth.
        assert_eq!(on(3 * 60, true), 40);
        assert_eq!(on(7 * 60, false), 80);
        for m in (21 * 60 + 30..25 * 60).step_by(5) {
            let (now, then) = (on(m % 1440, false), on((m + 5) % 1440, false));
            assert!(then <= now && now - then <= 12, "{m}: {now} to {then}");
        }
    }

    #[test]
    fn every_look_of_a_home_has_glass_in_its_windows() {
        let mut panes = Panes::default();
        for season in [Season::Summer, Season::Winter] {
            for big in [false, true] {
                for warmth in [Warmth::Plain, Warmth::Hearth, Warmth::Cold] {
                    let home = Home {
                        big,
                        warmth,
                        ..Home::default()
                    };
                    let n = if big { 5 } else { 2 };
                    assert_eq!(panes.of(home, season), n, "{home:?} {season:?}");
                }
            }
        }
    }

    #[test]
    fn a_town_has_lit_windows_in_the_evening_and_none_at_noon() {
        let (_, sim) = crate::art::gather_sample::town();
        let homes = sim.buildings.iter();
        let homes = homes.filter(|b| b.kind == BuildingKind::Hut && b.complete());
        let homes = homes.count();
        assert!(homes > 0, "nobody built a home");
        let mut panes = Panes::default();
        let mut on = |minute: u32| {
            let all = panes.windows(&sim, Season::Summer, minute);
            assert!(all.len() >= 2 * homes);
            assert!(all.iter().all(|w| !w.glass.is_empty()));
            all.iter().filter(|w| w.lit).count()
        };
        assert_eq!(on(12 * 60), 0);
        assert!(on(20 * 60) >= 2 * homes);
    }

    #[test]
    fn only_lit_windows_and_every_flame_throw_light() {
        let window = |lit| Window {
            home: 1,
            foot: vec2(10.0, 10.0),
            at: (-8, -10),
            lit,
            hearth: false,
            glass: Vec::new(),
        };
        let fire = Source {
            at: (80.0, 80.0),
            size: 60.0,
            fire: true,
        };
        let lamp = Source {
            fire: false,
            ..fire
        };
        let of = |flame| lamps(&[window(true), window(false)], &[fire, lamp], flame);
        let (low, high) = (of(0.95), of(1.05));
        assert_eq!(low.len(), 3);
        // The window lights the ground before it.
        assert_eq!(low[0].at.0, 152.0);
        assert!(low[0].at.1 > 150.0);
        // Fires flicker, windows and lamps do not.
        assert_eq!(low[0], high[0]);
        assert!(low[1].reach < high[1].reach);
        assert_eq!(low[2], high[2]);
    }

    #[test]
    fn the_light_is_worked_out_for_all_of_the_view_and_never_too_finely() {
        let screen = vec2(1920.0, 1080.0);
        let mut scale = 3.0;
        while scale <= 48.0 {
            let half = screen * 0.5 / scale;
            let mid = vec2(120.3, 77.7);
            let (min, max) = (mid - half, mid + half);
            let a = area(min, max, scale);
            let cell = a.step as f32 * scale / 16.0;
            assert!((3.0..6.01).contains(&cell), "{scale}: {cell} pixels");
            let (x1, y1) = (a.x + a.w * a.step, a.y + a.h * a.step);
            assert!((a.x as f32) < min.x * 16.0 && (a.y as f32) < min.y * 16.0);
            assert!(x1 as f32 > max.x * 16.0 && y1 as f32 > max.y * 16.0);
            assert_eq!((a.x % a.step, a.y % a.step), (0, 0), "it would swim");
            assert!(a.w * a.h < 330_000, "{scale}: {} cells", a.w * a.h);
            scale *= 1.07;
        }
        assert_eq!(step(48.0), 1);
    }

    #[test]
    fn a_window_is_hidden_by_what_stands_before_it_only() {
        let p = vec2(10.0, 9.3);
        assert!(hides(vec2(10.2, 10.4), (0.5, 1.4), p));
        assert!(!hides(vec2(11.0, 10.4), (0.5, 1.4), p), "beside it");
        assert!(!hides(vec2(10.0, 9.0), (0.5, 1.4), p), "behind it");
        assert!(!hides(vec2(10.0, 11.0), (0.5, 1.4), p), "too far before it");
    }
}
