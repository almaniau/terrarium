//! The chronicle: an automatic history of the settlement (SPEC 5.7).
//!
//! Entries are structured events, not text, so saves stay small and the
//! wording can change without touching save files. Names are copied into
//! each entry because the villager may be gone by the time it is read.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::camp::BuildingKind;
use crate::gather::Kind;
use crate::neighbors::RequestKind;
use crate::notes::Species;
use crate::regions::Side;
use crate::settlement::Tier;
use crate::villager::Good;

/// Entries kept; older ones are dropped first.
pub const CHRONICLE_CAP: u32 = 1_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    /// A new world's band made camp at this tile.
    Founded {
        camp: u32,
    },
    /// The record starts here (a save from before the chronicle existed).
    RecordsBegin,
    NewYear {
        year: u32,
    },
    Born {
        id: u32,
        name: String,
        parents: [String; 2],
    },
    Partnered {
        a: String,
        b: String,
    },
    Died {
        id: u32,
        name: String,
        age: u32,
    },
    /// Left after going hungry too long.
    Left {
        id: u32,
        name: String,
    },
    /// Arrived as a traveler.
    Arrived {
        id: u32,
        name: String,
    },
    // M4b. Appended so v4 chronicles still decode.
    /// The settlement rose to a new tier.
    TierReached {
        tier: Tier,
    },
    /// Villagers finished a building.
    Built {
        kind: BuildingKind,
    },
    /// The player renamed a villager.
    Renamed {
        id: u32,
        old: String,
        new: String,
    },
    /// The player renamed the settlement.
    SettlementRenamed {
        old: String,
        new: String,
    },
    // M5b. Appended so v6 chronicles still decode.
    /// Milestone birthday: reached `life.adult_age`.
    CameOfAge {
        id: u32,
        name: String,
    },
    /// Milestone birthday: reached `life.elder_age`.
    BecameElder {
        id: u32,
        name: String,
    },
    // M7. Appended so v7 chronicles still decode.
    /// An elder retired (in place of passing away in town).
    Retired {
        id: u32,
        name: String,
        age: u32,
    },
    /// The player answered a villager's request.
    Helped {
        id: u32,
        name: String,
        kind: RequestKind,
    },
    // Explore and fog, P2. Appended so v9 chronicles still decode.
    /// An explorer was the first to see a new island.
    Sighted {
        id: u32,
        name: String,
        side: Side,
    },
    // Sprigs S4. Appended so v16 chronicles still decode.
    /// Everybody was at something the player paid for.
    Gathered {
        kind: Kind,
        guests: u32,
    },
    // Earning E2. Appended so v17 chronicles still decode.
    /// The trader left with what the town had loaded, and paid for it.
    Traded {
        good: Good,
        count: u32,
        pays: u32,
    },
    // Field notes. Appended so v20 chronicles still decode.
    /// A villager drew an animal nobody had drawn yet.
    Drew {
        id: u32,
        name: String,
        species: Species,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub tick: u64,
    pub event: Event,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chronicle {
    cap: u32,
    entries: VecDeque<Entry>,
}

impl Default for Chronicle {
    fn default() -> Self {
        Self::with_cap(CHRONICLE_CAP)
    }
}

impl Chronicle {
    /// Move every tile an entry names (the world grew around its land).
    pub(crate) fn move_tiles(&mut self, f: impl Fn(u32) -> u32) {
        for e in &mut self.entries {
            if let Event::Founded { camp } = &mut e.event {
                *camp = f(*camp);
            }
        }
    }

    pub fn with_cap(cap: u32) -> Self {
        Self {
            cap: cap.max(1),
            entries: VecDeque::new(),
        }
    }

    pub fn push(&mut self, tick: u64, event: Event) {
        while self.entries.len() >= self.cap as usize {
            self.entries.pop_front();
        }
        self.entries.push_back(Entry { tick, event });
    }

    /// Oldest first.
    /// Stretch every entry's tick by `factor` (an old save moving onto a
    /// faster tick rate).
    pub(crate) fn rescale_ticks(&mut self, factor: u64) {
        for e in &mut self.entries {
            e.tick *= factor;
        }
    }

    pub fn entries(&self) -> impl DoubleEndedIterator<Item = &Entry> + ExactSizeIterator {
        self.entries.iter()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
