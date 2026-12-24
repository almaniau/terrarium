# Gatherings (Sprigs S4)

Plan: `.claude/plans/sprigs-rework.plan.md`, "S4 in detail" and "S4 as built".

## Journey

Friends have picnics, sit by the fire, and hold markets on their own, for nothing. When I want to treat the town, I pay for a feast, a puppet show, or fireworks, and see where it will be before I pay.

## RED and GREEN

| RED | GREEN |
|---|---|
| bdc370b: did not compile, 66 errors (no `gather` module) | cd885ce: 411 sim tests |
| 7b302b1: app did not compile (no `Spot::Gather`, `laid`, `STALLS`) | e07720d: 559 app and 413 sim tests |

Two sim tests were added after real-town pictures showed a house in front of the stage and a market of sellers: "an event is held on an open lawn" and "a market has more buyers than sellers". Both failed first (7 tiles in the way), then passed; they went in with e07720d.

Tests changed on purpose: the shop has 14 things that are always for sale, not 11; a thing may be 3 tiles wide; the jobs-and-food test runs without gatherings, since a picnic eats from the store too.

## What is guaranteed

| # | Guarantee | Test |
|---|---|---|
| 1 | Picnics, campfires, and markets start by themselves and cost nothing; no picnic in winter or with an empty store | sim `tests/gather.rs` |
| 2 | A paid event is held that evening, everybody fit comes, one at a time; calling it off pays back; time away does not use it up | sim `tests/gather.rs` |
| 3 | Whoever came has closer friends and is in good spirits; an ordered home is up in under 80% of the time | sim `tests/gather.rs` |
| 4 | A v16 save opens as it was | sim `tests/gather.rs` |
| 5 | People sit at the table, on logs, and on blankets, and face what is going on | app `render/gather.rs` |
| 6 | The shelf offers three events, shows them in the town before they are paid, and says Tonight or Tomorrow after | app `shelf.rs` |
| 7 | Stalls are in the shop with their own pictures | app `art/decor.rs`, `shop.rs` |

## Measured

12 new towns, 18 short days, a paid event every third day (each row a mean):

| | Friendship per person (spread) | In good spirits | Lost | Food in store |
|---|---|---|---|---|
| No gatherings | 48.3 (4.8) | 0% | 0 | 58.2 |
| Free ones only | 54.9 (6.1) | 44% | 0 | 55.8 |
| and feasts | 64.0 (4.4) | 76% | 0 | 58.1 |
| and puppet shows | 90.3 (5.7) | 76% | 0 | 58.4 |
| and fireworks | 65.6 (5.9) | 93% | 0 | 56.3 |

- An ordered home on the real clock, 8 towns: about 9 minutes, and 6 in good spirits.
- A copy of the user's save, 3 real days: market 6 of 6 came, feast 13 of 13, fireworks 14 of 14, no need under 58, saves and opens the same. Left alone it had no gathering in 3 days; with a campfire every evening, 6 of 6 came both times.
- Starting a gathering takes at most 10 ms on that save.
- Bench: mean 2.7 and 2.9 ms a tick against 2.3 and 3.2 for main, taking turns, on a busy computer; both miss the 2 ms target. World hash unchanged, 0xB139C6F3EB89BA9F.

Not tested: the drawing in the running game, which needs a window. Pictures of real towns: `held-1` to `held-6`, `offer-1` to `offer-4`.
