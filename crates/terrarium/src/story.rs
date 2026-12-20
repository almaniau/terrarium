//! Words for what the sim records: chronicle lines, lineage, buildings, the
//! settlement's label, letters from time away, and the daily card. Pure functions, so the wording is unit-tested and
//! the drawing code only lays text out.

use terrarium_core::away::{Letter, LetterBody};
use terrarium_core::camp::{self, Building, BuildingKind};
use terrarium_core::chronicle::{Entry, Event};
use terrarium_core::neighbors::RequestKind;
use terrarium_core::overseer::SOURCES;
use terrarium_core::settlement::Settlement;
use terrarium_core::terrain::Terrain;
use terrarium_core::time::{self, Calendar, Date, TimeConfig, WorldClock};
use terrarium_core::villager::Villager;
use terrarium_core::{SimConfig, SimState};

/// One chronicle event as a sentence, without the date.
pub fn event_text(e: &Event) -> String {
    match e {
        Event::Founded { .. } => "The band made camp".into(),
        Event::RecordsBegin => "Records begin".into(),
        Event::NewYear { year } => format!("Year {year} begins"),
        Event::Born { name, parents, .. } => {
            format!("{name} was born to {} and {}", parents[0], parents[1])
        }
        Event::Partnered { a, b } => format!("{a} and {b} became partners"),
        Event::Died { name, age, .. } => format!("{name} died at {age}"),
        Event::Left { name, .. } => format!("{name} left to find food"),
        Event::Arrived { name, .. } => format!("{name} arrived as a traveler"),
        Event::TierReached { tier } => format!("The settlement became a {}", tier.name()),
        Event::Built { kind } => {
            format!("Villagers finished a {}", kind.name().to_lowercase())
        }
        Event::Renamed { old, new, .. } => format!("{old} is now called {new}"),
        Event::SettlementRenamed { old, new } => format!("{old} was renamed {new}"),
        Event::CameOfAge { name, .. } => format!("{name} came of age"),
        Event::BecameElder { name, .. } => format!("{name} became an elder"),
        Event::Retired { name, age, .. } => format!("{name} retired at {age}"),
        Event::Helped { name, kind, .. } => {
            format!("You granted {name}'s wish for {}", request_text(*kind))
        }
        Event::Sighted { name, side, .. } => {
            format!("{name} sighted new land to the {}", side.name())
        }
    }
}

/// "Dec 10, 2026".
fn date_text(d: &Date) -> String {
    format!("{} {}, {}", d.month_name(), d.day, d.year)
}

/// The local date at `tick`, as the player's calendar shows it.
pub fn date_label(tick: u64, clock: &WorldClock, t: &TimeConfig) -> String {
    date_text(&clock.calendar(tick, t).date)
}

/// "3:45 PM" for a minute of the day.
pub fn time_label(minute_of_day: u32) -> String {
    let (h, m) = ((minute_of_day / 60) % 24, minute_of_day % 60);
    let (h12, half) = match h {
        0 => (12, "AM"),
        1..=11 => (h, "AM"),
        12 => (12, "PM"),
        _ => (h - 12, "PM"),
    };
    format!("{h12}:{m:02} {half}")
}

/// "Thu" for a date (1970-01-01 was a Thursday).
fn weekday(d: &Date) -> &'static str {
    const NAMES: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    NAMES[time::days_from_civil(d.year, d.month, d.day).rem_euclid(7) as usize]
}

/// "Thu, Dec 10, 2026  3:45 PM  Winter" for the top bar.
pub fn top_date_text(c: &Calendar) -> String {
    format!(
        "{}, {}  {}  {}",
        weekday(&c.date),
        date_text(&c.date),
        time_label(c.minute_of_day),
        c.season.name()
    )
}

/// A dated chronicle line.
pub fn chronicle_line(e: &Entry, clock: &WorldClock, t: &TimeConfig) -> String {
    format!("{}: {}", date_label(e.tick, clock, t), event_text(&e.event))
}

/// "Fernley (Hamlet)" for the top bar.
pub fn settlement_text(s: &Settlement) -> String {
    format!("{} ({})", s.name, s.tier.name())
}

/// "1 hour", "3 hours": a count with its noun, plural when not one.
fn counted(n: u64, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

/// How long `ticks` of world time is, in words: minutes under an hour,
/// hours under a day, days and hours under a week, then whole days.
pub fn duration_text(ticks: u64, t: &TimeConfig) -> String {
    let tph = t.ticks_per_hour().max(1);
    let minutes = ticks * 60 / tph;
    if minutes == 0 {
        return "a moment".into();
    }
    if minutes < 60 {
        return counted(minutes, "minute");
    }
    let hours = ticks / tph;
    if hours < 24 {
        return counted(hours, "hour");
    }
    let (days, rest) = (hours / 24, hours % 24);
    if days >= 7 || rest == 0 {
        counted(days, "day")
    } else {
        format!("{} and {}", counted(days, "day"), counted(rest, "hour"))
    }
}

/// A letter as lines: what changed, what happened, how the time passed,
/// then the latest notable events, dated.
pub fn letter_lines(letter: &Letter, clock: &WorldClock, t: &TimeConfig) -> Vec<String> {
    let r = match &letter.body {
        LetterBody::Away(r) => r,
        LetterBody::Thanks { name, kind, .. } => {
            let mut lines = vec![format!("A thank-you from {name}")];
            lines.extend(wrap(
                &format!(
                    "Thank you for {}! It means more than you know. {name}",
                    request_text(*kind)
                ),
                LETTER_CHARS,
            ));
            return lines;
        }
        LetterBody::Note { name, text, .. } => {
            let mut lines = vec![format!("A note from {name}")];
            lines.extend(wrap(text, LETTER_CHARS));
            return lines;
        }
        LetterBody::Farewell {
            name, age, hearts, ..
        } => {
            let mut lines = vec![format!("Farewell from {name}")];
            lines.extend(wrap(
                &format!(
                    "After {age} good years I am retiring to a quiet cottage over the \
                     hills. Thank you for watching over us."
                ),
                LETTER_CHARS,
            ));
            if *hearts > 0 {
                lines.push(format!(
                    "We were friends: {}",
                    counted(u64::from(*hearts), "heart")
                ));
            }
            lines.push(name.clone());
            return lines;
        }
        LetterBody::Sighted { name, side, .. } => {
            let mut lines = vec![format!("News from {name}")];
            lines.extend(wrap(
                &format!(
                    "I went past the edge of the land we know, and there is an island to \
                     the {}! I can't wait to see more of it. {name}",
                    side.name()
                ),
                LETTER_CHARS,
            ));
            return lines;
        }
    };
    let mut lines = vec![
        format!(
            "While you were away ({})",
            duration_text(r.to_tick.saturating_sub(r.from_tick), t)
        ),
        format!(
            "Population {} -> {}, food {} -> {}",
            r.population_before, r.population_after, r.food_before, r.food_after
        ),
    ];
    if r.tier_after > r.tier_before {
        lines.push(format!(
            "The settlement grew into a {}",
            r.tier_after.name()
        ));
    }
    let happened: Vec<String> = [
        (r.born, "{} born"),
        // Elders retire since M7; older saves counted deaths here.
        (r.died, "{} said goodbye"),
        (r.left, "{} left"),
        (r.arrived, "{} arrived"),
    ]
    .into_iter()
    .filter(|&(n, _)| n > 0)
    .map(|(n, f)| f.replace("{}", &n.to_string()))
    .chain(
        [
            (r.partnered, "new couple"),
            (r.built, "building"),
            (r.birthdays, "birthday"),
        ]
        .into_iter()
        .filter(|&(n, _)| n > 0)
        .map(|(n, noun)| counted(u64::from(n), noun)),
    )
    .collect();
    lines.push(if happened.is_empty() {
        "A quiet time: nothing much happened".into()
    } else {
        happened.join(", ")
    });
    let mut spent = Vec::new();
    if r.rested_ticks > 0 {
        spent.push(format!(
            "The world rested for {}",
            duration_text(r.rested_ticks, t)
        ));
    }
    if r.quiet_days > 0 {
        spent.push(format!(
            "{} passed",
            counted(u64::from(r.quiet_days), "quiet day")
        ));
    }
    if r.simulated_ticks > 0 {
        let d = duration_text(r.simulated_ticks, t);
        let verb = if d.starts_with("1 ") && !d.contains(" and ") {
            "was"
        } else {
            "were"
        };
        spent.push(format!("{d} {verb} lived in full"));
    }
    if !spent.is_empty() {
        lines.push(spent.join(", then "));
    }
    lines.extend(r.highlights.iter().map(|e| chronicle_line(e, clock, t)));
    lines
}

/// "Good morning" from 05:00, "Good afternoon" from noon, "Good evening"
/// from 17:00 through the night.
pub fn greeting(minute_of_day: u32) -> &'static str {
    match minute_of_day / 60 {
        5..=11 => "Good morning",
        12..=16 => "Good afternoon",
        _ => "Good evening",
    }
}

/// The card that greets the player each game day: the date, the season, a
/// villager to look in on (the same one all day), and the gift.
pub fn daily_card_lines(sim: &SimState, cfg: &SimConfig) -> Vec<String> {
    let cal = sim.calendar(cfg);
    let mut lines = vec![
        format!(
            "{}! It is {}, {}",
            greeting(cal.minute_of_day),
            weekday(&cal.date),
            date_text(&cal.date)
        ),
        format!(
            "{} in {}",
            cal.season.name(),
            settlement_text(&sim.settlement)
        ),
    ];
    let n = sim.villagers.len() as i64;
    let wish = sim
        .neighbors
        .requests()
        .iter()
        .find_map(|r| sim.villager(r.villager).map(|v| (v, r.kind)));
    lines.push(if let Some((v, kind)) = wish {
        format!("{} wishes for {}", v.name, request_text(kind))
    } else if n == 0 {
        "Nobody lives here yet".into()
    } else {
        let v = &sim.villagers[cal.day.rem_euclid(n) as usize];
        format!(
            "Drop by and see {}, age {}",
            v.name,
            v.age_years(sim.tick, &cfg.time)
        )
    });
    let left = sim.finds.items().len();
    if left > 0 {
        let things = if left == 1 { "thing" } else { "things" };
        lines.push(format!("{left} {things} to find today"));
        if let Some(best) = sim.finds.favorite() {
            let times = match cfg.finds.favorite_pays {
                2 => "double".into(),
                n => format!("{n} times as much"),
            };
            lines.push(format!("{} pay {times}", cfg.finds.def(best).plural));
        }
    }
    let things = sim.specials(cfg);
    let names = things.iter().filter_map(|&id| cfg.catalog.thing(id));
    let names: Vec<&str> = names.map(|t| t.name.as_str()).collect();
    if let [first @ .., last] = &names[..] {
        lines.push(if first.is_empty() {
            format!("Shop: {last}")
        } else {
            format!("Shop: {}, and {last}", first.join(", "))
        });
    }
    lines.push(format!(
        "A gift of {} {} is waiting",
        cfg.economy.gift, cfg.economy.name
    ));
    lines
}

/// The ledger: what is in the wallet, what each part of village life has
/// earned today, and what it earned on the last day that was paid.
pub fn ledger_lines(sim: &SimState, cfg: &SimConfig) -> Vec<String> {
    let name = &cfg.economy.name;
    let (today, last) = (sim.earned_today(cfg), sim.overseer.last_payday());
    let paid_before = last.total() > 0;
    let row = |label: &str, now: &str, then: &str| format!("{label:<20}{now:>10}{then:>14}");
    let amounts = |label: &str, now: u32, then: u32| {
        let then = if paid_before {
            then.to_string()
        } else {
            "-".into()
        };
        row(label, &now.to_string(), &then)
    };
    let mut lines = vec![
        format!("{} {name}", sim.overseer.sprigs()),
        row("", "Today", "Last payday"),
    ];
    lines.extend(
        SOURCES
            .iter()
            .map(|&s| amounts(s.name(), today.amount(s), last.amount(s))),
    );
    lines.push(amounts("Total", today.total(), last.total()));
    lines.push(String::new());
    lines.push(format!(
        "Paid when the day turns at {}.",
        time_label(cfg.time.rollover_hour * 60)
    ));
    lines.push("The gift and what you do by hand pay at once.".into());
    lines
}

/// Letter text wraps at this many characters (the centered panel fits 56).
pub const LETTER_CHARS: usize = 54;

/// What a request asks for, to follow "wishes for".
pub fn request_text(kind: RequestKind) -> &'static str {
    match kind {
        RequestKind::Trees => "a few trees near home",
        RequestKind::Food => "a fuller larder",
        RequestKind::Land => "the ground near home reshaped",
        RequestKind::Company => "a new face in town",
    }
}

/// Which power answers a request, and where.
pub fn request_hint(kind: RequestKind) -> &'static str {
    match kind {
        RequestKind::Trees => "Plant forest near their home",
        RequestKind::Food => "Drop cache or Bless harvest",
        RequestKind::Land => "Terraform near their home",
        RequestKind::Company => "Send traveler",
    }
}

/// `text` broken at spaces into lines of at most `width` characters. A word
/// longer than `width` is cut.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let mut word: Vec<char> = word.chars().collect();
        // Cut words that can never fit.
        while word.len() > width {
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            lines.push(word.drain(..width).collect());
        }
        if word.is_empty() {
            continue;
        }
        let used = line.chars().count();
        if used > 0 && used + 1 + word.len() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.extend(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// The neighbor part of the inspect panel, wrapped to `width`: personality
/// and hearts, today's chatter in quotes, and any open wish with its hint.
pub fn neighbor_lines(sim: &SimState, v: &Villager, cfg: &SimConfig, width: usize) -> Vec<String> {
    let mut lines = wrap(
        &format!(
            "{}, {} of {} hearts",
            sim.personality(v.id).name(),
            sim.hearts(v.id, cfg),
            cfg.neighbors.max_hearts
        ),
        width,
    );
    if let Some(said) = terrarium_core::neighbors::chatter(sim, v.id, cfg) {
        lines.extend(wrap(&format!("\"{said}\""), width));
    }
    if let Some(r) = sim.neighbors.request_of(v.id) {
        lines.extend(wrap(&format!("Wishes for {}", request_text(r.kind)), width));
        lines.extend(wrap(&format!("({})", request_hint(r.kind)), width));
    }
    lines
}

/// The catch-up screen's line.
pub fn catch_up_text(progress: f32) -> String {
    let pct = (progress.clamp(0.0, 1.0) * 100.0).floor() as u32;
    format!("Catching up on time away...  {pct}%")
}

/// `text` cut to at most `max` characters, ending in "..." when cut (if
/// there is room for it).
pub fn fit_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    if max <= 3 {
        return text.chars().take(max).collect();
    }
    let mut out: String = text.chars().take(max - 3).collect();
    out.push_str("...");
    out
}

/// "A", "A and B", or "A, B, and C".
fn join_names(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

fn name_of(sim: &SimState, id: u32) -> Option<String> {
    sim.villager(id).map(|v| v.name.clone())
}

/// Partner, parents, and children of `v`, one line each.
pub fn lineage_lines(sim: &SimState, v: &Villager, cfg: &SimConfig) -> Vec<String> {
    let partner = if v.is_child(sim.tick, cfg) {
        "Partner: none (child)".to_string()
    } else {
        match v.partner {
            Some(p) => format!(
                "Partner: {}",
                name_of(sim, p).unwrap_or_else(|| "one now gone".into())
            ),
            None => "Partner: none".to_string(),
        }
    };

    let parents = match v.parents {
        [None, None] => "Parents: first of the line".to_string(),
        ids => {
            let names: Vec<String> = ids
                .iter()
                .flatten()
                .map(|&p| name_of(sim, p).unwrap_or_else(|| "one now gone".into()))
                .collect();
            if names.iter().all(|n| n == "one now gone") && names.len() == 2 {
                "Parents: both now gone".to_string()
            } else {
                format!("Parents: {}", join_names(&names))
            }
        }
    };

    let living: Vec<String> = sim
        .villagers
        .iter()
        .filter(|c| c.parents.contains(&Some(v.id)))
        .map(|c| c.name.clone())
        .collect();
    let gone = (v.children as usize).saturating_sub(living.len());
    let children = match (living.is_empty(), gone) {
        (true, 0) => "Children: none".to_string(),
        (true, g) => format!("Children: {g} gone"),
        (false, 0) => format!("Children: {}", living.join(", ")),
        (false, g) => format!("Children: {} and {g} gone", living.join(", ")),
    };
    vec![partner, parents, children]
}

/// What a building is and how it is doing, one line each.
pub fn building_lines(sim: &SimState, b: &Building, cfg: &SimConfig) -> Vec<String> {
    let name = b.kind.name();
    if !b.complete() {
        let pct = u64::from(b.progress) * 100 / u64::from(b.required.max(1));
        return vec![
            format!("{name} (building, {pct}%)"),
            "Villagers are building it".to_string(),
        ];
    }
    let detail = match b.kind {
        BuildingKind::Hut => {
            let names: Vec<String> = b
                .residents
                .iter()
                .filter_map(|&id| name_of(sim, id))
                .collect();
            if names.is_empty() {
                "Nobody lives here yet".to_string()
            } else {
                format!("Home to {}", join_names(&names))
            }
        }
        BuildingKind::Farm => {
            let fields: Vec<u32> = camp::around(&sim.world, b.kind, b.tile)
                .into_iter()
                .filter(|&t| sim.world.terrain_at(t as usize) == Terrain::Farmland)
                .collect();
            let food: u32 = fields
                .iter()
                .map(|&t| u32::from(sim.world.amount_at(t as usize)))
                .sum();
            format!("Fields: {}, food ready: {food}", fields.len())
        }
        BuildingKind::Storehouse => "Villagers drop off and take goods here".to_string(),
        BuildingKind::Well => format!(
            "Waters farms within {} tiles",
            cfg.buildings.crops.well_radius
        ),
    };
    vec![name.to_string(), detail]
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrarium_core::away::{AwayReport, Letter, LetterBody};
    use terrarium_core::camp::{Building, BuildingKind};
    use terrarium_core::chronicle::{Entry, Event};
    use terrarium_core::settlement::{Settlement, Tier};
    use terrarium_core::time::{Hemisphere, WorldClock};
    use terrarium_core::villager::DAYS_PER_YEAR_DEFAULT;
    use terrarium_core::{SimConfig, SimState};

    fn s(x: &str) -> String {
        x.to_string()
    }

    #[test]
    fn every_event_reads_as_a_sentence() {
        let cases = [
            (Event::Founded { camp: 0 }, "The band made camp"),
            (Event::RecordsBegin, "Records begin"),
            (Event::NewYear { year: 3 }, "Year 3 begins"),
            (
                Event::Born {
                    id: 1,
                    name: s("Ada"),
                    parents: [s("Bo"), s("Cy")],
                },
                "Ada was born to Bo and Cy",
            ),
            (
                Event::Partnered {
                    a: s("Bo"),
                    b: s("Cy"),
                },
                "Bo and Cy became partners",
            ),
            (
                Event::Died {
                    id: 1,
                    name: s("Bo"),
                    age: 71,
                },
                "Bo died at 71",
            ),
            (
                Event::Left {
                    id: 1,
                    name: s("Bo"),
                },
                "Bo left to find food",
            ),
            (
                Event::Arrived {
                    id: 1,
                    name: s("Eli"),
                },
                "Eli arrived as a traveler",
            ),
            (
                Event::TierReached {
                    tier: Tier::Village,
                },
                "The settlement became a Village",
            ),
            (
                Event::Built {
                    kind: BuildingKind::Storehouse,
                },
                "Villagers finished a storehouse",
            ),
            (
                Event::Renamed {
                    id: 1,
                    old: s("Bo"),
                    new: s("Bob"),
                },
                "Bo is now called Bob",
            ),
            (
                Event::SettlementRenamed {
                    old: s("Ashford"),
                    new: s("Elmby"),
                },
                "Ashford was renamed Elmby",
            ),
        ];
        for (e, want) in cases {
            assert_eq!(event_text(&e), want);
        }
    }

    /// 2026-12-10 15:45 local, five hours west of UTC.
    fn december_clock() -> WorldClock {
        let utc = time::days_from_civil(2026, 12, 10) * 86_400 + 20 * 3600 + 45 * 60;
        WorldClock::starting_at(utc, -5 * 3600, Hemisphere::North)
    }

    #[test]
    fn chronicle_lines_lead_with_the_date() {
        let cfg = SimConfig::embedded().unwrap();
        let c = december_clock();
        assert_eq!(date_label(0, &c, &cfg.time), "Dec 10, 2026");
        let day = u64::from(cfg.time.ticks_per_day);
        assert_eq!(date_label(30 * day, &c, &cfg.time), "Jan 9, 2027");
        let e = Entry {
            tick: 0,
            event: Event::Founded { camp: 0 },
        };
        assert_eq!(
            chronicle_line(&e, &c, &cfg.time),
            "Dec 10, 2026: The band made camp"
        );
    }

    #[test]
    fn times_read_like_a_wall_clock() {
        assert_eq!(time_label(15 * 60 + 45), "3:45 PM");
        assert_eq!(time_label(9 * 60 + 5), "9:05 AM");
        assert_eq!(time_label(0), "12:00 AM");
        assert_eq!(time_label(12 * 60), "12:00 PM");
        assert_eq!(time_label(23 * 60 + 59), "11:59 PM");
    }

    #[test]
    fn the_top_bar_shows_weekday_date_time_and_season() {
        let cfg = SimConfig::embedded().unwrap();
        let cal = december_clock().calendar(0, &cfg.time);
        assert_eq!(top_date_text(&cal), "Thu, Dec 10, 2026  3:45 PM  Winter");
    }

    #[test]
    fn the_settlement_label_names_its_tier() {
        let st = Settlement {
            name: s("Fernley"),
            tier: Tier::Hamlet,
        };
        assert_eq!(settlement_text(&st), "Fernley (Hamlet)");
    }

    #[test]
    fn long_text_is_clipped_with_an_ellipsis() {
        assert_eq!(fit_chars("Short", 10), "Short");
        assert_eq!(fit_chars("A very long line", 8), "A ver...");
        assert_eq!(fit_chars("Anything", 2), "An");
        assert_eq!(fit_chars("", 5), "");
    }

    /// A sim where villager 0 and 1 are partners with a child (villager 2's
    /// slot reused), and villager 3 is a first-generation single.
    fn family() -> (SimConfig, SimState, [u32; 3]) {
        let cfg = SimConfig::embedded().unwrap();
        let mut sim = SimState::new(42, &cfg).unwrap();
        let (a, b, c) = (
            sim.villagers[0].id,
            sim.villagers[1].id,
            sim.villagers[2].id,
        );
        sim.villagers[0].partner = Some(b);
        sim.villagers[1].partner = Some(a);
        sim.villagers[0].children = 1;
        sim.villagers[1].children = 1;
        sim.villagers[2].parents = [Some(a), Some(b)];
        sim.villagers[2].age_days_at_spawn = 3 * DAYS_PER_YEAR_DEFAULT;
        (cfg, sim, [a, b, c])
    }

    #[test]
    fn lineage_names_partner_parents_and_children() {
        let (cfg, sim, [a, b, c]) = family();
        let name = |id| sim.villager(id).unwrap().name.clone();
        let lines = lineage_lines(&sim, sim.villager(a).unwrap(), &cfg);
        assert_eq!(lines[0], format!("Partner: {}", name(b)));
        assert_eq!(lines[1], "Parents: first of the line");
        assert_eq!(lines[2], format!("Children: {}", name(c)));

        let kid = lineage_lines(&sim, sim.villager(c).unwrap(), &cfg);
        assert_eq!(kid[0], "Partner: none (child)");
        assert_eq!(kid[1], format!("Parents: {} and {}", name(a), name(b)));
        assert_eq!(kid[2], "Children: none");

        let single = lineage_lines(&sim, &sim.villagers[3], &cfg);
        assert_eq!(single[0], "Partner: none");
    }

    #[test]
    fn lineage_remembers_family_who_are_gone() {
        let (cfg, mut sim, [a, b, c]) = family();
        let b_name = sim.villager(b).unwrap().name.clone();
        let i = sim.villagers.iter().position(|v| v.id == b).unwrap();
        sim.villagers.remove(i);
        let kid = lineage_lines(&sim, sim.villager(c).unwrap(), &cfg);
        let a_name = sim.villager(a).unwrap().name.clone();
        assert_eq!(kid[1], format!("Parents: {a_name} and one now gone"));
        assert!(!kid[1].contains(&b_name));
        // Children counted by the parent even if some are gone.
        sim.villagers[0].children = 2;
        let parent = lineage_lines(&sim, sim.villager(a).unwrap(), &cfg);
        let c_name = sim.villager(c).unwrap().name.clone();
        assert_eq!(parent[2], format!("Children: {c_name} and 1 gone"));
    }

    fn building(kind: BuildingKind, progress: u32, residents: Vec<u32>) -> Building {
        Building {
            id: 4,
            kind,
            tile: 0,
            progress,
            required: 200,
            capacity: 2,
            residents,
        }
    }

    #[test]
    fn building_lines_describe_progress_and_purpose() {
        let (cfg, sim, [a, b, _]) = family();
        let name = |id| sim.villager(id).unwrap().name.clone();

        let site = building_lines(&sim, &building(BuildingKind::Farm, 50, vec![]), &cfg);
        assert_eq!(site[0], "Farm (building, 25%)");

        let hut = building_lines(&sim, &building(BuildingKind::Hut, 200, vec![a, b]), &cfg);
        assert_eq!(hut[0], "Hut");
        assert_eq!(hut[1], format!("Home to {} and {}", name(a), name(b)));
        let empty = building_lines(&sim, &building(BuildingKind::Hut, 200, vec![]), &cfg);
        assert_eq!(empty[1], "Nobody lives here yet");

        let well = building_lines(&sim, &building(BuildingKind::Well, 200, vec![]), &cfg);
        assert_eq!(
            well[1],
            format!(
                "Waters farms within {} tiles",
                cfg.buildings.crops.well_radius
            )
        );
        let store = building_lines(&sim, &building(BuildingKind::Storehouse, 200, vec![]), &cfg);
        assert_eq!(store[1], "Villagers drop off and take goods here");
        let farm = building_lines(&sim, &building(BuildingKind::Farm, 200, vec![]), &cfg);
        assert!(farm[1].starts_with("Fields: "), "{}", farm[1]);
    }

    #[test]
    fn milestone_birthdays_read_as_sentences() {
        let of_age = Event::CameOfAge {
            id: 1,
            name: s("Ada"),
        };
        let elder = Event::BecameElder {
            id: 2,
            name: s("Bo"),
        };
        assert_eq!(event_text(&of_age), "Ada came of age");
        assert_eq!(event_text(&elder), "Bo became an elder");
    }

    #[test]
    fn durations_read_naturally() {
        let t = SimConfig::embedded().unwrap().time;
        let h = t.ticks_per_hour();
        assert_eq!(duration_text(0, &t), "a moment");
        assert_eq!(duration_text(h / 60, &t), "1 minute");
        assert_eq!(duration_text(h / 60 * 45, &t), "45 minutes");
        assert_eq!(duration_text(h, &t), "1 hour");
        assert_eq!(duration_text(3 * h + h / 2, &t), "3 hours");
        assert_eq!(duration_text(24 * h, &t), "1 day");
        assert_eq!(duration_text(25 * h, &t), "1 day and 1 hour");
        assert_eq!(duration_text(51 * h, &t), "2 days and 3 hours");
        assert_eq!(duration_text(100 * 24 * h + 5 * h, &t), "100 days");
    }

    fn report(t: &TimeConfig) -> AwayReport {
        let h = t.ticks_per_hour();
        AwayReport {
            from_tick: 0,
            to_tick: 75 * h,
            rested_ticks: 39 * h,
            quiet_days: 1,
            simulated_ticks: 12 * h,
            population_before: 9,
            population_after: 14,
            food_before: 50,
            food_after: 84,
            tier_before: Tier::Camp,
            tier_after: Tier::Hamlet,
            born: 4,
            died: 1,
            left: 0,
            arrived: 1,
            partnered: 2,
            built: 3,
            birthdays: 2,
            highlights: vec![
                Entry {
                    tick: 40 * h,
                    event: Event::Partnered {
                        a: s("Bo"),
                        b: s("Cy"),
                    },
                },
                Entry {
                    tick: 70 * h,
                    event: Event::CameOfAge {
                        id: 3,
                        name: s("Ada"),
                    },
                },
            ],
        }
    }

    #[test]
    fn a_letter_tells_what_happened() {
        let t = SimConfig::embedded().unwrap().time;
        let clock = WorldClock::starting_at(1_796_061_600, 0, Hemisphere::North);
        let r = report(&t);
        let letter = Letter {
            tick: r.to_tick,
            read: false,
            body: LetterBody::Away(r.clone()),
        };
        let lines = letter_lines(&letter, &clock, &t);
        assert_eq!(lines[0], "While you were away (3 days and 3 hours)");
        let has = |want: &str| lines.iter().any(|l| l == want);
        assert!(has("Population 9 -> 14, food 50 -> 84"), "{lines:?}");
        assert!(has("The settlement grew into a Hamlet"), "{lines:?}");
        assert!(
            has("4 born, 1 said goodbye, 1 arrived, 2 new couples, 3 buildings, 2 birthdays"),
            "{lines:?}"
        );
        assert!(
            has(
                "The world rested for 1 day and 15 hours, then 1 quiet day passed, then 12 hours were lived in full"
            ),
            "{lines:?}"
        );
        let n = lines.len();
        assert_eq!(lines[n - 2], chronicle_line(&r.highlights[0], &clock, &t));
        assert_eq!(lines[n - 1], chronicle_line(&r.highlights[1], &clock, &t));
    }

    #[test]
    fn a_short_letter_skips_what_did_not_happen() {
        let t = SimConfig::embedded().unwrap().time;
        let clock = WorldClock::default();
        let mut r = report(&t);
        let h = t.ticks_per_hour();
        r.to_tick = 2 * h;
        (r.rested_ticks, r.quiet_days, r.simulated_ticks) = (0, 0, 2 * h);
        (r.born, r.died, r.arrived, r.partnered, r.built, r.birthdays) = (0, 0, 0, 0, 0, 0);
        r.tier_after = r.tier_before;
        r.highlights.clear();
        let letter = Letter {
            tick: r.to_tick,
            read: true,
            body: LetterBody::Away(r),
        };
        let lines = letter_lines(&letter, &clock, &t);
        assert_eq!(
            lines,
            vec![
                s("While you were away (2 hours)"),
                s("Population 9 -> 14, food 50 -> 84"),
                s("A quiet time: nothing much happened"),
                s("2 hours were lived in full"),
            ]
        );
    }

    #[test]
    fn the_daily_card_greets_and_points_to_a_villager() {
        let cfg = SimConfig::embedded().unwrap();
        let sim = SimState::new(42, &cfg).unwrap();
        let lines = daily_card_lines(&sim, &cfg);
        // The default world starts at 08:00 on Mar 21, 2026.
        assert_eq!(lines[0], "Good morning! It is Sat, Mar 21, 2026");
        assert_eq!(
            lines[1],
            format!("Spring in {}", settlement_text(&sim.settlement))
        );
        assert!(
            sim.villagers.iter().any(|v| lines[2].contains(&v.name)),
            "a villager to visit: {}",
            lines[2]
        );
        assert_eq!(lines.last().unwrap(), "A gift of 40 Sprigs is waiting");
        assert_eq!(daily_card_lines(&sim, &cfg), lines, "the same all day");
    }

    #[test]
    fn the_daily_card_names_todays_specials() {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        let mut seen = std::collections::HashSet::new();
        for _ in 0..8 {
            let lines = daily_card_lines(&sim, &cfg);
            let line = lines.iter().find(|l| l.starts_with("Shop: "));
            let line = line.unwrap_or_else(|| panic!("{lines:?}"));
            for id in sim.specials(&cfg) {
                assert!(line.contains(&cfg.catalog.thing(id).unwrap().name));
            }
            assert!(line.chars().count() <= 51, "{line}");
            seen.insert(line.clone());
            for _ in 0..cfg.time.ticks_per_day {
                sim.step(&cfg);
            }
        }
        assert!(seen.len() >= 8, "they change every day");
    }

    #[test]
    fn the_daily_card_tells_what_there_is_to_find() {
        let cfg = SimConfig::embedded().unwrap();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        let best = cfg.finds.def(sim.finds.favorite().unwrap());
        let lines = daily_card_lines(&sim, &cfg);
        let i = lines.iter().position(|l| l == "8 things to find today");
        let i = i.unwrap_or_else(|| panic!("what there is to find: {lines:?}"));
        assert_eq!(lines[i + 1], format!("{} pay double", best.plural));
        assert_eq!(lines.last().unwrap(), "A gift of 40 Sprigs is waiting");
        assert!(lines.iter().all(|l| l.chars().count() <= 51));
        // It counts what is left.
        let items = sim.finds.items().to_vec();
        for f in &items[1..] {
            sim.pick_find(f.tile, &cfg);
        }
        let lines = daily_card_lines(&sim, &cfg);
        assert!(lines.iter().any(|l| l == "1 thing to find today"));
        sim.pick_find(items[0].tile, &cfg);
        let lines = daily_card_lines(&sim, &cfg);
        assert!(
            !lines
                .iter()
                .any(|l| l.contains("to find") || l.contains("double"))
        );
    }

    #[test]
    fn the_ledger_shows_where_todays_sprigs_came_from() {
        let cfg = SimConfig::embedded().unwrap();
        let mut sim = SimState::new(42, &cfg).unwrap();
        let people = sim.villagers.len() as u32;
        let village = 20 + 4 * people;
        let row = |lines: &[String], name: &str| -> Vec<String> {
            let l = lines.iter().find(|l| l.starts_with(name));
            let l = l.unwrap_or_else(|| panic!("no {name} row in {lines:?}"));
            l[name.len()..].split_whitespace().map(Into::into).collect()
        };
        sim.claim_gift(&cfg);
        let lines = ledger_lines(&sim, &cfg);
        assert_eq!(lines[0], "90 Sprigs");
        assert_eq!(
            row(&lines, "The village"),
            [village.to_string(), "-".into()]
        );
        assert_eq!(row(&lines, "Harvests"), ["0", "-"]);
        assert_eq!(row(&lines, "Morning gift"), ["40", "-"]);
        for earned_by_hand in ["Finds and treasure", "Plantings", "Favors"] {
            assert_eq!(row(&lines, earned_by_hand), ["0", "-"]);
        }
        assert!(
            lines.last().unwrap().contains("at once"),
            "what is not paid at the day's turn: {lines:?}"
        );
        assert_eq!(
            row(&lines, "Total"),
            [(village + 40).to_string(), "-".into()]
        );
        assert!(
            lines.iter().any(|l| l.contains("5:00 AM")),
            "when the day is paid: {lines:?}"
        );

        // The next day, yesterday's page stands beside the new one.
        sim.step(&cfg);
        sim.quiet_day(&cfg);
        let lines = ledger_lines(&sim, &cfg);
        assert_eq!(lines[0], format!("{} Sprigs", sim.overseer.sprigs()));
        assert_eq!(row(&lines, "Morning gift"), ["0", "40"]);
        let both = row(&lines, "Total");
        assert_eq!(both[1], sim.overseer.last_payday().total().to_string());
        assert!(both[0].parse::<u32>().unwrap() > 0);
        for l in &lines {
            assert!(l.chars().count() <= 51, "fits a small window: {l}");
        }
    }

    #[test]
    fn greetings_follow_the_hour() {
        assert_eq!(greeting(5 * 60), "Good morning");
        assert_eq!(greeting(11 * 60 + 59), "Good morning");
        assert_eq!(greeting(12 * 60), "Good afternoon");
        assert_eq!(greeting(17 * 60), "Good evening");
        assert_eq!(greeting(2 * 60), "Good evening");
    }

    #[test]
    fn catch_up_progress_reads_as_a_percentage() {
        assert_eq!(catch_up_text(0.0), "Catching up on time away...  0%");
        assert_eq!(catch_up_text(0.425), "Catching up on time away...  42%");
        assert_eq!(catch_up_text(1.0), "Catching up on time away...  100%");
        assert_eq!(catch_up_text(1.7), "Catching up on time away...  100%");
        assert_eq!(catch_up_text(-1.0), "Catching up on time away...  0%");
    }

    // ------------------------------------------------------------ M7 neighbors

    use terrarium_core::neighbors::{REQUEST_KINDS, RequestKind};

    /// A fast-clock sim where everyone asks for `kind`, after the first day
    /// change, so a wish is open.
    fn wishing(kind: RequestKind) -> (SimConfig, SimState) {
        let mut cfg = SimConfig::embedded().unwrap().with_fast_clock();
        cfg.neighbors.request_daily_ppm = 1_000_000;
        for p in &mut cfg.neighbors.personalities {
            p.requests = vec![(kind, 1)];
        }
        let mut sim = SimState::new(42, &cfg).unwrap();
        let day = sim.calendar(&cfg).day;
        while sim.calendar(&cfg).day == day {
            sim.step(&cfg);
        }
        assert!(!sim.neighbors.requests().is_empty(), "precondition: a wish");
        (cfg, sim)
    }

    #[test]
    fn retirements_and_answered_wishes_read_as_sentences() {
        assert_eq!(
            event_text(&Event::Retired {
                id: 1,
                name: s("Ada"),
                age: 81
            }),
            "Ada retired at 81"
        );
        assert_eq!(
            event_text(&Event::Helped {
                id: 1,
                name: s("Ada"),
                kind: RequestKind::Trees
            }),
            "You granted Ada's wish for a few trees near home"
        );
    }

    #[test]
    fn every_wish_has_words_and_a_hint() {
        for k in REQUEST_KINDS {
            assert!(!request_text(k).is_empty(), "{k:?}");
            assert!(!request_hint(k).is_empty(), "{k:?}");
        }
        assert_eq!(
            request_hint(RequestKind::Food),
            "Drop cache or Bless harvest"
        );
        assert_eq!(
            request_hint(RequestKind::Trees),
            "Plant forest near their home"
        );
    }

    #[test]
    fn wrap_breaks_at_spaces_and_cuts_long_words() {
        assert_eq!(wrap("", 10), Vec::<String>::new());
        assert_eq!(wrap("one two three", 7), vec![s("one two"), s("three")]);
        assert_eq!(wrap("one two three", 100), vec![s("one two three")]);
        assert_eq!(wrap("abcdefghij", 4), vec![s("abcd"), s("efgh"), s("ij")]);
        for line in wrap("Morning! Isn't Fernley looking lovely this spring?", 12) {
            assert!(line.chars().count() <= 12, "{line}");
        }
    }

    #[test]
    fn the_panel_shows_personality_hearts_and_todays_chatter() {
        let cfg = SimConfig::embedded().unwrap();
        let mut sim = SimState::new(42, &cfg).unwrap();
        let id = sim.villagers[0].id;
        sim.visit(id, &cfg);
        let v = sim.villager(id).unwrap().clone();
        let lines = neighbor_lines(&sim, &v, &cfg, 30);
        assert_eq!(
            lines[0],
            format!("{}, 0 of 5 hearts", sim.personality(id).name())
        );
        let said = terrarium_core::neighbors::chatter(&sim, id, &cfg).unwrap();
        let quoted: String = lines[1..].join(" ");
        assert!(quoted.starts_with('"'), "{lines:?}");
        assert!(quoted.contains(&said[..said.len().min(10)]), "{lines:?}");
        assert!(lines.iter().all(|l| l.chars().count() <= 30), "{lines:?}");
        assert!(
            !lines.iter().any(|l| l.starts_with("Wishes")),
            "no wish yet"
        );
    }

    #[test]
    fn the_panel_shows_an_open_wish_and_how_to_grant_it() {
        let (cfg, sim) = wishing(RequestKind::Food);
        let r = sim.neighbors.requests()[0].clone();
        let v = sim.villager(r.villager).unwrap().clone();
        let lines = neighbor_lines(&sim, &v, &cfg, 60);
        assert!(
            lines.contains(&format!("Wishes for {}", request_text(RequestKind::Food))),
            "{lines:?}"
        );
        assert!(
            lines.contains(&format!("({})", request_hint(RequestKind::Food))),
            "{lines:?}"
        );
    }

    fn letter(body: LetterBody) -> Letter {
        Letter {
            tick: 0,
            read: false,
            body,
        }
    }

    #[test]
    fn villager_letters_read_as_letters() {
        let t = SimConfig::embedded().unwrap().time;
        let clock = WorldClock::default();
        let thanks = letter_lines(
            &letter(LetterBody::Thanks {
                id: 1,
                name: s("Ada"),
                kind: RequestKind::Food,
            }),
            &clock,
            &t,
        );
        assert_eq!(thanks[0], "A thank-you from Ada");
        assert!(
            thanks.join(" ").contains(request_text(RequestKind::Food)),
            "{thanks:?}"
        );

        let long = "word ".repeat(40);
        let note = letter_lines(
            &letter(LetterBody::Note {
                id: 1,
                name: s("Bo"),
                text: long.trim().to_string(),
            }),
            &clock,
            &t,
        );
        assert_eq!(note[0], "A note from Bo");
        assert!(note.len() > 2, "long notes wrap: {note:?}");
        assert!(note.iter().all(|l| l.chars().count() <= LETTER_CHARS));

        let bye = letter_lines(
            &letter(LetterBody::Farewell {
                id: 1,
                name: s("Cy"),
                age: 82,
                hearts: 3,
            }),
            &clock,
            &t,
        );
        assert_eq!(bye[0], "Farewell from Cy");
        assert!(bye.join(" ").contains("82"), "{bye:?}");
        assert!(bye.join(" ").contains("3 hearts"), "{bye:?}");
    }

    #[test]
    fn news_of_a_new_island_says_who_saw_it_and_where() {
        let t = SimConfig::embedded().unwrap().time;
        let clock = WorldClock::default();
        let side = terrarium_core::regions::Side::NorthEast;
        let news = letter_lines(
            &letter(LetterBody::Sighted {
                id: 1,
                name: s("Ada"),
                side,
            }),
            &clock,
            &t,
        );
        assert_eq!(news[0], "News from Ada");
        assert!(news.join(" ").contains("northeast"), "{news:?}");
        assert!(news.iter().all(|l| l.chars().count() <= LETTER_CHARS));
        assert_eq!(
            event_text(&Event::Sighted {
                id: 1,
                name: s("Ada"),
                side
            }),
            "Ada sighted new land to the northeast"
        );
    }

    #[test]
    fn goodbyes_in_the_away_letter_count_retirements() {
        let t = SimConfig::embedded().unwrap().time;
        let clock = WorldClock::default();
        let r = report(&t);
        let lines = letter_lines(&letter(LetterBody::Away(r)), &clock, &t);
        assert!(
            lines.iter().any(|l| l.contains("1 said goodbye")),
            "{lines:?}"
        );
    }

    #[test]
    fn the_daily_card_points_to_a_neighbor_with_a_wish() {
        let (cfg, sim) = wishing(RequestKind::Trees);
        let r = &sim.neighbors.requests()[0];
        let name = &sim.villager(r.villager).unwrap().name;
        let lines = daily_card_lines(&sim, &cfg);
        assert_eq!(
            lines[2],
            format!("{name} wishes for {}", request_text(RequestKind::Trees))
        );
    }
}
