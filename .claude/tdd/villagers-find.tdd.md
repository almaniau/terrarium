# TDD evidence: villagers find things (E1 of earning.plan.md)

Source: `.claude/plans/earning.plan.md`, step E1, approved 2026-12-23. The user: "it doesnt feel good to just collect things for springs because im not an actual player character".

## Journey

I watch the town, and whoever has nothing to do picks up what lies about and carries it home, which pays. I never have to click, dig, plant, or claim anything.

## RED and GREEN

| RED | GREEN |
|---|---|
| 411bf3b: did not compile, 21 errors (no `Loot`, `held`, `Fetch`, `Dig`) | 6761bcf: 391 sim tests passed |

The app part had no RED run of its own: its tests were changed together with the code. After it: 541 app and 391 sim tests passed, clippy and fmt clean.

Tests changed on purpose: three pinned hashes (the finds block has a new shape, and villagers now go for things); two payday tests run with nothing to find; the 60-day income band went from 90 to 130 up to 130 to 180. Tests of the daily card, the gift, clicking, digging, and planting went with those.

## What is guaranteed

| # | Guarantee | Test |
|---|---|---|
| 1 | Finds turn up through the day; an idle villager fetches one, it pays once it is home, and nothing pays twice | sim `tests/finds.rs` |
| 2 | Grown-ups dig up treasure; children never dig | sim `tests/finds.rs` |
| 3 | A v15 save opens as v16, and its plantings are paid out | sim `tests/finds.rs` |
| 4 | What is carried is in their hands, not over the face | app `render/finds.rs` |
| 5 | A click never takes a find | app `main.rs` |
| 6 | The ledger lists the gift and plantings only where an old day has them | app `story.rs` |

## Measured

| What | Without looking | With |
|---|---|---|
| 24 new towns, 10 short days: finds a day | 0 | 35.5 (plan: 25 to 45) |
| the same: all income a day | 109 | 142 |
| the same: food, rest, shelter, company (0 to 100) | 83.5, 81.4, 95.0, 80.3 | 83.3, 81.2, 95.0, 80.2 |
| 8 new towns, 2 real days: finds a day | 0 | 44.6, from 24 to 92 |
| 60 short days, 2 towns: all income a day | not measured | 153 and 150 |

- One of the 24 towns (seed 19) found nothing: its people starve with or without this change. That is only on the short test days: on the real clock nobody starved in any of 24 towns after 2 days.
- A copy of the user's save ran 3 real days: finds paid 10, 92, and 50, no need fell under 66, and it saved and opened again the same.
- Speed: mean 1.7 and 1.9 ms a tick against 2.5 and 2.1 for main, alternating, with the game and other programs open. Bench hash 0x32EA7BFDC0B78EDF became 0xB139C6F3EB89BA9F.

Not tested: the drawing in the running game (it needs a window). Pictures: `finding`, `treasure`.
