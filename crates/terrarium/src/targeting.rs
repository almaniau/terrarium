//! Turning power-bar choices and map clicks into sim commands. Pure logic,
//! so it is tested without a window.

use macroquad::prelude::*;
use terrarium_core::player::{Command, Outcome, PowerKind};
use terrarium_core::{SimConfig, SimState};

use crate::camera::Camera;

const RAISE: Color = Color::new(0.55, 0.92, 0.45, 0.9);
const LOWER: Color = Color::new(0.40, 0.70, 1.00, 0.9);
const PLANT: Color = Color::new(0.30, 0.75, 0.35, 0.9);
const CANT: Color = Color::new(0.95, 0.35, 0.30, 0.9);
const BLESSED: Color = Color::new(0.98, 0.84, 0.36, 0.35);

/// Which aimed power, if any, the next map click uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Targeting {
    armed: Option<PowerKind>,
}

impl Targeting {
    pub fn armed(&self) -> Option<PowerKind> {
        self.armed
    }

    /// A power was chosen from the bar or by key. Aimed powers arm (or
    /// disarm, if already armed); the rest return their command at once.
    pub fn select(&mut self, kind: PowerKind) -> Option<Command> {
        let cmd = match kind {
            PowerKind::Terraform | PowerKind::Forest => {
                self.armed = (self.armed != Some(kind)).then_some(kind);
                return None;
            }
            PowerKind::Cache => Command::DropCache,
            PowerKind::Bless => Command::BlessHarvest,
            PowerKind::Traveler => Command::SendTraveler,
        };
        self.armed = None;
        Some(cmd)
    }

    pub fn cancel(&mut self) {
        self.armed = None;
    }

    /// A map click on `tile` (None = off the map). `alt` lowers land
    /// instead of raising it. The power stays armed for repeated use.
    pub fn click(&mut self, tile: Option<u32>, alt: bool) -> Option<Command> {
        let tile = tile?;
        match self.armed? {
            PowerKind::Terraform => Some(Command::Terraform { tile, raise: !alt }),
            PowerKind::Forest => Some(Command::PlantForest { tile }),
            _ => None,
        }
    }
}

/// The tile under a world point, if it is on the map.
pub fn tile_at(p: Vec2, w: u32, h: u32) -> Option<u32> {
    if p.x < 0.0 || p.y < 0.0 {
        return None;
    }
    let (x, y) = (p.x as u32, p.y as u32);
    (x < w && y < h).then(|| y * w + x)
}

/// Brush radius in tiles for aimed powers.
pub fn brush_radius(kind: PowerKind, cfg: &SimConfig) -> Option<u32> {
    match kind {
        PowerKind::Terraform => Some(cfg.powers.terraform.radius),
        PowerKind::Forest => Some(cfg.powers.forest.radius),
        _ => None,
    }
}

/// Text to show for a command's outcome. Successes speak for themselves on
/// the map, except a traveler who may land off screen.
pub fn notice_for(o: &Outcome) -> Option<&'static str> {
    match o.result {
        Err(r) => Some(r.message()),
        Ok(()) if o.power == PowerKind::Traveler => Some("A traveler has landed on the shore."),
        Ok(()) => None,
    }
}

fn tile_center(tile: u32, w: u32) -> Vec2 {
    vec2((tile % w) as f32 + 0.5, (tile / w) as f32 + 0.5)
}

/// Brush preview under the cursor for the armed power. Red when the power
/// cannot be afforded or is recovering.
pub fn draw_brush(
    sim: &SimState,
    cfg: &SimConfig,
    t: &Targeting,
    cam: &Camera,
    screen: Vec2,
    tile: u32,
    alt: bool,
) {
    let Some(kind) = t.armed() else {
        return;
    };
    let Some(r) = brush_radius(kind, cfg) else {
        return;
    };
    let ready = sim.player.cooldown_left(kind, sim.tick) == 0
        && sim.player.influence() >= cfg.powers.cost(kind);
    let color = match (ready, kind, alt) {
        (false, ..) => CANT,
        (true, PowerKind::Forest, _) => PLANT,
        (true, _, true) => LOWER,
        (true, _, false) => RAISE,
    };
    let c = cam.world_to_screen(tile_center(tile, sim.world.width()), screen);
    let thick = (cam.scale / 10.0).clamp(1.0, 3.0);
    draw_circle_lines(c.x, c.y, (r as f32 + 0.5) * cam.scale, thick, color);
    let half = cam.scale * 0.5;
    draw_rectangle_lines(c.x - half, c.y - half, cam.scale, cam.scale, thick, color);
}

/// Rings around lasting effects (a blessed harvest).
pub fn draw_effects(sim: &SimState, cam: &Camera, screen: Vec2) {
    for e in sim.player.effects() {
        let c = cam.world_to_screen(tile_center(e.center, sim.world.width()), screen);
        let half = (e.radius as f32 + 0.5) * cam.scale;
        let thick = (cam.scale / 8.0).clamp(1.0, 4.0);
        draw_rectangle_lines(
            c.x - half,
            c.y - half,
            2.0 * half,
            2.0 * half,
            thick,
            BLESSED,
        );
    }
}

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
            Some(Command::Terraform {
                tile: 5,
                raise: true
            })
        );
        assert_eq!(
            t.click(Some(6), true),
            Some(Command::Terraform {
                tile: 6,
                raise: false
            })
        );
        assert_eq!(t.armed(), Some(PowerKind::Terraform), "stays armed");

        assert_eq!(t.select(PowerKind::Forest), None);
        assert_eq!(
            t.click(Some(9), true),
            Some(Command::PlantForest { tile: 9 })
        );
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
