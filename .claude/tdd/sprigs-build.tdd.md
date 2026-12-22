# TDD evidence: S1, choose and move buildings

Branch `sprigs-rework`, from main `b65c661`. Source plan:
`.claude/plans/sprigs-rework.plan.md` (approved), step S1. Visual gate: "Look
approved" (S0, `88ca75c`), which also asked for the shop's hint lines to go.

Commits: town RED `cc9e495`, town GREEN `f1c330a`, screens RED `42c9db7`,
screens GREEN: the commit that adds this file.

## User journeys

1. As a player, I want to choose a building and say where it goes.
2. As a player, I want to pick up a house and set it down somewhere else.
3. As a player, I want to undo a change to the land.
4. As a player, I want nothing on screen that tells me what to do.
5. As a player, I want my town to load as it was.

## What is guaranteed

| # | Guarantee | Test | RED | GREEN |
|---|---|---|---|---|
| 1 | Building, moving, undo, prices, refusals, and saves in the town | `terrarium-core/tests/build.rs` | no `build` (compile) | pass |
| 2 | A v12 save keeps everything | `a_v12_save_keeps_everything` | compile | pass |
| 3 | A building is taken from the shelf and put down once | `shelf::a_building_is_taken_from_the_shelf_and_put_down_once` | no `Shelf` (compile) | pass |
| 4 | Where it does not fit it stays in hand and nothing is paid | `shelf::where_it_does_not_fit_it_stays_in_hand` | compile | pass |
| 5 | What cannot be paid stays on the shelf | `shelf::what_cannot_be_paid_stays_on_the_shelf` | compile | pass |
| 6 | A finished house can be picked up and set down, a site cannot | `shelf::a_house_is_picked_up_and_set_down_somewhere_else`, `shelf::a_site_cannot_be_picked_up` | compile | pass |
| 7 | Esc puts back one thing at a time | `shelf::esc_puts_back_one_thing_at_a_time` | compile | pass |
| 8 | A well in hand shows the fields it would water | `shelf::a_well_in_hand_shows_the_fields_it_would_water` | compile | pass |
| 9 | The shelf and its names fit all six windows | `shelf::a_name_is_a_name_and_stays_on_the_screen`, `ui::nothing_overlaps_or_leaves_the_screen_in_six_windows` | compile | pass |
| 10 | The Land tab has three tools with their prices | `shop::the_land_tab_has_the_three_tools_with_their_prices` | written with the code | pass |
| 11 | The faster distance rule gives the old answers | `camp::buildings_are_as_far_apart_as_their_nearest_tiles` | written with the code | pass |

Tests for hint lines, the belt, and refusal sentences were removed or turned
around, as those texts are gone. The last draw-a-line message was caught by
such a test.

## Checks

- 362 sim tests and 515 app tests passed, 0 failed.
- `cargo clippy --workspace --all-targets -- -D warnings` and
  `cargo fmt --all --check`: clean.
- Bench: PASS. Hash `0x3B2BF9CE4CC07774` became `0x32EA7BFDC0B78EDF`. Reason:
  land edits are now in the undo list, which is hashed. With only that note
  switched off, in a throwaway copy, the old hash came back.
- A copy of the player's v12 save: loaded with 10 people and 8 buildings, more
  than 400 allowed spots for each kind, a chosen well was built and moved, and
  the town was saved and loaded the same.

## Known gaps

- Not played in a window: mouse and keys in `main.rs` were checked by reading,
  and the pictures (`--art-shot PATH --scene sprigs`, `real-*`) use the real
  shelf and shop over a drawn town.
- Looking at one new spot takes 9 to 12 ms in the worst case, in a new town.
  The shop's own check takes up to 14 ms. Both are only done when the mouse
  reaches another tile, or every 20 ticks.
