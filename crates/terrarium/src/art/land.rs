//! What shaping the land looks like: the ribbon around a tree that may go,
//! the flag on a rock, a sapling tied to its stake, and what stands on the
//! shelf to ask for each.

use terrarium_core::land::Job;
use terrarium_core::time::Season;

use super::acts::Prop;
use super::canvas::{Canvas, Rgb, hex};
use super::kit::{self, O, Species, Stage, tree_seed};
use super::props;
use super::scenery;

const RIBBON: [Rgb; 2] = [hex(0xd8463f), hex(0xa32f38)];
pub const PEG: [Rgb; 2] = [hex(0xe0b888), hex(0x9a6e4a)];
pub const EARTH: [Rgb; 3] = [hex(0xa97850), hex(0x8a5d3e), hex(0x6b4632)];
const STEEL: [Rgb; 2] = [hex(0xd6dde4), hex(0x8c98a6)];

/// A picture, and the point of it that is where the thing meets the ground.
pub type Footed = (Canvas, (i32, i32));

pub fn tree(species: Species, look: usize, season: Season, stage: Stage) -> Footed {
    let a = kit::bake_tree(species, season, stage, tree_seed(species, look));
    let mut c = a.trunk;
    c.draw(&a.canopy, 0, 0);
    (c, a.foot)
}

/// A ribbon to go around a trunk: this one, please.
pub fn ribbon() -> Footed {
    let mut c = Canvas::new(10, 7);
    c.rect(0, 0, 9, 3, RIBBON[0]);
    c.rect(0, 2, 9, 1, RIBBON[1]);
    c.rect(7, 3, 2, 4, RIBBON[0]);
    c.rect(9, 3, 1, 3, RIBBON[1]);
    (c, (4, 9))
}

/// A ribbon on a peg, stuck in front of a rock.
pub fn flag() -> Footed {
    let mut c = Canvas::new(8, 10);
    c.rect(0, 0, 3, 10, O);
    c.rect(1, 1, 1, 8, PEG[0]);
    c.rect(2, 1, 5, 3, RIBBON[0]);
    c.rect(2, 3, 5, 1, RIBBON[1]);
    // The two tails of it.
    c.rect(7, 1, 1, 1, RIBBON[0]);
    c.rect(7, 3, 1, 1, RIBBON[1]);
    (c, (1, 9))
}

/// The stake a sapling is tied to, by the sapling's foot.
pub fn stake() -> Footed {
    let mut c = Canvas::new(6, 14);
    c.rect(4, 0, 2, 14, PEG[1]);
    c.rect(4, 0, 1, 14, PEG[0]);
    c.rect(0, 6, 5, 1, RIBBON[0]);
    (c, (0, 13))
}

/// A sapling tied to its stake.
pub fn sapling(species: Species, look: usize, season: Season) -> Footed {
    let (mut c, foot) = tree(species, look, season, Stage::Sapling);
    let (s, at) = stake();
    c.draw(&s, foot.0 - at.0, foot.1 - at.1);
    (c, foot)
}

/// A spade standing in the earth, or in somebody's hands.
pub fn spade() -> Canvas {
    let mut c = Canvas::new(7, 18);
    c.rect(1, 0, 5, 2, PEG[1]);
    c.rect(3, 1, 1, 10, PEG[0]);
    c.rect(4, 1, 1, 10, PEG[1]);
    c.rect(1, 10, 6, 6, O);
    c.rect(2, 11, 4, 5, STEEL[0]);
    c.rect(5, 11, 1, 5, STEEL[1]);
    c.rect(2, 16, 4, 1, STEEL[1]);
    c
}

/// An axe in a stump, a rock, and a sapling: what the town can be asked for,
/// as it stands on the shelf.
pub fn model(job: Job, season: Season) -> Canvas {
    match job {
        Job::Fell => {
            let (stump, _) = tree(Species::Oak, 0, season, Stage::Stump);
            let mut c = Canvas::new(20, 18);
            c.draw(&stump.crop(8, 38, 18, 9), 0, 9);
            let art = props::embedded();
            let axe = &art.frames(Prop::Axe)[0].grid;
            axe.draw(&mut c, 6, 11 - axe.h(), &|ch| art.color(ch));
            c.scaled(2)
        }
        Job::Clear => scenery::boulder(0, false, season, None, true).scaled(2),
        Job::Plant => {
            let (c, _) = sapling(Species::Birch, 1, season);
            c.crop(6, 24, 22, 23).scaled(2)
        }
    }
}

/// All of it: a rock, a sapling, and a spade.
pub fn all(season: Season) -> Canvas {
    let (tree, _) = tree(Species::Pine, 0, season, Stage::Sapling);
    let rock = scenery::boulder(scenery::BIG, false, season, None, false);
    let mut c = Canvas::new(36, 23);
    c.draw(&tree.crop(6, 24, 20, 23), 0, 0);
    c.draw(&rock, 26 - rock.w / 2, 22 - rock.h);
    c.draw(&spade(), 14, 5);
    c.scaled(2)
}
