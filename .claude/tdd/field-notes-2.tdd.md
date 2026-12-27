# Field notes N2: showers, the five of the warm months, and visitors for the book

Plan: `.claude/plans/field-notes.plan.md`, "N2 in detail".

| Step | Commit | What it showed |
|---|---|---|
| RED | d028028 | 13 compile errors: no showers, no lamp habitat, no finished pages |
| GREEN, sim | 5c62bfc | `notes` 25 of 25, `visitors` 20 of 20 |
| GREEN, app | e9bba7d | 650 app tests, 563 sim tests, 0 failed; clippy and fmt clean |

Found on the way:

- With something right in front of a lamp, moths never came to it. They now take any open side.
- A crowd of five for one thing would wait until all of it fits (five at a time at most). Those who come for a finished page are due one by one.
- In a channel one tile wide the frog's leaf lay on the grass. It has a leaf only where the water is wider.
- One full app run ended early with its three slowest tests unfinished. It did not happen again in five full runs; the cause is not known.

Measured (a temporary example, not kept):

| What | Result |
|---|---|
| Showers, 24 towns, a year | 88 to 95 each, none in winter, 2 to 4 days apart (a test) |
| Circled in May, 60 towns each, fast clock | all five drawn in 60 of 60 within 1.4 days |
| 200 towns, 14 days, before and after | hungry 329 and 320 of about 524,600 looks; left 5 and 5; died 0 and 0; people 2,105 and 2,104 |
| Copy of the user's town, a year on the fast clock, twice | 24 of 24 drawn on day 141; 4 stars; 7 visitors a day against 4; 91 showers |
| The same without N2 | 19 of 24 drawn; people 9 and 7 against 8 and 10 with it; hungry looks 913 and 903 against 1,003 and 948 |
| Bench, 6,000 ticks, taking turns with main | mean 94.7 and 81.7 us for main, 96.7 and 80.2 with N2; same world hash |

Pinned world hashes did not change, and the save stays v23.

Not about N2, seen in both versions: that town shrinks from 14 people to 7 to 10 in a year, and from 14 to 7 in 31 skipped days, as people die of age and few are born.
