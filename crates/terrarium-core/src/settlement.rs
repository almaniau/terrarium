//! The settlement (M4b): its name, its tier, and what happens once a day as
//! it grows. Crops ripen, finished buildings take effect, and tiers rise.

use serde::{Deserialize, Serialize};

use crate::camp::{self, Building, BuildingKind};
use crate::chronicle::Event;
use crate::config::{CropConfig, SettlementConfig, SimConfig};
use crate::people::Job;
use crate::rng::SplitMix64;
use crate::sim::SimState;
use crate::terrain::Terrain;
use crate::time::Season;
use crate::troubles::share;

/// Separate stream for the name, so naming never shifts other random draws.
const NAME_SALT: u64 = 0x5E77_1E00_0000_0003;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Tier {
    Camp,
    Hamlet,
    Village,
    Town,
    City,
}

impl Tier {
    pub const ALL: [Tier; 5] = [
        Tier::Camp,
        Tier::Hamlet,
        Tier::Village,
        Tier::Town,
        Tier::City,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Tier::Camp => "Camp",
            Tier::Hamlet => "Hamlet",
            Tier::Village => "Village",
            Tier::Town => "Town",
            Tier::City => "City",
        }
    }

    pub fn next(self) -> Option<Tier> {
        Self::ALL.get(self as usize + 1).copied()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settlement {
    pub name: String,
    pub tier: Tier,
}

impl Settlement {
    /// A new settlement. The name depends only on the world seed, so a
    /// migrated save gets the name a new world with that seed would.
    pub fn founded(seed: u64, cfg: &SettlementConfig) -> Self {
        let mut rng = SplitMix64::new(seed ^ NAME_SALT);
        Self {
            name: make_name(cfg, &mut rng),
            tier: Tier::Camp,
        }
    }
}

/// Longest name the player may give, in characters.
pub const NAME_MAX_CHARS: usize = 24;

/// Why a name was refused. Refused names change nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameError {
    Empty,
    TooLong,
    BadChar,
    NoSuchVillager,
}

impl NameError {
    pub fn message(self) -> &'static str {
        match self {
            NameError::Empty => "A name needs at least one letter",
            NameError::TooLong => "That name is too long",
            NameError::BadChar => "Names cannot hold tabs or line breaks",
            NameError::NoSuchVillager => "That villager is gone",
        }
    }
}

/// A player-given name, trimmed. Up to `NAME_MAX_CHARS` characters, with no
/// control characters.
pub fn clean_name(raw: &str) -> Result<String, NameError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    if name.chars().any(char::is_control) {
        return Err(NameError::BadChar);
    }
    if name.chars().count() > NAME_MAX_CHARS {
        return Err(NameError::TooLong);
    }
    Ok(name.to_string())
}

pub fn make_name(cfg: &SettlementConfig, rng: &mut SplitMix64) -> String {
    let mut pick = |v: &[String]| v[rng.below(v.len() as u32) as usize].clone();
    let mut name = pick(&cfg.name_starts);
    name.push_str(&pick(&cfg.name_ends));
    name
}

/// The highest tier whose requirements (and every lower tier's) are met.
/// Only finished buildings count.
pub fn evaluate_tier(population: u32, buildings: &[Building], cfg: &SettlementConfig) -> Tier {
    let n = |k: BuildingKind| {
        buildings
            .iter()
            .filter(|b| b.kind == k && b.complete())
            .count() as u32
    };
    let (huts, farms, stores, wells) = (
        n(BuildingKind::Hut),
        n(BuildingKind::Farm),
        n(BuildingKind::Storehouse),
        n(BuildingKind::Well),
    );
    let mut tier = Tier::Camp;
    for (req, &t) in cfg.tiers.iter().zip(&Tier::ALL[1..]) {
        let met = population >= req.population
            && huts >= req.huts
            && farms >= req.farms
            && stores >= req.storehouses
            && wells >= req.wells;
        if !met {
            break;
        }
        tier = t;
    }
    tier
}

/// Food one field grows in a day. Nothing grows in a 0% season, well or not.
pub fn crop_growth(season: Season, watered: bool, c: &CropConfig) -> u8 {
    let base = u32::from(c.per_day) * c.season_pct[season as usize] / 100;
    if base == 0 {
        return 0;
    }
    let g = base + if watered { u32::from(c.well_bonus) } else { 0 };
    g.min(u32::from(u8::MAX)) as u8
}

/// Once a day, after births and deaths: crops grow, then the tier may rise
/// one step.
pub(crate) fn new_day(s: &mut SimState, cfg: &SimConfig, season: Season) {
    grow_crops(s, cfg, season);
    let homes = &cfg.buildings.homes;
    let pct = cfg.buildings.crops.season_pct[season as usize];
    s.pick_gardens(u32::from(homes.garden_food) * pct / 100);
    s.camp.food += s.people.on(Job::Cooks) * cfg.people.cooks;
    let target = evaluate_tier(s.villagers.len() as u32, &s.buildings, &cfg.settlement);
    if target > s.settlement.tier
        && let Some(next) = s.settlement.tier.next()
    {
        s.settlement.tier = next;
        s.chronicle.push(s.tick, Event::TierReached { tier: next });
    }
}

fn grow_crops(s: &mut SimState, cfg: &SimConfig, season: Season) {
    let c = &cfg.buildings.crops;
    let w = s.world.width();
    let done = |k: BuildingKind| -> Vec<u32> {
        s.buildings
            .iter()
            .filter(|b| b.kind == k && b.complete())
            .map(|b| b.tile)
            .collect()
    };
    let wells = done(BuildingKind::Well);
    let near = |farm: u32| {
        wells
            .iter()
            .any(|&t| camp::chebyshev(w, t, farm) <= c.well_radius)
    };
    let farms = done(BuildingKind::Farm).into_iter();
    let mut farms: Vec<(bool, u32)> = farms.map(|f| (near(f), f)).collect();
    // Friends who water fields take one farm each, dry ones first.
    farms.sort_by_key(|f| f.0);
    let mut hands = s.people.on(Job::Waters);
    let dry_week = s.dry_week();
    let day = s.calendar(cfg).day;
    for (watered, farm) in farms {
        let mut g = crop_growth(season, watered, c);
        if g == 0 {
            continue;
        }
        if hands > 0 {
            hands -= 1;
            g = g.saturating_add(c.well_bonus);
        } else if dry_week && !watered {
            g = share(g.into(), cfg.troubles.dry_pct, day) as u8;
        }
        for t in camp::around(&s.world, BuildingKind::Farm, farm) {
            if s.world.terrain_at(t as usize) == Terrain::Farmland {
                s.world.grow_crop(t as usize, g, c.max);
            }
        }
    }
}

impl SimState {
    /// Till the open ground around a farm. Returns the new fields.
    pub(crate) fn till(&mut self, kind: BuildingKind, tile: u32) -> Vec<u32> {
        let mut fields = camp::around(&self.world, kind, tile);
        fields.retain(|&t| {
            let on = |b: &camp::Building| camp::covers(&self.world, b.kind, b.tile, t);
            let occupied = t == self.camp.tile || self.buildings.iter().any(on);
            !occupied && camp::fieldable(&self.world, t)
        });
        for &t in &fields {
            self.world.sow(t as usize);
        }
        fields
    }
}

/// A building was just finished: farms till their fields, and the chronicle
/// records it.
pub(crate) fn on_built(s: &mut SimState, id: u32) {
    let Some(b) = s.buildings.iter().find(|b| b.id == id) else {
        return;
    };
    let (kind, tile) = (b.kind, b.tile);
    if kind == BuildingKind::Farm {
        s.till(kind, tile);
    }
    s.overseer.tally.built += 1;
    s.chronicle.push(s.tick, Event::Built { kind });
}
