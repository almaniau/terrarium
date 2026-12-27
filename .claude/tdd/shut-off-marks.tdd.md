# Every place marked for a tree gets one

Branch `claude/busy-wilson-d29acb`, base `main` (82de71c).

## Journey

I mark a few places for trees close to the fire, and all of them are planted. None stays marked for good.

## Cause

Looked at in all five towns that never finished on main (seeds 10, 14, 31, 40, and 66): the same in each. The last one or two places lay in a small pocket that the saplings before them had closed off. No villager outside could get there, so nobody ever went.

A tree may close off a pocket of up to 24 tiles (`pocket` in `data/catalog.ron`), as long as nobody is in it and nothing in it is used. That somebody still had work to do in there was not looked at. Food, needs, and failed ways had no part in it.

## What changed

`land.rs`, `shuts_off_work`: a sapling that is ready waits while a tree there would keep a grown-up from something marked that still needs work and that they can get to now. It goes in once that work is done or the mark is taken away.

- Any kind of mark counts, not only planting.
- Waiting does not use up the tries a sapling has when somebody stands in the way.
- It cannot lock up: waiting only holds back the tree, never the work on another mark.
- What nobody could get to anyway holds nothing up.
- The rules on shutting people in and on room for the town are as they were. So is the save format.

## RED and GREEN

RED: c5e34dd.

| Guarantee | Test | RED |
|---|---|---|
| The five towns finish, with a tree on every place | `tests/land.rs`: `no_place_for_a_tree_is_shut_off_by_the_trees_before_it` | town 10: one mark left |
| A sapling waits, and longer than its tries, then both go in | `land.rs`: `a_sapling_waits_while_it_would_shut_off_what_is_still_to_be_done` | planted at once |
| It stops waiting when the other mark is taken away | `land.rs`: `a_sapling_stops_waiting_when_the_other_mark_is_taken_away` | planted at once |
| It waits for nothing nobody could get to (passed before too) | `land.rs`: `a_sapling_waits_for_nothing_nobody_could_get_to_anyway` | |

551 sim and 643 app tests passed in release, clippy with `-D warnings` and fmt clean.

## Measured

Begun 2026-05-02 08:00, north, fast clock, one day in, food 400, no needs or gatherings, `wood_reserve` 1000, the nearest places marked.

| | Before | After |
|---|---|---|
| Seeds 1 to 100, 6 marks, 12 days: towns not done | 5 | 0 |
| Trees planted, of 600 | 592 | 598 |
| Seeds 101 to 200, 6 marks, 6 days: towns not done | 7 | 1 (152) |
| Seeds 1 to 100, 20 marks, 6 days: towns not done | 28 | 0 |
| Trees planted, of 2,000 | 1,940 | 1,985 |
| 40 towns, 20 marks, 2 days: slowest tick, 2 runs | 53 and 54 ms | 59 and 59 ms |

With nothing marked, 60 towns (seeds 0 to 59, 60,000 ticks, looked at three times each) have the same hashes as main.

## Not covered

- Town 152 plants nothing: it is stuck from the day it begins. That is freed on `claude/silly-vaughan-6fcb1d`.
- 2 of 600 marks (15 of 2,000) are still given up, 2 (18) before. Why was not looked into.
- A mark that is already shut off in a save stays. So does one the player puts in a pocket that is closed already, and one shut off by a building. Water let into a pond follows the same pocket rule, so it may do so too (not tried).
- Nothing was looked at in the running game.
