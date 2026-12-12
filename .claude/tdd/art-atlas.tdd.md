# TDD evidence: A1 phase 1, the sprite atlas

Branch `art-aseprite`, base `props-v1` at `b64515e` (W1c, PR #15, unmerged).
User request: "Yes, start Phase 1" (plan: `.claude/plans/aseprite-art.plan.md`,
confirmed in chat on 2026-12-11).

## User journeys

1. As the art reviewer, I want every sprite on one sheet, so I can judge the
   whole art set at once.
2. As the artist redrawing sprites in Aseprite, I want each sprite's size,
   ground line, and foot visible, so a hand-drawn sprite can match it.

## Task report

| Task | RED | GREEN |
|---|---|---|
| `art::atlas`: entries, layout, render, shot; `--atlas PATH [--scale K]`; `font::glyph` | `bd43cfd`: terrarium 300 passed, 8 failed (7 on `todo!()`, `atlas_flags` on "unknown argument: --atlas") | `56f063c`: terrarium 308, workspace 541 passed |
| Review of the first render: the foot tick crowded the label | (visual) | `bb52f2d`: tick a full pad above the label; atlas tests still pass |

## Test specification

| # | What is guaranteed | Test | Result |
|---|---|---|---|
| 1 | One cell per baked sprite (149): 32 buildings, 64 trees, 4 fire frames, 9 piles, 24 villager frames, 11 prop frames, 5 emotes; names unique; feet inside; none blank | `atlas::the_atlas_holds_one_cell_per_sprite` | PASS |
| 2 | Cells never overlap, stay on the image, and hold their whole sprite | `atlas::cells_never_overlap_and_stay_on_the_image` | PASS |
| 3 | The image ends one margin past the last cells; doubling the scale doubles the page | `atlas::the_image_size_matches_the_grid_and_the_scale` | PASS |
| 4 | Every opaque texel is drawn as a K x K block of its exact color | `atlas::each_sprite_is_drawn_whole_in_its_cell` | PASS |
| 5 | A row's sprites share a ground line through the foot texel; rows run down the page in order | `atlas::sprites_in_a_row_stand_on_one_ground_line` | PASS |
| 6 | Each label is written under its sprite, ink pixels equal to its glyph bits x scale squared | `atlas::every_label_is_written_under_its_sprite` | PASS |
| 7 | The PNG has the layout's size and reads back right side up through macroquad's decoder, without a window | `atlas::the_atlas_writes_a_png_of_its_size` | PASS |
| 8 | `--atlas` needs a path; `--scale` takes 1 to 16 | `tests::atlas_flags` | PASS |

## Gates

- `cargo test --workspace --release --no-fail-fast`: 541 passed, 0 failed.
- `cargo clippy --workspace --all-targets --release -- -D warnings`: clean
  (it caught `kit::SPECIES` and `kit::STAGES` still test-only; both are now
  public consts).
- `cargo fmt --all --check`: clean.
- `terrarium --bench 36000` (rebuilt binary): PASS; mean 657 us, p99 2271 us,
  catch-up 2.2 s; world hash `0x5D6C01DBE00FE15A`, the same as the binary
  before the change. Render only: no `terrarium-core` file changed.

## Visual review

- `docs/art/atlas.png` (4x, 2244 x 2792). Renders take 0.1 s at 4x and 0.3 s
  at 8x (4488 x 5584, 673 KiB); the default is 4x so the sheet fits a screen
  (the plan said 8).
- Finding in the existing art, not changed here: hut, barn, and store sites
  are one sprite, identical in every season.
- Phase 2 note: macroquad's `Image::from_file_with_format` decodes PNGs
  headless (test 7), so the asset loader needs no new dependency.
