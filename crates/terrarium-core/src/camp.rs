//! The band's camp: shared stockpile, building planning, and housing.
//! Tiers and the settlement's name live in `settlement`.

use serde::{Deserialize, Serialize};

use crate::config::{BuildingConfig, BuildingCost, SimConfig};
use crate::path::{self, Pathfinder, Reach, passable};
use crate::rng::SplitMix64;
use crate::terrain::{Resource, Terrain};
use crate::villager::{Good, Villager};
use crate::world::World;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Camp {
    pub tile: u32,
    pub food: u32,
    pub wood: u32,
    pub stone: u32,
}

impl Camp {
    pub fn new(tile: u32) -> Self {
        Self {
            tile,
            food: 0,
            wood: 0,
            stone: 0,
        }
    }

    pub fn stock(&self, g: Good) -> u32 {
        match g {
            Good::Food => self.food,
            Good::Wood => self.wood,
            Good::Stone => self.stone,
        }
    }

    pub fn add(&mut self, g: Good, n: u32) {
        match g {
            Good::Food => self.food += n,
            Good::Wood => self.wood += n,
            Good::Stone => self.stone += n,
        }
    }

    pub fn take(&mut self, g: Good, n: u32) -> bool {
        let s = match g {
            Good::Food => &mut self.food,
            Good::Wood => &mut self.wood,
            Good::Stone => &mut self.stone,
        };
        if *s >= n {
            *s -= n;
            true
        } else {
            false
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuildingKind {
    Hut,
    // M4b. Appended so older saves decode.
    Farm,
    Storehouse,
    Well,
}

impl BuildingKind {
    pub fn name(self) -> &'static str {
        match self {
            BuildingKind::Hut => "Hut",
            BuildingKind::Farm => "Farm",
            BuildingKind::Storehouse => "Storehouse",
            BuildingKind::Well => "Well",
        }
    }

    pub fn cost(self, cfg: &BuildingConfig) -> &BuildingCost {
        match self {
            BuildingKind::Hut => &cfg.hut,
            BuildingKind::Farm => &cfg.farm,
            BuildingKind::Storehouse => &cfg.storehouse,
            BuildingKind::Well => &cfg.well,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Building {
    pub id: u32,
    pub kind: BuildingKind,
    pub tile: u32,
    pub progress: u32,
    pub required: u32,
    pub capacity: u32,
    pub residents: Vec<u32>,
}

impl Building {
    /// Ground marked out, with nothing done yet.
    pub(crate) fn site(kind: BuildingKind, tile: u32) -> Self {
        Self {
            id: 0,
            kind,
            tile,
            progress: 0,
            required: 0,
            capacity: 0,
            residents: Vec::new(),
        }
    }

    pub fn complete(&self) -> bool {
        self.progress >= self.required
    }
}

/// The tiles a building stands on, clipped to the map: a hut, barn, or
/// store covers 2 x 2 tiles (its own tile is the south-west corner, so the
/// house rises north and east of it), a well only its own tile.
pub fn footprint(world: &World, kind: BuildingKind, tile: u32) -> Vec<u32> {
    let w = world.width();
    let (x, y) = (tile % w, tile / w);
    let (wide, tall) = size(kind);
    let mut out = Vec::with_capacity((wide * tall) as usize);
    for dy in (0..tall).rev() {
        for dx in 0..wide {
            if dy <= y && x + dx < w {
                out.push((y - dy) * w + x + dx);
            }
        }
    }
    out
}

/// Tiles across and tiles tall a building of `kind` stands on.
pub fn size(kind: BuildingKind) -> (u32, u32) {
    match kind {
        BuildingKind::Well => (1, 1),
        _ => (2, 2),
    }
}

/// The tiles touching a footprint from outside (8 around), clipped to the
/// map, in a fixed order: where a farm tills its fields.
pub fn around(world: &World, kind: BuildingKind, tile: u32) -> Vec<u32> {
    let (w, h) = (i64::from(world.width()), i64::from(world.height()));
    let (x, y) = (i64::from(tile) % w, i64::from(tile) / w);
    let (wide, tall) = size(kind);
    let (wide, tall) = (i64::from(wide), i64::from(tall));
    let mut out = Vec::new();
    for ny in y - tall..=y + 1 {
        for nx in x - 1..=x + wide {
            let inside = (x..x + wide).contains(&nx) && (y - tall + 1..=y).contains(&ny);
            if !inside && nx >= 0 && ny >= 0 && nx < w && ny < h {
                out.push((ny * w + nx) as u32);
            }
        }
    }
    out
}

/// Whether a building of `kind` at `tile` stands on `t`.
pub fn covers(world: &World, kind: BuildingKind, tile: u32, t: u32) -> bool {
    let w = world.width();
    let (x, y, tx, ty) = (tile % w, tile / w, t % w, t / w);
    let (wide, tall) = size(kind);
    (x..x + wide).contains(&tx) && ty <= y && y - ty < tall
}

/// The fewest steps between two buildings: `gap` of their footprints, without
/// listing the tiles, as a site is looked for among very many.
fn apart(w: u32, a: (BuildingKind, u32), b: (BuildingKind, u32)) -> u32 {
    let sides = |(kind, tile): (BuildingKind, u32)| {
        let (wide, tall) = size(kind);
        let (x, y) = (tile % w, tile / w);
        let east = (x + wide - 1).min(w - 1);
        ((x, east), (y.saturating_sub(tall - 1), y))
    };
    let ((ax, ay), (bx, by)) = (sides(a), sides(b));
    let between = |a: (u32, u32), b: (u32, u32)| {
        let after = |a: (u32, u32), b: (u32, u32)| b.0.saturating_sub(a.1);
        after(a, b).max(after(b, a))
    };
    between(ax, bx).max(between(ay, by))
}

/// The fewest steps between any tile of one footprint and any of another.
pub(crate) fn gap(w: u32, a: &[u32], b: &[u32]) -> u32 {
    a.iter()
        .flat_map(|&p| b.iter().map(move |&q| chebyshev(w, p, q)))
        .min()
        .unwrap_or(u32::MAX)
}

pub fn chebyshev(w: u32, a: u32, b: u32) -> u32 {
    (a % w).abs_diff(b % w).max((a / w).abs_diff(b / w))
}

/// Tiles on the square ring at Chebyshev distance `r` around `center`, in a
/// fixed order, clipped to the map.
pub fn ring(w: u32, h: u32, center: u32, r: u32, mut f: impl FnMut(u32) -> bool) -> Option<u32> {
    let (cx, cy) = ((center % w) as i64, (center / w) as i64);
    let r = i64::from(r);
    let mut visit = |x: i64, y: i64| -> Option<u32> {
        if x < 0 || y < 0 || x >= i64::from(w) || y >= i64::from(h) {
            return None;
        }
        let t = y as u32 * w + x as u32;
        f(t).then_some(t)
    };
    if r == 0 {
        return visit(cx, cy);
    }
    for dx in -r..=r {
        if let Some(t) = visit(cx + dx, cy - r) {
            return Some(t);
        }
    }
    for dx in -r..=r {
        if let Some(t) = visit(cx + dx, cy + r) {
            return Some(t);
        }
    }
    for dy in -r + 1..r {
        if let Some(t) = visit(cx - r, cy + dy) {
            return Some(t);
        }
        if let Some(t) = visit(cx + r, cy + dy) {
            return Some(t);
        }
    }
    None
}

/// Nearest tile (Chebyshev rings, fixed order) within `radius` matching `f`.
pub fn nearest(
    world: &World,
    from: u32,
    radius: u32,
    mut f: impl FnMut(u32) -> bool,
) -> Option<u32> {
    (0..=radius).find_map(|r| ring(world.width(), world.height(), from, r, &mut f))
}

/// Pick the starting camp: grassland with berries, forest, and stone nearby.
pub fn choose_camp_site(world: &World, rng: &mut SplitMix64) -> u32 {
    let n = world.len() as u32;
    let (w, h) = (world.width(), world.height());
    let count = |c: u32, r: u32, pred: &dyn Fn(usize) -> bool| -> u32 {
        let (cx, cy) = ((c % w) as i64, (c / w) as i64);
        let r = i64::from(r);
        let mut k = 0;
        for y in (cy - r).max(0)..=(cy + r).min(i64::from(h) - 1) {
            for x in (cx - r).max(0)..=(cx + r).min(i64::from(w) - 1) {
                if pred((y as u32 * w + x as u32) as usize) {
                    k += 1;
                }
            }
        }
        k
    };
    let mut best: Option<(u32, u32)> = None;
    for _ in 0..400 {
        let t = rng.below(n);
        if world.terrain_at(t as usize) != Terrain::Grass || world.crossing_at(t as usize) != 0 {
            continue;
        }
        let berries = count(t, 10, &|i| world.resource_at(i) == Resource::Berries);
        let forest = count(t, 8, &|i| world.terrain_at(i) == Terrain::Forest);
        let stone = count(t, 16, &|i| world.resource_at(i) == Resource::Stone);
        let land = count(t, 6, &|i| tile_ok_for_camp(world, i));
        if berries == 0 || forest < 5 || land < 80 {
            continue;
        }
        let score = berries * 3 + forest.min(40) + stone.min(20) * 2;
        if best.is_none_or(|(s, _)| score > s) {
            best = Some((score, t));
        }
    }
    // Fallback: any grass tile, scanning in order.
    best.map(|(_, t)| t).unwrap_or_else(|| {
        (0..n)
            .find(|&t| world.terrain_at(t as usize) == Terrain::Grass)
            .unwrap_or(0)
    })
}

fn tile_ok_for_camp(world: &World, i: usize) -> bool {
    matches!(
        world.terrain_at(i),
        Terrain::Grass | Terrain::Forest | Terrain::Sand
    )
}

/// Known open grass or sand, clear of anything standing there, and not the end
/// of a ramp or bridge.
fn buildable(world: &World, t: u32) -> bool {
    let land = world.terrain_at(t as usize);
    matches!(land, Terrain::Grass | Terrain::Sand) && clear(world, t)
}

/// The same, or a bare hilltop: it looks like a meadow and is as flat. The
/// town leaves those alone by itself.
fn buildable_by_choice(world: &World, t: u32) -> bool {
    let hilltop = world.terrain_at(t as usize) == Terrain::Hills && clear(world, t);
    hilltop || buildable(world, t)
}

fn clear(world: &World, t: u32) -> bool {
    let i = t as usize;
    world.is_known(i)
        && world.resource_at(i) == Resource::None
        && world.object_at(i).is_none()
        && !world.decor_at(i)
        && !world.dug_at(i)
        && world.crossing_at(i) == 0
}

/// A building of `kind` fits at `tile`: its whole footprint is on the map,
/// buildable, and on one level, a tile clear of water and bridges all
/// round (or its sprite hangs out over the river), with an open tile on
/// that level beside its own tile to work from.
pub(crate) fn fits(world: &World, kind: BuildingKind, tile: u32) -> bool {
    fits_on(world, kind, tile, buildable)
}

/// The same for a building the player puts there.
pub(crate) fn fits_by_choice(world: &World, kind: BuildingKind, tile: u32) -> bool {
    fits_on(world, kind, tile, buildable_by_choice)
}

fn fits_on(
    world: &World,
    kind: BuildingKind,
    tile: u32,
    open: impl Fn(&World, u32) -> bool,
) -> bool {
    let foot = footprint(world, kind, tile);
    let (wide, tall) = size(kind);
    let level = world.level_at(tile as usize);
    foot.len() as u32 == wide * tall
        && foot
            .iter()
            .all(|&t| open(world, t) && world.level_at(t as usize) == level)
        && around(world, kind, tile).into_iter().all(|r| {
            let i = r as usize;
            !world.terrain_at(i).is_water() && !world.deck_at(i) && !world.dug_at(i)
        })
        && neighbors8(world, tile).into_iter().any(|n| {
            !covers(world, kind, tile, n)
                && passable(world, n)
                && world.level_at(n as usize) == level
        })
}

/// A tile a farm can till: known open grass.
pub fn fieldable(world: &World, t: u32) -> bool {
    world.is_known(t as usize)
        && world.terrain_at(t as usize) == Terrain::Grass
        && world.resource_at(t as usize) == Resource::None
        && !world.decor_at(t as usize)
        && !world.dug_at(t as usize)
}

/// The 8 tiles around `center`, clipped to the map, in a fixed order.
pub fn neighbors8(world: &World, center: u32) -> Vec<u32> {
    let mut out = Vec::with_capacity(8);
    ring(world.width(), world.height(), center, 1, |t| {
        out.push(t);
        false
    });
    out
}

/// First suitable tile in rings around the camp, spaced from the fire and
/// other buildings, and reachable from the camp. A farm keeps one more tile
/// clear than other buildings and needs room for its fields.
pub fn find_site(
    world: &World,
    camp: &Camp,
    buildings: &[Building],
    kind: BuildingKind,
    cfg: &BuildingConfig,
    pf: &mut Pathfinder,
) -> Option<u32> {
    find_free_site(world, camp, buildings, kind, cfg, pf, |_| false)
}

/// `find_site`, off the tiles that are `busy` for now.
fn find_free_site(
    world: &World,
    camp: &Camp,
    buildings: &[Building],
    kind: BuildingKind,
    cfg: &BuildingConfig,
    pf: &mut Pathfinder,
    busy: impl Fn(u32) -> bool,
) -> Option<u32> {
    let from = doorstep(world, camp);
    let free = |t| !footprint(world, kind, t).into_iter().any(&busy);
    let reached = |t| free(t) && way_in(world, from, kind, t, pf);
    // Better a house a walk away than none: woods and water may leave no room
    // any nearer.
    let rings = (0, site_reach(world, cfg).max(AROUND_TOWN));
    first_site(world, camp, buildings, kind, cfg, rings, reached).map(|(_, t)| t)
}

/// Where searches for a site start, beside the fire: the fire's own tile is
/// not walkable, and a walkable start lets a site walled off from the camp
/// fail at once instead of after a long search.
///
/// Trees, bushes, and ledges may shut a side in, and a town planned from
/// there is one nobody can walk to. So it is a side people can use the fire
/// from, and the one with the most land around it.
pub(crate) fn doorstep(world: &World, camp: &Camp) -> u32 {
    let mut sides = neighbors8(world, camp.tile);
    sides.retain(|&n| passable(world, n));
    if sides.iter().any(|&n| path::beside(world, n, camp.tile)) {
        sides.retain(|&n| path::beside(world, n, camp.tile));
    }
    let first = sides.first().copied().unwrap_or(camp.tile);
    if path::way_around(world, &[camp.tile]) {
        return first;
    }
    let around = Some((camp.tile, AROUND_TOWN));
    let mut best = (0, first);
    let mut seen: Vec<Reach> = Vec::new();
    for side in sides {
        // The same land as an earlier side's.
        if seen.iter().any(|r| r.has(side)) {
            continue;
        }
        let land = Reach::new(world, side, around, &[]);
        let wide = land.tiles().count();
        if wide > best.0 {
            best = (wide, side);
        }
        seen.push(land);
    }
    best.1
}

/// How far from the camp room is kept for the town. What the player placed may
/// fill the usual ground: it looks further then.
fn site_reach(world: &World, cfg: &BuildingConfig) -> u32 {
    if world.is_decorated() {
        cfg.max_radius.max(cfg.crowded_radius)
    } else {
        cfg.max_radius
    }
}

/// How far from the camp ways are followed when planning.
pub(crate) const AROUND_TOWN: u32 = 32;

/// The most land a house may close off.
const YARD: usize = 24;

/// A house on `foot` would keep people from a building they could walk to,
/// or close off more land than a yard. `before` is what can be walked to from
/// the camp's `doorstep`.
pub(crate) fn walls_in(
    world: &World,
    camp: &Camp,
    buildings: &[Building],
    foot: &[u32],
    (from, before): &(u32, Reach),
) -> bool {
    let (from, around) = (*from, Some((camp.tile, AROUND_TOWN)));
    let after = Reach::new(world, from, around, foot);
    let lost = before.tiles().filter(|&t| !after.has(t)).count();
    let usable = |open: &Reach, b: &Building| {
        let mut sides = neighbors8(world, b.tile).into_iter();
        sides.any(|n| open.has(n) && path::beside(world, n, b.tile))
    };
    foot.contains(&from)
        || lost > foot.len() + YARD
        || buildings
            .iter()
            .any(|b| usable(before, b) && !usable(&after, b))
}

/// Tiles `kind` keeps clear around it.
fn spacing(kind: BuildingKind, cfg: &BuildingConfig) -> u32 {
    cfg.min_spacing + u32::from(kind == BuildingKind::Farm)
}

/// A `kind` on `tile` would keep its distance from the fire and `buildings`.
pub(crate) fn spaced(
    world: &World,
    camp: &Camp,
    buildings: &[Building],
    kind: BuildingKind,
    tile: u32,
    cfg: &BuildingConfig,
) -> bool {
    let w = world.width();
    let spacing = spacing(kind, cfg);
    // The fire is one tile, like a well.
    apart(w, (kind, tile), (BuildingKind::Well, camp.tile)) >= spacing
        && buildings.iter().all(|b| {
            // Keep other buildings off a farm's fields.
            let need = if b.kind == BuildingKind::Farm {
                cfg.min_spacing + 1
            } else {
                spacing
            };
            apart(w, (kind, tile), (b.kind, b.tile)) >= need
        })
}

/// A farm on `tile` would have ground enough to till; other kinds need none.
pub(crate) fn room_for_fields(
    world: &World,
    camp: &Camp,
    buildings: &[Building],
    kind: BuildingKind,
    tile: u32,
    cfg: &BuildingConfig,
) -> bool {
    let occupied =
        |t: u32| t == camp.tile || buildings.iter().any(|b| covers(world, b.kind, b.tile, t));
    kind != BuildingKind::Farm
        || around(world, kind, tile)
            .into_iter()
            .filter(|&n| fieldable(world, n) && !occupied(n))
            .count() as u32
            >= cfg.farm_min_fields
}

/// The first tile, at least `start` and at most `reach` from the camp, where
/// `kind` fits among `buildings` and that can be `reached`; and how far out it
/// is.
fn first_site(
    world: &World,
    camp: &Camp,
    buildings: &[Building],
    kind: BuildingKind,
    cfg: &BuildingConfig,
    (start, reach): (u32, u32),
    mut reached: impl FnMut(u32) -> bool,
) -> Option<(u32, u32)> {
    let w = world.width();
    let spacing = spacing(kind, cfg);
    let around_town = Some((camp.tile, AROUND_TOWN));
    let mut walked = None;
    for r in spacing.max(1).max(start)..=reach {
        let mut candidates = Vec::new();
        ring(w, world.height(), camp.tile, r, |t| {
            // The cheapest question first.
            if buildable(world, t)
                && spaced(world, camp, buildings, kind, t, cfg)
                && fits(world, kind, t)
                && room_for_fields(world, camp, buildings, kind, t, cfg)
            {
                candidates.push(t);
            }
            false
        });
        for t in candidates {
            // Between things the player placed, a house could wall the town
            // in: it goes only where it does not.
            let foot = footprint(world, kind, t);
            if world.is_decorated() && !path::way_around(world, &foot) && reached(t) {
                let before = walked.get_or_insert_with(|| {
                    let from = doorstep(world, camp);
                    (from, Reach::new(world, from, around_town, &[]))
                });
                if walls_in(world, camp, buildings, &foot, before) {
                    continue;
                }
            }
            if reached(t) {
                return Some((r, t));
            }
        }
    }
    None
}

/// Someone can walk from `from` (beside the fire) to a tile beside the
/// site's own tile, where builders stand, without crossing the footprint
/// its walls will close. A search that fails means the site is out of
/// reach: its other sides are not tried.
fn way_in(world: &World, from: u32, kind: BuildingKind, tile: u32, pf: &mut Pathfinder) -> bool {
    let level = world.level_at(tile as usize);
    for n in neighbors8(world, tile) {
        if covers(world, kind, tile, n)
            || !passable(world, n)
            || world.level_at(n as usize) != level
        {
            continue;
        }
        match pf.find(world, from, n, 4000) {
            None => return false,
            Some(path) if path.iter().all(|&p| !covers(world, kind, tile, p)) => return true,
            Some(_) => {}
        }
    }
    false
}

/// What the camp wants to build next, ignoring sites in progress: a hut
/// while anyone is homeless, then farms, storehouses, and wells as the
/// population grows. Farms, storehouses, and wells the player `bought` come
/// on top of its own.
pub fn wanted_building(
    buildings: &[Building],
    bought: &[u32],
    villagers: &[Villager],
    cfg: &BuildingConfig,
) -> Option<BuildingKind> {
    if villagers.iter().any(|v| v.home.is_none()) {
        return Some(BuildingKind::Hut);
    }
    let pop = villagers.len() as u32;
    let own = |b: &&Building| !bought.contains(&b.id);
    let n = |k: BuildingKind| buildings.iter().filter(own).filter(|b| b.kind == k).count() as u32;
    let farms = n(BuildingKind::Farm);
    if farms < pop / cfg.villagers_per_farm {
        Some(BuildingKind::Farm)
    } else if n(BuildingKind::Storehouse) < pop / cfg.villagers_per_storehouse {
        Some(BuildingKind::Storehouse)
    } else if n(BuildingKind::Well) < farms / cfg.farms_per_well {
        Some(BuildingKind::Well)
    } else {
        None
    }
}

/// Where buildings would go.
#[derive(Clone, Debug, Default)]
pub(crate) struct Sites {
    pub all: Vec<(BuildingKind, u32)>,
    /// The first so many are where the town would rather build. The rest are
    /// farther off, for want of room there.
    near: usize,
}

impl Sites {
    /// How many of `kind` there are: near, and in all.
    pub fn count(&self, kind: BuildingKind) -> [usize; 2] {
        let of = |s: &[(BuildingKind, u32)]| s.iter().filter(|(k, _)| *k == kind).count();
        [of(&self.all[..self.near]), of(&self.all)]
    }
}

/// Where the buildings still to come could all stand, as things are now: the
/// ones a town of `people` wants, in about the order it gets them, each at
/// the first site it would take. One without a site is left out. They are
/// left standing in `world`, so the caller can look around among them, and
/// has to clear them with `clear_sites`. `beds` are those that bigger homes
/// have on top of what a hut sleeps.
pub(crate) fn town_sites(
    world: &mut World,
    camp: &Camp,
    buildings: &[Building],
    bought: &[u32],
    (people, beds): (u32, u32),
    cfg: &BuildingConfig,
) -> Sites {
    let mut all = buildings.to_vec();
    all.retain(|b| b.kind == BuildingKind::Hut || !bought.contains(&b.id));
    // Those that stand already come off the list.
    let mut spare = |kind| {
        let i = all.iter().position(|b: &Building| b.kind == kind);
        i.map(|i| all.swap_remove(i)).is_some()
    };
    let mut wanted = Vec::new();
    let mut want = |kind| {
        if !spare(kind) {
            wanted.push(kind);
        }
    };
    let (mut beds, mut farms) = (beds, 0);
    for p in 1..=people {
        if beds < p {
            beds += cfg.hut.capacity.max(1);
            want(BuildingKind::Hut);
        }
        if p.is_multiple_of(cfg.villagers_per_farm) {
            farms += 1;
            want(BuildingKind::Farm);
            if farms % cfg.farms_per_well == 0 {
                want(BuildingKind::Well);
            }
        }
        if p.is_multiple_of(cfg.villagers_per_storehouse) {
            want(BuildingKind::Storehouse);
        }
    }

    // Ways far from the town are not looked for.
    let around = Some((camp.tile, AROUND_TOWN));
    let mut open = Reach::new(world, doorstep(world, camp), around, &[]);
    let mut standing = buildings.to_vec();
    let mut sites = Sites::default();
    let near = site_reach(world, cfg);
    // Those with no room near are looked at again, farther off.
    for (nearest, reach) in [(0, near), (near + 1, AROUND_TOWN)] {
        let mut left = Vec::new();
        // Sites only get fewer, so the next of a kind is no nearer than the
        // last.
        let mut start: Vec<(BuildingKind, u32)> = Vec::new();
        for kind in wanted {
            let from = start.iter().rfind(|(k, _)| *k == kind);
            let rings = (from.map_or(nearest, |s| s.1), reach);
            let reached = |t: u32| {
                let mut sides = neighbors8(world, t).into_iter();
                sides.any(|n| open.has(n) && path::beside(world, n, t))
            };
            let site = first_site(world, camp, &standing, kind, cfg, rings, reached);
            let Some((r, tile)) = site else {
                start.push((kind, u32::MAX));
                left.push(kind);
                continue;
            };
            start.push((kind, r));
            let foot = footprint(world, kind, tile);
            let detour = !path::way_around(world, &foot);
            for t in foot {
                world.set_structure(t as usize, true);
            }
            if detour {
                open = Reach::new(world, doorstep(world, camp), around, &[]);
            }
            sites.all.push((kind, tile));
            standing.push(Building::site(kind, tile));
        }
        if nearest == 0 {
            sites.near = sites.all.len();
        }
        wanted = left;
    }
    sites
}

pub(crate) fn clear_sites(world: &mut World, sites: &Sites) {
    for &(kind, tile) in &sites.all {
        for t in footprint(world, kind, tile) {
            world.set_structure(t as usize, false);
        }
    }
}

/// (wood, stone) the camp should hold on top of its reserves: the full cost
/// of the wanted building while no site is underway.
pub fn material_need(
    buildings: &[Building],
    bought: &[u32],
    villagers: &[Villager],
    cfg: &BuildingConfig,
) -> (u32, u32) {
    if buildings.iter().any(|b| !b.complete()) {
        return (0, 0);
    }
    wanted_building(buildings, bought, villagers, cfg).map_or((0, 0), |k| {
        let c = k.cost(cfg);
        (c.wood, c.stone)
    })
}

/// Food the town means to have in store: some for everybody, and more for
/// each finished storehouse.
pub(crate) fn food_target(people: u32, buildings: &[Building], cfg: &SimConfig) -> u32 {
    let is_store = |b: &&Building| b.kind == BuildingKind::Storehouse && b.complete();
    let stores = buildings.iter().filter(is_store).count() as u32;
    cfg.villagers.stock.food_per_villager * people + cfg.buildings.store_food * stores
}

/// Where a villager at `from` drops off or takes goods: the nearer of the
/// fire and any finished storehouse (ties go to the fire).
pub fn drop_point(w: u32, fire: u32, buildings: &[Building], from: u32) -> u32 {
    let mut best = (chebyshev(w, from, fire), fire);
    for b in buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::Storehouse && b.complete())
    {
        let d = chebyshev(w, from, b.tile);
        if d < best.0 {
            best = (d, b.tile);
        }
    }
    best.1
}

/// Whoever has no home moves into the first with a free place.
pub(crate) fn house(buildings: &mut [Building], villagers: &mut [Villager]) {
    for b in buildings.iter_mut().filter(|b| b.complete()) {
        for v in villagers.iter_mut() {
            if b.residents.len() as u32 >= b.capacity {
                break;
            }
            if v.home.is_none() {
                v.home = Some(b.id);
                b.residents.push(v.id);
            }
        }
    }
}

/// Periodic camp logic: house the homeless, and plan the wanted building
/// when no site is in progress and the camp has the materials.
#[allow(clippy::too_many_arguments)]
pub fn plan_step(
    world: &World,
    camp: &mut Camp,
    buildings: &mut Vec<Building>,
    bought: &[u32],
    villagers: &mut [Villager],
    next_building_id: &mut u32,
    cfg: &BuildingConfig,
    pf: &mut Pathfinder,
    // Whether a tile is taken for now: the town builds elsewhere.
    busy: impl Fn(u32) -> bool,
) {
    house(buildings, villagers);
    if buildings.iter().any(|b| !b.complete()) {
        return;
    }
    let Some(kind) = wanted_building(buildings, bought, villagers, cfg) else {
        return;
    };
    let cost = kind.cost(cfg);
    if camp.wood >= cost.wood
        && camp.stone >= cost.stone
        && let Some(tile) = find_free_site(world, camp, buildings, kind, cfg, pf, busy)
    {
        camp.wood -= cost.wood;
        camp.stone -= cost.stone;
        buildings.push(Building {
            id: *next_building_id,
            required: cost.work_ticks,
            capacity: cost.capacity,
            ..Building::site(kind, tile)
        });
        *next_building_id += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::tests::flat;

    #[test]
    fn buildings_are_as_far_apart_as_their_nearest_tiles() {
        let world = flat(32, 32);
        let kinds = [BuildingKind::Hut, BuildingKind::Well];
        for (a, b) in kinds.into_iter().flat_map(|a| kinds.map(|b| (a, b))) {
            for (p, q) in (0..1024).flat_map(|p| (0..1024).step_by(5).map(move |q| (p, q))) {
                let tiles = gap(32, &footprint(&world, a, p), &footprint(&world, b, q));
                assert_eq!(apart(32, (a, p), (b, q)), tiles, "{a:?} {p}, {b:?} {q}");
            }
        }
    }

    #[test]
    fn ring_visits_perimeter_once() {
        let mut seen = Vec::new();
        ring(32, 32, 16 * 32 + 16, 2, |t| {
            seen.push(t);
            false
        });
        assert_eq!(seen.len(), 16);
        let mut dedup = seen.clone();
        dedup.sort();
        dedup.dedup();
        assert_eq!(dedup.len(), 16);
    }

    #[test]
    fn nearest_finds_closest_ring() {
        let w = flat(32, 32);
        let target = w.idx(20, 16) as u32;
        let got = nearest(&w, w.idx(16, 16) as u32, 10, |t| t == target);
        assert_eq!(got, Some(target));
    }

    #[test]
    fn camp_take_and_add() {
        let mut c = Camp::new(0);
        c.add(Good::Wood, 5);
        assert!(c.take(Good::Wood, 3));
        assert!(!c.take(Good::Wood, 3));
        assert_eq!(c.stock(Good::Wood), 2);
    }

    #[test]
    fn hut_sites_respect_spacing() {
        let w = flat(64, 64);
        let camp = Camp::new(w.idx(32, 32) as u32);
        let cfg = crate::config::SimConfig::embedded().unwrap().buildings;
        let mut pf = Pathfinder::new(w.len(), 0);
        let mut buildings = Vec::new();
        for id in 0..6 {
            let t = find_site(&w, &camp, &buildings, BuildingKind::Hut, &cfg, &mut pf).unwrap();
            assert!(chebyshev(64, t, camp.tile) >= cfg.min_spacing);
            for b in &buildings {
                assert!(chebyshev(64, t, b.tile) >= cfg.min_spacing);
            }
            buildings.push(Building {
                id,
                kind: BuildingKind::Hut,
                tile: t,
                progress: 0,
                required: 1,
                capacity: 2,
                residents: vec![],
            });
        }
    }

    #[test]
    fn a_town_is_planned_from_the_side_of_the_fire_with_the_most_land() {
        // Bushes shut in the first side of the fire, and one other.
        let mut w = flat(64, 64);
        let camp = Camp::new(w.idx(32, 32) as u32);
        for (x, y) in [(30, 31), (31, 30), (32, 31), (31, 32)] {
            let i = w.idx(x, y);
            w.set_resource_for_test(i, Resource::Berries, 0);
        }
        w.refresh_passage();
        let pocket = w.idx(31, 31) as u32;
        assert!(passable(&w, pocket), "a side nobody can walk to");
        assert_eq!(doorstep(&w, &camp), w.idx(33, 31) as u32);
        let cfg = crate::config::SimConfig::embedded().unwrap().buildings;
        let mut pf = Pathfinder::new(w.len(), 0);
        let site = find_site(&w, &camp, &[], BuildingKind::Hut, &cfg, &mut pf);
        assert!(site.is_some(), "no room for a house on open ground");
    }

    #[test]
    fn with_no_room_near_the_fire_a_house_goes_farther_off() {
        // Woods as far as the player may build, and grass past them.
        let mut w = flat(96, 96);
        let camp = Camp::new(w.idx(48, 48) as u32);
        let cfg = crate::config::SimConfig::embedded().unwrap().buildings;
        let far = cfg.max_radius.max(cfg.crowded_radius) + 2;
        for t in 0..w.len() as u32 {
            if (2..=far).contains(&chebyshev(96, t, camp.tile)) {
                w.set_terrain(t as usize, Terrain::Forest);
            }
        }
        w.refresh_passage();
        let mut pf = Pathfinder::new(w.len(), 0);
        let site = find_site(&w, &camp, &[], BuildingKind::Hut, &cfg, &mut pf);
        let off = site.map(|t| chebyshev(96, t, camp.tile));
        assert!(off.is_some_and(|d| d > far && d <= AROUND_TOWN), "{off:?}");
    }

    fn sorted(mut v: Vec<u32>) -> Vec<u32> {
        v.sort_unstable();
        v
    }

    #[test]
    fn houses_cover_two_by_two_tiles_and_a_well_one() {
        let w = flat(64, 64);
        let t = w.idx(10, 10) as u32;
        let i = |x, y| w.idx(x, y) as u32;
        for kind in [
            BuildingKind::Hut,
            BuildingKind::Farm,
            BuildingKind::Storehouse,
        ] {
            assert_eq!(
                sorted(footprint(&w, kind, t)),
                sorted(vec![i(10, 9), i(11, 9), i(10, 10), i(11, 10)]),
                "{kind:?}"
            );
            let ring = around(&w, kind, t);
            assert_eq!(ring.len(), 12, "{kind:?}");
            let foot = footprint(&w, kind, t);
            for r in &ring {
                assert!(!foot.contains(r));
                assert!(foot.iter().any(|&f| chebyshev(64, f, *r) == 1));
            }
            assert_eq!(sorted(ring.clone()), {
                let mut d = ring.clone();
                d.sort_unstable();
                d.dedup();
                d
            });
        }
        assert_eq!(footprint(&w, BuildingKind::Well, t), vec![t]);
        assert_eq!(around(&w, BuildingKind::Well, t).len(), 8);
        // At the top-left corner the house is clipped to the map.
        assert_eq!(
            sorted(footprint(&w, BuildingKind::Hut, 0)),
            vec![0, 1],
            "no tiles north of row 0"
        );
        // (2, 0), and (0, 1) to (2, 1).
        assert_eq!(around(&w, BuildingKind::Hut, 0).len(), 4);
    }

    #[test]
    fn sites_fit_the_whole_footprint_and_keep_apart() {
        // Scattered boulders, so a site checked only at its own tile would
        // often put a wall on one.
        let n = 64 * 64;
        let (mut resource, mut amount) = (vec![Resource::None; n], vec![0; n]);
        for i in 0..n {
            let (x, y) = (i % 64, i / 64);
            if (x * 7 + y * 3) % 11 == 0 && (x, y) != (32, 32) {
                resource[i] = Resource::Stone;
                amount[i] = 5;
            }
        }
        let w = World::new(
            64,
            64,
            crate::world::Layers {
                elevation: vec![128; n],
                moisture: vec![128; n],
                terrain: vec![Terrain::Grass; n],
                resource,
                amount,
                wood: vec![0; n],
            },
        )
        .unwrap();
        let camp = Camp::new(w.idx(32, 32) as u32);
        let cfg = crate::config::SimConfig::embedded().unwrap().buildings;
        let mut pf = Pathfinder::new(w.len(), 0);
        let mut buildings: Vec<Building> = Vec::new();
        let kinds = [
            BuildingKind::Hut,
            BuildingKind::Farm,
            BuildingKind::Hut,
            BuildingKind::Storehouse,
            BuildingKind::Well,
            BuildingKind::Hut,
        ];
        let gap = |a: &[u32], b: &[u32]| {
            a.iter()
                .flat_map(|&p| b.iter().map(move |&q| chebyshev(64, p, q)))
                .min()
                .unwrap()
        };
        for (id, kind) in kinds.into_iter().enumerate() {
            let t = find_site(&w, &camp, &buildings, kind, &cfg, &mut pf)
                .unwrap_or_else(|| panic!("no site for {kind:?}"));
            let foot = footprint(&w, kind, t);
            let level = w.level_at(t as usize);
            for &f in &foot {
                assert!(
                    buildable(&w, f),
                    "{kind:?} at {:?} on {:?}",
                    w.xy(t as usize),
                    w.xy(f as usize)
                );
                assert_eq!(w.level_at(f as usize), level, "{kind:?} straddles a ledge");
            }
            let extra = |k: BuildingKind| u32::from(k == BuildingKind::Farm);
            assert!(gap(&foot, &[camp.tile]) >= cfg.min_spacing + extra(kind));
            for b in &buildings {
                let other = footprint(&w, b.kind, b.tile);
                assert!(
                    gap(&foot, &other) >= cfg.min_spacing + extra(kind).max(extra(b.kind)),
                    "{kind:?} crowds {:?}",
                    b.kind
                );
            }
            if kind == BuildingKind::Farm {
                let room = around(&w, kind, t)
                    .into_iter()
                    .filter(|&n| fieldable(&w, n))
                    .count() as u32;
                assert!(room >= cfg.farm_min_fields, "a farm with room for {room}");
            }
            buildings.push(Building {
                id: id as u32,
                kind,
                tile: t,
                progress: 0,
                required: 1,
                capacity: 2,
                residents: vec![],
            });
        }
    }

    #[test]
    fn sites_keep_a_tile_clear_of_water_and_bridges() {
        // A river runs north to south two tiles east of the camp, with a
        // bridge: nothing may stand right against it, or its sprite hangs
        // out over the water.
        let n = 64 * 64;
        let mut terrain = vec![Terrain::Grass; n];
        for y in 0..64 {
            terrain[y * 64 + 35] = Terrain::River;
        }
        let w = World::new(
            64,
            64,
            crate::world::Layers {
                elevation: vec![128; n],
                moisture: vec![128; n],
                terrain,
                resource: vec![Resource::None; n],
                amount: vec![0; n],
                wood: vec![0; n],
            },
        )
        .unwrap();
        let camp = Camp::new(w.idx(33, 32) as u32);
        let cfg = crate::config::SimConfig::embedded().unwrap().buildings;
        let mut pf = Pathfinder::new(w.len(), 0);
        let mut buildings: Vec<Building> = Vec::new();
        let kinds = [
            BuildingKind::Hut,
            BuildingKind::Well,
            BuildingKind::Hut,
            BuildingKind::Farm,
            BuildingKind::Storehouse,
            BuildingKind::Hut,
            BuildingKind::Hut,
            BuildingKind::Well,
        ];
        for (id, kind) in kinds.into_iter().enumerate() {
            let t = find_site(&w, &camp, &buildings, kind, &cfg, &mut pf)
                .unwrap_or_else(|| panic!("no site for {kind:?}"));
            for r in around(&w, kind, t) {
                let i = r as usize;
                assert!(
                    !w.terrain_at(i).is_water() && w.crossing_at(i) == 0,
                    "{kind:?} at {:?} stands against {:?} at {:?}",
                    w.xy(t as usize),
                    w.terrain_at(i),
                    w.xy(i)
                );
            }
            buildings.push(Building {
                id: id as u32,
                kind,
                tile: t,
                progress: 0,
                required: 1,
                capacity: 2,
                residents: vec![],
            });
        }
    }
}
