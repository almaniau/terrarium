# Plan: Sprigs that decide things (the powers rework)

**Source**: user request (2026-12-21): "Lets plan for a rework of how sprigs
work because i do nopt like the current powers system it feels completely
useless". Direction chosen the same day: replace the powers AND give the town
real needs ("Why not the top two"). To spend on: building and homes, people,
and gatherings. Expeditions were not picked and are left out.
**Complexity**: Large (a look gate and 5 steps, each its own PR and yes).
**Status**: approved 2026-12-21 ("Approve the plan"). S0 comes first; each step needs its own yes.

## Summary

The five powers go away. Sprigs buy decisions you can see: what the town
builds and where, who moves in, presents, and gatherings. The town gets a few
gentle, seasonal needs, and each has a cure you can buy. Villagers still run
their own lives, and the town still grows by itself while you are away.

## Why the powers feel useless (measured)

Ten simulated days in seven towns (six new ones and a copy of the user's),
each with and without a power. Averages of the six new towns:

| | Villagers | Buildings | Ever hungry | Cost |
|---|---|---|---|---|
| Nothing | 12.0 | 7.5 | never | 0 |
| Gift supplies, daily | 12.3 | 7.8 | never | 200 |
| Bless harvest, whenever ready | 12.8 | 7.5 | never | 150 |
| Send traveler, once | 13.2 | 9.2 | never | 50 |

Towns differ by a person or two by luck alone, so only Send traveler shows a
clear effect.

1. **The town wants for nothing.** All four needs sat at 82 to 99% in every
   run. Gift and Bless solve a problem that does not exist. Gifted wood only
   piles up (about 160 by day ten, against about 27).
2. **Send traveler stops at 16 villagers** (`neighbors.ron`, `town_cap`).
3. **Bless is weakest in winter**, when berries regrow at 25%
   (`ecology.ron`), and the town lives on its fields anyway.
4. **Wishes make powers an errand.** Granting one pays back the whole price
   and 20 more (`economy.ron`, `favor`), so nothing is ever decided.
5. **Hearts lead nowhere.** They bring a note now and then, and nothing else.

## Show it, never explain it (user, 2026-12-21)

The first look was turned down: "it looks too "claude" i dont like how the text
has to guide you through everything all the time". These rules replace the
belt, menus, and panels described below wherever they differ.

1. **No sentences** in anything Sprigs are spent on: no subtitles, no hints,
   no headings. Only names, numbers, and prices.
2. **The town shows the effect** before you pay: a well held over a field
   turns it green, and a bigger home stands there see-through.
3. **No panels of cards.** Things stand on one shelf at the bottom, or are
   clicked where they are. A building is moved by picking it up.
4. **A name appears only on what the mouse is on.** Icons alone are often
   misread (Nielsen Norman Group), so everything has a name to find.
5. **Villagers show wants** by thinking of them, and needs show on the house,
   the field, or the person. No warning marks.
6. A hint may appear only when somebody is stuck, and as a picture.

Sources: Tiny Glade has no words on screen, though one reviewer took about 20
minutes to grasp it (GameLuster); people skip tutorial text (Puzzledorf's
developer); teach by trying, and help only when stuck (Game Developer).

## What replaces them

The belt keeps its place and its fold. Its buttons become **Build** (4),
**Invite** (5), and **Gather** (6). Presents are given from a villager's
panel. All prices are first guesses in RON; the user's town earns about 100
to 190 a day.

### Build

- **Choose what comes next, and where.** A ghost shows whether it fits. It
  uses the town's own rules, so nobody gets walled in. Villagers do the
  building; the Sprigs pay for the materials.
- **Move** a finished building; its people and fields go with it.
- **Improve homes**, one house at a time:

| Thing | Price | What it does |
|---|---|---|
| Home / farm / well / storehouse | 120 / 150 / 100 / 200 | One more than the town would build by itself |
| Move a building | 40 | The same building, somewhere else |
| Bigger home | 180 | Sleeps 4, not 2 |
| Hearth | 90 | Warm in winter |
| Garden | 60 | A little food, and a prettier house |
| Roof and door color | 20 | Looks only |

- If you choose nothing, the town builds as it does now, for free.
- With bigger homes the town can hold 24 villagers, not 16.

### Invite

- Each day brings **two postcards** from people who would like to move in,
  with a face, a personality, traits, and what they like.
- Inviting one costs 80 and needs a free bed. The postcards change every day;
  ignoring them costs nothing.

### Presents and friendship

- Each villager likes 2 of 6 kinds of present, shown once you know them.
  Prices are 15 to 60, with one present per villager a day.
- **Hearts start to matter:**
  - 2 hearts: they work a little faster on what you asked for;
  - 3 hearts: now and then they give something back;
  - 5 hearts: they take on one thing for good, such as mending or watering.

### Gather (changed 2026-12-23)

The paid picnics, campfires, and market days were turned down: "I think its
illogical to have to pay to bring people together, i think it makes more sense
for it to be natural for them but then it would make sense for me to pay for
things that actually cost money". The rule: an event costs Sprigs when
something is used up or somebody is hired.

**By themselves, for free:**

| Gathering | When | What helps it |
|---|---|---|
| Picnic | A nice day, a few friends free, food in store (it uses a little) | A picnic table or a bench: they meet there, and more join |
| Campfire evening | Some evenings after dark, at the fire | Benches and lamps nearby: more come, and stay later |
| Market day | About once a week, once there are stalls | Stalls, bought once (about 200) |

**Paid, on the evening you pick** (**Gather**, 6, on the shelf):

| Event | Price | What it pays for | What it brings |
|---|---|---|---|
| Feast | 150 | Food shipped in | The whole town eats together; the store is not touched |
| Puppet show | 250 | A traveling troupe | Everyone comes; friendships grow fastest |
| Fireworks | 400 | The fireworks | The biggest lift in spirits |

- One gathering at a time. Friendships between those who come grow, and
  **good spirits** follow: for two days they work faster.
- Prices are first guesses, to be measured.

### Needs

Each is announced a day ahead by letter, shows on the building or villager,
and has a cure you can buy.

| Need | When | If you do nothing | The cure |
|---|---|---|---|
| Cold homes | Winter | People in them sleep longer and work less | A hearth |
| Dry fields | A dry week in summer | Fields far from a well give half | A well |
| Storm damage | Now and then, all year | One roof leaks until the town mends it, about 3 days | Pay 30 to have it mended today |
| Crowded homes | When families grow | No more children, and lower spirits | A home, or a bigger one |
| Low spirits | After long quiet weeks | Slower work | Any gathering; an event you pay for ends them at once |

**The limit, tested:** a need never kills anyone, never makes anyone leave,
never destroys anything, and always passes by itself. None begins while you
are away.

### What happens to the old powers

| Power | Becomes |
|---|---|
| Shape land, Plant forest | Tools in a **Land** tab in the shop, same prices, now with undo |
| Gift supplies, Bless harvest | Gone |
| Send traveler | Invite |

Sprigs already saved stay as they are.

**Wishes** ask for the new things: a tree or a bench near home, a hearth, a
gathering, or a new neighbor. Granting one no longer pays the price back. It
gives hearts and 20 Sprigs, so spending is a real choice.

## Steps (each: RED, GREEN, evidence, its own PR, and its own merge yes)

| Step | What | You see |
|---|---|---|
| S0 | **Look gate**: the new belt, the build menu, postcards, presents, the three gatherings, home improvements, and the marks for needs | Pictures to approve; nothing in the game |
| S1 | **Build**: choose, place, and move buildings; the Land tab with undo; Gift and Bless go away; save v13 | You plan your town |
| S2 | **Homes**: bigger homes, hearths, gardens, colors, and room for 24 | Houses differ |
| S3 | **People**: postcards, presents, likes, and what hearts do; Send traveler goes away; the new wishes | You choose neighbors |
| S4 | **Gatherings** and good spirits | The town comes together |
| S5 | **Needs**, then a balance pass over every price | Spending answers something |

Needs come last on purpose, so that every need has its cure from its first
day. Until S5, hearths only look warm.

## How "useful" is proven

The same experiment becomes a test. For each thing Sprigs buy, except colors,
towns with it and towns without it are simulated and compared:

- every purchase must move the number it promises by a clear margin, more
  than towns differ by luck;
- a town that never spends must still be content, with nobody lost;
- no single purchase may be best all the time.

## Technical notes

- **Save v13**, once, in S1, with every new field defined up front. v12 is
  frozen in `save/v12.rs`, and old wishes run out in their 3 days.
- **`Command`** (`player.rs:58`): the old variants stay so that old saves
  decode, but only the land tools still run. New variants are appended.
- **Sites** reuse `find_site` and `walls_in` (`camp.rs:325`), so a chosen site
  follows the same rules as the town's own.
- **Undo for land** stores the heights and terrain it replaced, in the undo
  list the shop already has (`place.rs:542`).
- **Side random streams** for postcards, likes, and needs, salted like
  `NAME_SALT`, so they do not shift the sim's other draws.
- **The bench hash changes** when the sim does, once per step, with the reason
  recorded. The bench stops using the retired powers in S1.
- **Time away** (`quiet_day`): chosen buildings go on; needs do not start.
- **No windows on the user's screen.** Pictures come from the windowless
  picture mode. A live trial is asked for first.

## Changed while building S1

- The new fields are one block of their own (`estate`) after the v12 save. No
  older block changed its shape, so `save/v12.rs` was not needed.
- An untouched town keeps its old hash. The bench hash changed only because
  land edits are now in the undo list, which is part of the hash: with that
  one note switched off the old hash comes back.
- A wish for food is granted by a farm or a well the player chose.
- Invite does what Send traveler did until S3 brings the postcards.
- Gather is not on the shelf until S4, as it would do nothing.

## S4 in detail (2026-12-23)

- **State**, saved as one more block (save v17): the gathering now (kind,
  place, end, who is asked, their spot, whether they came), the event paid for,
  the last day each kind was held, and who is in good spirits until when.
- **Free ones** start inside a window of the day, by a random stream of their
  own: a picnic about noon on some days (not in winter, food in store), a
  campfire at dusk on some days, a market every 7 days from the day after the
  first stall stands. There is no weather, so a nice day is any but a winter one.
- **Paid ones** start in the next evening window. Paid inside the window, they
  start at once. Until they start, a second click gives the Sprigs back. Days
  away do not use one up: it waits for the next evening somebody is there.
- **Who comes**: a free one asks a host and those closest to them; a paid one
  asks everybody. Whoever is hungry, worn out, or out exploring stays away.
  Those asleep get up for a paid one if they are rested enough.
- **What it does**: whoever came knows everybody else there better, and is in
  good spirits for some days, which makes gathering and building quicker. A
  feast fills everybody up without touching the store.
- **Stall**: a new thing in the shop, 200. Fruit, flowers, and crafts are three
  things, not three turns of one: a stall is 3 tiles wide, and a turn would
  swap its sides.
- Tables, blankets, and the booth are only there while it lasts, and block
  nobody.

## S4 as built

- Events look for an open lawn: a tree or a house that would stand in front is
  worth a longer walk. A stall opens for every three who come, so a market has
  more buyers than sellers.
- Pointing at an event on the shelf shows it in the town, faint, where it would
  be. Once paid it says Tonight, or Tomorrow after its hour.
- Good spirits make work take two thirds of the time (150%, not 125%: at 125% a
  home went up only a minute sooner).

## S5 look (approved 2026-12-24)

- **The town sign** shows a small picture while the town needs something, one at
  a time: a snowflake, a bent plant, a house with a hole, a bed, or a rain
  cloud. The mouse on it shows its name. This takes the place of the letter a
  day ahead, which would have been text to read.
- **A cold home** has icicles and blue windows, and whoever lives there thinks
  of a fire. The home is clicked and gets a fireplace, as now (90).
- **A dry field** is pale and its plants lie down. A well held near it turns it
  green before it is paid for (100).
- **A leaky roof** follows a night of rain. The home gets one button more, Mend
  roof (30). Left alone, somebody mends it in about 3 days.
- **No bed**: somebody sits by the wall and thinks of a bed. A bigger home (180)
  or one more home (120) gives them one.
- **Low spirits**: a small rain cloud over some heads. Any gathering lifts it,
  also a free one; pointing at a paid one shows them glad already.
- Rain is new. It is only seen on the night before a roof leaks.
- The switch that turns needs off goes in the menu of the tray icon.

## S5 as built

- The save keeps one need at a time, since when, who and what it is about, and
  the last day of each kind. Save format 20.
- With less than 5 food a person in the store nobody is slowed at anything, and
  food is never gathered more slowly.
- **Changed from the plan: a cold or leaking home does not make anybody sleep
  longer.** In 240 winter towns it left the store empty 6% longer, which breaks
  the limit. They still work at 80%.
- Town needs in the tray ends the need of the moment too, and turns only its own
  line in `settings.ron`.
- **Balance pass:** 24 towns for each thing on sale, with it and without it. No
  price changed, and nothing is best at everything. One thing did nothing: a
  second storehouse (200), as villagers stop gathering at 6 food a person
  however much room there is. Now each storehouse adds 30 to that.
- Not measured: moving a building and the land tools, which have no number.

## Files to change

| File | Steps |
|---|---|
| `terrarium-core/src/{player,sim,camp,config}.rs`, `data/{powers,buildings,economy}.ron` | S1, S2 |
| `terrarium-core/src/save.rs`, `save/v12.rs` (new) | S1 |
| `terrarium-core/src/{neighbors,away,chronicle,ai}.rs`, `data/neighbors.ron` | S3, S4, S5 |
| `terrarium-core/src/{gather,troubles}.rs` (new), `data/{gatherings,troubles}.ron` (new) | S4, S5 |
| `terrarium/src/{hud,ui,shop,targeting,main}.rs`, `art/` | every step |
| `SPEC.md`, `docs/art/STYLE.md`, `.claude/tdd/sprigs-*.tdd.md` | every step |

## Risks

| Risk | Likelihood | Mitigation |
|---|---|---|
| Needs feel like nagging | Medium | At most one new need at a time, announced once, always passing by itself; S5 has a switch in `settings.ron` |
| Spending becomes a chore | Medium | A town that never spends stays content (tested) |
| Badly placed buildings block the town | Medium | The town's own site rules and the tests that guard them |
| 24 villagers make the town crowded or slow | Low | The sim is measured with 500; the look is checked in S2 |
| Too close to a well-known series | Low | The originality guard in `roadmap.plan.md` holds: no housing loans, no star rating, no shopkeeper |

## What this replaces in older plans

- `overseer.plan.md`: gifts (O5), plots, and moving buildings (O6). Charm (O4)
  stays for later.
- `roadmap.plan.md`: "a say in who stays" and "gifts back" (L2) come early,
  in S3.

## Decisions that approval covers

1. The five powers go away; only the two land tools stay, in the shop.
2. Needs slow the town down but never harm anyone.
3. The town may grow from 16 to 24 villagers.
4. Granting a wish no longer pays the price back.

## S2 as built

- Every bed a bigger home adds makes room for one more villager: 16 with none, 24 with four or more.
- A garden is a fenced plot of two tiles by the front of its home. It is dug only where it blocks no way and no site the town still needs, so now and then a home has no room for one.
- A garden brings in 6 food a day at 100% season (3 was within luck).
- A clicked home has no panel: tokens stand beside it, and pointing at a bed names who sleeps there.
- Save format 14: which side a garden is on, in the byte that said whether there is one.

## S3 as built

- Two postcards a day. Who invites them gets exactly who is on the card: looks, name, personality, and likes come from one number (the soul), which newcomers keep in the save.
- The panel about a villager stays closed until About is clicked: the picture approved in S0 has none.
- Follow, Rename, and About stand beside the presents, as the closed panel would have hidden them.
- What has to wait for the next day is called "Tomorrow" under the mouse.
- Save format 15. Open wishes of the retired kinds (trees, food, land, company) are dropped when an older save is loaded.
