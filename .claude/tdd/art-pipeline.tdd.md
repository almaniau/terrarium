# TDD evidence: A1 phase 2, the Aseprite asset pipeline

Branch `art-pipeline`, base `art-aseprite` at `d672d3a` (A1 phase 1, PR #16,
unmerged; its visual gate approved). User request: "Start Phase 2" (plan:
`.claude/plans/aseprite-art.plan.md`, phase 2).

## User journeys

1. As the artist, I want to open a building or tree in Aseprite, edit its
   pixels, export, and see my art in the game.
2. As the maintainer, I want the build to fail when hand-drawn art is stale,
   misnamed, the wrong size, or off-style, and the game to look the same
   wherever a frame is not hand-drawn.

## Task report

| Task | RED | GREEN |
|---|---|---|
| `art::assets`: parse and check exported families, draw hand-drawn frames with the bakes as fallback; style checks; `kit::tree_seed`; the atlas shows what the game draws (with the woods' three looks per tree); `--export-bakes DIR FAMILY...` | `4478880`: terrarium 309 passed, 14 failed (10 on `todo!()`, 3 on the missing tree looks, `export_bakes_flag` on "unknown argument") | `1d7b2d5`: terrarium 323, workspace 556 passed |
| Aseprite scripts (`scripts/art/import.lua`, `export.lua`, `import-art.ps1`, `export-art.ps1`); hut and pine imported and embedded | (scripts run by hand, below) | `9a498f3`: the embedded-asset tests now cover 2 families (32 frames) |

Two RED test mistakes were corrected in GREEN: a trunk probe on a texel the
canopy also covered, and a "wrong frame count" case whose sheet size
happened to match (4 frames of 4 is 16, as is 2 of 8).

## Test specification

| # | What is guaranteed | Test | Result |
|---|---|---|---|
| 1 | Slugs, frame names, and FNV-1a (published vectors) | `assets::slugs_and_frame_names` | PASS |
| 2 | A sheet reads back frame by frame and layer by layer, exactly; layers stack bottom first | `assets::a_sheet_reads_back_frame_by_frame_and_layer_by_layer` | PASS |
| 3 | A bad sheet is refused, saying why: wrong size, foot outside, a frame twice, no layer, bad hash, bad RON, not a PNG | `assets::a_bad_sheet_is_refused_with_a_reason` | PASS |
| 4 | Without assets, every building and tree (all species, seasons, stages, looks) is the bake | `assets::without_an_asset_the_bake_is_drawn` | PASS |
| 5 | An asset replaces the bake only for the frames it has (hut summer, pine "summer full 2") | `assets::an_asset_replaces_the_bake_frame_by_frame` | PASS |
| 6 | Each family has one frame size and foot; trees have trunk and canopy layers and 3 looks when in the woods | `assets::every_family_has_one_frame_size_and_foot` | PASS |
| 7 | Embedded assets are a family, with its size and foot, and name only real frames | `assets::embedded_assets_fit_their_family` | PASS |
| 8 | Embedded assets keep the style | `assets::embedded_assets_keep_the_style` | PASS |
| 9 | Embedded assets match the hash of their `.aseprite` source | `assets::embedded_assets_are_exported_from_their_current_source` | PASS |
| 10 | Every bake passes the style checks (the checks are calibrated on known-good art) | `assets::the_bakes_keep_the_style` | PASS |
| 11 | The checks catch black texels and a missing outline | `assets::style_checks_catch_black_and_a_missing_outline` | PASS |
| 12 | Tree seeds are the woods' seeds from W1 | `kit::tree_seeds_are_the_woods_seeds` | PASS |
| 13 | The atlas shows what the game draws (buildings, trees with layers), and the bakes without assets | `atlas::the_atlas_shows_what_the_game_draws` | PASS |
| 14 | Bakes export as frames for Aseprite (`frames.txt` and per-layer PNGs, exact pixels); non-families refused | `atlas::bakes_export_as_frames_for_aseprite` | PASS |
| 15 | `--export-bakes` needs a folder and a family; a following flag is read as a flag | `tests::export_bakes_flag` | PASS |

## Gates

- `cargo test --workspace --release --no-fail-fast`: 556 passed, 0 failed.
- `cargo clippy --workspace --all-targets --release -- -D warnings`: clean.
- `cargo fmt --all --check`: clean.
- `terrarium --bench 36000`: PASS; mean 737 us, p99 2809 us, catch-up 2.2 s;
  world hash `0x5D6C01DBE00FE15A`, unchanged.

## Pipeline checks (by hand)

- `scripts/import-art.ps1 -Family hut, pine` wrote both sources (8 frames,
  1 layer; 24 frames, 2 layers) and exported them.
- The atlas rendered before and after embedding the hut and pine is
  byte-identical (SHA-256 `63c2630d...`): the round trip through Aseprite
  is lossless.
- A second export leaves every PNG and RON byte-identical (deterministic).
- One pixel changed in `hut.aseprite` without exporting fails test 9 with
  "run scripts/export-art.ps1 after editing ...hut.aseprite"; restoring the
  file passes it.
- Found while running: `aseprite.exe` is a GUI program, so PowerShell's `&`
  returned before it finished (the first import ran after its temp folder
  was gone). Both scripts pipe its output so PowerShell waits and reads its
  exit code (-1 on a script error). `os.exit` is removed from Aseprite's
  Lua, so the scripts fail with `error()`.

## Deviations from the plan

- Manifests are RON written by an Aseprite Lua script, not Aseprite's JSON
  (`--data`): the game reads RON already, so no JSON crate was added.
- The style test is "no black and a dark outline on 40% of the edge", not
  "plum outline": trees outline in their darkest leaf color, and snow and
  lit stump tops make some edges light (the bakes' lowest share is 0.53).
- Phase 1's atlas missed the woods' second and third looks per tree and used
  other seeds for pine and birch; it now shows the game's trees (173 sprites).
