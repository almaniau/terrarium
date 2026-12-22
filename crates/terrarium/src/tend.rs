#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{WINDOWS, inside};
    use terrarium_core::build::Garden;
    use terrarium_core::camp;

    /// A town with a finished home there is room for a garden by, and its id.
    fn town() -> (SimConfig, SimState, u32) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        for _ in 0..100_000 {
            sim.step(&cfg);
            let home = |b: &&Building| b.kind == BuildingKind::Hut && b.complete();
            let id = sim.buildings.iter().find(home).map(|b| b.id);
            if let Some(id) = id
                && sim.garden_site(id, &cfg).is_some()
            {
                sim.overseer.grant(5_000, &cfg.economy);
                return (cfg, sim, id);
            }
        }
        panic!("no home was built");
    }

    const SCREEN: Vec2 = vec2(1280.0, 720.0);

    fn yard(t: &mut Tend, id: u32, sim: &mut SimState, cfg: &SimConfig) -> Yard {
        let f = t.facts(id, sim, cfg).unwrap();
        Yard::new(&f, t.painting(), (vec2(640.0, 400.0), 4.0), SCREEN, 2.0)
    }

    fn click(t: &mut Tend, what: Button, id: u32, sim: &mut SimState, cfg: &SimConfig) {
        let y = yard(t, id, sim, cfg);
        let at = y.spot(what).unwrap().center();
        assert_eq!(y.pointed(at), Some(what));
        t.press(id, y.press(at).unwrap(), sim, cfg);
    }

    #[test]
    fn each_thing_beside_a_home_does_what_it_shows_and_then_is_gone() {
        for what in [Upgrade::Bigger, Upgrade::Hearth, Upgrade::Garden] {
            let (cfg, mut sim, id) = town();
            let mut t = Tend::default();
            let shown = t
                .facts(id, &mut sim, &cfg)
                .unwrap()
                .preview(Button::Do(what))
                .unwrap();
            let had = sim.overseer.sprigs();
            click(&mut t, Button::Do(what), id, &mut sim, &cfg);
            assert_eq!(sim.overseer.sprigs(), had - what.price(&cfg.buildings));
            let now = home_look(&sim, id);
            assert_eq!(now, shown.home, "what was shown is what was bought");
            let plot = sim.garden_tiles(id).first().copied();
            assert_eq!(plot, shown.garden, "and where it was shown");
            let y = yard(&mut t, id, &mut sim, &cfg);
            assert!(y.spot(Button::Do(what)).is_none());
            assert!(y.spot(Button::Brush).is_some());
        }
    }

    #[test]
    fn the_brush_opens_the_paint_and_esc_closes_it() {
        let (cfg, mut sim, id) = town();
        let mut t = Tend::default();
        click(&mut t, Button::Brush, id, &mut sim, &cfg);
        assert!(t.painting());
        let y = yard(&mut t, id, &mut sim, &cfg);
        let pots = (0..5).map(|c| Button::Do(Upgrade::Roof(c)));
        let pots = pots.chain((0..5).map(|c| Button::Do(Upgrade::Door(c))));
        assert!(pots.into_iter().all(|p| y.spot(p).is_some()));
        assert!(y.spot(Button::Do(Upgrade::Bigger)).is_none());
        click(&mut t, Button::Do(Upgrade::Roof(3)), id, &mut sim, &cfg);
        click(&mut t, Button::Do(Upgrade::Door(1)), id, &mut sim, &cfg);
        assert_eq!((sim.estate.lot(id).roof, sim.estate.lot(id).door), (3, 1));
        assert!(t.painting(), "the pots stay out");
        let had = sim.overseer.sprigs();
        click(&mut t, Button::Do(Upgrade::Roof(3)), id, &mut sim, &cfg);
        assert_eq!(sim.overseer.sprigs(), had, "the color it has is free");
        assert!(t.back());
        assert!(!t.painting());
        assert!(!t.back());
    }

    #[test]
    fn what_cannot_be_paid_is_shown_but_not_done() {
        let (cfg, mut sim, id) = town();
        sim.overseer = SimState::new(42, &cfg).unwrap().overseer;
        let mut t = Tend::default();
        let lot = sim.estate.lot(id);
        let y = yard(&mut t, id, &mut sim, &cfg);
        let bigger = Button::Do(Upgrade::Bigger);
        assert!(cfg.buildings.homes.bigger > sim.overseer.sprigs());
        assert_eq!(y.price(bigger), Some((180, false)));
        assert!(
            t.facts(id, &mut sim, &cfg)
                .unwrap()
                .preview(bigger)
                .is_some()
        );
        click(&mut t, bigger, id, &mut sim, &cfg);
        assert_eq!(sim.estate.lot(id), lot);
    }

    #[test]
    fn only_a_finished_home_is_tended() {
        let (cfg, mut sim, id) = town();
        let mut t = Tend::default();
        assert!(t.facts(id, &mut sim, &cfg).is_some());
        assert!(t.facts(9_999, &mut sim, &cfg).is_none());
        let b = sim.buildings.iter_mut().find(|b| b.id == id).unwrap();
        b.progress = 0;
        assert!(t.facts(id, &mut sim, &cfg).is_none());
        b_kind(&mut sim, id, BuildingKind::Well);
        assert!(t.facts(id, &mut sim, &cfg).is_none());
    }

    fn b_kind(sim: &mut SimState, id: u32, kind: BuildingKind) {
        let b = sim.buildings.iter_mut().find(|b| b.id == id).unwrap();
        (b.kind, b.progress) = (kind, b.required);
    }

    #[test]
    fn beds_show_how_many_sleep_there_and_who() {
        let (cfg, mut sim, id) = town();
        for _ in 0..5_000 {
            sim.step(&cfg);
        }
        let mut t = Tend::default();
        let f = t.facts(id, &mut sim, &cfg).unwrap();
        let b = sim.buildings.iter().find(|b| b.id == id).unwrap();
        assert_eq!(f.beds.len(), 2);
        assert_eq!(f.beds.iter().flatten().count(), b.residents.len());
        let y = yard(&mut t, id, &mut sim, &cfg);
        let first = y.bed(0).center();
        let who = sim.villager(b_first(&sim, id)).unwrap();
        assert_eq!(y.sleeper(first), Some(who.name.as_str()));
        sim.improve(id, Upgrade::Bigger, &cfg).unwrap();
        assert_eq!(t.facts(id, &mut sim, &cfg).unwrap().beds.len(), 4);
    }

    fn b_first(sim: &SimState, id: u32) -> u32 {
        sim.buildings.iter().find(|b| b.id == id).unwrap().residents[0]
    }

    #[test]
    fn everything_stays_on_the_screen_and_apart_wherever_the_home_is() {
        let (cfg, mut sim, id) = town();
        let mut t = Tend::default();
        for paint in [false, true] {
            if paint {
                click(&mut t, Button::Brush, id, &mut sim, &cfg);
            }
            let f = t.facts(id, &mut sim, &cfg).unwrap();
            for (screen, s) in WINDOWS {
                let whole = Rect::new(0.0, 0.0, screen.x, screen.y);
                for texel in [0.5, 2.0, 4.0, 6.0] {
                    for (fx, fy) in [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0), (0.0, 1.0)] {
                        let foot = screen * vec2(fx, fy);
                        let y = Yard::new(&f, paint, (foot, texel), screen, s);
                        let all = y.spots();
                        assert!(!all.is_empty());
                        for (i, a) in all.iter().enumerate() {
                            assert!(inside(a, &whole), "{screen} {texel} {foot} {a:?}");
                            for b in &all[i + 1..] {
                                assert!(!a.overlaps(b), "{a:?} and {b:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_garden_is_shown_where_it_will_be_dug() {
        let (cfg, mut sim, id) = town();
        let mut t = Tend::default();
        let f = t.facts(id, &mut sim, &cfg).unwrap();
        let p = f.preview(Button::Do(Upgrade::Garden)).unwrap();
        let b = sim.buildings.iter().find(|b| b.id == id).unwrap();
        let near = camp::chebyshev(sim.world.width(), p.garden.unwrap(), b.tile);
        assert!(near <= 2);
        assert_eq!(sim.estate.lot(id).garden, Garden::None, "only shown");
    }
}
