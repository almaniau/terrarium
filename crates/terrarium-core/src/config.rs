//! Tunable game data, loaded from the RON files in `data/` (embedded at
//! build time so the release stays a single executable).

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::ai::Action;
pub use crate::neighbors::NeighborsConfig;
use crate::player::{PowerKind, TOOLS};
use crate::terrain::{Resource, Terrain};
use crate::time::TimeConfig;
use crate::villager::{NeedKind, Trait};
use crate::world::CHUNK_SIZE;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NoiseLayer {
    /// Tiles per noise unit at the first octave. Larger = broader features.
    pub scale: f64,
    pub octaves: u32,
    pub persistence: f64,
    pub lacunarity: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RiverConfig {
    pub count: u32,
    pub min_source_elevation: u8,
    pub min_length: u32,
    pub max_length: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DepositConfig {
    pub kind: Resource,
    pub deposits: u32,
    pub radius: u32,
    pub density_pct: u32,
    /// Units per tile (berries regrow up to this).
    pub amount: u8,
    pub terrains: Vec<Terrain>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldGenConfig {
    pub width: u32,
    pub height: u32,
    pub elevation: NoiseLayer,
    pub moisture: NoiseLayer,
    pub island_falloff: f64,
    pub sea_level: u8,
    pub deep_water_band: u8,
    pub beach_band: u8,
    pub hill_level: u8,
    pub mountain_level: u8,
    pub forest_moisture: u8,
    /// Chops per forest tile before it clears to grass.
    pub forest_wood: u8,
    pub rivers: RiverConfig,
    pub resources: Vec<DepositConfig>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EcologyConfig {
    pub samples_per_tick: u32,
    pub forest_spread_ppm: u32,
    pub regrow_min_moisture: u8,
    pub berry_regrow_ppm: u32,
    /// Spring, summer, autumn, winter.
    pub berry_season_pct: [u32; 4],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NeedRates {
    pub food: u32,
    pub rest: u32,
    pub shelter: u32,
    pub social: u32,
}

impl NeedRates {
    pub fn get(&self, n: NeedKind) -> u32 {
        match n {
            NeedKind::Food => self.food,
            NeedKind::Rest => self.rest,
            NeedKind::Shelter => self.shelter,
            NeedKind::Social => self.social,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StockTargets {
    pub food_per_villager: u32,
    pub wood_reserve: u32,
    pub stone_reserve: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TraitDef {
    pub kind: Trait,
    pub action_pct: Vec<(Action, u32)>,
    pub decay_pct: Vec<(NeedKind, u32)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NameParts {
    pub starts: Vec<String>,
    pub middles: Vec<String>,
    pub ends: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VillagerConfig {
    pub band_size: u32,
    pub spawn_radius: u32,
    pub decide_every_ticks: u32,
    pub decay: NeedRates,
    pub winter_food_decay_pct: u32,
    pub winter_shelter_decay_pct: u32,
    pub sleep_restore_hut: u32,
    pub sleep_restore_ground: u32,
    pub home_shelter_restore: u32,
    pub sleeping_shelter_restore: u32,
    pub chat_restore: u32,
    pub nearby_social_restore: u32,
    pub nearby_radius: u32,
    pub food_per_item: u32,
    pub carry_capacity: u8,
    pub work_ticks_per_unit: u32,
    pub chat_ticks: u32,
    pub build_work_per_tick: u32,
    pub walk_speed: u32,
    pub weak_speed_pct: u32,
    pub search_radius: u32,
    pub path_requests_per_tick: u32,
    pub path_max_nodes: u32,
    pub path_cache_entries: u32,
    pub stock: StockTargets,
    pub action_pct: Vec<(Action, u32)>,
    pub traits: Vec<TraitDef>,
    pub names: NameParts,
}

impl VillagerConfig {
    /// Global percentage for `action` (100 if unlisted).
    pub fn action_pct(&self, action: Action) -> u32 {
        lookup_pct(&self.action_pct, action)
    }

    pub fn trait_def(&self, t: Trait) -> Option<&TraitDef> {
        self.traits.iter().find(|d| d.kind == t)
    }
}

/// Percentage for `key` in a small (key, pct) table; 100 if absent.
pub fn lookup_pct<K: PartialEq>(table: &[(K, u32)], key: K) -> u32 {
    table
        .iter()
        .find(|(k, _)| *k == key)
        .map_or(100, |&(_, p)| p)
}

/// What one building costs and holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BuildingCost {
    pub wood: u32,
    pub stone: u32,
    pub work_ticks: u32,
    /// Residents (huts only; 0 elsewhere).
    pub capacity: u32,
    /// Sprigs, when the player chooses it.
    pub price: u32,
}

/// What can be done to a home, in Sprigs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HomeConfig {
    pub bigger: u32,
    /// How many a bigger home sleeps.
    pub beds: u32,
    pub hearth: u32,
    pub garden: u32,
    /// Food a garden brings in per day at 100% season.
    pub garden_food: u8,
    /// A roof or a door in another color.
    pub paint: u32,
}

/// How farm fields grow (M4b).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CropConfig {
    /// Most food one field holds.
    pub max: u8,
    /// Food a field grows per day at 100% season.
    pub per_day: u8,
    /// Growth by season (spring, summer, autumn, winter), percent.
    pub season_pct: [u32; 4],
    /// Extra food per day for fields of a farm near a finished well.
    pub well_bonus: u8,
    /// Chebyshev tiles from a well to a farm's center.
    pub well_radius: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BuildingConfig {
    pub hut: BuildingCost,
    pub farm: BuildingCost,
    pub storehouse: BuildingCost,
    pub well: BuildingCost,
    /// Food the town keeps in reserve for each finished storehouse, on top of
    /// `food_per_villager`.
    pub store_food: u32,
    /// Sprigs it costs to move a finished building.
    pub move_price: u32,
    pub homes: HomeConfig,
    pub plan_every_ticks: u32,
    pub max_radius: u32,
    /// How far out it builds instead when the player's things are in the way.
    pub crowded_radius: u32,
    pub min_spacing: u32,
    /// One farm is wanted per this many villagers.
    pub villagers_per_farm: u32,
    /// One storehouse is wanted per this many villagers.
    pub villagers_per_storehouse: u32,
    /// One well is wanted per this many farms.
    pub farms_per_well: u32,
    /// A farm site needs at least this many of its 8 neighbors free for fields.
    pub farm_min_fields: u32,
    pub crops: CropConfig,
}

/// Requirements for one settlement tier: complete buildings only.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TierRequirement {
    pub population: u32,
    pub huts: u32,
    pub farms: u32,
    pub storehouses: u32,
    pub wells: u32,
}

/// Settlement names and tiers (`data/settlement.ron`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SettlementConfig {
    pub name_starts: Vec<String>,
    pub name_ends: Vec<String>,
    /// Hamlet, Village, Town, City, in that order.
    pub tiers: Vec<TierRequirement>,
}

impl SettlementConfig {
    fn validate(&self) -> Result<(), ConfigError> {
        let f = "settlement.ron";
        if self.name_starts.is_empty() || self.name_ends.is_empty() {
            return Err(invalid(f, "name_starts and name_ends need an entry"));
        }
        if self.tiers.len() != 4 {
            return Err(invalid(
                f,
                "need exactly 4 tiers: Hamlet, Village, Town, City",
            ));
        }
        let rising = self.tiers.windows(2).all(|p| {
            let (a, b) = (&p[0], &p[1]);
            a.population < b.population
                && a.huts <= b.huts
                && a.farms <= b.farms
                && a.storehouses <= b.storehouses
                && a.wells <= b.wells
        });
        if !rising {
            return Err(invalid(
                f,
                "each tier needs more villagers and at least the buildings of the one before",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("parse error in {file}: {source}")]
    Parse {
        file: &'static str,
        source: ron::error::SpannedError,
    },
    #[error("invalid {file}: {reason}")]
    Invalid { file: &'static str, reason: String },
}

const WORLDGEN_RON: &str = include_str!("../../../data/worldgen.ron");
const ECOLOGY_RON: &str = include_str!("../../../data/ecology.ron");
const TIME_RON: &str = include_str!("../../../data/time.ron");
const VILLAGERS_RON: &str = include_str!("../../../data/villagers.ron");
const BUILDINGS_RON: &str = include_str!("../../../data/buildings.ron");
const POWERS_RON: &str = include_str!("../../../data/powers.ron");
const LIFE_RON: &str = include_str!("../../../data/life.ron");
const SETTLEMENT_RON: &str = include_str!("../../../data/settlement.ron");
const AWAY_RON: &str = include_str!("../../../data/away.ron");
const NEIGHBORS_RON: &str = include_str!("../../../data/neighbors.ron");
const ECONOMY_RON: &str = include_str!("../../../data/economy.ron");
const EXPLORE_RON: &str = include_str!("../../../data/explore.ron");
const FINDS_RON: &str = include_str!("../../../data/finds.ron");
const CATALOG_RON: &str = include_str!("../../../data/catalog.ron");
const PEOPLE_RON: &str = include_str!("../../../data/people.ron");
const GATHERINGS_RON: &str = include_str!("../../../data/gatherings.ron");
const TRADE_RON: &str = include_str!("../../../data/trade.ron");
const LAND_RON: &str = include_str!("../../../data/land.ron");
const NOTES_RON: &str = include_str!("../../../data/notes.ron");
const TROUBLES_RON: &str = include_str!("../../../data/troubles.ron");
const VISITORS_RON: &str = include_str!("../../../data/visitors.ron");

impl WorldGenConfig {
    pub fn parse(src: &str) -> Result<Self, ConfigError> {
        let cfg: Self = ron::from_str(src).map_err(|source| ConfigError::Parse {
            file: "worldgen.ron",
            source,
        })?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn embedded() -> Result<Self, ConfigError> {
        Self::parse(WORLDGEN_RON)
    }

    fn validate(&self) -> Result<(), ConfigError> {
        let bad = |reason: String| {
            Err(ConfigError::Invalid {
                file: "worldgen.ron",
                reason,
            })
        };
        for (name, v) in [("width", self.width), ("height", self.height)] {
            if v == 0 || !v.is_multiple_of(CHUNK_SIZE) || v > 4096 {
                return bad(format!(
                    "{name} {v} must be a multiple of {CHUNK_SIZE} in 32..=4096"
                ));
            }
        }
        for (name, layer) in [("elevation", &self.elevation), ("moisture", &self.moisture)] {
            if layer.scale <= 0.0 || layer.octaves == 0 || layer.octaves > 12 {
                return bad(format!("{name}: scale must be > 0 and octaves in 1..=12"));
            }
        }
        if !(self.sea_level < self.hill_level && self.hill_level <= self.mountain_level) {
            return bad("expected sea_level < hill_level <= mountain_level".into());
        }
        if !(0.0..=1.0).contains(&self.island_falloff) {
            return bad("island_falloff must be in 0.0..=1.0".into());
        }
        if self.resources.iter().any(|d| d.density_pct > 100) {
            return bad("density_pct must be <= 100".into());
        }
        Ok(())
    }
}

fn parse_ron<T: DeserializeOwned>(src: &str, file: &'static str) -> Result<T, ConfigError> {
    ron::from_str(src).map_err(|source| ConfigError::Parse { file, source })
}

fn invalid(file: &'static str, reason: &str) -> ConfigError {
    ConfigError::Invalid {
        file,
        reason: reason.into(),
    }
}

impl EcologyConfig {
    pub fn embedded() -> Result<Self, ConfigError> {
        parse_ron(ECOLOGY_RON, "ecology.ron")
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PowerDef {
    pub kind: PowerKind,
    pub cost: u32,
    /// Slow ticks (12,000 = one day at any tick rate).
    pub cooldown_ticks: u32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct TerraformConfig {
    pub radius: u32,
    pub step: u8,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PowersConfig {
    pub powers: Vec<PowerDef>,
    pub terraform: TerraformConfig,
}

impl PowersConfig {
    fn def(&self, kind: PowerKind) -> &PowerDef {
        self.powers
            .iter()
            .find(|d| d.kind == kind)
            .expect("validated: every power still in use has a definition")
    }

    /// Sprigs the power costs.
    pub fn cost(&self, kind: PowerKind) -> u32 {
        self.def(kind).cost
    }

    pub fn cooldown_ticks(&self, kind: PowerKind) -> u32 {
        self.def(kind).cooldown_ticks
    }

    fn validate(&self) -> Result<(), ConfigError> {
        let f = "powers.ron";
        for k in TOOLS {
            if self.powers.iter().filter(|d| d.kind == k).count() != 1 {
                return Err(invalid(
                    f,
                    "every power still in use needs exactly one entry",
                ));
            }
        }
        if self.terraform.radius == 0 || self.terraform.step == 0 {
            return Err(invalid(f, "terraform radius and step must be > 0"));
        }
        Ok(())
    }
}

/// Births, partners, aging, and leaving (`data/life.ron`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct LifeConfig {
    pub enabled: bool,
    pub adult_age: u32,
    pub elder_age: u32,
    pub max_age: u32,
    pub elder_daily_ppm: u32,
    pub oldest_daily_ppm: u32,
    pub partner_chats: u32,
    pub affinity_slots: u32,
    pub birth_min_age: u32,
    pub birth_max_age: u32,
    pub birth_daily_ppm: u32,
    pub birth_cooldown_days: u32,
    pub birth_food_per_villager: u32,
    pub child_food_decay_pct: u32,
    pub leave_after_hungry_days: u32,
}

impl LifeConfig {
    fn validate(&self) -> Result<(), ConfigError> {
        let f = "life.ron";
        if !(self.adult_age <= self.birth_min_age
            && self.birth_min_age <= self.birth_max_age
            && self.birth_max_age < self.elder_age
            && self.elder_age < self.max_age)
        {
            return Err(invalid(
                f,
                "ages must satisfy adult <= birth_min <= birth_max < elder < max",
            ));
        }
        if self.elder_daily_ppm > self.oldest_daily_ppm || self.oldest_daily_ppm >= 1_000_000 {
            return Err(invalid(
                f,
                "need elder_daily_ppm <= oldest_daily_ppm < 1000000",
            ));
        }
        if self.birth_daily_ppm > 1_000_000 {
            return Err(invalid(f, "birth_daily_ppm must be <= 1000000"));
        }
        if self.partner_chats == 0 || self.affinity_slots == 0 || self.leave_after_hungry_days == 0
        {
            return Err(invalid(
                f,
                "partner_chats, affinity_slots, and leave_after_hungry_days must be > 0",
            ));
        }
        Ok(())
    }
}

/// Time away (M5b): how the world catches up when the player returns.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct AwayConfig {
    /// The most recent hours simulated in full (1 to 24).
    pub max_simulated_hours: u32,
    /// Cap on villagers x ticks simulated, so big towns simulate less.
    pub catch_up_villager_ticks: u64,
    /// Earlier days that pass as quiet days before the world rests.
    pub max_quiet_days: u32,
    /// Shortest absence that brings a letter.
    pub letter_after_minutes: u32,
    /// Letters kept in the mailbox.
    pub mailbox_cap: u32,
}

/// Everything the sim needs besides its own state.
#[derive(Clone, Debug, PartialEq)]
pub struct SimConfig {
    pub worldgen: WorldGenConfig,
    pub ecology: EcologyConfig,
    pub time: TimeConfig,
    pub villagers: VillagerConfig,
    pub buildings: BuildingConfig,
    pub powers: PowersConfig,
    pub life: LifeConfig,
    pub settlement: SettlementConfig,
    pub away: AwayConfig,
    pub neighbors: NeighborsConfig,
    pub explore: crate::explore::ExploreConfig,
    pub economy: crate::overseer::EconomyConfig,
    pub finds: crate::finds::FindsConfig,
    pub catalog: crate::catalog::CatalogConfig,
    pub people: crate::people::PeopleConfig,
    pub gatherings: crate::gather::GatherConfig,
    pub trade: crate::trade::TradeConfig,
    pub visitors: crate::visitors::VisitorsConfig,
    pub troubles: crate::troubles::TroublesConfig,
    pub notes: crate::notes::NotesConfig,
    pub land: crate::land::LandConfig,
}

impl SimConfig {
    pub fn embedded() -> Result<Self, ConfigError> {
        let cfg = Self {
            worldgen: WorldGenConfig::embedded()?,
            ecology: EcologyConfig::embedded()?,
            time: parse_ron(TIME_RON, "time.ron")?,
            villagers: parse_ron(VILLAGERS_RON, "villagers.ron")?,
            buildings: parse_ron(BUILDINGS_RON, "buildings.ron")?,
            powers: parse_ron(POWERS_RON, "powers.ron")?,
            life: parse_ron(LIFE_RON, "life.ron")?,
            settlement: parse_ron(SETTLEMENT_RON, "settlement.ron")?,
            away: parse_ron(AWAY_RON, "away.ron")?,
            neighbors: parse_ron(NEIGHBORS_RON, "neighbors.ron")?,
            explore: parse_ron(EXPLORE_RON, "explore.ron")?,
            economy: parse_ron(ECONOMY_RON, "economy.ron")?,
            finds: parse_ron(FINDS_RON, "finds.ron")?,
            catalog: parse_ron(CATALOG_RON, "catalog.ron")?,
            people: parse_ron(PEOPLE_RON, "people.ron")?,
            gatherings: parse_ron(GATHERINGS_RON, "gatherings.ron")?,
            trade: parse_ron(TRADE_RON, "trade.ron")?,
            visitors: parse_ron(VISITORS_RON, "visitors.ron")?,
            troubles: parse_ron(TROUBLES_RON, "troubles.ron")?,
            notes: parse_ron(NOTES_RON, "notes.ron")?,
            land: parse_ron(LAND_RON, "land.ron")?,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    /// The same settings on `TimeConfig::fast()`: twenty-minute days, for
    /// tests, tools, and anything that needs to cover many days quickly.
    pub fn with_fast_clock(mut self) -> Self {
        self.time = TimeConfig::fast();
        self
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        self.time
            .validate()
            .map_err(|why| invalid("time.ron", &why))?;
        let e = &self.explore;
        if e.sight == 0 || e.trip_tiles == 0 || e.town_per_trip == 0 || e.max_trips_per_day == 0 {
            return Err(invalid("explore.ron", "every value must be > 0"));
        }
        let v = &self.villagers;
        if v.band_size == 0
            || v.decide_every_ticks == 0
            || v.carry_capacity == 0
            || v.walk_speed == 0
            || v.work_ticks_per_unit == 0
            || v.path_requests_per_tick == 0
        {
            return Err(invalid(
                "villagers.ron",
                "band_size, decide_every_ticks, carry_capacity, walk_speed, \
                 work_ticks_per_unit, and path_requests_per_tick must be > 0",
            ));
        }
        if v.names.starts.is_empty() || v.names.middles.is_empty() || v.names.ends.is_empty() {
            return Err(invalid(
                "villagers.ron",
                "every name part list needs an entry",
            ));
        }
        if v.traits.len() < 3 {
            return Err(invalid("villagers.ron", "need at least 3 traits"));
        }
        let b = &self.buildings;
        if b.hut.capacity == 0 || b.plan_every_ticks == 0 {
            return Err(invalid(
                "buildings.ron",
                "hut capacity and plan_every_ticks must be > 0",
            ));
        }
        if [&b.hut, &b.farm, &b.storehouse, &b.well]
            .iter()
            .any(|c| c.work_ticks == 0)
        {
            return Err(invalid("buildings.ron", "every work_ticks must be > 0"));
        }
        if b.villagers_per_farm == 0
            || b.villagers_per_storehouse == 0
            || b.farms_per_well == 0
            || b.farm_min_fields > 12
            || b.crops.max == 0
        {
            return Err(invalid(
                "buildings.ron",
                "villagers_per_*, farms_per_well, and crops.max must be > 0; \
                 farm_min_fields must be <= 12",
            ));
        }
        if b.homes.beds < b.hut.capacity {
            return Err(invalid(
                "buildings.ron",
                "a bigger home must sleep at least as many as a hut",
            ));
        }
        self.neighbors
            .validate()
            .map_err(|why| invalid("neighbors.ron", &why))?;
        self.economy
            .validate()
            .map_err(|why| invalid("economy.ron", &why))?;
        self.finds
            .validate()
            .map_err(|why| invalid("finds.ron", &why))?;
        self.catalog
            .validate()
            .map_err(|why| invalid("catalog.ron", &why))?;
        self.people
            .validate(&self.catalog)
            .map_err(|why| invalid("people.ron", &why))?;
        self.gatherings
            .validate(&self.catalog)
            .map_err(|why| invalid("gatherings.ron", &why))?;
        self.trade
            .validate()
            .map_err(|why| invalid("trade.ron", &why))?;
        self.visitors
            .validate(&self.catalog)
            .map_err(|why| invalid("visitors.ron", &why))?;
        self.troubles
            .validate()
            .map_err(|why| invalid("troubles.ron", &why))?;
        self.notes
            .validate(&self.catalog)
            .map_err(|why| invalid("notes.ron", &why))?;
        self.land
            .validate()
            .map_err(|why| invalid("land.ron", &why))?;
        let a = &self.away;
        if !(1..=24).contains(&a.max_simulated_hours)
            || a.catch_up_villager_ticks == 0
            || a.mailbox_cap == 0
        {
            return Err(invalid(
                "away.ron",
                "max_simulated_hours must be 1 to 24; catch_up_villager_ticks and \
                 mailbox_cap must be > 0",
            ));
        }
        self.powers.validate()?;
        self.life.validate()?;
        self.settlement.validate()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_data_files_parse_and_validate() {
        let cfg = SimConfig::embedded().expect("embedded data must be valid");
        assert_eq!(cfg.worldgen.width % CHUNK_SIZE, 0);
    }

    #[test]
    fn settlement_tiers_must_rise() {
        let mut s = SimConfig::embedded().unwrap().settlement;
        assert!(s.validate().is_ok());
        s.tiers.swap(0, 1);
        assert!(s.validate().is_err());
        s.tiers.swap(0, 1);
        s.tiers.pop();
        assert!(s.validate().is_err(), "needs all four tiers");
    }

    #[test]
    fn rejects_non_chunk_multiple_width() {
        let src = WORLDGEN_RON.replace("width: 256", "width: 250");
        assert!(matches!(
            WorldGenConfig::parse(&src),
            Err(ConfigError::Invalid { .. })
        ));
    }
}
