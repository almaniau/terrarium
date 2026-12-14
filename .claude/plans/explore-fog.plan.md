# Plan: new land past the edge, under fog

**Source:** the user's request, 2026-12-13, with three answers: new land
past the edge (not fog over the island), a boundary that grows with the
town, and fog that limits work.
**Complexity:** Large. Three PRs, each test-first, with a visual gate on the
last.

## Summary

The world becomes a 3 x 3 grid of regions. The home region is today's
256 x 256 island, kept exactly as it is. The eight regions around it are
new islands, generated from the world's seed. Sandbars link them to the home
island. New land starts under fog. As the town grows, villagers make
exploring trips past the known border and clear fog where they walk. Land
under fog can't be gathered from or built on.

## Decisions (yours to change)

| # | Decision | Why |
|---|----------|-----|
| D1 | Each region is generated as its own island (own seed, own height ranking), not as part of one bigger map | Height ranking runs over the whole map, so a bigger map would reshape the home island and break current saves |
| D2 | A 3 x 3 grid (768 x 768 tiles), with home in the middle | Eight new islands is plenty to discover; a 9x bigger world is the most the bench budget can likely take. More rings can come later |
| D3 | Sandbars: walkable sand causeways across the sea from the home coast to each neighbor island, carved deterministically | Every island is ringed by sea, and villagers can't swim. A sandbar reads as natural (a tombolo), and boats would be a project of their own |
| D4 | The home region is fully known; only the new regions start under fog | "Outside the ones already visible right now": nothing you can see today gets hidden |
| D5 | Exploring trips: every so often, one idle villager walks to a reachable spot at the fog's edge and clears fog in a sight radius (about 6 tiles) along the way. Trips come more often as population and buildings grow | "Grows with the town", with no input needed, which suits the wallpaper |
| D6 | Fog limits work: no gathering or building on unknown tiles, and wandering stays on known land; only explorers walk into fog | "Limits work". New wood, stone, and ore become reachable as land is found |
| D7 | The camera can pan over fog to the edge of the 768-tile world; the #26 edge stop applies to that larger edge | Fog at the border looks intentional, unlike the flat sea fill |
| D8 | A letter and a chronicle line when a new island is first sighted ("Scouts sighted land to the east") | Discovery should be noticed, including away from the screen |

## Phases (one PR each)

### P1. Regions and sandbars (sim, saves)
- `worldgen`: `generate_regions(seed, cfg)` builds the 3 x 3 grid. The
  middle is `generate(seed)` unchanged; each neighbor uses a seed derived
  from the world seed and its grid position. Then the sandbars are carved.
- A known-land mask in `World` (one bit per tile, saved and hashed), with
  the home region known.
- Save format v10: a v9 save is placed in the middle of the grid (every
  tile index is remapped once), and the neighbor regions are generated from
  its seed.
- Tests:
  - The home region of a v10 world equals the v9 world of the same seed,
    tile for tile.
  - Each neighbor region is deterministic from the seed.
  - Every sandbar is walkable from the home camp to its island.
  - A v9 save loads with every villager, building, and cut at the same
    spot (remapped).
  - Round trip v10.
- Reference world hash: changes (a bigger world). The new value is recorded
  in the PR and the bench.

### P2. Fog that limits work, and exploring trips (sim)
- Gathering, building sites, and wander targets only on known tiles.
- Exploring trips per D5. The rate comes from population and buildings in
  `data/` config.
- First sighting of a region: letter plus chronicle line (D8).
- Tests:
  - No gather or build target on unknown land.
  - An explorer clears fog along the walk and the known set only grows.
  - The trip rate rises with the town.
  - The first sighting writes one letter per region.
  - Deterministic from the seed.
  - Time away (catch-up) explores the same as live play.

### P3. Drawing the fog (render, visual gate)
- A soft fog bank over unknown tiles, with feathered edges against known
  land and a slow drift. The map view and the minimap-scale map show fog the
  same way.
- The camera edge from #26 moves to the 768-tile edge.
- Review shots of a fresh world, of your save after migration, and of land
  being uncovered. Gate: your visual yes before merge.

## Risks

| Risk | Likelihood | Mitigation |
|------|-----------|-----------|
| A 9x world slows ticks past the bench target (2 ms mean) or slows loading | Medium | Measure in P1 before P2. Whole-world steps (ecology, derived maps) already sample or run per chunk. If it fails, fall back to a plus shape (5 regions) |
| Remapping a v9 save misses an index somewhere | Medium | One remap function, and a test that walks every saved index kind |
| Sandbars look odd | Low | Visual gate in P3; the shape can change without touching saves (deterministic from the seed) |
| Explorers strand themselves | Low | Trips only go to reachable fog-edge tiles, found by the existing path search |

## Not in this plan
- Boats, docks, or more rings of regions.
- Fog over the home island.
- A player-sent scout power (you picked "grows with the town").

## Acceptance
- Each phase: RED, then GREEN, then docs commits; full workspace green;
  clippy and fmt clean; bench within target; TDD report.
- Your save keeps everything it has, with new land under fog around it.
- P3 merges only after your visual yes.
