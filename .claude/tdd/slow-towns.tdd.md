# No town runs a hundred times slower than the rest

Branch `claude/silly-vaughan-6fcb1d`, base `main` (0d18945). Found on 2026-12-25 while measuring field notes: seed 152 is slow from its first hour, seed 171 from about tick 261,000.

## Cause

Somebody wants to get to a fixed place (the fire, a store, a home, a building site) that nobody can reach. The path search itself fails at once, as walk components are labeled. After it, `Pathfinder::trees_in_the_way` looks over all the land for trees to clear, finds none that help, and forgets that. The same people ask again within a few ticks, and the whole look is repeated: about 1.5 ms each, more than once a tick.

| | Seed 152, first 2,000 ticks | Seed 150, first 5,000 ticks |
|---|---|---|
| Failed requests | 1,363 | 3 |
| Tiles the path searches looked at | 14,474 | 16,668 |
| Time | 2.0 s | 0.09 s |

`relabel` was not it: the ground changed 22 times in those 2,000 ticks.

Why the places cannot be reached:

- **152:** the first tile beside the fire (`camp::doorstep`) is in a pocket one level below the fire. The first house was planned from there, and closed the pocket off. All 8 people want to build it, forever.
- **171:** trees grew on all 8 tiles around the fire. `trees_in_the_way` ends on a tile that is open already, so it never clears the last tree, and nobody can get to the fire.

## Fix

A None from `trees_in_the_way` is remembered per walk component and goal until `passage_rev` moves. Every tile of a component gives the same answer, so results are the same and only the speed changes. `passage_rev` now also moves when a tile that stays blocked changes between a tree that can be cleared and something else, as the answer depends on that too.

This does not free the towns that are stuck: 152 still has no house, and 171 still cannot get to its fire. That would change how those towns live, so it is a decision of its own.

## RED and GREEN

| Part | RED | GREEN |
|---|---|---|
| Nothing is looked for twice while nothing changed | 200 looks for 200 questions over the same land | `path.rs`: `trees_to_clear_are_looked_for_again_only_once_something_changed` |
| A town with a site behind a moat | 4,698 looks for 4,698 tries, the ground changed 7 times | `ai.rs`: `a_site_nobody_can_get_to_does_not_slow_the_town_down` |

## Measured

| | Before | After |
|---|---|---|
| Seed 152, 12,000 ticks | 24.9 s | 0.6 s |
| Seed 171, 268,000 ticks | 47.0 s | 5.6 s |
| 8 ordinary towns, 100,000 ticks each, 4 runs | 11.8 to 12.0 s | 11.8 to 12.3 s |

495 sim and 605 app tests passed, clippy and fmt clean.

Same `SimState::hash` before and after wherever both could be compared: 179 towns (seeds 0 to 179 but 152), every 20,000 ticks to 300,000 (171 to 260,000); 152 every 500 ticks to 12,000; 171 every 1,000 to 268,000.
