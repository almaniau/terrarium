# Plan: UI rework and environment art (with a zoom-out fix)

**Source**: user request 2026-12-11 ("plan for a ui rework ... and also environmental
art changes. I dont like how the art breaks down if you zoom too far out.")
**Folds in**: art phase 3 (world) and phase 4 (buildings and light) from
`next-steps.plan.md`.
**Complexity**: Large (7 milestones, each its own branch and PR).
**Status**: awaiting the user's confirmation. E1 was built. The UI steps U1 to U3 are
replaced by `ui-and-facing.plan.md` (2026-12-20).

## Requirements restated

1. Zooming out must stay pretty at every zoom level: no shimmer, no speckle
   noise, no 3 px dots standing in for people.
2. The world (ground, water, trees, buildings, light) moves to the pocket
   diorama style the user approved, matching the villagers' pixel size.
3. The UI (top bar, power bar, inspect panel, chronicle, mail, modals) stops
   being flat gray boxes and becomes part of the same hand-made world.
4. Unchanged: no sim changes (saves and determinism stay as they are),
   idle CPU under 5%, desktop mode at 15 fps, RAM under 150 MB, binary under
   30 MB, original art only.

## Why zooming out breaks down today (verified in code)

- `camera.rs:6`: `MIN_SCALE = 2.0` screen px per tile; terrain is baked at
  `TILE_PX = 8` (`paint.rs:8`), so far out each screen pixel stands for a
  4x4 block of texels.
- `chunks.rs:73`: below 8 px per tile the chunks switch to `Linear`
  filtering, but with no mipmaps. Linear only blends the nearest 2x2 texels,
  so most of the 4x4 block is skipped: speckles that crawl as the camera moves.
- Trees are single baked texels plus a highlight (`paint.rs`), so they turn
  into salt-and-pepper noise.
- `entities.rs`: below `DETAIL_SCALE = 5` villagers become 3 px squares, and
  buildings shrink to smudges.

## Patterns to mirror

| Category | Source | Pattern |
|---|---|---|
| Art data | `data/art/looks.ron`, `art/book.rs` | hand-placed text grids in RON, embedded with `include_str!`, checked by tests at load |
| CPU drawing | `art/canvas.rs` | draw into a CPU `Canvas`, unit-test pixels, upload once |
| Sprite packing | `art/sheet.rs` | bake once into a shared sheet, upload when dirty |
| Bake budget | `render/chunks.rs:63` | bake at most N chunks per frame, re-bake on world revision |
| Depth | `render/entities.rs` `depth_sort` | everything standing is y-sorted |
| UI layout | `ui.rs:163` `Layout` | pure layout math in rects, tested without a window |
| Review | `--shot PATH --at S`, `--art-shot` | PNG frames read back as images at each milestone |
| Tests | `#[cfg(test)] mod tests` per file | names state the guarantee; RED commit, GREEN commit, `.claude/tdd/*.tdd.md` |

## Milestones

### E1. Zoom levels that stay pretty (first: it is the complaint)

- Three detail tiers by zoom, cross-faded over a short band so there is no pop:
  - **Close** (12 px per tile and up): the full diorama.
  - **Middle** (5 to 12): the same sprites, with small particles and blinks
    switched off.
  - **Far** (below 5): a **map view**. One extra texture baked at 2 px per
    tile, downsampled with a box filter (true averaging, so no speckles) and
    then hand-styled:
    - forest areas merged into soft canopy blobs with a dark outline;
    - shorelines drawn as one clean line;
    - the town as a small hand-placed cluster of roofs;
    - villagers as a soft population marker, not dots.
- Chunk textures get a CPU box-filtered half-size level as well, used from 4
  to 8 px per tile, so no texture is ever shrunk by more than 2:1.
- `MIN_SCALE` rises from 2 to 3, since the map view covers the whole 256 x 256 world.
- Tests:
  - the box filter averages (it does not pick one texel);
  - which tier is used at a given scale, and that the cross-fade is continuous;
  - the map bake reads terrain regions correctly;
  - a "no speckle" metric: neighboring map pixels differ less than the
    raw-sampled terrain does.
- Visual review: `--shot` frames at 20, 8, 4, and 3 px per tile.

### E2. Ground in the diorama style (old phase 3, part 1)

- Re-bake terrain at 16 px per tile to match the villagers.
- Tile variants are hand-placed grids in `data/art/ground.ron` (grass, sand,
  soil, snow, rock, water), with 3 or 4 variants each, picked by a tile hash.
- Shores and biome edges get blended borders (autotiles); hills are shaded from
  elevation, lit from the top left.
- **Memory**: a 16 px chunk is 1 MiB, and all 64 chunks would be 64 MiB.
  Keep a cap of about 24 resident chunks (least recently used, evicted off
  screen), so terrain stays around 24 MiB.
- Tests: tile grids are valid, the variant pick is stable, autotile masks
  cover all 16 neighbor cases, eviction keeps the visible set.

### E3. Living ground: trees and water (old phase 3, part 2)

- Trees come out of the baked chunks and become y-sorted sprites from
  `data/art/trees.ron` (3 shapes, plus seasonal palettes for spring blossom,
  summer, autumn, and bare winter), with soft shadows, a crown that sways in
  the shared wind, and fruit trees.
- Grass tufts and flowers that sway; water shimmer, shore foam, and flowing
  rivers; drifting cloud shadows by day.
- Only on-screen props are drawn, through the depth list.
- Tests: tree placement matches the sim's forest tiles, sway stays within
  1 px, the prop budget per frame is capped.

### E4. Buildings and light (old phase 4)

- Hand-placed grids for the hut, farm, storehouse, well, and camp (fire and
  stockpiles), each with three construction stages.
- Door colors per owner, lit windows and chimney smoke at night, campfire
  sparks.
- Day, golden hour, and night come from the preview's light model (a
  multiply tint plus additive glow sprites), replacing the flat night
  rectangle (`main.rs`, `NIGHT_ALPHA`).
- Tests: every building has every stage, windows glow brighter than walls at
  night, no pure black.

### U1. UI kit: paper, wood, and icons

- `data/art/ui.ron` holds:
  - 9-slice panels (cream paper with a plum outline, rounded pixel corners, a
    wooden header strip, and a soft drop shadow);
  - buttons (normal, hover, pressed, off);
  - icons drawn on a 9 x 9 grid: heart, mail, leaf (influence), people
    (population), the five powers, and speed controls.
- The existing pixel font is kept, using integer scales via `ui_scale`.
- Tests:
  - 9-slice corners never stretch;
  - every icon is valid;
  - text on paper has a contrast ratio of at least 4.5:1;
  - layout rects still fit at the 1280 x 720 minimum.

### U2. The HUD and panels re-dressed

- **Top bar**: a small wooden sign showing the town name, people, a leaf with
  influence, and a mail icon with a badge.
- **Power bar**: five wooden cards, each with an icon, its cost, and a
  key-number tab; cards you can't afford read as faded rather than gray.
- **Inspect panel**: the villager's own portrait (their head from the
  look book at 3x, blinking), with hearts drawn as icons and needs drawn as
  small painted bars.
- **Chronicle**: a journal page. **Mail**: letters on paper with a stamp.
  **Daily card and modals**: postcards.
- Tests:
  - layout math for each panel;
  - the portrait uses the villager's variant;
  - the badge count caps at "9+";
  - hit-testing still matches the drawn rects.

### U3. Motion and polish

- Panels pop in and settle with `anim::pop`, and buttons squash a little when
  pressed.
- The mail badge wiggles once when new mail arrives, and gentle hover
  highlights are added.
- The desktop mode keeps the HUD hidden, as today.
- Tests: the animation curves are pure functions of time and stop moving
  after they settle, so an idle screen has no motion that costs CPU.

## Recommended order

E1 (the zoom complaint), then U1 and U2 (most visible to the player), then
E2, E3, and E4, and U3 last. Art phase 2 (villager activities, emotes,
idles, elders and children) is underway now and is independent of all of these.

## Risks

| Risk | Likelihood | Mitigation |
|---|---|---|
| 16 px terrain blows the RAM budget | Medium | resident-chunk cap with LRU eviction; measure RSS in `--bench` and F3 |
| Re-baking at 16 px causes frame hitches | Medium | keep the per-frame bake budget; bake the map view once and refresh per changed chunk |
| Cross-fading tiers costs CPU on the desktop | Low | the desktop camera sits in one tier; fades only while zooming |
| Hand-made art volume (ground, trees, buildings, UI) | High | one milestone at a time with a screenshot review; the user may touch up the grids |
| The UI rework breaks click targets | Medium | layout stays pure and tested; hit-tests come from the same rects |
| Looking like a specific existing game | Low | genre principles only; original palettes, shapes, and UI metaphors (paper, wood, postcards) |

## Validation (every milestone)

```bash
cargo test --workspace --release --no-fail-fast
cargo clippy --workspace --all-targets --release -- -D warnings
cargo fmt --all --check
./target/release/terrarium --bench 36000
./target/release/terrarium --window --shot out.png --at 4
```
