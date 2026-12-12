# TDD evidence: A1 phase 4, Aseprite animations

Branch `art-anim`, base `art-pilot` (A1 phase 3, PR #18, unmerged). User
request: "/ecc:tdd-workflow good to continue" after the pilot (read as the
pilot's visual gate passing and a go for phase 4; not a merge approval).
Plan: `.claude/plans/aseprite-art.plan.md`, phase 4.

## Scope (and how it differs from the plan)

The plan listed villager walk and idle, chimney smoke, the campfire, and the
canopy sway. Found in the code: chimney smoke did not exist; the campfire was
4 baked frames at 8 fps; the canopy already sways by its own layer (phase 2);
villagers are grid looks with color swaps (`art/book.rs`) that the asset
format cannot express. Done here: animations in the asset format, the
campfire as an Aseprite animation, and new hand-drawn chimney smoke.
Villager animation is left for a phase that adds color swaps to assets.

## User journeys

1. As the artist, I want to tag a run of frames in Aseprite, set their
   durations, export, and see the animation play in the game at that pace.
2. As a player, I want huts to feel lived in: smoke curling from each
   chimney, the campfire flickering as before.
3. As the maintainer, I want bad animation data refused with a reason, and
   the game unchanged where nothing is drawn.

## Task report

| Task | RED | GREEN |
|---|---|---|
| `anim::frame_at`; manifest `durations` and `anims`, checked; `Asset::anim`; `Assets::campfire` (bake fallback at `FIRE_MS`) and `Assets::smoke` (no bake); campfire a family that exports as an animation; atlas shows both; `HUT_CHIMNEY` and `smoke_foot`; renderer plays both | `b53a27a`: terrarium 317 passed, 13 failed (9 on `todo!()`, the campfire not a family, the missing assets, a bad animation accepted) | `42a7635`: terrarium 330, workspace 563 passed |
| Lua: export names animation frames "<tag> N" and writes durations and anims; import makes one tag and durations from an `anim` line | (run by hand, below) | `42a7635` |
| `campfire.aseprite` imported from the bake; `smoke.aseprite` drawn through the MCP (create_canvas, add_frames, set_tag, create_slice, draw_rows) | | `42a7635` |

## Test specification

| # | What is guaranteed | Test | Result |
|---|---|---|---|
| 1 | A frame shows for its duration; the loop wraps, also before 0 s; no frames or no time gives the first | `anim::frames_follow_their_durations_and_loop` | PASS |
| 2 | 125 ms frames are exactly the old `(t * 8) % 4` flicker | `anim::eight_frames_a_second_is_the_old_campfire_flicker` | PASS |
| 3 | An animation reads back with its frames in order and its timing | `assets::animations_read_back_with_their_timing` | PASS |
| 4 | Refused with a reason: a range outside the frames or backwards, durations missing or miscounted, a 0 ms frame, a frame not named "<tag> N" | `assets::a_bad_animation_is_refused_with_a_reason` | PASS |
| 5 | Without assets the campfire is the bake at 125 ms a frame, and there is no smoke | `assets::without_an_asset_the_campfire_burns_as_baked_and_there_is_no_smoke` | PASS |
| 6 | The game embeds a campfire at the old pace and smoke of the right size and foot that moves | `assets::the_game_has_a_hand_drawn_campfire_and_chimney_smoke` | PASS |
| 7 | Animated families have one animation over every frame and a duration per frame; smoke fits its size and foot | `assets::embedded_assets_fit_their_family` | PASS |
| 8 | The campfire is a family (with the kinds and species) | `assets::every_family_has_one_frame_size_and_foot` | PASS |
| 9 | Smoke keeps the style without an outline; others still need one | `assets::embedded_assets_keep_the_style`, `assets::style_checks_catch_black_and_a_missing_outline` | PASS |
| 10 | The atlas shows the campfire and smoke frames the game plays; the bakes have no smoke | `atlas::the_atlas_shows_what_the_game_draws`, `atlas::the_atlas_holds_one_cell_per_sprite` | PASS |
| 11 | The campfire exports as an animation (`anim burn 00 03 125 125 125 125`); piles and smoke are refused | `atlas::bakes_export_as_frames_for_aseprite` | PASS |
| 12 | Every finished hut the game draws has its chimney top at `HUT_CHIMNEY`; smoke stands just above it | `structures::smoke_rises_from_the_top_of_every_hut_chimney` | PASS |

## Gates

- `cargo test --workspace --release --no-fail-fast`: 563 passed, 0 failed.
- `cargo clippy --workspace --all-targets --release -- -D warnings`: clean.
- `cargo fmt --all --check`: clean after `cargo fmt`.
- `terrarium --bench 36000`: PASS; mean 734 us, p99 2614 us; world hash
  `0x5D6C01DBE00FE15A`, unchanged (render only).
- Coverage: not measured (no coverage tool in this workspace); every new
  function and each refusal path has a test above.

## Pipeline checks (by hand)

- `import-art.ps1 -Family campfire` wrote a 4-frame source with one `burn`
  tag at 125 ms; its export reads back as the bake (test 6 passes on it).
- Re-exporting the hut and pine adds `durations` and an empty `anims` to
  their manifests; their sheets are byte-identical.

## Visual gate

- `docs/art/smoke.png`: smoke over the summer and winter hut, six frames,
  placed with the game's chimney math (a composite of the exported sheets:
  a new world has no huts, and the game's light follows the real clock).
- Finding: over snowy ground the light smoke has little contrast.
