# Plan: Earning Sprigs as the overseer (the collecting rework)

**Source**: user request (2026-12-23): "lets plan to rework the collecting
system for sprigs. it doesnt feel good to just collect things for springs
because im not an actual player character".
**Complexity**: Large (3 steps, each its own PR and yes).
**Status**: approved 2026-12-23. E1 built on branch `villagers-find`.
**Replaces**: the clicking in `daily-finds.plan.md` (F1 to F3).

## Summary

You stop picking things up. The villagers do that, because they are the ones
who live there. You earn from what you decide: what the town makes for a
trader, and what you build that people come to see.

## What is wrong today (measured)

- `SPEC.md` calls the player "an unseen overseer", yet finds, digging, and
  planting are chores for somebody with hands and feet.
- The user's last payday was 275: 110 of it by hand (70 finds and treasure,
  40 morning gift). The rest was the village (72), building and stores (70), a
  newcomer (15), and harvests (8).
- The villagers' own work hardly pays: 13 a day, harvests and stores together,
  in 16 new towns over 10 days with nobody playing.
- Yet they have time: 33% of it spent wandering and 20% idle.

So the money comes from the player's clicks, and the town's spare hands earn
nothing. This plan turns that around.

## The three ways to earn

### 1. Villagers find things

- Shells, buttons, feathers, and the rest still turn up. Whoever wanders by
  picks one up, carries it home, and it pays.
- Children look hardest. An explorer now and then brings back a treasure.
- Nothing to click: no glints, no digging, no holes.

### 2. The trader's cart

- Every other day a trader rolls in and stops by the fire. Three crates stand
  on the cart, each with a picture, a number, and a price: 20 wood, 40.
- **You pick one.** Villagers with time to spare gather it and carry it over.
  When the cart leaves the next evening it pays for what was loaded.
- The choice is real. Wood thins the trees nearby, food comes out of the
  winter store, and stone takes the longest walks. The hardest pays best.
- Picking nothing, or not finishing, costs nothing.

### 3. Visitors

- People come over for the day to see the town, walk around, look at what you
  built and placed, and leave a few Sprigs.
- More comes from variety than from many of one thing: the tenth lamp draws
  nobody.
- Most come on market days, and for a feast, a puppet show, or fireworks
  (`sprigs-rework.plan.md`, S4).

## E2 look (approved 2026-12-24)

- A painted cart behind a donkey, led by a trader with a felt hat and a pack.
  It comes in along the road and stops by the fire.
- A click on the cart lifts its three crates over it, each with how many and
  what it pays. Pointing at one shows its name and lights up what it would come
  from (for wood, the trees).
- The one that is picked stays on the cart and fills up; people carry it over
  in their arms. Pointing at the cart shows how far along it is.
- At dusk the next day it rolls on, and what it pays shows over it.

## E2 as built

- For ten grown-ups: 15 to 25 food, 30 to 50 wood, or 20 to 30 stone, worth
  about 90 each. Prices swing by up to 40% a visit, or stone would always be
  the best pick.
- The cart is only ever seen from the side, so it rolls along one straight,
  level row, 4 to 24 tiles, and fades in and out at its ends.
- The town builds around the spot it stands on, and does not wait for it:
  waiting cost new towns houses.
- What anybody carries is drawn in their arms now, not only what is for the
  cart.

## E3 look (approved 2026-12-24)

- Visitors wear a straw hat, a short cape, and a bag; some have a parasol, and
  children a pinwheel. In winter they wear knitted hats.
- In the morning they walk in along the road; before dark they go home. The
  town sign counts them beside a small straw hat.
- They stop at what was built or placed, and what they leave shows over it.
- Pointing at one lights up what they came to see.
- Something held over the town shows its price, and how many more would come
  for it. One like many others shows no hat: nobody comes for it.
- On a market day the most come, up to six.

## E3 as built

- Every different thing brings one visitor a day, a finished project two. Each
  leaves 2 Sprigs, so the cheapest, an oak for 30, takes 15 days to pay back.
- At most 20 a day (40 Sprigs), and 4 more for a market or an event. Five at a
  time, six while something is on.
- They come into sight 20 to 30 tiles from the fire, on open land, at another
  place every day. There is not always a road.
- The hat with the number is over the card that shows the name and the price.
- A site that is not paid for yet draws nobody.

## What goes and what stays

| Now | Becomes |
|---|---|
| Clicking finds | Villagers find them |
| Digging up treasure | An explorer brings it back |
| Planting Sprigs in the hole | Gone. What is planted now is paid out in full |
| Today's favorite | Gone |
| Morning gift, claimed on a card | Part of the village's daily pay, the same 40 |
| Favors for wishes, gifts from friends | Stay: they come from caring for people |
| The village, harvests, buildings | Stay |

## A day's income (first guesses, to be measured)

| Source | Not playing | Playing |
|---|---|---|
| The village, gift included (13 people) | 112 | 112 |
| Harvests and stores | 13 | 13 |
| What villagers find | 35 | 35 |
| The trader's cart | 0 | 50 |
| Visitors | 0 to 40, by what you built | the same |
| Favors | 0 | 10 |
| **Together** | **160 to 200** | **220 to 260** |

Today's town earns about 115 unplayed, gift included, and 240 with everything
collected. The top stays where it is; the floor rises, so looking away costs
less.

## Steps

| Step | What | Needs |
|---|---|---|
| E1 | Villagers find things; the clicking goes away; the gift joins the daily pay | nothing |
| E2 | The trader's cart (pictures first) | nothing |
| E3 | Visitors (pictures first) | S4, for market days and events |

Suggested order: **E1, S4 Gatherings, E2, E3, S5 Needs**, then one balance pass
over every price.

## How it is proven

- E1: over 24 towns and 10 days, villagers bring in 25 to 45 a day, and nobody
  goes hungry or lonely for it.
- E2: each kind of order is filled in time in at least 8 of 10 towns, no kind
  is best everywhere, and a town that never picks one is no worse off.
- E3: the same Sprigs spent on ten different things bring clearly more
  visitors than on ten alike; and no decoration pays for itself in under two
  weeks.
- Sprigs earned a day are measured before and after each step.

## Technical notes

- **Finds** keep their block in the save and their daily draw
  (`finds.rs`). `pick_find` is called by a villager's new "carry" errand, not a
  click. Open plantings are paid out when an older save is loaded.
- **The errand** ranks below every need and all town work (`ai.rs`), so it
  only uses time that is wandering or idle now.
- **Ledger**: `Source` is append only; new ones are Trade and Guests. The
  pages of old days keep Gift and Plantings.
- **Save v16** in the first of S4 or E1, with the fields for both.
- **Away**: finds and visitors go on as a plain daily amount; the cart waits.
- The trader is only somebody with a cart: no shop, no owner behind a
  counter, no selling your things for you (originality guard).

## Risks

| Risk | Likelihood | Mitigation |
|---|---|---|
| Nothing left to do by hand | Medium | The cart gives one choice every other day; buildings, homes, postcards, presents, and events are the rest |
| Errands empty the woods near town | Medium | Orders are sized by what stands nearby; tested |
| Visitors crowd the town or cost frames | Low | At most 6 at a time; the sim is measured with 500 |
| Money for nothing | Medium | Unplayed income stays under one bigger home a day |

## What others do

- *Against the Storm*: goods go out through trade routes, and better standing
  pays more ([wiki](https://wiki.hoodedhorse.com/Against_the_Storm/Trade_Routes)).
- *Banished*: merchants come by boat and trade for what was put in store first
  ([wiki](https://banished.fandom.com/wiki/Trading_post)).
- *Go-Go Town!*: a better town draws tourists, and they spend
  ([PC Gamer](https://pcgamer.com/games/city-builder/go-go-town-is-a-miniature-city-builder-where-everything-is-hands-on-and-every-animation-is-adorable)).

These come from search summaries, not from playing them.

## Decisions that approval covers

1. You no longer pick up, dig, or plant anything.
2. The trader's cart is the main thing you do to earn.
3. What you build and place earns a little back through visitors.
4. The morning gift is paid without claiming it.
