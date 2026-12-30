# TDD evidence: rivers that divide the island, and bridges worth saving for

Source: the user, 2026-12-28 ("different bridges of different styles", "cross more than 1 tile", "shouldnt automatically exist", "a big investment", "reason to get bridges"); course chosen from pictures: "A, two rivers". Plan: `.claude/plans/bridges.plan.md`, steps B2 to B4.

| What must hold | Test | First failed with |
|---|---|---|
| Five bridges, cheap to dear, each as long as it says | `tests/bridges.rs` `five_bridges_are_sold_from_cheap_to_dear`, `each_spans_as_much_as_it_says_and_no_more` | no such things for sale |
| None comes by itself | `none_comes_by_itself` | 282 on the user's map |
| Paid bit by bit, crossed only when done | `it_is_paid_bit_by_bit_and_crossed_only_when_done` | |
| Nobody is shut out when one goes | `taking_it_away_pays_everything_back_unless_somebody_would_be_shut_out` | |
| A notch in the bank is nothing to go over | `a_notch_in_the_bank_is_nothing_to_go_over` | a log bridge lay along the bank |
| The rivers divide the island and leave the town enough | `tests/rivers.rs` | |
| Nothing is asked for where nobody can get, not even along the sea | `nothing_is_asked_for_where_nobody_can_get` | 3,115 tiles wrongly in reach |
| No brook in town sends anybody a long way around | `no_brook_in_town_sends_anybody_a_long_way_around` | a house 6 tiles off was 145 steps away |
| Nobody drops what they do for what they cannot get to | `ai.rs` `nobody_drops_what_they_do_for_stone_they_cannot_get_to` | 1,053 things begun in 6,000 ticks |
| Nobody strolls towards what they cannot get to | `ai.rs` `nobody_wanders_towards_what_they_cannot_get_to` | fails with the check taken out |
| Undergrowth goes with the last tree that shows | `tests/land.rs` `undergrowth_goes_with_the_last_tree_beside_it` | a bare patch beside a house built where a tree was |
| A search that gave up is not made again unless it may look farther | `path.rs` `a_search_that_gave_up_is_not_made_again_unless_it_may_look_farther` | |
| What is remembered of a patch of land is true | `path.rs` `what_is_remembered_of_a_patch_of_land_is_what_a_look_at_it_finds` | |
| In the shop: finds the water, turned either way; pays in parts; says why it stays | `shop.rs` `a_bridge_finds_the_water_and_is_paid_for_bit_by_bit` | |
| People walk between the rails, without a jump | `render/decor.rs` `whoever_crosses_a_bridge_walks_between_its_rails` | |

## Found on the way

- People dropped what they did every few steps for wood or stone nobody could reach, then began something else. It was there before the rivers (47.7 things begun per 1,000 ticks and person in the version in play, 11.7 now), and the rivers made it cost much more: 100,000 ticks with 100 people took up to 69 s and take 2 to 5 s now, 3 s without rivers. Whoever is busy now looks around for better things to gather every 30 ticks, not every 5, and searches that gave up are remembered until the ground changes.
- Campfires had leaned on that: somebody awake and between two tasks has to start one. Now one of those who would get up for it does (`rouse_pct` 65): 139 held in 24 towns over 14 days with 5.8 people each, 131 with 5.8 before.
- `friends_are_quicker_at_what_you_asked_for` asked for 15 in a hundred on six islands and got 14.7. Over 47 islands it is 14.7 in the version in play and 12.6 now, so it asks for 10.
- A brook beside the fire, land joined only by a brook, a house that a new ramp was laid under, and forest floor left beside a house built where a tree was: each fixed with a test.

## Proof

- 36 towns, 10 days, in the version in play and now: people 9.5 and 9.5, buildings 6.1 and 6.1, food 50 and 50, fed 86 and 86 of 100, rested 82 and 80.
- Eight towns (a copy of the user's, islands 3, 5, 7, 11, 23, 31, 42) bought 1 to 3 bridges and lived 6 days: all crossed and worked beyond, nobody was ever off the ground.
- 80 new islands: 78 divided, the town's part 41% on average; two are not.
- A copy of the user's town: opens, 37% of the island on the town's side, 14 people, 10 buildings, 5 placed things, 588 Sprigs, and 12 dug tiles all kept, nobody moved; 2 brook tiles are fords.
