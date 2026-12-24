# TDD evidence: the home of a clicked villager lights up

Source: the user bought a fireplace for the wrong house, since nothing showed whose house was whose (2026-12-23).

## Journey

I click a villager and see at once which house is theirs, by day, at night, and on the map view.

## RED and GREEN

| RED | GREEN |
|---|---|
| 06ba599: did not compile (`rim`, `Selection::home`, `window_light` missing) | the commit after it: 548 app and 393 sim tests passed |

Two tests changed on the way: the fading is measured from the lowest solid row (the picture has a clear row below it), and the test of brighter windows at night went with the idea. Drawn by the game's own numbers, brighter windows blurred the house, and one with a fireplace still outshone it. The edge is drawn over the dark instead.

## What is guaranteed

| # | Guarantee | Test |
|---|---|---|
| 1 | Only the finished home of who was clicked lights up, and not while it is in hand | `entities.rs` |
| 2 | The light never covers the house, has no gaps, and fades outward, for every shape and season | `homes.rs` |

Not tested: the drawing itself over the night and on the map view (it needs a window). Pictures: `real-22-their-home`, `real-23-their-home-night`.
