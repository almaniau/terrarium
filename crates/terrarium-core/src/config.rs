//! Tunable game data, loaded from the RON files in `data/` (embedded at
//! build time so the release stays a single executable).

use serde::{Deserialize, Serialize};

use crate::terrain::{Resource, Terrain};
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
    pub rivers: RiverConfig,
    pub resources: Vec<DepositConfig>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EcologyConfig {
    pub samples_per_tick: u32,
    pub forest_spread_ppm: u32,
    pub regrow_min_moisture: u8,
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

impl EcologyConfig {
    pub fn parse(src: &str) -> Result<Self, ConfigError> {
        ron::from_str(src).map_err(|source| ConfigError::Parse {
            file: "ecology.ron",
            source,
        })
    }

    pub fn embedded() -> Result<Self, ConfigError> {
        Self::parse(ECOLOGY_RON)
    }
}

/// Everything the sim needs besides its own state.
#[derive(Clone, Debug, PartialEq)]
pub struct SimConfig {
    pub worldgen: WorldGenConfig,
    pub ecology: EcologyConfig,
}

impl SimConfig {
    pub fn embedded() -> Result<Self, ConfigError> {
        Ok(Self {
            worldgen: WorldGenConfig::embedded()?,
            ecology: EcologyConfig::embedded()?,
        })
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
    fn rejects_non_chunk_multiple_width() {
        let src = WORLDGEN_RON.replace("width: 256", "width: 250");
        assert!(matches!(
            WorldGenConfig::parse(&src),
            Err(ConfigError::Invalid { .. })
        ));
    }
}
