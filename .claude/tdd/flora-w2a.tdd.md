# TDD evidence: W2a, trees that grow and sway

Branch `flora-w2a`, base `main` (135cb6a). User request: "/ecc:tdd-workflow
W2 next. And list what is after W2 to be done". Source plan:
`.claude/plans/cozy-world.plan.md`, W2 "Flora that grows and sways".

## Scope (and how it differs from the plan)

W2 is split into two art milestones, each with its own visual gate:

- **W2a (this PR):** life cycle from sim data, saplings, fruit trees near
  town, shadows by stage, crown sway with a gust wave.
- **W2b (next):** ground clutter by Poisson disc (flower clusters denser
  near town, swaying tall-grass tufts, rocks, mushrooms in woods, reeds and
  lily pads by water), falling leaves in autumn, and the per-frame sprite
  budget at 1080p.

Already done before W2: trees as y-sorted sprites (W1b); oak, pine, and
birch with hash-nudged feet, hills growing pines (W1); seasonal looks and
the hand-drawn pine (A1); ripe bushes showing berries (W1); sprites only at
full size, baked into chunks at half and quarter (W1b, E1).

Interpretation choices:

- The sim has no tree growth: every forest tile starts with 4 wood, and
  each chop takes one. So "stage from wood" means felling (4-3 full,
  2 young, 1 stump), and saplings stand on the woods' open ground (the
  roughly 30% of forest tiles a tree's hash leaves walkable).
- "Fruit trees near town" means every lowland tree within 10 tiles of the
  camp (an orchard ring); hills keep their pines.
- Everything is drawing only. The one core change is bookkeeping: a chop
  bumps its chunk's revision so the ground re-bakes, plus a read-only
  `World::cut_at`. The world hash is unchanged.

## User journeys

1. As a player, I want to see a tree shrink to a stump as villagers fell
   it, so chopping reads at a glance.
2. As a player, I want the woods to look grown, not gridded: young trees in
   the gaps, an orchard around the camp, and crowns stirring in the wind.
3. As the maintainer, I want all of it render-only, with the sim hash
   unchanged.

## Test specification

| # | What is guaranteed | Test | Type | RED (d0c7da8) | GREEN (c98b0d7) |
|---|---|---|---|---|---|
| 1 | Wood 4-3 is a full tree, 2 young, 1 a stump, 0 gone; chopping a real tree walks through them | `render::paint::tests::a_tree_shows_its_stage_by_the_wood_left` | unit + world | FAIL (`todo!()`) | PASS |
| 2 | One sapling per open forest tile; saplings never block and never sit on cuts | `render::paint::tests::open_ground_in_the_woods_grows_saplings_that_never_block` | integration | FAIL (`todo!()` in `cut_at`) | PASS |
| 3 | Fruit trees exactly where a stand is lowland and within 10 tiles of town; more than 10 of them there | `render::paint::tests::fruit_trees_grow_near_town_and_only_there` | integration | FAIL (no fruit) | PASS |
| 4 | The tree table holds every kind at every stage, one slot each; stumps have no crown; sapling < young < full | `render::paint::tests::the_tree_table_has_every_kind_at_every_stage` | unit | FAIL (table size) | PASS |
| 5 | Shadows shrink as a tree is felled, and a stump still casts one | `render::paint::tests::shadows_shrink_with_the_tree` | unit | FAIL (same shadow) | PASS |
| 6 | Crowns lean at most a texel, some lean, neighbors 12 tiles apart differ, stumps never lean | `render::trees::tests::crowns_lean_at_most_a_texel_and_not_in_step` | unit | FAIL (`todo!()`) | PASS |
| 7 | Every chop bumps its chunk revision; the world hash sees only the wood | `world::tests::every_chop_repaints_its_chunk` | unit | FAIL (no bump) | PASS |
| 8 | `cut_at` reports cuts through the woods | `world::tests::a_cut_through_the_woods_is_reported` | unit | FAIL (`todo!()`) | PASS |

Changed existing test: `every_tree_of_the_world_stands_once_in_its_tile`
now leaves saplings out of its count and expects no fruit trees without a
town.

## Commands and results

- RED: `cargo test --release -p terrarium`: 330 passed, 6 failed;
  `cargo test --release -p terrarium-core --lib`: 74 passed, 2 failed.
- GREEN: terrarium 336 passed; core lib 76 passed.
- `cargo test --workspace --release --no-fail-fast`: 575 passed, 0 failed.
- `cargo clippy --workspace --all-targets --release -- -D warnings`: clean
  (after moving the camp to `ChunkCache::set_town`, which also drops every
  baked chunk when the town changes). `cargo fmt --all --check`: clean.
- Bench (`./target/release/terrarium --bench 36000`): PASS, world hash
  0xB4D373D7222DCB84, unchanged from main. Tick times: mean 685.5 us /
  p99 2127.6 us on one run, 808.3 / 2791.0 on a later one; the bench
  times the sim, which W2a does not touch, so the spread is noise.
- Visual: `docs/art/w2a.png`. Game shots (seed 7, scratch saves, zoom 48,
  `--at 6`): summer with `--southern`, and winter. Below them, the atlas's
  tree rows (`--atlas --scale 2`).

## Coverage and gaps

- Coverage not measured (no coverage tool set up in this project).
- Sway drawing (`TreeSprites::draw`) is not unit-tested: it needs a GPU
  context. `lean` is tested, and the game shots show the sprites drawing.
- Half and quarter sizes stamp trees still (no sway), as before.
- Young trees and stumps do not appear in a fresh world's shot (nothing is
  felled yet); the atlas rows show them.
- Fruit trees in winter are bare brown crowns with snow flecks (the kit's
  winter look for them); flagged for the visual gate.
