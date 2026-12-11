# TDD evidence: living art, phase 0 (pocket diorama style sample)

Branch `art-phase0`, base `main` at `89c5966` (PR #7 merged first, as the
approved plan said). Source plan: the "living art" plan approved in session
("Idea is good, lets continue with it.") after a browser sketch of the
pocket diorama style; no `*.plan.md` file. Defaults taken: one variant (the
approved pixel direction) rather than two, sprites as text grids in RON
rather than PNG sheets, no shaders yet.

## User journeys

1. As a player, I want villagers with personality, so that I can tell Pip,
   Rook, and Mabel apart at a glance.
2. As a player, I want a world that breathes, so that leaving the game on my
   desktop feels alive, not like a still picture.
3. As a player, I want day, golden hour, and night to feel different, with
   warm light inside at night.
4. As the developer, I want art that is hand-placed and checked by tests, so
   that new looks cannot break silently.
5. As the reviewer, I want to see the style without playing, so that I can
   approve it from a PNG.

## Task report

| Task | Summary | RED | GREEN |
|---|---|---|---|
| Canvas | RGBA buffer with clipping, blending, discs, ovals, multiply, add, glow, nearest scaling | 12 tests panic on `todo!()` | pass |
| Sprite grids | text grids, ragged and unknown-color errors, masks | 5 tests panic | pass |
| Look book | `data/art/looks.ron`, three villagers, faces with blink frames | 10 tests panic | pass |
| Animation | walk cycle, step bob, blink, wind, sway, breath, bubble pop, ping-pong | 7 tests panic | pass |
| Style sample | scene, lights, walker on the path, PNG export | 9 tests panic | pass |
| Flags | `--art-preview`, `--art-shot`, `--at`, `--light` | 1 test: "unknown argument: --art-preview" | pass |

Commands: `cargo test -p terrarium --release` (RED: 134 passed, 44 failed,
all 44 new; GREEN: 178 passed), then the full gates below.

## Test specification

| # | What is guaranteed | Test | Type | Result |
|---|---|---|---|---|
| 1 | Drawing outside the canvas is ignored, never a panic | `canvas::put_ignores_points_outside`, `rect_fills_only_its_area_and_clips` | unit | PASS |
| 2 | Discs are symmetric; blending, multiply, and glow behave as light does | `canvas::*` (12) | unit | PASS |
| 3 | Sprites reject ragged rows and name a character with no color | `sprite::*`, `book::a_ragged_row_is_reported`, `a_character_without_a_color_is_reported`, `an_unknown_face_is_reported` | unit | PASS |
| 4 | Every villager is 14 x 19 and has three leg frames | `book::every_sprite_has_the_standard_shape` | unit | PASS |
| 5 | Villagers have distinct silhouettes (at least 6 pixels apart) | `book::silhouettes_are_distinct` | unit | PASS |
| 6 | No pure black; outlines are dark and carry a hue | `book::outlines_are_warm_not_black_or_gray`, `preview::daylight_has_no_pure_black` | unit | PASS |
| 7 | Blinking only touches the eye rows; a breath lowers the head one row; seated villagers hide their legs | `book::blinking_only_touches_the_eyes`, `a_breath_lowers_the_head_one_row`, `seated_villagers_hide_their_legs` | unit | PASS |
| 8 | Walk cycle, blink length, wind, sway, breath, and bubble pop stay within 1 pixel of motion | `anim::*` (7) | unit | PASS |
| 9 | A moment always renders the same; the scene is opaque and 200 x 130 | `preview::a_moment_always_looks_the_same`, `render_fills_the_scene` | unit | PASS |
| 10 | At least 40 pixels change in a quarter second | `preview::the_scene_is_alive` | unit | PASS |
| 11 | Night is darker, golden hour warmer, lit windows outshine the wall, day glass is sky blue | `preview::night_is_darker_and_golden_hour_is_warmer`, `windows_glow_at_night` | unit | PASS |
| 12 | The walker stays on the footpath | `preview::the_walker_stays_on_the_path` | unit | PASS |
| 13 | `--art-shot` writes a PNG of the scaled size | `preview::shot_writes_a_scaled_png` | integration | PASS |
| 14 | Flags parse; bad light, time, or a missing path are errors | `tests::art_sample_flags` | unit | PASS |

## Gates (after GREEN)

- `cargo test --workspace --release --no-fail-fast`: every binary ok (178 app,
  49 core unit, and all integration suites).
- `cargo clippy --workspace --all-targets --release -- -D warnings`: clean.
- `cargo fmt --all --check`: clean.
- `terrarium --bench 36000`: PASS on both targets. The sim is untouched;
  world hash `0xF658E5615CD7851C`.
- Render cost: about 86 us per frame in release (a throwaway timing test,
  not committed).

## Visual review (exported frames, read back as images)

Problems found by looking, and fixed before the GREEN commit:
- Mabel read as a floating bald head: the seat hid her body and her glasses
  were solid dark squares. Redrawn with a cloud of white curls and thin round
  frames, and the bench widened and lowered so her cardigan and book show.
- Golden hour turned the grass olive. A lighter rosy tint keeps it fresh.
- The dozing "z" read as an "I". Now a 4 x 4 z.
- A pink speck by Rook's head looked like a stray flower; a flower bed was
  moved for it, but the speck was the butterfly flying past at that moment.
  The move is harmless and was kept.

## Known gaps

- The world itself still uses the old flat art; later phases move it over.
- Taste is the user's call: the gate for this phase is the user looking at
  `--art-preview` or `docs/art/sample-*.png`.
- The windowed preview loop (`preview::run`) is not unit-tested; it only
  uploads the tested canvas to a texture.
