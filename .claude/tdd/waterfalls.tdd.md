# Water that falls, bolder ledges, and Water, Raise, and Lower as tools

**Asked for:** "just make it so that water can go down, like a mini waterfall", "Make the ledges more obvious, and make the water work like animal crossing water and terraforming".

| Guarantee | Test |
|---|---|
| Water is dug over a ledge, and each part keeps its height | `level.rs`: water_runs_over_a_ledge_and_each_part_keeps_its_height |
| The ground beside water goes up or down, and the water stays | same |
| Water may replace stairs; others come, and nobody is shut in | water_may_take_the_place_of_stairs_and_others_come |
| No bridge along water at two heights, and none where stairs do | no_bridge_crosses_water_at_two_heights; `water.rs`: a_bridge_comes_only_where_the_way_around_is_long |
| Filled water leaves no lump | `water.rs`: shallow_water_the_world_came_with_is_filled_and_the_deep_sea_never |
| Water ending at an edge falls, on water or dry ground, with a pool | `kit.rs`: water_falls_wherever_it_ends_at_an_edge |
| Dug water has clean edges and round corners | dug_water_has_clean_edges_and_round_corners |
| A ledge has a line along every side, a hollow too | a_ledge_is_closed_off_by_a_dark_line_on_every_side, a_hollow_has_its_sides_all_the_way_down |
| Foam runs down and stays in the fall | `falls.rs`: foam_runs_down_and_stays_in_the_fall |
| Water makes water of land and land of water, and a drag stays with it | `shelf.rs`: water_makes_land_of_water_and_a_drag_stays_with_what_it_began |
| Raise and Lower go one step from where they begin, only their way | raise_and_lower_go_a_step_from_where_they_begin_and_only_their_way |
| No higher or lower than the land goes | the_land_goes_no_higher_and_no_lower_than_it_goes |

RED: the first two sim tests failed with Wild and Ground refusals; the dark line and the pool failed on the first drawing (gaps from the wobble, tufts in the pool).

The save format stays v24.
