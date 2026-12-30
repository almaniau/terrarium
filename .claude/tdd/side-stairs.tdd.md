# TDD evidence: stairs up a side ledge look like a way up

Source: the user, 2026-12-29, with a picture of their log steps from the side: "steps dont look like theyre going up to the cliff at all".

Why: from the side the top step stood 9 texels above the ground it led to, shut off by an outline, on a full wall. It read as a crate on the ledge.

The first redrawing took the wall away and put nothing in its place. The user: "They dont look realistic, how do they float up and keep themselves balanced and not unstable?" So each flight stands on the ground in its own way: an earth bank (log), a timber frame (plank), boulders (stone), brickwork on a footing (brick), and a planted bank (garden).

| What must hold | Test | First failed with |
|---|---|---|
| The top step lies level with the ledge and open to it, every step after is lower, and people are back on the ground just past the foot | `art/stairs.rs` `a_side_flight_begins_level_with_the_ledge_and_only_goes_down` | 9 above the ground |
| Under the ledge end, the middle, and the foot something stands on the ground, up to the steps, in every style and season | `art/stairs.rs` `a_side_flight_stands_on_the_ground_and_does_not_float` | Log, Spring: hangs in the air |
| People walk with the steps, without a jump, and nobody beside them is moved | `render/decor.rs` `whoever_climbs_stairs_goes_up_and_down_with_the_steps` | 0.56 tiles above the ledge |

What changed: the drawing of flights that go east or west, in all five styles, and how far people are moved on them. Those that go north or south, the rules, and the save are as before.

## Proof

- App: 749 pass. Clippy and fmt are clean. The sim was not touched, so its tests were not run again.
- Pictures (`TERRARIUM_ART=sides`): all five styles both ways, in snow, half built, with people on every step, and the user's own flight on a copy of their town.

## Gaps

- Not seen in a live window.
- The foot reaches 9 texels onto the tile south of it, so something standing there can cover its edge.
