//! Gatherings on screen: what is set out for them, who sits where and which
//! way they look, their lights, and the fireworks. Only to look at: all of
//! it follows from the sim and the time.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::facing::Facing;
    use terrarium_core::gather::Kind;
    use terrarium_core::{SimConfig, SimState};

    /// A town with `kind` going on and everybody there who is coming.
    pub(crate) fn during(kind: Kind) -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.overseer.grant(5_000, &cfg.economy);
        sim.step(&cfg);
        sim.book(kind, &cfg).unwrap();
        let there = |s: &SimState| {
            let on = s.gather.now().filter(|g| g.kind == kind);
            on.is_some_and(|g| g.guests.iter().filter(|x| x.came).count() >= 6)
        };
        for _ in 0..30_000 {
            sim.step(&cfg);
            if there(&sim) {
                return (cfg, sim);
            }
        }
        unreachable!("it is held in the evening");
    }

    #[test]
    fn nothing_is_set_out_on_an_ordinary_day() {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let sim = SimState::new(42, &cfg).unwrap();
        assert_eq!((laid(&sim), lights(&sim)), (Vec::new(), Vec::new()));
        assert!(sim.villagers.iter().all(|v| place(&sim, v).is_none()));
        assert!(!tall(&sim) && !sky(&sim));
    }

    #[test]
    fn a_feast_has_tables_and_people_on_both_sides_facing_them() {
        let (_, sim) = during(Kind::Feast);
        let g = sim.gather.now().unwrap();
        let w = sim.world.width();
        let out = laid(&sim);
        assert_eq!(out.len(), g.parts.len());
        for (p, l) in g.parts.iter().zip(&out) {
            assert_eq!(l.bit, Bit::Table(p.wide));
            let (x, y) = ((p.tile % w) as f32, (p.tile / w) as f32);
            assert_eq!(l.foot, vec2(x + f32::from(p.wide) * 0.5, y + 2.0));
        }
        let mut faces = Vec::new();
        for v in &sim.villagers {
            let Some(at) = place(&sim, v) else { continue };
            assert!(at.seated);
            let table = g.parts.iter().map(|p| p.tile / w).find(|y| {
                let mine = v.tile / w;
                mine + 1 == *y || mine == y + 2
            });
            let behind = v.tile / w < table.unwrap();
            let face = if behind { Facing::Front } else { Facing::Back };
            assert_eq!(at.face, face);
            // Close enough to reach the food.
            assert!(if behind { at.shift.y > 0.0 } else { at.shift.y < 0.0 });
            faces.push(at.face);
        }
        assert!(faces.contains(&Facing::Front) && faces.contains(&Facing::Back));
        assert!(!lights(&sim).is_empty(), "candles");
    }

    #[test]
    fn everybody_at_the_puppet_show_sits_and_looks_at_the_booth() {
        let (_, sim) = during(Kind::PuppetShow);
        assert_eq!(laid(&sim)[0].bit, Bit::Booth);
        let at: Vec<Place> = sim
            .villagers
            .iter()
            .filter_map(|v| place(&sim, v))
            .collect();
        assert!(at.len() >= 6);
        assert!(at.iter().all(|p| p.seated && p.face == Facing::Back));
    }

    #[test]
    fn fireworks_are_seen_standing_and_only_while_they_last() {
        let (cfg, mut sim) = during(Kind::Fireworks);
        assert!(sky(&sim) && laid(&sim).is_empty());
        let mut at = sim.villagers.iter().filter_map(|v| place(&sim, v));
        assert!(at.all(|p| !p.seated && p.face == Facing::Back));
        while sim.gather.now().is_some() {
            sim.step(&cfg);
        }
        assert!(!sky(&sim));
    }

    #[test]
    fn who_is_on_the_way_does_not_sit() {
        let (_, mut sim) = during(Kind::Feast);
        let i = sim
            .villagers
            .iter()
            .position(|v| place(&sim, v).is_some())
            .unwrap();
        sim.villagers[i].task.stage = terrarium_core::ai::Stage::Idle;
        assert_eq!(place(&sim, &sim.villagers[i]), None);
    }

    #[test]
    fn logs_seat_two_or_three_and_the_fire_is_tall() {
        use terrarium_core::gather::Part;
        let w = 100;
        let fire = 40 * w + 40;
        let parts = [
            Part { tile: fire - 4, wide: 3 },
            Part { tile: fire + 2 * w - 3, wide: 2 },
        ];
        let out = set_out(Kind::Campfire, fire, &parts, w);
        let bits: Vec<Bit> = out.iter().map(|l| l.bit).collect();
        assert_eq!(bits, [Bit::Log(3), Bit::Log(2), Bit::Fire]);
        let at = |tile| seat(Kind::Campfire, fire, &parts, tile, w);
        let north = at(fire - 3);
        assert!(north.seated && north.face == Facing::Front);
        let south = at(fire + 2 * w - 2);
        assert!(south.seated && south.face == Facing::Back);
        // Whoever has no log stands, turned to the fire.
        let west = at(fire - 5);
        assert!(!west.seated && west.face == Facing::Right);
        assert_eq!(at(fire + 5).face, Facing::Left);
        assert_eq!(at(fire - 3 * w).face, Facing::Front);
        assert_eq!(at(fire + 4 * w).face, Facing::Back);
    }

    #[test]
    fn on_a_blanket_two_look_out_and_two_look_in() {
        use terrarium_core::gather::Part;
        let w = 100;
        let nw = 30 * w + 30;
        let parts = [Part { tile: nw, wide: 4 }];
        let at = |d: u32| seat(Kind::Picnic, nw, &parts, nw + d, w);
        for (d, face) in [(0, Facing::Front), (3, Facing::Front), (w + 1, Facing::Back)] {
            assert!(at(d).seated && at(d).face == face);
        }
        let out = set_out(Kind::Picnic, nw, &parts, w);
        assert!(out[0].bit.flat(), "people sit on it, not behind it");
        assert_eq!(out[0].foot, vec2(32.0, 32.0));
    }

    #[test]
    fn a_seller_looks_over_the_counter_and_buyers_look_at_the_wares() {
        let stall = 20 * 100 + 20;
        let seller = at_stalls(&[stall], stall - 100 + 1, 100);
        assert_eq!(seller.face, Facing::Front);
        assert!(seller.shift.y > 0.0, "close to the counter");
        let buyer = at_stalls(&[stall], stall + 100, 100);
        assert_eq!((buyer.face, buyer.seated), (Facing::Back, false));
    }

    #[test]
    fn shells_rise_open_and_fade_all_through_the_show() {
        let mut shapes = std::collections::HashSet::new();
        let (mut most, mut rising) = (0, 0);
        for k in 0..600 {
            let all = shells(f64::from(k) * 0.1);
            most = most.max(all.len());
            for s in &all {
                assert!(s.at.x.abs() <= 8.0 && (-10.0..=0.0).contains(&s.at.y));
                match s.age {
                    Some(age) => {
                        assert!((0.0..=1.0).contains(&age));
                        shapes.insert(s.shape);
                    }
                    None => rising += 1,
                }
            }
        }
        assert_eq!(shapes.len(), SHAPES.len(), "every kind is seen in a minute");
        assert!((2..=5).contains(&most), "{most} at once");
        assert!(rising > 100);
        assert_eq!(shells(12.3), shells(12.3));
    }

    #[test]
    fn every_picture_fits_its_sheet() {
        for all in [things_sheet(), sparks_sheet()] {
            assert!(!all.keys().is_empty());
            for (k, slot) in all.keys() {
                assert!(slot.is_some(), "{k:?}");
            }
        }
    }
}
