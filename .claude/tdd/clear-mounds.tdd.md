# Clearing heaps of earth, and fewer birds

**Asked for:** "How do i clear the dirt mounds", "Yes add a way to clear them", and "There is too many birds everywhere, its crowding the screen".

| Guarantee | Test |
|---|---|
| Clear works on a heap, which shrinks bit by bit; the other heaps stay, and nobody gets stone for it | `water.rs`: a_heap_is_carted_off_bit_by_bit_when_asked |
| Earth that marks need is kept, and earth that is to go is not promised to marks | earth_that_is_spoken_for_is_not_carted_off_and_the_other_way_around |
| A heap past where one may dig can go | a_heap_past_where_one_may_dig_can_go_too |
| New earth does not go on a heap that is to go | new_earth_does_not_go_on_a_heap_that_is_to_go |
| It goes on while the player is away, and the same after a reload | heaps_are_carted_off_while_the_player_is_away_and_after_a_reload |
| Pointing at any side of a wide heap means the heap | `shelf.rs`: clear_takes_a_heap_of_earth_wherever_one_points_at_it |
| A few birds on the screen, never a crowd | `critters.rs`: birds_never_crowd_the_screen |

RED: the six tests for heaps failed, and the one for birds (32 on average at 12 px a tile). GREEN: 588 sim tests and 673 app tests; clippy and fmt clean.

Changed older tests: `birds_are_thickest_around_town` asked for at least 6 birds in town on one day, and now for 1 to 6 on average over 40 days. In `nobody_jumps_or_blinks_out` the walker goes around a bird, not the fire.

The save format stays v24. `Action::CartOff` is appended.
