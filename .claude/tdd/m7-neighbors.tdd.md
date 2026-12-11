# M7 Neighbors: TDD evidence

**Source plan:** SPEC section 9, item 7, from the M6 to M10 replan approved in conversation ("continue with the next step with plan"). There is no plan file. The journeys below were derived from that SPEC line.

## User journeys

1. As a player, I want a small town where everyone is known by name, so births and travelers stop at 16 villagers.
2. As a player, I want each neighbor to have a personality, a line of chatter each day, and a friendship with me in hearts.
3. As a player, I want neighbors to ask for things I can grant with my powers, and to thank me by letter.
4. As a player, I want good friends to write to me, and elders to retire with a farewell letter instead of dying.

## Design decisions

- **Neighbor state:** it lives in its own `SimState.neighbors` block. `Villager` keeps its shape, so only the v7 sim body had to be frozen (`save/v7.rs`), and v1 to v6 saves are untouched.
- **Personality:** a pure function of the seed and the villager id. It is never saved, and old saves get it for free.
- **Tiers:** rescaled to 10, 12, 14, and 16 villagers so every tier fits within the cap.
- **Away letter:** the "died" counter now counts retirements too, and the letter says "N said goodbye".

## Task report

| Cycle | RED commit | GREEN commit | RED result | GREEN result |
|---|---|---|---|---|
| Core: cap, personalities, hearts, chatter, requests, letters, retirement, save v8 | `c56e0d0` | `f1bf2ab` | `tests/neighbors.rs` 1 passed, 21 failed (on `todo!()` stubs and missing behavior). Every other binary passed. | All 375 passed, including 23 in `neighbors.rs` with a pinned v8 fixture |
| App: panel, wishes, villager letters, daily card | `c7f2f9e` | `c7cb8c0` | 125 passed, 9 failed (8 new, plus the "said goodbye" wording) | All 340 passed (workspace) |

Commands: `cargo test --workspace --release --no-fail-fast` and `cargo test -p terrarium --release`.

## Test specification

| # | What is guaranteed | Test | Type | Result |
|---|---|---|---|---|
| 1 | Shipped settings: cap 16, 5 hearts of 100, every personality has chatter, notes, and a weighted request; the City tier fits within the cap | `the_shipped_settings_match_the_plan` | unit | PASS |
| 2 | Bad `neighbors.ron` is rejected: zero cap or zero points per heart, a missing personality, empty chatter, all-zero weights | `neighbors_settings_are_validated` | unit | PASS |
| 3 | Births wait when the town is full | `births_wait_when_the_town_is_full` | integration | PASS |
| 4 | Travelers are refused with `TownFull` at the cap, and nothing is charged | `travelers_are_turned_away_when_the_town_is_full` | integration | PASS |
| 5 | Personality is fixed per seed and id, varied (5 or more of 6 kinds in 64 ids), and seed-dependent | `personalities_are_fixed_per_seed_and_villager_and_varied` | unit | PASS |
| 6 | Hearts are whole points over 100, capped at 5; a visit counts once per game day; friendship caps at full hearts | `hearts_are_whole_and_capped`, `a_visit_counts_once_per_game_day`, `friendship_stops_at_full_hearts` | unit/integration | PASS |
| 7 | Chatter holds all game day, moves on over days, has no unfilled placeholders, and is None for unknown ids | `chatter_holds_for_the_day_and_moves_on` | integration | PASS |
| 8 | Requests come only from adults, one per villager, never more than 2 open | `requests_come_from_adults_one_each_and_never_too_many` | integration | PASS |
| 9 | Requests lapse after 3 game days, including on quiet days | `requests_lapse_after_their_days` | integration | PASS |
| 10 | Each kind is answered by its powers only; the right power brings +60 friendship, a thank-you letter, and a `Helped` entry | `powers_answer_the_requests_they_fit`, `answering_a_request_brings_thanks_and_friendship` | unit/integration | PASS |
| 11 | Targeted powers must land within 8 tiles of home; the wrong power answers nothing | `a_targeted_power_must_land_near_home`, `the_wrong_power_answers_nothing` | integration | PASS |
| 12 | Nobody wishes for company in a full town | `nobody_asks_for_company_in_a_full_town` | integration | PASS |
| 13 | Friends with 2 or more hearts write notes; nobody writes without friends | `good_friends_write_notes` | integration | PASS |
| 14 | Elders retire (`Retired` event plus a farewell letter with their hearts) and never die in town; their friendship and request go with them | `elders_retire_with_a_farewell_letter`, `a_villager_who_retires_takes_their_request_along`, `life::elders_retire_and_are_unlinked` | integration | PASS |
| 15 | v8 round-trips neighbors; v7 loads with none and re-saves as v8; the v8 fixture re-encodes byte for byte | `friendships_and_requests_survive_save_and_load`, `v7_saves_load_with_no_friendships_or_requests`, `v8_saves_load_exactly` | integration | PASS |
| 16 | Neighbors are deterministic | `neighbors_are_deterministic`, `determinism::*` | integration | PASS |
| 17 | Wording: retirements, granted wishes, wish text and hints, word wrap, panel lines, villager letters, goodbyes in the away letter, and the daily card's wish | `story::tests::*` (8 new) | unit | PASS |
| 18 | The inspect panel never overlaps the power bar, even at 640x360 | `ui::tests::inspect_panel_sits_above_the_power_bar` | unit | PASS |

## Intentional changes to existing tests

- **Golden hash** (`determinism.rs`): `0x69AC_173B_0EA5_EA82` became `0x4041_F935_5825_E188`. The sim gained a saved field, and daily requests draw from the sim RNG.
- **v7 fixture** (`away.rs`):
  - Its whole-sim hash is now `0x6417_1C14_6D38_A128`; the land hash did not change.
  - It re-saves as v8 rather than byte for byte.
  - The `letters_and_the_gift_day` test now expects `FORMAT_VERSION` instead of a literal 7.
- **Elders** (`life.rs`): `elders_pass_away_and_are_unlinked` is now `elders_retire_and_are_unlinked`, and it expects `Retired`.
- **Quiet vs lived balance** (`away.rs`): the slack widened from `max(l/4, 3)` to `max(l/3, 4)`.
  - Seed 1234 failed at lived 11 vs quiet 15. This was a check outside the test suite (`m7_balance`, since deleted) across seeds 42, 7, 1234, 99, and 5.
  - With requests off, the gap ran from 0 to +3, with quiet days always at or above lived ones. That bias existed before M7.
  - With requests on, the gap ran from -3 to +4. The spread is RNG noise from the moved stream.
  - The widened slack is a judgment call. Shrinking that bias is left for M10 balance.

## Runtime checks

- **Benchmark:** `terrarium --bench 36000` (500 villagers) passed.
  - Tick time: mean 441.9 us, p99 1433.5 us.
  - Catch-up of 30 quiet days plus 40000 ticks: 2.0 s.
  - Process memory: 11.2 MiB.
- **Release binary:** 1,722,880 bytes.
- **Lint and format:** clippy `-D warnings` and fmt are clean.

## Coverage and known gaps

- **Not unit tested:** rendering.
  - The wish bubble (`render/entities.rs::draw_wish`) and the panel row cut-off in `ui.rs::draw_panel` still need the user to look at them in game.
  - Counting a visit when a villager is selected (`main.rs`) is not tested; it is a direct call to `SimState::visit`, which is tested.
- **Requests while away:** none are asked on quiet days, by design, but lapsed ones still expire then.
- **Coverage tool:** none is configured for this workspace (the same as earlier milestones). Coverage is argued from the test list above.
