# Plan: A cozy, lively world

**Request**: "I dont like how basic and lifeless the environment looks. Do some
research on how to build an lively environment thats cozy like animal
crossing."
**Complexity**: Large (6 milestones plus an optional sound milestone).
**Replaces**: E2, E3, and E4 of `ui-and-environment.plan.md`. E1 (zoom) is
done (PR #11); U1 to U3 (UI) are unchanged.
**Boundary**: genre principles only. Original sprites, palettes, and
creatures; nothing traced from or styled after a specific game (SPEC,
"Assets").

## What the research says (and what it means here)

| Finding | Source | What we do with it |
|---|---|---|
| Coziness is the fantasy of **safety, abundance, and softness**, and it is an aesthetic any game can add | Kitfox, "Designing for Coziness" | Safety: warm-lit town, enclosed clearings. Abundance: flowers, fruit, and clutter everywhere, denser near home. Softness: round shapes, no noise, gentle motion |
| Cozy visuals: rounded shapes, less saturated palettes, an almost painterly feel; round shapes read as safe | Replay journal; Gamasutra "The quest for cosy" | Round canopies and bushes, soft blobby shadows, no hard dither; keep the plum outline |
| Readability first through **value**, then hue and saturation for mood; check in grayscale | Dorfromantik (80.lv) | A grayscale value test: paths, water, trees, and villagers stay separable in luminance |
| Several grass tiles, not one; leave negative space; occasional flower variants; don't draw every blade | Slynyrd Pixelblog 20; OpenGameArt "A world of tiles"; itch.io grass tutorial | 16 px tiles with 4 to 6 variants per terrain, mostly calm, details as rare accents |
| Connection tiles blend terrains; layer textures that don't fill the tile | Slynyrd Pixelblog 20 and 43 | Autotiles for grass, sand, soil, path, and shore edges, layered over a base |
| Objects sit on the tile grid as separate sprites, with subtle shadows on their own layer; rocks share the dirt's hues | Slynyrd Pixelblog 21 | Trees, rocks, and bushes become y-sorted sprites with a soft shadow layer |
| Wind: move layers by a single pixel in sequence | Slynyrd Pixelblog 33 | 1 px layered sway for canopies and tall grass, phase traveling across the map as gusts |
| Small details that exist only to make the world feel alive; critters that react (birds scattering) | Lemuria "Bringing a game to life with details"; Escapist forum | Render-only ambient critters, some reacting to villagers |
| Ambient sound in layers, placed by what's nearby | Paradise Marsh (Game Developer); Wayline | Optional sound milestone (needs a decision; see W7) |

## Why it looks lifeless today (verified at 20 px per tile)

1. **Noise, not shapes.** Ground is 8 px per tile with per-texel dither
   (`paint.rs`): it reads as static. Hill shading is per tile, so it shows as
   big gray squares.
2. **Polka-dot trees.** Every forest tile has one identical 5 px ball, baked
   flat into the ground: no trunks, no height, no shadow, and villagers can't
   pass behind them.
3. **Nothing else moves.** Only villagers animate: no wind, water, critters,
   clouds, or smoke.
4. **No sign of home.** No paths, gardens, fences, or clutter around the camp;
   berries are loose red pixels.
5. **Flat light.** Night is one dark rectangle (`main.rs`, `NIGHT_ALPHA`).

## Patterns to mirror

| Category | Source | Pattern |
|---|---|---|
| Art data | `data/art/looks.ron`, `data/art/props.ron`, `art/props.rs` | Hand-placed RON grids, `include_str!`, validated at load with named errors |
| Baking | `art/sheet.rs`, `render/folk.rs` | Bake once to a shared sheet, upload when dirty, one texture, Nearest |
| Motion | `art/acts.rs`, `art/anim.rs` | Pure functions of (id, time); phase offsets per id; tests cap motion at 1 to 2 px |
| Depth | `render/entities.rs` `depth_sort` | Everything standing is y-sorted by its base |
| Zoom | `render/lod.rs` | Detail by tier: sprites only when Close; baked into chunks in Middle; map when Far |
| Review | `--shot PATH --zoom PX --at S`, `--art-shot` | PNG frames reviewed at each milestone |
| Tests | per-file `#[cfg(test)]`, RED then GREEN commits, `.claude/tdd/*.tdd.md` | Names state the guarantee |

## Milestones

### W0. Style sample first (approval gate, like art phase 0)

- Extend the `--art-preview` scene with the new ground, trees, flowers,
  water, and critters, at golden hour and night.
- Review it as a PNG before the world changes. Nothing in the world changes
  in W0.
- Tests: the grayscale value check (paths, water, foliage, and villagers
  differ by a minimum luminance step); no pure black; the speckle metric from
  E1 stays under a cap.

### W1. Soft ground at 16 px per tile

- `data/art/ground.ron`: 4 to 6 hand-placed variants per terrain (grass,
  meadow, sand, soil, snow, rock, shallow water), picked by a tile hash and
  weighted so plain tiles dominate (negative space). Flowers and pebbles are
  rare accents.
- Autotile edges (16 neighbor cases) for grass to sand, grass to soil and
  path, and land to water, with a 1 px light lip on top edges and a shadow on
  south faces (three-quarter view).
- Elevation becomes **soft ledges** (a lit lip and a darker face where the
  height steps), replacing the blocky per-tile shading.
- **Worn paths**: render-side desire lines from the camp to each building
  (shortest walkable route), drawn as soil-colored path tiles. Paths are
  cosmetic only, so the sim and its hash are unchanged.
- Memory: a 16 px chunk is 1 MiB. An LRU cap of about 24 resident chunks
  keeps terrain near 24 MiB (SPEC: under 150 MB in total).
- Tests: grids are valid; the variant pick is stable; autotile masks cover
  all 16 cases; paths connect the camp to every building over walkable
  tiles; eviction keeps the visible set; the speckle and value tests pass.

### W2. Flora that grows and sways

- Trees leave the baked chunks and become y-sorted sprites
  (`data/art/flora.ron`): 3 or 4 original species (a round broadleaf, a
  conifer on hills, a slim birch-like tree, and fruit trees near town), each
  in 2 or 3 sizes. Each has a trunk, a canopy in layers, and a soft oval
  shadow, nudged off the grid by a hash so woods look planted by nature, not
  by a grid.
- **Life cycle from sim data** (`wood` amount): sapling, young, full,
  chopped stump. Seasons: blossoms in spring, fruit in summer, mixed oranges
  in autumn with falling leaves, snow-capped in winter.
- **Ground clutter** scattered by Poisson disc, never on a grid:
  - flower clusters of 2 to 5 blooms, denser near town (abundance);
  - tall grass tufts that sway;
  - rocks in the dirt's hues;
  - mushrooms in woods, and reeds and lily pads by water;
  - berry bushes that show their berries (resource-driven) instead of red
    pixels.
- Wind: 1 px layered sway, with a gust wave traveling across the map.
- LOD: sprites when Close (12 px per tile and up); baked into the chunk in
  Middle; the E1 map when Far.
- Tests:
  - tree positions match the sim's forest tiles, and stage matches wood;
  - sway stays within 1 px, and neighbors are out of phase;
  - a scatter density cap and minimum spacing;
  - a per-frame sprite budget at 1080p.

### W3. Water that moves

- Shore foam that laps in and out (3 frames), sparkles drifting on open
  water, and flow streaks along rivers.
- Fish shadows that glide and dart, lily pads, and ripples where a fish
  surfaces.
- Tests: foam stays on shore edges; sparkle and fish counts are budgeted per
  visible water area; everything is deterministic from (tile, time).

### W4. Critters (ambient life)

All render-only, deterministic from (area, time), so the sim and the world
hash are untouched.

- **Day:** butterflies over flowers in spring and summer; birds that hop on
  grass and **scatter when a villager walks close**; dragonflies by water;
  crabs on the sand.
- **Night:** fireflies in summer; an owl call bubble now and then.
- **Seasonal:** no butterflies in winter; birds puff up.
- Tests:
  - creature counts follow season and time of day;
  - birds flee within N tiles of a villager;
  - motion stays smooth (no jumps);
  - a budget per visible area;
  - no allocation per frame.

### W5. Weather, sky, and light

- Big, slow, soft cloud shadows drifting over the ground.
- Rain with puddles and ripples; snowfall; leaves on autumn gusts.
- The light model from the style sample replaces the flat night rectangle:
  - a color grade per time of day (dawn pink, golden hour, blue night);
  - warm glow pools around the campfire, windows, and lanterns.
- Weather is cosmetic, picked by a hash of (seed, day).
- Tests: grades never reach pure black; glow is brighter than its
  surroundings at night; the weather pick is stable per day.

### W6. A town that looks lived in (old E4)

- Hand-placed buildings with three construction stages: hut, storehouse,
  well, farm, and camp.
- Lived-in details:
  - chimney smoke, lit windows at night, and campfire sparks;
  - a door color per owner and the mailbox flag up when there's mail;
  - gardens, fences, flower boxes, laundry lines, and lanterns.
- Decorations appear as the town grows (abundance you earn).
- Tests: every building has every stage; decorations stay within the town
  radius and never block paths; windows glow at night.

### W7. Soundscape (approved, with a toggle)

- Layered ambient sound: birdsong by day, crickets at night, waves near the
  coast, and wind in the trees. Volume follows what is on screen.
- **Decided:** sound is wanted, with an on/off toggle: a `sound` setting in
  `settings.ron` and an in-game key, remembered between runs. The source
  (synthesized in code, or original recordings you supply) is still open.

## Recommended order

W0 (approve the look) → W1 ground → W2 flora → W4 critters → W3 water →
W6 town → W5 weather and light → W7 if wanted. W2 and W4 give the most life
per hour of work once the ground is calm.

## Risks

| Risk | Likelihood | Mitigation |
|---|---|---|
| Hand-made art volume (tiles, 4 species x stages x seasons, critters, buildings) | High | W0 gate; one milestone per PR with a screenshot review; you can touch up the RON grids |
| Clutter turns back into noise | Medium | Negative-space weighting, the grayscale value test, the speckle metric, density caps |
| Idle CPU (SPEC: under 5%) with constant sway and critters on the desktop at 15 FPS | Medium | Motion only for on-screen sprites; nothing animates when Far; measure with F3 and the bench at each milestone |
| RAM at 16 px per tile | Medium | LRU chunk cap; sprites share one sheet |
| Many sprites cost draw time | Medium | One texture sheet (batched); sprites only when Close; per-frame budget test |
| Looking like a specific existing game | Low | Original species, palettes, and critters; no copying of any game's tiles, UI, or characters |
| Sim drift | Low | Everything new is render-only; the bench world hash must not change |

## Validation (every milestone)

```bash
cargo test --workspace --release --no-fail-fast
cargo clippy --workspace --all-targets --release -- -D warnings
cargo fmt --all --check
./target/release/terrarium --bench 36000   # world hash 0xF658E5615CD7851C
./target/release/terrarium --window --shot out.png --zoom 20 --at 4
```

## Acceptance

- [ ] W0 style sample approved by you before any world change.
- [ ] At 20 px per tile, a still frame shows no dither noise, trees with
      trunks and shadows, flowers in clusters, and paths to buildings.
- [ ] In motion, something besides villagers moves in every on-screen area:
      wind, water, or critters.
- [ ] Grayscale and speckle tests pass; bench hash unchanged; idle CPU and
      RAM stay within the SPEC.

## Sources

- [Designing for Coziness (Kitfox Games)](https://medium.com/kitfox-games/designing-for-coziness-d33d2519a59e)
- [How Dorfromantik expands its cozy world through minimalist design (80.lv)](https://80.lv/articles/how-dorfromantik-expands-its-cozy-world-through-minimalist-design)
- [The quest for cosy (Game Developer)](https://GamaSutra.com/design/the-quest-for-cosy-a-deep-dive-into-cosy-gaming)
- [Replay journal (cozy visual markers)](https://czasopisma.uni.lodz.pl/Replay/issue/download/1933/945)
- [Pixelblog 20: Top Down Tiles (Slynyrd)](https://slynyrd.com/blog/2019/8/27/pixelblog-20-top-down-tiles)
- [Pixelblog 21: Top Down Objects (Slynyrd)](https://www.slynyrd.com/blog/2019/9/18/pixelblog-21-top-down-objects)
- [Pixelblog 43: Top Down Tiles Part 2 (Slynyrd)](https://www.slynyrd.com/blog/2023/3/26/pixelblog-43-top-down-tiles-part-2)
- [Pixelblog 33: Wind Effects (Slynyrd)](https://slynyrd.com/blog/2021/7/16/pixelblog-33-wind-effects)
- [A world of tiles (OpenGameArt)](https://opengameart.org/content/chapter-8-a-world-of-tiles)
- [Bringing a game to life with details](https://medium.com/@Lemuria/bringing-a-game-to-life-with-details-b6e28c612116)
- [Turning critter sounds into music in Paradise Marsh (Game Developer)](https://gamedeveloper.com/business/turning-critter-sounds-into-harmonious-music-in-paradise-marsh)
- [Ambient audio in game worlds (Wayline)](https://www.wayline.io/blog/ambient-audio-game-worlds)
