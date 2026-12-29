//! Five flights of stairs, drawn without a window: side by side, and in a
//! town where no ledge has any of its own.

use terrarium_core::time::Season;
use terrarium_core::{SimConfig, SimState};

use super::book::View;
use super::bridge_sample::{HOME, chart};
use super::canvas::{Canvas, hex};
use super::kit::{self, O, TILE, TileMap};
use super::land_sample::scene;
use super::light_sample::at_hour;
use super::preview::Light;
use super::sprigs_sample::{Folk, Stage, folk};
use super::stairs::{AT, Down, STYLES, Style, WAYS, lift, parts};
use super::turf_sample::far_of;
use super::water_sample::town;
use super::year::Look;
use crate::render::paint;
use crate::render::paths::worn_paths;

type Tile = (i32, i32);

/// Lay a flight on a picture, the tile at the foot of its ledge at `at`.
fn lay(s: &mut Stage, style: Style, down: Down, at: Tile, season: Season) {
    let [under, over] = parts(style, down, season);
    let at = (at.0 * TILE - AT.0, at.1 * TILE - AT.1);
    s.ground.draw(&under.canvas, at.0, at.1);
    for (x, y, r) in over.lights {
        s.lights.push((at.0 + x, at.1 + y, r));
    }
    let base = at.1 + over.foot.1 + 1;
    s.things.push((base, over.canvas, at));
}

fn walker(at: Tile, k: u32) -> Folk {
    let view = if k.is_multiple_of(2) {
        View::Front
    } else {
        View::Side
    };
    Folk {
        view,
        leg: 1,
        ..folk(at, "cheery", k + 1)
    }
}

fn stage(rows: &[&str], levels: &[&str], season: Season) -> Stage {
    let mut s = Stage::new(rows, season);
    let map = TileMap::parse(rows, levels).expect("a map");
    s.ground = kit::bake_ground(&map, season, 42);
    s
}

fn sheets(season: Season, tag: &str) -> Vec<(String, Canvas)> {
    // Up and down: from behind at the north edge, and from the front.
    let mut rows = vec!["...................."; 12];
    let mut levels = vec!["00000000000000000000"; 3];
    levels.extend(["11111111111111111111"; 5]);
    levels.extend(["00000000000000000000"; 4]);
    let mut s = stage(&rows, &levels, season);
    for (i, style) in STYLES.into_iter().enumerate() {
        let x = 1 + i as i32 * 4;
        lay(&mut s, style, Down::North, (x, 2), season);
        lay(&mut s, style, Down::South, (x, 8), season);
        // One on every other flight, so that the rest can be seen.
        if i % 2 == 1 {
            s.folk
                .push(walker((x * TILE + 8, 8 * TILE + 10), 2 * i as u32));
        }
    }
    let a = s.render(Light::Day);
    rows.extend(["...................."; 6]);
    let levels = vec!["00000111111111100000"; 18];
    let mut s = stage(&rows, &levels, season);
    for (i, style) in STYLES.into_iter().enumerate() {
        let y = 2 + i as i32 * 3 + i as i32 / 3;
        lay(&mut s, style, Down::West, (4, y), season);
        lay(&mut s, style, Down::East, (15, y), season);
        if i % 2 == 1 {
            let at = (15 * TILE + 8, y * TILE + 12 - lift(8));
            s.folk.push(walker(at, 2 * i as u32 + 1));
        }
    }
    vec![
        (format!("stairs-{tag}-updown"), a),
        (format!("stairs-{tag}-sides"), s.render(Light::Day)),
    ]
}

/// The town's picture with no ramps but the flights laid on it.
fn view(sim: &SimState, cfg: &SimConfig, from: Tile, laid: &[Flight], light: Light) -> Canvas {
    let mut s = scene(sim, cfg, from, 0.0);
    let look = Look::today(sim, cfg);
    let mut painter = paint::Painter::with_town(look, Some(sim.camp.tile));
    painter.leave_out_ramps();
    let built: Vec<_> = sim.buildings.iter().map(|b| (b.kind, b.tile)).collect();
    let worn = worn_paths(&sim.world, sim.camp.tile, &built, 40_000);
    let (x, y) = (from.0 * TILE, from.1 * TILE);
    s.ground = painter.paint_window(&sim.world, &worn, x, y, s.ground.w, s.ground.h);
    painter.stamp_clutter(&mut s.ground, &sim.world, &worn, x, y, true);
    for &(style, down, at) in laid {
        let near = (at.0 - from.0, at.1 - from.1);
        if (-3..23).contains(&near.0) && (-3..14).contains(&near.1) {
            lay(&mut s, style, down, near, look.season());
            let (dx, dy) = way(down);
            let at = ((near.0 + 2 * dx) * TILE + 8, (near.1 + 2 * dy) * TILE + 12);
            s.folk.push(walker(at, 2));
        }
    }
    s.render(light).crop(0, 0, 1280, 704)
}

/// Straight, open ledges for a flight that goes down `down`, nearest the
/// fire first.
fn ledges(sim: &SimState, down: Down) -> Vec<Tile> {
    let w = &sim.world;
    let side = w.width() as i32;
    let fire = (sim.camp.tile as i32 % side, sim.camp.tile as i32 / side);
    let at = |x: i32, y: i32| (y * side + x) as usize;
    let mut all: Vec<Tile> = (-48..=48)
        .flat_map(|b| (-48..=48).map(move |a| (fire.0 + a, fire.1 + b)))
        .filter(|&(x, y)| {
            let (dx, dy) = way(down);
            // The ledge runs on to either side of it.
            let high = [(0, 0), (dy, dx), (-dy, -dx)].map(|(a, b)| (a - dx, b - dy));
            let low = [(0, 0), (dy, dx), (-dy, -dx), (dx, dy)];
            let open = |&(a, b): &Tile| {
                let i = at(x + a, y + b);
                !w.terrain_at(i).is_water() && w.object_at(i).is_none()
            };
            let level = |&(a, b): &Tile| w.level_at(at(x + a, y + b));
            let (h, l) = (level(&high[0]), level(&low[0]));
            h == l + 1
                && high.iter().all(|p| open(p) && level(p) == h)
                && low.iter().all(|p| open(p) && level(p) == l)
        })
        .collect();
    all.sort_by_key(|p| (p.0 - fire.0).pow(2) + (p.1 - fire.1).pow(2));
    all
}

type Flight = (Style, Down, Tile);

/// Which way is down.
fn way(down: Down) -> Tile {
    match down {
        Down::South => (0, 1),
        Down::North => (0, -1),
        Down::East => (1, 0),
        Down::West => (-1, 0),
    }
}

/// The tile up on the ledge, over the one at its foot.
fn top_of(down: Down, foot: Tile) -> Tile {
    (foot.0 - way(down).0, foot.1 - way(down).1)
}

/// Dry, or with a bridge over it.
fn land(sim: &SimState, i: usize) -> bool {
    !sim.world.terrain_at(i).is_water() || sim.world.crossing_at(i) & 3 != 0
}

/// Everywhere somebody can walk to from the fire over land the town knows:
/// with the free ramps or without them, and over the flights in `built`.
fn reach(sim: &SimState, ramps: bool, built: &[Flight]) -> Vec<bool> {
    let w = &sim.world;
    let at = |(x, y): Tile| (y * w.width() as i32 + x) as usize;
    let mut links = std::collections::HashSet::new();
    for &(_, down, foot) in built {
        let ends = [at(foot), at(top_of(down, foot))];
        links.extend([(ends[0], ends[1]), (ends[1], ends[0])]);
    }
    let mut seen = vec![false; w.len()];
    let mut next = vec![sim.camp.tile as usize];
    seen[next[0]] = true;
    while let Some(i) = next.pop() {
        for n in w.neighbors4(i) {
            let flat = w.level_at(n) == w.level_at(i);
            let open = flat || ramps && w.ramp_between(i, n) || links.contains(&(i, n));
            if open && land(sim, n) && w.is_known(n) && !seen[n] {
                seen[n] = true;
                next.push(n);
            }
        }
    }
    seen
}

/// The home island, darkened wherever nobody can walk to.
fn reach_map(sim: &SimState, look: Look, ramps: bool, built: &[Flight]) -> Canvas {
    const SIZE: Tile = (200, 210);
    let w = &sim.world;
    let side = w.width() as i32;
    let seen = reach(sim, ramps, built);
    let mut c = chart(sim, look, HOME, SIZE);
    let px = c.w / SIZE.0;
    let mut count = 0;
    for y in 0..SIZE.1 {
        for x in 0..SIZE.0 {
            let i = ((HOME.1 + y) * side + HOME.0 + x) as usize;
            count += i32::from(seen[i]);
            if land(sim, i) && !seen[i] {
                c.rect_a(x * px, y * px, px, px, hex(0x2b2440), 0.55);
            }
        }
    }
    let all = seen.iter().filter(|&&s| s).count();
    let home = |i: &usize| {
        let (x, y) = w.xy(*i);
        seen[*i] && (256..512).contains(&x) && (256..512).contains(&y)
    };
    let island = (0..w.len()).filter(home).count();
    println!("  in reach: {all} in the world, {island} on the island, {count} on the map");
    for &(_, _, (x, y)) in built {
        let (x, y) = ((x - HOME.0) * px, (y - HOME.1) * px);
        c.rect(x - 2, y - 2, 2 * px + 4, 2 * px + 4, O);
        c.rect(x, y, 2 * px, 2 * px, hex(0xfffaf0));
    }
    c
}

pub fn all() -> Vec<(String, Canvas)> {
    let (cfg, mut sim) = town();
    at_hour(&mut sim, &cfg, (6, 14), 11 * 60);
    let mut out = sheets(Season::Summer, "sheet");
    out.extend(sheets(Season::Winter, "snow"));
    let mut laid: Vec<Flight> = Vec::new();
    let wanted = [
        (Style::Stone, Down::South),
        (Style::Garden, Down::South),
        (Style::Brick, Down::East),
        (Style::Plank, Down::West),
        (Style::Log, Down::South),
    ];
    for (style, down) in wanted {
        let open = reach(&sim, false, &laid);
        let apart = |down: Down, p: &Tile| {
            let far = |l: &Flight| (l.2.0 - p.0).abs().max((l.2.1 - p.1).abs()) > 7;
            // And from where somebody can get to it.
            let top = top_of(down, *p);
            let mut ends = [*p, top].map(|e| (e.1 * 768 + e.0) as usize).into_iter();
            laid.iter().all(far) && ends.any(|t| open[t])
        };
        // As wished, or else facing any other way.
        let ways = std::iter::once(down).chain(WAYS.into_iter().filter(|&w| w != down));
        let mut spots = ways.flat_map(|w| ledges(&sim, w).into_iter().map(move |at| (w, at)));
        let Some((down, at)) = spots.find(|(w, at)| apart(*w, at)) else {
            println!("  no ledge for {style:?}");
            continue;
        };
        println!("  {style:?} {down:?} at {at:?}");
        laid.push((style, down, at));
    }
    let look = Look::today(&sim, &cfg);
    let maps = [
        ("today", true, &[][..]),
        ("bare", false, &[]),
        ("five", false, &laid[..]),
    ];
    for (name, ramps, built) in maps {
        out.push((
            format!("stairs-map-{name}"),
            reach_map(&sim, look, ramps, built),
        ));
    }
    let fire = (sim.camp.tile as i32 % 768, sim.camp.tile as i32 / 768);
    let wide = (fire.0 - 40, fire.1 - 22);
    let far = far_of(wide, |at| view(&sim, &cfg, at, &laid, Light::Day));
    out.push(("stairs-far".into(), far));
    for (k, &(style, _, at)) in laid.iter().enumerate() {
        let from = (at.0 - 9, at.1 - 5);
        out.push((
            format!("stairs-near-{k}"),
            view(&sim, &cfg, from, &laid, Light::Day),
        ));
        if style == Style::Brick {
            out.push((
                "stairs-night".into(),
                view(&sim, &cfg, from, &laid, Light::Night),
            ));
        }
    }
    let mut icons = Canvas::filled(5 * 60, 4 * 70, hex(0xfffaf0));
    for (i, style) in STYLES.into_iter().enumerate() {
        for (j, down) in WAYS.into_iter().enumerate() {
            let [a, b] = parts(style, down, Season::Summer);
            for part in [a, b] {
                icons.draw(&part.canvas, i as i32 * 60 + 6, j as i32 * 70 + 2);
            }
        }
    }
    out.push(("stairs-all".into(), icons.scaled(3)));
    out
}
