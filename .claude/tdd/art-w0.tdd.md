# TDD evidence: W0, the cozy world kit and its sample

Branch `art-w0`, stacked on `env-e1` (PR #11). Source plan:
`.claude/plans/cozy-world.plan.md`, milestone W0 (style sample gate),
approved by the user: "Yes start on W0 and yes sound would be good but
create a toggle". The sound part is W7 and is recorded in the plan; it is
not part of W0. User complaint behind the plan: "I dont like how basic and
lifeless the environment looks."

W0 builds the kit and a sample island only. The running world does not use
the kit yet (that is W1 onward, after the user approves the sample).

## User journeys

1. As a player, I want the ground to look calm and soft, not like static.
2. As a player, I want to see height, paths, water, and trees read apart at
   a glance, in every season.
3. As a player, I want the world to feel alive: something small is always
   moving, and critters react to villagers.
4. As the owner, I want to judge the new look before the world is rebuilt
   with it.

## Task report

| Task | RED | GREEN |
|---|---|---|
| Tile map parsing and errors (`kit.rs`) | `2130274`: `todo!()` | `3e2344c`: pass |
| Soft ground, wobbling edges, ledges, water, seasonal ground (`kit.rs`) | `2130274`: 6 `todo!()` failures | `3e2344c`: pass |
| Trees by species, season, and stage; canopy sway (`kit.rs`) | `2130274`: 4 `todo!()` failures | `3e2344c`: pass |
| Flowers, critters, fleeing birds (`kit.rs`) | `2130274`: 4 `todo!()` failures | `3e2344c`: pass |
| The world sample scene (`world_sample.rs`) | `2130274`: 6 `todo!()` failures | `3e2344c`: pass |
| `--scene` and `--season` flags (`main.rs`) | `2130274`: "unknown argument: --scene" | `3e2344c`: pass |

RED run, `cargo test -p terrarium --release`: 224 passed, 22 failed, all
new; 21 on `todo!()` and 1 on the unknown `--scene` argument. GREEN run: 246
passed, 0 failed.

## Test specification

| # | What is guaranteed | Test | Result |
|---|---|---|---|
| 1 | A bad map (unknown ground, ragged rows, size mismatch) is reported, naming the problem | `kit::a_bad_map_is_reported` | PASS |
| 2 | The new ground has under a third of today's pixel-to-pixel speckle | `kit::ground_is_much_softer_than_todays` | PASS |
| 3 | Terrain edges wobble (3+ distinct crossings) but stay within 5 px of the tile border | `kit::edges_wobble_but_stay_near_the_tile_border` | PASS |
| 4 | A ledge has a lip brighter than the top and a face darker than the ground below it | `kit::ledges_have_a_lit_lip_and_a_shaded_face` | PASS |
| 5 | Deep water is darker than shallows, and the shore has foam | `kit::water_deepens_away_from_the_shore_and_meets_it_with_foam` | PASS |
| 6 | Autumn ground is warmer and winter ground snowier than summer | `kit::seasons_repaint_the_ground` | PASS |
| 7 | Path, water, and leaves differ from grass by 20+ luma in every season (grayscale check) | `kit::paths_water_trees_and_grass_read_apart_in_grayscale` | PASS |
| 8 | All 64 species x season x stage trees bake, use the plum outline, never pure black | `kit::every_tree_bakes_in_every_season_and_stage` | PASS |
| 9 | Trees grow sapling < young < full; a stump has no canopy | `kit::trees_grow_through_their_stages` | PASS |
| 10 | Spring blossoms, autumn orange, sparse winter oaks, snowy pines, summer fruit | `kit::seasons_dress_the_trees` | PASS |
| 11 | Canopies sway at most 1 px and out of step with distant trees | `kit::canopies_sway_one_pixel_out_of_step` | PASS |
| 12 | Flowers cluster, mostly on meadows, never crowded, 3+ kinds | `kit::flowers_grow_in_clusters_mostly_on_meadows` | PASS |
| 13 | Butterflies by warm days, fireflies on summer nights, birds by day, fish always | `kit::critters_keep_their_hours_and_seasons` | PASS |
| 14 | Critters move at most 2 px per 20 ms and stay within 40 px of home | `kit::critters_drift_smoothly_near_home` | PASS |
| 15 | Birds sit calm, ignore far walkers, fly up and away from close ones, without jumps | `kit::birds_fly_off_when_someone_comes_close` | PASS |
| 16 | The sample map is valid and 24 x 14 tiles | `world_sample::the_map_is_valid` | PASS |
| 17 | Scene and season names parse (including "fall"), bad ones do not | `world_sample::scenes_and_seasons_parse` | PASS |
| 18 | The same moment draws the same frame | `world_sample::the_same_moment_draws_the_same_frame` | PASS |
| 19 | No pure black in any of the 12 season and light combinations | `world_sample::every_season_and_light_renders_without_pure_black` | PASS |
| 20 | 300+ pixels change in 0.4 s, including the pond | `world_sample::the_world_is_never_still` | PASS |
| 21 | At night the campfire lights the ground around it | `world_sample::nights_glow_around_the_campfire` | PASS |
| 22 | `--scene` and `--season` parse and reject bad values | `tests::sample_scene_and_season_flags` | PASS |

## Visual review

Shots of all 4 seasons x 3 lights at `--at 3`. Changes made after review:

- The ledge read as a thin fence: the face went from 5 to 8 px with a
  darkening ramp, cracks, lip drips, a 2-row cast shadow, and brighter grass
  on top.
- The grass looked like camouflage: patches grew larger, and the middle tone
  covers more ground. Path edges got smoother (noise scale 7 to 9).
- Birds were 3 px smudges: now 7 x 5 sprites with an outline, and a
  flapping flight pose.
- A white butterfly over a canopy read as a pair of eyes: its wings are now
  light blue.
- Night was murky green: a lighter, cooler grade.
- Winter snow was blotchy: closer snow tones.

The sample is in `docs/art/world.png` and in STYLE.md, "The cozy world kit".

## Gates

- `cargo test --workspace --release --no-fail-fast`: every suite ok
  (terrarium 246 passed).
- `cargo clippy --workspace --all-targets --release -- -D warnings`: clean.
- `cargo fmt --all -- --check`: clean.
- `terrarium --bench 36000`: targets PASS; world hash `0xF658E5615CD7851C`,
  unchanged (the sim is untouched).

## Known gaps

- The kit is not yet used by the running world (W1 onward).
- The sample renders on the CPU every frame; this is fine for a 384 x 224
  sample, but W1 bakes ground per chunk and draws sprites on the GPU.
- Coverage is not measured with a tool in this repo; every public kit
  function is exercised by at least one test above.
