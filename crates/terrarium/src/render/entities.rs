//! Villagers, buildings, construction sites, and the camp, drawn as procedural
//! pixel sprites on top of the baked terrain. Positions are interpolated
//! between sim ticks so walking is smooth at any frame rate.

use macroquad::prelude::*;
use terrarium_core::camp::{self, Building, BuildingKind};
use terrarium_core::villager::{Good, STEP, Villager};
use terrarium_core::visitors::Sees;
use terrarium_core::{SimConfig, SimState};

use crate::art::acts::{self, Act, Age, Emote};
use crate::art::book::{HEIGHT, Seat, WIDTH};
use crate::art::homes::{self, Warmth};
use crate::art::ui_kit::Icon;
use crate::art::year::{Falling, Look};
use crate::camera::Camera;
use crate::friend::wish_icon;
use crate::render::cart::{self, CartSprites, Seen};
use crate::render::critters::Critters;
use crate::render::decor::{self, DecorSprites, Piece};
use crate::render::facing::{self, Facing, Want};
use crate::render::finds::{self, FindSprites, Mark};
use crate::render::folk::{self, ART_PER_TILE, FEET, Folk};
use crate::render::gather::{self, GatherSprites, Laid};
use crate::render::light::{self, Window};
use crate::render::lod::{self, Level, Tier};
use crate::render::marks::{self, MarkSprites};
use crate::render::needs;
use crate::render::paint::{self, Painter, Stand, TILE_PX};
use crate::render::sights::{self, Sights};
use crate::render::structures::StructureSprites;
use crate::render::trees::TreeSprites;
use crate::render::visitors::{self, VisitorSprites};
use crate::tend::{Preview, home_look};
use terrarium_core::ai::{Action, Stage};

/// Sprite units per tile (sprites are designed on an 8x8 grid).
const UNITS: f32 = 8.0;
/// The style's outline: warm plum, never black.
const OUTLINE: Color = Color::new(0.231, 0.165, 0.208, 1.0);

const SHIRTS: [Color; 8] = [
    Color::new(0.80, 0.26, 0.24, 1.0),
    Color::new(0.22, 0.44, 0.78, 1.0),
    Color::new(0.90, 0.70, 0.20, 1.0),
    Color::new(0.78, 0.41, 0.23, 1.0),
    Color::new(0.58, 0.32, 0.66, 1.0),
    Color::new(0.92, 0.52, 0.22, 1.0),
    Color::new(0.24, 0.62, 0.64, 1.0),
    Color::new(0.85, 0.36, 0.55, 1.0),
];
const ROOF: Color = Color::new(0.60, 0.32, 0.20, 1.0);
const WALL: Color = Color::new(0.88, 0.78, 0.60, 1.0);
const WOOD: Color = Color::new(0.52, 0.34, 0.20, 1.0);
const MAILBOX: Color = Color::new(0.30, 0.46, 0.70, 1.0);
const FLAG: Color = Color::new(0.90, 0.20, 0.18, 1.0);
const SELECT: Color = Color::new(1.0, 0.92, 0.30, 1.0);
const BARN: Color = Color::new(0.66, 0.24, 0.20, 1.0);
const HAY: Color = Color::new(0.90, 0.78, 0.38, 1.0);
const WATER: Color = Color::new(0.30, 0.56, 0.80, 1.0);

/// What is selected, for highlighting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub villager: Option<u32>,
    pub building: Option<u32>,
    pub placed: Option<u32>,
    /// The building in hand: it is not where it stood.
    pub lifted: Option<u32>,
    /// A home as it would be, before it is paid for.
    pub preview: Option<Preview>,
    /// What the visitor with the mouse on them came to see: it lights up.
    pub sight: Option<Sees>,
    /// The mouse is on something that would lift low spirits.
    pub lifts: bool,
}

impl Selection {
    /// The home of who was clicked, if it stands: it lights up.
    pub fn home(&self, sim: &SimState) -> Option<u32> {
        let home = sim.villager(self.villager?)?.home?;
        let there = |b: &Building| b.id == home && home_there(b) && self.lifted != Some(home);
        sim.buildings.iter().any(there).then_some(home)
    }
}

pub fn shirt(id: u32) -> Color {
    SHIRTS[(id % 8) as usize]
}

/// Where the feet of `v` are on the screen, and the top of their head.
pub fn standing(
    v: &Villager,
    child: bool,
    world_w: u32,
    alpha: f32,
    (cam, screen): (&Camera, Vec2),
) -> (Vec2, f32) {
    let foot = villager_pos(v, world_w, alpha) + vec2(0.0, FEET);
    let feet = cam.on_pixel(foot, screen);
    let tall = HEIGHT as f32 * folk::size(child) * cam.scale / ART_PER_TILE;
    (feet, feet.y - tall)
}

/// Villager center in tile coordinates, interpolated by `alpha` (0..1)
/// between the previous and current tick.
pub fn villager_pos(v: &Villager, world_w: u32, alpha: f32) -> Vec2 {
    let cur = v.fp(world_w);
    let mut prev = v.prev_fp;
    // A jump of more than two tiles is a load or spawn, not a step.
    let far = 2 * STEP as i32;
    if (cur.0 - prev.0).abs() > far || (cur.1 - prev.1).abs() > far {
        prev = cur;
    }
    let a = alpha.clamp(0.0, 1.0);
    let lerp = |p: i32, c: i32| (p as f32 + (c - p) as f32 * a) / STEP as f32 + 0.5;
    vec2(lerp(prev.0, cur.0), lerp(prev.1, cur.1))
}

fn tile_center(tile: u32, world_w: u32) -> Vec2 {
    vec2((tile % world_w) as f32 + 0.5, (tile / world_w) as f32 + 0.5)
}

/// The villager closest to `world_pt` within `radius` tiles.
pub fn pick_villager(sim: &SimState, world_pt: Vec2, alpha: f32, radius: f32) -> Option<u32> {
    let w = sim.world.width();
    sim.villagers
        .iter()
        .map(|v| (villager_pos(v, w, alpha).distance_squared(world_pt), v.id))
        .filter(|&(d, _)| d <= radius * radius)
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, id)| id)
}

/// How solid a thing is that is not there yet.
const GHOST: f32 = 0.8;

fn home_there(b: &Building) -> bool {
    b.kind == BuildingKind::Hut && b.complete()
}

/// The building on the tile under `world_pt`.
pub fn pick_building(sim: &SimState, world_pt: Vec2) -> Option<u32> {
    let (w, h) = (sim.world.width(), sim.world.height());
    if world_pt.x < 0.0 || world_pt.y < 0.0 {
        return None;
    }
    let (x, y) = (world_pt.x as u32, world_pt.y as u32);
    if x >= w || y >= h {
        return None;
    }
    let tile = y * w + x;
    sim.buildings
        .iter()
        .find(|b| camp::covers(&sim.world, b.kind, b.tile, tile))
        .map(|b| b.id)
}

/// Maps the 8x8 sprite grid of one tile-sized sprite onto the screen.
struct Sprite {
    origin: Vec2,
    unit: f32,
}

impl Sprite {
    /// Sprite whose grid's top-left is at world point `top_left`.
    fn at(top_left: Vec2, cam: &Camera, screen: Vec2) -> Self {
        Self {
            origin: cam.on_pixel(top_left, screen),
            unit: cam.scale / UNITS,
        }
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        draw_rectangle(
            self.origin.x + x * self.unit,
            self.origin.y + y * self.unit,
            w * self.unit,
            h * self.unit,
            c,
        );
    }
}

/// Something drawn standing in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Thing {
    Camp,
    Building(usize),
    Villager(usize),
    /// A tree sprite: an index into this frame's stands.
    Tree(usize),
    /// Something the player placed: an index into this frame's pieces.
    Placed(usize),
    /// A garden: an index into this frame's.
    Garden(usize),
    /// A small animal: its number among this frame's.
    Critter(usize),
    /// Something set out for a gathering: an index into this frame's.
    Laid(usize),
    Cart,
    Trader,
    /// Somebody from elsewhere: an index into this frame's.
    Visitor(usize),
    /// Against the wall of a home whose roof is being mended.
    Ladder,
    /// An animal somebody may draw: its number among this frame's.
    Sight(usize),
    /// What was asked for on the land: an index into this frame's marks.
    Mark(usize),
}

/// A thing and where it touches the ground, in tiles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub base: f32,
    pub x: f32,
    pub thing: Thing,
}

/// Tree stand `i` in the depth order: it touches the ground at its foot.
pub fn tree_drawn(i: usize, stand: &Stand) -> Drawn {
    let t = TILE_PX as f32;
    Drawn {
        base: stand.foot.1 as f32 / t,
        x: stand.foot.0 as f32 / t,
        thing: Thing::Tree(i),
    }
}

/// Building `i` in the depth order: it meets the ground along its
/// footprint's south edge, and stands across the middle of its footprint.
pub fn building_drawn(i: usize, b: &Building, world: &terrarium_core::World) -> Drawn {
    let (base, x) = footing(b, world);
    Drawn {
        base,
        x,
        thing: Thing::Building(i),
    }
}

/// Where a building meets the ground: its footprint's south edge, and the
/// middle of the footprint across.
fn footing(b: &Building, world: &terrarium_core::World) -> (f32, f32) {
    let at = crate::render::structures::foot(b.kind, b.tile, world.width());
    (at.y, at.x)
}

/// A sleeper beside their own hut is inside it, out of sight (`w` is the
/// world's width in tiles).
pub fn indoors(v: &Villager, buildings: &[Building], w: u32) -> bool {
    let near = |a: u32, b: u32| (a % w).abs_diff(b % w) <= 1 && (a / w).abs_diff(b / w) <= 1;
    v.sleeping
        && v.home
            .is_some_and(|h| buildings.iter().any(|b| b.id == h && near(b.tile, v.tile)))
}

/// Back to front: whatever stands further north (smaller base) is drawn
/// first, so a villager walking behind a hut goes behind it. Ties run left
/// to right.
pub fn depth_sort(items: &mut [Drawn]) {
    items.sort_by(|a, b| a.base.total_cmp(&b.base).then(a.x.total_cmp(&b.x)));
}

fn visible(p: Vec2, min: Vec2, max: Vec2) -> bool {
    p.x >= min.x - 2.0 && p.y >= min.y - 2.0 && p.x <= max.x + 2.0 && p.y <= max.y + 2.0
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    sim: &SimState,
    cfg: &SimConfig,
    cam: &Camera,
    screen: Vec2,
    alpha: f32,
    selected: Selection,
    t: f64,
    folk: &mut Folk,
    trees: &mut TreeSprites,
    structures: &mut StructureSprites,
    look: Look,
    (found, find_sprites): (&[Mark], &FindSprites),
    things: (&DecorSprites, &[Piece]),
    (laid, gathering): (&[Laid], &GatherSprites),
    (trade, trade_sprites, lit_tiles): (Option<&Seen>, &CartSprites, &[u32]),
    (guests, guest_sprites): (&[visitors::Seen], &VisitorSprites),
    critters: &Critters,
    sights: &Sights,
    mark_sprites: &mut MarkSprites,
    (windows, dark): (&[Window], f32),
) -> Vec<usize> {
    let season = look.season();
    let w = sim.world.width();
    let tier = lod::tier(cam.scale);
    if tier == Tier::Far {
        draw_far(sim, cam, screen, alpha, selected);
        return Vec::new();
    }
    let (min, max) = cam.visible_world(screen);

    // Everything standing in view, back to front.
    let mut items = Vec::with_capacity(sim.villagers.len() + sim.buildings.len() + 1);
    let camp = tile_center(sim.camp.tile, w);
    if visible(camp, min, max) {
        items.push(Drawn {
            base: camp.y + 0.5,
            x: camp.x,
            thing: Thing::Camp,
        });
    }
    structures.prepare(season);
    let there = |b: &&Building| Some(b.id) != selected.lifted;
    let there = sim.buildings.iter().enumerate().filter(|(_, b)| there(b));
    for (i, b) in there {
        let d = building_drawn(i, b, &sim.world);
        if visible(vec2(d.x, d.base), min, max) {
            items.push(d);
            if home_there(b) {
                structures.prepare_home(home_look(sim, b.id));
            }
        }
    }
    if let Some(p) = selected.preview {
        structures.prepare_home(p.home);
    }
    let lit = selected.home(sim);
    if let Some(id) = lit {
        structures.prepare_rim(home_look(sim, id));
    }
    let dug = sim.estate.lots.iter();
    let dug = dug.filter_map(|l| sim.garden_tiles(l.building).first().copied());
    let gardens: Vec<(u32, f32)> = dug
        .map(|t| (t, 1.0))
        .chain(selected.preview.and_then(|p| p.garden).map(|t| (t, GHOST)))
        .collect();
    for (i, &(west, _)) in gardens.iter().enumerate() {
        let at = crate::render::structures::garden_foot(west, w);
        if visible(at, min, max) {
            items.push(Drawn {
                base: at.y,
                x: at.x,
                thing: Thing::Garden(i),
            });
        }
    }
    // At full size the woods' trees are sprites, sorted with everyone else.
    let mut stands: Vec<Stand> = if lod::chunk_level(cam.real_scale()) == Level::Full {
        trees.prepare(look);
        paint::stands(
            &sim.world,
            Some(sim.camp.tile),
            min.x as i32 - 2,
            min.y as i32 - 1,
            max.x as i32 + 2,
            max.y as i32 + 4,
        )
    } else {
        Vec::new()
    };
    finds::clear_saplings(&mut stands, found);
    let wears = |s: &Stand| Painter::index(&sim.world, Some(sim.camp.tile), look, s);
    let glows = |s: &Stand| lit_tiles.contains(&s.tile);
    stands
        .iter()
        .filter(|s| glows(s))
        .for_each(|s| trees.prepare_rim(wears(s)));
    // Rocks and the store have no picture of their own to light up.
    for &tile in lit_tiles
        .iter()
        .filter(|&&t| !stands.iter().any(|s| s.tile == t))
    {
        light_up(tile, w, cam, screen);
    }
    items.extend(stands.iter().enumerate().map(|(i, s)| tree_drawn(i, s)));
    mark_sprites.prepare(look);
    for lot in marks::lots(sim, min, max) {
        if let Some(earth) = lot.earth() {
            mark_sprites.draw(&earth, cam, screen);
        }
        lot.draw(cam, screen);
    }
    let asked = marks::seen(sim, min, max);
    items.extend(asked.iter().enumerate().map(|(i, m)| Drawn {
        base: m.base,
        x: m.x(),
        thing: Thing::Mark(i),
    }));
    let mut variants = vec![None; sim.villagers.len()];
    for (i, v) in sim.villagers.iter().enumerate() {
        // Everyone keeps turning, seen or not, so no one snaps around on
        // coming into view.
        let partner = v
            .task
            .partner
            .and_then(|id| sim.villagers.iter().find(|o| o.id == id))
            .map(|o| (o.id, o.fp(w)));
        let at = gather::place(sim, v);
        let sits = needs::sits(v);
        let want = at.map(|p| p.face).or(sits.then_some(Facing::Front));
        let want = want.or_else(|| sights::looks(sim, v));
        let want = want.map_or_else(|| facing::want(v, w, partner), Want::Face);
        let facing = folk.facings.face(v.id, want, t);
        let p = villager_pos(v, w, alpha) + gathering.shift(v.id);
        let p = p + decor::on_deck(things.1, p);
        if !visible(p, min, max) || indoors(v, &sim.buildings, w) {
            continue;
        }
        let who = sim.personality(v.id);
        let age = if v.is_child(sim.tick, cfg) {
            Age::Child
        } else if v.age_years(sim.tick, &cfg.time) >= cfg.life.elder_age {
            Age::Elder
        } else {
            Age::Adult
        };
        let mut var = folk.variant(who.name(), sim.soul(v.id));
        var.elder = age == Age::Elder;
        if folk.prepare(var) {
            let seat = at.map_or(sits.then_some(Seat::Ground), |p| p.seat);
            variants[i] = Some((var, who, age, facing, seat));
        }
        items.push(Drawn {
            base: p.y + FEET,
            x: p.x,
            thing: Thing::Villager(i),
        });
    }
    if folk.facings.len() > sim.villagers.len() + 32 {
        let ids: Vec<u32> = sim.villagers.iter().map(|v| v.id).collect();
        folk.facings.keep_only(&ids);
    }
    folk.upload(dark);
    folk.soften(cam);
    let (pictures, placed) = things;
    for (i, p) in placed.iter().enumerate() {
        if p.item.way() && decor::in_view(p, min, max) {
            items.push(Drawn {
                base: p.over_base(),
                x: p.foot.x,
                thing: Thing::Placed(i),
            });
        }
        if !p.item.flat() && decor::in_view(p, min, max) {
            decor::draw_shadow(p, cam, screen);
            items.push(Drawn {
                base: p.foot.y,
                x: p.foot.x,
                thing: Thing::Placed(i),
            });
        }
    }
    items.extend(critters.standing().map(|(i, x, base)| Drawn {
        base,
        x,
        thing: Thing::Critter(i),
    }));
    let about = sights.standing(sim).into_iter();
    items.extend(about.map(|(i, x, base)| Drawn {
        base,
        x,
        thing: Thing::Sight(i),
    }));
    let standing = laid.iter().enumerate().filter(|(_, l)| !l.bit.flat());
    items.extend(standing.map(|(i, l)| Drawn {
        base: l.base,
        x: l.foot.x,
        thing: Thing::Laid(i),
    }));
    if let Some(c) = trade.filter(|c| visible(c.foot, min - 2.0, max + 2.0)) {
        items.push(Drawn {
            base: c.foot.y,
            x: c.foot.x,
            thing: Thing::Cart,
        });
        items.push(Drawn {
            base: c.trader.foot.y,
            x: c.trader.foot.x,
            thing: Thing::Trader,
        });
    }
    for (i, v) in guests.iter().enumerate() {
        if visible(v.foot, min, max) {
            items.push(Drawn {
                base: v.foot.y,
                x: v.foot.x,
                thing: Thing::Visitor(i),
            });
        }
    }
    let ladder = needs::ladder(sim).filter(|&at| visible(at, min, max));
    items.extend(ladder.map(|at| Drawn {
        base: at.y,
        x: at.x,
        thing: Thing::Ladder,
    }));
    depth_sort(&mut items);

    // An event with nothing set out: the ground it is on.
    let fair = selected.sight == Some(Sees::Fair);
    if let Some(g) = sim.gather.now().filter(|_| fair && laid.is_empty()) {
        light_up(g.tile, w, cam, screen);
    }
    for item in &items {
        match item.thing {
            Thing::Camp => {
                let c = &sim.camp;
                let spots = crate::render::structures::pile_spots(&sim.world, c.tile);
                let stock = [c.food, c.wood, c.stone];
                let fire = (!gather::tall(sim)).then_some(t);
                structures.draw_camp(camp, spots, stock, fire, cam, screen);
            }
            Thing::Laid(i) => {
                if fair {
                    guest_sprites.draw_rim(&laid[i], cam, screen);
                }
                gathering.draw(&laid[i], t, WHITE, cam, screen);
            }
            Thing::Visitor(i) => {
                guest_sprites.draw(&guests[i], (dark, tier != Tier::Middle), cam, screen);
            }
            Thing::Critter(i) => critters.draw_one(i, cam, screen),
            Thing::Sight(i) => sights.draw_one(i, sim, t, cam, screen),
            Thing::Mark(i) => mark_sprites.draw(&asked[i], cam, screen),
            Thing::Ladder => {
                if let Some(at) = ladder {
                    structures.draw_ladder(at, cam, screen);
                }
            }
            Thing::Garden(i) => {
                let (west, solid) = gardens[i];
                let tint = Color::new(1.0, 1.0, 1.0, solid);
                structures.draw_garden(west, w, tint, cam, screen);
            }
            Thing::Placed(i) if placed[i].item.way() => {
                pictures.draw_over(&placed[i], WHITE, cam, screen);
            }
            Thing::Placed(i) => {
                if selected.sight == Some(Sees::Thing(placed[i].id)) {
                    pictures.draw_rim(&placed[i], cam, screen);
                }
                pictures.draw(&placed[i], WHITE, cam, screen);
            }
            Thing::Cart => {
                if let Some(c) = trade {
                    trade_sprites.draw(c, cam, screen);
                }
            }
            Thing::Trader => {
                if let Some(c) = trade {
                    let unit = cam.scale * folk::size(false) / ART_PER_TILE;
                    trade_sprites.draw_trader(c, (unit, dark), cam, screen);
                }
            }
            Thing::Tree(i) => {
                if glows(&stands[i]) {
                    trees.draw_rim(&stands[i], wears(&stands[i]), t as f32, cam, screen);
                }
                trees.draw(&stands[i], wears(&stands[i]), t as f32, cam, screen);
            }
            Thing::Building(i) => {
                let b = &sim.buildings[i];
                let (base, x) = footing(b, &sim.world);
                let foot = vec2(x, base);
                if home_there(b) {
                    let now = home_look(sim, b.id);
                    let shown = selected.preview.filter(|p| p.id == b.id);
                    let home = shown.map_or(now, |p| p.home);
                    // See-through while it is only a thought; paint is not.
                    let size = |h: homes::Home| (h.big, h.warmth, h.grand.step);
                    let other = size(home) != size(now);
                    let solid = if other { GHOST } else { 1.0 };
                    let tint = Color::new(1.0, 1.0, 1.0, solid);
                    if lit == Some(b.id) {
                        structures.draw_rim(home, foot, WHITE, cam, screen);
                    }
                    structures.draw_home(home, foot, tint, cam, screen);
                    if home == now {
                        light::draw_glass(windows, b.id, dark, cam, screen);
                    }
                    // Each chimney puffs on its own beat, unless it is cold.
                    if home.warmth != Warmth::Cold {
                        let beat = f64::from(b.tile % 7) * 0.37;
                        structures.draw_smoke(home, foot, t + beat, cam, screen);
                    }
                } else {
                    let top = structures.draw_building(b.kind, b.complete(), foot, cam, screen);
                    // How far along the build is, over the frame.
                    let frac = b.progress as f32 / b.required.max(1) as f32;
                    let left = cam.world_to_screen(foot - vec2(0.5, 0.0), screen);
                    let y = top.unwrap_or(left.y - cam.scale) - 6.0;
                    if !b.complete() {
                        let wide = cam.scale;
                        draw_rectangle(left.x, y, wide, 4.0, Color::new(0.23, 0.16, 0.21, 0.8));
                        draw_rectangle(
                            left.x,
                            y,
                            wide * frac,
                            4.0,
                            Color::new(0.50, 0.86, 0.40, 1.0),
                        );
                    }
                }
                if selected.building == Some(b.id) {
                    let half = (x - (b.tile % w) as f32) * cam.scale;
                    let s = cam.world_to_screen(foot, screen);
                    let h = 2.0 * half;
                    draw_rectangle_lines(s.x - half, s.y - h, 2.0 * half, h, 2.0, SELECT);
                }
            }
            Thing::Villager(i) => {
                let v = &sim.villagers[i];
                let p = villager_pos(v, w, alpha) + gathering.shift(v.id);
                let p = p + decor::on_deck(placed, p);
                let child = v.is_child(sim.tick, cfg);
                let k = folk::size(child);
                match variants[i] {
                    Some((var, who, age, facing, seat)) => {
                        let unit = cam.scale * k / ART_PER_TILE;
                        let feet = cam.on_pixel(p + vec2(0.0, FEET), screen);
                        let working = matches!(v.task.stage, Stage::Work);
                        let action = doing(sim, v);
                        let act = acts::act(action, working, v.is_moving(), v.sleeping);
                        let mut frame = acts::frame(act, who, v.id, age, t);
                        frame.pose.seat = seat;
                        // Who was clicked thinks of it in a larger bubble.
                        let wish = sim.neighbors.request_of(v.id);
                        let wish = wish.filter(|_| selected.villager != Some(v.id));
                        let wish = wish.map(|r| wish_icon(r.kind));
                        let lacks = needs::thought(sim, cfg, v.id);
                        let lacks =
                            lacks.filter(|_| !v.sleeping && selected.villager != Some(v.id));
                        // What would help shows what it would do.
                        let lifted = selected.lifts && lacks == Some(Icon::Low);
                        let wish = wish.or(lacks.filter(|_| !lifted));
                        if wish.is_some() || selected.villager == Some(v.id) {
                            frame.emote = None;
                        } else if lifted {
                            let glad = [Emote::Heart, Emote::Note];
                            frame.emote = Some(glad[v.id as usize % 2]);
                        }
                        if tier == Tier::Middle {
                            // Under a pixel here: a blink or a bubble only flickers.
                            frame.emote = None;
                            frame.pose.blink = v.sleeping;
                        }
                        // A soft shadow grounds them on any ground.
                        let sh = folk::shadow(unit, v.sleeping);
                        let c = feet + sh.offset;
                        let ink = Color::from_rgba(0x3b, 0x2a, 0x35, 255);
                        let up = seat.is_some_and(|s| s.up_on_it(facing.view()));
                        let alpha = if up { 0.0 } else { sh.alpha };
                        draw_ellipse(
                            c.x,
                            c.y,
                            sh.radii.x,
                            sh.radii.y,
                            0.0,
                            Color { a: alpha, ..ink },
                        );
                        let behind = facing.view() == crate::art::book::View::Back;
                        let held = sim.finds.held_by(v.id).filter(|_| !v.sleeping);
                        let held = held.filter(|_| tier != Tier::Middle);
                        let hands = finds::held_at(facing.view(), facing.mirrored());
                        let draw_load = || {
                            if let Some((good, _)) = v.carrying.filter(|_| !v.sleeping) {
                                trade_sprites.draw_load(good, feet, unit, facing);
                            }
                        };
                        let draw_held = || {
                            if let Some(what) = held {
                                let up = (HEIGHT - frame.lift.abs()) as f32;
                                let out = hands.0 as f32 - WIDTH as f32 * 0.5;
                                let mid = vec2(out, hands.1 as f32 - up) * unit;
                                find_sprites.draw_held(what, feet + mid, unit);
                            }
                        };
                        if behind {
                            // Seen from behind, the load is hidden by the body.
                            draw_load();
                            draw_held();
                        }
                        folk.draw(var, frame, facing, feet, (unit, cam.dpi), v.sleeping);
                        if !behind {
                            draw_load();
                            draw_held();
                        }
                        if act == Act::Draw && tier != Tier::Middle {
                            let lift = vec2(0.0, frame.lift as f32 * unit);
                            sights.draw_pad(feet + lift, unit, facing.mirrored());
                        }
                        if let Some(i) = wish {
                            let up = (t * 0.7 + f64::from(v.id) * 0.61).rem_euclid(2.0) as i32;
                            folk.draw_wish(i, feet, (unit, cam.dpi), up);
                        }
                        if selected.villager == Some(v.id) {
                            let half = WIDTH as f32 * unit * 0.5 + 2.0;
                            let top = feet.y - HEIGHT as f32 * unit - 2.0;
                            let h = feet.y + 2.0 - top;
                            draw_rectangle_lines(feet.x - half, top, 2.0 * half, h, 2.0, SELECT);
                        }
                    }
                    None => {
                        let s = cam.world_to_screen(p, screen);
                        draw_rectangle(s.x - 1.5, s.y - 1.5, 3.0, 3.0, shirt(sim.soul(v.id)));
                        if selected.villager == Some(v.id) {
                            let r = (cam.scale * 0.6).max(5.0);
                            draw_rectangle_lines(s.x - r, s.y - r, 2.0 * r, 2.0 * r, 2.0, SELECT);
                        }
                    }
                }
            }
        }
    }

    if let Some(p) = placed.iter().find(|p| selected.placed == Some(p.id)) {
        let (wide, deep) = p.size();
        let size = vec2(wide as f32, deep as f32);
        let a = cam.world_to_screen(p.foot - vec2(size.x * 0.5, size.y), screen);
        let size = size * cam.scale;
        draw_rectangle_lines(a.x, a.y, size.x, size.y, 2.0, SELECT);
    }

    // Petals and leaves drift down from the broadleaf trees in view.
    let texel = cam.scale / TILE_PX as f32;
    let falling = Falling::on(look);
    let most = falling.most();
    for (s, k) in stands.iter().flat_map(|s| (0..most).map(move |k| (s, k))) {
        if let Some(((x, y), c)) = crate::render::clutter::leaf(s, &falling, t as f32, k) {
            let p = cam.on_pixel(vec2(x, y) / TILE_PX as f32, screen);
            draw_rectangle(
                p.x,
                p.y,
                2.0 * texel,
                texel,
                Color::from_rgba(c[0], c[1], c[2], 255),
            );
        }
    }
    hidden(&items, windows, sim, placed)
}

/// Which windows somebody or something stands before.
fn hidden(items: &[Drawn], windows: &[Window], sim: &SimState, placed: &[Piece]) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, w) in windows.iter().enumerate().filter(|(_, w)| w.lit) {
        let own = |d: &Drawn| match d.thing {
            Thing::Building(b) => sim.buildings[b].id == w.home,
            _ => false,
        };
        // A home out of view or in hand shows no windows at all.
        let Some(at) = items.iter().position(own) else {
            out.push(i);
            continue;
        };
        let p = w.place();
        let before = |d: &Drawn| light::hides(vec2(d.x, d.base), bulk(d.thing, placed), p);
        if items[at + 1..].iter().any(before) {
            out.push(i);
        }
    }
    out
}

/// About how far a thing reaches to each side of its foot, and up, in tiles.
fn bulk(thing: Thing, placed: &[Piece]) -> (f32, f32) {
    match thing {
        Thing::Villager(_) | Thing::Visitor(_) | Thing::Trader => (0.5, 1.4),
        Thing::Building(_) => (1.4, 2.8),
        Thing::Tree(_) => (1.1, 2.9),
        // Lamps and windows shine on over its rails.
        Thing::Placed(i) if placed[i].item.way() => (0.0, 0.0),
        Thing::Placed(i) => (placed[i].size().0 as f32 * 0.5 + 0.1, 2.6),
        Thing::Garden(_) => (1.1, 1.2),
        Thing::Cart => (2.6, 2.0),
        Thing::Laid(_) => (1.3, 2.0),
        Thing::Ladder => (0.4, 1.9),
        Thing::Camp => (0.5, 0.8),
        Thing::Critter(_) | Thing::Sight(_) | Thing::Mark(_) => (0.0, 0.0),
    }
}

/// Far out: the town as a soft marker under a cluster of roofs, instead of
/// villagers as dots and buildings as smudges. The map view draws the land.
fn draw_far(sim: &SimState, cam: &Camera, screen: Vec2, alpha: f32, selected: Selection) {
    let w = sim.world.width();
    let ring = |p: Vec2| {
        let s = cam.world_to_screen(p, screen);
        draw_circle_lines(s.x, s.y, 7.0, 2.0, SELECT);
    };
    let camp = cam.world_to_screen(tile_center(sim.camp.tile, w), screen);
    let r = lod::town_marker_radius(sim.villagers.len() as u32, cam.scale);
    draw_circle(camp.x, camp.y, r, Color::new(1.0, 0.86, 0.56, 0.30));
    draw_circle(camp.x, camp.y, r * 0.55, Color::new(1.0, 0.90, 0.66, 0.45));
    draw_circle_lines(camp.x, camp.y, r, 1.5, Color::new(0.231, 0.165, 0.208, 0.7));
    // A spark for the campfire.
    draw_rectangle(camp.x - 1.5, camp.y - 1.5, 3.0, 3.0, FLAG);

    let g = (cam.scale * 1.5).max(6.0).round();
    let lit = selected.home(sim);
    for b in &sim.buildings {
        let c = cam.on_pixel(tile_center(b.tile, w), screen);
        let fade = if b.complete() { 1.0 } else { 0.5 };
        let with = |c: Color| Color::new(c.r, c.g, c.b, fade);
        match b.kind {
            // Fields show on the map as farmland.
            BuildingKind::Farm => {}
            BuildingKind::Well => {
                draw_circle(c.x, c.y, g * 0.3 + 1.0, with(OUTLINE));
                draw_circle(c.x, c.y, g * 0.3, with(WATER));
            }
            BuildingKind::Hut | BuildingKind::Storehouse => {
                let (roof, wall) = if b.kind == BuildingKind::Hut {
                    let dyed = usize::from(sim.estate.lot(b.id).roof);
                    let [r, g, b] = homes::ROOFS[dyed % homes::ROOFS.len()][1];
                    let roof = if dyed == 0 {
                        ROOF
                    } else {
                        Color::from_rgba(r, g, b, 255)
                    };
                    (roof, WALL)
                } else {
                    (BARN, HAY)
                };
                // A little house: outlined walls under a pointed roof.
                let edge = if lit == Some(b.id) { SELECT } else { OUTLINE };
                let (x0, y0) = (c.x - g * 0.5, c.y - g * 0.5);
                draw_rectangle(
                    x0 - 1.0,
                    y0 + g * 0.4 - 1.0,
                    g + 2.0,
                    g * 0.6 + 2.0,
                    with(edge),
                );
                draw_rectangle(x0, y0 + g * 0.4, g, g * 0.6, with(wall));
                let top = vec2(c.x, y0 - 2.0);
                let (l, rr) = (
                    vec2(x0 - 2.0, y0 + g * 0.5),
                    vec2(x0 + g + 2.0, y0 + g * 0.5),
                );
                draw_triangle(
                    top - vec2(0.0, 1.0),
                    l - vec2(1.0, 0.0),
                    rr + vec2(1.0, 0.0),
                    with(edge),
                );
                draw_triangle(top, l, rr, with(roof));
            }
        }
        if selected.building == Some(b.id) {
            ring(tile_center(b.tile, w));
        }
    }
    if let Some(id) = selected.villager
        && let Some(v) = sim.villagers.iter().find(|v| v.id == id)
    {
        ring(villager_pos(v, w, alpha));
    }
}

/// What `v` is doing, as it looks: getting wood for the cart is chopping.
pub fn doing(sim: &SimState, v: &Villager) -> Action {
    let good = sim.trade.visit().and_then(|c| c.order()).map(|o| o.good);
    match (v.task.action, good) {
        (Action::Haul, Some(Good::Wood)) => Action::Chop,
        (Action::Haul, Some(Good::Stone)) => Action::Quarry,
        (a, _) => a,
    }
}

/// Light on a tile something would be taken from.
fn light_up(tile: u32, w: u32, cam: &Camera, screen: Vec2) {
    let [r, g, b] = homes::PICKED;
    let at = vec2((tile % w) as f32, (tile / w) as f32);
    let (a, b2) = (cam.on_pixel(at, screen), cam.on_pixel(at + 1.0, screen));
    let ink = |a: f32| {
        let part = |c: u8| f32::from(c) / 255.0;
        Color::new(part(r), part(g), part(b), a)
    };
    let edge = (cam.scale / TILE_PX as f32).max(1.0);
    draw_rectangle(a.x, a.y, b2.x - a.x, b2.y - a.y, ink(0.28));
    draw_rectangle_lines(a.x, a.y, b2.x - a.x, b2.y - a.y, 2.0 * edge, ink(0.9));
}

/// The light around the home of who was clicked, once more over the night,
/// which would dim it: as bright as it is dark.
pub fn draw_home_light(
    sim: &SimState,
    selected: Selection,
    structures: &StructureSprites,
    darkness: f32,
    cam: &Camera,
    screen: Vec2,
) {
    if lod::tier(cam.scale) == Tier::Far {
        return;
    }
    let lit = selected.home(sim);
    if let Some(b) = sim.buildings.iter().find(|b| Some(b.id) == lit) {
        let (base, x) = footing(b, &sim.world);
        let tint = Color::new(1.0, 1.0, 1.0, darkness);
        structures.draw_rim(home_look(sim, b.id), vec2(x, base), tint, cam, screen);
    }
}

/// Warm light from the campfire and huts (not farms, stores, or wells), over the plain night: only where
/// `render::light` cannot be drawn. `darkness` runs from 0 (day) to 1 (deep night).
pub fn draw_lights(
    sim: &SimState,
    cam: &Camera,
    screen: Vec2,
    darkness: f32,
    things: (&DecorSprites, &[Piece]),
) {
    if darkness <= 0.01 {
        return;
    }
    let w = sim.world.width();
    let (min, max) = cam.visible_world(screen);
    let glow = |p: Vec2, radius_tiles: f32, strength: f32| {
        if !visible(p, min - radius_tiles, max + radius_tiles) {
            return;
        }
        let s = cam.world_to_screen(p, screen);
        // Stacked translucent disks approximate a soft radial falloff.
        const RINGS: u32 = 8;
        for i in 0..RINGS {
            let r = 1.0 - i as f32 / RINGS as f32;
            draw_circle(
                s.x,
                s.y,
                radius_tiles * r * cam.scale,
                Color::new(1.0, 0.62, 0.24, 0.05 * strength * darkness),
            );
        }
    };
    glow(tile_center(sim.camp.tile, w), 5.0, 1.0);
    for (at, reach) in gather::lights(sim).into_iter().chain(cart::light(sim)) {
        glow(at, reach, 1.0);
    }
    for b in sim
        .buildings
        .iter()
        .filter(|b| b.complete() && b.kind == BuildingKind::Hut)
    {
        // No light is on in a cold home.
        if home_look(sim, b.id).warmth == Warmth::Cold {
            continue;
        }
        let (base, x) = footing(b, &sim.world);
        let (wide, bright) = if sim.estate.lot(b.id).hearth {
            (2.4, 1.2)
        } else {
            (1.4, 0.8)
        };
        glow(vec2(x, base - 0.6), wide, bright);
    }
    if lod::tier(cam.scale) == Tier::Far {
        return;
    }
    let (pictures, placed) = things;
    for p in placed
        .iter()
        .filter(|p| decor::in_view(p, min - 3.0, max + 3.0))
    {
        let lights = pictures.lights(p);
        // Lights close together share their strength.
        let each = 1.0 / (lights.len() as f32).sqrt();
        for (at, reach) in lights {
            glow(at, reach, 1.0 * each);
        }
    }
}

/// The sign at the camp that a letter waits: a mailbox with its flag up.
/// Drawn after the night tint so it stays readable from across the desktop.
pub fn draw_mailbox(sim: &SimState, cam: &Camera, screen: Vec2, t: f64) {
    if sim.mailbox.unread() == 0 {
        return;
    }
    let camp = tile_center(sim.camp.tile, sim.world.width());
    let (min, max) = cam.visible_world(screen);
    if !visible(camp, min, max) {
        return;
    }
    let s = Sprite::at(camp + vec2(-1.6, -1.2), cam, screen);
    s.rect(3.5, 3.0, 1.0, 5.0, WOOD);
    s.rect(2.0, 2.0, 4.0, 2.5, MAILBOX);
    // The flag lifts and dips a little, like it is waving.
    let lift = (t * 3.0).sin() as f32 * 0.4;
    s.rect(5.5, -0.5 + lift, 0.6, 3.0, WOOD);
    s.rect(6.1, -0.5 + lift, 2.0, 1.4, FLAG);
}

#[cfg(test)]
mod tests {
    #[test]
    fn far_off_villagers_wear_no_grass_colored_shirts() {
        use crate::art::canvas::delta_e;
        use crate::art::kit;
        use terrarium_core::time::Hemisphere;
        // Any day of the year, grass and snow alike.
        let ground: Vec<[u8; 3]> = (1..=12)
            .flat_map(|m| (1..=31).step_by(3).map(move |d| (m, d)))
            .map(|(m, d)| Look::on(m, d, Hemisphere::North))
            .flat_map(|l| {
                let p = kit::palette(l);
                p.grass
                    .into_iter()
                    .chain(p.bare)
                    .chain([p.tuft, p.bare_tuft])
            })
            .collect();
        for id in 0..8 {
            let c = shirt(id);
            let rgb = [c.r, c.g, c.b].map(|v| (v * 255.0).round() as u8);
            let near = ground
                .iter()
                .map(|&g| delta_e(rgb, g))
                .fold(f32::MAX, f32::min);
            assert!(
                near >= 24.0,
                "shirt {id} {rgb:02x?} is {near:.1} from the grass"
            );
        }
    }

    use super::*;
    use terrarium_core::SimConfig;

    #[test]
    fn interpolation_moves_between_ticks() {
        let cfg = SimConfig::embedded().unwrap();
        let mut sim = SimState::new(42, &cfg).unwrap();
        let w = sim.world.width();
        for _ in 0..2_000 {
            sim.step(&cfg);
            if let Some(v) = sim.villagers.iter().find(|v| v.prev_fp != v.fp(w)) {
                let a = villager_pos(v, w, 0.0);
                let b = villager_pos(v, w, 1.0);
                let mid = villager_pos(v, w, 0.5);
                assert!((mid - (a + b) * 0.5).length() < 1e-4);
                assert_ne!(a, b);
                return;
            }
        }
        panic!("no villager moved in 2000 ticks");
    }

    #[test]
    fn things_further_back_are_drawn_first() {
        let d = |base, x, thing| Drawn { base, x, thing };
        let hut = d(10.5, 4.5, Thing::Building(0));
        let behind = d(10.35, 4.6, Thing::Villager(0));
        let front = d(11.35, 4.4, Thing::Villager(1));
        let beside = d(10.5, 2.0, Thing::Villager(2));
        let mut v = vec![front, hut, behind, beside];
        depth_sort(&mut v);
        let order: Vec<Thing> = v.iter().map(|d| d.thing).collect();
        assert_eq!(
            order,
            [
                Thing::Villager(0),
                Thing::Villager(2),
                Thing::Building(0),
                Thing::Villager(1)
            ]
        );
    }

    #[test]
    fn picks_nearest_villager_within_radius() {
        let cfg = SimConfig::embedded().unwrap();
        let sim = SimState::new(42, &cfg).unwrap();
        let w = sim.world.width();
        let target = villager_pos(&sim.villagers[3], w, 0.0) + vec2(0.1, 0.0);
        let picked = pick_villager(&sim, target, 0.0, 0.8).unwrap();
        let d = villager_pos(sim.villager(picked).unwrap(), w, 0.0).distance(target);
        assert!(d <= 0.1 + 1e-4);
        assert!(pick_villager(&sim, vec2(-50.0, -50.0), 0.0, 0.8).is_none());
    }

    #[test]
    fn picks_the_building_under_the_pointer() {
        let cfg = SimConfig::embedded().unwrap();
        let mut sim = SimState::new(42, &cfg).unwrap();
        let w = sim.world.width();
        let t = sim.camp.tile + 3;
        sim.buildings.push(Building {
            id: 7,
            kind: terrarium_core::camp::BuildingKind::Well,
            tile: t,
            progress: 0,
            required: 10,
            capacity: 0,
            residents: Vec::new(),
        });
        let c = tile_center(t, w);
        assert_eq!(pick_building(&sim, c + vec2(0.3, -0.4)), Some(7));
        assert_eq!(pick_building(&sim, c + vec2(1.0, 0.0)), None);
        assert_eq!(pick_building(&sim, vec2(-5.0, -5.0)), None);
        // A hut is picked on any of its four tiles, and not beside them.
        let hut = sim.camp.tile + 6 * w;
        sim.buildings.push(Building {
            id: 8,
            kind: BuildingKind::Hut,
            tile: hut,
            progress: 0,
            required: 10,
            capacity: 2,
            residents: Vec::new(),
        });
        let h = tile_center(hut, w);
        for d in [
            vec2(0.0, 0.0),
            vec2(1.0, 0.0),
            vec2(0.0, -1.0),
            vec2(1.0, -1.0),
        ] {
            assert_eq!(pick_building(&sim, h + d), Some(8), "{d}");
        }
        assert_eq!(pick_building(&sim, h + vec2(2.0, -1.0)), None);
        assert_eq!(pick_building(&sim, h + vec2(0.0, -2.0)), None);
    }

    #[test]
    fn houses_stand_across_their_whole_footprint_in_the_depth_order() {
        let cfg = SimConfig::embedded().unwrap();
        let sim = SimState::new(42, &cfg).unwrap();
        let world = &sim.world;
        let t = world.idx(10, 10) as u32;
        let b = |kind| Building {
            id: 1,
            kind,
            tile: t,
            progress: 1,
            required: 1,
            capacity: 0,
            residents: Vec::new(),
        };
        let hut = building_drawn(3, &b(BuildingKind::Hut), world);
        assert_eq!(hut.thing, Thing::Building(3));
        assert_eq!((hut.base, hut.x), (11.0, 11.0));
        let well = building_drawn(4, &b(BuildingKind::Well), world);
        assert_eq!((well.base, well.x), (11.0, 10.5));
        // Someone walking past the back wall (the row north of the house)
        // goes behind it; someone on the row south of it, in front.
        let at = |y: f32, i| Drawn {
            base: y + 0.5 + FEET,
            x: 11.0,
            thing: Thing::Villager(i),
        };
        let mut v = vec![at(11.0, 1), hut, at(8.0, 0)];
        depth_sort(&mut v);
        let order: Vec<Thing> = v.iter().map(|d| d.thing).collect();
        assert_eq!(
            order,
            [Thing::Villager(0), Thing::Building(3), Thing::Villager(1)]
        );
    }

    #[test]
    fn trees_take_their_place_in_the_depth_order() {
        let st = crate::render::paint::Stand {
            tile: 5 * 64 + 3,
            stage: crate::art::kit::Stage::Full,
            look: 0,
            foot: (3 * 16 + 8, 5 * 16 + 12),
        };
        let tree = tree_drawn(4, &st);
        assert_eq!(tree.thing, Thing::Tree(4));
        assert!((5.0..6.0).contains(&tree.base), "{}", tree.base);
        let d = |base, thing| Drawn {
            base,
            x: 3.5,
            thing,
        };
        let mut v = vec![d(5.9, Thing::Villager(1)), tree, d(5.3, Thing::Villager(0))];
        depth_sort(&mut v);
        let order: Vec<Thing> = v.iter().map(|d| d.thing).collect();
        assert_eq!(
            order,
            [Thing::Villager(0), Thing::Tree(4), Thing::Villager(1)]
        );
    }

    #[test]
    fn the_home_of_who_was_clicked_lights_up() {
        let cfg = SimConfig::embedded().unwrap();
        let mut sim = SimState::new(42, &cfg).unwrap();
        let hut = |id, progress| Building {
            id,
            kind: BuildingKind::Hut,
            tile: 3 * id,
            progress,
            required: 1,
            capacity: 2,
            residents: Vec::new(),
        };
        sim.buildings = vec![hut(7, 1), hut(8, 1), hut(9, 0)];
        let ids: Vec<u32> = sim.villagers.iter().map(|v| v.id).collect();
        for (i, home) in [Some(7), Some(8), Some(9), None].into_iter().enumerate() {
            sim.villagers[i].home = home;
        }
        let who = |i: usize| Selection {
            villager: Some(ids[i]),
            ..Selection::default()
        };
        assert_eq!(who(0).home(&sim), Some(7));
        assert_eq!(who(1).home(&sim), Some(8));
        assert_eq!(who(2).home(&sim), None, "not built yet");
        assert_eq!(who(3).home(&sim), None, "no home");
        assert_eq!(Selection::default().home(&sim), None);
        let in_hand = Selection {
            lifted: Some(7),
            ..who(0)
        };
        assert_eq!(in_hand.home(&sim), None, "it is not where it stood");
        let only_house = Selection {
            building: Some(7),
            ..Selection::default()
        };
        assert_eq!(only_house.home(&sim), None, "nobody was clicked");
    }

    #[test]
    fn sleepers_beside_their_own_hut_are_indoors() {
        let cfg = SimConfig::embedded().unwrap();
        let sim = SimState::new(42, &cfg).unwrap();
        let mut v = sim.villagers[0].clone();
        let t = sim.camp.tile + 3;
        let hut = Building {
            id: 7,
            kind: BuildingKind::Hut,
            tile: t,
            progress: 10,
            required: 10,
            capacity: 2,
            residents: vec![v.id],
        };
        v.home = Some(7);
        v.tile = t + 1;
        v.sleeping = true;
        assert!(indoors(&v, std::slice::from_ref(&hut), sim.world.width()));
        v.sleeping = false;
        assert!(
            !indoors(&v, std::slice::from_ref(&hut), sim.world.width()),
            "awake, they are out"
        );
        v.sleeping = true;
        v.tile = t + 5;
        assert!(
            !indoors(&v, std::slice::from_ref(&hut), sim.world.width()),
            "asleep far from home"
        );
        v.home = None;
        v.tile = t + 1;
        assert!(
            !indoors(&v, std::slice::from_ref(&hut), sim.world.width()),
            "not their hut"
        );
    }
}
