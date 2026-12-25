//! What the town needs, on screen: who thinks of what, dry fields, the
//! ladder against a roof that is being mended, rain, and what the mouse
//! finds on all of it. Only to look at: it follows from the sim and the time.

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::art::ui_kit::Icon;
    use terrarium_core::ai::Action;
    use terrarium_core::camp::{BuildingKind, chebyshev};
    use terrarium_core::gather::Kind;
    use terrarium_core::homes::Upgrade;
    use terrarium_core::time::{Hemisphere, WorldClock, days_from_civil};
    use terrarium_core::{SimConfig, SimState};

    /// A town that has just come to need `need`, and has enough to eat.
    pub(crate) fn town(need: Need) -> (SimConfig, SimState) {
        let mut cfg = SimConfig::embedded().unwrap().with_fast_clock();
        for d in &mut cfg.troubles.needs {
            d.daily_pct = if d.need == need { 100 } else { 0 };
        }
        for k in &mut cfg.gatherings.kinds {
            k.daily_pct = 0;
        }
        let month = match need {
            Need::Cold => 1,
            Need::Dry => 6,
            Need::Leak | Need::NoBed | Need::Low => 10,
        };
        let mut sim = SimState::new(42, &cfg).unwrap();
        let unix = days_from_civil(2026, month, 2) * 86_400 + 8 * 3600;
        sim.clock = WorldClock::starting_at(unix, 0, Hemisphere::North);
        sim.overseer.grant(5_000, &cfg.economy);
        sim.step(&cfg);
        let w = sim.world.width();
        if need == Need::Dry {
            let fire = sim.camp.tile;
            let mut near: Vec<u32> = (0..sim.world.len() as u32).collect();
            near.retain(|&t| (4..=22).contains(&chebyshev(w, t, fire)));
            near.sort_by_key(|&t| (chebyshev(w, t, fire), t));
            let put = |&t: &u32| sim.build(BuildingKind::Farm, t, &cfg).is_ok();
            assert!(near.iter().any(put));
        }
        let mut more = false;
        for _ in 0..40 * cfg.time.ticks_per_day {
            sim.camp.food = sim.camp.food.max(400);
            if need == Need::NoBed {
                let housed = sim.villagers.iter().all(|v| v.home.is_some());
                if housed && !more && sim.tick > 40_000 {
                    more = true;
                    sim.populate(sim.free_beds() + 1, &cfg);
                }
                if more {
                    (sim.camp.wood, sim.camp.stone) = (0, 0);
                }
            }
            sim.step(&cfg);
            if sim.troubles.now().is_some() {
                assert_eq!(sim.needs(), Some(need));
                return (cfg, sim);
            }
        }
        panic!("{need:?} never came up");
    }

    fn thinking(sim: &SimState, cfg: &SimConfig) -> Vec<(u32, Icon)> {
        let all = sim.villagers.iter();
        all.filter_map(|v| Some((v.id, thought(sim, cfg, v.id)?)))
            .collect()
    }

    #[test]
    fn those_who_have_a_need_think_of_what_would_help() {
        for (need, icon) in [
            (Need::Cold, Icon::Hearth),
            (Need::NoBed, Icon::Bed),
            (Need::Low, Icon::Low),
        ] {
            let (cfg, sim) = town(need);
            let all = thinking(&sim, &cfg);
            let ids: Vec<u32> = all.iter().map(|a| a.0).collect();
            assert_eq!(ids, sim.troubles.now().unwrap().who, "{need:?}");
            assert!(all.iter().all(|a| a.1 == icon));
        }
        // Somebody thinks of water, and always the same somebody.
        let (cfg, mut sim) = town(Need::Dry);
        let one = thinking(&sim, &cfg);
        assert!(one.len() == 1 && one[0].1 == Icon::Water);
        for _ in 0..200 {
            sim.step(&cfg);
        }
        assert_eq!(thinking(&sim, &cfg), one);
        // The hole in the roof says enough.
        let (cfg, sim) = town(Need::Leak);
        assert_eq!(thinking(&sim, &cfg), []);
    }

    #[test]
    fn a_town_that_needs_nothing_looks_as_it_always_did() {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let sim = SimState::new(42, &cfg).unwrap();
        assert_eq!(thinking(&sim, &cfg), []);
        assert_eq!(fields(&sim, &cfg, None), []);
        assert_eq!(fields(&sim, &cfg, Some(sim.camp.tile)), []);
        assert_eq!(ladder(&sim), None);
        let at = middle(sim.camp.tile, sim.world.width());
        assert_eq!(pointed(&sim, &cfg, at, 1.0), None);
    }

    #[test]
    fn dry_fields_show_and_a_well_in_hand_turns_them_green() {
        let (cfg, sim) = town(Need::Dry);
        let farms = sim.dry_farms(&cfg);
        let all = fields(&sim, &cfg, None);
        assert!(!all.is_empty() && all.iter().all(|f| f.dry));
        assert!(all.windows(2).all(|a| a[0].tile < a[1].tile));
        for f in &all {
            let on = sim.world.terrain_at(f.tile as usize);
            assert_eq!(on, terrarium_core::Terrain::Farmland);
        }
        let farm = sim.buildings.iter().find(|b| b.id == farms[0]).unwrap();
        let w = sim.world.width();
        let near = farm.tile + 3;
        let far = farm.tile + 40 * w;
        let wet = fields(&sim, &cfg, Some(near));
        assert_eq!(wet.len(), all.len());
        assert!(wet.iter().any(|f| !f.dry));
        assert_eq!(fields(&sim, &cfg, Some(far)), all, "too far to help");
    }

    #[test]
    fn the_mouse_finds_the_name_of_the_need_where_it_shows() {
        for need in [Need::Cold, Need::Leak, Need::Dry] {
            let (cfg, sim) = town(need);
            let place = sim.troubles.now().unwrap().place;
            let w = sim.world.width();
            let b = sim.buildings.iter().find(|b| Some(b.id) == place).unwrap();
            let on = pointed(&sim, &cfg, middle(b.tile, w), 1.0).expect("it is here");
            assert_eq!(on.need, need);
            assert!(matches!(on.at, Spot::Under(_)));
            let far = middle(b.tile + 30 * w, w);
            assert_eq!(pointed(&sim, &cfg, far, 1.0), None);
        }
        for need in [Need::NoBed, Need::Low] {
            let (cfg, sim) = town(need);
            let who = sim.troubles.now().unwrap().who[0];
            let v = sim.villager(who).unwrap();
            let at = crate::render::entities::villager_pos(v, sim.world.width(), 1.0);
            let on = pointed(&sim, &cfg, at, 1.0).expect("they are here");
            assert_eq!((on.need, on.at), (need, Spot::Over(who)));
        }
    }

    #[test]
    fn there_is_a_ladder_only_while_somebody_is_up_on_it() {
        let (cfg, mut sim) = town(Need::Leak);
        let home = sim.troubles.now().unwrap().place.unwrap();
        let mut seen = false;
        while sim.troubles.now().is_some() {
            let at_it = |v: &terrarium_core::villager::Villager| {
                v.task.action == Action::Mend && v.task.stage == terrarium_core::ai::Stage::Work
            };
            let up = sim.villagers.iter().any(at_it);
            let l = ladder(&sim);
            assert_eq!(l.is_some(), up);
            if let Some(at) = l {
                let b = sim.buildings.iter().find(|b| b.id == home).unwrap();
                let foot = crate::render::structures::foot(b.kind, b.tile, sim.world.width());
                assert!((at.x - foot.x).abs() < 1.5 && (at.y - foot.y).abs() < 0.2);
                seen = true;
            }
            sim.step(&cfg);
        }
        assert!(seen);
    }

    #[test]
    fn whoever_rests_for_want_of_a_bed_sits() {
        let (cfg, mut sim) = town(Need::NoBed);
        let who = sim.troubles.now().unwrap().who[0];
        for _ in 0..4 * cfg.time.ticks_per_day {
            (sim.camp.wood, sim.camp.stone) = (0, 0);
            sim.camp.food = 400;
            sim.step(&cfg);
            let Some(v) = sim.villager(who) else { break };
            if sits(v) {
                assert!(v.task.action == Action::Sit && !v.is_moving());
                return;
            }
        }
        panic!("they never sat down");
    }

    #[test]
    fn what_answers_a_need_ends_what_is_seen_of_it() {
        let (cfg, mut sim) = town(Need::Cold);
        let home = sim.troubles.now().unwrap().place.unwrap();
        sim.improve(home, Upgrade::Hearth, &cfg).unwrap();
        assert_eq!(thinking(&sim, &cfg), []);
        let (cfg, mut sim) = town(Need::Low);
        sim.book(Kind::Feast, &cfg).unwrap();
        assert_eq!(thinking(&sim, &cfg), [], "the clouds are gone at once");
    }

    #[test]
    fn rain_falls_evenly_and_moves() {
        let size = (320, 180);
        let (a, b) = (drops(1.0, size), drops(1.1, size));
        assert_ne!(a, b);
        for all in [&a, &b] {
            for d in all.iter() {
                assert!((-20..size.0 + 20).contains(&d.x) && (-20..size.1 + 20).contains(&d.y));
            }
            // As much in every quarter of the screen.
            let mut n = [0usize; 4];
            for d in all.iter() {
                let q = usize::from(d.x >= size.0 / 2) + 2 * usize::from(d.y >= size.1 / 2);
                n[q] += 1;
            }
            let (least, most) = (n.iter().min().unwrap(), n.iter().max().unwrap());
            assert!(least * 2 > *most, "{n:?}");
        }
    }
}
