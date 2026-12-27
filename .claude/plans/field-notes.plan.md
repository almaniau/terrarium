# Plan: Field notes (roadmap L1, reworked)

**Source**: user request, 2026-12-25: "Plan field notes".
**Complexity**: Medium (2 steps, each its own PR and yes).
**Status**: plan and look approved 2026-12-25. N1 is merged (PR 55) and in the
user's game. N2 is built and measured (2026-12-26, `.claude/tdd/field-notes-2.tdd.md`)
and waits for a yes to be merged.

## Summary

The villagers keep a book of what lives around the town. When somebody comes
across an animal that is not in it yet, they stop and draw it. You open the
book, and circle what they should look for next.

## Premises checked

1. **The roadmap's version is out.** L1 says "click a butterfly to note it".
   On 2026-12-23 the user said of just that kind of clicking: "it doesnt feel
   good to just collect things [...] because im not an actual player
   character". So villagers do the noticing, as with finds (E1), and the player
   decides, as with the cart's crates (E2).
2. **The town knows of no animals.** Butterflies, birds, and the rest are
   drawing only (`render/critters.rs`). What gets into the book has to be
   decided in the sim: what is about, where, and who saw it.
3. **There is land enough.** Tiles that can be walked to within 48 of the fire:

   | World | Shore | Sand | Woods | Grass |
   |---|---|---|---|---|
   | The user's | 100 | 71 | 576 | 2,114 |
   | Seeds 42, 7, 5, 11 | 252, 151, 119, 170 | 328, 223, 113, 130 | 593, 763, 842, 584 | 2,514, 3,725, 2,928, 2,156 |

   Within 24 of the fire most towns have no shore at all, so animals of the
   water take a walk.
4. **13 of the 24 are in the game already:** four butterflies, three birds, two
   dragonflies, the crab, the fish (a shadow; the book needs it in color), the
   firefly, and the owl. **But only five of them are about in winter**, and it
   is winter until March. So the first step has to bring the winter ones along.
5. **The save changes once** (v20 to v21): what is in the book, who drew it and
   when, what is circled, and what is about today.

## How it works

- **A book stand** from the shop, 120 Sprigs, like a birdbath. It is a thing,
  so it costs something; drawing in the book never does. A click opens the book.
- **Four pictures, not lists:** Meadow, Water, Woods, and Night. Each is one
  painted double page. What nobody has seen is on it in pencil; once somebody
  has, it is in color. No sentences: pointing at an animal shows its name, small
  signs for when it is about (sun, moon, snowflake, rain), and the face of
  whoever drew it.
- **Circle one** in red, and somebody with time to spare goes looking when it is
  about. Circle another to change your mind. With none circled they still draw
  what they happen upon, only more slowly.
- **You can see it too.** The animal is really there in the town while somebody
  draws it, and the rare ones come whether or not anybody goes: a reason to look
  in at dawn, or on a winter night.
- **A page all in color brings visitors.** The stand draws one visitor a day,
  like any other thing, and one more for each finished page. That is what the
  book earns.

## What lives here

| Page | In the game today | New |
|---|---|---|
| Meadow | Rose, Honey, Sky, and Cream butterfly, Robin, Bluebird, Goldfinch | |
| Water | Blue dragonfly, Red dragonfly, Crab, Carp | Frog, **Heron** (at dawn, all year) |
| Woods | | Squirrel, Hedgehog, Woodpecker, Snail (in the rain), **Fox** (at dusk), **Snow hare** (winter mornings) |
| Night | Owl, Firefly | Moth (at lamps), Bat, **Northern lights** (some winter nights) |

24 in all; the four in bold are rare. Seasons follow the real calendar and the
half of the globe, as they do now, so the last page takes most of a year. In
winter 11 of the 24 are about: the three birds, the carp, the owl, and the six
new ones of N1.

## Decisions (approval covers these unless you change them)

| # | Decision | Recommendation | Why |
|---|---|---|---|
| N-A | Who fills the book | Villagers; you circle | You are not a character in the town. Steelman for clicking: spotting one yourself is a small joy. You still can; it just is not a chore |
| N-B | Does it cost to look | Only the stand, 120 | Things cost, people's time does not |
| N-C | What it earns | Visitors for finished pages, no pay for each animal | One payment more would make it a list to work off |
| N-D | Can you miss something | Never for good: what is out of season comes back | Nothing here punishes being away |
| N-E | Flowers, a hall, pen-pal letters (all in L1) | Left out | A hall for the collection is too close to a well-known series, flowers would double the list, and letters are a story of their own |

## Steps

| Step | What |
|---|---|
| N1 | The stand, the book, circling, the 13 animals there are, and the six new ones that winter has: heron, squirrel, woodpecker, fox, snow hare, northern lights; save v21 |
| N2 | The five of the warm months, before spring: frog, hedgehog, snail, moth, bat; and visitors for finished pages |

In N1 the pages show all 24, so nothing moves around later; those of N2 are in
pencil until then, and nobody comes across them. All of them can be circled: it
waits until they are about.

## How it is proven

- Over 24 towns and 30 days: a circled animal that is in season is drawn within
  3 days in 9 of 10 towns; with none circled a new one comes every 2 to 5 days
  until the season's are done.
- Hundreds of towns, winter ones too: nobody goes hungry or leaves for it
  (`zz_full.rs`, the way of #53 and #54).
- What is about is the same on every computer, and after saving and opening.
- The user's town, on a copy: every page can be finished within a year.
- Bench: as fast as before.

## Risks

- **It could feel like a checklist.** The answer is the picture itself, no
  counters, and no reward for each.
- **N1 is the bigger step**, because the winter animals come with it. If it grows
  too large, the northern lights move to N2; the book works without them.

## N2 in detail (2026-12-26)

Pictures: `art/notes2_sample.rs` (`TERRARIUM_ART=notes`). All five have been in
the book in pencil since N1; new are their second pictures, their places, a
shower, the star, and the visitors.

| Animal | Where and when | What it does |
|---|---|---|
| Frog | On a lily pad close to land, in a shower, spring and summer | Calls, its throat puffed |
| Snail | By the woods, in a shower, spring to autumn | Creeps, pulls into its shell |
| Hedgehog | By the woods, in the evening, spring to autumn | Snuffles about, rolls up |
| Moth | At a lamp if the town has one, else over grass, at night, spring to autumn | Flutters around the light |
| Bat | Over the grass at night, spring to autumn | Darts, wings up and down |

### Premise checked: there is hardly any rain

The signs in the book say frog and snail come in the rain. It rains only in the
evening before a roof leaks: 8 in 100 days at most, never twice in 12 days, and
only with needs on. So N2 needs a shower of its own.

| # | Decision | Recommendation | Why |
|---|---|---|---|
| N-F | Rain | Showers by day from spring to autumn, about one day in three, two to three hours, never more than four days apart. Only to look at: no leaks, no slower work, no better harvest | The book's signs become true, and a circled frog comes within days. Without them, frog and snail would come in dry weather and lose their rain sign |
| N-G | A finished page | A small star on its ribbon, and one more visitor a day at the stand | Seen without a counter or a sentence |
| N-H | In the dark | What is about at night is drawn a little brighter than the land | In the first picture hedgehog and bats could not be found |

The most visitors a day (20) and at a time (5) stay as they are. Whether it
rains follows from the world's seed and the day, and finished pages from the
book, so the save should stay at v23.

### Proven by

- A year in 24 towns: showers as often as said, none in winter, the same on every
  computer and after a save.
- Frog and snail are only about while it rains; circled in season, each of the
  five is drawn within 5 days in 9 of 10 towns.
- Moths are at a lamp where there is one.
- Each finished page brings one more visitor, also on days the game is closed.
- Hundreds of towns: nobody goes hungry or leaves for it. Bench as before.
- A copy of the user's town: all 24 in the book within a year.
