# Roadmap overview (2026-12-11)

One page for everything planned, in order. Detail lives in each track's
plan:

- W: `cozy-world.plan.md`
- U: `ui-and-environment.plan.md`
- O: `overseer.plan.md`
- L: this file

Status: proposed, awaiting approval.

## Where things stand

- **On main:**
  - M1 to M7: the sim, villagers, powers, the settlement, the real clock,
    time away, the living desktop, and neighbors.
  - Art phases 0 and 1.
- **In stacked PRs, not merged (CI is blocked by GitHub billing, not by
  code):**
  - #10: art phase 2 and zoom keys.
  - #11: E1, zoom levels.
  - #12: W0, the cozy world kit.

## Tracks

| Track | What | Milestones |
|---|---|---|
| W, the look | The world in the W0 style | W1 ground, W2 flora, W3 water, W4 critters, W5 weather and light, W6 lived-in town, W7 sound (with a toggle) |
| U, the UI | A paper and wood UI kit, the HUD re-dressed, motion | U1, U2, U3 |
| O, overseer (SPEC M9, expanded) | Sprigs, the catalog, placement, Charm, villagers responding, guests | O0 to O6 |
| L, life and discovery (SPEC M8, expanded) | Field notes, villager lives, weather days and festivals, daily rhythm, creative tools | L1 to L5 (below) |
| M10 | Polish and release | First run, balance, performance, builds |

## Proposed order, in four releases

1. **A "Living island":** W1, then O1 (wallet), W2, W4, L1, W3.
2. **B "Your town":** U1, U2, W6, then O0 (approval gate), O2, O3, O4.
3. **C "Neighbors' lives":** L2, O5, O6, W5, L3.
4. **D "Settle in":** L4, L5, U3, W7, M10.

Why this order:

- The ground and its life come first, since that is the current complaint.
- The UI kit lands before the shop panel needs it.
- W6's decor art lands before placement uses it.
- Villager reactions follow the things they react to.

## Track L: life and discovery (new ideas, adapted to having no avatar)

These are genre principles: real-time seasons, collecting, small daily
rituals, and neighbors with lives of their own. No avatar means you notice
and choose, and villagers do the hands-on parts.

### L1. Field notes and rare sightings (after W4)

- Click a butterfly, a fish shadow, a bird, or a flower to note it. Each
  species has months, hours, and weather when it appears, by the real
  calendar and hemisphere.
- A notebook page per species: its kit sprite, when it was first seen, and
  a line from the villager who likes it best.
- Rare sightings give a reason to look in at different times: a heron at
  dawn, a snow hare in winter, moths around the lamps on warm nights,
  firefly swarms after summer rain, and an aurora on a few winter nights.
- (Driftwood and sea glass became the daily finds, `daily-finds.plan.md`; the
  bottle letter stays here.)
- A daily shore find: a bottle letter from a
  faraway pen pal whose story continues over weeks.
- Filling pages earns Sprigs and stamps. At 25 entries the villagers build
  a **Naturalist's Hall** that shows your notes, and they visit it.

### L2. Villager lives (after O4)

- **Birthdays.** Derived from the seed and id, so nothing new is saved.
  Friends gather at the campfire, you can send a gift, and a thank-you
  letter follows.
- **Hobbies.** Fishing at the pond, sketching, gardening, stargazing, and
  tag for children. They show as idle acts, spread between friends, and add
  field notes ("{name} caught a perch").
- **Home glimpse.** The inspect panel shows a small interior scene of their
  home that fills with your gifts and their hobby things.
- **Gifts back.** Good friends sometimes tuck an item into a letter, and it
  joins your catalog for free.
- **A say in who stays.**
  - A traveler arrives as a choice of two postcards (personality and
    likes).
  - An unhappy villager writes that they are thinking of leaving, and your
    reply can change their mind.

### L3. Weather days and festival gatherings (with W5)

- **Weather that changes behavior:**
  - rain: umbrellas, puddles, and birds after worms;
  - snow: children build snowmen and footprints stay;
  - autumn: leaf piles children jump into;
  - spring: petal gusts;
  - summer: heat shimmer;
  - a rainbow after rain.
- **Festivals** (the O2 events) become gatherings: decorations go up on
  their own, villagers gather at the camp, there is festival chatter and a
  keepsake letter, and they return every year.
- **Seasonal crops you pick** per farm: pumpkins, sunflowers, or berries.
  The choice changes how fields look and the food they yield.

### L4. A gentle daily rhythm (after O5)

- **Caretaker's journal:** 3 small, optional tasks a day, for example
  "water the flower beds" (click them), "read today's letters", or "note a
  new critter". They pay Sprigs and are never required.
- **Tending without punishment:**
  - weeds appear on bare ground, and villagers or a click pull them;
  - beds left dry in a dry spell stop spreading but never die;
  - rain waters everything.
- **Town notice board:** the in-world news sign from M6 grows into a daily
  bulletin of birthdays, festivals, today's specials, and new arrivals.

### L5. Creative tools (after O3)

- **Pattern painter:** a 16 x 16 pixel editor, with an original UI, for
  banners, door colors, and the town sign.
- **Photo mode:** frames, villagers who pose, and an album. It builds on
  `--shot`.
- **Flower color breeding:** neighboring beds sometimes seed a new color
  overnight, from an original palette.
- **Stairs, ramps, and bridges:** these go into O3 placement, because W1's
  ledges and the rivers need crossings.

## Originality guard (things this project will not do)

These are signature features of one well-known series and stay out, renamed
or redesigned:

- its currency, shopkeepers, and shop names;
- a town tune;
- villager catchphrases;
- a turnip-style stalk market;
- a star rating announced by an assistant;
- wishing on shooting stars for fragments;
- a weekly performing musician;
- an owl curator, or a stargazer who visits on meteor nights;
- recipes from floating balloons;
- a miles-style points brand.

Changes this implies:

- **O6 guests:** the "musician" becomes a villager-hosted campfire evening,
  and the "stargazer" becomes a cartographer who mails you a print of your
  town's map (already applied to `overseer.plan.md`).
- **SPEC M8:** "shooting stars" becomes aurora and lamp-moth nights.
- **SPEC M9:** "cozy stars" becomes Charm, shown as blooms on the town sign.

## Decisions waiting on you

1. Approve the overseer plan (O0 to O6, decisions D1 to D6).
2. Pick which L ideas to keep (all of them, or a subset).
3. Approve the SPEC reframing:
   - M8 becomes track L;
   - M9 becomes track O;
   - shooting stars and cozy stars are renamed as above.
4. Merge #10, #11, and #12 into main once CI billing is fixed (or now,
   locally verified).
