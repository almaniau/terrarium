# Rain that falls on the world

The user, 2026-12-29: "The rain should be falling on the world, not just my screen, it is hard to look at."

Drops lay on a grid of the screen, so they went along with the view, and splashes showed at places no drop came down on.

RED: the tests below did not build (`rain_on`, `falling` missing). GREEN: 769 app tests, clippy and fmt clean, world hash unchanged.

| What is guaranteed | Test |
|---|---|
| Rain stays with the world when the view moves | `rain_falls_on_the_world_and_not_on_the_screen` |
| A drop lands where its splash is | `a_drop_falls_to_where_it_splashes` |
| As much of it is seen from near as from far, and it fades before the far view | `as_much_rain_is_seen_from_near_as_from_far` |
| None is seen where nobody has been | `no_rain_is_seen_where_nobody_has_been` |
| It costs under 0.2 ms a frame to work out | `rain_is_quickly_drawn_from_any_height` |

Pictures: `TERRARIUM_ART=rain` (`art/rain_sample.rs`). Not checked: the running game.
