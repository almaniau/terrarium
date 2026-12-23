# TDD evidence: homes that differ (Sprigs rework, S2)

Source plan: `.claude/plans/sprigs-rework.plan.md`, step S2.

## Journeys

1. I click a home and see what can be done to it, on the house itself, before I pay.
2. I make homes bigger, and the town grows past 16, up to 24.
3. I dig a garden, and the town has more in store.
4. I paint roofs and doors, so houses differ.
5. I undo any of it, and get my Sprigs back.

## RED and GREEN

| Step | RED | GREEN |
|---|---|---|
| Town rules | 0565a5d: did not compile (`Upgrade`, `improve`, `town_cap` missing) | af8f268: 374 sim tests passed |
| Gardens as plots | tests changed with the code, not before it | 376 sim tests passed |
| Screens | 1e03c4c: did not compile (`Tend`, `Yard`, `look`, `garden_site` missing) | 533 app and 376 sim tests passed |

## What is guaranteed

| # | Guarantee | Test |
|---|---|---|
| 1 | Each improvement costs its price once; a refusal takes nothing | `tests/homes.rs` |
| 2 | A bigger home sleeps four, and the town holds one more per new bed, up to 24 | `tests/homes.rs` |
| 3 | A full town grows from 16 to 20 with two bigger homes, and nobody goes hungry | `tests/homes.rs` |
| 4 | Gardens shut nobody in, move with their home, and leave more in store | `tests/homes.rs` |
| 5 | Undo restores the town exactly; saves (v13 too) load the same | `tests/homes.rs` |
| 6 | What is shown before paying is what is bought | `tend.rs` |
| 7 | Tokens, pots, and beds stay on the screen and apart, at every window size and zoom | `tend.rs` |
| 8 | A plain home looks as it always did, and every look can be told apart | `art/homes.rs` |

## With and without (scratch program, new towns, difference and two standard errors)

| Purchase | Towns | Moves | Without | With | Difference |
|---|---|---|---|---|---|
| Bigger homes, people invited | 12 | villagers | 16.0 | 21.8 | +5.8 (0.5) |
| Bigger homes, nobody invited | 24 | villagers | 10.0 | 10.0 | 0 |
| Gardens, new town | 20 | food in store | 51.0 | 56.9 | +5.9 (1.8) |
| Gardens, full town | 12 | food in store | 80.2 | 88.7 | +8.6 (1.1) |

In no group did more people leave by more than luck.

## Known gaps

- A bigger home does nothing until there are people for its beds: it needs invitations (or S3).
- Hearths only look warm until S5.
- The window loop itself (`main.rs`) has no test. It was not tried in a live window.
- Bench hash unchanged: `0x32EA7BFDC0B78EDF`.

## Names beside a home (2026-12-22)

The user could not tell which icon does what: the tokens showed only a price, against rule 4 of the plan (everything has a name to find).

- RED 81d3265: did not compile (`Yard::label` and `Show.label` missing).
- GREEN: 535 app and 376 sim tests passed; bench hash unchanged.
- Guaranteed (`tend.rs`): whatever the mouse is on has a name of one or two words, and a price if it is for sale; every color has its own name; names and prices stay on the screen, at every window size and zoom, and never cover what they name.
