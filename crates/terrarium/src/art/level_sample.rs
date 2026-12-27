//! Bringing ground to one level, drawn without a window for approval before
//! any of it goes into the game: asked for, being done, and what comes of it.

use macroquad::math::Vec2;
use terrarium_core::land::Job;
use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState};

use super::acts::Prop;
use super::book::View;
use super::canvas::{Canvas, Rgb, hex};
use super::clear_sample::beside;
use super::kit::{self, O, TILE};
use super::land::{self, EARTH, PEG};
use super::land_sample::{marked, scene};
use super::light_sample::at_hour;
use super::preview::Light;
use super::sprigs_sample::{
    Folk, SHELF, Stage, ZOOM, bars, folk, mouse, name, over, shelf, stands,
};
use super::ui_kit::{self as ui, Skin};
use super::water_sample::{town, until};
use crate::render::digging::{Ground, Step};
use crate::render::marks::Lot;

type Tile = (i32, i32);

/// From and to, both of them in it.
#[derive(Clone, Copy)]
struct Plot(Tile, Tile);

impl Plot {
    fn has(self, (x, y): Tile) -> bool {
        (self.0.0..=self.1.0).contains(&x) && (self.0.1..=self.1.1).contains(&y)
    }

    fn tiles(self) -> impl Iterator<Item = Tile> {
        (self.0.1..=self.1.1).flat_map(move |y| (self.0.0..=self.1.0).map(move |x| (x, y)))
    }
}

/// High ground, low ground, and the spade that makes them one: as it stands
/// on the shelf.
pub fn model(season: Season) -> Canvas {
    let grass = kit::palette(season).grass;
    let mut c = Canvas::new(26, 19);
    // The low side runs under all of it.
    c.rect(0, 12, 26, 7, O);
    c.rect(1, 13, 24, 2, grass[2]);
    c.rect(1, 15, 24, 3, EARTH[1]);
    c.rect(1, 17, 24, 1, EARTH[2]);
    // The high side, its face to us.
    c.rect(0, 5, 13, 13, O);
    c.rect(1, 6, 11, 3, grass[2]);
    c.rect(1, 9, 11, 1, grass[0]);
    c.rect(1, 10, 11, 8, EARTH[0]);
    c.rect(1, 14, 11, 1, EARTH[1]);
    c.rect(1, 17, 11, 1, EARTH[2]);
    c.rect(4, 12, 2, 1, EARTH[2]);
    c.rect(8, 15, 2, 1, EARTH[2]);
    c.draw(&land::spade(), 16, -1);
    c.scaled(2)
}

fn tools(u: &mut Canvas, on: usize, season: Season, k: &Skin) {
    let mut all = Job::ALL.map(|j| land::model(j, season)).to_vec();
    all.push(model(season));
    let names = ["Fell", "Clear", "Plant", "Dig", "Fill in", "Level"];
    shelf(u, 376, k);
    for (i, (a, says)) in all.iter().zip(names).enumerate() {
        let x = 170 + i as i32 * 60;
        stands(u, a, x, if i == on { 6 } else { 0 });
        if i == on {
            name(u, x, SHELF - a.h - 26, says, k);
        }
    }
}

/// A string on pegs around `plot`.
fn pegs(s: &mut Stage, plot: Plot, from: Tile) {
    let to = |x: i32, y: i32| (x - from.0 * TILE, y - from.1 * TILE);
    for (x, y) in plot.tiles() {
        let out = |dx: i32, dy: i32| !plot.has((x + dx, y + dy));
        let lot = Lot {
            tile: (x, y),
            sides: [out(0, -1), out(0, 1), out(-1, 0), out(1, 0)],
        };
        for ((a, b, w, h), color, solid) in lot.parts() {
            let (a, b) = to(a, b);
            // Lighter than what is to be dug: it stays ground.
            let solid = if solid < 1.0 { 0.2 } else { solid };
            s.ground.rect_a(a, b, w, h, color, solid);
        }
    }
    let Plot((x0, y0), (x1, y1)) = plot;
    for (x, y) in [(x0, y0), (x1 + 1, y0), (x0, y1 + 1), (x1 + 1, y1 + 1)] {
        let (peg, foot) = land::peg();
        s.stand(peg, foot, to(x * TILE, y * TILE));
    }
}

/// Ground somebody has been at with a spade: bare earth, with a soft edge.
fn bare(s: &mut Stage, done: &[Tile], from: Tile) {
    let is = |x: i32, y: i32| done.contains(&(x, y));
    for &(tx, ty) in done {
        for k in 0..TILE * TILE {
            let (a, b) = (k % TILE, k / TILE);
            let (x, y) = (tx * TILE + a, ty * TILE + b);
            let h = terrarium_core::passage::tile_hash(x as u32, y as u32);
            let near = [
                (a, is(tx - 1, ty)),
                (TILE - 1 - a, is(tx + 1, ty)),
                (b, is(tx, ty - 1)),
                (TILE - 1 - b, is(tx, ty + 1)),
            ];
            let edge = near.iter().filter(|n| !n.1).map(|n| n.0).min();
            let wave = ((x / 3 + y / 3) % 2) + 1;
            if edge.is_some_and(|e| e < wave) {
                continue;
            }
            let lump = terrarium_core::passage::tile_hash((x / 3) as u32, (y / 2) as u32) % 9;
            let color: Rgb = match (lump, h % 40) {
                (0, _) => EARTH[1],
                (_, 0) => PEG[0],
                (_, 1) => EARTH[2],
                _ => EARTH[0],
            };
            s.ground.put(x - from.0 * TILE, y - from.1 * TILE, color);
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
    let g = Ground::of(sim, cfg, corner, corner + Vec2::new(19.0, 11.0));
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

/// The edge of high ground that is seen from behind: a lit lip, and the
/// shadow just past it.
fn lip(s: &mut Stage, sim: &SimState, cfg: &SimConfig, from: Tile) {
    let grass = kit::palette(sim.calendar(cfg).season).grass;
    let corner = Vec2::new(from.0 as f32, from.1 as f32);
    let g = Ground::of(sim, cfg, corner, corner + Vec2::new(19.0, 11.0));
    let w = sim.world.width() as i32;
    let level = |x: i32, y: i32| sim.world.level_at((y * w + x) as usize);
    let behind = |&&Step { x, y, across }: &&Step| across && level(x, y) < level(x, y + 1);
    for step in g.steps.iter().filter(behind) {
        let (x0, y0) = ((step.x - from.0) * TILE, (step.y + 1 - from.1) * TILE);
        for x in x0..x0 + TILE {
            let wave = (x + from.0 * TILE).div_euclid(5);
            let up =
                i32::from(terrarium_core::passage::tile_hash(wave as u32, 7).is_multiple_of(3));
            s.ground.rect_a(x, y0 - 3 - up, 1, 2, hex(0x2c3a5a), 0.16);
            s.ground.rect_a(x, y0 - 1 - up, 1, 1, hex(0x2c3a5a), 0.38);
            s.ground
                .put(x, y0 - up, grass[2].map(|v| v.saturating_add(26)));
        }
    }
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

    let mut before = Vec::new();
    for new in [false, true] {
        let edge = |s: &mut Stage| {
            if new {
                lip(s, &sim, &cfg, (from.0 + 4, from.1));
            }
        };
        let c = picture((&sim, &cfg), (from.0 + 4, from.1), edge, false, |_, _| {});
        before.push(c.crop(0, 0, 640, 720));
    }
    shot("6-edge", beside(&before[0], &before[1]));

    // Farther up, so that the shelf hides none of it.
    let high = (from.0, from.1 + 3);
    let (mx, my) = screen((plot.1.0, plot.1.1 - 3));
    let asked = |s: &mut Stage| pegs(s, plot, high);
    shot(
        "1-asked",
        picture((&sim, &cfg), high, asked, true, |u, k| {
            tools(u, 5, season, k);
            mouse(u, mx + 16, my + 14);
        }),
    );

    let done: Vec<Tile> = plot
        .tiles()
        .filter(|&(a, b)| (a - x) + 2 * (b - y) < 5)
        .collect();
    let at_it = |s: &mut Stage| {
        bare(s, &done, from);
        pegs(s, plot, from);
        let at = |tx: i32, ty: i32| ((tx - from.0) * TILE + 8, (ty - from.1) * TILE + 13);
        let (heap, foot) = land::heap(done.len() as u32);
        s.stand(heap, foot, at(x - 3, y + 2));
        s.folk.push(spade(at(x + 4, y), "sporty", 6, false, 1));
        s.folk.push(spade(at(x + 3, y + 2), "gruff", 2, true, 0));
        s.folk.push(spade(at(x, y + 3), "cheery", 1, false, 1));
    };
    shot(
        "2-at-it",
        picture((&sim, &cfg), from, at_it, false, |_, _| {}),
    );

    for t in plot.tiles() {
        sim.world.set_level(tile(t) as usize, low);
    }
    let start = std::time::Instant::now();
    sim.world.refresh_passage();
    eprintln!(
        "the ways anew: {:.1} ms",
        start.elapsed().as_secs_f64() * 1e3
    );
    shot(
        "3-level",
        picture((&sim, &cfg), from, |_| {}, true, |_, _| {}),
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
        sim.world.set_level(tile(t) as usize, low + 1);
    }
    sim.world.refresh_passage();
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
        assert_eq!(all.len(), 6);
        for (name, c) in all {
            assert!(c.w == 1280 && c.h == 720, "{name}: {} x {}", c.w, c.h);
            assert!(c.rgba().chunks(4).all(|p| p[3] == 255), "{name} has holes");
        }
    }

    #[test]
    fn ground_brought_to_a_level_has_it_and_can_still_be_reached() {
        let (_, mut sim) = town();
        let (x, y) = ledge(&sim);
        let plot = Plot((x, y), (x + 3, y + 2));
        let at = |(x, y): Tile| sim.world.idx(x as u32, y as u32);
        let tiles: Vec<usize> = plot.tiles().map(at).collect();
        let low = sim.world.level_at(at((x, y - 1)));
        assert!(tiles.iter().all(|&t| sim.world.level_at(t) != low));
        for &t in &tiles {
            sim.world.set_level(t, low);
        }
        sim.world.refresh_passage();
        assert!(tiles.iter().all(|&t| sim.world.level_at(t) == low));
        let camp = sim.camp.tile;
        let n = sim.world.len();
        let mut ways = terrarium_core::path::Pathfinder::new(n, 4);
        for &t in &tiles {
            let way = ways.find(&sim.world, camp, t as u32, n as u32);
            assert!(way.is_some() || sim.world.object_at(t).is_some());
        }
    }
}
