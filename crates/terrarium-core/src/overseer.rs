//! The overseer: the unseen caretaker's wallet and what it buys.
//!
//! Sprigs are the town's one currency. The village earns them by living:
//! what happens in a game day is counted as it happens (`DayTally`) and paid
//! when the day turns (`Overseer::turn_day`). Powers are paid from the same
//! wallet. Amounts live in `data/economy.ron`.
//!
//! The whole block is saved from format v11, the parts that later steps fill
//! in (the catalog you own, placed items, the undo journal, and Charm)
//! included, so those steps need no new format.

use serde::{Deserialize, Serialize};

use crate::homes::Upgrade;
use crate::terrain::{Resource, Terrain};

/// Income and the wallet (`data/economy.ron`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct EconomyConfig {
    /// What the currency is called.
    pub name: String,
    /// A new world's wallet.
    pub start: u32,
    /// The most a wallet holds.
    pub cap: u32,
    /// A day, for the village itself...
    pub village: u32,
    /// ...and for each villager.
    pub per_villager: u32,
    /// Food from the fields that pays one.
    pub crops_per_sprig: u32,
    /// For each building finished.
    pub building: u32,
    /// Wood and stone in a bundle...
    pub bundle: u32,
    /// ...and what each whole bundle stored in a day pays.
    pub bundle_pays: u32,
    /// For each newcomer who was invited.
    pub traveler: u32,
    /// For each wish granted.
    pub favor: u32,
}

impl EconomyConfig {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("the currency needs a name".into());
        }
        if self.cap == 0 || self.start > self.cap {
            return Err("need cap > 0 and start <= cap".into());
        }
        if self.crops_per_sprig == 0 || self.bundle == 0 {
            return Err("crops_per_sprig and bundle must be > 0".into());
        }
        Ok(())
    }
}

/// Where Sprigs come from. Append only: pages of the ledger are saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    Village,
    Harvests,
    Crafts,
    Visitors,
    /// The morning gift, until v16. Old pages keep it.
    Gift,
    Finds,
    /// Sprigs planted by hand, until v16.
    Plantings,
    Favors,
    Friends,
    /// What the trader's cart paid for.
    Trade,
    /// What people who came over for the day left.
    Guests,
}

/// Every source, in the order the ledger lists them.
pub const SOURCES: [Source; 11] = [
    Source::Village,
    Source::Harvests,
    Source::Crafts,
    Source::Visitors,
    Source::Gift,
    Source::Finds,
    Source::Plantings,
    Source::Favors,
    Source::Friends,
    Source::Trade,
    Source::Guests,
];

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Village => "The village",
            Source::Harvests => "Harvests",
            Source::Crafts => "Building and stores",
            Source::Visitors => "Newcomers",
            Source::Gift => "Morning gift",
            Source::Finds => "Finds and treasure",
            Source::Plantings => "Plantings",
            Source::Favors => "Favors",
            Source::Friends => "From friends",
            Source::Trade => "The trader",
            Source::Guests => "Visitors",
        }
    }

    /// Pays nothing any more; it is only on old pages.
    pub fn retired(self) -> bool {
        matches!(self, Source::Gift | Source::Plantings)
    }
}

/// One day's page: what each source earned (nothing is listed as zero).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger(Vec<(Source, u32)>);

impl Ledger {
    pub fn amount(&self, source: Source) -> u32 {
        self.0
            .iter()
            .find(|&&(s, _)| s == source)
            .map_or(0, |&(_, n)| n)
    }

    pub fn total(&self) -> u32 {
        self.0.iter().fold(0, |sum, &(_, n)| sum.saturating_add(n))
    }

    fn add(&mut self, source: Source, n: u32) {
        if n == 0 {
            return;
        }
        match self.0.iter_mut().find(|(s, _)| *s == source) {
            Some((_, have)) => *have = have.saturating_add(n),
            None => self.0.push((source, n)),
        }
    }
}

/// What the village has done since the day turned, still to be paid.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DayTally {
    /// Food brought in from the fields.
    pub(crate) crops: u32,
    /// Wood and stone villagers put in the store.
    pub(crate) goods: u32,
    /// Buildings finished.
    pub(crate) built: u32,
    /// Newcomers who were invited.
    pub(crate) travelers: u32,
}

/// An item standing in the world (filled in from O3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    pub id: u32,
    /// The catalog's stable item number.
    pub item: u16,
    pub tile: u32,
    /// Quarter turns clockwise, 0 to 3.
    pub turn: u8,
    /// What it cost, so taking it away pays exactly that back.
    pub paid: u32,
}

/// Everything about a tile that shaping land or planting can change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LandBefore {
    pub tile: u32,
    pub elevation: u8,
    pub terrain: Terrain,
    pub resource: Resource,
    pub amount: u8,
    pub wood: u8,
}

/// One edit that can be undone, with what it takes to undo it (filled in
/// from O3). Append only: the journal is saved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Edit {
    Placed {
        id: u32,
    },
    /// Where it stood before.
    Moved {
        id: u32,
        tile: u32,
        turn: u8,
    },
    Removed(Placed),
    /// What the land was like, and what changing it cost.
    Land {
        paid: u32,
        was: Vec<LandBefore>,
    },
    /// A building the player chose.
    Built {
        id: u32,
    },
    /// A building, and where it stood before.
    Shifted {
        id: u32,
        tile: u32,
    },
    /// Something done to a home, or the color it had before.
    Improved {
        id: u32,
        paid: u32,
        was: Upgrade,
    },
    /// Sprigs saved up for the next step of a home.
    Saved {
        id: u32,
        paid: u32,
    },
}

/// How charming the town is (filled in from O4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Charm {
    pub score: u32,
    pub level: u32,
}

/// `Default` (an empty wallet) is only the placeholder serde puts in
/// `SimState` while decoding; the save loader always replaces it. Use
/// `Overseer::new`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Overseer {
    wallet: u32,
    /// Still to be paid when the day turns.
    pub(crate) tally: DayTally,
    /// Paid already today (finds brought home, favors, and presents).
    paid_today: Ledger,
    last_payday: Ledger,
    /// The game day the last payday opened. None until the world first
    /// moves, so a clock set on a new world is not a day gone by.
    day: Option<i64>,
    /// Catalog items the player has bought before.
    pub owned: Vec<u16>,
    pub placed: Vec<Placed>,
    pub next_placed_id: u32,
    /// Oldest first.
    pub journal: Vec<Edit>,
    pub charm: Charm,
}

impl Overseer {
    pub fn new(cfg: &EconomyConfig) -> Self {
        Self::with_wallet(cfg.start)
    }

    pub(crate) fn with_wallet(sprigs: u32) -> Self {
        Self {
            wallet: sprigs,
            ..Self::default()
        }
    }

    /// What is in the wallet.
    pub fn sprigs(&self) -> u32 {
        self.wallet
    }

    /// Put Sprigs in the wallet (up to its cap), outside the ledger. For
    /// tests and tools; the village's own earnings are paid by `turn_day`.
    pub fn grant(&mut self, sprigs: u32, cfg: &EconomyConfig) {
        self.wallet = self.wallet.saturating_add(sprigs).min(cfg.cap);
    }

    /// Pay `cost`, or change nothing and return false.
    pub(crate) fn spend(&mut self, cost: u32) -> bool {
        match self.wallet.checked_sub(cost) {
            Some(left) => {
                self.wallet = left;
                true
            }
            None => false,
        }
    }

    /// Pay `sprigs` at once. Today's page lists `earned` of them: the rest
    /// is the player's own money coming back.
    pub(crate) fn pay(&mut self, from: Source, sprigs: u32, earned: u32, cfg: &EconomyConfig) {
        self.grant(sprigs, cfg);
        self.paid_today.add(from, earned);
    }

    /// What the day will pay when it turns, as it stands.
    fn due(&self, villagers: u32, cfg: &EconomyConfig) -> Ledger {
        let t = &self.tally;
        let mut l = Ledger::default();
        l.add(Source::Village, cfg.village + cfg.per_villager * villagers);
        l.add(Source::Harvests, t.crops / cfg.crops_per_sprig);
        l.add(
            Source::Crafts,
            t.built * cfg.building + t.goods / cfg.bundle * cfg.bundle_pays,
        );
        l.add(Source::Visitors, t.travelers * cfg.traveler);
        l
    }

    /// Today's page so far, what is paid and what is still to be together.
    pub fn today(&self, villagers: u32, cfg: &EconomyConfig) -> Ledger {
        let mut page = self.due(villagers, cfg);
        for &(source, n) in &self.paid_today.0 {
            page.add(source, n);
        }
        page
    }

    /// The page of the last day that was paid.
    pub fn last_payday(&self) -> &Ledger {
        &self.last_payday
    }

    /// Pay the day when `day` is later than the last one paid, and open a new
    /// page. A day that turned while the world rested is paid when the world
    /// moves again, once however long the rest; a clock moved back and forth
    /// pays nothing. `before` is the game day just before this tick.
    pub(crate) fn turn_day(&mut self, before: i64, day: i64, villagers: u32, cfg: &EconomyConfig) {
        if day <= *self.day.get_or_insert(before) {
            return;
        }
        self.day = Some(day);
        let page = self.today(villagers, cfg);
        self.grant(self.due(villagers, cfg).total(), cfg);
        self.last_payday = page;
        self.paid_today = Ledger::default();
        self.tally = DayTally::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SimConfig;

    fn economy() -> EconomyConfig {
        SimConfig::embedded().unwrap().economy
    }

    #[test]
    fn a_day_pays_each_source_by_its_rule() {
        let cfg = economy();
        let mut o = Overseer::new(&cfg);
        o.tally = DayTally {
            crops: 4 * 7 + 3,
            goods: 10 * 4 + 9,
            built: 2,
            travelers: 1,
        };
        let page = o.today(12, &cfg);
        assert_eq!(page.amount(Source::Village), 60 + 4 * 12);
        assert_eq!(page.amount(Source::Harvests), 7);
        assert_eq!(page.amount(Source::Crafts), 2 * 25 + 4 * 5);
        assert_eq!(page.amount(Source::Visitors), 15);
        assert_eq!(page.amount(Source::Gift), 0);
        assert_eq!(page.total(), 108 + 7 + 70 + 15);
    }

    #[test]
    fn spending_never_overdraws() {
        let cfg = economy();
        let mut o = Overseer::new(&cfg);
        assert!(!o.spend(cfg.start + 1));
        assert_eq!(o.sprigs(), cfg.start);
        assert!(o.spend(cfg.start));
        assert_eq!(o.sprigs(), 0);
    }

    #[test]
    fn every_source_is_listed_once_by_name() {
        let mut names: Vec<&str> = SOURCES.iter().map(|s| s.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), SOURCES.len());
    }

    #[test]
    fn broken_numbers_are_refused() {
        assert!(economy().validate().is_ok());
        for spoil in [
            (|c| c.name = " ".into()) as fn(&mut EconomyConfig),
            |c| c.cap = 0,
            |c| c.start = c.cap + 1,
            |c| c.crops_per_sprig = 0,
            |c| c.bundle = 0,
        ] {
            let mut c = economy();
            spoil(&mut c);
            assert!(c.validate().is_err());
        }
    }
}
