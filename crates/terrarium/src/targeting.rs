//! Turning power-bar choices and map clicks into sim commands. Pure logic,
//! so it is tested without a window.

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::prelude::vec2;
    use terrarium_core::SimConfig;
    use terrarium_core::player::{Command, Outcome, PowerKind, Rejection};

    #[test]
    fn instant_powers_fire_without_arming() {
        let mut t = Targeting::default();
        assert_eq!(t.select(PowerKind::Cache), Some(Command::DropCache));
        assert_eq!(t.select(PowerKind::Bless), Some(Command::BlessHarvest));
        assert_eq!(t.select(PowerKind::Traveler), Some(Command::SendTraveler));
        assert_eq!(t.armed(), None);
    }

    #[test]
    fn targeted_powers_arm_then_fire_on_each_click() {
        let mut t = Targeting::default();
        assert_eq!(t.select(PowerKind::Terraform), None);
        assert_eq!(t.armed(), Some(PowerKind::Terraform));
        assert_eq!(
            t.click(Some(5), false),
            Some(Command::Terraform { tile: 5, raise: true })
        );
        assert_eq!(
            t.click(Some(6), true),
            Some(Command::Terraform { tile: 6, raise: false })
        );
        assert_eq!(t.armed(), Some(PowerKind::Terraform), "stays armed");

        assert_eq!(t.select(PowerKind::Forest), None);
        assert_eq!(t.click(Some(9), true), Some(Command::PlantForest { tile: 9 }));
    }

    #[test]
    fn reselecting_or_cancelling_disarms() {
        let mut t = Targeting::default();
        t.select(PowerKind::Forest);
        assert_eq!(t.select(PowerKind::Forest), None);
        assert_eq!(t.armed(), None);
        t.select(PowerKind::Terraform);
        t.cancel();
        assert_eq!(t.armed(), None);
        assert_eq!(t.click(Some(1), false), None, "unarmed clicks do nothing");
    }

    #[test]
    fn instant_power_disarms_a_targeted_one() {
        let mut t = Targeting::default();
        t.select(PowerKind::Terraform);
        assert_eq!(t.select(PowerKind::Cache), Some(Command::DropCache));
        assert_eq!(t.armed(), None);
    }

    #[test]
    fn clicks_off_the_map_do_nothing() {
        let mut t = Targeting::default();
        t.select(PowerKind::Terraform);
        assert_eq!(t.click(None, false), None);
    }

    #[test]
    fn tile_at_maps_world_points_inside_the_map() {
        assert_eq!(tile_at(vec2(3.5, 2.2), 10, 10), Some(23));
        assert_eq!(tile_at(vec2(0.0, 0.0), 10, 10), Some(0));
        assert_eq!(tile_at(vec2(-0.1, 2.0), 10, 10), None);
        assert_eq!(tile_at(vec2(10.0, 2.0), 10, 10), None);
        assert_eq!(tile_at(vec2(2.0, 10.0), 10, 10), None);
    }

    #[test]
    fn brush_radius_matches_config() {
        let cfg = SimConfig::embedded().unwrap();
        assert_eq!(
            brush_radius(PowerKind::Terraform, &cfg),
            Some(cfg.powers.terraform.radius)
        );
        assert_eq!(
            brush_radius(PowerKind::Forest, &cfg),
            Some(cfg.powers.forest.radius)
        );
        assert_eq!(brush_radius(PowerKind::Cache, &cfg), None);
    }

    #[test]
    fn notices_explain_rejections_and_arrivals() {
        let out = |power, result| Outcome {
            serial: 1,
            power,
            result,
        };
        assert_eq!(
            notice_for(&out(PowerKind::Cache, Err(Rejection::NotEnoughInfluence))),
            Some(Rejection::NotEnoughInfluence.message())
        );
        assert!(notice_for(&out(PowerKind::Traveler, Ok(()))).is_some());
        assert_eq!(notice_for(&out(PowerKind::Terraform, Ok(()))), None);
    }
}
