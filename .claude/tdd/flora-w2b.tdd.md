# TDD evidence: W2b, ground clutter

Branch `flora-w2b`, base `main` (1e54ff8, W2a merged). User request:
"Merge, then W2b". Source plan: `.claude/plans/cozy-world.plan.md`, W2
"Flora that grows and sways", second half (W2a shipped the trees in #21).

## Scope and interpretation

- **Ground clutter:** flower clusters (2 to 5 blooms, densest near camp),
  tall-grass tufts, bank reeds, rocks, mushrooms in woods, and lily pads
  by the shore. Berry bushes already showed berries (W1), so nothing new
  there.
- **Falling leaves in autumn,** from broadleaf trees only.
- **Wind:** tufts, reeds, and flowers lean in the same gust wave as the
  tree crowns (`kit::canopy_sway`).
- **LOD:** sprites at full size; baked still into the half and quarter
  chunks; nothing on the map.
- **Per-frame sprite budget at 1080p:** 2000 swaying bits, checked by test
  and enforced in the draw.

Chosen interpretation, recorded instead of widening scope:

- The plan says "Poisson disc". The scatter is a hash per tile with jitter
  inside the tile (at most one placement per tile, cluster offsets two
  texels apart). It gives what Poisson disc is for, a minimum spacing and
  no visible grid, and every chunk agrees with its neighbors without
  sharing state. The tests check those properties directly (spacing of 2
  texels or more, 8 or more distinct offsets within a tile), not the
  algorithm.
- Still clutter (rocks, mushrooms, lilies) is part of the full-size ground
  bake. Swaying clutter is a sprite pass drawn after the chunks and before
  the entities, so it sits under villagers and trees.

## Task report

| Task | Test target | RED (a3cca24) | GREEN (b4eed93) |
|------|-------------|---------------|-----------------|
| Placement rules per terrain, off paths, fields, objects | `clutter_keeps_off_paths_fields_and_anything_standing` | todo!() panic | PASS |
| Scattered, never crowded, density cap | `clutter_is_scattered_not_gridded_and_never_crowded` | todo!() panic | PASS |
| Flowers near town, clusters, seasons | `flowers_are_thickest_near_town_and_keep_to_their_seasons` | todo!() panic | PASS |
| Mushrooms, lilies, reeds, rocks, tufts by season | `mushrooms_come_with_autumn_and_lilies_leave_with_winter` | todo!() panic | PASS |
| 1080p sway budget | `a_1080p_frame_stays_within_the_sway_budget` | todo!() panic | PASS |
| Sway at most a texel, still bits never | `swaying_bits_lean_a_texel_at_most_and_still_ones_never` | todo!() panic | PASS |
| Every kind has a look in every season | `every_kind_has_an_outlined_look_in_every_season` | todo!() panic | PASS |
| Autumn leaves from broadleaf trees only | `leaves_fall_from_broadleaf_trees_in_autumn_only` | todo!() panic | PASS |
| Ground bakes still clutter; small sizes bake swaying clutter | `paint::ground_bakes_still_clutter_and_leaves_swaying_clutter_to_sprites` | todo!() panic | PASS |

Commands and results:

- RED: `cargo test --release -p terrarium` gave 336 passed, 9 failed, every
  failure a `todo!()` in `render/clutter.rs`.
- GREEN: `cargo test --workspace --release --no-fail-fast` passes: terrarium
  345, core lib 76, and every integration suite.
- `cargo clippy --workspace --all-targets --release -- -D warnings` is clean.
- `cargo fmt --all --check` is clean.
- `./target/release/terrarium --bench 36000` passes. The world hash is
  0xB4D373D7222DCB84, unchanged. Tick mean was 765.7 us and p99 2325.5 us;
  the bench times the sim, not the render.

## One existing test changed in GREEN

`paint::a_chunk_is_its_window_of_the_world` compared the small-size chunk
with the bare window, which held only because its chunk had no trees.
Small-size chunks now also carry the swaying clutter, baked still. The
expected value is now the window with the same stamps (swaying clutter,
then trees). The test still guards what it guarded before: a chunk is its
window of the world.

## Test specification

| # | What is guaranteed | Test | Type | Result |
|---|--------------------|------|------|--------|
| 1 | No clutter on worn paths, fields, or tiles with an object; every foot is inside its tile; lilies only on shallow water next to land; reeds only on land next to water; mushrooms only in forest; nothing else in water | `clutter_keeps_off_paths_fields_and_anything_standing` | unit, whole seed 3 world, 4 seasons | PASS |
| 2 | No two bits within 2 texels; at least 8 distinct x offsets within a tile; fewer than 0.6 bits per open tile | `clutter_is_scattered_not_gridded_and_never_crowded` | unit | PASS |
| 3 | Flowers per grass tile within 12 tiles of camp are more than double the rate elsewhere; none in winter; autumn has fewer than half of summer; under 10% of blooms are alone | `flowers_are_thickest_near_town_and_keep_to_their_seasons` | unit | PASS |
| 4 | More mushrooms in autumn than summer and none in winter; lilies in summer and none in winter; reeds and rocks stay in winter; fewer tufts in winter | `mushrooms_come_with_autumn_and_lilies_leave_with_winter` | unit | PASS |
| 5 | A 1080p view at 16 px per tile around camp has more than 100 and at most 2000 swaying bits | `a_1080p_frame_stays_within_the_sway_budget` | unit | PASS |
| 6 | Lean is within one texel; still kinds never lean; something moves | `swaying_bits_lean_a_texel_at_most_and_still_ones_never` | unit | PASS |
| 7 | Every kind in every season has a look of at most 9 x 10 texels, with a foot inside it and a swaying top exactly when the kind sways | `every_kind_has_an_outlined_look_in_every_season` | unit | PASS |
| 8 | No summer leaves; pines never drop leaves; a falling leaf stays within 10 texels of its tree and above its foot; no more than a third of broadleaf trees drop at once; leaves are deterministic | `leaves_fall_from_broadleaf_trees_in_autumn_only` | unit | PASS |
| 9 | Small-size chunks differ from the full-size ground by the swaying clutter; still bits are outlined in the full-size ground | `ground_bakes_still_clutter_and_leaves_swaying_clutter_to_sprites` | unit | PASS |
| 10 | The world hash is unchanged (render only) | `terrarium --bench 36000` | bench | PASS |

## Coverage and known gaps

- The sprite pass (`ClutterSprites::draw`) and the leaf draw in
  `entities::draw` need a GPU context and are not unit tested. Their
  inputs (`scatter`, `lean`, `art`, `leaf`, the budget) are tested, and
  the game shots below show the result.
- Mushrooms are rare in seed 7's camp view and in the four-season strip.
  They show in tests, not in the gate image.

## Visual gate

`docs/art/w2b.png` has three parts:

- Seed 7's camp, south (summer).
- The same camp, north (winter).
- One shore of seed 3 in spring, summer, autumn, and winter.

The game shots used a scratch `--save`. The season strip came from a
throwaway local test that was not committed.
