//! What the town needs: a cold home, a dry field, a leaky roof, a bed, or
//! company. One thing at a time, and now and then nothing.
//!
//! A need slows down those who have it. Everything that answers one can be
//! bought, and every one passes by itself. None ever kills anybody, makes
//! anybody leave, or takes anything down, and none begins while nobody is
//! there to see it. When and where is decided on a random stream of its own,
//! so a day without a need is the day it always was.

use serde::{Deserialize, Serialize};

use crate::build::Lot;
use crate::camp::{self, Building, BuildingKind};
use crate::config::SimConfig;
use crate::gather::Gatherings;
use crate::people::Job;
use crate::place::Refusal;
use crate::rng::SplitMix64;
use crate::sim::SimState;
use crate::time::{Calendar, Season};

const SALT: u64 = 0x7E0B_0000_0000_0014;
/// The game day turns at five; a night that late is the day before's.
const DAWN: u32 = 5 * 60;

/// Append only: saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Need {
    Cold,
    Dry,
    Leak,
    NoBed,
    Low,
}

pub const NEEDS: [Need; 5] = [Need::Cold, Need::Dry, Need::Leak, Need::NoBed, Need::Low];

impl Need {
    /// What it is called, in a word or two.
    pub fn name(self) -> &'static str {
        match self {
            Need::Cold => "Cold home",
            Need::Dry => "Dry field",
            Need::Leak => "Leaky roof",
            Need::NoBed => "No bed",
            Need::Low => "Low spirits",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct NeedDef {
    pub need: Need,
    pub daily_pct: u32,
    pub every_days: u32,
    pub lasts: u32,
}

/// `data/troubles.ron`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct TroublesConfig {
    pub needs: Vec<NeedDef>,
    pub rest_days: u32,
    pub begins: (u32, u32),
    pub rains_from: u32,
    pub sleep_pct: u32,
    pub cold_work_pct: u32,
    pub low_work_pct: u32,
    pub dry_pct: u32,
    pub quiet_days: u32,
    pub some: u32,
    pub spare_food: u32,
    pub mend_price: u32,
    pub mend_after: u32,
    pub mend_ticks: u32,
}

impl TroublesConfig {
    /// The entry for `need` (`validate` makes sure there is one).
    pub fn def(&self, need: Need) -> &NeedDef {
        let mut all = self.needs.iter();
        all.find(|d| d.need == need)
            .expect("validated: every need is listed")
    }

    pub fn validate(&self) -> Result<(), String> {
        for n in NEEDS {
            if self.needs.iter().filter(|d| d.need == n).count() != 1 {
                return Err(format!("{n:?} must be listed exactly once"));
            }
        }
        for d in &self.needs {
            if d.lasts == 0 || d.daily_pct > 100 {
                return Err(format!("{:?}: it lasts a day or more", d.need));
            }
        }
        let (from, to) = self.begins;
        if from < DAWN || to < from || self.rains_from <= to || self.rains_from >= 24 * 60 {
            return Err("needs begin by day, after five, and the rain comes after them".into());
        }
        let pcts = [
            self.sleep_pct,
            self.cold_work_pct,
            self.low_work_pct,
            self.dry_pct,
        ];
        if !pcts.iter().all(|p| (1..=100).contains(p)) {
            return Err("percentages must be 1 to 100: a need slows, it never stops".into());
        }
        let counts = [self.quiet_days, self.some, self.spare_food, self.mend_ticks];
        if counts.contains(&0) {
            return Err("quiet_days, some, spare_food, and mend_ticks must be > 0".into());
        }
        if self.mend_after >= self.def(Need::Leak).lasts {
            return Err("a roof is mended before it would be over".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trouble {
    pub need: Need,
    /// The building it is about: a home, or a farm.
    pub place: Option<u32>,
    /// Those who have it, by id.
    pub who: Vec<u32>,
    pub since: u64,
    /// When it is over by itself.
    pub until: u64,
    /// There is little to eat: everybody does what they can, and nobody is
    /// slowed down.
    pub short: bool,
}

/// Saved as its own block (v20).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Troubles {
    /// The player does not want any.
    off: bool,
    now: Option<Trouble>,
    /// The game day the last one ended.
    ended: Option<i64>,
    /// The game day each last began.
    began: Vec<(Need, i64)>,
    /// The last game day somebody was there to see.
    seen: Option<i64>,
    /// The last game day whose evening somebody was there to see, and the
    /// home whose roof gives way after that night's rain.
    night: Option<(i64, Option<u32>)>,
    /// Everybody has had a home here.
    housed: bool,
    /// Days each lived through since they were last at a gathering, by id.
    alone: Vec<(u32, u32)>,
}

impl Troubles {
    /// What the town needs, if anything.
    pub fn now(&self) -> Option<&Trouble> {
        self.now.as_ref()
    }

    pub fn on(&self) -> bool {
        !self.off
    }

    /// What is felt: low spirits lift as soon as something is paid for.
    fn felt(&self, gather: &Gatherings) -> Option<&Trouble> {
        self.now
            .as_ref()
            .filter(|t| !t.short && (t.need != Need::Low || !gather.paid_for()))
    }

    /// How fast `id` works, in percent.
    pub(crate) fn work_pct(&self, id: u32, gather: &Gatherings, cfg: &SimConfig) -> u32 {
        let c = &cfg.troubles;
        match self.felt(gather) {
            Some(t) if t.who.binary_search(&id).is_ok() => match t.need {
                Need::Cold | Need::Leak => c.cold_work_pct,
                Need::NoBed | Need::Low => c.low_work_pct,
                Need::Dry => 100,
            },
            _ => 100,
        }
    }

    /// How well `id` sleeps at home, in percent.
    pub(crate) fn sleep_pct(&self, id: u32, cfg: &SimConfig) -> u32 {
        match &self.now {
            Some(t)
                if !t.short
                    && matches!(t.need, Need::Cold | Need::Leak)
                    && t.who.binary_search(&id).is_ok() =>
            {
                cfg.troubles.sleep_pct
            }
            _ => 100,
        }
    }

    /// The home whose roof somebody should see to by now.
    pub(crate) fn to_mend(&self, tick: u64, cfg: &SimConfig) -> Option<u32> {
        let t = self.now.as_ref().filter(|t| t.need == Need::Leak)?;
        let wait = u64::from(cfg.troubles.mend_after) * u64::from(cfg.time.ticks_per_day);
        t.place.filter(|_| tick >= t.since + wait)
    }

    pub(crate) fn has_no_bed(&self, id: u32) -> bool {
        let t = self.now.as_ref().filter(|t| t.need == Need::NoBed);
        t.is_some_and(|t| t.who.binary_search(&id).is_ok())
    }

    /// It is over, one way or another.
    pub(crate) fn over(&mut self, day: i64) {
        let Some(t) = self.now.take() else { return };
        self.ended = Some(day);
        if t.need == Need::Low {
            self.alone.retain(|a| t.who.binary_search(&a.0).is_err());
        }
    }

    /// Something answered `need` at `place`. Whether it was needed.
    pub(crate) fn answered(&mut self, need: Need, place: u32, day: i64) -> bool {
        let same = |t: &Trouble| t.need == need && t.place == Some(place);
        let was = self.now.as_ref().is_some_and(same);
        if was {
            self.over(day);
        }
        was
    }

    /// Those who came to a gathering that is over: nobody is in low spirits
    /// after one.
    pub(crate) fn gathered(&mut self, came: impl Iterator<Item = u32>, day: i64) {
        for id in came {
            self.alone.retain(|a| a.0 != id);
        }
        if self.now.as_ref().is_some_and(|t| t.need == Need::Low) {
            self.over(day);
        }
    }

    pub(crate) fn forget(&mut self, id: u32) {
        self.alone.retain(|a| a.0 != id);
        if let Some(t) = &mut self.now {
            t.who.retain(|&w| w != id);
        }
    }

    /// Whether `need` may begin on `day`.
    fn ready(&self, need: Need, day: i64, cfg: &SimConfig) -> bool {
        let c = &cfg.troubles;
        let since = |last: Option<i64>, days: u32| last.is_none_or(|l| day - l >= i64::from(days));
        let last = self.began.iter().find(|b| b.0 == need).map(|b| b.1);
        self.now.is_none() && since(self.ended, c.rest_days) && since(last, c.def(need).every_days)
    }

    fn quiet_for(&self, id: u32) -> u32 {
        let i = self.alone.binary_search_by_key(&id, |a| a.0);
        i.map_or(0, |i| self.alone[i].1)
    }
}

/// Whether, and at what minute, `need` begins on `day`, and a stream for
/// where.
fn rolled(seed: u64, day: i64, need: Need, cfg: &SimConfig) -> (Option<u32>, SplitMix64) {
    let c = &cfg.troubles;
    let mix = (day as u64) << 8 | need as u64;
    let mut rng = SplitMix64::new(seed ^ SALT ^ mix.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let comes = rng.below(100) < c.def(need).daily_pct;
    let at = c.begins.0 + rng.below(c.begins.1 - c.begins.0 + 1);
    (comes.then_some(at), rng)
}

fn lived_in(b: &Building) -> bool {
    b.kind == BuildingKind::Hut && b.complete() && !b.residents.is_empty()
}

fn pick(all: &[u32], rng: &mut SplitMix64) -> Option<u32> {
    (!all.is_empty()).then(|| all[rng.below(all.len() as u32) as usize])
}

impl SimState {
    /// What the town needs and feels the lack of.
    pub fn needs(&self) -> Option<Need> {
        let c = self.troubles.now.as_ref()?;
        let lifted = c.need == Need::Low && self.gather.paid_for();
        (!lifted).then_some(c.need)
    }

    /// How fast what the town needs lets villager `id` work, in percent.
    pub fn pace_of(&self, id: u32, cfg: &SimConfig) -> u32 {
        self.troubles.work_pct(id, &self.gather, cfg)
    }

    /// Villager `id` could do with some company.
    pub fn low_spirits(&self, id: u32) -> bool {
        let t = self.troubles.now.as_ref();
        self.needs() == Some(Need::Low) && t.is_some_and(|t| t.who.binary_search(&id).is_ok())
    }

    /// It rains tonight, and a roof will give way.
    pub fn raining(&self, cfg: &SimConfig) -> bool {
        let today = self.calendar(cfg).day;
        matches!(self.troubles.night, Some((day, Some(_))) if day == today)
    }

    /// The needs of the town, on or off: an input, like a command.
    pub fn set_needs(&mut self, on: bool) {
        if on == self.troubles.on() {
            return;
        }
        self.troubles = Troubles {
            off: !on,
            housed: self.troubles.housed,
            ..Troubles::default()
        };
    }

    /// Fields far from a well grow less.
    pub(crate) fn dry_week(&self) -> bool {
        let dry = |t: &Trouble| t.need == Need::Dry && !t.short;
        self.troubles.now.as_ref().is_some_and(dry)
    }

    /// Farms no well is near and no friend waters, by id.
    pub fn dry_farms(&self, cfg: &SimConfig) -> Vec<u32> {
        let done = |k: BuildingKind| {
            let all = self.buildings.iter();
            all.filter(move |b| b.kind == k && b.complete())
        };
        let (w, r) = (self.world.width(), cfg.buildings.crops.well_radius);
        let near = |f: &Building| {
            let mut wells = done(BuildingKind::Well);
            wells.any(|b| camp::chebyshev(w, b.tile, f.tile) <= r)
        };
        let dry = done(BuildingKind::Farm).filter(|f| !near(f));
        let hands = self.people.on(Job::Waters) as usize;
        dry.skip(hands).map(|f| f.id).collect()
    }

    /// Have the leaking roof of home `id` mended at once.
    pub fn mend_roof(&mut self, id: u32, cfg: &SimConfig) -> Result<(), Refusal> {
        let leaks = |t: &Trouble| t.need == Need::Leak && t.place == Some(id);
        if !self.troubles.now.as_ref().is_some_and(leaks) {
            return Err(Refusal::NotForSale);
        }
        if !self.overseer.spend(cfg.troubles.mend_price) {
            return Err(Refusal::NotEnoughSprigs);
        }
        let day = self.calendar(cfg).day;
        self.troubles.over(day);
        Ok(())
    }

    fn residents(&self, home: u32) -> Vec<u32> {
        let all = self.villagers.iter();
        let here = all.filter(|v| v.home == Some(home));
        here.map(|v| v.id).collect()
    }

    /// Everybody grown who has no bed.
    fn homeless(&self, cfg: &SimConfig) -> Vec<u32> {
        let all = self.villagers.iter();
        let these = all.filter(|v| v.home.is_none() && !v.is_child(self.tick, cfg));
        these.map(|v| v.id).collect()
    }

    /// Homes somebody lives in, and that `fits`.
    fn homes_where(&self, fits: impl Fn(Lot) -> bool) -> Vec<u32> {
        let all = self.buildings.iter().filter(|b| lived_in(b));
        all.map(|b| b.id)
            .filter(|&id| fits(self.estate.lot(id)))
            .collect()
    }

    /// Where `need` would be and who would have it, if the town could do with
    /// it now.
    fn lack(
        &self,
        need: Need,
        season: Season,
        rng: &mut SplitMix64,
        cfg: &SimConfig,
    ) -> Option<(Option<u32>, Vec<u32>)> {
        let at_home = |id: u32| (Some(id), self.residents(id));
        match need {
            Need::Cold => {
                let cold = self.homes_where(|l| !l.hearth);
                let id = pick(&cold, rng).filter(|_| season == Season::Winter)?;
                Some(at_home(id))
            }
            Need::Dry => {
                let dry = self.dry_farms(cfg);
                let id = pick(&dry, rng).filter(|_| season == Season::Summer)?;
                Some((Some(id), Vec::new()))
            }
            Need::Leak => pick(&self.homes_where(|_| true), rng).map(at_home),
            Need::NoBed => {
                let who = self.homeless(cfg);
                (self.troubles.housed && !who.is_empty()).then_some((None, who))
            }
            Need::Low => {
                let c = &cfg.troubles;
                let grown = self
                    .villagers
                    .iter()
                    .filter(|v| !v.is_child(self.tick, cfg));
                let who: Vec<u32> = grown
                    .map(|v| v.id)
                    .filter(|&id| self.troubles.quiet_for(id) >= c.quiet_days)
                    .collect();
                let felt = who.len() as u32 >= c.some && !self.gather.paid_for();
                (felt && self.gather.now().is_none()).then_some((None, who))
            }
        }
    }

    fn begin_need(&mut self, need: Need, day: i64, at: (Option<u32>, Vec<u32>), cfg: &SimConfig) {
        let lasts = u64::from(cfg.troubles.def(need).lasts);
        let short = self.little_food(cfg);
        let t = &mut self.troubles;
        t.now = Some(Trouble {
            need,
            place: at.0,
            who: at.1,
            since: self.tick,
            until: self.tick + lasts * u64::from(cfg.time.ticks_per_day),
            short,
        });
        t.began.retain(|b| b.0 != need);
        t.began.push((need, day));
        t.began.sort_unstable();
    }

    fn little_food(&self, cfg: &SimConfig) -> bool {
        self.camp.food < self.villagers.len() as u32 * cfg.troubles.spare_food
    }

    /// Whether what the town needs is still so, and who has it.
    fn still_needed(&mut self, season: Season, cfg: &SimConfig) -> bool {
        let Some(t) = &self.troubles.now else {
            return false;
        };
        let place = t.place;
        let here = |id: u32| self.buildings.iter().any(|b| b.id == id);
        let who = match t.need {
            Need::Cold => {
                let id = place.filter(|&id| here(id) && !self.estate.lot(id).hearth);
                let Some(id) = id.filter(|_| season == Season::Winter) else {
                    return false;
                };
                self.residents(id)
            }
            Need::Dry => {
                let dry = self.dry_farms(cfg);
                let Some(&first) = dry.first().filter(|_| season == Season::Summer) else {
                    return false;
                };
                if !place.is_some_and(|p| dry.contains(&p))
                    && let Some(t) = &mut self.troubles.now
                {
                    t.place = Some(first);
                }
                return true;
            }
            Need::Leak => {
                let Some(id) = place.filter(|&id| here(id)) else {
                    return false;
                };
                self.residents(id)
            }
            Need::NoBed => self.homeless(cfg),
            Need::Low => t.who.clone(),
        };
        // Nobody has to live in a house for its roof to leak.
        let some = !who.is_empty() || place.is_some();
        if let Some(t) = &mut self.troubles.now {
            t.who = who;
        }
        some
    }
}

/// What had its time is over. Whether something was.
fn expire(s: &mut SimState, day: i64) -> bool {
    let over = s.troubles.now.as_ref().is_some_and(|t| s.tick >= t.until);
    if over {
        s.troubles.over(day);
    }
    over
}

/// The game day turned: whoever lived through the one before without company
/// counts it, if anybody was there to see that.
pub(crate) fn new_day(s: &mut SimState, prev: i64, day: i64) {
    expire(s, day);
    let t = &mut s.troubles;
    if t.off || t.seen != Some(prev) {
        return;
    }
    let days = s.villagers.iter().map(|v| (v.id, t.quiet_for(v.id) + 1));
    t.alone = days.collect();
}

/// Nobody walks on a quiet day, but what had its time is over.
pub(crate) fn quiet_day(s: &mut SimState, cfg: &SimConfig) {
    let day = s.calendar(cfg).day;
    expire(s, day);
}

pub(crate) fn step(s: &mut SimState, cal: &Calendar, cfg: &SimConfig) {
    if expire(s, cal.day) {
        return;
    }
    let every = (cfg.time.ticks_per_hour() / 60).max(1);
    if s.troubles.off || !s.tick.is_multiple_of(every) {
        return;
    }
    if !s.troubles.housed {
        s.troubles.housed = s.villagers.iter().all(|v| v.home.is_some());
    }
    if s.troubles.now.is_some() {
        if !s.still_needed(cal.season, cfg) {
            s.troubles.over(cal.day);
        }
        let short = s.little_food(cfg);
        match &mut s.troubles.now {
            Some(t) => t.short = short,
            None => return,
        }
    }
    // Nothing comes up while nobody is there to see it.
    if s.rt.away {
        return;
    }
    let first = s.troubles.seen != Some(cal.day);
    s.troubles.seen = Some(cal.day);
    if first && leak(s, cal, cfg) {
        return;
    }
    let m = cal.minute_of_day;
    let evening = m >= cfg.troubles.rains_from || m < DAWN;
    if evening {
        if s.troubles.night.is_none_or(|n| n.0 != cal.day) {
            s.troubles.night = Some((cal.day, s.next_leak(cal, cfg)));
        }
        return;
    }
    // Another need goes first every day.
    let turn = cal.day.rem_euclid(NEEDS.len() as i64) as usize;
    for i in 0..NEEDS.len() {
        let need = NEEDS[(turn + i) % NEEDS.len()];
        if need == Need::Leak || !s.troubles.ready(need, cal.day, cfg) {
            continue;
        }
        let (at, mut rng) = rolled(s.seed, cal.day, need, cfg);
        if at.is_none_or(|at| m < at) {
            continue;
        }
        if let Some(lack) = s.lack(need, cal.season, &mut rng, cfg) {
            s.begin_need(need, cal.day, lack, cfg);
            return;
        }
    }
}

impl SimState {
    /// The home whose roof gives way tomorrow, after tonight's rain.
    fn next_leak(&self, cal: &Calendar, cfg: &SimConfig) -> Option<u32> {
        let day = cal.day + 1;
        let (at, mut rng) = rolled(self.seed, day, Need::Leak, cfg);
        at.filter(|_| self.troubles.ready(Need::Leak, day, cfg))?;
        let (home, _) = self.lack(Need::Leak, cal.season, &mut rng, cfg)?;
        home
    }
}

/// The first minute of a day somebody is there: a roof may have given way in
/// the night. Who was there in the evening saw the rain.
fn leak(s: &mut SimState, cal: &Calendar, cfg: &SimConfig) -> bool {
    let night = s.troubles.night.filter(|n| n.0 == cal.day - 1);
    let home = match night {
        Some((_, home)) => home,
        None => {
            let last_night = Calendar {
                day: cal.day - 1,
                ..*cal
            };
            s.next_leak(&last_night, cfg)
        }
    };
    let stands = |id: &u32| s.buildings.iter().any(|b| b.id == *id && lived_in(b));
    let Some(home) = home.filter(stands) else {
        return false;
    };
    if s.troubles.now.is_some() {
        return false;
    }
    let who = s.residents(home);
    s.begin_need(Need::Leak, cal.day, (Some(home), who), cfg);
    true
}

/// `pct` in a hundred of `amount` a day, on `day`, in whole numbers that even
/// out.
pub(crate) fn share(amount: u32, pct: u32, day: i64) -> u32 {
    let d = day.rem_euclid(100) as u32;
    (d + 1) * amount * pct / 100 - d * amount * pct / 100
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_evens_out() {
        for (amount, pct) in [(3, 50), (1, 50), (2, 70), (5, 33)] {
            let sum: u32 = (-200..0).map(|d| share(amount, pct, d)).sum();
            assert_eq!(sum, 2 * amount * pct, "{amount} {pct}");
        }
        assert_eq!((share(3, 50, 6), share(3, 50, 7)), (1, 2));
        assert_eq!(share(4, 100, 99), 4);
    }
}
