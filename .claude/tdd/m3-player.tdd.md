# TDD evidence: M3 Player (influence and five powers)

Branch `m3-player`, base `main` at `7246047`. Source plan: the M3 plan approved in session ("Yes for all"), no `*.plan.md` file. Journeys were derived from SPEC.md sections 5.5 and 8.

## User journeys

1. As a player, I want influence that regenerates (faster with more villagers), so that I can intervene without controlling anyone.
2. As a player, I want to raise or lower land and plant forest where I click, so that I can reshape the island.
3. As a player, I want to gift supplies, bless the harvest, and send a traveler, so that I can nudge the settlement.
4. As a player, I want clear feedback when a power cannot be used, so that I know why nothing happened.
5. As a player, I want my powers, cooldowns, and queued commands to survive save and load, and old saves to keep working.
6. As a player, I want 1x/2x/4x speeds and to follow a villager with the camera.

## Checkpoints (all on `m3-player`, reachable from HEAD)

| Stage | Commit | Evidence |
|---|---|---|
| Core RED | `238e086` | `cargo test -p terrarium-core --test player`: 63 compile errors, all missing M3 API (no `player` module, `command`, `take_outcomes`, `SimState.player`, `SimConfig.powers`, `availability_consistent`) |
| Core GREEN | `0139b04` | `cargo test --workspace --release`: player 15/15, all suites pass; clippy clean |
| App RED | `68e7e6e` | `cargo test -p terrarium`: 27 compile errors, all missing M3 app API (`Targeting`, `tile_at`, `Layout.powers`, `Camera::follow`, `notice_for`, `brush_radius`, `UiAction::Power`, `text_limit`, `status_text`) |
| App GREEN | `90e3186` | `cargo test --workspace --release`: app 47 (was 33); clippy clean for windows-gnu and linux-gnu |
| Bench + CI | `b98c324` | `terrarium --bench`: mean 896.6 us, p99 1761.1 us, max 2727.5 us at 503 villagers with a power every in-game hour; targets PASS |
| Review RED | `11cfe5c` | `resources_follow_worldgen_terrain_rules_when_land_moves` fails: berries survive grass raised to hills (left: Berries, right: None) |
| Review GREEN | `9c36558` | all suites pass; core unit 48 |
| v3 fixture | `6530a91` | characterization test passes on creation; mutation (v3 loader drops player block) fails it |

## Test specification

| # | What is guaranteed | Test | Type | Result |
|---|---|---|---|---|
| 1 | Influence starts at the configured value | `tests/player.rs:influence_starts_at_configured_value` | integration | PASS |
| 2 | Regeneration is exact per day (no rounding drift) and caps | `influence_regenerates_exactly_and_caps`, `player::tests::regeneration_is_exact_over_a_day` | integration, unit | PASS |
| 3 | Commands charge their cost and report outcomes by serial | `commands_cost_influence_and_report_outcomes` | integration | PASS |
| 4 | Unaffordable commands are rejected and cost nothing | `unaffordable_command_is_rejected_and_free` | integration | PASS |
| 5 | Cooldowns block repeat use until they expire | `cooldown_blocks_repeat_use`, `add_influence_caps_and_charge_starts_cooldown` | integration, unit | PASS |
| 6 | Same seed and commands give the same hash; different commands diverge | `same_commands_give_same_hash_and_different_ones_diverge` | integration | PASS |
| 7 | Lowering floods land (clearing its resource); raising restores it | `lowering_floods_land_and_raising_restores_it`, `crossing_sea_level_floods_and_drains` | integration, unit | PASS |
| 8 | Terraforming never strands a villager in water and never touches the camp or buildings | `terraform_never_strands_villagers_or_touches_the_camp` (mutation: removing the AI walk guard fails it) | integration | PASS |
| 9 | Protected tiles keep their height | `protected_tiles_keep_their_height` | unit | PASS |
| 10 | Deposits survive terraforming only on terrain worldgen allows | `resources_follow_worldgen_terrain_rules_when_land_moves` | unit | PASS |
| 11 | Plant forest converts only bare grass, never the camp; availability counts stay exact | `plant_forest_only_converts_bare_grass` | integration | PASS |
| 12 | Nothing-to-change and out-of-bounds targets are rejected and free | `planting_with_nothing_to_plant_is_rejected_and_free`, `out_of_bounds_target_is_rejected` | integration | PASS |
| 13 | Travelers land on coast reachable from camp, at least min_dist away; landlocked worlds reject | `traveler_arrives_on_land_reachable_from_camp`, `landlocked_world_has_no_traveler_site` | integration, unit | PASS |
| 14 | Blessing speeds berry regrowth only near camp, then expires | `bless_speeds_regrowth_near_camp_only_and_expires` | integration | PASS |
| 15 | Queued commands survive save and load | `queued_command_survives_save_and_load` | integration | PASS |
| 16 | v2 saves load with default player state, checksums pinned | `v2_save_loads_with_default_player_state` | integration | PASS |
| 17 | v3 saves keep player state exactly | `v3_save_keeps_player_state_exactly` | integration | PASS |
| 18 | Instant powers fire at once; aimed powers arm, stay armed, and toggle or cancel | `targeting.rs` tests (5) | unit | PASS |
| 19 | Map clicks resolve to tiles only inside the map; brush radius follows config; notices explain rejections and arrivals | `tile_at_maps_world_points_inside_the_map`, `brush_radius_matches_config`, `notices_explain_rejections_and_arrivals` | unit | PASS |
| 20 | Power buttons fit a 640x360 window without overlap and map to their powers | `power_buttons_fit_a_small_window_without_overlap`, `power_clicks_map_to_powers` | unit | PASS |
| 21 | Inspect panel sits above the power bar | `inspect_panel_sits_above_the_power_bar` | unit | PASS |
| 22 | Population and influence always fit the top bar | `population_and_influence_always_fit` | unit | PASS |
| 23 | Speeds are 1x/2x/4x | `speeds_are_one_two_and_four_times` | unit | PASS |
| 24 | Follow-cam eases toward its target without overshoot | `camera::tests::follow_eases_toward_target_without_overshoot` | unit | PASS |

Final run: `cargo test --workspace --release`: core unit 48, determinism 4, player 16, save 10, villagers 6, app 47; 0 failed.

## Golden hash

`SimState::hash()` now also covers player state, so the seed-42 golden hash moved from `0x1DE4_0851_3372_F7B9` to `0x38D4_D4BF_4956_2996`. The sim-only hash was checked and still equals the M2 value, so worlds with no commands behave exactly as before.

## Coverage and known gaps

- Coverage tooling (`cargo-llvm-cov`) is not installed, so no percentage is reported. Every public power path, rejection, and save path has a test above.
- Drawing code (power bar rendering, brush preview, blessing ring, follow-cam wiring in `main.rs`) is not unit-tested; it was checked by build and clippy only. No GUI automation was run.
- Command queue length is not capped; each queued command is checked against influence when applied, so the effect of spam is bounded by influence.

## Merge evidence

If the branch is squash-merged, copy the checkpoint table above into the squash commit body.
