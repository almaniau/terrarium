# Plan: Earning Sprigs by hand (daily finds and more)

**Source**: user request, 2026-12-19: "Is there no way to earn sprigs like how
in animal crossing you earn bells?", then "Yes, plan it first", then "do research on
animal crossing bells and how to implement into this".
**Complexity**: Medium to large (3 steps, F1 to F3).
**Status**: approved 2026-12-19 ("Approve the plan"); F1 to F3 built 2026-12-19, see
`.claude/tdd/daily-finds.tdd.md`. The look and the merge each need their own yes.
**Place in the roadmap**: after O1, before W4.

## Summary

Four ways to earn by hand, modeled on what makes Bells work, with this game's
own names, art, and rules:

1. **Daily finds:** 8 small things a day to spot and click.
2. **Today's favorite:** one kind of find pays double, named on the morning card.
3. **The day's treasure:** one buried spot a day; each dig pays more. Then you
   can plant Sprigs in the hole and collect double three days later.
4. **Paid favors:** answering a villager's request pays back its cost and 20 more.

## What the research says

New Horizons only. Numbers come from a fan wiki (Nookipedia), not from Nintendo.

| How Bells work | Numbers | Here |
|---|---|---|
| Many small things to pick up and sell | Shells sell for 60 to 900, fish for 100 to 15,000 (median 1,000 of the 69 of 80 read) | Daily finds, common to rare |
| One jackpot a day | One money rock: 8 hits pay 100 up to 8,000, 16,100 in all, so the last hit is half. It runs on a timer | The day's treasure, with no timer |
| Planting money | Bury up to 1,000 in a glowing spot and the tree gives 3,000; more can pay triple, by luck | Planting Sprigs, a fixed return |
| A daily reason to change plans | One "hot item" a day sells for double | Today's favorite |
| Villagers | Favors earn thanks and gifts (no Bell amounts on the page) | Paid favors |
| Big things to save for | House steps from 98,000 to 2,498,000, 5,696,000 in all | Town projects, with the shop (see "Next") |
| No pressure | The producer said the landlord waits forever and adds no interest | Nothing here expires, withers, or runs on a timer, except that each day's finds and treasure are replaced, and requests lapse after 3 days as they do now |
| A weekly price gamble | Turnips spoil after a week | Left out: the roadmap rules it out, and it punishes absence |

**The main lesson:** Bells matter because there is always something bigger to
save for. Sprigs only buy powers today, so earning more helps only once the shop
(O2) and placement (O3) exist.

**Not found:** a reliable figure for what a player earns in a day, so the pay
below is balanced against this village's income, not against Bells.

Sources:
- https://nookipedia.com/wiki/Bells
- https://nookipedia.com/wiki/Money_rock
- https://nookipedia.com/wiki/Money_tree
- https://nookipedia.com/wiki/Shell
- https://nookipedia.com/wiki/Fish/New_Horizons
- https://nookipedia.com/wiki/Nook%27s_Cranny
- https://nookipedia.com/wiki/Loan
- https://nookipedia.com/wiki/Turnip
- https://www.nintendo-insider.com/animal-crossing-new-horizons-interview-multiplayer-turnip-prices-tom-nook-and-more/

## Premises checked

1. **This is partly planned already.** Roadmap L1 has "a daily shore find:
   driftwood, sea glass, or a bottle letter". Daily finds replace the first two.
   The bottle letter and its story stay in L1.
2. **Beaches are far from most camps.** Sand tiles near the camp, measured on a
   copy of the user's world and four new ones:

   | World | within 20 tiles | within 32 | within 64 |
   |---|---|---|---|
   | The user's | 0 | 36 | 143 |
   | Seeds 42, 7, 5, 11 | 73, 0, 0, 0 | 168, 81, 7, 8 | 580, 463, 454, 196 |

   Left to chance, shells would almost never appear, so one find a day is kept
   for the nearest shore. Grass, woods, and hills are plentiful within 32.
3. **The save must change (v11 to v12).** What was picked up has to be
   remembered, and the overseer block has no room for it. All of this plan's state
   goes in at once, so there is one save change, not three. The bench hash changes
   once for that reason, one more than `overseer.plan.md` allowed.
4. **A yellow sparkle already means "a gift is waiting"**, so finds get a small
   white glint instead.
5. **Villagers already ask for favors**, about one every two days, and answering
   pays nothing today. The overseer plan's flat 30 (O5) would lose you money on
   some: a traveler costs 50. So a favor pays back what the power cost, plus 20.

## Decisions (approval covers these unless you change them)

| # | Decision | Recommendation | Why |
|---|---|---|---|
| F-A | Pay or sell | Picking up pays at once | No bag or shop to manage. Steelman for selling: a trip to the shop is a nice ritual. It can come with the shop (O2) |
| F-B | Missed days | Finds do not pile up; each day's 8 replace the last | A reason to look in, with nothing owed after a break |
| F-C | Who picks | Only you. Villagers walk past | These are yours. Villagers already earn through the village |
| F-D | Pay | See the table below | Doing everything roughly doubles a day's income. Worth doing, never required |
| F-E | On the wallpaper | You see the things, without the glint, and cannot click them | Same rule as today: playing happens in play mode, and the desktop stays calm |
| F-F | Planting | 20 Sprigs in, 40 back after 3 days, one a day, no luck involved | Rewards coming back, and is never a gamble. Ripe ones wait for you forever |

**A day's income, doing everything** (worked out from the amounts, not simulated):

| Source | Sprigs a day |
|---|---|
| The village and the morning gift (today) | about 115 |
| 8 finds: common 5, nice 12, rare 40 (75%, 20%, 5%) | about 65 |
| Today's favorite, paid double | about 10 |
| The day's treasure: digs pay 2, 3, 5, 8, 12 | 30 |
| Planting, after what you put in | 20 |
| Favors, after the power's cost | up to 10 |
| **Together** | **about 250** |

## What turns up

| Land | Common (5) | Nice (12) | Rare (40) |
|---|---|---|---|
| Beach | Shell | Sea glass | Pearl |
| Grass | Lost button | Four-leaf clover | Old silver coin |
| Woods | Pinecone | Bright feather | Amber |
| Hills | Smooth pebble | Quartz | Geode |

**Where.** 5 within 32 tiles of the camp, 1 on the nearest shore within 64, and
2 anywhere on known land, which grows as villagers explore. If there is no shore
in reach, that one joins the 5. Never under fog, in water, on a farm, behind a
tree, or on a building, and never two on one tile.

**How you find them.**
- The morning card says "8 things to find today" and names the favorite, for
  example "Pinecones pay double".
- Each has a soft white glint that keeps its size when you zoom out.
- Clicking shows "Sea glass: 12 Sprigs", and the ledger gets a "Finds" row.

**Today's favorite** is a button, a pinecone, or a pebble (never a shell, with one
beach find a day), and at least 2 of the 8 finds are that kind.

**The day's treasure** is a small mound of turned earth within 48 tiles of the
camp. Five clicks dig it out, and you can stop and come back that day. The last
one leaves a hole. Click it to plant 20 Sprigs or leave it; an empty hole closes
when the day turns. A planting grows through three small stages, then glints.

## Patterns to mirror

| Category | Source | Pattern |
|---|---|---|
| Player input that pays | `sim.rs` `claim_gift`, `overseer.rs` `pay_gift` | A direct call like a command; paid at once, on today's page |
| Once a day | `overseer.rs` `turn_day` | A remembered day; a clock moved back gives nothing new |
| Own random stream | `neighbors.rs` `CHATTER_SALT` | Seed, salt, and day, so village life draws the same numbers |
| Save block | `save.rs` `SaveV11` | Append a block, bump the version, keep an arm for the old one |
| Small ground art | `render/clutter.rs`, `art/kit.rs` | Drawn in code at 16 px a tile, in the atlas |
| Picking | `render/entities.rs` `pick_villager` | Nearest within 8 screen pixels |

## Steps

### F1. Core: finds, the favorite, and paid favors (no visible change)
- `data/finds.ron`: every amount, distance, kind, and chance, checked on load.
- `finds.rs`: today's finds and favorite, rolled when the day turns;
  `SimState::pick_find` pays through a new `Source::Finds`.
- `neighbors.rs`: an answered request pays the power's cost back once, plus 20
  for each villager it answers, through `Source::Favors`.
- `save.rs`: v12 appends one block with room for F2's treasure and plantings.
- **Tests first:**
  - 8 a day on allowed tiles, none under fog, one on the shore when there is one;
  - the same seed and day give the same finds and favorite, which pays double;
  - a pick pays once, shows in the ledger, and respects the 99,999 cap;
  - new ones at the turn of the day, none from moving the clock back, and only
    one day's worth after time away;
  - a find that gets built on, flooded, or farmed moves to a new spot;
  - answering a request never leaves you with less, for every power;
  - every older save loads with its contents kept;
  - while nobody picks or answers, village behavior hashes the same as on main.

### F2. Core: the day's treasure and planting
- `SimState::dig`, `plant`, and `gather`, in the same block and ledger. Planting
  is a trade, so the ledger shows only what it gains.
- **Tests first:**
  - five digs pay 2, 3, 5, 8, and 12, and a sixth pays nothing;
  - a half-dug treasure survives a save;
  - planting takes 20 or is refused, and gives 40 once after 3 days, days away
    included;
  - a ripe planting waits 60 days and still pays;
  - 60 days of doing everything earn 220 to 280 a day, the village included.

### F3. On screen, then your look at the art
- 12 small finds, the mound and hole, three growing stages, the glint, the
  notices, the card lines, and two or three new ledger rows (four are spare in
  the smallest window).
- Click order: an aimed power, then a find or treasure, then a villager, then a
  building. Small things go first because they are soon gone.
- **Tests first:** that order, the hit size at near and far zoom, nothing
  clickable on the wallpaper or under a panel, and texts that fit.
- Pictures in summer, winter, and at night, near and far. **You approve the look
  before any merge.**

One PR with all three steps. The usual gates: all suites, clippy, fmt, and the
bench within its limits.

## Next, if you want it (not part of this approval)
Something to spend on. The shop and placement (O2, O3) could move ahead of W4,
with **town projects** added: one shared goal at a time, such as a fountain
square, paid in pieces with no deadline and no interest, at prices from about 500
to 5,000 (2 to 20 days of income). Shop prices in `overseer.plan.md` assumed 90
to 130 a day, so they need another look then.

## Risks

| Risk | Likelihood | Mitigation |
|---|---|---|
| Too hard to spot, above all on snow | Medium | Dark outline, the glint, 5 of 8 near camp; judged in winter pictures |
| Clicks meant for a villager take a find | Low | Small hit size; a second click reaches the villager |
| Too many Sprigs before the shop exists | High | All numbers in RON; shop prices are set later, with finds counted |
| Too close to one well-known game | Medium | Planting is the closest, so it has a fixed return, no luck, and its own sprig art. No Bells name or bag, money rock, shopkeeper, landlord, turnips, fossils, or tree shaking |
| One-way save again | Certain | Back up before updating the game, as before |

## Left out
Selling, interest on savings, a price market, a collection book (L1's field
notes), finds by season or weather, and villagers bringing you things.

## Acceptance
- [ ] F1 to F3 tests pass, with RED and GREEN commits and a report
- [ ] Old worlds load with nothing lost
- [ ] The user approves the look, then the merge, separately
