# Needs (Sprigs S5)

Plan: `.claude/plans/sprigs-rework.plan.md`, "Needs", "S5 look", and "S5 as built".

## Journey

Now and then the town could do with something: a warm home, water, a whole roof, a bed, or company. I see it in the town and as a small picture on the sign. I can buy what helps, or leave it, and it passes. If I would rather not have this, I switch it off in the tray.

## RED and GREEN

| Part | RED | GREEN |
|---|---|---|
| Sim | 2f3c121: did not compile (no `troubles` module) | e32075d: 483 sim tests |
| App | ce346ee: did not compile, 64 errors (nothing draws them) | f315e20: 605 app tests |
| A storehouse is worth its price | b073662: one more kept 0 to 6 more food, which is luck | 2c98dc0: 484 sim and 605 app tests |
| Food is never gathered more slowly | 18eaeee: 25 ticks for one thing, not 20 | 8b229b2: 485 sim tests |
| Sleep is left alone | ca52c37: 280 rest a tick, not 400 | 5299a15: 484 sim tests (one about longer sleep went) |

The last three came from measuring. In 8b229b2 two tests that compare whole towns were changed too: they now count who left for want of food in the store. Somebody who cannot get to a full store leaves with or without needs. The test for "each need comes up" got a town without a well, as its old towns no longer had a dry field.

At the end: 484 sim and 605 app tests passed, clippy and fmt clean.

## What is guaranteed

All in sim `tests/troubles.rs` unless named.

| # | Guarantee | Test |
|---|---|---|
| 1 | Homes without a fireplace are cold in winter only, on both halves of the globe | `a_home_without_a_fire_is_cold_in_winter_and_only_then` |
| 2 | Each need has a cure that ends it: fireplace, well, Mend roof, a bed, a gathering | five tests, one each |
| 3 | It rains the night before a roof leaks and at no other time | `it_rains_the_night_before_a_roof_leaks_and_at_no_other_time` |
| 4 | One at a time, and each passes by itself | `one_at_a_time_and_each_passes_by_itself` |
| 5 | No building is lost, and no more people leave for want of food than without needs | `needs_never_harm_anybody_or_anything` |
| 6 | A town that never spends is as fed and as rested, within 5 in 100 | `a_town_that_never_spends_stays_content` |
| 7 | Food is never gathered more slowly, nobody sleeps worse, and with little in the store nobody is slowed | `a_need_never_slows_the_gathering_of_food_or_sleep`, `with_little_in_the_store_a_need_slows_nobody` |
| 8 | None begins while time is away; one that is on passes then too | `nothing_begins_while_you_are_away`, `a_need_passes_while_you_are_away` |
| 9 | They can be switched off and on; a save keeps them; a v19 save opens as it was | last three tests |
| 10 | A storehouse keeps at least 12 more food | sim `tests/build.rs` |
| 11 | The sign, the home, the field, and the person show it, each with a name | app `hud.rs`, `render/needs.rs`, `tend.rs` |
| 12 | The tray switch changes only its own line in `settings.ron` | app `settings.rs` |

## Measured

**Does a need cost anybody their home?** Hundreds of towns begun in winter, the time a store runs empty, 20 short days. "Without" was run twice, the second begun a minute later, to show what luck does.

| | Left hungry: without, without, with | Store empty, with against without |
|---|---|---|
| 240 towns, as first fixed (8b229b2) | 51, 51, 56 | 6% longer (p = 0.01) |
| The same, slower work taken out | 51, 51, 56 | 6% longer (p = 0.003) |
| The same, worse sleep taken out | 51, 51, 50 | no difference (p = 0.66) |
| 237 new towns, final code | 44, 42, 44 | no difference (p = 0.60) |

- So worse sleep was the cause, not slower work. The plan had people in cold homes sleep longer; that is gone.
- 3 of the last 240 towns are missing: the program was stopped from outside before they were done.
- Towns with needs had 1% fewer people at the end (p = 0.045 in the new towns). Nobody left for it; no child is born while somebody has no bed, which is meant.
- Before the fixes, 287 towns begun all year, 30 days: 57 and 64 left without needs, 74 with.
- **Towns lose people without needs too**, mostly somebody who cannot get to a full store. That was so before this step, and it is not changed here.

**A copy of the user's save**, 13 people, on the final code: opens in 0.1 s and saves the same. 60 short days in each season: nobody hungry, nobody left, all 10 buildings kept, with needs and without. In winter a cold home about every 6 days (only the three without a fireplace), and otherwise a leak or low spirits about every 2 weeks. Its fields never dry out: both farms have a well.

**Prices.** 24 towns, 7 days, with the thing against without (two standard errors). No price was changed.

| Bought | What it did |
|---|---|
| Home, bigger home | 2 beds |
| Bigger home and 2 invited | 2 people, 25 (4) Sprigs a day, but friendship 6 and spirits 5 lower |
| Farm, well | 2.2 (0.5) and 1.1 (0.7) more harvest Sprigs a day |
| Storehouse | 28 (2) more food; 0.5 before the change |
| Garden, 4 gardens | 2.7 (2.7) and 6 (2) more food |
| Flowers | 1.6 (0.3) friendship |
| Feast, puppets, fireworks | spirits 17, 17, and 31 higher; puppets also 8 (2) friendship |
| Stall | 6 (5) Sprigs a day, spirits 7 (3) higher |
| Lamp, bench | spirits 2.5 (2.5) and 5 (2) higher |
| Oak | nothing here; its visitor is in `visitors.tdd.md` |
| Fireplace, well, Mend roof, feast, when needed | the need is over 65, 66, 67, and 100% sooner |

These were run before sleep was left alone, so what a fireplace and Mend roof do for a need is their part in work only. Moving a building and the land tools have no number to compare.

**Speed.** Bench, 36,000 ticks: passes, 1.07 ms a tick on average (1.15 in an earlier run). The world hash is new (0xE907C588696585A6), because of the needs.

Not tested: the drawing in the running game, which needs a window. Pictures of real towns: `town-1` to `town-9`.
