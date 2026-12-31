# Homes that grow in steps, on their own ground

Source: `.claude/plans/home-steps.plan.md`. The user, 2026-12-30: "Build it", and "make sure there isnt any weird collisions like the bench in the screen shot".

## The collision
Measured on 302a736: the bench is painted inside its two tiles (2 texels to spare on each side), but House, Two floors, and Manor reached 11 texels past theirs on each side, 15 with the log pile. Everything else for sale stays within 2 texels low down. So the homes were repainted, not the bench: walls 28 texels wide, an eave of 34, on two tiles of 32.

## RED, then GREEN
| RED | GREEN |
|---|---|
| 6f1b6a6: `tests/steps.rs` does not build (no `fine`, `next_step`, `save_for`, `Upgrade::Walls`) | d360710: 11 pass |
| The app tests for buttons and looks did not build either (no `Button::Grow`); that state was not committed on its own | d360710: 802 and 2 pass, 5 ignored |

## What is guaranteed
| # | Guarantee | Test |
|---|---|---|
| 1 | No home in any step, wall, shape, or season reaches more than its outline over its two tiles; no home is over 70 texels high | `homes.rs: homes_keep_to_the_two_tiles_they_stand_on` |
| 2 | Nothing in the shop but a tree reaches more than 2 texels over its tiles low down | `decor.rs: things_keep_to_the_tiles_they_stand_on` |
| 3 | Bigger, then two floors (1,200), then a manor (3,000), one at a time | `steps.rs: the_steps_come_one_after_another` |
| 4 | Paid bit by bit, never more than it costs; a refusal takes nothing | `a_step_is_saved_up_for_bit_by_bit`, `a_refusal_takes_nothing` |
| 5 | It takes a day, and people go on living there; no more beds | `it_takes_a_day_and_people_go_on_living_there` |
| 6 | Undo pays back what was saved up until building starts | `undo_gives_the_sprigs_back_until_it_is_being_built` |
| 7 | Walls with two floors, roof and door shapes with a manor | `walls_come_with_two_floors_and_shapes_with_a_manor` |
| 8 | Those who live there are in good spirits when it is built, and again and again, more so in a manor | `a_better_home_is_worth_living_in` |
| 9 | Saves: goes on the same after loading; a v26 town is the same town; what makes no sense is let go | `steps_survive_a_save_and_go_on_the_same`, `a_v26_save_keeps_everything`, `what_a_save_says_of_no_home_is_let_go` |
| 10 | A click puts up to 250 Sprigs in, never more than there are, and the price goes down | `tend.rs: the_next_step_is_paid_for_click_by_click`, `a_click_takes_no_more_than_there_is` |
| 11 | All choices fit in six window sizes, none over another, each with a name | `the_paint_has_walls_with_two_floors_and_shapes_with_a_manor`, `names_and_prices_stay_on_the_screen_and_off_what_they_name` |
| 12 | Every window lights up, with scaffolding too, and every look is told from the others | `every_window_of_a_home_lights_up`, `every_step_wall_and_shape_is_told_from_the_others` |

## Chosen while building
- The step to House stays as it is today: at once, for 180.
- "Wishes for less" from the plan is left out: granting wishes is how the player makes friends.

## Not covered
- Not clicked in the running game. Pictures of a real town played through all steps: `TERRARIUM_ART=steps`.
- A tall home still hides part of what stands right behind it.
