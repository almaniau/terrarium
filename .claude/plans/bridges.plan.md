# Plan: rivers that divide the island, and bridges worth saving for

**Source**: the user, 2026-12-28: bridges of different styles and prices, a cheap one among them; longer than one tile; none by themselves; a big investment; a map more like Animal Crossing's, with a reason for bridges.
**Status**: approved for pictures ("Yes, draw them", 2026-12-28). B1 is drawn: `target/bridge-pictures/` (rivers, bridges, close), by `art/bridge_sample.rs` (`TERRARIUM_ART=bridges`). Waits for the choice of a course: A two rivers (town keeps 36% of the island), B close by (8%), C one river, forked (53%).
**Size**: large. It changes the map, the ways people walk, the shop, and saves.

## What is there today (a copy of the user's town, 2026-12-28)

- 282 bridges, all free and by themselves; 275 are one tile long.
- Only 3 lie within 48 tiles of the fire, the closest 25 tiles off. Without any bridge, 8,350 of the 8,353 tiles that can be walked to there still can be.
- 39 river tiles within 48 tiles of the fire, nearly all one tile wide. Nothing is divided, so a bridge has no use yet. **The map has to change first.**
- The town earns about 200 Sprigs a day and holds 588.

## How it would work

### Rivers
1. Two rivers run from the hills to the sea, mostly 3 tiles wide and at most 5, winding, with a pool here and there. Where they meet a ledge they fall.
2. They split the home island in three. The town's part has all it needs to live: food, wood, stone, and room for the homes still to come.
3. Across the water: more room, more treasure and finds, fruit, flowers, and good spots for a second quarter of town.
4. New islands get them from the start. The user's island gets them once, along a course the user picks from pictures. They keep clear of buildings, fields, and everything placed.

### Bridges
1. No bridge comes by itself any more, and the free ones go.
2. The shop's Town tab gets five:

| Bridge | Price | About | Longest |
|---|---|---|---|
| Log | 900 | 4 or 5 days | 3 tiles |
| Rope | 1,600 | 8 days | 4 tiles |
| Stone | 2,500 | 12 days | 4 tiles |
| Brick | 3,500 | 2 and a half weeks | 5 tiles |
| Covered | 5,000 | 3 and a half weeks | 5 tiles |

3. Pick one and point at a river: it lies across from bank to bank, two tiles wide. A spot that is too wide or has uneven banks says why.
4. The site is free and is paid bit by bit, as the fountain is. Once paid, it stands. One bridge at a time, next to the town's other project.
5. Taking one away gives all its Sprigs back, as with everything placed, so styles can be swapped. Not while somebody would be shut out by it.
6. Digging your own river gets freer: land may be cut off, but never a person, a home, or a field.

## Steps

| Step | What | Gate |
|---|---|---|
| B1 | Pictures: three river courses on the user's own island, and the five bridges, near and far | the user picks |
| B2 | Bridges: tests, then `passage` reads built bridges in place of making its own; `catalog`, `place`, `water`; save v25; the shop | |
| B3 | Rivers: tests, then `worldgen` for new islands and a one-time course for the user's | |
| B4 | Proof: hundreds of towns over winters with no bridge at all; a copy of the user's town; speed | |
| B5 | B2 to B4 together into the user's game, after a backup | the user's yes |

## Patterns to follow

| What | Where |
|---|---|
| Paid bit by bit | `place.rs` `pay_towards`, `catalog.rs` `Sale::Project`, shop bubble in `shop.rs` |
| Nobody shut out | `water.rs` `try_land`, `place.rs` `shut_out` and `room_to_grow` |
| Spanning a river | `passage.rs` `compute`, `Kind::Bridge` |
| Saves | `save.rs`, a new version and a `migrate` step |
| Pictures from the user's town | `art/water_sample.rs`, `art/heights_sample.rs` |

## Risks

| Risk | How bad | What to do |
|---|---|---|
| A town starves or cannot grow behind its river | High | The town's part is measured before a course is allowed; B4 compares towns with and without rivers |
| The user's island changes for good | High | The user picks the course from pictures; backup first; nothing built or placed is touched |
| Traders and visitors cannot get in | Medium | They come from the town's side of the water |
| Explorers and people are caught on the far side as the river comes | Medium | They are brought to the near bank |
| Working out the ways takes longer with wide rivers | Medium | Measured; 47 to 49 ms today, only when the land changes |
| Prices feel like a chore | Medium | One table in `catalog.ron`, easy to change |
| Saves do not open in older versions | Certain | Backup |

## Left out

- Ramps to buy, as in Animal Crossing. They come by themselves today and could be next.
- A pole to jump rivers: with it nobody would need a bridge.
