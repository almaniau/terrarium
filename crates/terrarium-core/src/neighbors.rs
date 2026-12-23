//! Neighbors (SPEC 5.3, M7): one cozy town of at most `town_cap` villagers,
//! each with a personality, a friendship with the player counted in hearts,
//! a line of chatter each day, and now and then a wish the player can grant.
//! Granted wishes bring a thank-you letter; good friends
//! write notes; elders retire with a farewell letter.
//!
//! Personalities are a pure function of the seed and the villager's soul (see
//! `people`), so they need no saving and old saves get them for free.

use serde::{Deserialize, Serialize};

use crate::away::{Letter, LetterBody};
use crate::chronicle::Event;
use crate::config::SimConfig;
use crate::overseer::Source;
use crate::rng::SplitMix64;
use crate::sim::SimState;
use crate::villager::Villager;

const PERSONALITY_SALT: u64 = 0x9E16_4B0F_0000_0007;
const CHATTER_SALT: u64 = 0xC4A7_7E50_0000_0008;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Personality {
    Cheery,
    Bookish,
    Gruff,
    Dreamy,
    Sporty,
    Gentle,
}

pub const PERSONALITIES: [Personality; 6] = [
    Personality::Cheery,
    Personality::Bookish,
    Personality::Gruff,
    Personality::Dreamy,
    Personality::Sporty,
    Personality::Gentle,
];

impl Personality {
    pub fn name(self) -> &'static str {
        match self {
            Personality::Cheery => "Cheery",
            Personality::Bookish => "Bookish",
            Personality::Gruff => "Gruff",
            Personality::Dreamy => "Dreamy",
            Personality::Sporty => "Sporty",
            Personality::Gentle => "Gentle",
        }
    }
}

/// What a villager wishes for. Append only: requests are saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RequestKind {
    // From before Sprigs S3: only old chronicles and letters name them.
    Trees,
    Food,
    Land,
    Company,
    /// A tree near home.
    Tree,
    /// Somewhere to sit near home.
    Bench,
    /// A hearth in their own home.
    Hearth,
    /// Somebody new in town.
    Neighbor,
}

/// Every wish there ever was.
pub const REQUEST_KINDS: [RequestKind; 8] = [
    RequestKind::Trees,
    RequestKind::Food,
    RequestKind::Land,
    RequestKind::Company,
    RequestKind::Tree,
    RequestKind::Bench,
    RequestKind::Hearth,
    RequestKind::Neighbor,
];

impl RequestKind {
    /// Nothing grants it any more.
    fn retired(self) -> bool {
        use RequestKind::*;
        matches!(self, Trees | Food | Land | Company)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub id: u32,
    pub villager: u32,
    pub kind: RequestKind,
    /// Home (or the camp, for the homeless) when asked: a tree or a bench
    /// has to go near it.
    pub tile: u32,
    /// Last game day the request is open.
    pub until_day: i64,
}

/// The player's friendship with one villager.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Friendship {
    pub points: u32,
    /// Game day of the last visit that counted.
    pub last_visit_day: i64,
}

/// Saved neighbor state (save v8+): friendships and open requests.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Neighbors {
    /// Sorted by villager id. Villagers without an entry have no points.
    friends: Vec<(u32, Friendship)>,
    /// Oldest first.
    requests: Vec<Request>,
    next_request_id: u32,
}

impl Neighbors {
    /// Move every tile a request names (the world grew around its land).
    pub(crate) fn move_tiles(&mut self, f: impl Fn(u32) -> u32) {
        for r in &mut self.requests {
            r.tile = f(r.tile);
        }
    }

    pub fn friendship(&self, id: u32) -> Friendship {
        self.friends
            .binary_search_by_key(&id, |e| e.0)
            .map_or_else(|_| Friendship::default(), |i| self.friends[i].1)
    }

    fn friendship_mut(&mut self, id: u32) -> &mut Friendship {
        let i = match self.friends.binary_search_by_key(&id, |e| e.0) {
            Ok(i) => i,
            Err(i) => {
                self.friends.insert(i, (id, Friendship::default()));
                i
            }
        };
        &mut self.friends[i].1
    }

    pub(crate) fn add_points(&mut self, id: u32, points: u32, cfg: &NeighborsConfig) {
        let f = self.friendship_mut(id);
        f.points = f.points.saturating_add(points).min(cfg.max_points());
    }

    /// Villager `id` is gone: drop their friendship and any request.
    pub(crate) fn forget(&mut self, id: u32) {
        if let Ok(i) = self.friends.binary_search_by_key(&id, |e| e.0) {
            self.friends.remove(i);
        }
        self.requests.retain(|r| r.villager != id);
    }

    /// Let go of the wishes nothing grants any more (after loading).
    pub(crate) fn drop_retired(&mut self) {
        self.requests.retain(|r| !r.kind.retired());
    }

    pub fn requests(&self) -> &[Request] {
        &self.requests
    }

    pub fn request_of(&self, villager: u32) -> Option<&Request> {
        self.requests.iter().find(|r| r.villager == villager)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PersonalityDef {
    pub kind: Personality,
    pub requests: Vec<(RequestKind, u32)>,
    pub chatter: Vec<String>,
    pub notes: Vec<String>,
}

/// `data/neighbors.ron`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct NeighborsConfig {
    pub town_cap: u32,
    /// The most it holds however many bigger homes there are.
    pub town_most: u32,
    pub points_per_heart: u32,
    pub max_hearts: u32,
    pub visit_points: u32,
    pub request_points: u32,
    pub request_daily_ppm: u32,
    pub max_open_requests: u32,
    pub request_days: u32,
    pub request_radius: u32,
    pub note_min_hearts: u32,
    pub note_daily_ppm: u32,
    pub personalities: Vec<PersonalityDef>,
}

impl NeighborsConfig {
    pub fn def(&self, p: Personality) -> &PersonalityDef {
        self.personalities
            .iter()
            .find(|d| d.kind == p)
            .expect("validated: every personality has a definition")
    }

    /// Most friendship points a villager can hold.
    pub fn max_points(&self) -> u32 {
        self.points_per_heart.saturating_mul(self.max_hearts)
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.town_most < self.town_cap {
            return Err("town_most must be >= town_cap".into());
        }
        if self.town_cap == 0
            || self.points_per_heart == 0
            || self.max_hearts == 0
            || self.request_days == 0
        {
            return Err(
                "town_cap, points_per_heart, max_hearts, and request_days must be > 0".into(),
            );
        }
        for p in PERSONALITIES {
            let defs: Vec<&PersonalityDef> =
                self.personalities.iter().filter(|d| d.kind == p).collect();
            let [d] = defs[..] else {
                return Err(format!("{p:?} needs exactly one entry"));
            };
            if d.chatter.is_empty() || d.notes.is_empty() {
                return Err(format!("{p:?} needs chatter and notes"));
            }
            if d.requests.iter().any(|&(k, _)| k.retired()) {
                return Err(format!("{p:?} wishes for what nothing grants"));
            }
            if d.requests.iter().all(|&(_, w)| w == 0) {
                return Err(format!("{p:?} needs a request with weight > 0"));
            }
        }
        Ok(())
    }
}

/// The personality of `id` (a soul): fixed for life.
pub fn personality(seed: u64, id: u32) -> Personality {
    let mut rng = SplitMix64::new(seed ^ PERSONALITY_SALT ^ (u64::from(id) << 32));
    PERSONALITIES[rng.below(PERSONALITIES.len() as u32) as usize]
}

/// Whole hearts for `points` of friendship.
pub fn hearts(points: u32, cfg: &NeighborsConfig) -> u32 {
    (points / cfg.points_per_heart.max(1)).min(cfg.max_hearts)
}

/// Today's line of chatter from villager `id`, or None if they are not here.
/// The same all game day; usually different the next.
pub fn chatter(s: &SimState, id: u32, cfg: &SimConfig) -> Option<String> {
    s.villager(id)?;
    let day = s.calendar(cfg).day as u64;
    let lines = &cfg.neighbors.def(s.personality(id)).chatter;
    let mut rng = SplitMix64::new(s.seed ^ CHATTER_SALT ^ (u64::from(id) << 32) ^ day);
    let line = &lines[rng.below(lines.len() as u32) as usize];
    Some(fill(line, s, id, cfg))
}

/// Fill a chatter or note template for villager `id`.
fn fill(template: &str, s: &SimState, id: u32, cfg: &SimConfig) -> String {
    let name = s.villager(id).map_or("", |v| v.name.as_str());
    let friend = s
        .villager(id)
        .and_then(|v| {
            v.affinity
                .iter()
                .filter_map(|&(u, n)| s.villager(u).map(|o| (n, std::cmp::Reverse(u), o)))
                .max_by_key(|&(n, r, _)| (n, r))
                .map(|(_, _, o)| o.name.as_str())
        })
        .unwrap_or("everyone");
    let season = s.calendar(cfg).season.name().to_lowercase();
    template
        .replace("{name}", name)
        .replace("{friend}", friend)
        .replace("{town}", &s.settlement.name)
        .replace("{season}", &season)
}

/// What a wish has to be granted near: home, or the camp.
fn request_tile(s: &SimState, id: u32) -> u32 {
    s.villager(id)
        .and_then(|v| v.home)
        .and_then(|h| s.buildings.iter().find(|b| b.id == h))
        .map_or(s.camp.tile, |b| b.tile)
}

/// The finished home of villager `id`, if it has no hearth.
fn cold_home(s: &SimState, id: u32) -> Option<u32> {
    let home = s.villager(id)?.home?;
    let b = s.buildings.iter().find(|b| b.id == home)?;
    (b.complete() && !s.estate.lot(home).hearth).then_some(home)
}

fn chebyshev(w: u32, a: u32, b: u32) -> u32 {
    let (ax, ay, bx, by) = (a % w, a / w, b % w, b / w);
    ax.abs_diff(bx).max(ay.abs_diff(by))
}

/// The player drops by villager `id` on game day `day`.
pub(crate) fn visit(s: &mut SimState, id: u32, day: i64, cfg: &NeighborsConfig) -> bool {
    if s.villager(id).is_none() {
        return false;
    }
    let f = s.neighbors.friendship(id);
    if f.points > 0 && f.last_visit_day == day {
        return false;
    }
    s.neighbors.add_points(id, cfg.visit_points, cfg);
    s.neighbors.friendship_mut(id).last_visit_day = day;
    true
}

/// A new game day: old requests lapse, and on lived (not quiet) days a
/// neighbor may ask for something and a good friend may write.
pub(crate) fn new_day(s: &mut SimState, cfg: &SimConfig, day: i64, quiet: bool) {
    s.neighbors.requests.retain(|r| r.until_day >= day);
    if quiet {
        return;
    }
    ask(s, cfg, day);
    write_note(s, cfg);
}

fn ask(s: &mut SimState, cfg: &SimConfig, day: i64) {
    let n = &cfg.neighbors;
    if s.neighbors.requests.len() as u32 >= n.max_open_requests
        || !s.rng.chance_ppm(n.request_daily_ppm)
    {
        return;
    }
    let room = (s.villagers.len() as u32) < s.town_cap(cfg) && s.free_beds() > 0;
    // Nobody wishes for what cannot be given.
    let allowed = |s: &SimState, id: u32, k: RequestKind| match k {
        RequestKind::Neighbor => room,
        RequestKind::Hearth => cold_home(s, id).is_some(),
        _ => true,
    };
    let weights = |s: &SimState, id: u32| -> Vec<(RequestKind, u32)> {
        n.def(s.personality(id))
            .requests
            .iter()
            .copied()
            .filter(|&(k, w)| w > 0 && allowed(s, id, k))
            .collect()
    };
    let askers: Vec<u32> = s
        .villagers
        .iter()
        .filter(|v| !v.is_child(s.tick, cfg) && s.neighbors.request_of(v.id).is_none())
        .map(|v| v.id)
        .filter(|&id| !weights(s, id).is_empty())
        .collect();
    if askers.is_empty() {
        return;
    }
    let id = askers[s.rng.below(askers.len() as u32) as usize];
    let w = weights(s, id);
    let total: u32 = w.iter().map(|e| e.1).sum();
    let mut pick = s.rng.below(total);
    let kind = w
        .iter()
        .find(|&&(_, wt)| {
            if pick < wt {
                return true;
            }
            pick -= wt;
            false
        })
        .map_or(w[0].0, |e| e.0);
    let tile = request_tile(s, id);
    let rid = s.neighbors.next_request_id;
    s.neighbors.next_request_id = rid.wrapping_add(1);
    s.neighbors.requests.push(Request {
        id: rid,
        villager: id,
        kind,
        tile,
        until_day: day + i64::from(n.request_days) - 1,
    });
}

fn write_note(s: &mut SimState, cfg: &SimConfig) {
    let n = &cfg.neighbors;
    let friends: Vec<u32> = s
        .neighbors
        .friends
        .iter()
        .filter(|(id, f)| {
            hearts(f.points, n) >= n.note_min_hearts.max(1) && s.villager(*id).is_some()
        })
        .map(|e| e.0)
        .collect();
    if friends.is_empty() || !s.rng.chance_ppm(n.note_daily_ppm) {
        return;
    }
    let id = friends[s.rng.below(friends.len() as u32) as usize];
    let notes = &n.def(s.personality(id)).notes;
    let template = &notes[s.rng.below(notes.len() as u32) as usize];
    let text = fill(template, s, id, cfg);
    let name = s.villager(id).map(|v| v.name.clone()).unwrap_or_default();
    deliver(s, LetterBody::Note { id, name, text }, cfg);
}

pub(crate) fn deliver(s: &mut SimState, body: LetterBody, cfg: &SimConfig) {
    let letter = Letter {
        tick: s.tick,
        read: false,
        body,
    };
    s.mailbox.deliver(letter, cfg.away.mailbox_cap);
}

/// Grant every wish for `kind` near `tile`. Returns how many.
fn grant_near(s: &mut SimState, kind: RequestKind, tile: u32, cfg: &SimConfig) -> u32 {
    let (w, far) = (s.world.width(), cfg.neighbors.request_radius);
    let near = |r: &Request| chebyshev(w, tile, r.tile) <= far;
    grant(s, |r| r.kind == kind && near(r), cfg)
}

/// Something from the shop was set down. Returns how many wishes it granted.
pub(crate) fn on_placed(s: &mut SimState, item: u16, tile: u32, cfg: &SimConfig) -> u32 {
    let wish = cfg.people.wish_for(item, &cfg.catalog);
    wish.map_or(0, |kind| grant_near(s, kind, tile, cfg))
}

/// Trees were planted around `tile`. Returns how many wishes that granted.
pub(crate) fn on_trees(s: &mut SimState, tile: u32, cfg: &SimConfig) -> u32 {
    grant_near(s, RequestKind::Tree, tile, cfg)
}

/// Home `id` got a hearth. Returns how many wishes that granted.
pub(crate) fn on_hearth(s: &mut SimState, id: u32, cfg: &SimConfig) -> u32 {
    let lives = |v: &&Villager| v.home == Some(id);
    let there: Vec<u32> = s.villagers.iter().filter(lives).map(|v| v.id).collect();
    let fits = |r: &Request| r.kind == RequestKind::Hearth && there.contains(&r.villager);
    grant(s, fits, cfg)
}

/// Grant every open wish that `fits`: hearts, a letter, and a few Sprigs for
/// each, but nothing of the price back. Returns how many.
pub(crate) fn grant(s: &mut SimState, fits: impl Fn(&Request) -> bool, cfg: &SimConfig) -> u32 {
    let n = &cfg.neighbors;
    let answered: Vec<Request> = s
        .neighbors
        .requests
        .iter()
        .filter(|r| fits(r))
        .cloned()
        .collect();
    s.neighbors.requests.retain(|r| !fits(r));
    let mut helped = 0;
    for r in answered {
        let Some(name) = s.villager(r.villager).map(|v| v.name.clone()) else {
            continue;
        };
        s.neighbors.add_points(r.villager, n.request_points, n);
        let (id, kind) = (r.villager, r.kind);
        s.chronicle.push(
            s.tick,
            Event::Helped {
                id,
                name: name.clone(),
                kind,
            },
        );
        deliver(s, LetterBody::Thanks { id, name, kind }, cfg);
        helped += 1;
    }
    let thanks = helped * cfg.economy.favor;
    s.overseer.pay(Source::Favors, thanks, thanks, &cfg.economy);
    helped
}

/// An elder retires: chronicled, with a farewell letter. The caller removes
/// them from the town.
pub(crate) fn retire(s: &mut SimState, id: u32, name: String, age: u32, cfg: &SimConfig) {
    let hearts = hearts(s.neighbors.friendship(id).points, &cfg.neighbors);
    s.chronicle.push(
        s.tick,
        Event::Retired {
            id,
            name: name.clone(),
            age,
        },
    );
    deliver(
        s,
        LetterBody::Farewell {
            id,
            name,
            age,
            hearts,
        },
        cfg,
    );
}
