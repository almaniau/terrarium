//! What the shop sells, and when (`data/catalog.ron`).

use serde::Deserialize;

use crate::config::SimConfig;
use crate::overseer::Placed;
use crate::rng::SplitMix64;
use crate::sim::SimState;
use crate::time::Season;

const SPECIALS_SALT: u64 = 0x5403_0000_0000_000D;

/// When a thing is for sale. Anything bought once stays for sale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Sale {
    Always,
    /// On some days.
    Special,
    Season(Season),
    /// Built by the town, one after another, for what you pay towards it.
    Project,
    /// Over water, paid for in the same way: any of them, any number of
    /// times, one after another.
    Bridge,
    /// Up a ledge, and otherwise the same.
    Stairs,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Thing {
    /// Saved with what is placed: never changes, never used again.
    pub id: u16,
    /// Names its picture.
    pub key: String,
    pub name: String,
    pub price: u32,
    /// Tiles wide and deep, before turning.
    pub size: (u32, u32),
    /// How many ways R turns it.
    pub turns: u8,
    /// Lies on the ground: villagers walk over it.
    #[serde(default)]
    pub flat: bool,
    /// The most tiles of water a bridge goes over. `size` is what one tile of
    /// it takes: one long and two abreast.
    #[serde(default)]
    pub span: u32,
    /// The most levels a flight of stairs goes up. `size` is all of it when it
    /// goes down to the south: its top, and its foot below that.
    #[serde(default)]
    pub climbs: u32,
    pub sale: Sale,
}

impl Thing {
    /// Tiles wide and deep when turned: a quarter turn swaps them.
    pub fn size(&self, turn: u8) -> (u32, u32) {
        let (w, d) = self.size;
        if turn % 2 == 1 { (d, w) } else { (w, d) }
    }

    /// Its site is free, and it is paid for bit by bit.
    pub fn in_parts(&self) -> bool {
        self.sale == Sale::Project || self.is_way()
    }

    /// A bridge or stairs: once it is paid for, it can be walked over.
    pub fn is_way(&self) -> bool {
        matches!(self.sale, Sale::Bridge | Sale::Stairs)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct CatalogConfig {
    pub specials: u32,
    pub most: u32,
    pub most_near: u32,
    pub undo: u32,
    pub pocket: u32,
    pub things: Vec<Thing>,
}

impl CatalogConfig {
    pub fn validate(&self) -> Result<(), String> {
        for (i, t) in self.things.iter().enumerate() {
            let name = &t.key;
            if t.id == 0 || t.price == 0 || t.turns == 0 {
                return Err(format!("{name}: id, price, and turns must be > 0"));
            }
            if t.key.trim().is_empty() || t.name.trim().is_empty() {
                return Err(format!("thing {} needs a key and a name", t.id));
            }
            if !(1..=3).contains(&t.size.0) || !(1..=2).contains(&t.size.1) {
                return Err(format!("{name} must be 1 to 3 tiles wide and 1 or 2 deep"));
            }
            let bridge = t.sale == Sale::Bridge;
            if bridge != (t.span > 0) || bridge && (!t.flat || t.size != (1, 2) || t.turns != 2) {
                return Err(format!(
                    "{name}: a bridge, and nothing else, has a span, lies flat, is two abreast, and turns two ways"
                ));
            }
            let stairs = t.sale == Sale::Stairs;
            if stairs != (t.climbs > 0) || stairs && (!t.flat || t.size != (1, 2) || t.turns != 4) {
                return Err(format!(
                    "{name}: a flight of stairs, and nothing else, climbs, lies flat, is one tile wide, and turns four ways"
                ));
            }
            let before = &self.things[..i];
            if before.iter().any(|o| o.id == t.id || o.key == t.key) {
                return Err(format!("{name}: its id or key is used twice"));
            }
        }
        let of = |s: Sale| self.things.iter().filter(|t| t.sale == s).count();
        if of(Sale::Always) == 0 {
            return Err("something must always be for sale".into());
        }
        // Fewer, and two days running would offer the same things.
        if self.specials == 0 || of(Sale::Special) < 2 * self.specials as usize {
            return Err("need at least twice as many specials as a day offers".into());
        }
        if self.most == 0 || self.most_near == 0 || self.undo == 0 {
            return Err("most, most_near, and undo must be > 0".into());
        }
        Ok(())
    }

    /// What is still to be paid for a placed project or way; 0 for all
    /// else.
    pub fn missing(&self, p: &Placed) -> u32 {
        let part = self.thing(p.item).filter(|t| t.in_parts());
        part.map_or(0, |t| t.price.saturating_sub(p.paid))
    }

    pub fn thing(&self, id: u16) -> Option<&Thing> {
        self.things.iter().find(|t| t.id == id)
    }
}

impl SimState {
    /// Today's specials. Their order is fixed for a world, and each day takes
    /// the next few, so every one comes back within a few days.
    pub fn specials(&self, cfg: &SimConfig) -> Vec<u16> {
        let special = |t: &&Thing| t.sale == Sale::Special;
        let things = cfg.catalog.things.iter().filter(special);
        let mut order: Vec<u16> = things.map(|t| t.id).collect();
        // A stream of its own, so looking into the shop changes nothing else.
        let mut rng = SplitMix64::new(self.seed ^ SPECIALS_SALT);
        for i in (1..order.len()).rev() {
            order.swap(i, rng.below(i as u32 + 1) as usize);
        }
        let (n, a_day) = (order.len() as i64, i64::from(cfg.catalog.specials));
        let first = (self.calendar(cfg).day * a_day).rem_euclid(n.max(1));
        (0..a_day.min(n))
            .map(|k| order[((first + k) % n) as usize])
            .collect()
    }

    /// The project the town is building, or the one it could build next.
    pub fn next_project(&self, cfg: &SimConfig) -> Option<u16> {
        if let Some(p) = self.under_way(cfg) {
            return Some(p.item);
        }
        let stands = |t: &&Thing| self.overseer.placed.iter().any(|p| p.item == t.id);
        let mut projects = cfg
            .catalog
            .things
            .iter()
            .filter(|t| t.sale == Sale::Project);
        projects.find(|t| !stands(t)).map(|t| t.id)
    }

    /// The project that still needs paying for.
    pub fn under_way(&self, cfg: &SimConfig) -> Option<&Placed> {
        self.half_paid(Sale::Project, cfg)
    }

    /// The bridge that still needs paying for.
    pub fn bridge_under_way(&self, cfg: &SimConfig) -> Option<&Placed> {
        self.half_paid(Sale::Bridge, cfg)
    }

    /// The flight of stairs that still needs paying for.
    pub fn stairs_under_way(&self, cfg: &SimConfig) -> Option<&Placed> {
        self.half_paid(Sale::Stairs, cfg)
    }

    pub(crate) fn half_paid(&self, sale: Sale, cfg: &SimConfig) -> Option<&Placed> {
        let of = |p: &&Placed| cfg.catalog.thing(p.item).is_some_and(|t| t.sale == sale);
        let mut placed = self.overseer.placed.iter().filter(of);
        placed.find(|p| cfg.catalog.missing(p) > 0)
    }

    /// For sale now: always, today, this season, or because you have bought
    /// it before.
    pub fn for_sale(&self, id: u16, cfg: &SimConfig) -> bool {
        let Some(thing) = cfg.catalog.thing(id) else {
            return false;
        };
        if thing.sale == Sale::Project {
            return self.under_way(cfg).is_none() && self.next_project(cfg) == Some(id);
        }
        if thing.sale == Sale::Bridge {
            return self.bridge_under_way(cfg).is_none();
        }
        if thing.sale == Sale::Stairs {
            return self.stairs_under_way(cfg).is_none();
        }
        self.overseer.owned.contains(&id)
            || match thing.sale {
                Sale::Always => true,
                Sale::Special => self.specials(cfg).contains(&id),
                Sale::Season(season) => self.calendar(cfg).season == season,
                Sale::Project | Sale::Bridge | Sale::Stairs => false,
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> CatalogConfig {
        SimConfig::embedded().unwrap().catalog
    }

    #[test]
    fn the_shop_sells_what_was_planned() {
        let c = catalog();
        assert!(c.validate().is_ok());
        let of = |f: fn(&Sale) -> bool| c.things.iter().filter(|t| f(&t.sale)).count();
        assert_eq!(of(|s| *s == Sale::Always), 15);
        assert_eq!(of(|s| *s == Sale::Special), 8);
        assert_eq!(of(|s| matches!(s, Sale::Season(_))), 4);
        assert_eq!(of(|s| *s == Sale::Project), 4);
        assert_eq!(of(|s| *s == Sale::Bridge), 5);
        assert_eq!(of(|s| *s == Sale::Stairs), 5);
        for season in [
            Season::Spring,
            Season::Summer,
            Season::Autumn,
            Season::Winter,
        ] {
            let here = c.things.iter().filter(|t| t.sale == Sale::Season(season));
            assert_eq!(here.count(), 1, "{season:?}");
        }
    }

    #[test]
    fn a_quarter_turn_swaps_width_and_depth() {
        let c = catalog();
        let bench = c.things.iter().find(|t| t.key == "bench").unwrap();
        assert_eq!((bench.size(0), bench.size(1)), ((2, 1), (1, 2)));
    }

    fn last(c: &mut CatalogConfig, sale: Sale) -> &mut Thing {
        let mut of = c.things.iter_mut().filter(|t| t.sale == sale);
        of.next_back().unwrap()
    }

    #[test]
    fn a_broken_catalog_is_refused() {
        for spoil in [
            (|c| c.things[1].id = c.things[0].id) as fn(&mut CatalogConfig),
            |c| c.things[1].key = c.things[0].key.clone(),
            |c| c.things[0].id = 0,
            |c| c.things[0].price = 0,
            |c| c.things[0].turns = 0,
            |c| c.things[0].name = " ".into(),
            |c| c.things[0].size = (4, 1),
            |c| c.things.retain(|t| t.sale != Sale::Always),
            |c| c.things[0].span = 3,
            |c| last(c, Sale::Bridge).span = 0,
            |c| last(c, Sale::Bridge).flat = false,
            |c| last(c, Sale::Stairs).climbs = 0,
            |c| last(c, Sale::Stairs).flat = false,
            |c| last(c, Sale::Stairs).turns = 2,
            |c| c.things[0].climbs = 1,
            |c| c.specials = 5,
            |c| c.most = 0,
            |c| c.undo = 0,
        ] {
            let mut c = catalog();
            spoil(&mut c);
            assert!(c.validate().is_err());
        }
    }
}
