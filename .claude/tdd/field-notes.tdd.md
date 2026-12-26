# Field notes, step N1

## Journey

I buy a book stand. My people stop and draw the animals they come across, and I open the book, look who drew what, and circle what they should look for next.

## What changed

- What is about is decided in the sim: where, at which hours, in which season (`data/notes.ron`, `notes.rs`). It comes whether or not there is a book, on a random stream of its own.
- Whoever has time to spare, has eaten, and has empty hands draws what they come across, at most one every other day. The circled one they go and look for, day or night.
- The stand costs 120 and is always in the shop. A click opens the book; with the shop open the stand is a thing like any other, to move or to take back.
- 19 of the 24 are about now. Frog, hedgehog, snail, moth, and bat are in the book in pencil and wait for N2.
- Save v21. A v20 save opens as it was, with an empty book.

## RED and GREEN

| Part | RED | GREEN |
|---|---|---|
| What is about, drawing, circling, the save | 56dce8c: does not compile, there are no notes | 49382ef |
| The book, the animals in the town, the pad, the lights | written with their tests | 9476f8c |
| Birds in trees stand free, the woodpecker faces its trunk | seen in a picture | 5606ce5 |

At the end: 515 sim and 621 app tests passed, clippy and fmt clean.

The pinned town (seed 42 after 1,000 ticks) has a new number because what is about is counted. The test also takes that out and finds the number from before. Eight more towns, ten short days each: the land, the people, and the Sprigs are the same as on main (0d18945).

## What is guaranteed

| # | Guarantee | Test |
|---|---|---|
| 1 | Everything winter and summer have comes by, the rare ones rarely | sim `tests/notes.rs`: `everything_winter_has_comes_by...`, `summer_has_its_own`, `rare_ones_are_rare...` |
| 2 | The same on every computer, and after a save | `what_is_about_is_the_same...`, `a_drawing_goes_on_after_a_save` |
| 3 | A town without a stand lives as it did | `a_town_without_a_stand_lives_as_it_did` |
| 4 | Whoever draws goes up to it, and it is in the book under their name | `somebody_goes_up_to_it...` |
| 5 | Nobody hungry goes drawing, and only one at a time | `nobody_hungry_goes_drawing`, `only_one_draws_at_a_time` |
| 6 | The circled one is drawn within three days | `what_is_circled...` |
| 7 | The book fills while the game is closed, too | `the_book_fills_on_quiet_days_too` |
| 8 | An old save opens as it was | `a_v20_save_opens...` |
| 9 | The book, its names, and its ribbons are on every screen | app `fieldbook.rs` |
| 10 | Everything about is drawn at its place, and comes and goes softly | app `render/sights.rs` |
| 11 | The signs beside a name say when it is really about | app `art/notes.rs` |

## Measured

| | |
|---|---|
| Circled and in season, 148 towns in January (30 short days): drawn within 3 days | 98.7% of 1,268 |
| The same in July, 24 towns | 99.4% of 347 |
| None circled, 110 towns: days between two pictures | median 2, nine of ten within 3, most 12 |
| 110 towns in January without a stand, with one, with something always circled: left | 11, 11, 11 |
| The same: time spent with nothing to eat, against no stand | +8% ± 9%, 0% ± 8% (chance) |
| A copy of the user's town, a year from December 26 | all 19 in the book by June 1, nobody left |
| Bench, 36,000 ticks, three runs each | 1,244 to 1,358 a second, before 1,277 to 1,352 |

Not checked: a window with the game in it. Pictures were made from the game's own drawing without one.

Found on the way, older than this: one town in a hundred (seed 152) is about a hundred times slower to simulate, on main as well.
