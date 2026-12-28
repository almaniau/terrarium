# Ground with a pattern, and snow that can be seen (S1 of stand-out.plan.md)

**Asked for:** "make the game's enviornment stand out", "Yes, draw them", and, of three strengths, "Medium".

| Guarantee | Test |
|---|---|
| No open ground is pure white, and its tones stay apart, at every height and season | `kit.rs`: open_ground_keeps_its_tones_at_every_height_and_is_never_pure_white |
| Higher ground is lighter in every season | higher_ground_is_lighter_in_every_season |
| The pattern is on part of the land, some stays calm, and paths have none | a_pattern_grows_on_part_of_the_open_ground_and_leaves_paths_alone |
| It goes on across the borders of chunks | the_pattern_goes_on_across_the_border_of_a_chunk, overlapping_windows_agree_pixel_for_pixel |
| The far map has the colors of the land close up | `paint.rs`: the_map_has_the_colors_of_the_land_close_up |
| No clothes are the color of the ground | `book.rs`: no_clothes_are_the_color_of_the_ground |

RED: snow one step up had 7446 pure white pixels, winter heights 1 and 2 looked the same, and the far map was off by more than 8 in most seasons.

Changed tests: ground_is_much_softer_than_the_old_dither asks for twice as soft, not three times, for the pattern is there to be seen (6.1 against 15.6). shadows_shrink_with_the_tree compares with the same ground without a tree, not with one texel of it.

Baking a chunk: 16.0 ms (15.0 before). Drawing only: the world hash and the save format stay.
