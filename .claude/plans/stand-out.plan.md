# Plan: An environment that stands out

**Source**: the user, 2026-12-27: "Do research on how games like animal crossing make
their enviornment stand out. Then, plan for new changes that will also make the
game's enviornment stand out."
**Research**: `docs/art/stand-out-research.md`
**Status**: proposed. Nothing is built. Each step gets pictures first, then its own
yes to build, and its own yes to go into the game and to merge.
**Takes over**: what was never built of W3 (moving water) and W5 (cloud shadows,
snowfall) in `cozy-world.plan.md`.

## The idea

Design the ground, keep the year moving, and let the sky touch the land. Do not
add more things everywhere.

## Steps, in order

### S1. Ground with a pattern, and snow you can see (medium)

The ground fills most of the screen, so it changes the most.

- One small pattern of our own for grass and another for snow, in loose groups with
  calm ground between. Not triangles and circles: those are Animal Crossing's.
- Fewer, larger, calmer patches of tone under it in place of today's blobs.
- Snow gets blue shading, and higher ground gets its own tones instead of added
  brightness, so nothing turns pure white. This is a fault and worth fixing even if the
  pattern is not wanted.
- Where: `art/kit.rs` (`palette`, `tone`, `HIGHER`), `render/paint.rs`.
- Tests: no ground tone is pure white at any height; light and dark stay apart at every
  height and in every season; the pattern joins across chunk borders; paths, water,
  and people still stand out in gray.

### S2. A year in twelve looks (medium)

- Grass and leaves shift a little every month and blend over some days, never
  overnight. Autumn goes from dull green to gold to red-brown.
- Short windows: about ten days of blossom with petals in the air, more mushrooms in
  mid-autumn, a first dusting before the snow settles, and lights on some firs
  around the end of December.
- Where: `kit::palette` and `paint::palette` by day of the year instead of by season;
  `clutter::leaf` also for petals. The sim keeps its four seasons.
- Tests: no jump in color between two days; both halves of the world; each window opens
  and closes on its days.

### S3. Sky over the land (medium to large)

- Soft cloud shadows drifting over the ground by day, some days more than others.
- Snowfall in winter, on about one day in three, like showers.
- Gusts that can be seen crossing the grass, in step with the trees.
- After a shower: puddles for a while, and now and then a rainbow's colors on
  the water. Mist over water on some mornings.
- Drawn by the app from the seed and the day; nothing is saved. The frog and the snail
  still come only with rain.
- Tests: fixed to the land when the view moves; no jump when zooming; the cost of a
  frame; no more than one kind of weather at once.

### S4. Water that moves (medium)

- Shores that lap, slow glints, streaks where a river flows, and a thin rim of ice
  in winter. The falls already move.
- Tests: foam stays on the shore; rivers flow toward their falls; the cost of a frame.

### S5. Places worth finding (large)

- Wild meadows with one flower each, far from town, with bare land between them.
- A few rare sights in each world: a giant old tree, a ring of stones, a lone blossom
  tree on a hill. At most one to a screen.
- Color in winter: red berries and snowdrops.
- Tests: how many on a screen; none on a path or a building site; villagers can still
  get by.

### S6. Long shadows, morning and evening (small)

- Shadows of trees and houses stretch and turn with the hour, short at noon.
- Tests: no jump from one minute to the next; no shadow falls up a ledge.

## Rules from earlier

- No glow around people, no light that jitters as the view moves, nothing that pops
  in or out while zooming, and no blur between land and people.
- No more birds.
- No materials, chores, or explaining text.
- Everything original. Other games give principles only.
- The save, the sim, and the world's hash stay as they are. S5 may need the sim for
  the giant tree, since people walk around trees; that is decided with its pictures.

## Left out on purpose

- **A curved horizon:** there is no horizon when looking down from above.
- **Stronger colors everywhere:** people and houses would stand out less.
- **Thick grass all over:** Nintendo tried it and cut it back, since it hid things.

## Risks

| Risk | What to do |
|---|---|
| The pattern looks busy | Pictures of three strengths, near and far, before building |
| The far view shimmers | The pattern fades out with distance and is not in the map view |
| Cloud shadows and snow cost time on the desktop | Measure a frame before and after; less of both when it runs as wallpaper |
| Monthly looks cause a redraw of the land | One step of change a day at most, a few chunks per frame as today |

## First step

Pictures of S1 from the user's own town: today's ground beside three strengths of the
new one, in summer and in winter, near and far.
