//! People: who would like to move in, what they like, and what friends do.
//!
//! Each day brings a few postcards. Who is on them comes from the seed and
//! the day alone, on a random stream of their own, so looking at them never
//! changes village life. Whoever is invited is exactly who the card showed:
//! a personality, a face, and likes belong to a *soul*, which is a villager's
//! own id unless they came by postcard.

use serde::{Deserialize, Serialize};

use crate::away::LetterBody;
use crate::catalog::CatalogConfig;
use crate::chronicle::Event;
use crate::config::SimConfig;
use crate::finds::{FindKind, KINDS, Worth};
use crate::neighbors::{self, Personality, RequestKind, personality};
use crate::overseer::Source;
use crate::place::Refusal;
use crate::player;
use crate::rng::SplitMix64;
use crate::sim::SimState;
use crate::villager::{Trait, Villager};

const CARD_SALT: u64 = 0xCA4D_0000_0000_000E;
const LIKES_SALT: u64 = 0x11CE_5000_0000_000F;
const LANDS_SALT: u64 = 0x1A4D_0000_0000_0010;
const GIVES_SALT: u64 = 0x61FE_0000_0000_0011;
/// Souls on postcards have this bit, and ids never get that high.
const FROM_AFAR: u32 = 1 << 31;

/// A present. Append only: what was given is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Gift {
    Flowers,
    Cake,
    Book,
    Kite,
    Tools,
    Scarf,
}

pub const GIFTS: [Gift; 6] = [
    Gift::Flowers,
    Gift::Cake,
    Gift::Book,
    Gift::Kite,
    Gift::Tools,
    Gift::Scarf,
];

/// What a good friend takes on for good. Append only: saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Job {
    /// The fields of one farm.
    Waters,
    /// Makes the food go further.
    Cooks,
}

const JOBS: [Job; 2] = [Job::Waters, Job::Cooks];

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Present {
    pub gift: Gift,
    pub price: u32,
    pub points: u32,
}

/// `data/people.ron`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PeopleConfig {
    pub postcards: u8,
    pub invite: u32,
    /// How near and how far from the camp newcomers land.
    pub lands: (u32, u32),
    pub presents: Vec<Present>,
    pub liked_pct: u32,
    pub tells_hearts: u32,
    pub quick_hearts: u32,
    pub quick_pct: u32,
    pub gives_hearts: u32,
    pub gives_daily_ppm: u32,
    pub helps_hearts: u32,
    pub cooks: u32,
    pub trees: Vec<String>,
    pub benches: Vec<String>,
}

impl PeopleConfig {
    /// The entry for `gift` (`validate` makes sure there is one).
    pub fn present(&self, gift: Gift) -> &Present {
        let mut all = self.presents.iter();
        all.find(|p| p.gift == gift)
            .expect("validated: every present is listed")
    }

    pub(crate) fn validate(&self, catalog: &CatalogConfig) -> Result<(), String> {
        if !(1..=8).contains(&self.postcards) || self.invite == 0 {
            return Err("need 1 to 8 postcards and an invite price".into());
        }
        if self.lands.0 == 0 || self.lands.1 < self.lands.0 {
            return Err("lands needs 0 < near <= far".into());
        }
        for g in GIFTS {
            if self.presents.iter().filter(|p| p.gift == g).count() != 1 {
                return Err(format!("{g:?} must be listed exactly once"));
            }
        }
        let odd = |p: &Present| p.price == 0 || p.points == 0;
        if self.presents.iter().any(odd) {
            return Err("presents need a price and points".into());
        }
        if self.liked_pct <= 100 || self.quick_pct < 100 {
            return Err("liked_pct must be > 100 and quick_pct >= 100".into());
        }
        let known = |k: &String| catalog.things.iter().any(|t| t.key == *k);
        for list in [&self.trees, &self.benches] {
            if list.is_empty() || !list.iter().all(known) {
                return Err("trees and benches name things in the catalog".into());
            }
        }
        Ok(())
    }

    /// The wish that setting down `item` could grant.
    pub(crate) fn wish_for(&self, item: u16, catalog: &CatalogConfig) -> Option<RequestKind> {
        let key = &catalog.thing(item)?.key;
        if self.trees.contains(key) {
            Some(RequestKind::Tree)
        } else if self.benches.contains(key) {
            Some(RequestKind::Bench)
        } else {
            None
        }
    }
}

/// Somebody who would like to move in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Postcard {
    /// Which of the day's cards it is.
    pub slot: u8,
    pub soul: u32,
    pub name: String,
    pub who: Personality,
    pub traits: Vec<Trait>,
    pub likes: [Gift; 2],
}

/// What there is to remember about one villager.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Folk {
    id: u32,
    /// Whose face, ways, and likes they have, if they came by postcard.
    soul: Option<u32>,
    /// Presents they were given, each once.
    given: Vec<Gift>,
    /// The game day of the last one.
    last: Option<i64>,
    job: Option<Job>,
}

/// Newcomers, presents, and helpers (its own block in saves from v15).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct People {
    /// Sorted by id. Nobody is listed without a reason.
    folks: Vec<Folk>,
    /// The game day somebody was last invited, and which cards were used.
    used: (i64, Vec<u8>),
}

impl People {
    fn of(&self, id: u32) -> Option<&Folk> {
        let at = self.folks.binary_search_by_key(&id, |f| f.id).ok()?;
        Some(&self.folks[at])
    }

    fn of_mut(&mut self, id: u32) -> &mut Folk {
        let at = self.folks.binary_search_by_key(&id, |f| f.id);
        let i = at.unwrap_or_else(|i| {
            let new = Folk {
                id,
                soul: None,
                given: Vec::new(),
                last: None,
                job: None,
            };
            self.folks.insert(i, new);
            i
        });
        &mut self.folks[i]
    }

    pub(crate) fn forget(&mut self, id: u32) {
        self.folks.retain(|f| f.id != id);
    }

    /// Forget those who are not there (after loading).
    pub(crate) fn settle(&mut self, villagers: &[Villager]) {
        self.folks
            .retain(|f| villagers.iter().any(|v| v.id == f.id));
        self.folks.sort_by_key(|f| f.id);
        self.folks.dedup_by_key(|f| f.id);
    }

    pub(crate) fn on(&self, job: Job) -> u32 {
        let of = |f: &&Folk| f.job == Some(job);
        self.folks.iter().filter(of).count() as u32
    }
}

/// The two presents `soul` likes, for life.
pub fn likes(seed: u64, soul: u32) -> [Gift; 2] {
    let mut rng = SplitMix64::new(seed ^ LIKES_SALT ^ (u64::from(soul) << 32));
    let n = GIFTS.len() as u32;
    let a = rng.below(n);
    let b = (a + 1 + rng.below(n - 1)) % n;
    [GIFTS[a as usize], GIFTS[b as usize]]
}

impl SimState {
    /// Whose face, ways, and likes villager `id` has.
    pub fn soul(&self, id: u32) -> u32 {
        self.people.of(id).and_then(|f| f.soul).unwrap_or(id)
    }

    pub fn likes(&self, id: u32) -> [Gift; 2] {
        likes(self.seed, self.soul(id))
    }

    /// Those of villager `id`'s likes the player knows: all of a friend's or
    /// a newcomer's, and any that was given to them.
    pub fn known_likes(&self, id: u32, cfg: &SimConfig) -> Vec<Gift> {
        let folk = self.people.of(id);
        let told = self.hearts(id, cfg) >= cfg.people.tells_hearts
            || folk.is_some_and(|f| f.soul.is_some());
        let given = |g: &Gift| folk.is_some_and(|f| f.given.contains(g));
        let likes = self.likes(id).into_iter();
        likes.filter(|g| told || given(g)).collect()
    }

    pub fn job(&self, id: u32) -> Option<Job> {
        self.people.of(id)?.job
    }

    /// Villager `id` takes on `job` for good.
    pub fn take_on(&mut self, id: u32, job: Job) {
        self.people.of_mut(id).job = Some(job);
    }

    /// Beds in finished homes that nobody sleeps in or is about to.
    pub fn free_beds(&self) -> u32 {
        let homes = self.buildings.iter().filter(|b| b.complete());
        let beds = homes.map(|b| b.capacity.saturating_sub(b.residents.len() as u32));
        let homeless = self.villagers.iter().filter(|v| v.home.is_none()).count();
        beds.sum::<u32>().saturating_sub(homeless as u32)
    }

    /// The card in `slot` on `day`, and the stream that goes on to make its
    /// sender.
    fn card_stream(&self, day: i64, slot: u8) -> SplitMix64 {
        SplitMix64::new(self.seed ^ CARD_SALT ^ ((day as u64) << 16) ^ (u64::from(slot) << 8))
    }

    /// Who is on a card: never like the one before it.
    fn soul_on(&self, rng: &mut SplitMix64, before: Option<Personality>) -> u32 {
        loop {
            let soul = FROM_AFAR | rng.below(FROM_AFAR);
            if Some(personality(self.seed, soul)) != before {
                return soul;
            }
        }
    }

    /// Card `slot` of today, and its sender as they would arrive on `tile`.
    fn sender(&self, slot: u8, id: u32, tile: u32, cfg: &SimConfig) -> (u32, Villager) {
        let day = self.calendar(cfg).day;
        let mut before = None;
        let mut found = None;
        for s in 0..=slot {
            let mut rng = self.card_stream(day, s);
            let soul = self.soul_on(&mut rng, before);
            before = Some(personality(self.seed, soul));
            found = Some((soul, rng));
        }
        let (soul, mut rng) = found.expect("there is always a first card");
        let w = self.world.width();
        let v = Villager::spawn(id, tile, self.tick, w, &mut rng, &cfg.villagers);
        (soul, v)
    }

    /// Today's cards that nobody was invited from yet.
    pub fn postcards(&self, cfg: &SimConfig) -> Vec<Postcard> {
        let slots = (0..cfg.people.postcards).filter(|&s| self.card_there(s, cfg));
        let card = |slot| {
            let (soul, v) = self.sender(slot, 0, 0, cfg);
            Postcard {
                slot,
                soul,
                who: personality(self.seed, soul),
                likes: likes(self.seed, soul),
                name: v.name,
                traits: v.traits,
            }
        };
        slots.map(card).collect()
    }

    fn card_there(&self, slot: u8, cfg: &SimConfig) -> bool {
        let (day, used) = &self.people.used;
        let gone = *day == self.calendar(cfg).day && used.contains(&slot);
        slot < cfg.people.postcards && !gone
    }

    /// Whether whoever is on card `slot` could be invited now.
    pub fn can_invite(&self, slot: u8, cfg: &SimConfig) -> Result<(), Refusal> {
        if !self.card_there(slot, cfg) {
            return Err(Refusal::NotForSale);
        }
        if self.villagers.len() as u32 >= self.town_cap(cfg) {
            return Err(Refusal::TownFull);
        }
        if self.free_beds() == 0 {
            return Err(Refusal::NoBed);
        }
        if self.overseer.sprigs() < cfg.people.invite {
            return Err(Refusal::NotEnoughSprigs);
        }
        Ok(())
    }

    /// Invite whoever is on card `slot`: they land on a shore, or come by land
    /// where none is in reach, and walk to the town. Returns their id; takes
    /// nothing if refused.
    pub fn invite(&mut self, slot: u8, cfg: &SimConfig) -> Result<u32, Refusal> {
        self.can_invite(slot, cfg)?;
        self.ensure_runtime(cfg);
        self.sync_structures();
        let day = self.calendar(cfg).day;
        let mut rng = SplitMix64::new(self.card_stream(day, slot).state() ^ LANDS_SALT);
        let pf = self.rt.pf.as_mut().expect("runtime initialized");
        let (world, fire) = (&self.world, self.camp.tile);
        let site = player::landing_site(world, fire, cfg.people.lands, &mut rng, pf, cfg);
        // Up on a ledge there is no shore to come from: they come by land.
        let by_land =
            |rng: &mut SplitMix64| self.way_in_by_land(cfg.people.lands, rng.below(1 << 20));
        let site = site.or_else(|| by_land(&mut rng));
        let site = site.ok_or(Refusal::NoShore)?;
        self.overseer.spend(cfg.people.invite);
        let id = self.next_villager_id;
        self.next_villager_id += 1;
        let (soul, v) = self.sender(slot, id, site, cfg);
        let name = v.name.clone();
        self.villagers.push(v);
        self.people.of_mut(id).soul = Some(soul);
        if self.people.used.0 != day {
            self.people.used = (day, Vec::new());
        }
        self.people.used.1.push(slot);
        self.overseer.tally.travelers += 1;
        self.chronicle.push(self.tick, Event::Arrived { id, name });
        neighbors::grant(self, |r| r.kind == RequestKind::Neighbor, cfg);
        Ok(id)
    }

    /// Whether villager `id` can be given something now, Sprigs aside.
    pub fn can_give(&self, id: u32, cfg: &SimConfig) -> Result<(), Refusal> {
        if self.villager(id).is_none() {
            return Err(Refusal::NotForSale);
        }
        let last = self.people.of(id).and_then(|f| f.last);
        if last == Some(self.calendar(cfg).day) {
            return Err(Refusal::Today);
        }
        Ok(())
    }

    /// Give villager `id` a present. Returns whether they like it; takes
    /// nothing if refused.
    pub fn give(&mut self, id: u32, gift: Gift, cfg: &SimConfig) -> Result<bool, Refusal> {
        self.can_give(id, cfg)?;
        let p = cfg.people.present(gift);
        if !self.overseer.spend(p.price) {
            return Err(Refusal::NotEnoughSprigs);
        }
        let liked = self.likes(id).contains(&gift);
        let pct = if liked { cfg.people.liked_pct } else { 100 };
        self.neighbors
            .add_points(id, p.points * pct / 100, &cfg.neighbors);
        let day = self.calendar(cfg).day;
        let folk = self.people.of_mut(id);
        folk.last = Some(day);
        if !folk.given.contains(&gift) {
            folk.given.push(gift);
        }
        Ok(liked)
    }
}

/// A new game day: the best of friends take something on, and good friends
/// may give something back (not on quiet days, when nobody writes).
pub(crate) fn new_day(s: &mut SimState, cfg: &SimConfig, day: i64, quiet: bool) {
    let p = &cfg.people;
    let friends = |s: &SimState, hearts: u32| -> Vec<u32> {
        let all = s.villagers.iter().filter(|v| !v.is_child(s.tick, cfg));
        let ids = all.map(|v| v.id);
        ids.filter(|&id| s.hearts(id, cfg) >= hearts).collect()
    };
    for id in friends(s, p.helps_hearts) {
        if s.job(id).is_some() {
            continue;
        }
        let job = JOBS.into_iter().min_by_key(|&j| (s.people.on(j), j));
        let job = job.expect("there is always something to do");
        s.take_on(id, job);
        let name = s.villager(id).map(|v| v.name.clone()).unwrap_or_default();
        neighbors::deliver(s, LetterBody::Job { id, name, job }, cfg);
    }
    if quiet {
        return;
    }
    for id in friends(s, p.gives_hearts) {
        let salt = GIVES_SALT ^ (u64::from(id) << 32) ^ day as u64;
        let mut rng = SplitMix64::new(s.seed ^ salt);
        if !rng.chance_ppm(p.gives_daily_ppm) {
            continue;
        }
        let (find, sprigs) = something(&mut rng, cfg);
        s.overseer
            .pay(Source::Friends, sprigs, sprigs, &cfg.economy);
        let name = s.villager(id).map(|v| v.name.clone()).unwrap_or_default();
        let body = LetterBody::Present {
            id,
            name,
            find,
            sprigs,
        };
        neighbors::deliver(s, body, cfg);
    }
}

/// Something a friend picked up, and what it is worth.
fn something(rng: &mut SplitMix64, cfg: &SimConfig) -> (FindKind, u32) {
    let f = &cfg.finds;
    let roll = rng.below(100);
    let (worth, pays) = if roll < f.rare_pct {
        (Worth::Rare, f.rare)
    } else if roll < f.rare_pct + f.nice_pct {
        (Worth::Nice, f.nice)
    } else {
        (Worth::Common, f.common)
    };
    let of = KINDS.into_iter().filter(|&k| f.def(k).worth == worth);
    let of: Vec<FindKind> = of.collect();
    (of[rng.below(of.len() as u32) as usize], pays)
}
