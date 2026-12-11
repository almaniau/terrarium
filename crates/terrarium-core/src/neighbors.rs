//! Neighbors (SPEC 5.3, M7): one cozy town of at most `town_cap` villagers,
//! each with a personality, a friendship with the player counted in hearts,
//! a line of chatter each day, and now and then a request the player answers
//! with a power. Answered requests bring a thank-you letter; good friends
//! write notes; elders retire with a farewell letter.
//!
//! Personalities are a pure function of the seed and the villager id, so
//! they need no saving and old saves get them for free.

use serde::{Deserialize, Serialize};

use crate::config::SimConfig;
use crate::player::PowerKind;
use crate::sim::SimState;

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

/// What a villager asks for, and the powers that answer it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RequestKind {
    /// Trees near home: Plant forest.
    Trees,
    /// The larder is low: Drop cache or Bless harvest.
    Food,
    /// Reshape the ground near home: Terraform.
    Land,
    /// A new face in town: Send traveler.
    Company,
}

pub const REQUEST_KINDS: [RequestKind; 4] = [
    RequestKind::Trees,
    RequestKind::Food,
    RequestKind::Land,
    RequestKind::Company,
];

impl RequestKind {
    /// Whether using `power` answers this request (targeted powers must also
    /// land within `request_radius` of the request's tile).
    pub fn answered_by(self, power: PowerKind) -> bool {
        todo!("M7: {self:?} answered by {power:?}")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub id: u32,
    pub villager: u32,
    pub kind: RequestKind,
    /// Home (or the camp, for the homeless) when asked: targeted powers
    /// must land near it.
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
    pub fn friendship(&self, id: u32) -> Friendship {
        todo!("M7: friendship of {id}")
    }

    pub fn requests(&self) -> &[Request] {
        &self.requests
    }

    pub fn request_of(&self, villager: u32) -> Option<&Request> {
        todo!("M7: request of {villager}")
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
        todo!("M7: validate neighbors.ron")
    }
}

/// A villager's personality: fixed for life, from the seed and their id.
pub fn personality(seed: u64, id: u32) -> Personality {
    todo!("M7: personality for {seed} {id}")
}

/// Whole hearts for `points` of friendship.
pub fn hearts(points: u32, cfg: &NeighborsConfig) -> u32 {
    todo!("M7: hearts for {points} {}", cfg.max_hearts)
}

/// Today's line of chatter from villager `id`, or None if they are not here.
/// The same all game day; usually different the next.
pub fn chatter(s: &SimState, id: u32, cfg: &SimConfig) -> Option<String> {
    todo!("M7: chatter of {id} at {} {}", s.tick, cfg.neighbors.town_cap)
}
