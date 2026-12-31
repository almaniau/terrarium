# The wallpaper is heard at the desktop, and every building moves

Source: the user, 2026-12-29: sounds play "if i go to the wallpaper but not when im focused on another screen", and "move basically any building so i can customize, make it like animal crossing housing". No plan file.

## What was so before
- The wallpaper was silent unless a tray switch was on, and then it played over every window.
- On a copy of the user's town all 10 buildings could be moved already, but only with the building shelf out, for 40 Sprigs each time, once finished, and at most 22 tiles from the fire.

## RED, then GREEN
| Part | RED | GREEN |
|---|---|---|
| Sound | app tests do not build: no `InFront`, `at_desktop`, `Ears::at_desktop` | 771 app tests pass |
| Moving | 4 of 20 in `tests/build.rs` fail (NotFinished, NotEnoughSprigs, nothing past 22) and the app does not build | 20 of 20, 772 app tests |
| Soil under old barns | `an_old_barn_leaves_no_field_behind_where_it_stood`: Farmland, not Grass | 21 of 21 |

## What is guaranteed
| # | Guarantee | Test |
|---|---|---|
| 1 | Any window in front, on any screen and of any size, silences the wallpaper; the desktop in front opens it | `desktop.rs: somebody_is_at_the_desktop_once_it_is_in_front` |
| 2 | The taskbar counts only with no window open, or if the desktop was in front before | `the_taskbar_counts_only_with_nothing_else_open` |
| 3 | On by default, also in older settings; a switch turned off from now on stays off | `settings.rs: the_wallpaper_has_sound_until_it_is_switched_off` |
| 4 | Moving takes no Sprigs, as often as one likes | `build.rs: moving_is_free_and_as_often_as_one_likes` |
| 5 | A site moves with all that was brought and done | `a_building_moves_while_it_is_still_being_built` |
| 6 | Up to 32 tiles from the fire, as far as the town grows by itself; people still live there | `a_building_goes_as_far_as_the_town_can_grow` |
| 7 | Each building has a Move button; a home keeps its others | `tend.rs: every_building_can_be_moved_and_only_a_finished_home_is_tended` |
| 8 | Moving works without the shelf, and Esc puts the building back | `shelf.rs: a_house_is_moved_without_the_buildings_out` |

## On a copy of the user's town
- All 10 buildings moved to 26 to 32 tiles out: same people in the same homes, everybody sleeps at their own door, and over two days the lowest needs, the food, and the share of time walked are as without moving.
- Pictures: `TERRARIUM_ART=move`.

## Not covered
- The fire does not move: the town and the map are laid out from it.
- Not seen or heard in the running game. The windows open on this computer were listed once and all were real ones.
- Trees, rocks, hills, water, and other buildings still refuse a building.
