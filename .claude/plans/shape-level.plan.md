# Plan: Leveling ground (step L3 of shaping the land)

**Source**: `shape-land.plan.md`, step L3; "How do i make it level?" and "Leveling ground", 2026-12-26.
**Status**: drawn for approval. Nothing in the game changes until a yes.
**Pictures**: `level_sample.rs`, drawn from a copy of the user's town (`TERRARIUM_ART=level`).

## How it works

1. **Level** stands on the shelf after Fill in. No price.
2. **Drag from the height you want over the ground that is to match it.** From the low side the
   high ground comes down; from the high side the low ground goes up. One tool, not two.
3. Whoever has time to spare does it, under the rules of L1 and L2. About 20 minutes a tile for
   each step up or down.
4. Finished tiles lie bare. **The whole piece changes height at once** when all of it is done,
   as water comes into a pond.
5. **Going down gives earth, going up takes it**, a tile's worth a step, from the same heaps as
   Dig and Fill in. With none left it says "No earth left".
6. Ramps come by themselves, as everywhere, so nobody is shut in.
7. As with Dig: red ground, the line along each step, and a few words why not.

## What cannot be leveled

- Trees, rocks, and bushes (fell or clear them first), fields, placed things, buildings, and the
  ground right beside a building.
- What is marked for something else (take that mark away first).
- Water and pits, and the ground beside them, unless it ends up level with that water.
- Land nobody has seen, or farther than 48 tiles from the fire.

## Found while drawing

- On a copy of the user's town: 32 tiles brought down, then one pond of 5 by 5 marked across the
  old step. The game's own digging took all of it, refused nothing, and it filled.
- The ways are worked out anew in 43 ms there, so once for each piece, not for each tile.
- **Only ledges that face south are drawn.** One seen from its high side has no edge at all, so
  the user could not see theirs. Proposed with this step: a thin lip along those, always there.

## Steps

| Step | What |
|---|---|
| 1 | Tests, then the sim: marks with a height, earth both ways, a piece that changes at once, save v24 |
| 2 | Tests, then the game: shelf, pegs, bare earth, reasons, the lip on ledges seen from above |
| 3 | Proof: hundreds of towns as for L2, nobody shut in, a copy of the user's town, speed |

## Risks

- **Saves:** v24 does not open in older versions. A backup comes first.
- **A ramp may come somewhere odd,** as the game picks its place.
- **Much earth:** 32 tiles down leave 32 tiles' worth in heaps. They are in nobody's way.

## How it is to be built

Already there, for the pictures: `World::set_level`, `leveled_to` (`#[serde(skip)]`, not in the
hash), which `passage::land_level` asks first. To do: save it with `Land`, count it in the hash
and in `decorated`, `Job::Level` and `Action::Level` appended at the end, the height with the
mark, `restore` before `validate`.
