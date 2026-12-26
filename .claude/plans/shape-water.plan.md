# Plan: Ponds and channels (step L2 of shaping the land)

**Source**: `shape-land.plan.md`, approved 2026-12-25; "Yes, start water", 2026-12-26.
**Status**: the look and the rules below were approved on 2026-12-26 ("Yes build ponds and channels").
Built on local branch `water`; evidence in `.claude/tdd/shape-water.tdd.md`.
**Pictures**: `water_sample.rs`, drawn from a copy of the user's town
(`TERRARIUM_ART=water`).

## How it works

1. **Dig** and **Fill in** stand on the shelf with Fell, Clear, and Plant. No prices.
2. A drag marks the ground with pegs and string. A drag that starts on a mark takes marks
   away.
3. Whoever has time to spare digs, under the rules of L1: grown-ups, by day, fed, a third
   of the town at most, not while food is short. A tile takes about 20 minutes.
4. **A pit stays dry until all of it is dug.** Then the water comes in. So nobody digs
   themself onto an island, and a pit can still be filled up again without harm.
5. The earth lies in heaps close by. **Filling in uses it up**: as many tiles can be filled
   as were dug.
6. Wide water is a pond: lilies, reeds, fish, and dragonflies come to it as to any other
   water. Narrow water is a channel, and a bridge comes over it by itself where the way
   around would be long.
7. The shop's Raise and Lower go. Land they shaped stays as it is.

## What cannot be marked

- Trees, rocks, and bushes (fell or clear them first), fields, buildings, placed things,
  ramps, bridges, and land nobody has seen or farther than 48 tiles from the fire.
- The edge of a ledge: water lies level.
- Where water would shut somebody in, or take the last room the town needs to grow. A fill
  that would take the only bridge away is refused, too.
- Deep sea cannot be filled in.

## Found while drawing

- The user's town stands on a plateau one level up, and all water was drawn on the lowest
  level, so a pond there would have been a hole with cliffs. Dug water now keeps to the
  level of the land around it.
- Working out the ways anew takes 47 to 49 ms in the user's town. Digging leaves a pit that can be
  walked through, so it is needed once when the water comes, not once for each tile.
- Bridges are only ever laid over rivers, so a channel counts as one and a pond does not.

## Steps

| Step | What |
|---|---|
| 1 | Tests, then the sim: marks, digging, heaps, water that comes in, filling, save v23 |
| 2 | Tests, then the game: shelf, pegs, pits, heaps, spades; Raise and Lower go |
| 3 | Proof: as for L1, hundreds of towns, nobody ever shut in, a copy of the user's town, speed |

## Risks

- **Saves:** v23 does not open in older versions. A backup comes first.
- **Towns with much water dug** may have less room to build. Measured in step 3.
- **A bridge may come somewhere odd.** It only comes where the way around is long, and
  pictures of many shapes are looked at before it is done.

## How it is to be built

Already there, for the pictures: `World::dug_at` and `set_dug` (a dug tile that is still land
is a dry pit; `#[serde(skip)]`, not in the hash yet), `passage::levels` keeping dug water at
the land's level, `Ground::Pit` and round corners in `art/kit.rs`, `WorldGround`.

- **Jobs:** `land::Job` gets `Dig` and `Fill`, and `ai::Action` one for each, all appended at
  the end, as they are saved. Numbers go in `data/land.ron`: about 167 slow ticks a tile.
- **Saved with `Land` (v23):** the dug tiles and the heaps (tile, amount). Restored before
  `World::validate`, as planted trees are. An old save opens with none. A v22 fixture first.
- **Water comes in** when no tile joined to the pit is still marked and nobody stands in it
  (`is_stood_on`). One `refresh_passage` for all of it. Bushes and trees do not creep into a
  pit; `cleared` keeps them off filled ground.
- **Pond or channel:** a dug tile in a 3 x 3 block of water is `ShallowWater`. A thin stretch
  of 6 tiles or more is `River`, which is what `passage` lays bridges over (3 tiles at most).
  Shorter thin bits count as pond.
- **Bridges over dug water** only where the walk around is long (a search of about 16
  steps), else every small pond gets one. Natural rivers keep their bridges as they are, and
  a world with nothing dug keeps its hash.
- **Marking:** weigh the tile together with all marked for digging, as `may_plant` does
  (`cuts_off`, `chokes_town`, blocked as if something stood there). Only if that says no, try
  it for real with bridges, as that takes about 48 ms. Weigh again before the water comes.
- **Level:** all 8 tiles around must be on the same level; natural water counts as level 0.
- **Heaps** do not block. A new one starts where none is within about 6 tiles; one that is
  built over moves aside. Filling takes from the nearest.
- **Filling** goes from the shore inwards; `DeepWater` never. Filled ground is grass.
- **Game:** `Spot::Shape` for both on the shelf; pegs, heaps, and pits from
  `land_sample.rs` and `water_sample.rs`; a spade in the hands (`acts::Prop` has none yet);
  the pit in `margin_key`.
- **Goes:** `targeting.rs` tools, the shop's Land tab, `Command::Terraform` retired like
  `PlantForest` (old saves may hold one), its undo kept for old saves, `bench.rs` lines
  using it, and the tests of it.
- **Tools:** `target/tools/water.sh` draws the pictures, `target/tools/examples/zz_water.rs`
  maps the land around a fire and times `refresh_passage`.
