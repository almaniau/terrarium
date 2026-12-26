# Next steps (updated 2026-12-11)

## Where things stand
- M7 Neighbors is merged (PR #7, main at `89c5966`).
- The user rejected both earlier styles and approved the "pocket diorama" direction
  (research-based, cozy life-sim principles, hand-placed pixel art). Phase 0, the
  style sample, is on branch `art-phase0`: `docs/art/STYLE.md`, `data/art/looks.ron`,
  `crates/terrarium/src/art/`, `--art-preview` and `--art-shot`. Evidence report:
  `.claude/tdd/art-phase0.tdd.md`.
- Next: the user reviews `--art-preview`; then phase 1 (pipeline: atlas, anims data)
  and phase 2 onward move the real world to this style (three-quarter view, y-sorted
  sprites, trees out of the baked chunks, villager looks per personality).
- Approved spec changes: hand-placed grids in `data/art/` (done in SPEC), small
  shaders allowed later, three-quarter view.

## Plan 1 (superseded): Living art, first draft
- **Style decision: superseded by the pocket diorama direction above.**
  - Recommended: chunky pixel art.
  - Alternative: smooth painted. Shown in a side-by-side animated preview.
- **Defaults proposed:**
  - 16 pixels per tile (8 today);
  - drawing stays on the CPU, with no custom shaders;
  - phases ship one at a time, each with a screenshot review.
- **Constraints:** no sim changes (saves and determinism unaffected); idle CPU under 5%; the desktop view at 15 fps; binary under 30 MB; RAM under 150 MB.
- **Phases:**
  - **A, foundations:** a style guide in code, a sprite builder drawing on the CPU into one combined texture at startup, animation helpers (sway, bob, blink, easing, timing seeded per entity), a capped particle pool, and a render-time readout in F3.
  - **B, world:** hill shading from elevation, blended shore edges, separate swaying trees with shadows, grass and flowers that sway, water shimmer and flowing rivers, shore foam, cloud shadows, colored day and night light, and ambient birds, butterflies, and fireflies.
  - **C, villagers:** a larger body (hair, eyes that blink, arms), a 4-frame walk, an animation per task, emotes and chat bubbles, idles per personality, and child and elder variants.
  - **D, buildings:** construction stages, windows lit at night, chimney smoke, growing crops, a well and storehouse with details, campfire sparks, and door colors per owner.
  - **E, powers and desktop:** on-screen effects for each power, gentle desktop motion, and a performance pass.
- **Where the code is today:**
  - `render/paint.rs` (8 px tiles baked into chunk textures, CPU-drawn and unit-tested);
  - `render/entities.rs` (rectangle sprites, a 2-frame walk);
  - `main.rs:~819` (flat night overlay).

## Plan 2: M8 Seasons (after living art)
- **Weather:** a pure function of seed, game day, and hour, so nothing is saved. Clear, cloudy, rain, snow (winter only), storm, rainbows, and shooting stars.
- **Critters:** about 40 entries in `data/critters.ron`, by month, hour, weather, and terrain, with the hemisphere flipping them. Click one to record it in your field notes (panel on key J).
- **Festivals** on real dates (`data/festivals.ron`), with original names.
- **Weekly traveler** on Saturday: a visitor outside the population cap, with 3 offers paid in influence.
- **Save v9:** field notes, the last festival held, and the traveler's last sale. The v8 body is frozen in `save/v8.rs`.
- **Defaults proposed:**
  - weather has light effects (rain helps growth, storms keep villagers home);
  - no "Call rain" power yet (deferred to M9);
  - about 40 critters.

## Later
- **M9 Cozy town:** decorations from a data catalog paid with influence, a cozy rating of 1 to 5 stars, move-ins and move-outs, and possibly weather powers.
- **M10 Polish and release:**
  - a first-run welcome;
  - a balance pass, including the older bias where skipped days are more generous than lived ones (see the M7 report);
  - optional ambient sound;
  - Explorer-restart recovery, monitor choice, and wallpaper mode on macOS and Linux;
  - release builds for Windows, macOS, and Linux.
