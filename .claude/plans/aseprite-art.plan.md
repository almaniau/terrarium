# Plan: Aseprite art pipeline (A1)

**Source**: conversation of 2026-12-11 (no PRD). The user asked for tools to
"animate and create art more effectively"; Aseprite was built from source and
the aseprite MCP server installed for this project.
**Branch**: new branch `art-aseprite` off `props-v1` (W1c, PR #15, unmerged).
**Complexity**: Medium (about 3 sessions).

## Gates before any work

- [ ] An explicit yes from the user to start this milestone (memory:
      merge-only-on-yes). W1 #13, W1b #14, and W1c #15 still await visual
      verdicts; ask about them first, merge nothing without a yes.
- [ ] The `aseprite` MCP tools are loaded in the session (`claude mcp get
      aseprite` shows Connected). Never call `start_preview_server`; treat
      `run_lua_script` like a shell command.

## Summary

Keep the code-drawn art as the default and add hand-drawn sprites authored in
Aseprite, one sprite family at a time. Phase 1 gives a review tool that needs
no new dependencies; Phase 2 the asset pipeline; Phase 3 a pilot (hut and
pine) drawn through the MCP and touched up by the user; Phase 4 animations.

## Patterns to mirror

| Category | Source | Pattern |
|---|---|---|
| Art types | `crates/terrarium/src/art/canvas.rs` | `Canvas` with `put`, `rect`, `draw`, `scaled`, `rgba`; `Rgb` triples |
| Sprite bakes | `art/buildings.rs::bake`, `art/kit.rs::bake_tree` | pure fns returning `BuildingArt { canvas, foot }` / `TreeArt { canvas, trunk, foot }` |
| Packing | `art/sheet.rs` | shelf-packed sheet with a 1 px `GAP` |
| Text sprites | `art/sprite.rs` | hand-placed grids with a palette |
| PNG out | `art/preview.rs::save_png` | hand-rolled PNG writer, no image crate |
| CLI flags | `main.rs` `USAGE`, `--art-shot`, `--shot` | flag parsing plus usage text |
| Tests | `#[cfg(test)] mod tests` in each art file | behavior named as a sentence; asserts with measured values in the message |
| Style rules | `docs/art/STYLE.md` | plum outline `#3b2a35` (never black), lit from the upper left, fronts even, pines shaded per tier |

## Phase 1: the sprite atlas (no new tools)

- **Action**: `terrarium --atlas out.png [--scale K]` writes every building
  (built and site), tree (species x season x stage), campfire frame, pile
  level, and villager frame on one labeled grid at K x (default 8), then exits.
- **Tests**: the atlas holds one cell per sprite listed; cells never overlap;
  the image size matches the grid.
- **Validate**: `cargo test -p terrarium --release atlas`; view the PNG.

## Phase 2: the asset pipeline

- **Action**:
  1. `assets/art/<family>.aseprite` sources (committed), exported with the
     Aseprite CLI (`--batch --sheet --data --format json-array`, one tag per
     season or animation) to `assets/art/<family>.png` + `.json` (committed,
     so the game builds without Aseprite).
  2. A loader decodes the PNG (check first whether macroquad 0.4.16's
     `Image::from_file_with_format` works headless in tests; otherwise add a
     small decoder crate, and ask before adding a dependency) into `Canvas`
     with the foot anchor from a slice or the JSON.
  3. Each family picks hand-drawn art when its asset exists, else the bake.
  4. A script `scripts/export-art` reruns the export for every source.
- **Tests**: every exported sprite keeps the plum outline and no black;
  sizes and feet match the footprint (huts 2 x 2 tiles, a well 1); a missing
  asset falls back to the bake; the exported PNG is up to date with its JSON.
- **Validate**: workspace tests, clippy `-D warnings`, fmt, bench (render
  only, so the sim and golden hash should not move).

## Phase 3: the pilot (hut and pine)

- **Action**: draw the hut (4 seasons, site frame) and the pine (4 seasons x
  stages) in Aseprite through the MCP, matching `STYLE.md` and the current
  sizes; the user then opens the same `.aseprite` files and touches up pixels.
- **Visual gate**: atlas plus a game shot at `--zoom 48`, before and after,
  sent to the user. Merge nothing without a yes.

## Phase 4: animations

- **Action**: villager walk and idle, chimney smoke, campfire, and the canopy
  sway as tagged Aseprite animations, played by the existing time helpers in
  `art/anim.rs` (pure functions of time, so frames stay deterministic).

## Validation (every phase)

```bash
cargo fmt --all
cargo clippy --workspace --all-targets --release -- -D warnings
cargo test --workspace --release --no-fail-fast
./target/release/terrarium --bench 36000
```

Game shots: always `--save` a scratch copy, never `%APPDATA%/Terrarium/world.sav`.

## Risks

| Risk | Likelihood | Mitigation |
|---|---|---|
| Hand-drawn and code-drawn art drift apart in style | Medium | shared palette, the atlas review, STYLE.md rules as tests |
| Two pipelines add upkeep | Medium | convert one family at a time; the bake stays as fallback |
| PNG decoding needs a new dependency | Low | try macroquad first; ask before adding a crate |
| MCP Lua runs with full file access | Low | only scripts I write; no preview server |
| Exported files fall out of step with sources | Medium | export script plus a freshness test |

## Acceptance

- [ ] Phase 1 atlas merged after a yes
- [ ] Hut and pine drawn in Aseprite, touched up by the user, passing the visual gate
- [ ] All gates pass; STYLE.md and SPEC updated; TDD evidence in `.claude/tdd/`
