# TDD evidence: readable villagers

Branch `folk-readable`, base `main` (1e54ff8). User request: "/ecc:tdd-workflow
Make the villagers more readable as in they dont blend into the
background/environment. Myabe make them slightly bigger or whatnot".
No plan file; the journey below was derived during this run.

## User journey

As a player looking at my town at the start zoom, I want to spot every
villager at a glance in any season, so that I can follow what they do
without hunting for them among the grass, bushes, and trees.

## Diagnosis (before)

Measured against seed 7's camp at the start zoom (20 px a tile):

- **Clothes the color of the grass.** Two of the eight cloth swaps, plus the
  base shirts of Bram and Tove, sit 6 to 7 delta E (CIE76) from the
  summer grass: the same color at a glance. The far-off dot shirt 3 was
  1.5 from the grass.
- **Small.** An adult was 19 art pixels at 16 a tile, about 1.2 tiles, the
  size of a berry bush.
- **No grounding.** Trees and buildings cast shadows; villagers cast none.

## Changes

- Villagers are drawn 1.25 times the look book's size (`folk::ADULT_SIZE`),
  so an adult is about 1.5 tiles tall. They stay shorter than a hut. A
  child is 0.7 of an adult, as before.
- A soft plum shadow lies under the feet (`folk::shadow`), and along the
  body of a sleeper.
- Bram's shirt and cloth swap 3 are now rust (#c8693a / #9a4a2e). Tove's
  shirt and cloth swap 6 are now navy (#4a64b0 / #34488a). Far-off dot
  shirt 3 is now rust.

Rejected for now: a pale rim around each sprite. The plum outline already
separates the silhouette, and a rim would break the house style.

## Task report

| Task | Test target | RED (4f3ff52) | GREEN (d9c6f70) |
|------|-------------|---------------|-----------------|
| No grass-colored shirts in looks or swaps | `art::book::no_clothes_are_the_color_of_the_ground` | FAIL: "Bram 'c' [5e, 8c, 4a] is 7.0 from the ground" | PASS |
| No grass-colored far-off dot shirts | `render::entities::far_off_villagers_wear_no_grass_colored_shirts` | FAIL: "shirt 3 [5c, 9e, 4d] is 1.5 from the grass" | PASS |
| Size: 1.4 to 1.6 tiles, child 0.7, shorter than a hut | `render::folk::villagers_stand_a_little_taller_than_a_tile_and_shorter_than_a_hut` | todo!() panic | PASS |
| Soft shadow under the feet | `render::folk::every_villager_has_a_soft_shadow_under_their_feet` | todo!() panic | PASS |

Commands and results:

- RED: `cargo test --release -p terrarium` gave 336 passed, 4 failed. The
  two color tests failed on the real data; the size and shadow tests failed
  on their stubs.
- GREEN: `cargo test --workspace --release --no-fail-fast` passes:
  terrarium 340, core lib 76, and every integration suite.
- `cargo clippy --workspace --all-targets --release -- -D warnings` is clean.
- `cargo fmt --all --check` is clean.
- `./target/release/terrarium --bench 36000` passes. The world hash is
  0xB4D373D7222DCB84, unchanged (render and art data only). Tick mean was
  736.5 us and p99 2335.4 us.

## Test specification

| # | What is guaranteed | Test | Type | Result |
|---|--------------------|------|------|--------|
| 1 | Every shirt color ('c' and 'C') of every look and every cloth swap is at least 24 delta E from every season's grass and tufts | `no_clothes_are_the_color_of_the_ground` | unit, data | PASS |
| 2 | The 8 dot colors used for far-off villagers are at least 24 delta E from spring, summer, and autumn grass and tufts | `far_off_villagers_wear_no_grass_colored_shirts` | unit, data | PASS |
| 3 | An adult is 1.4 to 1.6 tiles tall; a child is 0.7 of an adult; an adult is shorter than the summer hut sprite | `villagers_stand_a_little_taller_than_a_tile_and_shorter_than_a_hut` | unit | PASS |
| 4 | The shadow is centered under the feet, 50 to 90% of the sprite's width, at most half as tall as wide and at least one art pixel tall, with opacity 0.2 to 0.4; it scales with zoom; a sleeper's lies to the left and is at least 1.5 times as long | `every_villager_has_a_soft_shadow_under_their_feet` | unit | PASS |
| 5 | The sim is untouched | `terrarium --bench 36000` world hash | bench | PASS |

## Coverage and known gaps

- Drawing the shadow ellipse in `entities::draw` needs a GPU context and is
  not unit tested. Its geometry (`folk::shadow`) is, and the game shots
  show the result.
- Winter: white elder hair and pale clothes sit on white snow. The plum
  outline, skin, and shadow carry them, as the winter panel shows. No color
  rule covers snow, because pale-on-snow is the outline's job.
- The dot-shirt test leaves out winter: white dot 7 stands on snow. Dots
  appear only when the sprite sheet is full.

## Visual gate

`docs/art/folk-readable.png`, seed 7's camp:

- Top row at the start zoom (20 px a tile): before, after in summer, and
  after in winter.
- Below: the camp close up at 48 px a tile.

All game shots used a scratch `--save`.

## Follow-up: the idle bob

User report: "the idle on the villagers unattaches their head from their
body, it should instead remain on the body but bob down instead."

- **Cause.** An out-breath (`Pose::breath` = 1) lowered only the head one
  row, over the top of the shirt, so the head moved on its own like a
  bobblehead.
- **Fix.** Head and body dip one row together, and the legs stay planted:
  the body covers the top leg row. `Look::draw` does it for the atlas and
  previews. `Folk` bakes an out-breath lower half for each walk frame
  (8 parts a variant, up from 5) and picks it by the pose.

| Test | RED | GREEN |
|------|-----|-------|
| `art::book::a_breath_lowers_head_and_body_one_row_and_the_feet_stay` (every look: rows 0 to 15 shift down one, top row empties, bottom row unchanged) | FAIL: "Pip at (1, 14)", the seam between head and body | PASS |
| `render::folk::a_breath_dips_the_body_with_the_head_and_keeps_the_feet` (the baked lower half) | FAIL: slot not baked | PASS |
| `render::folk::a_variant_is_baked_once` (now 8 parts, 16 with the elder) | FAIL: 5 != 8 | PASS |

- RED: terrarium 338 passed, 3 failed.
- GREEN: terrarium 341 passed and the workspace is green.
- Clippy and fmt are clean.
- Bench passes and the world hash is unchanged (0xB4D373D7222DCB84).
- `a_town_fits_on_the_sheet` still passes with 500 villagers.

