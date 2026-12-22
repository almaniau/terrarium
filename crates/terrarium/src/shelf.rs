#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Parts;
    use crate::ui::tests::{WINDOWS, inside, parts};
    use terrarium_core::camp;

    fn town() -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        sim.overseer.grant(5_000, &cfg.economy);
        (cfg, sim)
    }

    /// Where to point to put a `kind` on `tile`.
    fn over(sim: &SimState, kind: BuildingKind, tile: u32) -> Vec2 {
        let w = sim.world.width();
        let (wide, tall) = camp::size(kind);
        let (x, y) = ((tile % w) as f32, (tile / w) as f32 + 1.0);
        vec2(x + wide as f32 * 0.5, y - tall as f32 * 0.5)
    }

    fn site(sim: &mut SimState, kind: BuildingKind, cfg: &SimConfig) -> u32 {
        let (camp, w) = (sim.camp.tile, sim.world.width());
        let near = (0..40 * w).map(|k| camp - 20 * w + k);
        let mut near = near.filter(|&t| camp::chebyshev(w, t, camp) < 20);
        near.find(|&t| sim.can_build(kind, t, None, cfg).is_ok())
            .unwrap()
    }

    /// A town with a finished well, and its id.
    fn with_well() -> (SimConfig, SimState, u32) {
        let (cfg, mut sim) = town();
        let tile = site(&mut sim, BuildingKind::Well, &cfg);
        let id = sim.build(BuildingKind::Well, tile, &cfg).unwrap();
        while !sim.buildings.iter().any(|b| b.id == id && b.complete()) {
            sim.step(&cfg);
        }
        (cfg, sim, id)
    }

    #[test]
    fn a_building_is_taken_from_the_shelf_and_put_down_once() {
        for kind in BUILDINGS {
            let (cfg, mut sim) = town();
            let mut shelf = Shelf::default();
            assert_eq!(shelf.spots(), [Spot::Build, Spot::Invite]);
            assert_eq!(shelf.press(Spot::Build, &sim, &cfg), None);
            assert_eq!(shelf.spots().len(), 4);
            shelf.press(Spot::Kind(kind), &sim, &cfg);
            assert_eq!(shelf.held(), Some(Held::New(kind)));
            let tile = site(&mut sim, kind, &cfg);
            let at = over(&sim, kind, tile);
            let aim = shelf.aim(at, &mut sim, &cfg).unwrap();
            assert_eq!((aim.kind, aim.tile, aim.can), (kind, tile, Ok(())));
            let (had, n) = (sim.overseer.sprigs(), sim.buildings.len());
            shelf.put(at, &mut sim, &cfg);
            assert_eq!(sim.buildings.len(), n + 1);
            let price = kind.cost(&cfg.buildings).price;
            assert_eq!(sim.overseer.sprigs(), had - price);
            assert_eq!(shelf.held(), None);
            assert!(shelf.building(), "the shelf stays open");
        }
    }

    #[test]
    fn where_it_does_not_fit_it_stays_in_hand() {
        let (cfg, mut sim) = town();
        let mut shelf = Shelf::default();
        shelf.press(Spot::Build, &sim, &cfg);
        shelf.press(Spot::Kind(BuildingKind::Well), &sim, &cfg);
        let fire = over(&sim, BuildingKind::Well, sim.camp.tile);
        assert!(shelf.aim(fire, &mut sim, &cfg).unwrap().can.is_err());
        let (had, n) = (sim.overseer.sprigs(), sim.buildings.len());
        shelf.put(fire, &mut sim, &cfg);
        assert_eq!((sim.overseer.sprigs(), sim.buildings.len()), (had, n));
        assert_eq!(shelf.held(), Some(Held::New(BuildingKind::Well)));
        assert_eq!(shelf.aim(vec2(-3.0, 4.0), &mut sim, &cfg), None);
    }

    #[test]
    fn what_cannot_be_paid_stays_on_the_shelf() {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        let mut shelf = Shelf::default();
        shelf.press(Spot::Build, &sim, &cfg);
        let dear = BuildingKind::Storehouse;
        assert!(!ready(Spot::Kind(dear), &sim, &cfg));
        shelf.press(Spot::Kind(dear), &sim, &cfg);
        assert_eq!(shelf.held(), None);
    }

    #[test]
    fn a_house_is_picked_up_and_set_down_somewhere_else() {
        let (cfg, mut sim, id) = with_well();
        let well = BuildingKind::Well;
        let mut shelf = Shelf::default();
        assert!(!shelf.lift(id, &sim, &cfg), "only while building");
        shelf.press(Spot::Build, &sim, &cfg);
        assert!(shelf.lift(id, &sim, &cfg));
        assert_eq!(shelf.held(), Some(Held::Moving(id)));
        assert_eq!(shelf.lifted(), Some(id));
        let to = site(&mut sim, well, &cfg);
        let had = sim.overseer.sprigs();
        shelf.put(over(&sim, well, to), &mut sim, &cfg);
        assert_eq!(shelf.held(), None);
        assert_eq!(sim.buildings.iter().find(|b| b.id == id).unwrap().tile, to);
        assert_eq!(sim.overseer.sprigs(), had - cfg.buildings.move_price);
    }

    #[test]
    fn a_site_cannot_be_picked_up() {
        let (cfg, mut sim) = town();
        let tile = site(&mut sim, BuildingKind::Well, &cfg);
        let id = sim.build(BuildingKind::Well, tile, &cfg).unwrap();
        let mut shelf = Shelf::default();
        shelf.press(Spot::Build, &sim, &cfg);
        assert!(!shelf.lift(id, &sim, &cfg));
    }

    #[test]
    fn esc_puts_back_one_thing_at_a_time() {
        let (cfg, sim) = town();
        let mut shelf = Shelf::default();
        shelf.press(Spot::Build, &sim, &cfg);
        shelf.press(Spot::Kind(BuildingKind::Hut), &sim, &cfg);
        assert!(shelf.back());
        assert_eq!(shelf.held(), None);
        assert!(shelf.building());
        assert!(shelf.back());
        assert!(!shelf.building());
        assert!(!shelf.back());
    }

    #[test]
    fn inviting_sends_for_a_traveler_when_one_can_come() {
        let (cfg, mut sim) = town();
        let mut shelf = Shelf::default();
        assert!(ready(Spot::Invite, &sim, &cfg));
        let cmd = shelf.press(Spot::Invite, &sim, &cfg);
        assert_eq!(cmd, Some(Command::SendTraveler));
        sim.command(Command::SendTraveler);
        sim.step(&cfg);
        assert!(!ready(Spot::Invite, &sim, &cfg), "one at a time");
        assert_eq!(shelf.press(Spot::Invite, &sim, &cfg), None);
    }

    #[test]
    fn a_well_in_hand_shows_the_fields_it_would_water() {
        let (cfg, mut sim) = town();
        let farm = site(&mut sim, BuildingKind::Farm, &cfg);
        let id = sim.build(BuildingKind::Farm, farm, &cfg).unwrap();
        while !sim.buildings.iter().any(|b| b.id == id && b.complete()) {
            sim.step(&cfg);
        }
        let near = waters(farm, &sim, &cfg);
        assert!(near.len() as u32 >= cfg.buildings.farm_min_fields);
        let w = sim.world.width();
        let far = farm - w * (cfg.buildings.crops.well_radius + 5);
        assert!(!near.iter().any(|t| waters(far, &sim, &cfg).contains(t)));
    }

    #[test]
    fn everything_on_the_shelf_fits_and_is_told_apart() {
        for season in [Season::Summer, Season::Winter] {
            let mut seen: Vec<Canvas> = Vec::new();
            for spot in [&FRONT[..], &STOCK[..]].concat() {
                let c = model(spot, season);
                let (w, h) = (crate::ui::SPOT_W, crate::ui::PLANK);
                assert!(c.w <= w - 4 && c.h <= h + 2, "{spot:?} {}x{}", c.w, c.h);
                assert!(seen.iter().all(|o| o.rgba() != c.rgba()), "{spot:?}");
                seen.push((*c).clone());
            }
        }
    }

    #[test]
    fn a_name_is_a_name_and_stays_on_the_screen() {
        for (screen, s) in WINDOWS {
            for n in [2, 4] {
                let p = Parts {
                    shelf: n,
                    ..parts()
                };
                let l = Layout::new(screen, s, &p);
                let whole = Rect::new(0.0, 0.0, screen.x, screen.y);
                let spots = if n == 2 { &FRONT[..] } else { &STOCK[..] };
                for (i, &spot) in spots.iter().enumerate() {
                    let plate = Plate::new(spot_name(spot), false);
                    let f = plate.over(&l, i).unwrap();
                    assert!(inside(&f.rect(), &whole), "{screen} {spot:?}");
                    assert!(!spot_name(spot).contains(' '), "one word");
                }
            }
        }
    }
}
