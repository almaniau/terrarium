//! The small animals in the world (W4).

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::critters::Pose;
    use crate::art::kit::{CRITTERS, Critter, SEASONS, Stage};
    use crate::render::{clutter, lod, paint};
    use macroquad::math::{Vec2, vec2};
    use std::collections::HashSet;
    use terrarium_core::passage::Object;
    use terrarium_core::time::Season;
    use terrarium_core::worldgen::generate;
    use terrarium_core::{SimConfig, SimState, Terrain, World};

    const NOON: u32 = 12 * 60;
    const MIDNIGHT: u32 = 0;

    fn land() -> (World, u32) {
        let w = generate(3, &SimConfig::embedded().unwrap().worldgen).unwrap();
        let camp = (0..w.len())
            .step_by(53)
            .filter(|&i| w.terrain_at(i) == Terrain::Grass)
            .max_by_key(|&i| {
                let (x, y) = w.xy(i);
                (y.saturating_sub(8)..(y + 9).min(w.height()))
                    .flat_map(|b| {
                        (x.saturating_sub(8)..(x + 9).min(w.width())).map(move |a| (a, b))
                    })
                    .filter(|&(a, b)| w.terrain(a, b) == Terrain::Grass)
                    .count()
            })
            .unwrap() as u32;
        (w, camp)
    }

    fn scene(world: &World, camp: u32, season: Season, minute: u32) -> Scene<'_> {
        Scene {
            world,
            camp,
            paths: &[],
            season,
            day: 20_000,
            minute,
        }
    }

    fn within(s: &Scene, from: (i32, i32), to: (i32, i32)) -> Vec<Home> {
        let mut v = Vec::new();
        homes(s, from, to, &mut v);
        v
    }

    fn everyone(s: &Scene) -> Vec<Home> {
        let to = (s.world.width() as i32 - 1, s.world.height() as i32 - 1);
        within(s, (0, 0), to)
    }

    fn who(v: &[Home]) -> Vec<Critter> {
        CRITTERS
            .into_iter()
            .filter(|&c| v.iter().any(|h| h.who == c))
            .collect()
    }

    fn view(s: &Scene) -> (Vec2, Vec2) {
        let (x, y) = s.world.xy(s.camp as usize);
        let mid = vec2(x as f32, y as f32);
        (mid - vec2(48.0, 27.0), mid + vec2(48.0, 27.0))
    }

    #[test]
    fn who_is_about_follows_the_season_and_the_hour() {
        use Critter::*;
        let (w, camp) = land();
        let at = |season, minute| who(&everyone(&scene(&w, camp, season, minute)));
        for warm in [Season::Spring, Season::Summer] {
            assert_eq!(at(warm, NOON), [Butterfly, Bird, Fish, Dragonfly, Crab]);
        }
        assert_eq!(at(Season::Summer, MIDNIGHT), [Fish, Firefly, Owl]);
        assert_eq!(at(Season::Autumn, NOON), [Bird, Fish, Crab]);
        assert_eq!(at(Season::Winter, NOON), [Bird, Fish]);
        assert_eq!(at(Season::Winter, MIDNIGHT), [Fish, Owl]);
    }

    #[test]
    fn everyone_lives_where_they_belong() {
        let (w, camp) = land();
        let wet = |i: usize| {
            matches!(
                w.terrain_at(i),
                Terrain::ShallowWater | Terrain::DeepWater | Terrain::River
            )
        };
        for (season, minute) in [(Season::Summer, NOON), (Season::Summer, MIDNIGHT)] {
            for h in everyone(&scene(&w, camp, season, minute)) {
                let i = h.tile as usize;
                let (x, y) = w.xy(i);
                let near = |dx: i32, dy: i32| {
                    let (a, b) = (x as i32 + dx, y as i32 + dy);
                    w.idx(a as u32, b as u32)
                };
                let t = w.terrain_at(i);
                match h.who {
                    Critter::Butterfly => {
                        let f = clutter::flower_at(&w, &[], Some(camp), season, h.tile);
                        assert!(f.is_some(), "{h:?} without a flower");
                    }
                    Critter::Bird => {
                        assert!(matches!(t, Terrain::Grass | Terrain::Hills), "{h:?} {t:?}");
                        assert_eq!(w.object_at(i), None, "{h:?}");
                    }
                    Critter::Dragonfly => {
                        assert!(wet(i) && w.neighbors4(i).any(|n| !wet(n)), "{h:?}");
                    }
                    Critter::Crab => {
                        for dx in -1..=1 {
                            let n = near(dx, 0);
                            assert_eq!(w.terrain_at(n), Terrain::Sand, "{h:?}");
                            assert_eq!(w.object_at(n), None, "{h:?}");
                        }
                    }
                    Critter::Fish => {
                        for (dx, dy) in (-2..=2).flat_map(|a| (-1..=1).map(move |b| (a, b))) {
                            assert!(wet(near(dx, dy)), "{h:?} swims ashore");
                        }
                    }
                    Critter::Firefly => {
                        assert!(matches!(t, Terrain::Grass | Terrain::Forest), "{h:?} {t:?}");
                    }
                    Critter::Owl => {
                        assert_eq!(w.object_at(i), Some(Object::Tree), "{h:?}");
                        let tree = paint::stand_at(&w, Some(camp), x as i32, y as i32).unwrap();
                        assert_eq!(tree.stage, Stage::Full, "{h:?} on a stump");
                    }
                }
            }
        }
    }

    /// Looking elsewhere, or at less, moves nobody.
    #[test]
    fn homes_stay_put_whatever_is_in_view() {
        let (w, camp) = land();
        for minute in [NOON, MIDNIGHT] {
            let s = scene(&w, camp, Season::Summer, minute);
            let all = everyone(&s);
            let (cx, cy) = w.xy(camp as usize);
            for k in 0..12 {
                let from = (cx as i32 - 20 + k * 3, cy as i32 - 12 + k);
                let to = (from.0 + 40, from.1 + 22);
                let inside = |h: &&Home| {
                    let (x, y) = w.xy(h.tile as usize);
                    let (x, y) = (x as i32, y as i32);
                    (from.0..=to.0).contains(&x) && (from.1..=to.1).contains(&y)
                };
                let due: HashSet<u32> = all.iter().filter(inside).map(|h| h.seed).collect();
                let got = within(&s, from, to);
                assert_eq!(got.len(), due.len());
                assert!(got.iter().all(|h| due.contains(&h.seed)));
            }
        }
    }

    /// New places every day, changed while they are asleep.
    #[test]
    fn the_animals_move_house_overnight_and_never_while_they_are_out() {
        let (w, camp) = land();
        let at = |day, minute, c| -> HashSet<u32> {
            let mut s = scene(&w, camp, Season::Summer, minute);
            s.day = day;
            let all = everyone(&s);
            all.iter().filter(|h| h.who == c).map(|h| h.seed).collect()
        };
        assert_ne!(at(7, NOON, Critter::Bird), at(8, NOON, Critter::Bird));
        assert_ne!(at(7, 1400, Critter::Owl), at(8, 1400, Critter::Owl));
        let late = at(7, 1439, Critter::Owl);
        assert!(!late.is_empty());
        assert_eq!(late, at(8, 0, Critter::Owl), "midnight moves no owl");
        assert_eq!(at(7, 1439, Critter::Fish), at(8, 0, Critter::Fish));
    }

    #[test]
    fn nobody_is_seen_in_the_fog() {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        assert!(sim.world.has_unknown(), "no fog to test with");
        let mut seen = 0;
        for minute in [NOON, MIDNIGHT] {
            for h in everyone(&scene(&sim.world, sim.camp.tile, Season::Summer, minute)) {
                assert!(sim.world.is_known(h.tile as usize), "{h:?}");
                seen += 1;
            }
        }
        assert!(seen > 10, "{seen}");
    }

    #[test]
    fn there_is_life_in_view_but_never_a_crowd() {
        let (w, camp) = land();
        let (cx, cy) = w.xy(camp as usize);
        let window = |scale: i32| {
            let (hw, hh) = (960 / scale, 540 / scale);
            let (cx, cy) = (cx as i32, cy as i32);
            ((cx - hw, cy - hh), (cx + hw, cy + hh))
        };
        for season in SEASONS {
            for minute in [NOON, MIDNIGHT] {
                let s = scene(&w, camp, season, minute);
                let (from, to) = window(12);
                let n = within(&s, from, to).len();
                assert!(n <= BUDGET / 2, "{season:?} {minute}: {n} from far");
                let (from, to) = window(40);
                let n = within(&s, from, to).len();
                assert!(n <= 30, "{season:?} {minute}: {n} close up");
                if season == Season::Summer {
                    assert!(n >= 4, "{season:?} {minute}: {n} close up");
                }
            }
        }
        let mut c = Critters::default();
        let s = scene(&w, camp, Season::Summer, NOON);
        c.update(&s, (Vec2::ZERO, vec2(1e4, 1e4)), [], 1.0, 0.02);
        assert!(c.shown().len() <= BUDGET);
    }

    /// The animals of one kind, after running for `secs` with someone at
    /// `person`.
    fn run(c: &mut Critters, s: &Scene, person: Vec2, from: f64, secs: f64) {
        let mut t = from;
        while t < from + secs {
            c.update(s, view(s), [person], t, 1.0 / 60.0);
            t += 1.0 / 60.0;
        }
    }

    fn bird(c: &Critters, seed: u32) -> Option<Shown> {
        c.shown().iter().copied().find(|b| b.seed == seed)
    }

    #[test]
    fn birds_fly_off_when_a_villager_comes_close_and_come_back_later() {
        let (w, camp) = land();
        let s = scene(&w, camp, Season::Summer, NOON);
        let mut c = Critters::default();
        let away = vec2(-100.0, -100.0);
        run(&mut c, &s, away, 0.0, 0.1);
        let b = *c.shown().iter().find(|b| b.who == Critter::Bird).unwrap();
        assert!(matches!(b.pose, Pose::Rest | Pose::Busy));
        let home = vec2(b.at.0, b.at.1) / 16.0;

        run(&mut c, &s, home + vec2(FLEE_TILES + 1.0, 0.0), 0.1, 1.0);
        let calm = bird(&c, b.seed).unwrap();
        assert!(matches!(calm.pose, Pose::Rest | Pose::Busy), "{calm:?}");

        run(&mut c, &s, home + vec2(FLEE_TILES - 1.0, 0.0), 1.1, 0.4);
        let off = bird(&c, b.seed).unwrap();
        assert!(matches!(off.pose, Pose::Up | Pose::Down), "{off:?}");
        assert!(
            off.at.0 < b.at.0 - 8.0 && off.at.1 < b.at.1 - 8.0,
            "{off:?}"
        );
        assert!(off.left, "beak first");

        run(&mut c, &s, home, 1.5, 20.0);
        assert_eq!(bird(&c, b.seed), None, "it waits out of sight");

        run(&mut c, &s, away, 21.5, 12.0);
        let back = bird(&c, b.seed).expect("it comes back");
        assert!(matches!(back.pose, Pose::Rest | Pose::Busy), "{back:?}");
        assert!((back.at.0 - b.at.0).abs() < 9.0 && (back.at.1 - b.at.1).abs() < 3.0);
    }

    /// Nobody pops into a picture that has someone standing in it.
    #[test]
    fn a_bird_already_scared_when_it_comes_into_view_is_not_there() {
        let (w, camp) = land();
        let s = scene(&w, camp, Season::Summer, NOON);
        let mut c = Critters::default();
        run(&mut c, &s, vec2(-100.0, -100.0), 0.0, 0.1);
        let b = *c.shown().iter().find(|b| b.who == Critter::Bird).unwrap();
        let mut c = Critters::default();
        run(&mut c, &s, vec2(b.at.0, b.at.1) / 16.0, 0.0, 0.5);
        assert_eq!(bird(&c, b.seed), None);
    }

    #[test]
    fn nobody_jumps_or_blinks_out() {
        let (w, camp) = land();
        let (x, y) = w.xy(camp as usize);
        for minute in [NOON, MIDNIGHT] {
            let s = scene(&w, camp, Season::Summer, minute);
            let mut c = Critters::default();
            let mut last: Vec<Shown> = Vec::new();
            let (mut flew, dt) = (false, 1.0 / 60.0);
            for k in 0..3600 {
                let t = f64::from(k) * dt;
                // Someone striding across the meadow.
                let a = t as f32 * 0.4;
                let walker = vec2(x as f32 + 14.0 * a.cos(), y as f32 + 9.0 * (1.7 * a).sin());
                c.update(&s, view(&s), [walker], t, dt as f32);
                for b in c.shown() {
                    let Some(p) = last.iter().find(|p| p.seed == b.seed) else {
                        assert!(k == 0 || b.alpha < 0.2, "{b:?} out of nowhere at {t}");
                        continue;
                    };
                    let step = (b.at.0 - p.at.0).hypot(b.at.1 - p.at.1);
                    assert!(step < 4.0, "{b:?} jumped {step} at {t}");
                    assert!((b.alpha - p.alpha).abs() < 0.2, "{b:?} at {t}");
                    flew |= b.who == Critter::Bird && b.alpha < 1.0;
                }
                for p in &last {
                    let still = c.shown().iter().any(|b| b.seed == p.seed);
                    assert!(still || p.alpha < 0.2, "{p:?} vanished at {t}");
                }
                last.clear();
                last.extend_from_slice(c.shown());
            }
            assert_eq!(flew, minute == NOON, "nobody took off");
        }
    }

    #[test]
    fn they_come_and_go_softly_at_dusk() {
        let (w, camp) = land();
        let mut seen: Vec<(u32, f32)> = Vec::new();
        let (mut half, mut mixed) = (0, false);
        for minute in 17 * 60..21 * 60 {
            let all = everyone(&scene(&w, camp, Season::Summer, minute));
            for h in &all {
                let before = seen.iter().find(|p| p.0 == h.seed).map_or(0.0, |p| p.1);
                if minute > 17 * 60 {
                    assert!((h.out - before).abs() < 0.15, "{h:?} at {minute}");
                }
                half += usize::from(h.out > 0.2 && h.out < 0.8);
            }
            let birds = || all.iter().filter(|h| h.who == Critter::Bird);
            mixed |= birds().any(|h| h.out > 0.9) && birds().any(|h| h.out < 0.3);
            seen = all.iter().map(|h| (h.seed, h.out)).collect();
        }
        assert!(half > 0, "nobody fades");
        assert!(mixed, "they all leave at the same moment");
    }

    /// The game runs for weeks: time must not wear out.
    #[test]
    fn they_still_move_smoothly_after_a_month() {
        let (w, camp) = land();
        let s = scene(&w, camp, Season::Summer, NOON);
        let month = 30.0 * 86_400.0;
        let (mut c, mut last) = (Critters::default(), Vec::new());
        let mut moved = 0;
        for k in 0..240 {
            c.update(&s, view(&s), [], month + f64::from(k) / 60.0, 1.0 / 60.0);
            for (b, p) in c.shown().iter().zip(&last) {
                let p: &Shown = p;
                assert_eq!(b.seed, p.seed);
                let step = (b.at.0 - p.at.0).hypot(b.at.1 - p.at.1);
                assert!(step < 1.5, "{b:?} stutters: {step}");
                moved += usize::from(b.who == Critter::Butterfly && step > 0.01);
            }
            last = c.shown().to_vec();
        }
        assert!(moved > 200, "{moved}");
    }

    #[test]
    fn an_owl_calls_now_and_then() {
        let (w, camp) = land();
        let owl = |minute| {
            let s = scene(&w, camp, Season::Winter, minute);
            let h = everyone(&s).into_iter().find(|h| h.who == Critter::Owl);
            h.map(|h| h.seed)
        };
        assert_eq!(owl(NOON), None);
        let seed = owl(MIDNIGHT).unwrap();
        for seed in [seed, seed ^ 1, seed ^ 77] {
            let on: Vec<bool> = (0..6000).map(|k| calls(seed, f64::from(k) * 0.1)).collect();
            let share = on.iter().filter(|&&b| b).count() as f64 / 6000.0;
            assert!((0.02..0.12).contains(&share), "{share}");
            let times = on.windows(2).filter(|p| !p[0] && p[1]).count();
            assert!((5..=15).contains(&times), "{times} calls in ten minutes");
        }
        assert!((0..600).any(|k| calls(seed, f64::from(k)) != calls(seed ^ 1, f64::from(k))));
    }

    #[test]
    fn they_fade_out_before_the_picture_gets_too_small() {
        assert_eq!(presence(lod::FAR_BELOW), 0.0);
        assert_eq!(presence(lod::CLOSE_FROM), 0.0);
        assert_eq!(presence(20.0), 1.0, "the zoom the game starts with");
        let mut last = 0.0;
        for k in 0..400 {
            let p = presence(10.0 + k as f32 * 0.02);
            assert!(p >= last && p - last < 0.05);
            last = p;
        }
    }

    #[test]
    fn a_frame_needs_no_new_memory() {
        let (w, camp) = land();
        let s = scene(&w, camp, Season::Summer, NOON);
        let mut c = Critters::default();
        run(&mut c, &s, vec2(-9.0, -9.0), 0.0, 1.0);
        let before = c.room();
        run(&mut c, &s, vec2(-9.0, -9.0), 1.0, 5.0);
        assert_eq!(c.room(), before);
    }

    #[test]
    fn an_owl_sits_in_front_of_its_own_tree() {
        let (w, camp) = land();
        let s = scene(&w, camp, Season::Winter, MIDNIGHT);
        let h = everyone(&s);
        let h = h.iter().find(|h| h.who == Critter::Owl).unwrap();
        let (x, y) = w.xy(h.tile as usize);
        let mid = vec2(x as f32, y as f32);
        let mut c = Critters::default();
        c.update(&s, (mid - 9.0, mid + 9.0), [], 0.0, 0.02);
        let owl = c.shown().iter().find(|b| b.seed == h.seed).unwrap();
        let tree = paint::stand_at(&w, Some(camp), x as i32, y as i32).unwrap();
        let base = tree.foot.1 as f32;
        assert!(owl.base > base && owl.base < base + 1.0, "{owl:?}");
        let up = base - owl.at.1;
        assert!((8.0..24.0).contains(&up), "in the crown, not {up} up");
    }
}
