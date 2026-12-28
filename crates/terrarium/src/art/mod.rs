//! Hand-placed art (the "pocket diorama" style). Everything draws into a CPU
//! [`canvas::Canvas`], so the art is unit-testable and can be exported to PNG
//! without a window. Sprites are hand-authored pixel grids in `data/art/`.

pub mod acts;
pub mod anim;
pub mod assets;
pub mod atlas;
pub mod book;
pub mod buildings;
pub mod canvas;
pub mod cart;
pub mod cart_sample;
pub mod clear_sample;
pub mod critter_sample;
pub mod critters;
pub mod decor;
pub mod decor_sample;
pub mod falls_sample;
pub mod fixes_sample;
pub mod gather;
pub mod gather_sample;
pub mod heights_sample;
pub mod homes;
pub mod kit;
pub mod land;
pub mod land_sample;
pub mod level_sample;
pub mod light;
mod light_sample;
pub mod need_sample;
pub mod notes;
pub mod notes2_sample;
pub mod notes_sample;
pub mod preview;
pub mod props;
pub mod scenery;
pub mod sheet;
pub mod sprigs_sample;
pub mod sprite;
pub mod trouble;
pub mod turf;
pub mod turf_sample;
pub mod ui_kit;
pub mod ui_sample;
pub mod visit_sample;
pub mod visitor;
pub mod water_sample;
pub mod world_sample;
