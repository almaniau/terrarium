# Villagers shape the land, step L1

## Journey

I take the axe from the shelf and drag over the trees I want gone. They get a ribbon. Whoever has time to spare goes and fells them, and the ground stays clear. The same with rocks, and with a row of saplings that grows up in a week.

## What changed

- On the shelf, next to Build: Land, with Fell, Clear, and Plant. No prices. A drag marks, a drag that starts on a mark takes marks away. Dragging a row of trees leaves a tile between them; a click fills a gap.
- Grown-ups who would only wander see to the nearest mark: by day, fed, rested, with empty hands, a third of the town at most, and nobody while food is short.
- What was cleared on request stays clear. What was planted is a sapling, a young tree on day 3, and grown on day 7. The town does not fell it for itself, and it does not spread.
- Marks reach 48 tiles from the fire; 300 at most.
- The shop's tool that planted trees at a click is gone. A sapling planted near home now grants the wish for a tree.
- Save v22. A v21 save opens as it was, with nothing marked.

## RED and GREEN

| Part | RED | GREEN |
|---|---|---|
| Marks, the work, the ground, the save | 4fa586a: does not compile, nothing can be marked | 62e29d0 |
| The shelf, the marks on the map, the pictures | written with their tests | 62e29d0 |

Three of the first tests failed once it compiled, and two of them were real faults:

- Somebody could be shut in: each new tree was looked at alone, not together with the ones already marked. Now every mark is weighed with all the others.
- A sapling was lost when somebody happened to stand in the way at that moment. Now it waits and is tried again.
- The third was the test: it wanted rocks in a town that has none.

## What is guaranteed

| # | Guarantee | Test (sim `tests/land.rs` unless named) |
|---|---|---|
| 1 | Only what is there, seen, and in reach can be marked, once, for free | `trees_are_felled...`, `nothing_is_marked_out_of_sight...`, `there_is_an_end...`, `marking_costs_nothing...` |
| 2 | Wood and stone go to the store | `what_is_marked_is_felled...`, `a_rock_is_cleared...` |
| 3 | Cleared ground stays clear | `cleared_ground_stays_clear`, `undergrowth_goes...` |
| 4 | A planted tree grows up in a week and is left alone until told | `what_is_planted_grows_up...`, `the_town_leaves_planted_trees...`, `a_planted_tree_does_not_spread` |
| 5 | A third of the town at most, no children, not at night, not when food is short | `never_more_than_a_third...`, `the_marks_wait_while_food_is_short` |
| 6 | Nobody is ever shut in | `nobody_is_ever_shut_in_by_what_is_planted` |
| 7 | It goes on while the game is closed | `it_goes_on_while_the_player_is_away`, `a_catch_up_sees_to_the_marks_too` |
| 8 | The same after a save in the middle of it | `a_save_in_the_middle...` |
| 9 | An old save opens as it was | the v21 fixture |
| 10 | A click marks, another takes it back; a drag misses nothing; whoever points at a crown means its tree | app `shelf.rs` |
| 11 | Each mark is drawn on its own tree, rock, or place | app `render/marks.rs` |

At the end: 538 sim and 628 app tests passed, clippy and fmt clean. The world hash is the one from main (73d3d35) as long as nothing is marked.

## Measured

240 new towns, twelve short days each, starting in December, January, February, or June:

| | Nothing marked | The same, a minute later | A few each day (about 15) | A lot each day (up to 64) |
|---|---|---|---|---|
| People at the end, a town | 9.78 | 9.75 | 9.84 | 9.75 |
| Left | 0 | 0 | 0 | 0 |
| Time with nothing to eat, of 1,000 | 9.3 | 9.0 | 8.4 | 7.3 |
| Done within a day | | | 93% | 63% |
| Wood and stone in store at the end | 40 | 40 | 325 | 1,217 |
| Sprigs earned | 1,845 | 1,843 | 1,990 | 2,354 |

160 more towns, 30 short days each, starting in December, January, February, or June:

| | Nothing marked | The same, a minute later | A lot each day |
|---|---|---|---|
| Left, all towns together | 6 | 6 | 3 |
| Time with nothing to eat, of 1,000 | 25.9 | 27.6 | 19.7 |
| Sprigs earned | 4,329 | 4,339 | 5,242 |

- Selling: with the crate of wood or stone picked whenever the trader brings one, a town earns 2,177 with nothing marked and 2,689 with a lot marked. The cart itself pays about as much either way; what is more comes from the goods brought in.
- Four copies of the user's town at the game's own pace: 20 trees, 6 rocks, and 12 saplings marked. All done the same day (1.4 hours by day, 8 to 11 hours over a night). Everybody and all 10 buildings still there.
- Asking whether a tree can go in takes 4 to 5 ms in the user's town, 16 ms at worst, once for each new tile under the mouse. The slowest tick was 25 to 40 ms (6 without marks), when saplings go in, with the computer busy.
- Bench, 36,000 ticks, in turn: 1,749 and 1,732 a second, main 1,670 and 1,656; same world hash.
- With a lot marked, much of it deep in the woods, a tick costs more: 71 us on average against 20, and 0.7 ms in the slowest of 160 towns. At the game's own pace that is once every 7 seconds.

Not checked: a window with the game in it. Pictures were made from the game's own drawing without one.
