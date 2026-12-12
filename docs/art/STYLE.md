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
    so the desktop at 15 fps costs well under 1% of a core.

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
