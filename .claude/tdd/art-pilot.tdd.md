# Evidence: A1 phase 3, the hand-drawn pilot (hut and pine)

Branch `art-pilot`, base `art-pipeline` (A1 phase 2, PR #17, unmerged). User
request: "Start phase 3" (plan: `.claude/plans/aseprite-art.plan.md`, phase 3).

This phase is art only: no code changed. The existing phase 2 tests are the
gate on the new art (freshness, family fit, style), plus the visual gate.

## What was drawn (through the Aseprite MCP, `draw_rows` per frame)

| Family | Frames | Texels | Change |
|---|---|---|---|
| pine | spring sapling, young, full 1 to 3 | 15 to 20 each | pale new growth on each bough's tips (lit `#b8dc6e`, shaded `#7fae55`) |
| pine | autumn young, full 1 to 3 | 8 to 12 each | cones among the lower boughs (`#6b4434` over `#a8694a`) |
| pine | winter sapling, young, full 1 to 3 | 15 to 40 each | an unbroken two-texel snow band down the lit slope, shaded snow (`#c9d8e6`) on the far side, a snow cap on the tip |
| hut | winter | 24 | icicles under the eave, snow on the foundation ledge |
| hut | spring, autumn, winter site | 7, 5, 77 | grass tufts and a flower; fallen leaves; snow on rafters, tie beam, lumber, and slab |

Summer, the stumps, and the built spring and autumn hut stay as baked.
The changes were planned on the exported sheets, previewed, then drawn into
the `.aseprite` sources; the re-exported sheets differ from phase 2's in
exactly the planned texels, all on the planned layer (canopy for the pine).

## Gates

- `cargo test --workspace --release --no-fail-fast`: 556 passed, 0 failed
  (the embedded-asset tests check the new art: exported from the current
  source, the family's size and foot, no black, a dark outline).
- `terrarium --bench 36000`: PASS; world hash `0x5D6C01DBE00FE15A`,
  unchanged (render only).
- No Rust changed, so clippy and fmt are as in phase 2.

## Visual gate

- `docs/art/pilot.png`: atlas rows for the hut and pine, before and after.
- In-game shot (seed 7, scratch save, `--zoom 48`): the game's light follows
  the real clock, so it was night; a new world has no huts yet, so only the
  winter pine shows. Finding: on snowy ground the winter pine's snow edge
  merges with the ground, so its lit side reads by the outline alone. This
  was true of the bake too; the wider band makes it a little stronger.

## Deviations from the plan

- The plan asked for a game shot before and after; only an after shot was
  taken, at night and without huts (above). The atlas crop is the gate.
