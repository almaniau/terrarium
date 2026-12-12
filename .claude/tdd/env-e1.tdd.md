# TDD evidence: E1, zoom levels that stay pretty

Branch `env-e1`, stacked on `art-phase2` (PR #10, CI 4/4 passing, not yet
merged). Source plan: `.claude/plans/ui-and-environment.plan.md`, milestone
E1, approved by the user ("Continue."). User complaint: "I dont like how the
art breaks down if you zoom too far out."

## User journeys

1. As a player, I want to zoom all the way out and still see a pretty,
   readable island, not speckle.
2. As a player, I want zooming in and out to feel smooth, with no pop
   between detail levels.
3. As a player, I want to find my town when zoomed far out.

## Task report

| Task | RED | GREEN |
|---|---|---|
| Zoom tiers, map cross-fade, chunk level, box filter, town marker (`render/lod.rs`) | `02184cb`: 5 `todo!()` failures | `4158774`: pass |
| Hand-styled map: paint, per-chunk refresh (`paint.rs`) | `02184cb`: 6 `todo!()` failures | `4158774`: pass |
| 3 px per tile floor (`camera.rs`) | `02184cb`: failed at 2 px | `4158774`: compile-time check passes |
| `--zoom PX` flag (`main.rs`) | `02184cb`: "unknown argument" | `4158774`: pass |

RED run: `cargo test -p terrarium --release`: 211 passed, 13 failed, all
new tests. GREEN run: 224 passed.

## Test specification

| # | What is guaranteed | Test | Result |
|---|---|---|---|
| 1 | Close from 12 px per tile, middle from 5, far below 5 | `lod::tiers_follow_the_zoom` | PASS |
| 2 | The map fades in from 6 to 4 px per tile, half at 5, never jumps or reverses | `lod::the_map_fades_in_without_a_pop` | PASS |
| 3 | Wherever terrain chunks are drawn (4 px per tile and up), their texture is never shrunk | `lod::terrain_is_never_shrunk_where_it_is_drawn` | PASS |
| 4 | Halving averages every 2 x 2 block (box filter), not one sample | `lod::box_half_averages_each_two_by_two_block` | PASS |
| 5 | The town marker is visible, grows with population, but sub-linearly | `lod::the_town_marker_grows_gently_and_stays_visible` | PASS |
| 6 | The map covers the world and is opaque | `paint::the_map_is_world_sized_and_opaque` | PASS |
| 7 | Sea is blue, forest green and darker than grass | `paint::the_map_shows_the_terrain` | PASS |
| 8 | Deep woods are calm; wood edges against grass are outlined darker | `paint::forests_merge_into_outlined_blobs` | PASS |
| 9 | Every shore is one clean 1 px line, never thick | `paint::shorelines_are_one_clean_line` | PASS |
| 10 | The map has under half the pixel-to-pixel change of the old shrunk terrain (the speckle metric) | `paint::the_map_has_less_speckle_than_shrunk_terrain` | PASS |
| 11 | Repainting one changed chunk gives the same pixels as repainting all | `paint::a_refreshed_chunk_matches_the_whole_map` | PASS |
| 12 | The floor is at least 3 px per tile and the world still fits a 1280 px window | `camera::the_farthest_zoom_still_has_room_for_detail` (const) | PASS |
| 13 | `--zoom` takes a positive number and rejects the rest | `tests::zoom_flag` | PASS |

## Gates

- `cargo test --workspace --release --no-fail-fast`: 12 of 12 suites ok.
- `cargo clippy --workspace --all-targets --release -- -D warnings`: clean
  (it flagged runtime asserts on constants; the floor became a `const`
  assertion).
- `cargo fmt --all --check`: clean.
- `terrarium --bench 36000`: PASS; world hash `0xF658E5615CD7851C`, unchanged.
- Timing (throwaway ignored test, removed): `paint_map` 1.4 ms (startup and
  each season change, only while the map can be seen), one chunk 19 us.

## Visual review

- `--shot` frames at 20, 8, 5, 4, and 3 px per tile (seed 7, winter).
- First 3 px frame: the morning card covered the town, and the map's open sea
  was a few shades darker than the background, leaving a visible edge.
  Fixed: `--shot` treats the day's card as put off, and the map's deepest
  water now equals the background sea (only shallower water is lightened).
- `docs/art/zoom.png`: the previous build (art-phase2, START_SCALE patched to
  3 in a throwaway worktree) next to this one, same save, same zoom.

## Known gaps

- Between 4 and 6 px per tile, the half-size trees show through the fading
  map as a regular dot pattern for a moment; calm, but not as clean as either
  end. E2 (ground at 16 px per tile with proper tree sprites) replaces it.
- The terrain's large hill-shading blocks at 8 to 12 px per tile are the old
  ground art, also replaced in E2.
- The town marker is pale on winter snow; U1's palette pass should revisit
  it.
- `--shot` putting off the card is startup wiring without a unit test.
