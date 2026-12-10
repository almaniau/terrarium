# TDD evidence: M4b Settlement (tiers, farms, storehouses, wells, naming, chronicle UI)

Branch `m4-settlement`, cut from `m4-life` before PR #2 merged into `main` (`88377e7`). Source plan: the M4b plan presented in session and approved with "Yes and yes" (which also approved merging PR #2 once CI passed). Three TDD cycles, as planned: sim core, naming, app. Save v5 moved into cycle 1, because adding the settlement to `SimState` breaks v4 decoding unless the v4 body is frozen in the same change.

## User journeys

1. As a player, I want the settlement to have a name and rise through tiers (Camp, Hamlet, Village, Town, City), so that growth feels like progress.
2. As a player, I want villagers to build farms, storehouses, and wells on their own as the population grows, so that the settlement can feed more people.
3. As a player, I want to name villagers and the settlement for free, so that the story feels like mine.
4. As a player, I want to read the chronicle, a villager's family, and what a building is doing, so that I can follow the story when I check in.
5. As a player, I want my v4 saves to keep working.

## Checkpoints (all on `m4-settlement`, reachable from HEAD)

| Stage | Commit | Evidence |
|---|---|---|
| Core RED | `a42341d` | `cargo test -p terrarium-core --test settlement`: 65 compile errors, all missing M4b API |
| Core GREEN | `c3d8195` | settlement 19/19, all suites pass; golden hash updated; clippy clean (windows-gnu, linux-gnu); bench PASS; diag reaches Hamlet on 3 seeds |
| v5 fixture | `268ae16` | characterization test passes on creation; re-encoding is byte-identical; regenerating the fixture is byte-identical |
| Naming RED | `bb36793` | 16 compile errors, all missing naming API |
| Naming GREEN | `f14f45d` | settlement 24/24, all suites pass; clippy clean |
| App RED | `df841ed` | `cargo test -p terrarium`: 42 compile errors, all missing app API |
| App GREEN | `7af1c9f` | app 62/62; clippy clean; bench PASS; binary 1.4 MB |
| Review RED | `e93c1fe` | `pan_keys_steer_the_view_unless_typing`: 6 compile errors (typing "Ada" in the rename box panned the camera) |
| Review GREEN | `57180c7` | app 63/63; clippy clean |

## Test specification

| # | What is guaranteed | Test | Type | Result |
|---|---|---|---|---|
| 1 | A new world is a Camp with a seeded, capitalized name that is the same for the same seed and varies across seeds | `settlement.rs:a_new_world_is_a_named_camp` | integration | PASS |
| 2 | A tier needs its population and finished buildings; sites do not count; Village needs farms | `tiers_need_population_and_buildings`, `tier_order_and_names` | integration | PASS |
| 3 | Tiers change only at day change, rise one step a day, never fall, and are chronicled | `the_settlement_rises_a_tier_at_day_change_and_it_is_chronicled`, `tiers_rise_one_step_a_day`, `tiers_never_fall` | integration | PASS |
| 4 | Planner priority: hut while anyone is homeless, then farm, storehouse, and well by population and farm count | `the_planner_wants_huts_first_then_farms_storehouses_and_wells` | integration | PASS |
| 5 | Villagers gather for the wanted building, and stop once its site is placed | `villagers_gather_for_the_wanted_building` | integration | PASS |
| 6 | A finished farm tills at least 6 open neighbors into crop fields (never under a building or the fire) and is chronicled | `a_finished_farm_lays_fields_and_is_chronicled`, `farm_sites_leave_room_for_their_fields` | integration | PASS |
| 7 | Crops grow daily by season, not in winter, up to the cap, and more near a well (but not a distant one) | `crops_grow_each_day_by_season_and_not_in_winter`, `a_well_waters_nearby_farms` | integration | PASS |
| 8 | Villagers harvest crops as food; resource availability stays consistent | `villagers_harvest_crops` | integration | PASS |
| 9 | Deliveries go to the nearer of the fire and a finished storehouse | `deliveries_go_to_the_nearest_store` | integration | PASS |
| 10 | v4 saves migrate with the seed's name and the tier they already meet; v5 saves keep the settlement and fields byte for byte | `v4_saves_migrate_with_a_settlement`, `v5_saves_keep_the_settlement_and_fields_exactly`, `farms_and_tiers_survive_save_and_load` | integration | PASS |
| 11 | Over 4 in-game years, three seeds reach Hamlet, build a farm, never empty, and stay at or under 80 | `soak_seed_42`, `soak_seed_7`, `soak_seed_1234` | integration | PASS |
| 12 | Renames are free, trimmed, checked (empty, too long in chars, control chars, unknown villager), chronicled, and saved; refused or same-name renames change nothing | `renaming_a_villager_is_free_and_chronicled`, `names_are_trimmed_and_checked`, `bad_renames_change_nothing`, `renaming_the_settlement_is_chronicled_and_saved` | integration | PASS |
| 13 | Settlement tiers in data must rise, and all four must be present | `config.rs:settlement_tiers_must_rise` | unit | PASS |
| 14 | Every chronicle event reads as a dated sentence; the top bar labels the tier; long text is clipped | `story.rs` tests (4) | unit | PASS |
| 15 | Lineage names partner, parents, and children, and says when family members are gone | `story.rs:lineage_*` (2) | unit | PASS |
| 16 | Building panels show build progress, residents, fields and ripe food, or purpose | `story.rs:building_lines_describe_progress_and_purpose` | unit | PASS |
| 17 | The rename box starts with the current name, takes only printable ASCII up to the limit, and saving renames the target | `naming.rs` tests (4) | unit | PASS |
| 18 | The chronicle panel fits beside the inspect panel on small and large screens, takes its clicks, and scrolls newest first with clamping | `ui.rs:chronicle_*` (3) | unit | PASS |
| 19 | Clicking a building's tile selects it | `entities.rs:picks_the_building_under_the_pointer` | unit | PASS |
| 20 | Pan keys do nothing while typing a name | `camera.rs:pan_keys_steer_the_view_unless_typing` | unit | PASS |

Final run, `cargo test --workspace --release`: app 63, core unit 50, determinism 4, life 23, player 16, save 10, settlement 24, villagers 6; 0 failed.

## Balance evidence

`cargo run --release -p terrarium-core --example diag -- 0 112 <seed>` (4 in-game years, no player help):

| Seed | Name | Tier | Pop day 112 | Finished buildings | Food stock | Weak |
|---|---|---|---|---|---|---|
| 42 | Fernley | Hamlet | 15 | 4 huts, 3 farms, 1 storehouse, 1 well | 50 | 0 |
| 7 | Greenmere | Hamlet | 15 | 4 huts, 3 farms, 1 storehouse, 1 well | 90 | 0 |
| 1234 | Willowton | Hamlet | 17 | 4 huts, 3 farms, 1 storehouse, 1 well | 102 | 0 |

In M4a, end-of-winter food dipped to 0 to 10; it now stays at 50 or more.

## Performance

Bench 36000 (500 villagers, life off): mean 851.7 us (M4a: 771.5), p99 1834.5 us, PASS. Heap 3.0 MiB.

## Golden hash

`0xC209_2CD1_11AA_0278` to `0x5916_EE93_2681_C7BA`: the settlement is saved, hashed state.

## Coverage and known gaps

- `cargo-llvm-cov` is not installed, so no percentage is reported.
- Drawing code (sprites, panels, the rename box) is not unit-tested; its layout and text are.
- If the wanted building has no valid site, the planner waits on it and builds nothing else. This already existed for huts. All three soak seeds built every kind.
- Terraforming can reshape crop fields; a field raised into hills keeps its crop but no longer grows.
- Names take printable ASCII only in the app (the font's range); the core accepts any non-control character.
- Town and City need 40 and 80 villagers; no soak reaches them yet (speculating: years 8 and up).

## Merge evidence

If squash-merged, copy the checkpoint table into the squash commit body.
