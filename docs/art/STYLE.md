# Pocket diorama: the art style guide

The look of Terrarium: a small, lived-in corner of the world seen from a
three-quarter view, hand-placed pixel by pixel, and always a little in motion.
The style sample shows it: `terrarium --art-preview` (1, 2, 3 or L change the
light) or `terrarium --art-shot out.png --at 6.3 --light night`.

![Day](sample-day.png)

## Rules

1. **Hand-placed, not generated.** Characters, buildings, and props are text
   grids in `data/art/` (one character per pixel). Code only places them,
   scatters small details in clusters, and animates them. Random scatter is
   for grass and pebbles, never for anything with a face.
2. **Silhouette first.** Every villager must be recognizable by outline alone:
   Pip's bun, Rook's cap brim, Mabel's cloud of curls. The look book test
   requires villagers to differ in at least 6 silhouette pixels.
3. **Warm outlines, never black.** Outlines are plum `#3b2a35`. No color in
   the art is pure black (tested).
4. **One light, from the top left.** Shade the right and bottom edge of each
   part (`H`, `S`, `C`, `P` in the grids). No pillow shading.
5. **Shift the hue, not only the value.** Shadows lean blue-green, highlights
   lean yellow: the leaf ramp runs `#24463f`, `#2f6b4f`, `#4f9a56`,
   `#86c35a`, `#c4e27a`.
6. **Imperfect on purpose.** A missing shingle, a dip in the ridge, a door
   left ajar, a leaning fence post and mailbox, a cracked footing stone, tree
   crowns built from uneven clumps.
7. **Big heads, honest faces.** Villagers are 14 x 19: a 13-row head on a
   4-row body. Eyes are 2 x 2 with a white glint; cheeks carry blush.
8. **Everything breathes.** Grass, flowers, and reeds lean in a wind that
   rolls across the field; crowns sway; villagers blink, breathe, and bob
   when they step; smoke rises; leaves fall; bubbles pop in and settle.
   Motion is 1 pixel, never a slide.
9. **Light is warm inside, cool outside.** Golden hour is a light rosy tint
   (a strong peach one turns the grass olive). Night is a blue tint with warm
   pools of light from windows and lanterns, and fireflies.
10. **Cheap to draw.** The sample renders a frame in about 86 us on the CPU,
    so the desktop at 30 fps costs well under 1% of a core.

## Golden hour and night

![Golden hour](sample-gold.png)
![Night](sample-night.png)

## The villagers

One hand-placed look per personality, each worn in many colors: skin, hair,
and clothes are swapped per villager from their id, so the same person always
looks the same and a town never looks like a row of clones. Mabel keeps her
white curls (`vary: [Skin, Cloth]`).

![The six looks in five color variants each](villagers.png)

In the world, each villager's parts are baked once into a shared sprite
sheet and drawn back to front with the buildings, so someone walking behind
a hut goes behind it. They take a little hop on each stride, blink on their
own rhythm, breathe when idle, and lie down to sleep.

## What villagers do

Every villager shows what they are doing, all in 1-pixel moves:

- **Work:** the axe, pick, or hammer is raised beside the head, then swung
  down fast, and the head dips on the blow. Foragers carry a basket, and
  eaters lift a berry to a bite.
- **Talk and rest:** chatters trade heart, note, and dots bubbles; sleepers
  lie down and dream in a z bubble.
- **Idle, by personality:** cheery hops, sporty stretches, bookish reads,
  gruff taps a foot, dreamy sways and daydreams (a star), gentle thinks warm
  thoughts (a heart).
- **Age:** elders go silver, walk more slowly, and lean on a cane; children
  play instead of working.

Props and bubbles are hand-placed in `data/art/props.ron`.

![Acts: chop (raise, strike), mine, hammer, gather, eat; chat, reading, daydreaming, an elder with a cane, warm thoughts, asleep](acts.png)

## Zooming out

The art never shrinks a texture: that is what made it speckle.

- **Close (12 px per tile and up):** the full diorama.
- **Middle (5 to 12):** the same sprites; blinks and emote bubbles are off,
  since they are under a pixel there. From 4 to 8 px per tile the terrain
  draws from a box-filtered half-size texture.
- **Far (below 5):** a hand-styled map of the whole world fades in between
  6 and 4 px per tile: flat calm colors, forests as outlined blobs, one clean
  line along every shore, and the open sea matching the background. The town
  is a soft marker sized by population, with roofs for huts and storehouses.
- The camera stops at 3 px per tile, where the whole island fits.

![Before and after at 3 px per tile](zoom.png)

## The cozy world kit

The world is built from one kit, drawn in code at 16 art pixels per tile
(`art/kit.rs`). `--art-preview --scene world` shows the sample island
(S changes the season, 1/2/3 or L the light), and `--art-shot PATH --scene
world --season autumn --light gold` writes it to a PNG.

- **Ground is calm.** Three close tones in large soft patches, sparse tufts
  and pebbles, and plenty of empty space. No per-pixel dither.
- **Edges are organic.** Where grass meets path, sand, or water, the border
  wobbles up to 4 px off the grid, and paths get a darker rim.
- **Height reads at a glance.** A raised level has a lit lip, an 8 px
  earthen face that darkens downward with a few cracks, a cast shadow at its
  foot, and slightly brighter grass on top.
- **Water has depth.** Light shallows at the shore, darker toward the
  middle, a dark bank under the near shore, a foam line, and glints that
  drift across it.
- **Trees have species, seasons, and ages.** Oak, pine, birch, and fruit
  trees; spring blossoms, summer fruit, three autumn colors, bare winter
  branches and snowy pines; sapling, young, full, and stump. Canopies sway
  one pixel in a gust that rolls across the land, never in step.
- **Something always moves.** Flowers nod, butterflies and dragonflies
  wander by day, fireflies glow on summer nights, fish drift under the pond,
  birds hop and take off when a villager comes close, and petals, leaves, or
  snow drift by the season.
- **Night is moonlit, not murky.** A cool blue grade that keeps greens and
  water apart, with warm light pooled around fires.

![The world sample: spring, summer, autumn, and winter by day; autumn at golden hour; a summer night](world.png)

## The world's ground (W1)

The running world is now drawn with the kit at 16 px per tile
(`render/ground.rs`, `render/paint.rs`, rules in `data/art/ground.ron`).

- **One bake, many windows.** Each 512 px chunk is a window of one
  imagined bake of the whole world, so chunks join without a seam. A chunk
  is baked again only when its own tiles, the 3-tile ring around it, a worn
  path, or the season changes.
- **Terrain maps onto the kit.** Deep and shallow water, sand, grass
  (grass, forest, and hills), rock (mountains), and tilled soil (farmland,
  in rows).
- **Ledges come from height.** Smoothed elevation is cut into three levels;
  where a level steps, the ground gets the kit's lip, face, and shadow. A
  step seen from the side gets a lit rim on the high side.
- **Worn paths.** Packed earth from the camp to every building, along the
  shortest route over land; earlier paths are reused, and ties lean toward
  the straight line. Paths are drawn only; the sim never sees them.
- **Woods have trees.** Oaks, birches, and pines (pines on high ground and
  a quarter of the lowland), each with an oval shadow. From W1b they are
  sprites at full size; the half and quarter bakes keep them in the ground.
- **One sea.** The open sea, the map, and the background share one
  seasonal color.
- **Zoom.** Full chunks from 16 px per tile, a half-size bake from 8, a
  quarter-size bake below 8; at most 24 full chunks stay in memory.

![W1 in the game: summer and winter close up, the far view, and worn paths](w1.png)

## Villagers respect the world (W1b)

What is drawn is what blocks. The sim decides it (`terrarium-core`
`passage.rs`), and the render draws the same answers.

- **Things stand in the way.** Trees, boulders (stone and ore), berry
  bushes (picked or not), buildings, building sites, and the campfire block
  their tile. Crops, clay, and open forest floor do not. Villagers go
  around, and they stand beside what they chop, quarry, pick, build, or
  sleep in, never on it.
- **Ledges have ramps.** The levels drawn in W1 now block: a villager
  climbs only where a ramp is cut, drawn as stone steps (`STAIR`
  `#d9b98a`) on the low side. There is a ramp between every two joined
  levels, and more about every 8 to 24 tiles along each ledge.
- **Rivers have bridges.** Rivers are crossed only on wooden plank bridges
  (`PLANK` `#b98a5e`) of up to three tiles, joining banks on one level.
- **The woods have ways through.** About 70% of a wood's tiles hold a
  tree. Where trees would wall a meadow or a crossing off, the fewest trees
  are cut to join it up, and a cut never closes again, so felling one tree
  never makes another spring up.
- **Trees are sprites.** At full size each tree is drawn upright in the
  depth order, so a villager walks behind a trunk and in front of the next;
  its shadow stays in the ground.
- **Worn paths keep to the way.** They go around what stands, up ramps,
  and over bridges, like the villagers.
- **Home.** Someone asleep beside their own hut is indoors: hidden, and
  resting as in a bed.

![W1b in the game: a winter camp with bridges, worn paths around the huts, and woods drawn as sprites, close up and at 20 px per tile](w1b.png)

## Props at villager scale (W1c)

A villager is 14 x 19 px; everything they live with is drawn against that.

- **Houses are two tiles.** Huts, barns, and stores stand on 2 x 2 tiles
  (the anchor tile is the south-west corner) and all four block; a well
  stays on one. They are outlined kit sprites (`art/buildings.rs`), about
  34 px wide and over twice a villager's height: a hut with a tiled roof
  (`ROOF` `#d9664e`), plank walls, a teal door, windows, and flower boxes
  that follow the season; a gambrel barn with a hay loft; a store of stone
  under a plank roof; a well with a little roof and a bucket. Winter puts a
  snow cap on every roof. A site shows its timber frame until it is built.
- **Fronts are even.** The door stands in the middle of a front and the
  windows mirror each other across it, a texel from the door and from the
  corners. A hut's wall is shaded only at its far corner: a wide shaded
  band beside one window made the whole front read as crooked.
- **Fields ring the barn.** Crops grow on the 12 tiles around the barn's
  footprint, never under it.
- **Pines are shaded per tier.** Each tier takes its light from the upper
  left of its own skirt, darkens toward its lower right, and has a little
  grain so the tones meet raggedly. Each skirt shades the boughs under it
  for two rows, so the tiers read as layers. Straight vertical stripes of
  tone down the whole tree read as a flat paper cone.
- **Off the water.** That ring is kept clear of water and bridges for
  every building, so no sprite hangs out over a river or the sea.
- **Yards and doors.** Worn paths end at the door: the open tiles just in
  front of a building. A building a path reaches stands on a worn yard
  (its footprint and that apron), so each house sits in the middle of its
  own trodden ground.
- **The camp.** A stone-ringed campfire with crossed logs and a four-frame
  flame; beside it a berry basket, a stack of logs with their cut ends
  showing, and a heap of stones, each growing in three steps (one per ten
  of the good). The piles stand in a row behind the fire, centered on it,
  or slide away from a river beside the camp.
- **Depth.** A house takes its place in the depth order at the front of its
  footprint, so a villager behind it is hidden and one in front is not.
- **Winter trees keep a crown.** Bare oaks, birches, and fruit trees show
  an outlined mesh of twigs with snow on top, about the size of their
  summer canopy, instead of a few sticks.
- **Ramps are worn slopes.** A ramp is a strip of worn earth through the
  ledge, as wide as a path in the middle and narrowing to its ends, not
  steps (the W1b `STAIR` is gone). A ramp up the back of higher ground
  (higher to the south) cuts through no face that shows, so it is not
  drawn.
- **Ledge sides are shadows.** Seen from above, the side of a step has no
  face: the low ground beside it darkens over five texels toward the step.
  A face on a short side read as a post standing in the field.
- **Back edges stay quiet.** The north edge of higher ground shows nothing:
  where it steps, its risers get no lip, no side shadow, and no face.
  Faces hang only below a tile higher than the one beneath, so the
  sideways wobble of a seam never paints a one-texel stick.
- **Ledge faces have cracks.** Vertical striations and a few pebbles, so a
  long face reads as earth, not as a log.

![W1c in the game: summer and winter at 48 px per tile, at dusk, with two-tile houses on worn yards a tile back from the river, and the camp's piles slid away from the water beside the fire](w1c.png)

## Making a new villager look

Add an entry to `data/art/looks.ron`: a 6-row `top` (hair or hat), a `face`
(`plain`, `glasses`, `beard`, or `sleepy`), an optional 4-row `body`,
`colors` for the characters it uses, and optionally `vary` to fix a color
group. Every row is 14 characters. Use `h H j` for hair, `s S b` for skin,
and `c C` for the main clothes, so the color swaps reach them.
`cargo test -p terrarium` checks the shape, the colors, the swaps, the
silhouette, and that blinking only touches the eyes.

To review art in the running game, `terrarium --window --shot out.png --at 4`
saves a frame and quits.

## The sprite atlas

`terrarium --atlas out.png [--scale K]` writes every sprite the game bakes
on one labeled sheet and exits (K image pixels per art pixel, 1 to 16,
default 4): each building kind in four seasons, finished and as a site;
each tree species in four seasons and four stages (and the woods' three
looks of each full-grown oak, birch, and pine); the campfire frames;
each stockpile's levels; every villager look as authored (standing, each
stride, and a blink); the props; and the emote bubbles. Each row stands on
one ground line, marked in red at both edges of every cell, with a red tick
under the texel the sprite stands on. Use it to review the whole art set at
once and as the reference when a sprite is redrawn by hand in Aseprite.

It shows what the game draws: hand-drawn frames where a family has them.

![The sprite atlas at 4x: 173 sprites, from huts to emote bubbles](atlas.png)

## Hand-drawn art in Aseprite

A building kind or tree species can be drawn by hand in Aseprite, one
family at a time; everything else stays drawn in code.

1. `.\scripts\import-art.ps1 -Family well` starts a family from its bakes:
   `assets/art/well.aseprite` with one frame per sprite, each tagged with
   its atlas label ("summer", "winter site", "autumn full 2"), a "foot"
   slice on the texel it stands on, and for trees a `trunk` and a `canopy`
   layer (the canopy sways, the trunk does not). It never overwrites a
   source without `-Force`.
2. Add the family to `EMBEDDED` in `crates/terrarium/src/art/assets.rs`.
3. Edit the pixels in Aseprite. Keep the canvas size, the tags, and the
   foot slice; hidden layers are left out of the export, so use them for
   reference sketches. Delete a frame's tag (and frame) to leave it baked.
4. `.\scripts\export-art.ps1` writes `<family>.png` and `<family>.ron`,
   which the game builds in. `cargo test` checks that every exported family
   matches its source (export after every edit), fits its family's frame
   size and foot, names only real frames, and keeps the style: no black
   (below luma 30) and a dark outline on at least 40% of its edge.

The hut and pine are the pilot (A1 phase 3), drawn over their bakes in
Aseprite through the MCP: the winter pine carries an unbroken band of snow
down its lit slope, shaded snow on the far side, and a cap on its tip; the
spring pine shows pale new growth on each bough's tips; the autumn pine
hangs cones among its lower boughs. The winter hut gets icicles under the
eave and snow on the foundation ledge; its site frame takes snow on the
rafters, tie beam, lumber, and slab, the autumn site a few fallen leaves,
and the spring site grass tufts and a flower inside the frame. Summer and
the stumps stay as baked. Touch them up in the same files.

![The pilot, before (top) and after (below): the hut, then the pine in four seasons](pilot.png)

### Animations (A1 phase 4)

A tag over several frames is an animation: its frames export as
"<tag> 1", "<tag> 2", ... with their Aseprite durations, and the game plays
them with `art::anim::frame_at`, a pure function of time (so a frame at a
given moment always looks the same). Every frame still has exactly one tag.

- **The campfire** is an Aseprite family (`campfire.aseprite`, tag `burn`,
  4 frames at 125 ms), imported from its bake, so it burns as before until
  it is redrawn.
- **Chimney smoke** (`smoke.aseprite`, tag `rise`, 6 frames at 160 ms,
  10 x 18 with its foot on the chimney) has no bake: it was drawn from
  scratch through the MCP. Three soft puffs six texels apart rise a texel
  a frame, so the loop is seamless; each grows and drifts right as it
  rises and breaks up near the top. Smoke is light lavender-gray in three
  tones lit from the upper left and has no outline (the style test skips
  the outline rule for it, never the no-black rule). Every finished hut
  smokes from the top of its chimney (`buildings::HUT_CHIMNEY`), each on
  its own beat.
- Villagers still walk and blink from their grid looks, whose color swaps
  the asset format cannot express yet; tree crowns sway by their canopy
  layer, so they need no frames.

![Chimney smoke over the summer and winter hut, frame by frame](smoke.png) Aseprite comes from `-Aseprite PATH`, `$env:ASEPRITE`, or
`C:\deps\aseprite\build\bin\aseprite.exe`.

## Trees that grow and sway (W2a)

Drawing only: the sim and the world hash are unchanged.

- **Stages from the wood left.** Each forest tile starts with 4 wood and
  every chop takes one: 4 or 3 is a full tree, 2 young, 1 a stump, and the
  last chop leaves grass. A chop repaints its chunk, so the half and
  quarter sizes keep up.
- **Saplings** grow on about a third of the woods' open ground (forest tiles
  with no tree, rock, or bush, and never on a cut). They never block.
- **Fruit trees** stand in small orchards on low ground within 10 tiles of
  camp (`paint::FRUIT_RADIUS`), fewer than half the trees there: blossom in spring, apples in summer, gold with
  apples in autumn. Hills keep their pines.
- **Shadows** shrink with the tree: full 7 x 3, young 5 x 2, sapling and
  stump 3 x 1.
- **Sway.** At full size the atlas holds trunks and crowns on separate
  rows, and each crown leans up to a texel over a still trunk
  (`trees::lean`, from `kit::canopy_sway`): a gust wave rolling across the
  land plus a flutter, so neighbors never move in step. Stumps stand still.

![W2a: the camp in summer (fruit trees with apples, saplings in the woods' gaps) and winter, then every tree at every stage and season](w2a.png)

## Ground clutter (W2b)

Small things on the ground, from the world, the worn paths, the camp, and
the season (`render/clutter.rs`). Drawing only: the sim and the world hash
are unchanged.

- **Where.** Each tile's hash picks at most one thing and jitters it inside
  the tile, so nothing lines up on a grid and no two bits touch. Clutter
  keeps off worn paths, fields, and any tile with a tree, rock, bush, or
  building. Calm ground: well under one bit per open tile.
- **What.** Flower clusters of 2 to 5 blooms on grass and hills (a fifth of
  them another kind), thickest within 12 tiles of camp
  (`clutter::TOWN_RADIUS`); tall-grass tufts; reeds on banks; loose stones;
  ferns, logs, and sticks in the woods;
  mushrooms in the woods; lily pads on still water by the shore.
- **Seasons.** Flowers bloom in spring and summer, thin out in autumn, and
  are gone in winter. Mushrooms peak in autumn and are gone in winter.
  Lilies flower in spring and summer and leave with winter. Tufts and reeds
  dry to straw in autumn and winter, fewer tufts in the snow. Winter rocks
  wear a snow cap.
- **Motion.** Flowers, tufts, and reeds sway: a still base with a top that
  leans up to a texel in the same gust wave as the tree crowns
  (`clutter::lean`), out of step with its neighbors. Rocks, mushrooms, and
  lilies lie still and are baked into the ground.
- **Sizes.** At full size swaying bits are sprites (at most
  `clutter::SWAY_BUDGET`, 2000, in a frame); at half and quarter size they
  are baked upright into the chunk; on the map there is none.
- **Falling leaves.** In autumn a third of the full and young broadleaf
  trees (never pines) drop a leaf now and then, which drifts down to the
  tree's foot in orange, red, or gold.

![W2b: the camp in summer and winter, then one shore in spring, summer, autumn, and winter (flowers, tufts, reeds, lilies, rocks, a falling leaf)](w2b.png)

## Scenery that does not repeat

What lies on the land is drawn by hand in several shapes
(`art/scenery.rs`) and placed where it belongs (`render/clutter.rs`,
`render/paint.rs`). Drawing only: the sim and the world hash are unchanged.

- **Many shapes.** 10 boulders in three sizes, 4 berry bushes, 5 loose
  stones, 5 grass tufts, 2 ferns, a log, a stump, and sticks. Boulders and
  bushes are mirrored by the tile's hash too.
- **Soft edges.** Boulders, bushes, stones, and logs have no plum outline:
  their rim is a tint of their own color, lighter above and darker below.
  The dark outline is kept for villagers, critters, finds, buildings, and
  trees, so those stand in front of the land.
- **Quarries are places.** Stone and ore stand on one soft bed of gravel. A
  boulder is drawn only where its tile outranks the four beside it, so no
  two stand shoulder to shoulder and every quarry shows at least one. The
  other quarry tiles still hold stone and still block. Ore flecks show on
  every boulder, in winter on the stone below the snow.
- **Loose stones lie by stone.** They gather beside quarries and at the foot
  of ledges, and are rare in the open.
- **Patches, with bare land between.** Flowers grow in drifts of one kind,
  tall grass and ferns in patches, from smooth noise. Most ground is empty:
  scenery that is spread evenly reads as crowded.
- **Off the grid.** Boulders, bushes, and tree feet are nudged by tile.

![Scenery that does not repeat: a quarry, drifts of flowers, and an orchard in summer, then a quarry and a berry patch in winter](scenery.png)

## Villagers that read on any ground

Villagers must never melt into the land (`render/folk.rs`, `data/art/looks.ron`).

- **Size.** Villagers are drawn 1.25 times the look book's 16 art pixels a
  tile (`folk::ADULT_SIZE`): an adult stands about 1.5 tiles tall, still
  shorter than a hut, and a child 0.7 of that.
- **Shadow.** A soft plum shadow (opacity 0.32) lies under the feet, about
  70% of the sprite's width, and along the body of a sleeper.
- **No grass-colored clothes.** No shirt, from a look or a color swap, comes
  within 24 delta E (CIE76) of any season's grass or tufts. Bram's shirt and
  swap 3 are now rust, and Tove's shirt and swap 6 navy. The colored dots
  that stand in for villagers far off follow the same rule.
- **Idle bob.** On an out-breath the head and body dip one row together
  over planted feet, so the head never comes loose from the shoulders.

![Readable villagers: before, after in summer, and after in winter at the start zoom, then the camp close up](folk-readable.png)

## Fog over unseen land

Land nobody has seen lies under a bank of fog (`render/fog.rs`).

- **Where.** Only on unseen land. The edge wanders up to 15 tiles into the
  unseen side, never onto known land, so the home island's square does not
  show as straight lines.
- **Tones.** Four flat blue-grays, from `#9CA9C6` in the hollows to `#CED7E8`
  on the lit tops, light from the top left. Darker than snow, so the edge
  reads in winter. The edge fades in five steps.
- **Grain.** Blocks of 2 art pixels close up, 4 further out, and 8 on the
  map: never smaller than a pixel on screen.
- **Form.** Round, overlapping puffs close up; broad billows on the map,
  where single puffs would be specks.
- **Motion.** A slow drift. Found land is uncovered at about 4 tiles a
  second.
- **Light.** The fog lies under the night, like the ground.
- **Without the shader** the same fog is drawn plain: one tone, soft edge.

![Fog: a fresh save and the same save 25 days on, then close to the edge by day and at night](fog.png)

## The sprig (overseer O1)

![The wallet, prices, and ledger](sprigs.png)

The currency's mark is a drawn sprig, one of the interface's icons, so it stands
level with the text beside it: light leaves lit from the top left, a darker shaded
side, and a brown stem. It stands before every amount on the HUD (the wallet
and every price); sentences spell the name out.

## Things to find (daily finds)

![Every picture on grass and snow, the seasons, the treasure's stages, and the panels](finds.png)

- **Small and outlined.** 7 to 12 art pixels across, half a tile or so, with
  the same dark outline as villagers and rocks. Every picture has its own shape
  as well as its own color. The outline does the work on snow.
- **In plain sight.** Nothing to find lies beside or behind a tree, and no
  scenery sapling or tuft is drawn over it.
- **The glint.** A thin white star with a faint dark edge, 5 screen pixels an
  arm at every zoom, on whatever can be taken now. Each twinkles on its own beat
  and never goes out. Yellow stays the gift's color.
- **The earth.** One brown for the mound, the hole, and the soil of a planting.
  Sprig green shows from the third dig on; a ripe planting turns gold.
- **The desktop** shows the things without the glint. The far map shows only
  the glints, and only in play.

## Things from the shop

![A decorated corner, the live town at night, the shop, and a lamp in hand](shop.png)

- **Same family.** The dark outline, light from the top left, and the colors of
  the cottages and trees. In winter each thing carries snow on its top edges.
- **One picture per way it joins.** Paths, fences, and hedges look at their four
  neighbors and run on without a line between them. They break at a ledge nobody
  can step over.
- **Shadows.** A soft oval under what stands alone; one straight strip under a
  fence or hedge.
- **Light.** Lamps, lanterns, and the candle arch glow at night, on the desktop
  too.
- **In hand.** Slightly see-through over the tiles it would cover: green where it
  fits, red where it does not. The tag sits just above the picture and never
  leaves the screen.
- **The shop's cards** show each thing on the season's ground, at the size of the
  text around it.

### Town projects

![Every stage of the four projects, paying, and the finish](projects.png)

- **Two tiles by two, and tall.** The windmill's sails reach five tiles up. Windmill and
  clock tower are the tallest things in the town.
- **Built from the ground up.** First the site, roped off, with planks, stones, and a
  sign. Then the lower part of the finished picture inside two poles and a plank,
  so every stage is made from the building it becomes. No light until it is done.
- **Small motion.** Sails and water go through 8 pictures, 0.18 seconds each. The
  stone of the fountain never moves.
- **The clock** is drawn once. Only its face is laid over it, every five minutes.
- **On a card** a project shows from its top down, over its price, its bar, or Done.

## Critters (W4)

![Every critter, its looks and poses, and when it is out; a summer shore in the game; an owl calling on a winter night](critters.png)

Small animals living in the world (`art/critters.rs` draws them, `render/critters.rs`
places and moves them). Drawing only: the sim and the world hash are unchanged.

- **Smaller than a villager, and their own colors.** Every critter is one piece, outlined
  like everything else, and stands out from the grass in the seasons it is out. All face
  right and are flipped to face left. A butterfly or bird comes in several colors.
- **Where they live.** The land is cut into areas; each kind's chance, area, and flock
  size are in `render::critters::KINDS`. Butterflies hover over a flower, birds on grass,
  hills, and fields (more within 12 tiles of camp), dragonflies over water by the shore,
  crabs on three tiles of open sand, fish where water runs two tiles each way, fireflies
  over grass and woods, owls in the crown of a full-grown tree. None near the campfire,
  on anything built or placed, or in the fog.
- **When.** Butterflies and dragonflies on spring and summer days, birds every day (puffed
  up in winter), crabs by day except in winter, fireflies on summer nights, owls every
  night, fish always. Each comes and goes on its own at dawn and dusk. They move house
  every day while they sleep, so the town looks a little different each morning.
- **Motion.** Pure functions of time that repeat every 20 pi seconds, so nothing stutters
  however long the game runs. Birds hop and peck, crabs scuttle sideways and rest, the
  owl blinks, looks aside, rides its tree's crown in the wind, and says "hoo" for three
  seconds about once a minute. Fireflies are lit most of the time and glow over the
  night's dark, as do an owl's eyes.
- **Birds take off.** A villager within 2.5 tiles sends a bird up and away from them, beak
  first, fading out as it goes. It comes back a few seconds after nobody is within 4
  tiles. A bird already scared when it comes into view is not there.
- **Sizes.** Shown from 12 px per tile in, fading in to 15; none on the map. At most 200
  in a frame; a frame of them costs well under a tenth of a millisecond.

## The interface

![In the game: a villager, the shop, a letter, the ledger, the chronicle, and a building at night](ui.png)

![Every letter, button state, and icon](ui-kit.png)

- **Two materials.** Things that stay (the sign, the clock, the shelf) are
  wood. Things that open (panels, letters, the shop, notes) are paper. Both have the
  dark outline of the world's art, one light edge on top, and one dark edge below.
- **One pixel size.** Everything is drawn in font pixels and scaled by a whole number, so
  no edge blurs. `art/ui_kit.rs` holds the letters, frames, buttons, and icons, all
  drawn in code for this game.
- **Two sizes of letters.** Small for text, and large for names and titles. Text is
  measured and wrapped in pixels, never by counting letters.
- **Buttons say their state.** Lighter when pointed at, one pixel lower when pressed, and
  faded when they cannot be used. Text keeps a contrast of at least 4.5 to 1.
- **Lamplight.** Paper and wood darken as night falls, and never glare.
- **Room for the world.** The middle stays open. A villager's or building's panel moves to
  the other side when it would cover what it is about. What Sprigs buy stands on
  one small shelf at the bottom.
- **Motion.** Panels settle in, notes slide in and fade, and the mail wiggles once for a
  new letter. All of it comes to rest in well under a second.
- **Where it lives.** `ui.rs` says where things are and what a click means, `hud.rs` paints
  the bars and panels, `shelf.rs` the shelf, and `shop.rs` the shop. A part is repainted only when what
  it shows changes.
- **Seeing it.** `--art-shot PATH --scene ui` writes the kit by day and by night without a
  window. With `--shot`, `--open villager|building|chronicle|mail` starts with a panel open.

## Words on screen

Show it, never explain it. No subtitles, hints, or instructions: only names,
numbers, and prices, and what villagers write themselves. A name appears on
what the mouse is on. The town previews what a choice does. The reasons are in
`.claude/plans/sprigs-rework.plan.md`.
