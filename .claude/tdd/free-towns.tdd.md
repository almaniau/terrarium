# Every town gets its houses built

Branch `claude/silly-vaughan-6fcb1d`, base `main` (a4ec45a). Asked for on 2026-12-26 ("Free the towns"), after `slow-towns.tdd.md` made these towns fast but left them stuck.

## Journey

My town gets a roof over everybody's head and keeps its fire, wherever it was begun.

## Causes and what changed

| Town | Cause | Now |
|---|---|---|
| 147, 84 | Planned from the first side of the fire, a pocket shut in by bushes and ledges, so no site could ever be walked to | `camp::doorstep`: from the side with the most land around it, also when the player placed nothing |
| 152 | Planned from a side down a ledge, where nobody can use the fire. The first house closed that pocket off | `camp::doorstep`: only sides people can use the fire from, if there are any |
| 171 | Trees on all 8 sides of the fire. Clearing a way only ended on a side that was open already | `Pathfinder::look_for_trees`: with no open side to get to, one with a tree on it |
| 19 | No stone within the 48 tiles anybody looks: 8 of the 10 a house takes, forever | `ai::goes_far_for_stone`: up to 160 tiles while a building waits for stone, by day, fed and rested, never children |
| 19 | Deep in the woods, no room for a third house within 14 tiles | `camp::find_free_site`: up to 32 tiles when nothing nearer fits. How far the player may build is the same (22) |

## RED and GREEN

RED: 84cea9e. The room test was added later and seen to fail without its rule (`None`).

| Guarantee | Test | RED |
|---|---|---|
| Four real towns: everybody has a home, and 84 its farm | `tests/villagers.rs`: `every_town_gets_its_houses_built` | 0 buildings and 8 without a home in 19, 147, and 152; 4 buildings in 84 |
| Planned from the side with the most land | `camp.rs`: `a_town_is_planned_from_the_side_of_the_fire_with_the_most_land` | the shut side |
| Farther off when there is no room near | `camp.rs`: `with_no_room_near_the_fire_a_house_goes_farther_off` | no site |
| One tree goes when only trees are around a goal | `path.rs`: `a_goal_with_trees_on_every_side_takes_one_of_them_away` | None |
| A fire grown shut is opened | `ai.rs`: `a_fire_the_woods_grew_shut_around_is_opened_again` | nobody ate |
| Stone from far off | `ai.rs`: `stone_a_house_waits_for_is_fetched_from_far_off` | no house |
| Nobody goes far with no need (passed before too) | `ai.rs`: `nobody_goes_far_for_stone_no_house_waits_for` | |

547 sim and 642 app tests passed, clippy and fmt clean. The save format is the same.

Three older tests now use seed 43 instead of 42 (`tests/land.rs`, `notes.rs`, `trade.rs`). Town 42 grows differently, and they relied on a certain tile being free in it. Over 100 towns, the robin's place could be built on in 97 before and 96 after, the fence went as the test wants in 82 and 82, and planting was never done in 5 and 5.

## Measured

Begun 2026-01-02, north, fast clock; main against this.

| | Before | After |
|---|---|---|
| Seeds 0 to 179, 300,000 ticks: stuck towns | 5 | 0 |
| People without a home at the end | 24 | 0 |
| Buildings, all towns | 1,161 | 1,180 |
| Failed ways | 3,547,214 | 320,192 |
| Fresh seeds 1000 to 1179, 100,000 ticks: stuck towns | 2 (1022, 1097) | 0 |
| 8 ordinary towns, 100,000 ticks, 3 runs | 2.1 to 2.5 s | 2.0 to 2.3 s |

World hashes change in 28 of the first 180 towns and 18 of the fresh 180; the others are exactly as before. Among the 28, most ended up much the same. 138 ended with 9 people instead of 10 and a longer empty store; 39 and 40 changed places.

## Not covered

- A saved town already stuck like 152 stays stuck: its unfinished house stands in the way, and the player cannot move an unfinished one.
- Saplings that go in first can shut other marked tiles off, and those are never planted (5 of 100 towns, before and after). A matter of its own.
- Nothing was looked at in the running game.
