# The trader's cart (earning E2)

Plan: `.claude/plans/earning.plan.md`, "E2 look" and "E2 as built".

## Journey

Every other day a trader stops by the fire. I click the cart, pick one of three crates, and watch the town fill it. When the cart leaves it pays. If I pick nothing, nothing is lost.

## RED and GREEN

| RED | GREEN |
|---|---|
| 010a4dc: sim did not compile, 38 errors (no `trade` module) | 0ace040: 428 sim tests |

The app part had no RED run of its own: its tests were written before the code but first compiled with it. After it: 577 app and 432 sim tests passed, clippy and fmt clean.

These sim tests were added for faults that measuring and pictures of real towns showed. The first two failed before the fix; the rest were written with it:

- The trader finds the fire from another level too (seed 8 stayed by the cart).
- No crate pays best every time (did not compile: no `swing`; stone had paid best).
- Nothing is set down where the cart stands, and it finds another way out.
- People walk around the cart and not through it.

One test was replaced: "a town that picks nothing goes on as if no cart came" compared every villager. People walk around the cart now, so it checks that nothing is loaded or paid instead, and the towns are compared below.

## What is guaranteed

| # | Guarantee | Test |
|---|---|---|
| 1 | It comes every other morning, rolls over open level ground without jumps, and leaves the next evening | sim `tests/trade.rs` |
| 2 | Up to three crates that differ, in fives; one can be put back until something is in it | sim `tests/trade.rs` |
| 3 | Wood comes from trees, stone from rocks, food from the store but never the last of it; children do not haul | sim `tests/trade.rs` |
| 4 | It pays when it leaves, in part for part of a crate; the ledger and the chronicle have it | sim `tests/trade.rs`, app `story.rs` |
| 5 | Time away pays for what was loaded; a visit goes on after a save; a v17 save opens as it was | sim `tests/trade.rs` |
| 6 | The crates can be reached in every window, and what the mouse is on has a name | app `cart.rs` |
| 7 | The picked crate fills up on the cart, the lantern is at its back, and the trader faces the fire | app `render/cart.rs` |

## Measured

24 new towns, 16 short days:

| | Buildings | People | Fed | Trees nearby | Paid a day |
|---|---|---|---|---|---|
| No cart ever comes | 6.7 | 10.4 | 83.2 | 5841 | 0 |
| A cart, nothing picked | 6.7 | 10.5 | 82.9 | 5844 | 0 |
| Wood every time | 6.4 | 10.1 | 83.2 | 5707 | 29 |

- 12 new towns, 12 short days: wood and stone were filled in time on every visit that offered them, food on 93%. Two of the 12 have no stone nearby and are never asked for any.
- 40 short days of stone every time used about 400 of the thousands nearby (one town: 785 to 412).
- 24 grown towns: a stop was found in 23. The other one starves with or without a cart.
- A copy of the user's save, 13 people, 3 real days: 20 food for 120, 50 wood for 105, or 25 stone for 75. Each was full 10 to 20 minutes after it was picked. No need fell under 51, against 58 with nothing picked. It saves and opens the same.
- The tick it comes on takes at most 9 ms on that save.
- Bench: mean 1.5 and 1.3 ms a tick against 1.9 and 1.3 for main, taking turns, measured before people walked around the cart. World hash the same as main.

Not tested: the drawing in the running game, which needs a window. Pictures of real towns: `cart-6` to `cart-10`.
