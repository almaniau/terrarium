# TDD evidence: people (Sprigs rework, S3)

Source plan: `.claude/plans/sprigs-rework.plan.md`, step S3.

## Journeys

1. I look at the day's postcards and choose who moves in.
2. I click a villager, see what they think of, and give them a present.
3. I find out what each one likes, and friendship grows faster for it.
4. My friends do something for the town.
5. I can tell what everything is called by pointing at it.

## RED and GREEN

| Step | RED | GREEN |
|---|---|---|
| Town rules | 794bb46: did not compile (no `people` module) | 2a8ea73: 393 sim and 533 app tests passed |
| Screens | 5a8559c: did not compile (`Cards`, `Friend`, `Spot::Give` missing) | 36e5ae0: 545 app tests passed |

Three screen tests were changed while making them pass, none for what the game does: the town in the postcard tests now makes its homes bigger so that beds are free; a bubble may be half a pixel off center; the count of baked emotes includes the wishes.

## What is guaranteed

| # | Guarantee | Test |
|---|---|---|
| 1 | Who is on a card is who arrives; a refusal takes nothing | `tests/people.rs` |
| 2 | One present a day each; a liked one brings more | `tests/people.rs` |
| 3 | Hearts tell, speed up, give, and help from the numbers in `people.ron` | `tests/people.rs` |
| 4 | Older saves (v14 too) load with everybody looking as they did | `tests/people.rs` |
| 5 | Only the stamp invites, and every part of a card has a short name | `cards.rs` |
| 6 | Cards, bubble, hearts, and names stay on the screen and apart, at every window size | `cards.rs`, `friend.rs`, `ui.rs` |
| 7 | A present is paid once, and what must wait says "Tomorrow" | `shelf.rs` |

## With and without (scratch program, 24 new towns, 10 days, difference and two standard errors)

| What | Villagers | Sprigs a day | Food in store |
|---|---|---|---|
| Postcards answered (1.9 a town) | +2.1 (0.5) | +21.2 (3.8) | +12.7 (3.2) |
| Four friends of 3 hearts | +0.3 (0.5) | +7.5 (3.8) | +2.6 (3.2) |
| Four friends of 5 hearts | +0.3 (0.5) | +7.8 (3.4) | +10.8 (2.8) |
| Presents for everybody, every day | +0.3 (0.4) | +3.6 (2.2) | +1.7 (2.8) |

Friends of 2 hearts finish a chosen storehouse in under 85% of the time (6 seeds, in the tests).

## Known gaps

- Presents do not pay for themselves: about 2,400 Sprigs in 10 days brought 27 hearts. They buy friendship, not income.
- The window loop itself (`main.rs`) has no test. It was not tried in a live window.
- Bench hash unchanged: `0x32EA7BFDC0B78EDF`.
