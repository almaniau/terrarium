# Plan: Villagers shape the land

**Source**: user request, 2026-12-25: "I want to be able to terraform like trees
rivers land and stones and build things, but I dont want to be all powerful
[...] You would tell the villagers to chop trees mine stones etc just like how
they have to build the buildings", then "Villagers shape land".
**Complexity**: Large (2 steps and an optional third, each its own PR and yes).
**Status**: plan and look approved 2026-12-25 ("Step 1 of land"). L1 is built and in the game (`.claude/tdd/shape-land.tdd.md`). L2 started 2026-12-26 ("Yes, start water"): `shape-water.plan.md`. L3 waits for its own yes.

## Summary

You mark what you would like: these trees gone, that rock cleared, trees planted
here, a pond there. Whoever has time to spare picks up an axe or a spade and does
it, and you watch it change. The shop's instant land tools go away.

## Premises checked

1. **The game has the all-powerful version today.** The shop's Land tab raises
   and lowers land (10 Sprigs) and plants a whole patch of trees (15) at a click.
2. **There are hands enough.** What grown-ups do by day, 20 short days:

   | | Wandering or idle | Gathering food | Chopping and quarrying |
   |---|---|---|---|
   | A copy of the user's town, winter | 45% | 14% | under 0.1% |
   | 15 new towns, all months | 47% to 61% | 2% to 10% | under 1% |

   So nobody has to be taken off anything. It gives the town something to do.
3. **There is land to shape.** Within 24 tiles of the user's fire: 285 trees and
   105 rocks. The nearest water is 25 to 48 tiles off, so a pond is worth having.
4. **A cleared spot does not stay clear today.** Woods creep back over the grass
   beside them, about one such tile in nine a day. What was cleared on request
   has to be remembered.
5. **Water is less of a problem than I said in chat.** The game already lays a
   bridge over any stream up to 3 tiles wide, when the banks are level, and a
   ramp up any ledge, so a channel does not cut the town in two. A wide pond
   can, so it needs a check, like fences have.
6. **Some of the game leans on the old tools:** a villager's wish for trees is
   granted by the tree tool, and a third of forest tiles never show a tree, so
   planted ones need a record of their own.

## How it works

- **On the shelf at the bottom, next to Build:** Land, with Fell, Clear, Plant,
  Dig, and Fill in. No prices, because it is people's time.
- **Drag over the map to mark.** Trees get a red ribbon, saplings to come show
  faintly, and what is to be dug gets pegs and string. Drag over a mark again to
  take it away. It costs nothing, so there is nothing to undo.
- **Whoever has time to spare goes.** Grown-ups, by day, fed, and with nothing
  more urgent; a house being built comes first; never more than a third of the
  town at once. When food is short the marks wait.
- **It takes real time, and you see it happen,** tile by tile:

  | | One | Three people |
  |---|---|---|
  | Fell a tree | 10 minutes, 4 wood | 10 trees in about 35 minutes |
  | Clear a rock | 30 minutes, 8 stone | 6 rocks in an hour |
  | Plant a sapling | 5 minutes; grown in about a week | a row of 12 in 20 minutes |
  | Dig or fill a tile | 20 minutes | a pond of 20 tiles in a bit over 2 hours |

- **Nothing comes from nowhere.** Filling in takes earth that was dug out: it
  lies in a heap until it is used.
- **It goes on while the game is closed,** like everything else.
- **What cannot be marked:** berry bushes (the town eats from them), land nobody
  has seen, what stands in the way of a house or a placed thing, and water that
  would shut somebody in. The mark is red there, as in the shop.

## Decisions (approval covers these unless you change them)

| # | Decision | Recommendation | Why |
|---|---|---|---|
| L-A | Do the instant tools stay too | No: trees go with L1, raise and lower with L2 | Two ways to do one thing, and the quick one would win |
| L-B | Does it cost Sprigs | No | Sprigs pay for things. The price here is time and earth |
| L-C | Do you choose who does it | No, whoever is free | Choosing would make it a job to hand out jobs |
| L-D | Does the town still chop and quarry by itself | Yes, for its own needs, as now | Else a forgotten town could not build |
| L-E | Do things from the shop get set up by villagers, too | Not now | Trying a bench here and there is fun because it is quick. Say so if you want it: it could be a step of its own |
| L-F | Hills | Left as an optional third step | Ledges follow the average height of 9 tiles, so a clean step up needs real work. Trees, rocks, and water give most of the joy |

## Steps

| Step | What |
|---|---|
| L1 | Fell, clear, and plant: marks, who goes, cleared ground stays clear, saplings that grow, wishes for trees; the tree tool goes; save v22 |
| L2 | Dig and fill in: ponds, channels, earth; the raise and lower tools go; save v23 |
| L3 | Optional: raise and lower a piece of ground by a step |

## How it is proven

- Hundreds of towns, winter ones too, with a lot marked and with nothing marked:
  no more people hungry or leaving than on main.
- What is marked and can be walked to is done within a day in 9 of 10 cases.
- Nobody is ever shut in by water or trees, over many random marks.
- A copy of the user's town: a row planted, a clearing made, a pond dug; every
  building and person still there.
- Same result on every computer, after saving, and after being away.
- Bench as fast as before. The map of ways takes about 40 ms to redo in the
  user's town, so once for each tile dug, never each frame; measured in L2.

## Risks

- **It could turn into giving orders.** The town must do well if you never mark
  anything, and that is tested.
- **Wood and stone from marks could be sold** to the trader for a lot of Sprigs.
  The trader's crates are few, but L1 measures what a town earns that way.
- **Planted trees and the woods' own paths** share one record today. That is the
  part of L1 with the most ways to go wrong, so it gets its tests first.
