# Steady view: whole villagers and a wallpaper that does not jitter

Source: two reports from the player on 2026-12-22, with a picture of a villager split between the head and the body. Journeys were derived here.

## Causes

- The head and the body are two pieces drawn at unrounded places. Where they met inside a pixel, the ground behind showed through.
- Ground, trees, houses, and plants were each rounded alone, after the view had moved, so neighbors stepped at different moments.
- They were rounded to screen units, not real pixels. At 150% scaling a unit is 1.5 pixels, so edges also cut through pixels.
- The view slowed down without ever arriving, and crept on for most of the 40 seconds at each spot.

## What is guaranteed

| # | Guarantee | Test | Result |
|---|---|---|---|
| 1 | What stands still keeps its exact distance to its neighbors while the view drifts, at 100, 125, 150, and 200% | `camera::what_stands_still_never_shifts_against_its_neighbors` | PASS |
| 2 | Things land on real pixels, at most half a pixel from their place | `camera::things_land_on_real_pixels_close_to_where_they_belong` | PASS |
| 3 | The drawn view moves by whole pixels | `camera::a_snapped_view_moves_by_whole_pixels` | PASS |
| 4 | Head and body share an edge on a real pixel, walking, hopping, or striking | `folk::a_walking_villager_never_comes_apart` | PASS |
| 5 | A drift starts and ends softly, arrives, and holds still | `diorama::a_drift_starts_and_ends_softly_and_then_holds_still` | PASS |
| 6 | A drift takes 3 to 16 seconds | `diorama::a_drift_is_calm_and_leaves_time_to_look` | PASS |
| 7 | It sets off from where the view is, with no jump | `diorama::the_view_goes_from_where_it_is_to_each_spot` | PASS |

RED: compile errors, `snapped`, `on_pixel`, `place`, and `Drift` did not exist. GREEN: 522 app and 362 sim tests passed.

A model of the rounding at the player's settings (2560 units wide, 150%, 20 units a tile, 30 FPS), over the 1,200 frames of one 40 second stay: neighbors out of step in 323 to 483 frames before, 0 after; still moving at 30 to 36 seconds before, still by 3 to 16 seconds after.

## Known gaps

Not seen in a real window. The tests cover where things are placed, not the graphics card's output.
