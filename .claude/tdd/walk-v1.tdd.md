# TDD evidence: W1b, villagers respect the world

Branch `walk-v1`, stacked on `art-w1` (PR #13). No plan file: the journeys
below were derived during this run from the user's request, "The villagers
should interact with the environment, they shouldnt be walking over objects
and landscape". RED: `066218a`. GREEN: `2d0463c`.

## User journeys

1. As a player, I want villagers to walk around trees, rocks, bushes, and
   buildings instead of through them.
2. As a player, I want the land's ledges and rivers to matter: villagers
   climb on ramps and cross on bridges, and I can see both.
3. As a player, I want villagers to stand beside what they chop, quarry,
   pick, build, or sleep in, and to pass behind trees.
4. As a player, I want the town to keep growing as before, my saves to keep
   loading, and the game to stay fast.

## Plan to test mapping

| Behavior | Test target | RED (`066218a`) | GREEN (`2d0463c`) |
|---|---|---|---|
| Objects block; crops, clay, and forest floor do not | `passage::trees_boulders_bushes_and_buildings_block_but_crops_clay_and_forest_floor_do_not` | `todo!()` | pass |
| Ledges only on ramps; diagonals never change level | `passage::ledges_are_climbed_only_on_ramps` | `todo!()` | pass |
| Rivers only on bridges | `passage::rivers_are_crossed_only_on_bridges` | `todo!()` | pass |
| Nothing once reachable is cut off | `passage::every_place_that_could_be_walked_to_still_can` (seeds 1, 3, 7) | `todo!()` | pass |
| No meadow walled in by the woods | `passage::no_meadow_or_crossing_is_walled_in_by_the_woods` (seeds 1, 3, 42) | added in GREEN (see below) | pass |
| A felled tree never makes another spring up | `passage::felling_trees_never_makes_another_spring_up` | added in GREEN; fails with the cuts unseeded ("a cut closed at (92, 6)") | pass |
| Walks end beside the object, on its level | `path::a_beside_path_ends_next_to_the_object`, `path::beside_means_on_the_same_level` | `todo!()` | pass |
| Path cache forgets when the way changes | `path::the_path_cache_forgets_when_the_way_changes` | fail | pass |
| Unreachable goals fail without a search | `path::a_goal_walled_off_fails_without_searching` | added in GREEN (speed only) | pass |
| Villagers never stand on objects, cliffs, or rivers | `tests/passage.rs::villagers_never_walk_onto_objects_cliffs_or_rivers` | fail | pass |
| Villagers work and sleep beside the target | `tests/passage.rs::villagers_work_beside_what_they_gather_build_or_sleep_in` | fail | pass |
| Buildings keep clear of crossings, with a way in | `tests/passage.rs::buildings_stand_clear_of_crossings_and_keep_a_way_in` | fail | pass |
| Runtime woods count like a fresh load | `world::woods_changed_at_run_time_count_their_trees_like_a_fresh_load` | added in GREEN | pass |
| Tree sprites in the depth order; shadows stay in the ground | `entities::trees_take_their_place_in_the_depth_order`, `paint::full_size_ground_leaves_tree_bodies_to_sprites_but_keeps_their_shadows` | `todo!()` | pass |
| Planked bridges, stepped ramps | `paint::bridges_are_planked_across_the_river`, `paint::ramps_are_steps_cut_into_the_ledge` | `todo!()` | pass |
| Worn paths keep to the way | `paths::worn_paths_go_around_trees_and_cross_on_bridges_and_ramps` | `todo!()` | pass |
| Sleepers beside their hut are indoors | `entities::sleepers_beside_their_own_hut_are_indoors` | `todo!()` | pass |

RED run: core lib 50 passed, 12 failed; `tests/passage.rs` 2 passed, 4
failed; terrarium 269 passed, 12 failed; all on `todo!()` stubs, the moved
ground rules, or villagers standing on their targets.

GREEN run, `cargo test --workspace --release`: terrarium 281 passed; core
lib 66; away 31, clock 21, determinism 4, life 22, neighbors 23, passage 6,
player 16, save 10, settlement 24, villagers 5; 0 failed.
`cargo clippy --workspace --all-targets --release -- -D warnings` clean;
`cargo fmt --all --check` clean.

Bench, `terrarium --bench 36000`: mean 807 us, p99 2759 us, catch-up
2.0 s, all PASS; world hash `0x242C866CDACB0F83`. 240888 of 390172
searches fail. The counters do not split failures by cause (fast fail on
the labels or a spent node budget).

## What GREEN found and fixed beyond the RED tests

- **Thick woods walled meadows in.** At 70% tree density, about half the
  open land was cut off. A fixed trail grid only brought that down to
  6.7%. It was replaced by per-region cuts: the cheapest trees to cut that
  join every meadow and crossing end. Walled-in land is now under 1% (only
  tiny pockets inside rock deposits), and worldgen lifts deposits off the
  cuts.
- **Ramps were too far apart.** Spacing them per kind across all ledges
  made an 11-tile climb take a 530-step walk. Ramps are now spaced per pair
  of regions with `SPACING` 8, and that walk takes 12 steps.
- **Save/load diverged.** Recomputing the cuts changed trees without
  updating the per-chunk availability counts. `refresh_passage` now
  resyncs them and re-bakes changed chunks.
- **Trees sprang up where a cut moved,** once sealing a villager in to
  starve. Cuts now only ever grow and are saved: format v9 appends them
  after the unchanged v8 body, and v8 saves compute them afresh.
- **Sleeping beside the hut rested like sleeping outdoors.** It now counts
  as home, matching the render's "indoors".

## GREEN-phase test changes

- The ground levels test reads a bridge's river tile as level 0. The sim
  gives a bridge its banks' level, but the water under it lies flat.
- The `indoors` helper takes the world width, so its test passes it.
- In the player terraform test, a building's tile must be dry rather than
  passable, since buildings now block.
- The life retire test asks only that the widow is unlinked from the
  elder, since they may pair again the same day.
- The neighbors fixture tests expect the current format (v9) on re-save
  and check that the re-saved file reloads identically, instead of a
  byte-for-byte v8 copy.
- Golden hashes changed on purpose:
  - the determinism golden for seed 42 after 1000 ticks, from
    `0x4041F9355825E188` to `0x4E50C612B6D91C6C`;
  - the v7 and v8 fixture sim hashes, which now count the cuts. Their land
    hashes are unchanged.

## Coverage and known gaps

- No coverage tool is configured for this workspace, so no percentage is
  claimed.
- The real-clock soaks are sensitive to random draws. Seed 42 reached
  Hamlet only after the sleep fix and the lasting cuts; all soaks pass now.
- Some tiny pockets (3 to 5 tiles) inside stone deposits stay walled in
  until the stone is quarried.
- A child is born on the hut's own tile, which is blocked. A step is
  checked only at its destination, so they can step off. No test pins this
  for newborns; `someone_standing_where_a_tree_grew_walks_off` pins it for
  a blocked tile in general.
- The visual gate is pending: `docs/art/w1b.png`.
