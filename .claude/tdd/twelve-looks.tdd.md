# A year in twelve looks (S2 of stand-out.plan.md)

**Asked for:** "make the game's enviornment stand out", "Yes, draw them" (pictures), and "Build it".

Everything that grows and lies on the ground is drawn for the day (`art/year.rs`, `Look::today`), not for the season. The sim keeps its four seasons.

| Guarantee | Test |
|---|---|
| The look agrees with the sim's seasons, north and south | `year.rs`: the_look_keeps_the_seasons_of_the_sim_in_both_halves_of_the_world |
| Every month looks unlike the next, and no color jumps overnight | every_month_has_a_look_of_its_own, grass_and_leaves_drift_and_never_jump_overnight |
| Crowns fill and thin leaf by leaf | a_crown_thins_out_leaf_by_leaf |
| Snow dusts, settles, and thaws; blossom lasts about ten days | snow_dusts_the_ground_settles_and_thaws, blossom_lasts_about_ten_days |
| Mushrooms, flowers, and turning leaves have their weeks | mushrooms_have_their_weeks_and_flowers_their_months, leaves_turn_from_green_to_gold_to_red_brown_and_fall |
| Never more than a quarter of the land changes in a day | `paint.rs`: the_land_changes_a_little_every_day_and_never_all_at_once |
| No seams under petals, leaves, and half-melted snow | chunks_join_without_a_seam_under_petals_leaves_and_half_melted_snow |
| Lights only on grown firs near town, December 10 to January 5 | only_grown_firs_near_town_have_lights_and_only_around_the_new_year |
| Petals fall only from trees in blossom, never from pines | `clutter.rs`: petals_drift_from_trees_in_blossom_and_only_while_they_blossom |
| The far map has the colors close up, also half thawed | the_map_has_the_colors_of_the_land_close_up |
| No clothes, and no far-off dot, is the color of any day's ground | `book.rs`, `entities.rs` |

RED: with the four fixed looks of before, 7 of the 9 tests in `year.rs` fail. While building: the far map in February was 10 too light, saplings in early spring had pale outlines, and the eighth far-off dot was nearly the color of snow (now rose pink).

Speed (test build, against the version before): a chunk takes about 1 ms more most of the year, and 5 to 8 ms more in the thaw and the first snow; the far map 4 to 9 ms, once a day (4 before); trees 1 to 2 ms, once a day. Drawing only: the world hash and the save format stay.
