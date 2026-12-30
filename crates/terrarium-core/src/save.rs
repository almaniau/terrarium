//! Versioned save files with checksum, atomic writes, and a rolling backup.
//!
//! Layout (little-endian):
//! ```text
//! b"TRRM" | format_version: u32 | body_len: u64 | crc32(body): u32 | body
//! ```
//! `body` is postcard-encoded `SaveV{format_version}`.
//!
//! Migration: postcard is not self-describing, so every past format needs its
//! own frozen type. Before changing the shape of anything reachable from
//! `SimState`, copy the current types into a `vN` module, bump
//! `FORMAT_VERSION`, and add an `N => migrate_vN(..)` arm to `decode_body`.
//!
//! History: v1 (M1) terrain only. v2 (M2) adds resource amounts, wood,
//! villagers, the camp, and buildings. v3 (M3) appends the player block
//! (influence, queued commands, cooldowns, effects) after the v2 body. v4
//! (M4) adds lineage, hunger, and acquaintances to villagers and the
//! chronicle to the sim; the v2/v3 body is frozen in `v2`. v5 (M4b) adds
//! the settlement's name and tier; the v4 body is frozen in `v4`. v6 (M5a)
//! adds the world clock; the v5 body is frozen in `v5`. Saves before v6
//! ran at 12,000 ticks a day and move onto the configured clock when
//! loaded (`SimState::adopt_clock`), anchored at their `saved_at_unix`.
//! v7 (M5b) adds the mailbox (letters and the last gift day) and two
//! chronicle events; the v6 body is frozen in `v6`. v8 (M7) adds neighbors
//! (friendships with the player and open requests), two chronicle events,
//! and three letter kinds; the v7 body is frozen in `v7`. v9 (W1b) appends
//! the cuts through the woods (one bit per tile) after the v8 body, whose
//! shape is unchanged; v8 saves find their cuts afresh. v10 (explore P1)
//! makes the world a grid of islands and appends where the home island
//! sits and the land the villagers know (one bit per tile) after the v9
//! body; older saves are one island, moved into the middle of the grid when
//! loaded (`SimState::move_into_grid`). v11 (overseer O1) appends the
//! overseer block (the Sprigs wallet, its ledger, and what later steps
//! place) and takes influence out of the player block, whose old shape is
//! frozen in `v10`; older saves turn influence into Sprigs one for one. v12
//! (earning by hand) appends the day's finds, its treasure, and what is
//! planted; older saves get their first finds when the world next moves. v13
//! (Sprigs S1) appends the buildings the player had a hand in; nothing before
//! it changed shape. v14 (Sprigs S2) says which side of a home its garden is
//! on, in the byte that said whether there is one, and can undo improvements.
//! v15 (Sprigs S3) appends people (who came by postcard, presents, and what
//! friends took on); older saves let go of the wishes nothing grants any more.
//! v16 (earning E1) says who is bringing home what they found; the finds block
//! before it, with its plantings, is frozen in `v15`, and what was planted is
//! paid out. v17 (Sprigs S4) appends gatherings: what is on, what was paid
//! for, and who is in good spirits. v18 (earning E2) appends the trader's
//! cart: where it is, its crates, and what is loaded. v19 (earning E3) appends
//! the visitors: who is in town, and who has been today. v20 (Sprigs S5)
//! appends what the town needs, and since when. v21 (field notes) appends the
//! book, what is circled in it, and what is about. v22 (shaping the land)
//! appends what is marked, the ground that stays clear, and the trees that
//! were planted. v23 (ponds and channels) appends what was dug and where the
//! earth lies. v24 (leveling) appends the height each tile marked for it is
//! to have, and the ground that was brought to another height. v27 (homes in
//! steps) appends the homes that grew further than a bigger one.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::build::Estate;
use crate::config::SimConfig;
use crate::finds::Finds;
use crate::gather::Gatherings;
use crate::homes::Fine;
use crate::land::Land;
use crate::level;
use crate::notes::Notes;
use crate::overseer::Overseer;
use crate::people::People;
use crate::player::PlayerState;
use crate::rng::SplitMix64;
use crate::sim::SimState;
use crate::terrain::{Resource, Terrain};
use crate::trade::Trade;
use crate::troubles::Troubles;
use crate::visitors::Visitors;
use crate::water::Digs;
use crate::world::{Layers, World, WorldError};
use v10::PlayerStateV10;
use v15::FindsV15;

mod v1;
mod v10;
mod v15;
pub(crate) mod v2;
pub(crate) mod v4;
pub(crate) mod v5;
pub(crate) mod v6;
pub(crate) mod v7;

pub const MAGIC: [u8; 4] = *b"TRRM";
pub const FORMAT_VERSION: u32 = 27;
const HEADER_LEN: usize = 4 + 4 + 8 + 4;

#[derive(Serialize)]
struct SaveRef<'a> {
    saved_at_unix: u64,
    sim: &'a SimState,
    player: &'a PlayerState,
    woods_cut: Vec<u8>,
    origin: (u32, u32),
    known: Vec<u8>,
    next_trip: u64,
    overseer: &'a Overseer,
    finds: &'a Finds,
    estate: &'a Estate,
    people: &'a People,
    gather: &'a Gatherings,
    trade: &'a Trade,
    visitors: &'a Visitors,
    troubles: &'a Troubles,
    notes: &'a Notes,
    land: &'a Land,
    digs: &'a Digs,
    heights: &'a BTreeMap<u32, u8>,
    leveled: &'a BTreeMap<u32, u8>,
    ways_built: bool,
    fine: &'a [Fine],
}

#[derive(Deserialize)]
struct SaveV2 {
    saved_at_unix: u64,
    sim: v2::SimStateV2,
}

#[derive(Deserialize)]
struct SaveV3 {
    saved_at_unix: u64,
    sim: v2::SimStateV2,
    player: PlayerStateV10,
}

#[derive(Deserialize)]
struct SaveV4 {
    saved_at_unix: u64,
    sim: v4::SimStateV4,
    player: PlayerStateV10,
}

#[derive(Deserialize)]
struct SaveV5 {
    saved_at_unix: u64,
    sim: v5::SimStateV5,
    player: PlayerStateV10,
}

#[derive(Deserialize)]
struct SaveV6 {
    saved_at_unix: u64,
    sim: v6::SimStateV6,
    player: PlayerStateV10,
}

#[derive(Deserialize)]
struct SaveV7 {
    saved_at_unix: u64,
    sim: v7::SimStateV7,
    player: PlayerStateV10,
}

#[derive(Deserialize)]
struct SaveV8 {
    saved_at_unix: u64,
    sim: SimState,
    player: PlayerStateV10,
}

#[derive(Deserialize)]
struct SaveV9 {
    saved_at_unix: u64,
    sim: SimState,
    player: PlayerStateV10,
    woods_cut: Vec<u8>,
}

#[derive(Deserialize)]
struct SaveV10 {
    saved_at_unix: u64,
    sim: SimState,
    player: PlayerStateV10,
    woods_cut: Vec<u8>,
    origin: (u32, u32),
    known: Vec<u8>,
    next_trip: u64,
}

#[derive(Deserialize)]
struct SaveV11 {
    saved_at_unix: u64,
    sim: SimState,
    player: PlayerState,
    woods_cut: Vec<u8>,
    origin: (u32, u32),
    known: Vec<u8>,
    next_trip: u64,
    overseer: Overseer,
}

/// v12 to v15 with `FindsV15`, v16 with `Finds`.
#[derive(Deserialize)]
struct SaveV12<F> {
    saved_at_unix: u64,
    sim: SimState,
    player: PlayerState,
    woods_cut: Vec<u8>,
    origin: (u32, u32),
    known: Vec<u8>,
    next_trip: u64,
    overseer: Overseer,
    finds: F,
}

#[derive(Deserialize)]
struct SaveV13<F> {
    before: SaveV12<F>,
    estate: Estate,
}

#[derive(Deserialize)]
struct SaveV15<F> {
    before: SaveV13<F>,
    people: People,
}

#[derive(Deserialize)]
struct SaveV17 {
    before: SaveV15<Finds>,
    gather: Gatherings,
}

#[derive(Deserialize)]
struct SaveV18 {
    before: SaveV17,
    trade: Trade,
}

#[derive(Deserialize)]
struct SaveV19 {
    before: SaveV18,
    visitors: Visitors,
}

#[derive(Deserialize)]
struct SaveV20 {
    before: SaveV19,
    troubles: Troubles,
}

#[derive(Deserialize)]
struct SaveV21 {
    before: SaveV20,
    notes: Notes,
}

#[derive(Deserialize)]
struct SaveV22 {
    before: SaveV21,
    land: Land,
}

#[derive(Deserialize)]
struct SaveV23 {
    before: SaveV22,
    digs: Digs,
}

#[derive(Deserialize)]
struct SaveV24 {
    before: SaveV23,
    heights: BTreeMap<u32, u8>,
    leveled: BTreeMap<u32, u8>,
}

#[derive(Deserialize)]
struct SaveV26 {
    before: SaveV24,
    ways_built: bool,
}

#[derive(Deserialize)]
struct SaveV27 {
    before: SaveV26,
    fine: Vec<Fine>,
}

#[derive(Debug)]
pub struct Loaded {
    pub sim: SimState,
    pub saved_at_unix: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("i/o: {0}")]
    Io(#[from] io::Error),
    #[error("not a Terrarium save (bad magic)")]
    BadMagic,
    #[error("file truncated")]
    Truncated,
    #[error("checksum mismatch (expected {expected:08x}, got {actual:08x})")]
    Checksum { expected: u32, actual: u32 },
    #[error("save format v{0} is newer than this game (v{FORMAT_VERSION})")]
    TooNew(u32),
    #[error("save format v{0} is no longer supported")]
    Unsupported(u32),
    #[error("decode: {0}")]
    Decode(#[from] postcard::Error),
    #[error(transparent)]
    Invalid(#[from] WorldError),
}

pub fn encode(sim: &SimState, saved_at_unix: u64) -> Result<Vec<u8>, SaveError> {
    let body = postcard::to_stdvec(&SaveRef {
        saved_at_unix,
        sim,
        player: &sim.player,
        woods_cut: sim.world.woods_cut(),
        origin: sim.world.origin(),
        known: sim.world.known_bits(),
        next_trip: sim.next_trip,
        overseer: &sim.overseer,
        finds: &sim.finds,
        estate: &sim.estate,
        people: &sim.people,
        gather: &sim.gather,
        trade: &sim.trade,
        visitors: &sim.visitors,
        troubles: &sim.troubles,
        notes: &sim.notes,
        land: &sim.land,
        digs: &sim.digs,
        heights: sim.land.heights(),
        leveled: sim.world.leveled(),
        ways_built: sim.world.ways_are_built(),
        fine: &sim.fine,
    })?;
    let mut out = Vec::with_capacity(HEADER_LEN + body.len());
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    out.extend_from_slice(&(body.len() as u64).to_le_bytes());
    out.extend_from_slice(&crc32fast::hash(&body).to_le_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

pub fn decode(bytes: &[u8], cfg: &SimConfig) -> Result<Loaded, SaveError> {
    decode_as(bytes, cfg, true)
}

/// Decode a save as it was written, without moving a one-island world into
/// the grid of islands or letting go of retired wishes. For tests that compare the two.
#[doc(hidden)]
pub fn decode_unmoved(bytes: &[u8], cfg: &SimConfig) -> Result<Loaded, SaveError> {
    decode_as(bytes, cfg, false)
}

fn decode_as(bytes: &[u8], cfg: &SimConfig, regions: bool) -> Result<Loaded, SaveError> {
    if bytes.len() < HEADER_LEN {
        return Err(if bytes.starts_with(&MAGIC) || bytes.len() < 4 {
            SaveError::Truncated
        } else {
            SaveError::BadMagic
        });
    }
    if bytes[0..4] != MAGIC {
        return Err(SaveError::BadMagic);
    }
    let le_u32 = |r: std::ops::Range<usize>| u32::from_le_bytes(bytes[r].try_into().unwrap());
    let version = le_u32(4..8);
    let body_len = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
    let expected = le_u32(16..20);
    let body = &bytes[HEADER_LEN..];
    if body.len() as u64 != body_len {
        return Err(SaveError::Truncated);
    }
    let actual = crc32fast::hash(body);
    if actual != expected {
        return Err(SaveError::Checksum { expected, actual });
    }
    decode_body(version, body, cfg, regions)
}

fn decode_body(
    version: u32,
    body: &[u8],
    cfg: &SimConfig,
    regions: bool,
) -> Result<Loaded, SaveError> {
    let by_hand = |f: FindsV15, o: &mut Overseer| f.into_current(o, cfg);
    let mut loaded = match version {
        1 => migrate_v1(postcard::from_bytes(body)?, cfg)?,
        2 => {
            let s: SaveV2 = postcard::from_bytes(body)?;
            Loaded {
                sim: SimState::from_v2(s.sim, cfg),
                saved_at_unix: s.saved_at_unix,
            }
        }
        3 => {
            let s: SaveV3 = postcard::from_bytes(body)?;
            let mut sim = SimState::from_v2(s.sim, cfg);
            (sim.player, sim.overseer) = s.player.into_current();
            Loaded {
                sim,
                saved_at_unix: s.saved_at_unix,
            }
        }
        4 => {
            let s: SaveV4 = postcard::from_bytes(body)?;
            let mut sim = SimState::from_v4(s.sim, cfg);
            (sim.player, sim.overseer) = s.player.into_current();
            Loaded {
                sim,
                saved_at_unix: s.saved_at_unix,
            }
        }
        5 => {
            let s: SaveV5 = postcard::from_bytes(body)?;
            let mut sim = SimState::from_v5(s.sim, cfg);
            (sim.player, sim.overseer) = s.player.into_current();
            Loaded {
                sim,
                saved_at_unix: s.saved_at_unix,
            }
        }
        6 => {
            let s: SaveV6 = postcard::from_bytes(body)?;
            let mut sim = SimState::from_v6(s.sim, cfg);
            (sim.player, sim.overseer) = s.player.into_current();
            Loaded {
                sim,
                saved_at_unix: s.saved_at_unix,
            }
        }
        7 => {
            let s: SaveV7 = postcard::from_bytes(body)?;
            let mut sim = SimState::from_v7(s.sim);
            (sim.player, sim.overseer) = s.player.into_current();
            Loaded {
                sim,
                saved_at_unix: s.saved_at_unix,
            }
        }
        8 => {
            let s: SaveV8 = postcard::from_bytes(body)?;
            let mut sim = s.sim;
            (sim.player, sim.overseer) = s.player.into_current();
            Loaded {
                sim,
                saved_at_unix: s.saved_at_unix,
            }
        }
        9 => {
            let s: SaveV9 = postcard::from_bytes(body)?;
            let mut sim = s.sim;
            (sim.player, sim.overseer) = s.player.into_current();
            sim.world.restore_woods_cut(&s.woods_cut);
            Loaded {
                sim,
                saved_at_unix: s.saved_at_unix,
            }
        }
        10 => {
            let s: SaveV10 = postcard::from_bytes(body)?;
            let mut sim = s.sim;
            (sim.player, sim.overseer) = s.player.into_current();
            sim.world.restore_woods_cut(&s.woods_cut);
            sim.world.restore_regions(s.origin, &s.known);
            sim.next_trip = s.next_trip;
            Loaded {
                sim,
                saved_at_unix: s.saved_at_unix,
            }
        }
        11 => {
            let s: SaveV11 = postcard::from_bytes(body)?;
            let mut sim = s.sim;
            sim.player = s.player;
            sim.overseer = s.overseer;
            sim.world.restore_woods_cut(&s.woods_cut);
            sim.world.restore_regions(s.origin, &s.known);
            sim.next_trip = s.next_trip;
            Loaded {
                sim,
                saved_at_unix: s.saved_at_unix,
            }
        }
        12 => postcard::from_bytes::<SaveV12<FindsV15>>(body)?.into_loaded(by_hand),
        // The same shape: a garden was yes or no, and no v13 game dug one.
        13 | 14 => postcard::from_bytes::<SaveV13<FindsV15>>(body)?.into_loaded(by_hand),
        15 => postcard::from_bytes::<SaveV15<FindsV15>>(body)?.into_loaded(by_hand),
        16 => postcard::from_bytes::<SaveV15<Finds>>(body)?.into_loaded(|f, _| f),
        17 => postcard::from_bytes::<SaveV17>(body)?.into_loaded(),
        18 => postcard::from_bytes::<SaveV18>(body)?.into_loaded(),
        19 => postcard::from_bytes::<SaveV19>(body)?.into_loaded(),
        20 => postcard::from_bytes::<SaveV20>(body)?.into_loaded(),
        21 => postcard::from_bytes::<SaveV21>(body)?.into_loaded(),
        22 => postcard::from_bytes::<SaveV22>(body)?.into_loaded(),
        23 => postcard::from_bytes::<SaveV23>(body)?.into_loaded(),
        // The same shape: up to v24 bridges came by themselves, and brooks
        // parted the land.
        24 | 25 => postcard::from_bytes::<SaveV24>(body)?.into_loaded(),
        26 => postcard::from_bytes::<SaveV26>(body)?.into_loaded(),
        27 => {
            let s: SaveV27 = postcard::from_bytes(body)?;
            let mut loaded = s.before.into_loaded();
            loaded.sim.fine = s.fine;
            loaded
        }
        v if v > FORMAT_VERSION => return Err(SaveError::TooNew(v)),
        v => return Err(SaveError::Unsupported(v)),
    };
    if version < 6 {
        loaded.sim.adopt_clock(loaded.saved_at_unix, cfg);
    }
    loaded.sim.validate()?;
    if version < 10 && regions {
        loaded.sim.move_into_grid(cfg)?;
    }
    if version < 25 && regions {
        loaded.sim.take_free_bridges(cfg);
    }
    loaded.sim.settle_placed(cfg);
    let sim = &mut loaded.sim;
    sim.estate.settle(&sim.buildings);
    sim.settle_homes(cfg);
    sim.people.settle(&sim.villagers);
    if version < 15 && regions {
        sim.neighbors.drop_retired();
    }
    // Up to v25 every ledge had a way up by itself.
    if version < 26 && regions {
        sim.take_free_slopes(cfg);
    }
    Ok(loaded)
}

impl<F> SaveV12<F> {
    /// `finds` makes today's finds of the ones in the file.
    fn into_loaded(self, finds: impl FnOnce(F, &mut Overseer) -> Finds) -> Loaded {
        let mut sim = self.sim;
        sim.player = self.player;
        sim.overseer = self.overseer;
        sim.finds = finds(self.finds, &mut sim.overseer);
        sim.world.restore_woods_cut(&self.woods_cut);
        sim.world.restore_regions(self.origin, &self.known);
        sim.next_trip = self.next_trip;
        Loaded {
            sim,
            saved_at_unix: self.saved_at_unix,
        }
    }
}

impl<F> SaveV13<F> {
    fn into_loaded(self, finds: impl FnOnce(F, &mut Overseer) -> Finds) -> Loaded {
        let mut loaded = self.before.into_loaded(finds);
        loaded.sim.estate = self.estate;
        loaded
    }
}

impl SaveV26 {
    fn into_loaded(self) -> Loaded {
        let mut loaded = self.before.into_loaded();
        loaded.sim.world.restore_ways(self.ways_built);
        loaded
    }
}

impl SaveV24 {
    fn into_loaded(self) -> Loaded {
        let mut loaded = self.before.into_loaded();
        let sim = &mut loaded.sim;
        level::restore(&mut sim.land, &mut sim.world, self.heights, self.leveled);
        loaded
    }
}

impl SaveV23 {
    fn into_loaded(self) -> Loaded {
        let mut loaded = self.before.into_loaded();
        loaded.sim.digs = self.digs;
        loaded.sim.digs.settle(&mut loaded.sim.world);
        loaded
    }
}

impl SaveV22 {
    fn into_loaded(self) -> Loaded {
        let mut loaded = self.before.into_loaded();
        loaded.sim.land = self.land;
        loaded.sim.land.settle(&mut loaded.sim.world);
        loaded
    }
}

impl SaveV21 {
    fn into_loaded(self) -> Loaded {
        let mut loaded = self.before.into_loaded();
        loaded.sim.notes = self.notes;
        loaded.sim.notes.settle(loaded.sim.world.len());
        loaded
    }
}

impl SaveV20 {
    fn into_loaded(self) -> Loaded {
        let mut loaded = self.before.into_loaded();
        loaded.sim.troubles = self.troubles;
        loaded
    }
}

impl SaveV19 {
    fn into_loaded(self) -> Loaded {
        let mut loaded = self.before.into_loaded();
        loaded.sim.visitors = self.visitors;
        loaded
    }
}

impl SaveV18 {
    fn into_loaded(self) -> Loaded {
        let mut loaded = self.before.into_loaded();
        loaded.sim.trade = self.trade;
        loaded
    }
}

impl SaveV17 {
    fn into_loaded(self) -> Loaded {
        let mut loaded = self.before.into_loaded(|f, _| f);
        loaded.sim.gather = self.gather;
        loaded
    }
}

impl<F> SaveV15<F> {
    fn into_loaded(self, finds: impl FnOnce(F, &mut Overseer) -> Finds) -> Loaded {
        let mut loaded = self.before.into_loaded(finds);
        loaded.sim.people = self.people;
        loaded
    }
}

/// v1 had terrain only. Fill resource amounts and wood from today's worldgen
/// settings, then place the camp and band from the seed, deterministically.
fn migrate_v1(s: v1::SaveV1, cfg: &SimConfig) -> Result<Loaded, SaveError> {
    let old = s.sim.world;
    let terrain: Vec<Terrain> = old.terrain.into_iter().map(Terrain::from).collect();
    let resource: Vec<Resource> = old.resource.into_iter().map(Resource::from).collect();
    let amount = resource
        .iter()
        .map(|&r| {
            cfg.worldgen
                .resources
                .iter()
                .find(|d| d.kind == r)
                .map_or(0, |d| d.amount)
        })
        .collect();
    let wood = terrain
        .iter()
        .map(|&t| {
            if t == Terrain::Forest {
                cfg.worldgen.forest_wood
            } else {
                0
            }
        })
        .collect();
    let world = World::new(
        old.width,
        old.height,
        Layers {
            elevation: old.elevation,
            moisture: old.moisture,
            terrain,
            resource,
            amount,
            wood,
        },
    )?;
    let sim = SimState::with_band(
        s.sim.seed,
        s.sim.tick,
        world,
        SplitMix64::new(s.sim.rng.state),
        cfg,
    );
    Ok(Loaded {
        sim,
        saved_at_unix: s.saved_at_unix,
    })
}

pub fn backup_path(main: &Path) -> PathBuf {
    with_suffix(main, ".bak")
}

fn tmp_path(main: &Path) -> PathBuf {
    with_suffix(main, ".tmp")
}

fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// Crash-safe write: write and fsync a temp file, rotate the current save to
/// `.bak`, then rename the temp file into place. A crash at any point leaves
/// either the old save, or the backup plus a complete temp file.
pub fn write(path: &Path, sim: &SimState, saved_at_unix: u64) -> Result<(), SaveError> {
    let bytes = encode(sim, saved_at_unix)?;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let tmp = tmp_path(path);
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
    }
    if path.exists() {
        fs::rename(path, backup_path(path))?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

fn read(path: &Path, cfg: &SimConfig) -> Result<Loaded, SaveError> {
    decode(&fs::read(path)?, cfg)
}

#[derive(Debug)]
pub enum LoadOutcome {
    NoSave,
    Loaded(Loaded),
    /// The main save was unreadable; it was moved to `set_aside` and the
    /// backup was loaded instead.
    RecoveredFromBackup {
        loaded: Loaded,
        main_error: SaveError,
        set_aside: Option<PathBuf>,
    },
    /// Neither file was usable. Unreadable files were moved aside (never
    /// deleted) so a fresh world cannot overwrite them.
    Unrecoverable {
        main_error: SaveError,
        backup_error: SaveError,
        set_aside: Option<PathBuf>,
    },
}

/// Load the save at `path`, falling back to its `.bak`.
///
/// Side effect: an unreadable main file is renamed to
/// `<path>.unreadable-<unix>`. Otherwise the next autosave would rotate it over
/// the good backup. A save from a newer game version is set aside the same way,
/// so this build never overwrites it.
pub fn load_with_recovery(path: &Path, now_unix: u64, cfg: &SimConfig) -> LoadOutcome {
    let backup = backup_path(path);
    let main_error = match read(path, cfg) {
        Ok(loaded) => return LoadOutcome::Loaded(loaded),
        Err(SaveError::Io(e)) if e.kind() == io::ErrorKind::NotFound && !backup.exists() => {
            return LoadOutcome::NoSave;
        }
        Err(e) => e,
    };

    let set_aside = path.exists().then(|| {
        let dest = with_suffix(path, &format!(".unreadable-{now_unix}"));
        fs::rename(path, &dest).ok().map(|_| dest)
    });
    let set_aside = set_aside.flatten();

    match read(&backup, cfg) {
        Ok(loaded) => LoadOutcome::RecoveredFromBackup {
            loaded,
            main_error,
            set_aside,
        },
        Err(backup_error) => {
            if backup.exists() {
                let dest = with_suffix(&backup, &format!(".unreadable-{now_unix}"));
                let _ = fs::rename(&backup, dest);
            }
            LoadOutcome::Unrecoverable {
                main_error,
                backup_error,
                set_aside,
            }
        }
    }
}
