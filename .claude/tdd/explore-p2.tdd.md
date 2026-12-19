# TDD evidence: explore and fog, P2 (exploring trips and letters)

**Source plan:** `.claude/plans/explore-fog.plan.md`, phase P2 (D5, D6, D8).

## User journeys

1. As a player, I want my villagers to find new land by themselves, more often
   as the town grows, so that my world gets bigger as they do.
2. As a player, I want to hear when a new island is sighted, so that I do not
   miss it.
3. As a player, I want the town to keep to land somebody has seen.

## Change

- `explore.rs` (new), `data/explore.ron` (new): one explorer at a time. The
  curious go first, then whoever is best fed and rested; children and anyone
  hungry, tired, or carrying something stay home. They walk to the nearest
  edge of the known land, see about 6 tiles around, go on for up to 60 tiles,
  and walk home. One trip a day for every 4 villagers and finished buildings,
  from 1 to 8.
- `regions.rs`, `chronicle.rs`, `away.rs`, `story.rs`: the first sight of each
  island's land (not only its sea and sand) brings a letter and a line.
- Quiet days (time away) make the same trips; nobody really walks.
- `camp.rs`, `player.rs`, `ai.rs`: building sites, farm fields, powers, and
  wandering keep to known land.
- `path.rs`: walk labels are extended with the land found, not rebuilt.
- `save.rs`: v10 also keeps when the next trip is due. v10 has not been
  merged yet, so this needs no new version.

## Task report

| Step | Command | Result |
|------|---------|--------|
| RED (fa006a8) | `cargo test --release -p terrarium-core --test explore`; `-p terrarium news_of` | 0 passed, 8 failed; 0 passed, 1 failed |
| RED, building sites | `... --lib explore` | 1 failed: "Hut at edge 3" stood partly on unseen land |
| GREEN (1f15644) | `cargo test --workspace --release --no-fail-fast` | 633 passed, 0 failed |
| Lint | clippy `-D warnings`, `cargo fmt --all --check` | clean |
| Bench | `terrarium --bench 36000` | PASS, see below |

Guards taken out one at a time, to see a test fail: powers, farm fields, and
the joining of walk labels each fail a test. The check on wander targets does
not: the path finder already refuses unseen land, so it only saves searches.

## Speed

Same machine, back to back:

| | P1 | P2 | target |
|---|---|---|---|
| Mean tick | 849 to 858 us | 846 us | 2,000 us |
| p99 tick | 2,422 to 2,465 us | 2,401 us | 10,000 us |
| Catch-up | 3.0 s | 7.6 s | 20 s |

The bench's live ticks end before the first trip is due, so they do not show
what a trip costs. The save copy below does.

The first version relabeled the whole map with nearly every step an explorer
took, and one test suite ran for over 10 minutes. Extending the labels fixed
it (now about 2 minutes, most of it one 100 s test that is as slow on P1).

## Seen on a copy of the user's save (9 villagers, 6 buildings)

- Three days: 11 trips of 2 to 4 minutes each, known land 65,536 to 72,246
  tiles, nobody hungry, slowest tick 5.9 ms. The north island was sighted.
- Then 30 quiet days: 157,901 tiles known, the southwest and west islands
  sighted, 3.7 s. A save made after that loads to the same state.

## Test specification

| # | What is guaranteed | Test | Type | Result |
|---|--------------------|------|------|--------|
| 1 | Trips come more often with more villagers and buildings, within 1 to 8 | `tests/explore.rs: trips_come_more_often_as_the_town_grows` | unit | PASS |
| 2 | Explorers uncover land; known land never shrinks; everyone stands on known land | `explorers_uncover_land_and_it_stays_known` | integration | PASS |
| 3 | One letter and one line for each island seen | `the_first_sight_of_each_island_brings_one_letter_and_one_line` | integration | PASS |
| 4 | Explorers come home | `explorers_come_home` | integration | PASS |
| 5 | A save in the middle of a trip plays on the same | `exploring_is_the_same_after_a_save_in_the_middle_of_a_trip` | integration | PASS |
| 6 | Quiet days explore, and nobody is moved | `quiet_days_explore_too` | integration | PASS |
| 7 | A save from before the islands starts exploring | `a_moved_save_starts_exploring` | integration | PASS |
| 8 | No power changes unseen land | `no_power_reaches_land_nobody_has_seen` | integration | PASS |
| 9 | Nobody builds, works, or wanders past known land | `explore::tests::nobody_builds_works_or_wanders_past_the_known_land` | unit | PASS |
| 10 | Whole building footprints and enough fields lie on known land | `every_building_site_lies_wholly_on_known_land` | unit | PASS |
| 11 | Labels extended with found land equal labels made afresh | `found_land_joins_the_walkable_land_as_if_labeled_afresh` | unit | PASS |
| 12 | Land is worth a detour, but not any detour | `land_is_worth_a_detour_but_not_any_detour` | unit | PASS |
| 13 | The curious go first; the hungry stay home | `the_curious_go_first_and_the_hungry_stay_home` | unit | PASS |
| 14 | The letter and the line say who and where | `story: news_of_a_new_island_says_who_saw_it_and_where` | unit | PASS |

## Tests changed, and why

- Two away tests count letters about time away only: explorers write too.
- Two power tests pick their targets on known land; unseen land has its own
  answer now ("Nobody has seen that land yet").
- `golden_hash_seed_42_after_1000_ticks`: the next trip's tick is part of the
  state.

## Known gaps

- No fog is drawn until P3, so the new islands are in plain sight and an
  explorer looks like any walker.
- The same curious villager makes most trips and signs most letters.
- Line coverage was not measured.
