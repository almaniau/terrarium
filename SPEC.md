# SPEC: Living World Desktop Simulation (working title "Terrarium")

## 1. Vision

A lightweight, native desktop god-game. The player is NOT a character in the world. The player is an unseen overseer who shapes conditions (land, resources, weather, gifts) while autonomous villagers live, build, and grow a civilization on their own.

Inspirations: Animal Crossing (persistent real-time world, slow daily growth, cozy tone, reasons to check in daily) and Civilization (settlements, tech eras, expansion). The world must feel alive and keep developing across days and weeks of play.

## 2. Hard constraints

| Area | Requirement |
|---|---|
| Platform | Native desktop app, single executable, runs offline. Must build on Windows, macOS, and Linux. |
| Performance | Idle CPU under 5% on a mid-range laptop. RAM under 150 MB at 500 villagers. Launch to playable under 2 seconds. |
| Frame pacing | Render capped at 60 FPS. Drop to 5 FPS when the window is unfocused. Fully pause rendering when minimized (simulation keeps ticking at low rate). |
| Simulation | Fixed-timestep simulation, decoupled from rendering. Deterministic given a seed (same seed + same player actions = same world). |
| Size | Release binary under 30 MB. No runtime installs required for the player. |
| Assets | All art generated procedurally or drawn in code (tiles, sprites as simple shapes/pixel patterns). No third-party or copyrighted assets. |
| Save | Autosave every 60 seconds and on exit. Single versioned save file with migration support. Corrupt-save recovery via a rolling backup. |

## 3. Tech stack (default, confirm in planning)

- Language: Rust (stable).
- Rendering/input/window: `macroquad` (tiny binary, no engine install, cross-platform).
- Serialization: `serde` + `bincode` (save files), `ron` or TOML for tunable game data.
- Noise for world gen: `noise` crate.
- Architecture: plain data-oriented structs (Vec-of-structs or struct-of-arrays). Avoid a full ECS framework unless profiling justifies it.

Alternatives the planner may propose if it has a strong reason: Godot 4 (GDScript), Love2D (Lua). Justify any change against Section 2.

## 4. Core loop

1. World is procedurally generated from a seed: terrain (water, sand, grass, forest, hills, mountains), rivers, resource deposits.
2. A small band of villagers spawns. They run on their own needs-based AI.
3. The player observes, zooms, pans, and intervenes with "influence" (a regenerating resource).
4. Villagers gather, build, farm, reproduce, form settlements, discover tech, and expand.
5. The world keeps evolving in real time. Coming back after a break shows visible change.

## 5. Systems

### 5.1 Time
- Real-time clock tied to the system clock (Animal Crossing style). One in-game day = configurable real minutes (default 20).
- Seasons cycle (spring, summer, autumn, winter) and affect crops, weather, and villager behavior.
- Offline progression: on launch, simulate elapsed time in fast-forward with a cap (default 24 in-game days) and show a "While you were away" summary.

### 5.2 World
- Tile grid, default 256x256, chunked for culling and dirty-region rendering.
- Terrain can change: forests regrow, rivers can flood, land erodes slowly, farmland expands.

### 5.3 Villagers
- Individual agents with name, age, traits (2 to 3 from a pool), needs (food, rest, shelter, social), and a current job.
- Utility-based AI: score candidate actions each decision tick, pick the best. Decisions run at a lower frequency than movement (staggered across agents to spread CPU load).
- Life cycle: birth, aging, relationships, death. Family lineage tracked.
- Pathfinding: A* on the tile grid with a path cache and a per-tick budget.

### 5.4 Settlements and progression
- Settlement tiers: Camp, Hamlet, Village, Town, City. Unlocked by population and buildings.
- Buildings placed by villagers (not the player): huts, farms, storehouses, workshops, wells, roads, walls, temples, markets.
- Tech eras: Stone, Bronze, Iron, Medieval, Early Industrial. Discovery driven by population, specialized workers, and resources.
- Multiple settlements can emerge and trade. Late game: optional rivalry or alliance between settlements.

### 5.5 Player influence (no avatar)
Spend influence points (regenerate over time, more with population) on:
- Terraform: raise or lower land, plant forest, create a spring or pond.
- Weather: call rain, end a drought, calm a storm.
- Gifts: drop a resource cache, inspire an invention, bless a harvest.
- Events: send a wandering traveler (new villager), reveal a resource deposit.
- Light touch: name villagers and settlements, mark favorites to follow.

No direct control of villagers. Influence nudges; villagers decide.

### 5.6 Events
- Random and seasonal events: festivals, births, droughts, wildfires, discoveries, migrations, disease (non-graphic).
- Event frequency scales with world size. Tunable in data files.

### 5.7 Chronicle
- Auto-generated history log: founding of settlements, notable villagers, disasters, inventions, era changes.
- Viewable in-game as a scrollable timeline. This is the "story" the player reads when checking in.

## 6. UI and controls

- Camera: mouse drag or WASD to pan, scroll to zoom, double-click to center.
- Click a villager or building to inspect (small side panel).
- Bottom bar: influence powers. Top bar: date, season, population, era, influence.
- Speed controls: pause, 1x, 2x, 4x.
- Overlays toggle: resources, happiness, territory.
- Cozy, readable art style. Soft palette. Day/night tint.

## 7. Performance plan

- Fixed sim tick (default 10 Hz). Interpolate rendering between ticks.
- Spatial hash grid for neighbor queries.
- Stagger expensive work (AI decisions, pathfinding) across ticks with per-tick budgets.
- Render only visible chunks. Cache static terrain chunks to textures; redraw only dirty chunks.
- Batch draw calls. No per-frame heap allocation in the hot loop.
- Built-in debug overlay (F3): FPS, tick time, agent count, memory.
- Headless benchmark mode: `--bench` runs N in-game days with 500 villagers and reports tick timings.

## 8. Project structure (suggested)

```
src/
  main.rs          # window, main loop, frame pacing
  sim/             # world, time, villagers, ai, settlements, tech, events
  worldgen/        # seeded terrain generation
  render/          # chunk cache, sprites, overlays, ui
  player/          # influence powers, input
  save/            # serialization, versioning, backups
  chronicle/       # history log
data/              # tunable values (balance, events, buildings, tech tree)
tests/
```

## 9. Milestones (build in this order, each one playable)

1. **M1 Skeleton:** window, camera, seeded terrain gen, chunked rendering, debug overlay, save/load.
2. **M2 Life:** villagers with needs, utility AI, gathering, simple huts, day/night, seasons.
3. **M3 Player:** influence system and first 5 powers.
4. **M4 Growth:** settlements and tiers, more buildings, births/deaths, chronicle.
5. **M5 Persistence:** real-time clock, offline catch-up, "While you were away" summary.
6. **M6 Civilization:** tech eras, multiple settlements, trade, events.
7. **M7 Polish:** balance pass, performance pass against Section 2 targets, release builds for all 3 OSes.

## 10. Quality gates (every milestone)

- Unit tests for sim logic (needs, AI scoring, worldgen determinism, save round-trip).
- Determinism test: same seed + same inputs produce identical world hash after N ticks.
- Benchmark run must meet Section 2 targets before the milestone is marked done.
- Code review pass before moving on.

## 11. Out of scope (v1)

Multiplayer, mods, combat simulation, 3D, audio beyond simple optional ambient sounds, mobile.

## 12. Open questions for the planner to raise

- Default world size and day length (balance vs. performance).
- Whether offline catch-up should be capped harder to keep launch time under 2 seconds.
- Whether to add an optional "desktop companion" mode (small always-on-top window) after v1.
