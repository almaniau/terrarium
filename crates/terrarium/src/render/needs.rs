//! What the town needs, on screen: who thinks of what, dry fields, the
//! ladder against a roof that is being mended, rain, and what the mouse
//! finds on all of it. Only to look at: it follows from the sim and the time.

use macroquad::prelude::*;
use terrarium_core::ai::{Action, Stage};
use terrarium_core::camp::{self, Building, BuildingKind};
use terrarium_core::troubles::Need;
use terrarium_core::villager::Villager;
use terrarium_core::{SimConfig, SimState, Terrain, World};

use crate::art::trouble::{HIGH, RAIN, SPLASH, rain_on};
use crate::art::ui_kit::Icon;
use crate::camera::Camera;
use crate::render::entities::{pick_building, pick_villager, standing};
use crate::render::folk::{self, ART_PER_TILE};
use crate::render::lod;
use crate::render::paint::{Field, TILE_PX};
use crate::render::structures;

/// The middle of `tile`, in tiles.
fn middle(tile: u32, w: u32) -> Vec2 {
    vec2((tile % w) as f32 + 0.5, (tile / w) as f32 + 0.5)
}

/// What shows over the head of villager `id` for want of something: what
/// would help them, or a cloud of their own.
pub fn thought(sim: &SimState, cfg: &SimConfig, id: u32) -> Option<Icon> {
    let need = sim.needs()?;
    let t = sim.troubles.now()?;
    let theirs = t.who.contains(&id);
    match need {
        Need::Cold => theirs.then_some(Icon::Hearth),
        Need::NoBed => theirs.then_some(Icon::Bed),
        Need::Low => theirs.then_some(Icon::Low),
        // The hole in the roof says enough.
        Need::Leak => None,
        Need::Dry => {
            // One of them, the same one as long as it lasts.
            let grown = sim.villagers.iter().filter(|v| !v.is_child(sim.tick, cfg));
            let mix =
                |v: &&Villager| (u64::from(v.id) ^ t.since).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let one = grown.min_by_key(mix).map(|v| v.id);
            (one == Some(id)).then_some(Icon::Water)
        }
    }
}

/// Whether `v` sits by a house for want of a bed.
pub fn sits(v: &Villager) -> bool {
    v.task.action == Action::Sit && v.task.stage == Stage::Work && !v.is_moving()
}

fn tiles_of(sim: &SimState, farm: &Building) -> impl Iterator<Item = u32> {
    let all = camp::around(&sim.world, BuildingKind::Farm, farm.tile).into_iter();
    all.filter(|&t| sim.world.terrain_at(t as usize) == Terrain::Farmland)
}

/// The fields that have dried out, in order. With a well in hand over tile
/// `well`, those it would water are green.
pub fn fields(sim: &SimState, cfg: &SimConfig, well: Option<u32>) -> Vec<Field> {
    if sim.needs() != Some(Need::Dry) {
        return Vec::new();
    }
    let (w, reach) = (sim.world.width(), cfg.buildings.crops.well_radius);
    let near = |b: &Building| well.is_some_and(|t| camp::chebyshev(w, t, b.tile) <= reach);
    let dry = sim.dry_farms(cfg);
    let mut out: Vec<Field> = sim
        .buildings
        .iter()
        .filter(|b| dry.contains(&b.id))
        .flat_map(|b| {
            tiles_of(sim, b).map(move |tile| Field {
                tile,
                dry: !near(b),
            })
        })
        .collect();
    out.sort_unstable_by_key(|f| (f.tile, f.dry));
    out.dedup_by_key(|f| f.tile);
    out
}

/// Where the foot of the ladder is while somebody is mending the roof: under
/// the hole.
pub fn ladder(sim: &SimState) -> Option<Vec2> {
    let at_it = |v: &Villager| v.task.action == Action::Mend && v.task.stage == Stage::Work;
    let v = sim.villagers.iter().find(|v| at_it(v))?;
    let b = sim
        .buildings
        .iter()
        .find(|b| Some(b.tile) == v.task.target)?;
    let left = if sim.estate.lot(b.id).big { 12.5 } else { 11.5 };
    let foot = structures::foot(b.kind, b.tile, sim.world.width());
    Some(foot + vec2(-left, 2.0) / TILE_PX as f32)
}

/// How far a thought reaches over a head, in their own pixels.
const THOUGHT: f32 = 27.0;

/// Where a name goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// Under this place, in tiles.
    Under(Vec2),
    /// Over the head of a villager.
    Over(u32),
}

/// What the mouse found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pointed {
    pub need: Need,
    pub at: Spot,
}

impl Pointed {
    /// Where its name hangs on the screen, and whether over that.
    pub fn on_screen(
        self,
        sim: &SimState,
        cfg: &SimConfig,
        alpha: f32,
        (cam, screen): (&Camera, Vec2),
    ) -> Option<(Vec2, bool)> {
        match self.at {
            Spot::Under(p) => Some((cam.world_to_screen(p, screen), false)),
            Spot::Over(id) => {
                let v = sim.villager(id)?;
                let child = v.is_child(sim.tick, cfg);
                let w = sim.world.width();
                let (feet, head) = standing(v, child, w, alpha, (cam, screen));
                let texel = cam.scale * folk::size(child) / ART_PER_TILE;
                // Clear of what they think of.
                Some((vec2(feet.x, head - THOUGHT * texel), true))
            }
        }
    }
}

/// The need that shows at `p` (in tiles), if one does.
pub fn pointed(sim: &SimState, cfg: &SimConfig, p: Vec2, alpha: f32) -> Option<Pointed> {
    let need = sim.needs()?;
    let w = sim.world.width();
    // A house and a head are taller than the ground they stand on.
    let down = p + vec2(0.0, 1.0);
    let at = match need {
        Need::Cold | Need::Leak => {
            let id = sim.troubles.now()?.place?;
            let on = |p| pick_building(sim, p) == Some(id);
            let b = sim.buildings.iter().find(|b| b.id == id)?;
            let foot = structures::foot(b.kind, b.tile, w);
            (on(p) || on(down)).then_some(Spot::Under(foot))
        }
        Need::Dry => {
            let dry = sim.dry_farms(cfg);
            let farms = sim.buildings.iter().filter(|b| dry.contains(&b.id));
            let on = |b: &&Building| {
                let here = |t| (middle(t, w) - p).abs().max_element() <= 0.5;
                pick_building(sim, p) == Some(b.id) || tiles_of(sim, b).any(here)
            };
            farms.into_iter().find(on).map(|b| {
                let low = tiles_of(sim, b).map(|t| t / w).max().unwrap_or(b.tile / w);
                let foot = structures::foot(b.kind, b.tile, w);
                Spot::Under(vec2(foot.x, foot.y.max((low + 1) as f32)))
            })
        }
        Need::NoBed | Need::Low => {
            let who = &sim.troubles.now()?.who;
            let near = |p| pick_villager(sim, p, alpha, 0.8).filter(|id| who.contains(id));
            near(p).or(near(down)).map(Spot::Over)
        }
    };
    at.map(|at| Pointed { need, at })
}

/// The smallest a texel of rain is drawn (screen units).
const RAIN_PX: f32 = 1.4;
/// At this many screen units a tile, a drop falls on every one; from farther
/// off on fewer, so that there are as many on the screen.
const EVERY: f32 = 44.0;
/// Rain fades over this many screen units a tile before the far view begins.
const RAIN_FADES: f32 = 5.0;
/// How much of a downpour a shower is.
const GENTLE: f32 = 0.7;

/// Minutes a shower takes to set in, and to pass.
const SETS_IN: u32 = 10;
/// What a shower's clouds do to the light: a color, and how much of it.
const CLOUDS: (Color, f32) = (Color::new(0.10, 0.16, 0.36, 1.0), 0.22);

/// How hard today's shower falls, up to 1.
pub fn shower(sim: &SimState, cfg: &SimConfig) -> f32 {
    let m = sim.calendar(cfg).minute_of_day;
    let Some((from, to)) = sim.shower_today(cfg) else {
        return 0.0;
    };
    if !(from..to).contains(&m) {
        return 0.0;
    }
    let edge = (m - from + 1).min(to - m).min(SETS_IN);
    edge as f32 / SETS_IN as f32
}

/// A bit of rain on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Wet {
    at: Vec2,
    size: Vec2,
    solid: f32,
    falls: bool,
}

/// The rain on all of the world that is seen. Every drop belongs to a tile: it
/// stays with it however the view moves.
fn falling(world: &World, cam: &Camera, screen: Vec2, t: f64, hard: f32) -> Vec<Wet> {
    let fade = ((cam.scale - lod::FAR_BELOW) / RAIN_FADES).clamp(0.0, 1.0);
    let much = hard * (cam.scale / EVERY).powi(2).min(1.0);
    if fade * much == 0.0 {
        return Vec::new();
    }
    let texel = TILE_PX as f32;
    let z = (cam.scale / texel).max(RAIN_PX);
    let (w, h) = (world.width(), world.height());
    let (from, to) = cam.visible_world(screen);
    // What lands to the left of the screen or below it is seen on its way.
    let (from, to) = (
        from - vec2(2.0, 1.0),
        to + vec2(1.0, HIGH as f32 / texel + 1.0),
    );
    let span = |a: f32, b: f32, n: u32| (a.max(0.0) as u32)..(b.max(0.0).ceil() as u32).min(n);
    let mut out = Vec::new();
    for y in span(from.y, to.y, h) {
        for x in span(from.x, to.x, w) {
            let i = (y * w + x) as usize;
            if !world.is_known(i) {
                continue;
            }
            let water = world.terrain_at(i).is_water();
            for b in rain_on((x as i32, y as i32), t, much, water) {
                out.push(Wet {
                    at: cam.on_pixel(vec2(b.x as f32, b.y as f32) / texel, screen),
                    size: vec2(b.w as f32, b.h as f32) * z,
                    solid: b.solid * fade,
                    falls: b.falls,
                });
            }
        }
    }
    out
}

/// A shower, or the rain before a roof leaks.
pub fn draw_rain(sim: &SimState, cfg: &SimConfig, t: f64, cam: &Camera, screen: Vec2) {
    let shower = shower(sim, cfg);
    if shower > 0.0 {
        let c = Color {
            a: CLOUDS.1 * shower,
            ..CLOUDS.0
        };
        draw_rectangle(0.0, 0.0, screen.x, screen.y, c);
    }
    let hard = if sim.raining(cfg) {
        1.0
    } else {
        GENTLE * shower
    };
    for w in falling(&sim.world, cam, screen, t, hard) {
        let ([r, g, b], solid) = if w.falls { RAIN } else { SPLASH };
        let c = Color::from_rgba(r, g, b, (255.0 * solid * w.solid) as u8);
        draw_rectangle(w.at.x, w.at.y, w.size.x, w.size.y, c);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use terrarium_core::gather::Kind;
    use terrarium_core::homes::Upgrade;

    pub(crate) use crate::art::need_sample::town;

    fn thinking(sim: &SimState, cfg: &SimConfig) -> Vec<(u32, Icon)> {
        let all = sim.villagers.iter();
        all.filter_map(|v| Some((v.id, thought(sim, cfg, v.id)?)))
            .collect()
    }

    #[test]
    fn a_shower_sets_in_and_passes_softly() {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        let day = terrarium_core::time::days_from_civil(2026, 5, 1);
        let mut wet = 0;
        for d in 0..3 {
            let mut last = 0.0_f32;
            for m in 0..1_440 {
                let unix = (day + d) * 86_400 + m * 60;
                let north = terrarium_core::time::Hemisphere::North;
                sim.clock = terrarium_core::time::WorldClock::starting_at(unix, 0, north);
                let now = shower(&sim, &cfg);
                assert_eq!(now > 0.0, sim.showering(&cfg));
                assert!((now - last).abs() < 0.11, "{last} to {now} at {m}");
                last = now;
                wet += u32::from(now == 1.0);
            }
        }
        assert!((100..=162).contains(&wet), "{wet} minutes of it");
    }

    #[test]
    fn those_who_have_a_need_think_of_what_would_help() {
        for (need, icon) in [
            (Need::Cold, Icon::Hearth),
            (Need::NoBed, Icon::Bed),
            (Need::Low, Icon::Low),
        ] {
            let (cfg, sim) = town(need);
            let all = thinking(&sim, &cfg);
            let ids: Vec<u32> = all.iter().map(|a| a.0).collect();
            assert_eq!(ids, sim.troubles.now().unwrap().who, "{need:?}");
            assert!(all.iter().all(|a| a.1 == icon));
        }
        // Somebody thinks of water, and always the same somebody.
        let (cfg, mut sim) = town(Need::Dry);
        let one = thinking(&sim, &cfg);
        assert!(one.len() == 1 && one[0].1 == Icon::Water);
        for _ in 0..200 {
            sim.step(&cfg);
        }
        assert_eq!(thinking(&sim, &cfg), one);
        // The hole in the roof says enough.
        let (cfg, sim) = town(Need::Leak);
        assert_eq!(thinking(&sim, &cfg), []);
    }

    #[test]
    fn a_town_that_needs_nothing_looks_as_it_always_did() {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let sim = SimState::new(42, &cfg).unwrap();
        assert_eq!(thinking(&sim, &cfg), []);
        assert_eq!(fields(&sim, &cfg, None), []);
        assert_eq!(fields(&sim, &cfg, Some(sim.camp.tile)), []);
        assert_eq!(ladder(&sim), None);
        let at = middle(sim.camp.tile, sim.world.width());
        assert_eq!(pointed(&sim, &cfg, at, 1.0), None);
    }

    #[test]
    fn dry_fields_show_and_a_well_in_hand_turns_them_green() {
        let (cfg, sim) = town(Need::Dry);
        let farms = sim.dry_farms(&cfg);
        let all = fields(&sim, &cfg, None);
        assert!(!all.is_empty() && all.iter().all(|f| f.dry));
        assert!(all.windows(2).all(|a| a[0].tile < a[1].tile));
        for f in &all {
            let on = sim.world.terrain_at(f.tile as usize);
            assert_eq!(on, terrarium_core::Terrain::Farmland);
        }
        let farm = sim.buildings.iter().find(|b| b.id == farms[0]).unwrap();
        let w = sim.world.width();
        let near = farm.tile + 3;
        let far = farm.tile + 40 * w;
        let wet = fields(&sim, &cfg, Some(near));
        assert_eq!(wet.len(), all.len());
        assert!(wet.iter().any(|f| !f.dry));
        assert_eq!(fields(&sim, &cfg, Some(far)), all, "too far to help");
    }

    #[test]
    fn the_mouse_finds_the_name_of_the_need_where_it_shows() {
        for need in [Need::Cold, Need::Leak, Need::Dry] {
            let (cfg, sim) = town(need);
            let place = sim.troubles.now().unwrap().place;
            let w = sim.world.width();
            let b = sim.buildings.iter().find(|b| Some(b.id) == place).unwrap();
            let on = pointed(&sim, &cfg, middle(b.tile, w), 1.0).expect("it is here");
            assert_eq!(on.need, need);
            assert!(matches!(on.at, Spot::Under(_)));
            let far = middle(b.tile + 30 * w, w);
            assert_eq!(pointed(&sim, &cfg, far, 1.0), None);
        }
        for need in [Need::NoBed, Need::Low] {
            let (cfg, sim) = town(need);
            let who = sim.troubles.now().unwrap().who[0];
            let v = sim.villager(who).unwrap();
            let at = crate::render::entities::villager_pos(v, sim.world.width(), 1.0);
            let on = pointed(&sim, &cfg, at, 1.0).expect("they are here");
            assert_eq!((on.need, on.at), (need, Spot::Over(who)));
        }
    }

    #[test]
    fn there_is_a_ladder_only_while_somebody_is_up_on_it() {
        let (cfg, mut sim) = town(Need::Leak);
        let home = sim.troubles.now().unwrap().place.unwrap();
        let mut seen = false;
        while sim.troubles.now().is_some() {
            let at_it = |v: &terrarium_core::villager::Villager| {
                v.task.action == Action::Mend && v.task.stage == terrarium_core::ai::Stage::Work
            };
            let up = sim.villagers.iter().any(at_it);
            let l = ladder(&sim);
            assert_eq!(l.is_some(), up);
            if let Some(at) = l {
                let b = sim.buildings.iter().find(|b| b.id == home).unwrap();
                let foot = crate::render::structures::foot(b.kind, b.tile, sim.world.width());
                assert!((at.x - foot.x).abs() < 1.5 && (at.y - foot.y).abs() < 0.2);
                seen = true;
            }
            sim.step(&cfg);
        }
        assert!(seen);
    }

    #[test]
    fn whoever_rests_for_want_of_a_bed_sits() {
        let (cfg, mut sim) = town(Need::NoBed);
        let who = sim.troubles.now().unwrap().who[0];
        for _ in 0..4 * cfg.time.ticks_per_day {
            (sim.camp.wood, sim.camp.stone) = (0, 0);
            sim.camp.food = 400;
            sim.step(&cfg);
            let Some(v) = sim.villager(who) else { break };
            if sits(v) {
                assert!(v.task.action == Action::Sit && !v.is_moving());
                return;
            }
        }
        panic!("they never sat down");
    }

    #[test]
    fn what_answers_a_need_ends_what_is_seen_of_it() {
        let (cfg, mut sim) = town(Need::Cold);
        let home = sim.troubles.now().unwrap().place.unwrap();
        sim.improve(home, Upgrade::Hearth, &cfg).unwrap();
        assert_eq!(thinking(&sim, &cfg), []);
        let (cfg, mut sim) = town(Need::Low);
        sim.book(Kind::Feast, &cfg).unwrap();
        assert_eq!(thinking(&sim, &cfg), [], "the clouds are gone at once");
    }

    const SCREEN: Vec2 = vec2(1280.0, 720.0);

    /// A town that is known all over, and the middle of it.
    fn rainy() -> (SimState, Vec2) {
        let (_, sim) = town(Need::Leak);
        let w = sim.world.width();
        let at = vec2((sim.camp.tile % w) as f32, (sim.camp.tile / w) as f32);
        (sim, at)
    }

    fn rain(sim: &SimState, at: Vec2, scale: f32, t: f64) -> Vec<Wet> {
        falling(&sim.world, &Camera::new(at, scale), SCREEN, t, 1.0)
    }

    #[test]
    fn rain_falls_on_the_world_and_not_on_the_screen() {
        let (sim, at) = rainy();
        let (a, b) = (
            rain(&sim, at, 32.0, 5.0),
            rain(&sim, at + vec2(3.0, 0.0), 32.0, 5.0),
        );
        // The view went three tiles to the right: all of it is three tiles
        // farther left, like the houses.
        let inside = |w: &&Wet| w.at.x > 200.0 && w.at.x < 1080.0;
        let mut same = 0;
        for w in a.iter().filter(inside) {
            let there = w.at - vec2(96.0, 0.0);
            assert!(b.iter().any(|o| o.at.distance(there) < 1.5), "{w:?}");
            same += 1;
        }
        assert!(same > 60, "{same}");
        assert_ne!(a, rain(&sim, at, 32.0, 5.1), "it falls");
    }

    #[test]
    fn as_much_rain_is_seen_from_near_as_from_far() {
        let (sim, at) = rainy();
        let much = |scale: f32| {
            let all = (0..20).map(|i| rain(&sim, at, scale, f64::from(i) * 0.37));
            let seen = |w: &Wet| w.at.cmpge(Vec2::ZERO).all() && w.at.cmplt(SCREEN).all();
            all.flatten().filter(seen).map(|w| w.solid).sum::<f32>() / 20.0
        };
        let (near, mid) = (much(44.0), much(20.0));
        assert!(mid < 1.8 * near && near < 1.8 * mid, "{near} {mid}");
        // It is gone before the far view begins, and never all at once.
        assert_eq!(much(lod::FAR_BELOW), 0.0);
        let steps: Vec<f32> = (0..30).map(|i| much(5.0 + 0.5 * i as f32)).collect();
        let jump = steps.windows(2).map(|w| (w[1] - w[0]).abs());
        let jump = jump.fold(0.0, f32::max);
        assert!(jump < 0.3 * near, "{jump} of {near}");
    }

    #[test]
    fn rain_is_quickly_drawn_from_any_height() {
        let (sim, at) = rainy();
        for scale in [6.0, 9.0, 20.0, 48.0] {
            let since = std::time::Instant::now();
            let n: usize = (0..60)
                .map(|i| rain(&sim, at, scale, f64::from(i)).len())
                .sum();
            let each = since.elapsed().as_secs_f32() * 1000.0 / 60.0;
            println!("{scale}: {} bits in {each} ms", n / 60);
            // Far more than it takes, for computers that are slow or busy.
            assert!(cfg!(debug_assertions) || each < 8.0, "{each} ms at {scale}");
        }
    }

    #[test]
    fn no_rain_is_seen_where_nobody_has_been() {
        let (sim, _) = rainy();
        let w = sim.world.width();
        let blank = |t: &u32| {
            (0..12).all(|y| {
                (0..20).all(|x| {
                    let i = (t + x + y * w) as usize;
                    i < sim.world.len() && !sim.world.is_known(i)
                })
            })
        };
        let t = (0..w * sim.world.height()).find(blank).unwrap();
        let at = vec2((t % w) as f32 + 10.0, (t / w) as f32 + 6.0);
        assert!(rain(&sim, at, 96.0, 3.0).is_empty());
    }
}
