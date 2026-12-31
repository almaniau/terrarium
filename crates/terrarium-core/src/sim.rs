//! Fixed-step simulation state. One `step` = one sim tick (10 Hz by default).
//! Must stay deterministic: same seed + same inputs = same `hash()`.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::ai::{self, Ctx, PathRequest, Seen};
use crate::away::Mailbox;
use crate::build::Estate;
use crate::camp::{self, Building, Camp};
use crate::chronicle::{Chronicle, Event};
use crate::config::SimConfig;
use crate::explore;
use crate::finds::{self, Finds};
use crate::gather::{self, Gatherings};
use crate::hash::Fnv64;
use crate::homes::Fine;
use crate::land::{self, Land};
use crate::neighbors::{self, Neighbors, Personality};
use crate::notes::{self, Notes};
use crate::overseer::{Ledger, Overseer};
use crate::path::{Pathfinder, passable};
use crate::people::{self, People};
use crate::player::{Command, Outcome, PlayerState, Rejection};
use crate::rng::SplitMix64;
use crate::settlement::{self, NameError, Settlement};
use crate::spatial::SpatialHash;
use crate::terrain::{Resource, Terrain};
use crate::time::{self, Calendar, Season, WorldClock};
use crate::trade::{self, Trade};
use crate::troubles::{self, Troubles};
use crate::villager::{NEED_MAX, NeedKind, Villager};
use crate::visitors::{self, Visitors};
use crate::water::Digs;
use crate::world::{World, WorldError};
use crate::worldgen;
use crate::{life, save};

pub const TICKS_PER_SECOND: u32 = 10;
const SIM_SALT: u64 = 0x5133_D00D_0000_0001;
const BAND_SALT: u64 = 0xBA4D_0000_0000_0002;
const SPATIAL_CELL: u32 = 16;

/// Mark the campfire (when `*synced` is None) and the buildings that are new
/// since then as structures; all of them when a way came or went, as after
/// loading.
fn mark_structures(
    world: &mut World,
    camp: &Camp,
    buildings: &[Building],
    synced: &mut Option<(usize, u64)>,
) {
    let from = match *synced {
        Some((n, rev)) if rev == world.passage_rev() => n.min(buildings.len()),
        Some(_) => 0,
        None => {
            world.set_structure(camp.tile as usize, true);
            0
        }
    };
    for b in &buildings[from..] {
        // A house stands on its whole footprint. New sites are always on
        // bare ground; an older save's house may reach over water or the
        // end of a ramp or bridge, which stay as they are.
        for t in camp::footprint(world, b.kind, b.tile) {
            let i = t as usize;
            let bare = !world.terrain_at(i).is_water() && world.crossing_at(i) == 0;
            world.set_structure(i, bare);
        }
    }
    *synced = Some((buildings.len(), world.passage_rev()));
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SimState {
    pub seed: u64,
    pub tick: u64,
    pub world: World,
    pub(crate) rng: SplitMix64,
    /// Sorted by id (ids only increase).
    pub villagers: Vec<Villager>,
    pub next_villager_id: u32,
    pub camp: Camp,
    pub buildings: Vec<Building>,
    pub next_building_id: u32,
    pub(crate) path_queue: VecDeque<PathRequest>,
    /// History of the settlement (save v4+).
    pub chronicle: Chronicle,
    /// Name and tier (save v5+).
    pub settlement: Settlement,
    /// Where tick 0 sits in real time, the player's UTC offset, and their
    /// hemisphere (save v6+).
    pub clock: WorldClock,
    /// Letters from time away and the day the last gift was claimed (save
    /// v7+).
    pub mailbox: Mailbox,
    /// Friendships with the player and open requests (save v8+).
    pub neighbors: Neighbors,
    /// Queued commands, cooldowns, and lasting effects. Real
    /// state, but saved as its own block after the rest (save format v3) so
    /// v2 saves still decode; `hash()` includes it.
    #[serde(skip)]
    pub player: PlayerState,
    /// The wallet and what it bought: saved as its own block (v11).
    #[serde(skip)]
    pub overseer: Overseer,
    /// What there is to find today, and what is planted: saved as its own
    /// block (v12).
    #[serde(skip)]
    pub finds: Finds,
    /// The buildings the player had a hand in: saved as its own block (v13).
    #[serde(skip)]
    pub estate: Estate,
    /// The homes that grew further, by building: saved as its own block (v27).
    #[serde(skip)]
    pub fine: Vec<Fine>,
    /// Newcomers, presents, and helpers: saved as its own block (v15).
    #[serde(skip)]
    pub(crate) people: People,
    /// What brings villagers together: saved as its own block (v17).
    #[serde(skip)]
    pub gather: Gatherings,
    /// The trader's cart: saved as its own block (v18).
    #[serde(skip)]
    pub trade: Trade,
    /// People over for the day: saved as its own block (v19).
    #[serde(skip)]
    pub visitors: Visitors,
    /// What the town needs: saved as its own block (v20).
    #[serde(skip)]
    pub troubles: Troubles,
    /// The book of what lives around the town, and what is about: saved as
    /// its own block (v21).
    #[serde(skip)]
    pub notes: Notes,
    /// What the player marked on the land, and what became of it: saved as
    /// its own block (v22).
    #[serde(skip)]
    pub land: Land,
    /// What was dug, and where the earth lies: saved as its own block (v23).
    #[serde(skip)]
    pub digs: Digs,
    /// The tick the next exploring trip is due (saved beside the sim from
    /// v10).
    #[serde(skip)]
    pub(crate) next_trip: u64,
    #[serde(skip)]
    pub(crate) rt: Runtime,
}

/// Derived, rebuildable state: never saved or hashed. Cloning yields an empty
/// runtime that is rebuilt on the next step, exactly like loading a save.
#[derive(Default)]
pub(crate) struct Runtime {
    pub(crate) pf: Option<Pathfinder>,
    spatial: Option<SpatialHash>,
    /// Per tile: 0 = free, else (villager id + 1) gathering there.
    pub(crate) claims: Vec<u32>,
    /// Results of commands applied since the last `take_outcomes`.
    outcomes: Vec<Outcome>,
    seen: Vec<Seen>,
    scratch: Vec<(u32, u32)>,
    /// Ids of building sites at the start of the act phase, to notice which
    /// ones villagers finish this tick.
    sites: Vec<u32>,
    /// Buildings already marked as structures in the world: a count is enough,
    /// as new ones come last, with the world's `passage_rev` then. None marks
    /// them all again (one was moved or taken away), and the campfire too.
    pub(crate) structures: Option<(usize, u64)>,
    /// The land people can get to by the ways there are, once what grows and
    /// stands on it is gone, and the `passage_rev` it was looked at.
    pub(crate) lands: Option<(u64, Vec<bool>)>,
    /// Tiles the trader's cart closes off.
    pub(crate) cart: Vec<u32>,
    /// Catching up on time the player was away.
    pub(crate) away: bool,
}

impl Clone for Runtime {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl std::fmt::Debug for Runtime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Runtime")
    }
}

impl SimState {
    pub fn new(seed: u64, cfg: &SimConfig) -> Result<Self, WorldError> {
        let world = worldgen::generate(seed, &cfg.worldgen)?;
        // Separate stream from worldgen so tuning worldgen does not shift
        // every later sim random draw.
        let rng = SplitMix64::new(seed ^ SIM_SALT);
        let mut s = Self::with_band(seed, 0, world, rng, cfg);
        s.move_into_grid(cfg)?;
        crate::rivers::run(&mut s, cfg);
        crate::stairs::settle_new(&mut s, cfg);
        Ok(s)
    }

    /// How many islands' worth of land the world holds, so the land
    /// changes at the same pace on each however many there are.
    fn islands(&self, cfg: &SimConfig) -> u32 {
        let island = (cfg.worldgen.width * cfg.worldgen.height) as usize;
        (self.world.len() / island.max(1)).max(1) as u32
    }

    /// Move a one-island world into the middle of a grid of islands (see
    /// `regions`), moving every tile the sim names with it. A world of any
    /// other size is left as it is.
    pub(crate) fn move_into_grid(&mut self, cfg: &SimConfig) -> Result<(), WorldError> {
        let (rw, rh) = (cfg.worldgen.width, cfg.worldgen.height);
        if (self.world.width(), self.world.height()) != (rw, rh) {
            return Ok(());
        }
        let grid = crate::regions::compose(&self.world, self.seed, self.camp.tile, &cfg.worldgen)?;
        let ((ox, oy), gw) = (grid.origin(), grid.width());
        let to = move |t: u32| (t / rw + oy) * gw + t % rw + ox;
        self.camp.tile = to(self.camp.tile);
        for b in &mut self.buildings {
            b.tile = to(b.tile);
        }
        for v in &mut self.villagers {
            v.tile = to(v.tile);
            v.next = v.next.map(to);
            v.task.target = v.task.target.map(to);
            for t in v.path.iter_mut().chain(&mut v.failed_targets) {
                *t = to(*t);
            }
        }
        for r in &mut self.path_queue {
            (r.from, r.to) = (to(r.from), to(r.to));
        }
        self.neighbors.move_tiles(to);
        self.chronicle.move_tiles(to);
        self.player.move_tiles(to);
        self.world = grid;
        // Runtime state is sized by the world: rebuilt on the next step.
        self.rt = Runtime::default();
        Ok(())
    }

    /// Place the camp and spawn the starting band. Used for new worlds and
    /// when migrating a pre-villager (v1) save.
    pub fn with_band(seed: u64, tick: u64, world: World, rng: SplitMix64, cfg: &SimConfig) -> Self {
        let mut band_rng = SplitMix64::new(seed ^ BAND_SALT);
        let camp = Camp::new(camp::choose_camp_site(&world, &mut band_rng));
        let mut s = Self {
            seed,
            tick,
            world,
            rng,
            villagers: Vec::new(),
            next_villager_id: 0,
            camp,
            buildings: Vec::new(),
            next_building_id: 0,
            path_queue: VecDeque::new(),
            chronicle: Chronicle::default(),
            settlement: Settlement::founded(seed, &cfg.settlement),
            clock: WorldClock::default(),
            mailbox: Mailbox::default(),
            neighbors: Neighbors::default(),
            player: PlayerState::new(),
            overseer: Overseer::new(&cfg.economy),
            finds: Finds::default(),
            estate: Estate::default(),
            fine: Vec::new(),
            people: People::default(),
            gather: Gatherings::default(),
            trade: Trade::default(),
            visitors: Visitors::default(),
            troubles: Troubles::default(),
            notes: Notes::default(),
            land: Land::default(),
            digs: Digs::default(),
            next_trip: 0,
            rt: Runtime::default(),
        };
        s.chronicle.push(tick, Event::Founded { camp: s.camp.tile });
        s.spawn_villagers(
            cfg.villagers.band_size,
            cfg.villagers.spawn_radius,
            &mut band_rng,
            cfg,
        );
        // Settle in first.
        s.next_trip = tick + explore::pause(&s, cfg);
        s
    }

    /// Spawn `n` more villagers near the camp (benchmarks, and later events).
    pub fn populate(&mut self, n: u32, cfg: &SimConfig) {
        let mut rng = SplitMix64::new(self.seed ^ BAND_SALT ^ u64::from(self.next_villager_id));
        let radius = cfg.villagers.spawn_radius.max(n.isqrt() / 2);
        self.spawn_villagers(n, radius, &mut rng, cfg);
    }

    fn spawn_villagers(&mut self, n: u32, radius: u32, rng: &mut SplitMix64, cfg: &SimConfig) {
        let (w, h) = (self.world.width() as i64, self.world.height() as i64);
        let (cx, cy) = ((self.camp.tile as i64) % w, (self.camp.tile as i64) / w);
        for _ in 0..n {
            let mut tile = self.camp.tile;
            for _ in 0..64 {
                let r = i64::from(radius);
                let x = cx + i64::from(rng.below(2 * radius + 1)) - r;
                let y = cy + i64::from(rng.below(2 * radius + 1)) - r;
                if x >= 0 && y >= 0 && x < w && y < h {
                    let t = (y * w + x) as u32;
                    if passable(&self.world, t)
                        && self.world.terrain_at(t as usize) != Terrain::River
                    {
                        tile = t;
                        break;
                    }
                }
            }
            let id = self.next_villager_id;
            self.next_villager_id += 1;
            let v = Villager::spawn(id, tile, self.tick, self.world.width(), rng, &cfg.villagers);
            self.villagers.push(v);
        }
    }

    /// Rebuild a v2/v3 body (before lineage and the chronicle) as current
    /// state. The chronicle starts at the save's tick.
    pub(crate) fn from_v2(old: save::v2::SimStateV2, cfg: &SimConfig) -> Self {
        let mut chronicle = Chronicle::default();
        chronicle.push(old.tick, Event::RecordsBegin);
        Self::from_v4(
            save::v4::SimStateV4 {
                seed: old.seed,
                tick: old.tick,
                world: old.world,
                rng: old.rng,
                villagers: old.villagers.into_iter().map(Into::into).collect(),
                next_villager_id: old.next_villager_id,
                camp: old.camp,
                buildings: old.buildings,
                next_building_id: old.next_building_id,
                path_queue: old.path_queue,
                chronicle,
            },
            cfg,
        )
    }

    /// Rebuild a v5 body (before the world clock). The clock is set by
    /// `adopt_clock` once the save time is known.
    pub(crate) fn from_v5(old: save::v5::SimStateV5, cfg: &SimConfig) -> Self {
        Self {
            seed: old.seed,
            tick: old.tick,
            world: old.world,
            rng: old.rng,
            villagers: old.villagers,
            next_villager_id: old.next_villager_id,
            camp: old.camp,
            buildings: old.buildings,
            next_building_id: old.next_building_id,
            path_queue: old.path_queue,
            chronicle: old.chronicle,
            settlement: old.settlement,
            clock: WorldClock::default(),
            mailbox: Mailbox::default(),
            neighbors: Neighbors::default(),
            player: PlayerState::new(),
            overseer: Overseer::new(&cfg.economy),
            finds: Finds::default(),
            estate: Estate::default(),
            fine: Vec::new(),
            people: People::default(),
            gather: Gatherings::default(),
            trade: Trade::default(),
            visitors: Visitors::default(),
            troubles: Troubles::default(),
            notes: Notes::default(),
            land: Land::default(),
            digs: Digs::default(),
            next_trip: 0,
            rt: Runtime::default(),
        }
    }

    /// Rebuild a v6 body (before the mailbox): no letters, a gift waiting.
    pub(crate) fn from_v6(old: save::v6::SimStateV6, cfg: &SimConfig) -> Self {
        Self {
            seed: old.seed,
            tick: old.tick,
            world: old.world,
            rng: old.rng,
            villagers: old.villagers,
            next_villager_id: old.next_villager_id,
            camp: old.camp,
            buildings: old.buildings,
            next_building_id: old.next_building_id,
            path_queue: old.path_queue,
            chronicle: old.chronicle,
            settlement: old.settlement,
            clock: old.clock,
            mailbox: Mailbox::default(),
            neighbors: Neighbors::default(),
            player: PlayerState::new(),
            overseer: Overseer::new(&cfg.economy),
            finds: Finds::default(),
            estate: Estate::default(),
            fine: Vec::new(),
            people: People::default(),
            gather: Gatherings::default(),
            trade: Trade::default(),
            visitors: Visitors::default(),
            troubles: Troubles::default(),
            notes: Notes::default(),
            land: Land::default(),
            digs: Digs::default(),
            next_trip: 0,
            rt: Runtime::default(),
        }
    }

    /// Rebuild a v7 body (before neighbors): no friendships or requests yet.
    /// Personalities come from the seed, so they need no migrating. The
    /// player block is set by the caller.
    pub(crate) fn from_v7(old: save::v7::SimStateV7) -> Self {
        Self {
            seed: old.seed,
            tick: old.tick,
            world: old.world,
            rng: old.rng,
            villagers: old.villagers,
            next_villager_id: old.next_villager_id,
            camp: old.camp,
            buildings: old.buildings,
            next_building_id: old.next_building_id,
            path_queue: old.path_queue,
            chronicle: old.chronicle,
            settlement: old.settlement,
            clock: old.clock,
            mailbox: old.mailbox,
            neighbors: Neighbors::default(),
            player: PlayerState::default(),
            overseer: Overseer::default(),
            finds: Finds::default(),
            estate: Estate::default(),
            fine: Vec::new(),
            people: People::default(),
            gather: Gatherings::default(),
            trade: Trade::default(),
            visitors: Visitors::default(),
            troubles: Troubles::default(),
            notes: Notes::default(),
            land: Land::default(),
            digs: Digs::default(),
            next_trip: 0,
            rt: Runtime::default(),
        }
    }

    /// Rebuild a v4 body (before the settlement had a name and tier). The
    /// name comes from the seed; the tier is whatever the save already meets.
    pub(crate) fn from_v4(old: save::v4::SimStateV4, cfg: &SimConfig) -> Self {
        let mut settlement = Settlement::founded(old.seed, &cfg.settlement);
        settlement.tier =
            settlement::evaluate_tier(old.villagers.len() as u32, &old.buildings, &cfg.settlement);
        Self {
            seed: old.seed,
            tick: old.tick,
            world: old.world,
            rng: old.rng,
            villagers: old.villagers,
            next_villager_id: old.next_villager_id,
            camp: old.camp,
            buildings: old.buildings,
            next_building_id: old.next_building_id,
            path_queue: old.path_queue,
            chronicle: old.chronicle,
            settlement,
            clock: WorldClock::default(),
            mailbox: Mailbox::default(),
            neighbors: Neighbors::default(),
            player: PlayerState::new(),
            overseer: Overseer::new(&cfg.economy),
            finds: Finds::default(),
            estate: Estate::default(),
            fine: Vec::new(),
            people: People::default(),
            gather: Gatherings::default(),
            trade: Trade::default(),
            visitors: Visitors::default(),
            troubles: Troubles::default(),
            notes: Notes::default(),
            land: Land::default(),
            digs: Digs::default(),
            next_trip: 0,
            rt: Runtime::default(),
        }
    }

    /// Take a villager out of the world (death or departure), releasing its
    /// claim, its place in a home, and its partner.
    pub(crate) fn remove_villager(&mut self, id: u32) -> Option<Villager> {
        let i = self.villagers.binary_search_by_key(&id, |v| v.id).ok()?;
        let mut v = self.villagers.remove(i);
        if self.rt.claims.len() == self.world.len() {
            ai::end_task(&mut v, &mut self.rt.claims);
        }
        for b in &mut self.buildings {
            b.residents.retain(|&r| r != id);
        }
        for o in &mut self.villagers {
            if o.partner == Some(id) {
                o.partner = None;
            }
        }
        self.neighbors.forget(id);
        self.people.forget(id);
        self.gather.forget(id);
        self.troubles.forget(id);
        Some(v)
    }

    /// Give a villager a new name. Free and immediate (naming is a light
    /// touch, not a power), and chronicled when the name changes.
    pub fn rename_villager(&mut self, id: u32, name: &str) -> Result<(), NameError> {
        let name = settlement::clean_name(name)?;
        let i = self
            .villagers
            .binary_search_by_key(&id, |v| v.id)
            .map_err(|_| NameError::NoSuchVillager)?;
        if self.villagers[i].name == name {
            return Ok(());
        }
        let old = std::mem::replace(&mut self.villagers[i].name, name.clone());
        self.chronicle
            .push(self.tick, Event::Renamed { id, old, new: name });
        Ok(())
    }

    /// Give the settlement a new name. Free, immediate, and chronicled.
    pub fn rename_settlement(&mut self, name: &str) -> Result<(), NameError> {
        let name = settlement::clean_name(name)?;
        if self.settlement.name == name {
            return Ok(());
        }
        let old = std::mem::replace(&mut self.settlement.name, name.clone());
        self.chronicle
            .push(self.tick, Event::SettlementRenamed { old, new: name });
        Ok(())
    }

    /// Queue a player command; it is applied at the start of the next tick.
    /// Returns a serial that matches the command's `Outcome`.
    pub fn command(&mut self, cmd: Command) -> u32 {
        self.player.queue(cmd)
    }

    /// Outcomes of commands applied since the last call.
    pub fn take_outcomes(&mut self) -> Vec<Outcome> {
        std::mem::take(&mut self.rt.outcomes)
    }

    /// Tiles no undo may reshape: the camp, buildings, and what the player
    /// placed. Sorted.
    pub(crate) fn protected_tiles(&self) -> Vec<u32> {
        let mut t: Vec<u32> = std::iter::once(self.camp.tile)
            .chain(
                self.buildings
                    .iter()
                    .flat_map(|b| camp::footprint(&self.world, b.kind, b.tile)),
            )
            .collect();
        if self.world.is_decorated() {
            let placed = |&i: &u32| self.world.decor_at(i as usize);
            t.extend((0..self.world.len() as u32).filter(placed));
            // A bridge needs the ground at its ends too.
            let decks = self.world.decks().keys();
            t.extend(decks.flat_map(|&d| camp::neighbors8(&self.world, d)));
        }
        t.sort_unstable();
        t.dedup();
        t
    }

    /// Re-check invariants after deserializing. Derived state is rebuilt
    /// lazily on the next step.
    pub fn validate(&mut self) -> Result<(), WorldError> {
        self.world.validate()?;
        if !self.villagers.windows(2).all(|p| p[0].id < p[1].id) {
            return Err(WorldError("villagers not sorted by id".into()));
        }
        let n = self.world.len() as u32;
        let bad_tile = |t: u32| t >= n;
        if bad_tile(self.camp.tile)
            || self.villagers.iter().any(|v| bad_tile(v.tile))
            || self.buildings.iter().any(|b| bad_tile(b.tile))
        {
            return Err(WorldError("entity outside the world".into()));
        }
        let w = self.world.width();
        for v in &mut self.villagers {
            v.prev_fp = v.fp(w);
        }
        self.rt = Runtime::default();
        Ok(())
    }

    pub fn calendar(&self, cfg: &SimConfig) -> Calendar {
        self.clock.calendar(self.tick, &cfg.time)
    }

    /// Jump the clock forward to `tick` without simulating anything: the
    /// world simply rests (time away beyond what is simulated). Returns
    /// false, changing nothing, unless `tick` is later than now.
    pub fn rest_until(&mut self, tick: u64) -> bool {
        if tick <= self.tick {
            return false;
        }
        self.tick = tick;
        true
    }

    /// The player's time zone or daylight saving changed. An input, like a
    /// command: the local clock moves, the world does not.
    pub fn set_utc_offset(&mut self, utc_offset_s: i32) {
        self.clock.utc_offset_s = utc_offset_s;
    }

    /// Move a world from an old save (12,000 ticks a day, every tick a slow
    /// tick, one life day a day) onto `cfg`'s clock, and anchor it so its
    /// current tick is `saved_at_unix`. Every stored tick stretches by the
    /// tick-rate factor, so dates and history keep their day counts; ages
    /// and birth spacing keep their life-day counts.
    pub(crate) fn adopt_clock(&mut self, saved_at_unix: u64, cfg: &SimConfig) {
        const OLD_TICKS_PER_DAY: u64 = 12_000;
        let t = &cfg.time;
        let factor = (u64::from(t.ticks_per_day) / OLD_TICKS_PER_DAY).max(1);
        let life = u64::from(t.life_days_per_day.max(1));
        let old_now = self.tick;
        let now = old_now * factor;
        // Life-day spans (ages, birth spacing) map at factor / life.
        let life_span = |old: u64| (u128::from(old) * u128::from(factor) / u128::from(life)) as u64;
        for v in &mut self.villagers {
            v.spawn_tick = now - life_span(old_now.saturating_sub(v.spawn_tick));
            v.birth_ready_tick = if v.birth_ready_tick > old_now {
                now + life_span(v.birth_ready_tick - old_now)
            } else {
                v.birth_ready_tick * factor
            };
        }
        self.chronicle.rescale_ticks(factor);
        self.player.rescale_ticks(factor);
        self.tick = now;
        let from_zero = WorldClock {
            epoch_unix: 0,
            ..WorldClock::default()
        };
        self.clock = WorldClock {
            epoch_unix: saved_at_unix as i64 - from_zero.unix_at(now, t),
            ..WorldClock::default()
        };
    }

    pub fn villager(&self, id: u32) -> Option<&Villager> {
        self.villagers
            .binary_search_by_key(&id, |v| v.id)
            .ok()
            .map(|i| &self.villagers[i])
    }

    pub(crate) fn ensure_runtime(&mut self, cfg: &SimConfig) {
        let n = self.world.len();
        if self.rt.pf.is_none() {
            self.rt.pf = Some(Pathfinder::new(
                n,
                cfg.villagers.path_cache_entries as usize,
            ));
        }
        if self.rt.spatial.is_none() {
            self.rt.spatial = Some(SpatialHash::new(
                self.world.width(),
                self.world.height(),
                SPATIAL_CELL,
            ));
        }
        if self.rt.claims.len() != n {
            self.rt.claims = vec![0; n];
            for v in &self.villagers {
                if let Some(t) = ai::claimed_tile(v) {
                    self.rt.claims[t as usize] = v.id + 1;
                }
            }
        }
    }

    /// Calendar-driven events between `prev_tick` and now: a new season, a
    /// new year, a new game day, and each new life day. Shared by `step` and
    /// `quiet_day`; on quiet days the camp also eats its daily meals.
    fn on_time_passed(&mut self, prev_tick: u64, cfg: &SimConfig, quiet: bool) -> Calendar {
        let t = &cfg.time;
        let cal = self.clock.calendar(self.tick, t);
        let prev = self.clock.calendar(prev_tick, t);
        if cal.season != prev.season {
            self.world.touch_all();
        }
        if cal.date.year != prev.date.year {
            let year = u32::try_from(cal.date.year).unwrap_or(0);
            self.chronicle.push(self.tick, Event::NewYear { year });
        }
        let new_day = cal.day != prev.day;
        if new_day {
            for v in &mut self.villagers {
                v.failed_targets.clear();
            }
        }
        if self.clock.life_day(self.tick, t) != self.clock.life_day(prev_tick, t) {
            life::new_day(self, cfg);
            if quiet {
                // As the camp's planning does on lived days: couples need a
                // home to have children.
                camp::house(&mut self.buildings, &mut self.villagers);
            }
        }
        if new_day {
            troubles::new_day(self, prev.day, cal.day);
            settlement::new_day(self, cfg, cal.season);
            neighbors::new_day(self, cfg, cal.day, quiet);
            people::new_day(self, cfg, cal.day, quiet);
            gather::new_day(self);
            self.glad_mornings(cal.day, cfg);
            land::new_day(self, cal.day, cfg);
            if quiet {
                self.quiet_meals(cfg, cal.season);
                self.quiet_chats(cfg);
            }
        }
        let people = self.villagers.len() as u32;
        self.overseer
            .turn_day(prev.day, cal.day, people, &cfg.economy);
        cal
    }

    /// One day passes quietly (time away): the calendar, life, crops, the
    /// land, the day's pay, and the camp's meals move on, but nobody walks,
    /// works, or gets hungry. Lasting effects run out on time. Calendar
    /// events fire on the exact tick they would in `step`; the land changes
    /// on the same slow ticks.
    pub fn quiet_day(&mut self, cfg: &SimConfig) {
        self.ensure_runtime(cfg);
        gather::quiet_day(self, cfg);
        trade::quiet_day(self, cfg);
        let t = &cfg.time;
        let pace = u64::from(t.pace.max(1));
        let end = self.tick + u64::from(t.ticks_per_day);
        // What decides whether calendar events fire between two ticks.
        let marks = |s: &Self, tick: u64| {
            let c = s.clock.calendar(tick, t);
            (c.day, c.date.year, c.season, s.clock.life_day(tick, t))
        };
        while self.tick < end {
            let prev = self.tick;
            let mut next = ((prev / pace) + 1) * pace;
            next = next.min(end);
            let before = marks(self, prev);
            if marks(self, next) != before {
                // Find the first tick in (prev, next] where anything turns.
                let (mut lo, mut hi) = (prev, next);
                while hi - lo > 1 {
                    let mid = lo + (hi - lo) / 2;
                    if marks(self, mid) == before {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                next = hi;
            }
            self.tick = next;
            let cal = self.on_time_passed(prev, cfg, true);
            self.player.expire(self.tick);
            if self.tick.is_multiple_of(pace) {
                let islands = self.islands(cfg);
                ecology_step(
                    &mut self.world,
                    &mut self.rng,
                    islands,
                    cfg,
                    cal.season,
                    &self.player,
                    &self.land,
                );
            }
        }
        // Nobody walks on a quiet day, so one look at the next step does for
        // all its trees (and is the look a save made now would get).
        self.world.look_again();
        explore::quiet_day(self, cfg);
        finds::quiet_day(self, cfg);
        visitors::quiet_day(self, cfg);
        troubles::quiet_day(self, cfg);
        notes::quiet_day(self, cfg);
        land::quiet_day(self, cfg);
    }

    /// A quiet day's meals: the camp gathers ripe fields and berries nearest
    /// first, enough for the day's meals and to top its store up to the
    /// usual target, then everyone eats and is full. Short of food, the
    /// store empties and births wait; hunger stays where it was (frozen, as
    /// every need is on quiet days), so nobody leaves while the player is
    /// away.
    fn quiet_meals(&mut self, cfg: &SimConfig, season: Season) {
        let vc = &cfg.villagers;
        let slow = u64::from(cfg.time.slow_ticks_per_day());
        let winter = season == Season::Winter;
        let mut need_units = 0u64;
        for v in &self.villagers {
            let mut decay = u64::from(vc.decay.food);
            if winter {
                decay = decay * u64::from(vc.winter_food_decay_pct) / 100;
            }
            if v.is_child(self.tick, cfg) {
                decay = decay * u64::from(cfg.life.child_food_decay_pct) / 100;
            }
            need_units += decay * slow;
        }
        let meals = need_units.div_ceil(u64::from(vc.food_per_item.max(1))) as u32;
        let people = self.villagers.len() as u32;
        let target = camp::food_target(people, &self.buildings, cfg);
        let want = meals + target.saturating_sub(self.camp.food);
        let got = self.gather_nearest_food(want, vc.search_radius);
        let fed = self.camp.food + got >= meals;
        self.camp.food = (self.camp.food + got).saturating_sub(meals);
        if fed {
            for v in &mut self.villagers {
                v.needs[NeedKind::Food as usize] = NEED_MAX;
                v.hungry_ticks = 0;
            }
        }
    }

    /// A quiet day's company: single adults have a chat with somebody who could
    /// become their partner, everyone else with their closest acquaintance
    /// (most chats, then lowest id), or failing that the nearest villager
    /// (then lowest id). Both count it, as after a real chat, so
    /// friendships and couples keep forming while the player is away.
    fn quiet_chats(&mut self, cfg: &SimConfig) {
        let w = self.world.width();
        let slots = cfg.life.affinity_slots;
        let at = |t: u32| (t % w, t / w);
        let mut pairs = Vec::new();
        for (i, v) in self.villagers.iter().enumerate() {
            let friend = v
                .affinity
                .iter()
                .filter(|&&(u, _)| u != v.id)
                .max_by_key(|&&(u, n)| (n, std::cmp::Reverse(u)))
                .and_then(|&(u, _)| self.villagers.binary_search_by_key(&u, |o| o.id).ok());
            let nearest = || {
                let (x, y) = at(v.tile);
                self.villagers
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| o.id != v.id)
                    .min_by_key(|(_, o)| {
                        let (ox, oy) = at(o.tile);
                        (x.abs_diff(ox).max(y.abs_diff(oy)), o.id)
                    })
                    .map(|(j, _)| j)
            };
            let single = life::single_company(self, i, cfg);
            if let Some(j) = single.or(friend).or_else(nearest) {
                pairs.push((i, j));
            }
        }
        for (i, j) in pairs {
            let (a, b) = (self.villagers[i].id, self.villagers[j].id);
            self.villagers[i].bump_affinity(b, slots);
            self.villagers[j].bump_affinity(a, slots);
        }
    }

    /// Take up to `want` food from ripe fields and berry bushes within
    /// `radius` of the camp, nearest first (ties by tile index).
    fn gather_nearest_food(&mut self, want: u32, radius: u32) -> u32 {
        if want == 0 {
            return 0;
        }
        let w = self.world.width() as i64;
        let h = self.world.height() as i64;
        let (cx, cy) = (i64::from(self.camp.tile) % w, i64::from(self.camp.tile) / w);
        let r = i64::from(radius);
        let mut spots = Vec::new();
        for y in (cy - r).max(0)..=(cy + r).min(h - 1) {
            for x in (cx - r).max(0)..=(cx + r).min(w - 1) {
                let i = (y * w + x) as usize;
                if matches!(
                    self.world.resource_at(i),
                    Resource::Berries | Resource::Crop
                ) && self.world.amount_at(i) > 0
                {
                    let d = (x - cx).pow(2) + (y - cy).pow(2);
                    spots.push((d, i));
                }
            }
        }
        spots.sort_unstable();
        let mut got = 0;
        for (_, i) in spots {
            while got < want && self.world.amount_at(i) > 0 {
                if self.world.take_resource(i) == Some(Resource::Crop) {
                    self.overseer.tally.crops += 1;
                }
                got += 1;
            }
            if got >= want {
                break;
            }
        }
        got
    }

    /// Villager `id`'s personality (from the seed; fixed for life).
    pub fn personality(&self, id: u32) -> Personality {
        neighbors::personality(self.seed, self.soul(id))
    }

    /// Whole hearts of friendship between the player and villager `id`.
    pub fn hearts(&self, id: u32, cfg: &SimConfig) -> u32 {
        neighbors::hearts(self.neighbors.friendship(id).points, &cfg.neighbors)
    }

    /// The player drops by villager `id` (opens their panel). Counts once per
    /// game day per villager. An input, like a command. Returns whether it
    /// counted.
    pub fn visit(&mut self, id: u32, cfg: &SimConfig) -> bool {
        let day = self.calendar(cfg).day;
        neighbors::visit(self, id, day, &cfg.neighbors)
    }

    /// Today's page of the ledger so far: what is paid and what is still to
    /// be paid when the day turns.
    pub fn earned_today(&self, cfg: &SimConfig) -> Ledger {
        self.overseer
            .today(self.villagers.len() as u32, &cfg.economy)
    }

    /// Mark the campfire and every building (sites too) as standing on its
    /// tile, so nobody walks through them.
    pub(crate) fn sync_structures(&mut self) {
        mark_structures(
            &mut self.world,
            &self.camp,
            &self.buildings,
            &mut self.rt.structures,
        );
        self.sync_cart();
    }

    pub fn step(&mut self, cfg: &SimConfig) {
        self.ensure_runtime(cfg);
        self.sync_structures();
        self.tick += 1;
        let t = &cfg.time;
        let cal = self.on_time_passed(self.tick - 1, cfg, false);

        for (serial, cmd) in self.player.take_pending() {
            // An old save may still hold one; nothing is done at a click.
            self.rt.outcomes.push(Outcome {
                serial,
                power: cmd.power(),
                result: Err(Rejection::Retired),
            });
        }
        self.player.expire(self.tick);

        // The land changes on slow ticks only.
        if self.tick.is_multiple_of(u64::from(t.pace.max(1))) {
            let islands = self.islands(cfg);
            ecology_step(
                &mut self.world,
                &mut self.rng,
                islands,
                cfg,
                cal.season,
                &self.player,
                &self.land,
            );
        }

        let w = self.world.width();
        let book = self.has_book(cfg);
        let rt = &mut self.rt;
        rt.seen.clear();
        rt.seen.extend(self.villagers.iter().map(|v| Seen {
            id: v.id,
            tile: v.tile,
            sleeping: v.sleeping,
        }));
        let spatial = rt.spatial.as_mut().expect("runtime initialized");
        spatial.rebuild(rt.seen.iter().enumerate().map(|(i, s)| (i as u32, s.tile)));
        for v in &mut self.villagers {
            v.prev_fp = v.fp(w);
        }

        let pf = rt.pf.as_mut().expect("runtime initialized");
        let bought = self.estate.bought();
        if self
            .tick
            .is_multiple_of(u64::from(cfg.buildings.plan_every_ticks))
        {
            // Nor does the town build where a pond is to be, or where the
            // ground is about to move.
            let marks = self.land.marks().iter();
            let mut wanted: Vec<u32> = marks
                .filter(|m| matches!(m.job, land::Job::Dig | land::Job::Level))
                .map(|m| m.tile)
                .collect();
            wanted.retain(|&t| !self.world.dug_at(t as usize));
            self.world.lend_dug(&wanted, true);
            camp::plan_step(
                &self.world,
                &mut self.camp,
                &mut self.buildings,
                &bought,
                &mut self.villagers,
                &mut self.next_building_id,
                &cfg.buildings,
                pf,
                |t| self.trade.takes_up(t, self.tick),
            );
            self.world.lend_dug(&wanted, false);
        }
        mark_structures(
            &mut self.world,
            &self.camp,
            &self.buildings,
            &mut rt.structures,
        );
        let build_need =
            camp::material_need(&self.buildings, &bought, &self.villagers, &cfg.buildings);

        let decide_every = u64::from(cfg.villagers.decide_every_ticks);
        let nearby_radius = cfg.villagers.nearby_radius;
        // Only a crate that is being filled needs to know who is at it.
        let filling = self.trade.wants(self.tick).is_some();
        let coming = if filling {
            self.villagers.iter().map(|v| ai::brings(v, cfg)).sum()
        } else {
            0
        };
        let far = if self.camp.stone < build_need.1 {
            ai::FarStone::new(&self.villagers, &self.world, self.camp.tile, cfg)
        } else {
            ai::FarStone::default()
        };
        // Nobody is counted while nothing is marked.
        let hands = if self.land.marks().is_empty() {
            0
        } else {
            self.villagers.iter().filter(|v| ai::shapes(v)).count() as u32
        };
        let mut ctx = Ctx {
            world: &mut self.world,
            camp: &mut self.camp,
            buildings: &mut self.buildings,
            rng: &mut self.rng,
            claims: &mut rt.claims,
            path_queue: &mut self.path_queue,
            pf: rt.pf.as_mut().expect("runtime initialized"),
            cfg,
            tick: self.tick,
            cal,
            night: time::is_night(cal.minute_of_day),
            population: self.villagers.len() as u32,
            build_need,
            seen: &rt.seen,
            spatial: rt.spatial.as_ref().expect("runtime initialized"),
            scratch: &mut rt.scratch,
            tally: &mut self.overseer.tally,
            finds: &mut self.finds,
            bought: &bought,
            friends: &self.neighbors,
            gather: &mut self.gather,
            trade: &mut self.trade,
            troubles: &mut self.troubles,
            notes: &mut self.notes,
            land: &mut self.land,
            digs: &mut self.digs,
            hands,
            book,
            coming,
            far,
        };
        for v in &mut self.villagers {
            // Needs advance on the villager's slow ticks only.
            if t.is_slow_tick(self.tick, v.id) {
                ctx.scratch.clear();
                ctx.spatial.query(v.tile, nearby_radius, ctx.scratch);
                let nearby_others = ctx.scratch.len() > 1;
                ai::update_needs(v, &ctx, nearby_others);
            }
            if (self.tick + u64::from(v.id)).is_multiple_of(decide_every) {
                ai::decide(v, &mut ctx);
            }
        }

        ai::process_paths(
            &mut self.villagers,
            &mut self.path_queue,
            self.rt.pf.as_mut().expect("runtime initialized"),
            &mut self.world,
            self.camp.tile,
            &mut self.rt.claims,
            cfg,
        );

        let mut sites = std::mem::take(&mut self.rt.sites);
        sites.clear();
        sites.extend(
            self.buildings
                .iter()
                .filter(|b| !b.complete())
                .map(|b| b.id),
        );
        let mut ctx = Ctx {
            world: &mut self.world,
            camp: &mut self.camp,
            buildings: &mut self.buildings,
            rng: &mut self.rng,
            claims: &mut self.rt.claims,
            path_queue: &mut self.path_queue,
            pf: self.rt.pf.as_mut().expect("runtime initialized"),
            cfg,
            tick: self.tick,
            cal,
            night: time::is_night(cal.minute_of_day),
            population: self.villagers.len() as u32,
            build_need,
            seen: &self.rt.seen,
            spatial: self.rt.spatial.as_ref().expect("runtime initialized"),
            scratch: &mut self.rt.scratch,
            tally: &mut self.overseer.tally,
            finds: &mut self.finds,
            bought: &bought,
            friends: &self.neighbors,
            gather: &mut self.gather,
            trade: &mut self.trade,
            troubles: &mut self.troubles,
            notes: &mut self.notes,
            land: &mut self.land,
            digs: &mut self.digs,
            hands,
            book,
            coming,
            // Nobody sets out from here on.
            far: ai::FarStone::default(),
        };
        for v in &mut self.villagers {
            ai::act(v, &mut ctx);
        }
        for &id in &sites {
            if self.buildings.iter().any(|b| b.id == id && b.complete()) {
                settlement::on_built(self, id);
            }
        }
        self.rt.sites = sites;
        self.world.refresh_passage();
        explore::step(self, cfg);
        finds::step(self, cal.day, cfg);
        gather::step(self, &cal, cfg);
        self.raise_homes(cfg);
        trade::step(self, &cal, cfg);
        visitors::step(self, &cal, cfg);
        troubles::step(self, &cal, cfg);
        notes::step(self, &cal, cfg);
        land::step(self, cal.day, cfg);
    }

    pub fn path_stats(&self) -> Option<crate::path::PathStats> {
        self.rt.pf.as_ref().map(|p| p.stats)
    }

    pub fn path_queue_len(&self) -> usize {
        self.path_queue.len()
    }

    /// Path searches waiting their turn.
    pub fn queued_paths(&self) -> impl Iterator<Item = &crate::ai::PathRequest> {
        self.path_queue.iter()
    }

    /// Hash of every saved field, via the canonical save encoding, so no
    /// field can be forgotten. Runtime state is excluded by construction.
    pub fn hash(&self) -> u64 {
        let mut h = Fnv64::new();
        h.bytes(&postcard::to_stdvec(self).expect("sim state always serializes"));
        h.bytes(&postcard::to_stdvec(&self.player).expect("player state always serializes"));
        h.bytes(&postcard::to_stdvec(&self.overseer).expect("overseer always serializes"));
        h.bytes(&postcard::to_stdvec(&self.finds).expect("finds always serialize"));
        // A town the player never built in is the town it was before v13.
        if !self.estate.lots.is_empty() {
            h.bytes(&postcard::to_stdvec(&self.estate).expect("the estate always serializes"));
        }
        // A town whose homes grew no further is the town it was before v27.
        if !self.fine.is_empty() {
            h.bytes(&postcard::to_stdvec(&self.fine).expect("the homes always serialize"));
        }
        // A town nobody was invited to or given anything in is the town it
        // was before v15.
        if self.people != People::default() {
            h.bytes(&postcard::to_stdvec(&self.people).expect("people always serialize"));
        }
        // A town where nothing was ever held is the town it was before v17.
        if self.gather != Gatherings::default() {
            h.bytes(&postcard::to_stdvec(&self.gather).expect("gatherings always serialize"));
        }
        // A town no cart ever came to is the town it was before v18.
        if self.trade != Trade::default() {
            h.bytes(&postcard::to_stdvec(&self.trade).expect("the trade always serializes"));
        }
        // A town nobody came over to is the town it was before v19.
        if self.visitors != Visitors::default() {
            h.bytes(&postcard::to_stdvec(&self.visitors).expect("visitors always serialize"));
        }
        // A town that never needed anything is the town it was before v20.
        if self.troubles != Troubles::default() {
            h.bytes(&postcard::to_stdvec(&self.troubles).expect("troubles always serialize"));
        }
        // A town nothing was seen in is the town it was before v21.
        if self.notes != Notes::default() {
            h.bytes(&postcard::to_stdvec(&self.notes).expect("the notes always serialize"));
        }
        // A town whose land nobody asked to shape is the town it was before
        // v22.
        if self.land != Land::default() {
            h.bytes(&postcard::to_stdvec(&self.land).expect("the land always serializes"));
        }
        // A town nobody dug in is the town it was before v23.
        if self.digs != Digs::default() {
            h.bytes(&postcard::to_stdvec(&self.digs).expect("the digs always serialize"));
        }
        // A town nobody leveled ground in is the town it was before v24.
        for heights in [self.land.heights(), self.world.leveled()] {
            if !heights.is_empty() {
                h.bytes(&postcard::to_stdvec(heights).expect("heights always serialize"));
            }
        }
        // An island where slopes come by themselves is what it was before v26.
        if self.world.ways_are_built() {
            h.u32(26);
        }
        // Saved beside the sim from v9; the world's own hash is its land.
        h.bytes(&self.world.woods_cut());
        // Saved beside the sim from v10, when the world is a grid of islands.
        let (ox, oy) = self.world.origin();
        if (ox, oy) != (0, 0) {
            h.u32(ox);
            h.u32(oy);
            h.bytes(&self.world.known_bits());
            h.u64(self.next_trip);
        }
        h.finish()
    }
}

fn berry_max(cfg: &SimConfig) -> u8 {
    cfg.worldgen
        .resources
        .iter()
        .find(|d| d.kind == Resource::Berries)
        .map_or(0, |d| d.amount)
}

/// Forests creep into moist grassland; berry bushes regrow by season.
fn ecology_step(
    world: &mut World,
    rng: &mut SplitMix64,
    islands: u32,
    cfg: &SimConfig,
    season: Season,
    player: &PlayerState,
    land: &Land,
) {
    let berry_max = berry_max(cfg);
    let forest_wood = cfg.worldgen.forest_wood;
    let cfg = &cfg.ecology;
    let n = world.len() as u32;
    let w = world.width();
    let season_pct = cfg.berry_season_pct[season as usize];
    for _ in 0..cfg.samples_per_tick * islands {
        let i = rng.below(n) as usize;
        // Time stands still on land nobody has seen.
        if !world.is_known(i) {
            continue;
        }
        if world.resource_at(i) == Resource::Berries {
            let boost = player.berry_regrow_pct(w, i as u32);
            let ppm = cfg.berry_regrow_ppm * season_pct / 100 * boost / 100;
            if season_pct > 0 && rng.chance_ppm(ppm) {
                world.regrow_berries(i, berry_max);
            }
            continue;
        }
        // Nothing grows where the player put something or had it cleared.
        if world.terrain_at(i) != Terrain::Grass
            || world.moisture_at(i) < cfg.regrow_min_moisture
            || world.decor_at(i)
            || land.is_cleared(i as u32)
            || matches!(
                land.mark_at(i as u32),
                Some(land::Job::Dig | land::Job::Level)
            )
        {
            continue;
        }
        // A tree somebody asked for stays the one tree.
        let wild = |nb| world.terrain_at(nb) == Terrain::Forest && world.growth_at(nb).is_none();
        let near_forest = world.neighbors4(i).any(wild);
        if near_forest && rng.chance_ppm(cfg.forest_spread_ppm) {
            world.plant_forest(i, forest_wood);
        }
    }
}
