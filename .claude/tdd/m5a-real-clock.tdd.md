# TDD evidence: M5a Real clock (the world runs on the player's time)

Branch `m5-real-clock`, cut from `main` at `da814e9` (M4b merged). Source plan: the M5 plan revised in session after "Lets make it closer to animal crossing", approved with "Yes continue." (defaults: 05:00 rollover, Northern Hemisphere; the 12-hour simulated window and 30 quiet days belong to M5b). Two TDD cycles (core, app), a fixture checkpoint, and a pacing cycle found by balance runs.

## User journeys

1. As a player, I want the world's day, night, date, and seasons to be my own, so that checking in feels like visiting a place that shares my time.
2. As a player, I want villagers to keep walking at a natural speed while their lives unfold over real days and weeks, so that there is always something to watch and something new tomorrow.
3. As a player, I want the settlement to grow on a gentle schedule (Hamlet in the first week, Village in about a month, Town in a season), so that progress is visible but not rushed.
4. As a player, I want my existing world to come with me, so that its history keeps its meaning.
5. As a developer, I want pause and speed-up kept for testing, so that I can tune without waiting days.

## Design (as built)

- `ticks_per_day` 864,000 (10 Hz). `pace` 72: villagers walk every tick, but needs, work, and the land advance on slow ticks (every 7.2 s), so a real day holds as much living as the original 20-minute day. Implemented by gating, not by rescaling every rate: `TimeConfig::is_slow_tick`.
- Calendar from `WorldClock` (Unix time of tick 0, UTC offset, hemisphere): local time, a game day turning at 05:00, seasons by month, New Year at midnight on January 1.
- Life clock: 24 life days a real day (hourly). A life year is 28 hours. Hunger counts real days; power cooldowns and blessings count real days.
- `SimState::rest_until` jumps time without simulating (used by the app when the world is more than 60 s behind the clock; M5b replaces it with catch-up and quiet days).
- `SimConfig::with_fast_clock()` keeps the original 20-minute pace for tests and tools.

## Checkpoints (all on `m5-real-clock`, reachable from HEAD)

| Stage | Commit | Evidence |
|---|---|---|
| Core RED | `dadcebc` | `cargo test -p terrarium-core --release --no-run`: compile errors only for the missing clock API |
| Core GREEN | `d6b056b` | clock 17/17, all core suites pass; golden hash updated; clippy clean (core, both targets); diag shows fast and real clocks tracking each other over 3 days |
| v6 fixture | `26001a4` | characterization test passes on creation; re-encoding byte-identical; regenerating the fixture byte-identical |
| App RED | `37fd256` | `cargo test -p terrarium --release --no-run`: compile errors for the missing app API |
| App GREEN | `633ef10` | app 71/71; all suites pass; clippy clean both targets; bench PASS; binary 1.42 MB |
| Pacing RED | `4aa08d6` | two-week real-clock soaks fail on all three seeds: population 23, 21, 22 by day 14 |
| Pacing GREEN | `6505f53` | birth spacing 28 to 56 life days; soaks pass; all suites pass; clippy clean |
| Tooling | `76bc238` | diag start month; winter check |

## Test specification

| # | What is guaranteed | Test | Type | Result |
|---|---|---|---|---|
| 1 | The shipped game runs 864,000 ticks a day, pace 72, 24 life days a day, rollover 05:00; `TimeConfig::fast()` is 12,000 / 1 / 1 | `clock.rs:the_shipped_game_runs_in_real_time` | integration | PASS |
| 2 | Civil dates round-trip for 41,000 days around the epoch; known dates match | `clock.rs:civil_dates_round_trip` | integration | PASS |
| 3 | The calendar shows local time and date for a UTC offset; hemispheres flip seasons | `the_world_shows_the_players_local_time_and_date`, `seasons_follow_the_months_in_each_hemisphere` | integration | PASS |
| 4 | Ten ticks make a real second; `tick_at` and `unix_at` agree; nothing before tick 0 | `ten_ticks_make_a_real_second` | integration | PASS |
| 5 | The date turns at midnight but the game day at 05:00 | `the_day_turns_over_at_five_in_the_morning` | integration | PASS |
| 6 | New worlds start on a spring morning by default; New Year is chronicled on January 1 | `a_new_world_starts_on_a_spring_morning_by_default`, `new_year_is_chronicled_at_midnight_on_january_first` | integration | PASS |
| 7 | A time zone change moves the clock, not the world | `changing_the_time_zone_moves_the_clock_not_the_world` | integration | PASS |
| 8 | `rest_until` jumps time without touching the world, villagers, or chronicle, and never goes backward | `resting_jumps_the_clock_without_simulating` | integration | PASS |
| 9 | Needs and gathering change only on a villager's slow tick; walking happens between them | `villagers_walk_every_tick_but_live_on_slow_ticks` | integration | PASS |
| 10 | Ages follow the life clock on both clocks; life days are hourly in real time | `ages_follow_the_life_clock` | integration | PASS |
| 11 | Hunger departures count real days; power cooldowns last real days | `hunger_is_counted_in_real_days`, `power_cooldowns_last_real_days` | integration | PASS |
| 12 | Bad time settings are rejected | `time_settings_are_validated` | integration | PASS |
| 13 | v5 saves move onto the real calendar: ticks stretch 72x, history keeps day counts, everyone keeps their age, and the world's last moment is its save time | `v5_saves_move_onto_the_real_calendar` | integration | PASS |
| 14 | The clock survives save and load; v6 files decode and re-encode byte for byte | `the_clock_survives_save_and_load`, `v6_saves_keep_the_clock_exactly` | integration | PASS |
| 15 | Two real weeks, three seeds: Hamlet within 7 days, a farm, nobody starving, no Village, population at most 20 | `soak_real_two_weeks_seed_{42,7,1234}` | integration | PASS |
| 16 | Winter crops grow slowly instead of stopping | `settlement.rs:crops_grow_each_day_by_season_and_slowly_in_winter` | integration | PASS |
| 17 | Chronicle lines lead with calendar dates; times read "3:45 PM"; the top bar reads "Thu, Dec 10, 2026  3:45 PM  Winter" | `story.rs` tests (3) | unit | PASS |
| 18 | Each frame keeps the world on the clock: runs as planned when on time, catches up a little when slightly behind, rests to the clock when far behind, never pulls back a world that is ahead; real ticks count milliseconds | `clock.rs` (app) tests (5) | unit | PASS |
| 19 | Speed and pause buttons are for developers only and their room goes to the date | `ui.rs:speed_controls_are_for_developers_only` | unit | PASS |
| 20 | `--southern` and `--dev` parse | `main.rs` arg test | unit | PASS |

Final run, `cargo test --workspace --release`: app 71, core unit 49, clock 21, determinism 4, life 22, player 16, save 10, settlement 24, villagers 6; 0 failed.

## Balance evidence (diag, real clock, no player help)

Pacing (from Mar 21, 90 days, birth spacing 56):

| Seed | Day 10 | Village (pop 20) about | Day 90 |
|---|---|---|---|
| 42 | pop 14 | day 35 | Town, pop 45 |
| 7 | pop 14 | day 30 | Town, pop 53 |
| 1234 | pop 15 | day 50 | Village, pop 27 |

Rejected settings: spacing 28 reached City size (pop 82) by day 60; spacing 84 stalled seed 7 at Hamlet; a 6-per-villager food gate stopped births (it sits at the camp's own stock target).

Winter (from Nov 1, 120 days): seed 42 pop 11 to 36, seed 7 pop 14 to 26, both Village by March; nobody weak at any sample.

## Performance

- Bench 36000 (500 villagers, life off; now one real hour): mean 427.6 us (M4b: 851.7), p99 1441.1 us, PASS. Nobody starving (M4b bench: 414). Binary 1.42 MB.
- Real-clock diag: 0.8 us/tick at 8 villagers, about 3 us/tick at 40 to 50.

## Golden hash

`0x5916_EE93_2681_C7BA` to `0xB0A6_EE4C_6149_963A`: the hash covers the clock, and the calendar changed (05:00 day turn, seasons by month).

## Coverage and known gaps

- `cargo-llvm-cov` is not installed, so no percentage is reported.
- Drawing and the frame loop's wiring of `keep_up`, the UTC offset, and `--dev` are not unit-tested; the decisions they call are.
- Time away is not simulated yet: a world more than 60 s behind simply rests up to the clock. M5b adds the simulated window, quiet days, and the letter.
- Villagers spend about 70% of the day wandering on the real clock (walking is cheap relative to a day). It looks lively, but it drives most of the pathfinding (about 45 million searches in 90 days for a 40 to 50 person town). Worth a look in M7's performance pass.
- `--southern` applies only to new worlds; migrated worlds are Northern.
- A world run ahead with `--dev` speed stays ahead until real time catches up.
- The 7 to 14 day pacing targets rest on three seeds (speculating beyond them).

## Merge evidence

If squash-merged, copy the checkpoint table into the squash commit body.
