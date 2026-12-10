# TDD evidence: M4a Life (births, partners, aging, leaving, chronicle)

Branch `m4-life`, base `main` at `6e50cb8`. Source plan: the M4 plan presented in session and approved by "Continue with the M4 plan" (defaults: 28-day year, hungry villagers leave instead of dying, life off in the bench, two PRs). This is the first PR (M4a); tiers, farms, storehouses, wells, naming, and the chronicle panel follow in M4b.

## User journeys

1. As a player, I want villagers to pair up and have children, so that the settlement grows on its own.
2. As a player, I want children to grow up, and elders to pass away in old age, so that generations turn over.
3. As a player, I want hungry villagers to leave rather than starve, so that hard times stay gentle.
4. As a player, I want a history of what happened, so that I can read the story when I check in.
5. As a player, I want my existing saves to keep working.

## Checkpoints (all on `m4-life`, reachable from HEAD)

| Stage | Commit | Evidence |
|---|---|---|
| RED | `10b2d1f` | `cargo test -p terrarium-core --test life`: 49 compile errors, all missing M4a API (`SimConfig.life`, `SimState.chronicle`, villager lineage fields, `is_child`, `life` and `chronicle` modules) |
| GREEN | `fbb01e3` | `cargo test --workspace --release`: life 21/21, all suites pass; clippy clean (windows-gnu, linux-gnu); bench PASS |
| v4 fixture | `b96e29c` | characterization test passes on creation; re-encoding reproduces the file byte for byte |
| Review RED | `dd85252` | `grown_children_move_out_so_huts_get_planned` fails: "adult still lodging uncounted in the family hut" |
| Review GREEN | `a56cfd8` | life 23/23; golden hash and fixtures unchanged |

## Test specification

| # | What is guaranteed | Test (`tests/life.rs` unless noted) | Type | Result |
|---|---|---|---|---|
| 1 | Old-age chance is 0 before 60, rises monotonically, and is certain at 85 | `old_age_hazard_starts_at_elder_age_and_is_certain_at_max_age`, `life::tests::hazard_is_linear_between_elder_and_oldest` | integration, unit | PASS |
| 2 | Children become adults at 16 | `children_grow_up_at_adult_age` | integration | PASS |
| 3 | Children never gather, haul, or build | `children_never_gather_haul_or_build` | integration | PASS |
| 4 | Finished chats build affinity | `chatting_builds_affinity` | integration | PASS |
| 5 | Close adults pair up, both ways, and it is chronicled | `close_adults_become_partners` | integration | PASS |
| 6 | Housed, fed couples have a child with correct lineage, then wait out the birth spacing | `partners_with_a_home_and_food_have_a_child` | integration | PASS |
| 7 | No births without spare food | `no_births_without_spare_food` | integration | PASS |
| 8 | `enabled: false` stops births and deaths | `no_births_or_deaths_when_life_is_off` | integration | PASS |
| 9 | Elders pass away and are unlinked from partner and home (mutation-checked) | `elders_pass_away_and_are_unlinked` | integration | PASS |
| 10 | Villagers leave after 3 days at zero food, not before | `villagers_leave_after_days_without_food`, `villagers_stay_until_the_limit`, `hunger_counter_tracks_ticks_at_zero_food` | integration | PASS |
| 11 | Grown children move out, so huts get planned for them | `grown_children_move_out_so_huts_get_planned` | integration | PASS |
| 12 | Chronicle opens with the founding, marks each new year, records traveler arrivals, and keeps the newest entries in order under its cap | `chronicle_opens_with_the_founding`, `chronicle_marks_each_new_year`, `traveler_arrival_is_chronicled`, `chronicle_keeps_the_newest_entries_in_order` | integration | PASS |
| 13 | Life is deterministic across clone, save, and load | `life_is_deterministic_across_save_and_load` | integration | PASS |
| 14 | v3 saves migrate with empty lineage and a "records begin" entry, world and villager checksums intact | `v3_save_migrates_with_empty_lineage`, `tests/player.rs:v3_save_keeps_player_state_exactly` | integration | PASS |
| 15 | v4 saves keep lineage and the chronicle exactly, and encode stably | `v4_save_keeps_lineage_and_chronicle_exactly` | integration | PASS |
| 16 | Over 3 in-game years, three seeds never die out, grow, stay at or under 80, and have births | `soak_seed_42`, `soak_seed_7`, `soak_seed_1234` | integration | PASS |

Final run: `cargo test --workspace --release`: core unit 49, determinism 4, life 23, player 16, save 10, villagers 6, app 47; 0 failed.

## Balance evidence

`cargo run --release -p terrarium-core --example diag -- 0 112 <seed>` (4 in-game years, no player help):

| Seed | Population day 0 to 112 | Children | Couples | Births | Departures |
|---|---|---|---|---|---|
| 42 | 8 to 16 | 8 | 3 | 8 | 0 |
| 7 | 8 to 17 | 9 | 3 | 9 | 0 |
| 1234 | 8 to 17 | 9 | 3 | 9 | 0 |

Food stock dips to 0 to 10 at the end of winter on seeds 42 and 1234, but nobody reached zero food. Farms (M4b) are the planned food answer for larger populations.

## Golden hash

`0x38D4_D4BF_4956_2996` to `0xC209_2CD1_11AA_0278`: save v4 adds villager lineage fields and the chronicle, both hashed.

## Coverage and known gaps

- `cargo-llvm-cov` is not installed, so no percentage is reported.
- No app changes in M4a beyond the bench; lineage and the chronicle are not yet visible in the UI (M4b).
- Children are drawn at adult size until M4b.
- Partner moves (sharing one hut) are not modeled; couples may live in separate huts.

## Merge evidence

If squash-merged, copy the checkpoint table into the squash commit body.
