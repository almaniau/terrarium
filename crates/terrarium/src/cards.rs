#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::look_of;
    use crate::shelf::plate_w;
    use crate::ui::tests::{WINDOWS, inside, parts};
    use terrarium_core::camp::BuildingKind;
    use terrarium_core::homes::Upgrade;

    /// A town with beds to spare and Sprigs.
    fn town() -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.overseer.grant(5_000, &cfg.economy);
        for _ in 0..100_000 {
            sim.step(&cfg);
            let home = sim
                .buildings
                .iter()
                .find(|b| b.kind == BuildingKind::Hut && b.complete())
                .map(|b| b.id);
            if let Some(id) = home {
                let _ = sim.improve(id, Upgrade::Bigger, &cfg);
            }
            if sim.free_beds() >= 2 {
                return (cfg, sim);
            }
        }
        panic!("no bed was ever free");
    }

    fn cards(sim: &SimState, cfg: &SimConfig, (screen, s): (Vec2, f32)) -> Cards {
        Cards::new((sim, cfg), &Layout::new(screen, s, &parts()))
    }

    const SCREEN: (Vec2, f32) = (Vec2::new(1280.0, 720.0), 2.0);

    #[test]
    fn a_click_on_a_stamp_invites_who_is_on_the_card() {
        let (cfg, mut sim) = town();
        let all = cards(&sim, &cfg, SCREEN);
        let slot = 1;
        let stamp = all.spot(slot, On::Stamp).unwrap().center();
        assert_eq!(all.press(stamp), Some(slot));
        for on in [On::Face, On::Love(0), On::Love(1), On::Name] {
            let at = all.spot(slot, on).unwrap().center();
            assert_eq!(all.press(at), None);
            assert!(all.contains(at));
        }
        assert!(!all.contains(SCREEN.0 - 1.0));
        let look = all.look(slot).unwrap();
        let id = sim.invite(slot, &cfg).unwrap();
        assert_eq!(look_of(&sim, id), look, "the same face");
        let left = cards(&sim, &cfg, SCREEN);
        assert!(left.spot(slot, On::Stamp).is_none());
        let (was, now) = (all.spot(0, On::Stamp), left.spot(0, On::Stamp));
        assert_eq!(was, now, "the other stays where it was");
    }

    #[test]
    fn whatever_the_mouse_is_on_has_a_short_name() {
        let (cfg, mut sim) = town();
        let names = |sim: &SimState, cfg: &SimConfig| {
            let all = cards(sim, cfg, SCREEN);
            [On::Stamp, On::Face, On::Love(0), On::Name].map(|on| {
                let at = all.spot(0, on).unwrap().center();
                all.label(at).unwrap().0
            })
        };
        let card = sim.postcards(&cfg)[0].clone();
        let [stamp, face, love, name] = names(&sim, &cfg);
        assert_eq!((stamp.as_str(), face.as_str()), ("Invite", card.who.name()));
        assert_eq!(love, gift_name(card.likes[0]));
        assert!(name.contains(card.traits[0].name()));
        let mut full = cfg.clone();
        full.neighbors.town_cap = 1;
        full.neighbors.town_most = 1;
        assert_eq!(names(&sim, &full)[0], "Full town");
        for b in &mut sim.buildings {
            b.capacity = b.residents.len() as u32;
        }
        assert_eq!(names(&sim, &cfg)[0], "No free bed");
    }

    #[test]
    fn the_cards_fit_every_window_and_so_do_their_names() {
        let (cfg, sim) = town();
        for (screen, s) in WINDOWS {
            let whole = Rect::new(0.0, 0.0, screen.x, screen.y);
            let all = cards(&sim, &cfg, (screen, s));
            let [a, b] = [0, 1].map(|slot| all.card(slot).unwrap());
            assert!(!a.overlaps(&b));
            let sign = Layout::new(screen, s, &parts()).sign.rect();
            for r in [a, b] {
                assert!(inside(&r, &whole), "{screen} {r:?}");
                assert!(!r.overlaps(&sign), "{screen}");
            }
            for slot in [0, 1] {
                for on in [On::Stamp, On::Face, On::Love(0), On::Love(1), On::Name] {
                    let r = all.spot(slot, on).unwrap();
                    let (name, f) = all.label(r.center()).unwrap();
                    assert!(inside(&f.rect(), &whole), "{screen} {name}");
                    assert_eq!(f.w, plate_w(&name));
                    assert!(!f.contains(r.center()), "{name} hides what it names");
                }
            }
        }
    }

    #[test]
    fn a_card_that_cannot_be_used_looks_it() {
        let (cfg, sim) = town();
        let l = Layout::new(SCREEN.0, SCREEN.1, &parts());
        let paint = |cfg: &SimConfig| {
            let c = Cards::new((&sim, cfg), &l);
            c.show(Mouse::AWAY.at, false).paint()
        };
        let mut full = cfg.clone();
        full.neighbors.town_cap = 1;
        full.neighbors.town_most = 1;
        assert_ne!(paint(&cfg).rgba(), paint(&full).rgba());
    }
}
