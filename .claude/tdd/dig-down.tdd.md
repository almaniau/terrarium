# Digging goes down, building up is free, and softer sounds

**Asked for:** "this is a raised platform. it should be able to be dug, but i cant because the dig is water", "make it more clear whether something is going up or down", "Why do I need earth to level?", and "annoying squeaking and weird sounds that dont suit the cozy vibe, think of animal crossing sfx".

| Guarantee | Test |
|---|---|
| Dig takes a platform down a step, its middle too, and makes no pond of it | `level.rs`: digging_takes_a_platform_down_and_not_into_a_pond |
| Wide flat land still becomes a pond; an edge goes down | digging_goes_down_at_an_edge_and_makes_ponds_on_wide_flat_land |
| A drag stays with what it began, and Dig never raises anything | `shelf.rs`: dig_takes_raised_ground_down_and_a_drag_stays_with_what_it_began |
| Raising and filling in take no earth | `level.rs`: raising_takes_no_earth_and_what_goes_back_up_is_as_it_was; `water.rs`: what_is_filled_in_is_as_it_was_before |
| Digging leaves no heaps; those of older towns stay and can be cleared | `water.rs`: digging_leaves_no_earth_lying_about, a_heap_is_carted_off_bit_by_bit_when_asked |
| Up and down differ by shape and by shade | `land.rs`: up_and_down_are_told_apart_by_shape_and_by_shade |
| A way up is stairs | `paint.rs`: ramps_are_stairs_through_the_ledge |
| The cart no longer wipes the marks under it (found on the way) | `level.rs`: marks_under_the_cart_wait_until_it_is_gone |
| No sound lets through more than 3 kHz, where squeaks begin | `hand.rs`: grains_are_playable |
| Birds are heard by day, where there are some | `around.rs`: birds_are_heard_by_day_and_where_there_are_some |

GREEN: 589 sim tests and 702 app tests. Tests that asked for earth, heaps from digging, and crickets were changed or removed with what they were about.

The save format stays v24.
