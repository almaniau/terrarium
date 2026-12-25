# Visitors (earning E3)

Plan: `.claude/plans/earning.plan.md`, "E3 look" and "E3 as built".

## Journey

I place something new. Before evening somebody from elsewhere walks in, looks at it, leaves a little there, and goes home. Before I buy, I see how many more would come for it. I do nothing else for it.

## RED and GREEN

| Part | RED | GREEN |
|---|---|---|
| Sim | 5193ecb: did not compile, 55 errors (no `visitors` module) | 156583d: 449 sim tests |
| App | 1720b5b: did not compile, 20 errors (nothing draws them) | 71dd8fe: 590 app and 449 sim tests |

Measuring and pictures of real towns showed two faults. Their tests failed before the fix, except the second, which first ran with it (its first version found no room for its hedge):

- At a market they stood shoulder to shoulder in a row.
- What nobody can get to kept others away who were due in the same minute.
- A town with 15 things to see was seen by 13, 14, 13, and 15 on four days.

After the fix: 590 app and 452 sim tests passed, clippy and fmt clean.

## What is guaranteed

| # | Guarantee | Test |
|---|---|---|
| 1 | Each different thing brings somebody every day; another of the same brings nobody more | sim `tests/visitors.rs` |
| 2 | What the shop says would come is what then comes | sim `tests/visitors.rs` |
| 3 | A project draws nobody until it is finished, then two | sim `tests/visitors.rs` |
| 4 | They walk on open ground without jumps, and are gone before night; so many at a time and a day | sim `tests/visitors.rs` |
| 5 | They pay once, where they came to look; not if it was taken away | sim `tests/visitors.rs` |
| 6 | Villagers and the land are the same with and without them | sim `tests/visitors.rs` |
| 7 | Time away pays a plain daily amount; a visit goes on after a save; a v18 save opens as it was | sim `tests/visitors.rs` |
| 8 | Nothing pays for itself in under two weeks | sim `tests/visitors.rs` |
| 9 | They fade in and out, turn to what they look at, and what they left shows for a moment | app `render/visitors.rs` |
| 10 | The sign counts them only while there are some, and names the hat | app `hud.rs` |

## Measured

24 new towns, 7 short days, one of them cut short (seed 119 is slow without visitors too):

| Placed | Come a day | Paid a day | People | Fed |
|---|---|---|---|---|
| Nothing | 0 | 0 | 9.6 | 85 |
| Ten lamps | 1 | 2.0 | 9.4 | 84 |
| 3 different | 3 | 6.0 | 9.6 | 84 |
| 10 different | 10 | 19.9 | 9.5 | 85 |
| 15 different | 15 | 30.4 | 9.8 | 83 |

- A copy of the user's save, 13 people: its only thing is a fountain that is not finished, so nobody comes. With an oak, a bench, a lamp, and a signpost bought there, four came that same afternoon and on each of the next three days, and all of them left something. No villager's food fell short: the least fed was at 78 at the end. It saves and opens the same.
- One town, a short day: 150 ms with ten things to see, 144 without.
- Bench, 36,000 ticks: 1.20 ms a tick, as before. World hash the same as main.

Not tested: the drawing in the running game, which needs a window. Pictures of a real town: `visit-9` to `visit-13`.
