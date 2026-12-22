# TDD evidence: scenery that does not repeat

Branch `scenery`, from main `83ff140`. No plan file: the user's request was
"i also dislike how the enviornment looks repetitive, all the rocks look
misplaced and boring and same with the other enviornment". Visual gate: the
first sample was "sharp and crowded"; the softer, sparser one is "Scenery
approved".

Commits: RED `92e0830`, GREEN `dcf9997`.

Order of work, stated plainly: the look was drawn first, for the visual gate,
and the tests were written after it was approved. RED was then confirmed by
putting the new tests on main's code, where they do not compile (18 errors).

## User journeys

1. As a player, I want rocks, bushes, and plants in many shapes, so that the
   land does not repeat.
2. As a player, I want rocks to lie where rock belongs, in quarries and by
   cliffs.
3. As a player, I want soft scenery and open land, not a sharp, crowded field.
4. As a player, I want the sim, my save, and the speed unchanged.

## Test specification

| # | What is guaranteed | Test | RED | GREEN |
|---|---|---|---|---|
| 1 | No two shapes of a kind are alike | `scenery::every_shape_is_cut_square_and_unlike_the_others` | no `scenery` module | pass |
| 2 | Boulders, bushes, stones, and logs have no hard outline | `scenery::what_lies_on_the_ground_has_no_hard_outline` | no module | pass |
| 3 | Snow lies on every boulder in winter only | `scenery::snow_lies_on_boulders_in_winter_only` | no module | pass |
| 4 | Ore shows on every boulder in every season | `scenery::ore_shows_on_every_boulder` | failed at run time (snow hid it) | pass |
| 5 | Ripe bushes have berries, picked ones none | `scenery::a_ripe_bush_has_berries_and_a_picked_one_has_none` | no module | pass |
| 6 | No two boulders side by side, and every quarry shows one | `paint::no_two_boulders_stand_side_by_side_and_every_quarry_has_one` | compile | pass |
| 7 | Loose stones are over 8 times as common by quarries and ledges | `clutter::loose_stones_gather_by_quarries_and_cliffs` | compile | pass |
| 8 | Grass and ferns grow in patches | `clutter::grass_and_ferns_grow_in_patches_with_bare_land_between` | compile | pass |
| 9 | Every shape is used; ferns and logs only in woods | `clutter::every_shape_of_every_kind_lies_somewhere` | compile | pass |
| 10 | A quarry mined out across a chunk's edge repaints the chunk | `ground::a_quarry_across_the_border_changes_the_key_only_once_it_is_mined_out` | failed at run time (a real bug in the sample) | pass |

Changed on purpose with the look: fruit trees are fewer than half the trees
near town (was all), saplings fill about a third of the gaps (was all), and
still clutter is matched texel by texel in the ground (was: has an outline).

## Validation at GREEN `dcf9997`

- Tests, release: 845 passed, 0 failed (345 sim, 500 app; 835 on main).
- `cargo clippy --workspace --all-targets --release -- -D warnings`: exit 0.
- `cargo fmt --all --check`: clean.
- `terrarium --bench 36000`: hash `0x3B2BF9CE4CC07774` (unchanged), targets PASS.
- Painting one chunk, median of 192: 12.8 ms, main 12.3 ms (95th percentile
  15.3 and 14.1). The first version took 18.9 ms; cheap checks now run first.
- The two approved views were taken again with the finished build and match.

## Known gaps

- Coverage was not measured: no coverage tool is set up for this project.
- Full-grown trees keep their dark outline and are as dense as before; each
  is a real tree that blocks.
