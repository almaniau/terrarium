# Nobody starves within a walk of food

Begun as "winter hunger": people still left towns whose store was empty, mostly in towns begun in winter (`stuck-villagers.tdd.md`, 29 people in 8 of 300 towns). It was not the winter.

## Journey

There are ripe bushes a walk away. My people go and pick them, whatever else grows nearer where nobody can get to it.

## Cause

Whoever goes for food, wood, or stone went for the nearest, and remembered the last 8 they had found no way to. In six of the eight towns 11 to 26 ripe bushes stood nearest on ledges and deep in the woods. Everybody tried those again and again, stood idle most of the day, and starved, with ripe food they could walk to a little farther off (8 to 49 spots within 48 tiles). One of the six was begun in June.

## What changed

- They choose the nearest they can walk to. The map of what can be walked to was there already, for finding ways. The same goes for loading the cart.
- Whoever is shut in, with no way to the fire, still tries for anything: failing at it is what gets them out.

## RED and GREEN

| Part | RED | GREEN |
|---|---|---|
| Food and stone behind an island full of them | 1c31719: "they never went to the bush they can walk to", and the same for stone | 83b572f |
| Six real towns | 1c31719: 7, 5, 6, 2, 2, and 1 people left | 83b572f: nobody |

At the end: 493 sim and 605 app tests passed, clippy and fmt clean.

Two older tests changed. The pinned world hash moved on purpose, as people choose differently. The cart's wood test compared the town with a copy that got no crate, and that copy now builds two houses more and fells as many trees; it now follows each load to the tree or rock it comes from.

## What is guaranteed

| # | Guarantee | Test |
|---|---|---|
| 1 | Food out of reach does not keep them from the food behind it | sim `ai.rs`: `food_nobody_can_walk_to_does_not_keep_them_from_the_food_behind_it` |
| 2 | The same for stone (and wood, by the same choice) | `stone_nobody_can_walk_to_does_not_keep_them_from_the_stone_behind_it` |
| 3 | Six real towns in which it happened: nobody leaves | sim `tests/villagers.rs`: `nobody_leaves_while_there_is_food_they_can_walk_to` |
| 4 | The shut in still get out | the tests of `stuck-villagers.tdd.md` |

## Measured

Main (e8c06f7) against this:

| | Before | After |
|---|---|---|
| 300 towns begun all year, 20 short days: left hungry | 29 people, 8 towns | 1 |
| The same: people at the end, a town | 10.36 | 10.67 |
| 60 towns, a whole winter (90 short days from December 2): left hungry | 32 people, 8 towns | 3 |
| The same: towns that emptied | 3 | 0 |
| The same: people at the end, a town | 9.77 | 11.80 |
| 24 towns at the real clock, 20 days from December 2: left hungry | 1 | 0 |

- Nobody starved half a day beside a full store, before or after.
- A copy of the user's save (14 people), 60 short days in each season: nobody hungry, nobody left, all 10 buildings kept.
- Bench, 36,000 ticks: passes.
- The save format is the same.

Known limit: in a long winter a town can still pick every bush it can walk to bare, and now and then somebody leaves (3 people in 60 whole winters). Winter food itself is unchanged.
