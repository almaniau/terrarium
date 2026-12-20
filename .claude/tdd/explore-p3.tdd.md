# TDD evidence: explore and fog, P3 (drawing the fog)

**Source plan:** `.claude/plans/explore-fog.plan.md`, phase P3 (D4, D7).

## User journeys

1. As a player, I want land nobody has seen to lie under fog, so that I can
   see there is more to find.
2. As a player, I want the fog to draw back when my villagers find land.
3. As a player, I want found islands to look like one world with mine, with no
   coast or wood cut off along a straight line.

## Change

- `render/fog.rs` (new): how deep each tile lies in the fog, eased toward the
  truth so land is uncovered gently, and one shader pass that draws it. Where
  the shader fails to load, the same fog is drawn plain.
- `main.rs`: fog goes over the ground and all on it, under the night and the
  signs. New option `--look X,Y` for review pictures.
- `regions.rs`: near a line where islands meet, the island further from home
  takes on its neighbor's heights and moisture, mirrored, over 28 tiles.
  Islands whose main land already touches get no sandbar.
- `world.rs`: a count of finds, so the fog only looks when land was found.

## Task report

| Step | Command | Result |
|------|---------|--------|
| RED (de8501b) | `cargo test --release -p terrarium-core --test regions`; `-p terrarium fog` | coasts: 1 failed (land changes kind at 1,399 of 3,072 places along the lines); fog: 3 failed, 2 passed on the stub |
| GREEN (ab33fa9) | the same | 13 passed; 6 passed |
| Tuning | `-p terrarium fog` | 7 passed (one new: shader and field agree on the step) |
| Full suite | `cargo test --workspace --release --no-fail-fast` | 641 passed, 0 failed |
| Lint | clippy `-D warnings`, `cargo fmt --all --check` | clean |
| Bench | `terrarium --bench 36000` | PASS, see below |

## Guarantees

| # | What is guaranteed | Test |
|---|--------------------|------|
| 1 | Fog never lies on known land, and is thick away from it | `fog_never_lies_on_known_land_and_is_thick_away_from_it` |
| 2 | It thickens the same in every direction | `the_fog_thickens_evenly_in_every_direction` |
| 3 | Found land is uncovered gently, then matches the known land | `found_land_is_uncovered_gently_and_then_matches_the_known_land` |
| 4 | A world with nothing hidden has no fog | `a_world_with_nothing_hidden_has_no_fog` |
| 5 | At most 3% of places along the lines change kind of land | `coasts_and_woods_run_on_from_one_island_to_the_next` |
| 6 | The home island is kept, and every island can be walked to | `the_home_island_is_kept_tile_for_tile`, `every_new_island_can_be_walked_to_from_camp` |

Broken on purpose, one at a time, each failing a test: fog following only the
chunk where land was found, fog not told of finds, fog clearing at once, and a
sandbar carved between islands that already touch (golden hash only).

## The golden hash changed

It went from `0xA95B25863D676194` to `0xD6A74AA2F572DC0C`. The first guess, that
only the coast shaping did it, was wrong: with the shaping off the hash still
differed. Comparing worlds tile by tile on seeds 42, 7, 1234, and 5 showed the
rest: with the shaping off, only sand and water differ (132 to 646 tiles, the
sandbars). With it on, nothing but sandbars differs beyond the 28-tile strips,
and on the home island only sandbar tiles do (32 to 98).

## Speed

| | P2 | P3 | target |
|---|---|---|---|
| Mean tick | 846 us | 830 us | 2,000 us |
| p99 tick | 2,401 us | 2,649 us | 10,000 us |
| Catch-up | 7.6 s | 8.2 s | 20 s |

Single runs, so the differences may be noise. Fog on the processor: 9.8 ms once
at the start, 1.7 ms in the frame land is found, and under 0.1 ms in a frame
while it clears. On the graphics card here: 0.2% to 2.8% of its time, measured
before the last change to the edge.

## Known gaps

- The shader itself has no automatic test; it was checked in pictures (far,
  near, winter, summer, night, the world's corner). Seen on one Windows
  machine only. The plain fallback was seen by breaking the shader on purpose.
- The drift and the clearing were not watched live, only in still pictures and
  (the clearing) in a test.
- The fog's edge wanders up to 15 tiles into unseen land, so a strip of it can
  be seen before anyone has been there. It still cannot be used.
- Save format v10 is one-way: an older build cannot open a saved v10 world.
