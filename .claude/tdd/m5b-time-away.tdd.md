# TDD evidence: M5b Time away (catch-up, letters, daily card, birthdays)

Branch `m5-time-away`, cut from `main` at `6f7a686` (M5a merged). Source plan: the M5b plan from "/ecc:plan Continue with m5b", approved with "Start M5b on a new branch" (milestone birthdays chosen over real-calendar birthdays, since a life year is 28 hours). Two TDD cycles (core, app), a fixture checkpoint, and a performance checkpoint.

## User journeys

1. As a player coming back after a day or a week, I want the world to have lived on without me, so that returning feels like visiting, not resuming a paused game.
2. As a player, I want to see what happened while I was gone, in a letter I can reread later, so that I do not miss births, deaths, or new buildings.
3. As a player, I want a small greeting and a gift on my first visit each day, so that checking in daily is rewarded.
4. As a player, I want my villagers' big birthdays (coming of age, becoming an elder) remembered, so that their lives have markers.
5. As a player, I want the app to open at once even after a long absence, with a way to skip the wait.
6. As a player, I want my existing world (save v6) to carry over.

## Design (as built)

- `away::plan(behind, pop, cfg)` splits the time owed, oldest first: rest beyond 30 quiet days plus the window; up to 30 quiet days; then a lived window of `min(12 h, 20M / pop)` ticks.
- `CatchUp::begin` rests at once, then `run` does one quiet day or a chunk of ticks; `progress`, `skip` (rest the remainder), `finish` (deliver a letter if away an hour or more).
- `SimState::quiet_day`: hops slow tick to slow tick, finding the exact tick each calendar mark changes (binary search) and running the same hooks as `step` (`on_time_passed`); ecology on pace multiples; per game day, meals from a food ledger (gathered nearest-first from crops and berries within the search radius) and chats that keep partnering going. Nobody walks.
- `Mailbox` keeps the latest 30 letters with read flags and `last_gift_day`. `claim_gift` gives 20 influence once per game day (05:00 rollover).
- `life::milestones` chronicles `CameOfAge` (16) and `BecameElder` (60) once, live and on quiet days.
- Save v7 adds the mailbox; v6 loads with an empty mailbox (frozen `save/v6.rs`).
- App: a world over 60 s behind starts a `CatchUp`; each frame spends 12 ms on it behind a progress panel with Skip; when done the newest letter opens and the world saves. M or the Mail button (unread count) opens letters, with Older, Newer, and Close. The daily card shows when the gift is ready, with Claim gift and Later (put off until tomorrow). Quitting mid catch-up skips the rest so the letter still arrives.

## Checkpoints (all on `m5-time-away`, reachable from HEAD)

| Stage | Commit | Evidence |
|---|---|---|
| Core RED | `7a337c3` | `cargo test -p terrarium-core --release --no-run`: 42 compile errors, all for the missing time-away API |
| Core GREEN | `83fe053` | away 30/30; all core suites pass; golden hash updated; clippy clean (core, both targets); fmt clean |
| v7 fixture | `7172a23` | v7 fixture test passes; regenerating the fixture is byte-identical |
| App RED | `000ee1d` | `cargo test -p terrarium --release --no-run`: 51 compile errors for the missing app API plus the non-exhaustive `event_text` match |
| App GREEN | `cc5dfc1` | app 83/83; all suites pass (266 tests); clippy `-D warnings` clean on windows-gnu and linux-gnu; fmt clean |
| Perf and SPEC | `7d415fe` | bench catch-up PASS at 500 villagers; SPEC 5.1 and section 12 updated |

## Test specification

| # | What is guaranteed | Test | Type | Result |
|---|---|---|---|---|
| 1 | Shipped settings: 12 h, 20M villager-ticks, 30 quiet days, letter after 60 min, 30 letters, 20 influence; bad settings rejected | `away.rs:the_shipped_settings_match_the_plan`, `away_settings_are_validated` | integration | PASS |
| 2 | The plan: nothing owed means nothing; short absences fully lived; last 12 h lived and earlier days quiet; beyond 30 quiet days the world rests; big populations live a shorter window | `nothing_to_catch_up_when_on_time`, `short_absences_are_simulated_in_full`, `the_last_twelve_hours_are_lived_and_earlier_days_are_quiet`, `beyond_thirty_quiet_days_the_world_rests`, `big_populations_simulate_a_shorter_window` | integration | PASS |
| 3 | A quiet day moves exactly one day, nobody walks, and it is deterministic | `a_quiet_day_moves_one_day_and_nobody_walks`, `quiet_days_are_deterministic` | integration | PASS |
| 4 | Quiet days age everyone, feed the village from fields and bushes, grow crops, bring New Year, and run life hourly on the real clock | `everyone_ages_through_quiet_days`, `quiet_days_keep_the_village_fed_from_its_fields_and_bushes`, `quiet_days_grow_crops`, `new_year_arrives_on_a_quiet_day`, `quiet_days_on_the_real_clock_run_life_hourly` | integration | PASS |
| 5 | Quiet days track lived days: 7 quiet vs 7 lived real days, population and food close, three seeds | `quiet_days_match_lived_days_seed_{42,7,1234}` | integration | PASS |
| 6 | Coming of age and becoming an elder are chronicled once, live and on quiet days | `coming_of_age_and_becoming_an_elder_are_remembered_once`, `milestones_are_remembered_on_quiet_days_too` | integration | PASS |
| 7 | Catching up reaches the clock in order, rests the oldest time first, returns None when nothing is owed, does not depend on chunk size, and Skip rests the rest | `catching_up_reaches_the_clock_in_order`, `catching_up_rests_the_oldest_time_first`, `nothing_to_catch_up_returns_none`, `the_result_does_not_depend_on_how_the_work_is_split`, `skipping_rests_whatever_is_left` | integration | PASS |
| 8 | Coming back brings a letter with the right counts and highlights; under an hour, no letter; the mailbox keeps the latest 30 | `coming_back_brings_a_letter_about_the_time_away`, `a_short_absence_sends_no_letter`, `the_mailbox_keeps_the_latest_letters` | integration | PASS |
| 9 | A gift waits each game day (turning at 05:00) and is claimed once | `a_gift_waits_each_game_day` | integration | PASS |
| 10 | Letters and the gift day survive save and load; v6 loads with an empty mailbox; the v7 fixture loads exactly and re-encodes byte for byte | `letters_and_the_gift_day_survive_save_and_load`, `v6_saves_load_with_an_empty_mailbox`, `v7_saves_load_exactly` | integration | PASS |
| 11 | Letters, durations, milestone lines, greetings, the daily card, and the catch-up percentage read as plain sentences; empty sections are left out | `story.rs`: `milestone_birthdays_read_as_sentences`, `durations_read_naturally`, `a_letter_tells_what_happened`, `a_short_letter_skips_what_did_not_happen`, `the_daily_card_greets_and_points_to_a_villager`, `greetings_follow_the_hour`, `catch_up_progress_reads_as_a_percentage` | unit | PASS |
| 12 | The Mail button sits in the top bar before the speed buttons; a modal sits mid-screen, takes every click, and its buttons do what they say | `ui.rs`: `the_mail_button_sits_in_the_bar_before_the_speed_buttons`, `a_modal_sits_mid_screen_and_takes_every_click`, `modal_buttons_do_what_they_say` | unit | PASS |
| 13 | The daily card shows once a day until claimed or put off; browsing letters stays in the mailbox | `the_daily_card_shows_once_a_day_until_claimed_or_put_off`, `browsing_letters_stays_in_the_mailbox` | unit | PASS |

Final run, `cargo test --workspace --release`: app 83, core unit 49, away 31, clock 21, determinism 4, life 22, player 16, save 10, settlement 24, villagers 6; 0 failed.

## Calibration (quiet days vs lived days)

7 quiet vs 7 lived real days, after 2 lived days:

| Seed | Quiet pop | Lived pop | Quiet food | Lived food |
|---|---|---|---|---|
| 42 | 13 | 14 | 78 | 84 |
| 7 | 15 | 14 | 90 | 84 |
| 1234 | 14 | 14 | 84 | 85 |

Seven quiet days take about 18 to 26 ms. The first version formed no couples on quiet days (pop 8 vs 14); daily chats fixed it.

## Performance

`terrarium --bench 36000` (release, Windows, seed 42, life off), catch-up of 30 quiet days plus the full lived window:

| Villagers | Tick mean | Lived window | Catch-up |
|---|---|---|---|
| 500 | 433.5 us (p99 1906.5) | 40,000 ticks | 1.7 s |
| 150 | 32.4 us | 133,333 ticks | 4.6 s |
| 50 | 2.0 us | 400,000 ticks | 1.8 s |

- The 500-villager window landed at night (villagers asleep), so it ran faster than the bench's daytime mean. A daytime window at 500 would take about 40,000 x 433.5 us = 17 s (estimate, not measured), inside the 20 s target but close. Skip covers slower machines.
- Bench targets PASS; release binary 1,500,672 bytes (M5a: 1.42 MB).

## Golden hash

`0xB0A6_EE4C_6149_963A` to `0x69AC_173B_0EA5_EA82`: the hash covers the mailbox, and `step` now runs the shared `on_time_passed` hooks (milestones first on each life day).

## Coverage and known gaps

- `cargo-llvm-cov` is not installed, so no percentage is reported.
- The frame loop's catch-up wiring, key handling, and drawing are not unit-tested; the decisions they call (`CatchUp`, `card_due`, `browse`, layout and click routing) are. Not yet checked by hand in a running window.
- Quiet days approximate: no walking, building progress, or hauling; meals come from a ledger. Calibration holds within about 10% on three seeds (speculating beyond them).
- Quitting mid catch-up rests the remainder, so those days are not lived.
- The 500-villager daytime catch-up time is estimated, not measured.

## Merge evidence

If squash-merged, copy the checkpoint table into the squash commit body.
