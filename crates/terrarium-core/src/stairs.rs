//! Stairs: the player picks a flight and a ledge, and pays for it bit by bit.
//!
//! No ledge on the island the town lives on has a way up by itself. A flight
//! covers two tiles, one up on the ledge and one at its foot, and both stay as
//! they are while it stands. Everywhere else nobody lives to build any, so
//! slopes come by themselves (`passage`).

use serde::Deserialize;

use crate::camp::{chebyshev, neighbors8};
use crate::catalog::Thing;
use crate::config::SimConfig;
use crate::passage::{LEDGE_CUTS, tile_hash};
use crate::path;
use crate::place::Refusal;
use crate::sim::SimState;
use crate::terrain::{Resource, Terrain};
use crate::world::{Flight, World};

/// Tunables from `data/stairs.ron`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct StairsConfig {
    pub room: u32,
    pub rocks: u32,
    pub bushes: u32,
    pub near: u32,
    pub far: u32,
}

impl StairsConfig {
    pub fn validate(&self) -> Result<(), String> {
        if self.near == 0 || self.near >= self.far {
            return Err("rocks and bushes come up between `near` and `far`".into());
        }
        Ok(())
    }
}

/// How `tiles` of a flight are climbed. Turn 0 goes down to the south, 1 to
/// the west, 2 to the north, and 3 to the east.
pub(crate) fn flight_of(tiles: &[u32], turn: u8, open: bool) -> Flight {
    let (first, last) = (tiles[0], tiles[tiles.len() - 1]);
    let (top, foot) = match turn % 4 {
        0 | 3 => (first, last),
        _ => (last, first),
    };
    Flight { top, foot, open }
}

/// Either end of a flight can be here.
fn end_allows(world: &World, t: u32) -> Result<(), Refusal> {
    let i = t as usize;
    if !world.is_known(i) {
        return Err(Refusal::Unseen);
    }
    if world.terrain_at(i).is_water() {
        return Err(Refusal::Water);
    }
    if world.terrain_at(i) == Terrain::Farmland {
        return Err(Refusal::Field);
    }
    if world.decor_at(i) || world.structure_at(i) {
        return Err(Refusal::Taken);
    }
    if world.object_at(i).is_some() || world.resource_at(i) != Resource::None {
        return Err(Refusal::Wild);
    }
    if world.dug_at(i) || world.crossing_at(i) != 0 {
        return Err(Refusal::Ground);
    }
    Ok(())
}

impl SimState {
    /// What the land has to say against `thing` there, if there is a ledge at
    /// all.
    pub(crate) fn judge_stairs(
        &self,
        thing: &Thing,
        tile: u32,
        turn: u8,
    ) -> Result<Vec<u32>, Refusal> {
        let world = &self.world;
        let tiles = crate::place::tiles_of(world, thing, tile, turn).ok_or(Refusal::OffTheMap)?;
        let flight = flight_of(&tiles, turn, false);
        let level = |t: u32| world.level_at(t as usize);
        // The wrong way around there is no ledge either.
        let up = level(flight.top).saturating_sub(level(flight.foot));
        if up == 0 || tiles.iter().any(|&t| !world.dry_at(t as usize)) {
            return Err(Refusal::Flat);
        }
        for &t in &tiles {
            end_allows(world, t)?;
            if self.trade.takes_up(t, self.tick) {
                return Err(Refusal::Taken);
            }
        }
        if u32::from(up) > thing.climbs {
            return Err(Refusal::TooHigh);
        }
        Ok(tiles)
    }

    /// Where `item`, a flight of stairs, stands for the ledge at `at` or right
    /// beside it, and how it is turned: as asked for, or else another way.
    pub fn stairs_spot(&self, item: u16, at: u32, turn: u8, cfg: &SimConfig) -> Option<(u32, u8)> {
        let thing = cfg.catalog.thing(item).filter(|t| t.climbs > 0)?;
        if at as usize >= self.world.len() {
            return None;
        }
        let (w, h) = (self.world.width() as i32, self.world.height() as i32);
        let (x, y) = self.world.xy(at as usize);
        let mut refused = None;
        // On it first, then on the ground around it.
        for (dx, dy) in [(0, 0), (0, -1), (0, 1), (-1, 0), (1, 0)] {
            for turn in (0..4).map(|k| (turn + k) % 4) {
                // It is either end.
                let back = if turn % 2 == 0 { (0, -1) } else { (-1, 0) };
                for (bx, by) in [(0, 0), back] {
                    let (x, y) = (x as i32 + dx + bx, y as i32 + dy + by);
                    if x < 0 || y < 0 || x >= w || y >= h {
                        continue;
                    }
                    let t = self.world.idx(x as u32, y as u32) as u32;
                    match self.judge_stairs(thing, t, turn) {
                        Ok(_) => return Some((t, turn)),
                        Err(Refusal::Flat | Refusal::OffTheMap) => {}
                        Err(_) => refused = refused.or(Some((t, turn))),
                    }
                }
            }
        }
        refused
    }
}

// --------------------------------------------------- where the town lives

/// Everywhere on the town's own level it could walk to, were it not for what
/// grows and stands there.
fn terrace(world: &World, from: usize) -> Vec<bool> {
    let mut on = vec![false; world.len()];
    on[from] = true;
    let mut next = vec![from];
    while let Some(i) = next.pop() {
        for n in world.neighbors4(i) {
            if !on[n] && world.at_home(n) && world.step_ok(i, n) {
                on[n] = true;
                next.push(n);
            }
        }
    }
    on
}

/// Within two tiles there is the sea, a lake, or a river that does not run at
/// `level`: its bed and its banks stay as they are.
fn by_water(world: &World, i: usize, level: u8) -> bool {
    let (x, y) = world.xy(i);
    let (w, h) = (world.width(), world.height());
    let runs = |i: usize| world.river_at(i) && world.leveled_to(i) == Some(level);
    (y.saturating_sub(2)..(y + 3).min(h))
        .flat_map(|y| (x.saturating_sub(2)..(x + 3).min(w)).map(move |x| world.idx(x, y)))
        .any(|i| world.terrain_at(i).is_water() && !runs(i))
}

/// The ground around the fire of a new island is brought to one height until
/// there is room enough to live on, the nearest first.
fn widen(s: &mut SimState, cfg: &SimConfig) {
    let room = cfg.stairs.room as usize;
    let fire = s.camp.tile as usize;
    let level = s.world.level_at(fire);
    let low = level
        .checked_sub(1)
        .map_or(0, |k| LEDGE_CUTS[usize::from(k)]);
    let high = LEDGE_CUTS.get(usize::from(level)).map_or(255, |c| c - 1);
    for _ in 0..16 {
        let has = s.walked().tiles().count();
        if has >= room {
            return;
        }
        let world = &s.world;
        let mut on = terrace(world, fire);
        let (fx, fy) = world.xy(fire);
        // Not a circle: some is taken in from farther off than the rest.
        let far = |i: usize| {
            let (x, y) = world.xy(i);
            let (dx, dy) = (x.abs_diff(fx), y.abs_diff(fy));
            (dx * dx + dy * dy) * (100 + tile_hash(x / 7, y / 7) % 60)
        };
        let open = |i: usize| {
            world.at_home(i) && !world.terrain_at(i).is_water() && !by_water(world, i, level)
        };
        let mut edge = std::collections::BTreeSet::new();
        for i in (0..world.len()).filter(|&i| on[i]) {
            let sides = world.neighbors4(i).filter(|&n| !on[n] && open(n));
            edge.extend(sides.map(|n| (far(n), n)));
        }
        let mut more = (room - has).max(200);
        let mut taken = Vec::new();
        while more > 0 {
            let Some((_, i)) = edge.pop_first() else {
                break;
            };
            if on[i] {
                continue;
            }
            if world.level_at(i) != level {
                taken.push(i);
            }
            on[i] = true;
            let mut next = vec![i];
            while let Some(i) = next.pop() {
                more = more.saturating_sub(1);
                for n in world.neighbors4(i) {
                    if on[n] {
                        continue;
                    }
                    let land = world.at_home(n) && !world.terrain_at(n).is_water();
                    if land && world.level_at(n) == level {
                        // Ground of that height beyond it comes along.
                        on[n] = true;
                        next.push(n);
                    } else if open(n) {
                        edge.insert((far(n), n));
                    }
                }
            }
        }
        if taken.is_empty() {
            return;
        }
        for i in taken {
            // A tile's height is the mean of the nine around it.
            let around = neighbors8(&s.world, i as u32);
            for n in around.into_iter().map(|n| n as usize).chain([i]) {
                if !by_water(&s.world, n, level) {
                    let e = s.world.elevation_at(n).clamp(low, high);
                    s.world.set_elevation(n, e);
                }
            }
        }
        s.world.refresh_passage();
    }
}

/// Where something can come up by itself without being in anybody's way.
struct Soil {
    reach: path::Reach,
    folk: Vec<u32>,
    /// What stands there already, sorted.
    taken: Vec<u32>,
    near: u32,
}

impl Soil {
    fn of(s: &SimState, reach: path::Reach, cfg: &SimConfig) -> Self {
        let folk = s.villagers.iter().flat_map(|v| [Some(v.tile), v.next]);
        Self {
            reach,
            folk: folk.flatten().collect(),
            taken: s.protected_tiles(),
            near: cfg.stairs.near,
        }
    }

    fn takes(&self, s: &SimState, t: u32, kind: Resource) -> bool {
        let (world, i) = (&s.world, t as usize);
        let around = neighbors8(world, t);
        let mut here = around.iter().chain([&t]);
        let land = world.terrain_at(i);
        self.reach.has(t)
            && chebyshev(world.width(), t, s.camp.tile) >= self.near
            && around.len() == 8
            && (land == Terrain::Grass || kind == Resource::Stone && land == Terrain::Hills)
            && world.resource_at(i) == Resource::None
            && world.object_at(i).is_none()
            && world.crossing_at(i) == 0
            && !world.decor_at(i)
            && !world.cut_at(i)
            && !world.dug_at(i)
            && s.digs.earth_at(t) == 0
            && !s.land.is_cleared(t)
            && s.land.mark_at(t).is_none()
            && !self.folk.contains(&t)
            && !s.visitors.stands_on(t)
            && !s.trade.takes_up(t, s.tick)
            && here.all(|n| self.taken.binary_search(n).is_err())
            // Everybody still gets around it.
            && path::way_around(world, &[t])
    }
}

/// With something on `t`, whatever grows or lies around it can still be
/// walked up to.
fn leaves_open(world: &World, t: u32) -> bool {
    let mut around = neighbors8(world, t).into_iter();
    around.all(|n| {
        let mut sides = neighbors8(world, n).into_iter();
        world.resource_at(n as usize) == Resource::None
            || sides.any(|m| m != t && path::passable(world, m) && path::beside(world, m, n))
    })
}

/// The bushes on `tiles` come up somewhere else, with the berries on them:
/// by another bush, and well away from all that the player cleared, marked,
/// or put down. The ones that went, which is all of them but where there is
/// no room left.
pub(crate) fn move_bushes(s: &mut SimState, tiles: &[u32], cfg: &SimConfig) -> Vec<u32> {
    let (w, h, fire) = (s.world.width(), s.world.height(), s.camp.tile);
    let soil = Soil::of(s, s.walked(), cfg);
    let hash = |t: u32| tile_hash(t % w, t / w);
    let mut left: Vec<u32> = tiles.to_vec();
    let mut gone = Vec::new();
    // Closer only where there is no other room.
    for apart in [8, 4, 2] {
        if left.is_empty() {
            break;
        }
        let mut kept = vec![false; s.world.len()];
        let touched = s.land.touched().map(|t| (t, apart));
        let built = soil.taken.iter().map(|&t| (t, apart / 2));
        for (t, r) in touched.chain(built) {
            let (x, y) = (t % w, t / w);
            for y in y.saturating_sub(r - 1)..(y + r).min(h) {
                for x in x.saturating_sub(r - 1)..(x + r).min(w) {
                    kept[(y * w + x) as usize] = true;
                }
            }
        }
        let by_another = |s: &SimState, t: u32| {
            neighbors8(&s.world, t)
                .iter()
                .any(|&n| s.world.resource_at(n as usize) == Resource::Berries)
        };
        let near = (0..s.world.len() as u32)
            .filter(|&t| !kept[t as usize] && chebyshev(w, t, fire) <= cfg.stairs.far);
        let mut spots: Vec<_> = near.map(|t| (!by_another(s, t), hash(t), t)).collect();
        spots.sort_unstable();
        let mut spots = spots.into_iter().map(|a| a.2);
        left.retain(|&from| {
            let kind = Resource::Berries;
            let Some(to) = spots.find(|&t| soil.takes(s, t, kind) && leaves_open(&s.world, t))
            else {
                return true;
            };
            let berries = s.world.amount_at(from as usize);
            s.world.clear_resource(from as usize);
            s.world.put_resource(to as usize, kind, berries);
            gone.push(from);
            false
        });
    }
    gone
}

/// Where there is hardly any `kind` the town can get to, some comes up, a few
/// together. Rocks are mostly at the foot of a ledge.
fn bring_up(s: &mut SimState, kind: Resource, least: u32, cfg: &SimConfig) {
    let c = &cfg.stairs;
    let deposits = &cfg.worldgen.resources;
    let Some(amount) = deposits.iter().find(|d| d.kind == kind).map(|d| d.amount) else {
        return;
    };
    let rocks = kind == Resource::Stone;
    let (w, fire) = (s.world.width(), s.camp.tile);
    let reach = s.walked();
    let off = |t: u32| chebyshev(w, t, fire);
    let in_use = |t: &u32| {
        let world = &s.world;
        let mut sides = neighbors8(world, *t).into_iter();
        world.resource_at(*t as usize) == kind
            && sides.any(|n| reach.has(n) && path::beside(world, n, *t))
    };
    let near: Vec<u32> = (0..s.world.len() as u32)
        .filter(|&t| off(t) <= c.far)
        .collect();
    let mut has = near.iter().filter(|t| in_use(t)).count() as u32;
    if has >= least {
        return;
    }
    let soil = Soil::of(s, reach, cfg);
    let free = |s: &SimState, t: u32| soil.takes(s, t, kind);
    let hash = |t: u32| tile_hash(t % w, t / w) ^ u32::from(rocks);
    let foot = |t: u32| {
        let level = |i: usize| s.world.level_at(i);
        let mut sides = s.world.neighbors4(t as usize);
        rocks && sides.any(|n| level(n) > level(t as usize))
    };
    let spots = near.into_iter().filter(|&t| free(s, t));
    let mut spots: Vec<_> = spots.map(|t| (!foot(t), hash(t), t)).collect();
    spots.sort_unstable();
    let mut heaps: Vec<u32> = Vec::new();
    // Close together only where there is no other room.
    for apart in [9, 6, 4] {
        for &(_, h, t) in &spots {
            if has >= least {
                return;
            }
            if heaps.iter().any(|&o| chebyshev(w, o, t) < apart) {
                continue;
            }
            heaps.push(t);
            let (first, many) = (h as usize % 8, 2 + h as usize / 8 % 3);
            let around = neighbors8(&s.world, t);
            let some = (0..many).map(|k| around[(first + k) % 8]);
            for t in some.chain([t]) {
                if free(s, t) {
                    s.world.put_resource(t as usize, kind, amount);
                    has += 1;
                }
            }
        }
    }
}

/// What a town lives off that has to stay on its own level.
fn bring_up_all(s: &mut SimState, cfg: &SimConfig) {
    bring_up(s, Resource::Berries, cfg.stairs.bushes, cfg);
    bring_up(s, Resource::Stone, cfg.stairs.rocks, cfg);
    s.world.refresh_passage();
}

/// On the island of a new town every way up is built. The town has room and
/// stone on its own level, and everybody is there.
pub(crate) fn settle_new(s: &mut SimState, cfg: &SimConfig) {
    if !s.world.has_islands() {
        return;
    }
    s.world.build_ways(true);
    s.sync_structures();
    widen(s, cfg);
    s.bring_over();
    bring_up_all(s, cfg);
}

impl SimState {
    /// A town from before v26, where slopes came by themselves: they go, and
    /// whoever is up or down a ledge comes over to the town. They stay for
    /// good where the town could not live without.
    pub(crate) fn take_free_slopes(&mut self, cfg: &SimConfig) {
        if !self.world.has_islands() {
            return;
        }
        self.sync_structures();
        let (used, had) = (self.used_from(), self.walked());
        self.world.build_ways(true);
        let has = self.walked();
        let gets_to = |r: &path::Reach, o: u32| {
            let mut sides = neighbors8(&self.world, o).into_iter();
            sides.any(|n| r.has(n) && path::beside(&self.world, n, o))
        };
        let cut_off =
            |(o, from): &(u32, Vec<u32>)| from.iter().any(|&t| had.has(t)) && !gets_to(&has, *o);
        let mut lost = had.tiles().filter(|&t| !has.has(t));
        if used.iter().any(cut_off)
            || lost.any(|t| self.world.terrain_at(t as usize) == Terrain::Farmland)
            || has.tiles().count() < cfg.land.roam as usize
        {
            self.world.build_ways(false);
            return;
        }
        self.bring_over();
        bring_up_all(self, cfg);
    }

    /// Where somebody new comes into sight who cannot come ashore: open ground
    /// out of town from which they can walk to the fire.
    pub(crate) fn way_in_by_land(&self, (near, far): (u32, u32), pick: u32) -> Option<u32> {
        let (w, fire) = (self.world.width(), self.camp.tile);
        let reach = self.walked();
        let off = |t: &u32| chebyshev(w, *t, fire);
        let mut all: Vec<u32> = reach.tiles().filter(|t| off(t) <= far).collect();
        // As far off as there is, if none of it is out of town.
        let most = all.iter().map(off).max()?;
        all.retain(|t| off(t) >= near.min(most));
        Some(all[pick as usize % all.len()])
    }
}
