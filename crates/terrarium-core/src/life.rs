//! Life cycle (SPEC 5.3): partners, births, old age, and villagers who leave
//! after going hungry too long. Runs once per life day (hourly in real
//! time, daily on the fast clock), before villagers act, so the tick's
//! spatial snapshot already reflects any change.

use std::collections::BTreeSet;

use crate::chronicle::Event;
use crate::config::{LifeConfig, SimConfig};
use crate::neighbors;
use crate::sim::SimState;
use crate::troubles::Need;
use crate::villager::Villager;

/// Chance (parts per million) that a villager of `age` years passes away on
/// a given day.
pub fn old_age_daily_ppm(age: u32, cfg: &LifeConfig) -> u32 {
    if age < cfg.elder_age {
        return 0;
    }
    if age >= cfg.max_age {
        return 1_000_000;
    }
    let span = (cfg.max_age - 1 - cfg.elder_age).max(1);
    let rise = cfg.oldest_daily_ppm - cfg.elder_daily_ppm;
    cfg.elder_daily_ppm + rise * (age - cfg.elder_age).min(span) / span
}

enum Departure {
    /// Old age: elders retire rather than pass away in town (M7).
    Retired(u32),
    Left,
}

/// Everything that happens to the population at the turn of a life day.
pub(crate) fn new_day(s: &mut SimState, cfg: &SimConfig) {
    if !cfg.life.enabled {
        return;
    }
    milestones(s, cfg);
    departures(s, cfg);
    forget_the_gone(s);
    coming_of_age(s, cfg);
    partnering(s, cfg);
    births(s, cfg);
}

/// Milestone birthdays: coming of age and becoming an elder are remembered
/// on the life day they happen. `new_day` runs once per life day, at most a
/// life day apart, so each crossing lands in exactly one call.
fn milestones(s: &mut SimState, cfg: &SimConfig) {
    let t = &cfg.time;
    let life_day = u64::from(t.ticks_per_day / t.life_days_per_day.max(1));
    let (now, prev) = (s.tick, s.tick.saturating_sub(life_day));
    let l = &cfg.life;
    let mut events = Vec::new();
    for v in &s.villagers {
        let (was, is) = (v.age_years(prev, t), v.age_years(now, t));
        let crossed = |age: u32| was < age && age <= is;
        if crossed(l.adult_age) {
            events.push(Event::CameOfAge {
                id: v.id,
                name: v.name.clone(),
            });
        }
        if crossed(l.elder_age) {
            events.push(Event::BecameElder {
                id: v.id,
                name: v.name.clone(),
            });
        }
    }
    for e in events {
        s.chronicle.push(now, e);
    }
}

/// Adults lodging in a home without a resident's place (grown children)
/// move out. Homeless, they count toward the next hut the camp plans.
fn coming_of_age(s: &mut SimState, cfg: &SimConfig) {
    let tick = s.tick;
    let buildings = &s.buildings;
    for v in &mut s.villagers {
        let Some(h) = v.home else { continue };
        if v.is_child(tick, cfg) {
            continue;
        }
        let resident = buildings
            .iter()
            .any(|b| b.id == h && b.residents.contains(&v.id));
        if !resident {
            v.home = None;
        }
    }
}

fn departures(s: &mut SimState, cfg: &SimConfig) {
    let l = &cfg.life;
    // Hunger is counted in slow ticks, so the limit is in days of world
    // time at any pace.
    let hungry_limit = l
        .leave_after_hungry_days
        .saturating_mul(cfg.time.slow_ticks_per_day());
    let mut out: Vec<(u32, Departure)> = Vec::new();
    for v in &s.villagers {
        if v.hungry_ticks >= hungry_limit {
            out.push((v.id, Departure::Left));
            continue;
        }
        let age = v.age_years(s.tick, &cfg.time);
        let ppm = old_age_daily_ppm(age, l);
        if ppm > 0 && s.rng.chance_ppm(ppm) {
            out.push((v.id, Departure::Retired(age)));
        }
    }
    for (id, how) in out {
        let Some(name) = s.villager(id).map(|v| v.name.clone()) else {
            continue;
        };
        match how {
            // Before removal, so the farewell counts the hearts.
            Departure::Retired(age) => neighbors::retire(s, id, name, age, cfg),
            Departure::Left => s.chronicle.push(s.tick, Event::Left { id, name }),
        }
        s.remove_villager(id);
    }
}

/// Friends who are no longer here make room for new ones: a villager knows
/// only a few people at a time.
fn forget_the_gone(s: &mut SimState) {
    let here: Vec<u32> = s.villagers.iter().map(|v| v.id).collect();
    for v in &mut s.villagers {
        v.affinity.retain(|f| here.binary_search(&f.0).is_ok());
    }
}

/// Parent and child, or two with a parent in common.
fn close_family(a: &Villager, b: &Villager) -> bool {
    let of = |v: &Villager, p: u32| v.parents.contains(&Some(p));
    of(a, b.id) || of(b, a.id) || a.parents.iter().flatten().any(|&p| of(b, p))
}

/// Up to how many years apart strangers seek each other's company.
const COMPANY_YEARS: u32 = 15;

/// Whom single adult `i` spends a quiet day with: another who could become
/// their partner, the one they know best, then the nearest in age.
pub(crate) fn single_company(s: &SimState, i: usize, cfg: &SimConfig) -> Option<usize> {
    let single = |v: &Villager| v.partner.is_none() && !v.is_child(s.tick, cfg);
    let v = &s.villagers[i];
    if !single(v) {
        return None;
    }
    let age = |v: &Villager| v.age_years(s.tick, &cfg.time);
    let chats = |id: u32| v.affinity.iter().find(|f| f.0 == id).map_or(0, |f| f.1);
    let all = s.villagers.iter().enumerate();
    all.filter(|(j, o)| *j != i && single(o) && !close_family(v, o))
        .map(|(j, o)| (j, o.id, age(v).abs_diff(age(o))))
        .filter(|&(_, _, apart)| apart <= COMPANY_YEARS)
        .min_by_key(|&(_, id, apart)| (std::cmp::Reverse(chats(id)), apart, id))
        .map(|(j, _, _)| j)
}

fn partnering(s: &mut SimState, cfg: &SimConfig) {
    let l = &cfg.life;
    let tick = s.tick;
    let single_adult = |v: &Villager| v.partner.is_none() && !v.is_child(tick, cfg);
    let mut taken: BTreeSet<u32> = BTreeSet::new();
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (i, v) in s.villagers.iter().enumerate() {
        if !single_adult(v) || taken.contains(&v.id) {
            continue;
        }
        let best = v
            .affinity
            .iter()
            .filter(|&&(u, n)| n >= l.partner_chats && u != v.id && !taken.contains(&u))
            .filter_map(|&(u, n)| {
                let j = s.villagers.binary_search_by_key(&u, |o| o.id).ok()?;
                let o = &s.villagers[j];
                (single_adult(o) && !close_family(v, o)).then_some((n, std::cmp::Reverse(u), j))
            })
            .max();
        if let Some((_, std::cmp::Reverse(u), j)) = best {
            taken.insert(v.id);
            taken.insert(u);
            pairs.push((i, j));
        }
    }
    for (i, j) in pairs {
        let (a, b) = (s.villagers[i].id, s.villagers[j].id);
        s.villagers[i].partner = Some(b);
        s.villagers[j].partner = Some(a);
        let event = Event::Partnered {
            a: s.villagers[i].name.clone(),
            b: s.villagers[j].name.clone(),
        };
        s.chronicle.push(tick, event);
    }
}

fn can_bear(v: &Villager, tick: u64, cfg: &SimConfig) -> bool {
    let age = v.age_years(tick, &cfg.time);
    (cfg.life.birth_min_age..=cfg.life.birth_max_age).contains(&age) && v.birth_ready_tick <= tick
}

fn births(s: &mut SimState, cfg: &SimConfig) {
    // Nobody has another child while somebody has no bed.
    if s.needs() == Some(Need::NoBed) {
        return;
    }
    let l = &cfg.life;
    let tick = s.tick;
    // Couples, each once (lower id first), in id order.
    let couples: Vec<(usize, usize)> = s
        .villagers
        .iter()
        .enumerate()
        .filter_map(|(i, v)| {
            let p = v.partner.filter(|&p| p > v.id)?;
            let j = s.villagers.binary_search_by_key(&p, |o| o.id).ok()?;
            Some((i, j))
        })
        .collect();
    let cap = s.town_cap(cfg);
    for (i, j) in couples {
        let (a, b) = (&s.villagers[i], &s.villagers[j]);
        let housed = a.home.or(b.home);
        let pop = s.villagers.len() as u32;
        if pop >= cap {
            break;
        }
        let fed = s.camp.food >= pop.saturating_mul(l.birth_food_per_villager);
        if housed.is_none() || !fed || !can_bear(a, tick, cfg) || !can_bear(b, tick, cfg) {
            continue;
        }
        if !s.rng.chance_ppm(l.birth_daily_ppm) {
            continue;
        }
        let home_tile = housed.and_then(|h| s.buildings.iter().find(|b| b.id == h).map(|b| b.tile));
        let tile = home_tile.unwrap_or(a.tile);
        let parents = [Some(a.id), Some(b.id)];
        let names = [a.name.clone(), b.name.clone()];

        let id = s.next_villager_id;
        s.next_villager_id += 1;
        let w = s.world.width();
        let mut child = Villager::spawn(id, tile, tick, w, &mut s.rng, &cfg.villagers);
        child.age_days_at_spawn = 0;
        child.parents = parents;
        // Lives with the family; homes are counted by adult residents.
        child.home = housed;
        let event = Event::Born {
            id,
            name: child.name.clone(),
            parents: names,
        };
        s.villagers.push(child);

        // The spacing is in life days.
        let life_day = u64::from(cfg.time.ticks_per_day / cfg.time.life_days_per_day);
        let ready = tick + u64::from(l.birth_cooldown_days) * life_day;
        for k in [i, j] {
            s.villagers[k].children += 1;
            s.villagers[k].birth_ready_tick = ready;
        }
        s.chronicle.push(tick, event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hazard_is_linear_between_elder_and_oldest() {
        let l = SimConfig::embedded().unwrap().life;
        let mid = (l.elder_age + l.max_age - 1) / 2;
        let p = old_age_daily_ppm(mid, &l);
        assert!(p > l.elder_daily_ppm && p < l.oldest_daily_ppm, "{p}");
        assert_eq!(old_age_daily_ppm(l.max_age - 1, &l), l.oldest_daily_ppm);
    }
}
