use serde::{Deserialize, Serialize};

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Terrain {
    DeepWater,
    #[default]
    ShallowWater,
    River,
    Sand,
    Grass,
    Forest,
    Hills,
    Mountain,
    /// Tilled fields around a farm (M4b). Appended so older saves decode.
    Farmland,
}

impl Terrain {
    pub fn is_water(self) -> bool {
        matches!(
            self,
            Terrain::DeepWater | Terrain::ShallowWater | Terrain::River
        )
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Resource {
    #[default]
    None,
    Berries,
    Stone,
    Clay,
    CopperOre,
    IronOre,
    /// Grows on Farmland and is harvested as food (M4b).
    Crop,
}
