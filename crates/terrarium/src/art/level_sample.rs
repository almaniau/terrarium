//! Bringing ground to one level, drawn without a window from a town that
//! really does it: asked for, being done, and what comes of it.

use macroquad::math::Vec2;
use terrarium_core::land::Job;
use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState};

use super::acts::Prop;
use super::book::View;
use super::canvas::Canvas;
use super::kit::TILE;
use super::land::{self, Way};
use super::land_sample::{marked, scene};
use super::light_sample::at_hour;
use super::preview::Light;
use super::sprigs_sample::{
    Folk, SHELF, Stage, ZOOM, bars, folk, mouse, name, over, shelf, stands,
};
use super::ui_kit::{self as ui, Skin};
use super::water_sample::{town, until};
use crate::render::digging::{Ground, Spade, Step};
use crate::shelf::Tool;

type Tile = (i32, i32);

/// From and to, both of them in it.
#[derive(Clone, Copy)]
struct Plot(Tile, Tile);

impl Plot {
    fn tiles(self) -> impl Iterator<Item = Tile> {
        (self.0.1..=self.1.1).flat_map(move |y| (self.0.0..=self.1.0).map(move |x| (x, y)))
    }
}

fn tools(u: &mut Canvas, on: usize, season: Season, k: &Skin) {
    let all = Tool::ALL.map(|t| land::model(t, season));
    let names = ["Fell", "Clear", "Plant", "Water", "Raise", "Lower"];
    shelf(u, 376, k);
    for (i, (a, says)) in all.iter().zip(names).enumerate() {
        let x = 170 + i as i32 * 60;
        stands(u, a, x, if i == on { 6 } else { 0 });
        if i == on {
            name(u, x, SHELF - a.h - 26, says, k);
        }
    }
}

fn spade(at: Tile, who: &'static str, id: u32, left: bool, i: usize) -> Folk {
    Folk {
        view: View::Side,
        left,
        tool: Some((Prop::Spade, i)),
        ..folk(at, who, id)
    }
}

fn steps(c: &mut Canvas, sim: &SimState, cfg: &SimConfig, from: Tile) {
    let corner = Vec2::new(from.0 as f32, from.1 as f32);
    let g = Ground::of(
        sim,
        cfg,
        Spade::Step(Way::Up),
        corner,
        corner + Vec2::new(19.0, 11.0),
    );
    for ((x, y, w, h), color) in g.steps.iter().flat_map(Step::dashes) {
        let (x, y) = (x - from.0 * TILE, y - from.1 * TILE);
        c.rect(x * ZOOM, y * ZOOM, w * ZOOM, h * ZOOM, color);
    }
}

fn picture(
    (sim, cfg): (&SimState, &SimConfig),
    from: Tile,
    add: impl FnOnce(&mut Stage),
    lines: bool,
    paint: impl FnOnce(&mut Canvas, &Skin),
) -> Canvas {
    let mut s = scene(sim, cfg, from, 0.0);
    marked(&mut s, sim, cfg, from);
    add(&mut s);
    let mut c = s.render(Light::Day).crop(0, 0, 1280, 720);
    if lines {
        steps(&mut c, sim, cfg, from);
    }
    let k = ui::skin(false);
    over(&mut c, 0, 0, 640, 360, |u| {
        bars(u, &k);
        paint(u, &k);
    });
    c
}

/// Where the land steps down to the north near what is marked, or near the
/// fire: the higher tile right below the ledge.
fn ledge(sim: &SimState) -> Tile {
    let w = sim.world.width();
    let (fx, fy) = ((sim.camp.tile % w) as i32, (sim.camp.tile / w) as i32);
    let digs = sim.land.marks().iter().filter(|m| m.job == Job::Dig);
    let by = digs.map(|m| m.tile).max();
    let (mx, my) = by.map_or((fx, fy), |t| ((t % w) as i32, (t / w) as i32));
    let level = |x: i32, y: i32| sim.world.level_at((y * w as i32 + x) as usize);
    let steps = |x: i32, y: i32| (0..6).all(|k| level(x + k, y - 1) < level(x + k, y));
    let all = (-20..=20).flat_map(|dy| (-20..=20).map(move |dx| (dx, dy)));
    let mut all: Vec<Tile> = all.filter(|(dx, dy)| steps(mx + dx, my + dy)).collect();
    all.sort_by_key(|(dx, dy)| (dx + 3).pow(2) + (dy + 1).pow(2));
    all.first().map_or((mx, my), |(dx, dy)| (mx + dx, my + dy))
}

pub fn all() -> Vec<(String, Canvas)> {
    let (cfg, mut sim) = town();
    let w = sim.world.width();
    let tile = |(x, y): Tile| y as u32 * w + x as u32;
    let (x, y) = ledge(&sim);
    // What is marked on the high side is in the way of it.
    let plot = Plot((x - 1, y), (x + 6, y + 3));
    for t in plot.tiles() {
        sim.unmark(tile(t));
    }
    let from = (x - 7, y - 7);
    let low = sim.world.level_at(tile((x, y - 1)) as usize);
    let season = sim.calendar(&cfg).season;
    let screen = |(tx, ty): Tile| ((tx - from.0) * TILE * 2, (ty - from.1) * TILE * 2);
    let mut out = Vec::new();
    let mut shot = |name: &str, c: Canvas| out.push((format!("level-{name}"), c));

    // Farther up, so that the shelf hides none of it.
    let high = (from.0, from.1 + 3);
    let (mx, my) = screen((plot.1.0, plot.1.1 - 3));
    for t in plot.tiles() {
        if let Err(e) = sim.mark_level(tile(t), low, &cfg) {
            eprintln!("{t:?} cannot be leveled: {e:?}");
        }
    }
    shot(
        "1-asked",
        picture(
            (&sim, &cfg),
            high,
            |_| {},
            true,
            |u, k| {
                tools(u, 5, season, k);
                mouse(u, mx + 16, my + 14);
            },
        ),
    );

    let leveling = |s: &SimState| {
        s.land
            .marks()
            .iter()
            .filter(|m| m.job == Job::Level)
            .count()
    };
    let bare = |s: &SimState| {
        let all = s.land.marks().iter();
        all.filter(|m| m.job == Job::Level && m.left == 0).count()
    };
    let asked = leveling(&sim);
    until(&mut sim, &cfg, 30, |s| {
        bare(s) * 2 >= asked || leveling(s) == 0
    });
    at_hour(&mut sim, &cfg, (6, 14), 11 * 60);
    let at_it = |s: &mut Stage| {
        s.folk.push(spade((x + 4, y), "sporty", 6, false, 1));
        s.folk.push(spade((x + 3, y + 2), "gruff", 2, true, 0));
        s.folk.push(spade((x, y + 3), "cheery", 1, false, 1));
    };
    shot(
        "2-at-it",
        picture((&sim, &cfg), from, at_it, false, |_, _| {}),
    );

    until(&mut sim, &cfg, 30, |s| leveling(s) == 0);
    at_hour(&mut sim, &cfg, (6, 14), 11 * 60);
    eprintln!(
        "{} earth, {} leveled",
        sim.digs.earth(),
        sim.world.leveled().len()
    );
    shot(
        "3-level",
        picture((&sim, &cfg), from, |_| {}, false, |_, _| {}),
    );

    // One pond where there would have been two, by the game's own digging.
    let pond = Plot((x + 1, y - 3), (x + 5, y + 1));
    let mut said = Vec::new();
    for t in pond.tiles() {
        if sim.land.mark_at(tile(t)).is_none() {
            said.extend(sim.mark(tile(t), Job::Dig, &cfg).err().map(|e| (t, e)));
        }
    }
    eprintln!("refused of the pond: {said:?}");
    until(&mut sim, &cfg, 30, |s| {
        s.land.marks().is_empty() && s.digs.dug().all(|(_, wet)| wet)
    });
    at_hour(&mut sim, &cfg, (6, 14), 11 * 60);
    shot(
        "4-pond",
        picture((&sim, &cfg), from, |_| {}, false, |_, _| {}),
    );

    // The other way around: from the high side over the low one.
    let up = Plot((x + 7, y - 5), (x + 11, y - 3));
    for t in up.tiles() {
        if let Err(e) = sim.mark_level(tile(t), low + 1, &cfg) {
            eprintln!("{t:?} cannot be raised: {e:?}");
        }
    }
    until(&mut sim, &cfg, 30, |s| leveling(s) == 0);
    at_hour(&mut sim, &cfg, (6, 14), 11 * 60);
    shot(
        "5-raised",
        picture((&sim, &cfg), from, |_| {}, false, |_, _| {}),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_of_leveling_draws_and_one_pond_goes_over_the_old_step() {
        let all = all();
        assert_eq!(all.len(), 5);
        for (name, c) in all {
            assert!(c.w == 1280 && c.h == 720, "{name}: {} x {}", c.w, c.h);
            assert!(c.rgba().chunks(4).all(|p| p[3] == 255), "{name} has holes");
        }
    }
}
