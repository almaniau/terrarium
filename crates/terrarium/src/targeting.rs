//! The land tools: turning map clicks into sim commands. Pure logic,
//! so it is tested without a window.

use macroquad::prelude::*;
use terrarium_core::player::{Command, Outcome, PowerKind, Rejection};
use terrarium_core::{SimConfig, SimState};

use crate::camera::Camera;

const RAISE: Color = Color::new(0.55, 0.92, 0.45, 0.9);
const LOWER: Color = Color::new(0.40, 0.70, 1.00, 0.9);
const PLANT: Color = Color::new(0.30, 0.75, 0.35, 0.9);
const CANT: Color = Color::new(0.95, 0.35, 0.30, 0.9);
const BLESSED: Color = Color::new(0.98, 0.84, 0.36, 0.35);

/// The tools that change the land, from the shop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    Raise,
    Lower,
    Forest,
}

pub const TOOLS: [Tool; 3] = [Tool::Raise, Tool::Lower, Tool::Forest];

impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Tool::Raise => "Raise land",
            Tool::Lower => "Lower land",
            Tool::Forest => "Plant trees",
        }
    }

    pub fn power(self) -> PowerKind {
        match self {
            Tool::Raise | Tool::Lower => PowerKind::Terraform,
            Tool::Forest => PowerKind::Forest,
        }
    }

    /// With Shift, raising and lowering trade places.
    fn turned(self, alt: bool) -> Tool {
        match (self, alt) {
            (Tool::Raise, true) => Tool::Lower,
            (Tool::Lower, true) => Tool::Raise,
            _ => self,
        }
    }
}

/// The tool in hand, if any: the next map click uses it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Targeting {
    armed: Option<Tool>,
}

impl Targeting {
    pub fn armed(&self) -> Option<Tool> {
        self.armed
    }

    /// Take a tool in hand, or put it back if it is there already.
    pub fn select(&mut self, tool: Tool) {
        self.armed = (self.armed != Some(tool)).then_some(tool);
    }

    pub fn cancel(&mut self) {
        self.armed = None;
    }

    /// A map click on `tile` (None = off the map). The tool stays in hand.
    pub fn click(&mut self, tile: Option<u32>, alt: bool) -> Option<Command> {
        let tile = tile?;
        Some(match self.armed?.turned(alt) {
            Tool::Raise => Command::Terraform { tile, raise: true },
            Tool::Lower => Command::Terraform { tile, raise: false },
            Tool::Forest => Command::PlantForest { tile },
        })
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

/// Brush radius in tiles.
pub fn brush_radius(tool: Tool, cfg: &SimConfig) -> u32 {
    match tool.power() {
        PowerKind::Forest => cfg.powers.forest.radius,
        _ => cfg.powers.terraform.radius,
    }
}

/// Text to show for a command's outcome. The map says the rest, except a
/// newcomer who may land off screen, or finds no shore to land on.
pub fn notice_for(o: &Outcome) -> Option<&'static str> {
    match o.result {
        Err(r @ Rejection::NoReachableCoast) => Some(r.message()),
        Ok(()) if o.power == PowerKind::Traveler => Some("A traveler has landed on the shore."),
        _ => None,
    }
}

fn tile_center(tile: u32, w: u32) -> Vec2 {
    vec2((tile % w) as f32 + 0.5, (tile / w) as f32 + 0.5)
}

/// Brush preview under the cursor for the tool in hand. Red when it cannot
/// be afforded.
pub fn draw_brush(
    sim: &SimState,
    cfg: &SimConfig,
    t: &Targeting,
    cam: &Camera,
    screen: Vec2,
    tile: u32,
    alt: bool,
) {
    let Some(tool) = t.armed() else {
        return;
    };
    let r = brush_radius(tool, cfg);
    let color = match tool.turned(alt) {
        _ if sim.overseer.sprigs() < cfg.powers.cost(tool.power()) => CANT,
        Tool::Forest => PLANT,
        Tool::Lower => LOWER,
        Tool::Raise => RAISE,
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

    #[test]
    fn a_tool_stays_in_hand_until_it_is_put_back() {
        let mut t = Targeting::default();
        assert_eq!(t.click(Some(5), false), None);
        t.select(Tool::Raise);
        let raise = |raise| Some(Command::Terraform { tile: 5, raise });
        assert_eq!(t.click(Some(5), false), raise(true));
        assert_eq!(t.click(Some(5), true), raise(false), "Shift lowers");
        assert_eq!(t.click(None, false), None);
        assert_eq!(t.armed(), Some(Tool::Raise));
        t.select(Tool::Lower);
        assert_eq!(t.click(Some(5), false), raise(false));
        assert_eq!(t.click(Some(5), true), raise(true));
        t.select(Tool::Forest);
        let plant = Some(Command::PlantForest { tile: 5 });
        assert_eq!(t.click(Some(5), false), plant);
        assert_eq!(t.click(Some(5), true), plant);
        t.select(Tool::Forest);
        assert_eq!(t.armed(), None);
        t.select(Tool::Raise);
        t.cancel();
        assert_eq!(t.armed(), None);
    }

    #[test]
    fn tiles_under_points() {
        assert_eq!(tile_at(vec2(3.5, 2.2), 10, 10), Some(23));
        assert_eq!(tile_at(vec2(-0.1, 2.0), 10, 10), None);
        assert_eq!(tile_at(vec2(10.0, 2.0), 10, 10), None);
        assert_eq!(tile_at(vec2(3.0, 10.0), 10, 10), None);
    }

    #[test]
    fn every_tool_has_a_brush_and_a_price() {
        let cfg = SimConfig::embedded().unwrap();
        for tool in TOOLS {
            assert!(brush_radius(tool, &cfg) > 0);
            assert!(cfg.powers.cost(tool.power()) > 0);
        }
    }

    #[test]
    fn only_newcomers_are_announced() {
        let out = |power, result| Outcome {
            serial: 1,
            power,
            result,
        };
        let said = |power, result| notice_for(&out(power, result));
        assert!(said(PowerKind::Traveler, Ok(())).is_some());
        assert!(said(PowerKind::Traveler, Err(Rejection::NoReachableCoast)).is_some());
        assert_eq!(said(PowerKind::Terraform, Ok(())), None);
        assert_eq!(
            said(PowerKind::Forest, Err(Rejection::NotEnoughSprigs)),
            None
        );
    }
}
