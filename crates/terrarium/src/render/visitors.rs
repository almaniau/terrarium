//! Visitors in the world: where each is, how they look, and what they just
//! left. Only to look at: all of it follows from the sim.

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::prelude::*;
    use terrarium_core::catalog::Sale;
    use terrarium_core::overseer::Source;
    use terrarium_core::time::Season;
    use terrarium_core::visitors::Sees;
    use terrarium_core::{SimConfig, SimState};

    use crate::art::visitor::Kit;
    use crate::render::facing::Facing;

    /// A town with `keys` in it, on the morning after.
    pub(crate) fn town(keys: &[&str]) -> (SimConfig, SimState) {
        let mut cfg = SimConfig::embedded().unwrap().with_fast_clock();
        cfg.trade.every_days = 10_000;
        for k in &mut cfg.gatherings.kinds {
            k.daily_pct = 0;
        }
        for t in &mut cfg.catalog.things {
            if t.sale != Sale::Project {
                t.sale = Sale::Always;
            }
        }
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.overseer.grant(5_000, &cfg.economy);
        let (w, fire) = (sim.world.width(), sim.camp.tile);
        for key in keys {
            let id = cfg.catalog.things.iter().find(|t| t.key == *key);
            let id = id.unwrap().id;
            let all = (3..12).flat_map(|y| (0..20).map(move |x| fire + y * w + x - 10));
            let ok = all.into_iter().any(|t| sim.place(id, t, 0, &cfg).is_ok());
            assert!(ok, "no room for {key}");
        }
        let day = sim.calendar(&cfg).day;
        while sim.calendar(&cfg).day == day {
            sim.step(&cfg);
        }
        (cfg, sim)
    }

    #[test]
    fn they_walk_without_a_jump_and_fade_in_and_out_out_of_town() {
        let (cfg, mut sim) = town(&["lamp", "bench"]);
        let day = sim.calendar(&cfg).day;
        let mut was: Vec<Seen> = Vec::new();
        let (mut ends, mut walked) = (0, false);
        while sim.calendar(&cfg).day == day {
            sim.step(&cfg);
            for alpha in [0.0, 0.5] {
                let now = seen(&sim, &cfg, alpha, Season::Summer);
                for v in &now {
                    assert!((0.0..=1.0).contains(&v.solid));
                    match was.iter().find(|x| x.id == v.id) {
                        Some(x) => {
                            let gone = x.foot.distance(v.foot);
                            assert!(gone <= 0.19, "a jump of {gone}");
                            walked |= gone > 0.0 && v.leg != x.leg;
                        }
                        None => {
                            assert!(v.solid < 0.2, "there at once: {}", v.solid);
                            ends += 1;
                        }
                    }
                }
                for x in &was {
                    if now.iter().all(|v| v.id != x.id) {
                        assert!(x.solid < 0.2, "gone at once: {}", x.solid);
                        ends += 1;
                    }
                }
                was = now;
            }
        }
        assert!(walked);
        assert_eq!(ends, 4, "two came, and two went");
    }

    #[test]
    fn they_turn_to_what_they_look_at() {
        let (cfg, mut sim) = town(&["lamp"]);
        let w = sim.world.width();
        let mut looked = 0;
        for _ in 0..cfg.time.ticks_per_day {
            sim.step(&cfg);
            let all = seen(&sim, &cfg, 0.0, Season::Summer);
            for (v, s) in sim.visitors.here().iter().zip(&all) {
                let Some(t) = v.looks_at(&sim, &cfg) else {
                    continue;
                };
                let (dx, dy) = (
                    (t % w) as i32 - (v.tile() % w) as i32,
                    (t / w) as i32 - (v.tile() / w) as i32,
                );
                let want = match (dx.abs() > dy.abs(), dx > 0, dy > 0) {
                    (true, true, _) => Facing::Right,
                    (true, false, _) => Facing::Left,
                    (_, _, true) => Facing::Front,
                    _ => Facing::Back,
                };
                assert_eq!((s.face, s.leg), (want, 0));
                looked += 1;
            }
        }
        assert!(looked > 0);
    }

    #[test]
    fn what_they_leave_shows_for_a_moment_and_is_all_there_is_in_the_ledger() {
        let (cfg, mut sim) = town(&["lamp", "bench", "birdbath"]);
        let day = sim.calendar(&cfg).day;
        let (mut shown, mut total, mut paid) = (Vec::new(), 0, 0);
        let mut ticks = 0;
        while sim.calendar(&cfg).day == day {
            let people = sim.villagers.len() as u32;
            let today = sim.overseer.today(people, &cfg.economy);
            paid = today.amount(Source::Guests);
            sim.step(&cfg);
            let now = gifts(&sim, &cfg);
            for g in &now {
                assert!(matches!(g.sees, Sees::Thing(_)) && g.n > 0);
                if !shown.contains(&g.by) {
                    shown.push(g.by);
                    total += g.n;
                }
                let all = seen(&sim, &cfg, 0.0, Season::Summer);
                assert!(all.iter().any(|v| v.id == g.by && v.happy));
            }
            ticks += now.len();
        }
        assert_eq!((shown.len(), total), (3, paid));
        assert!((60..=200).contains(&ticks), "for {ticks} ticks");
    }

    #[test]
    fn one_after_another_they_look_different_and_wrap_up_in_winter() {
        let summer: Vec<_> = (0..30).map(|id| guest(id, false, Season::Summer)).collect();
        for two in summer.windows(2) {
            assert!(two[0].kit != two[1].kit && two[0].color != two[1].color);
        }
        let none = |k: Kit| summer.iter().all(|g| g.kit != k);
        assert!(none(Kit::Winter) && none(Kit::Pinwheel));
        assert_eq!(guest(3, true, Season::Spring).kit, Kit::Pinwheel);
        for child in [false, true] {
            assert_eq!(guest(3, child, Season::Winter).kit, Kit::Winter);
        }
    }

    #[test]
    fn the_mouse_finds_who_stands_in_front() {
        let (cfg, mut sim) = town(&["lamp"]);
        while sim.visitors.here().is_empty() {
            sim.step(&cfg);
        }
        let mut all = seen(&sim, &cfg, 0.0, Season::Summer);
        let one = all[0].clone();
        all.push(Seen {
            id: 99,
            foot: one.foot + vec2(0.0, 0.5),
            ..one.clone()
        });
        let at = |up: f32| over(&all, one.foot - vec2(0.0, up)).map(|v| v.id);
        assert_eq!(at(0.5), Some(99));
        assert_eq!(at(1.4), Some(one.id));
        assert_eq!(at(3.0), None);
        assert!(over(&all, one.foot + vec2(1.0, 0.0)).is_none());
    }
}
