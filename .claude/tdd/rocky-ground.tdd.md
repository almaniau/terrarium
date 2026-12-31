# Buildings on rocky ground

Source: the user, 2026-12-30, with a picture of a house that would not go down: "why cant i move the house here", and then "Yes, fix it". No plan file.

## The cause
One of the four tiles under the house was `Terrain::Hills` with nothing on it. `render/ground.rs: ground_of` draws hills as grass, so nobody could see it, and `build.rs: judge_site` refused every building there. Benches and hedges were let through already (`place.rs: open_ground`). On a copy of the user's town that one tile was the only thing in the way.

## RED, then GREEN
| RED | GREEN |
|---|---|
| Both hilltop tests in `tests/build.rs` fail: `left: Err(Ground)`, `right: Ok(())`, and "no hilltop near any town" | 23 of 23 in `tests/build.rs` pass |

The second test first looked for people asleep on the home's own tile. They sleep on a tile beside it in every home, on grass too, so the test was corrected, not the game.

## What is guaranteed
| # | Guarantee | Test |
|---|---|---|
| 1 | A bare hilltop is judged exactly as grass is, for a home being moved; a rock on it still blocks | `a_hilltop_takes_a_building_like_a_meadow_does` |
| 2 | People go on living in a home there, and it survives a save | `a_home_on_a_hilltop_is_lived_in_and_saved` |
| 3 | The town itself still builds on grass and sand only, so a town left alone stays the same | bench world hash 0x654A25B5014AE8B2 |

## Measured
On the user's town, spots for that house within 20 tiles of the fire: 508 before, 1,093 after.

## Not covered
- Not clicked in the running game.
- A farm on a hilltop tills only the grass around it, as before.
