# Plan: The shop, placing things, and town projects

**Source**: user request, 2026-12-19: "Plan the shop". Builds steps O2 and O3 of
`overseer.plan.md`, plus the town projects suggested in `daily-finds.plan.md`.
**Complexity**: Large (4 steps, S1 to S4; two PRs).
**Status**: approved 2026-12-19 ("Approve the plan"). S1 look approved the same day;
S1 to S3 are merged (PR #34, 2026-12-19). S4 started the same day ("Yes, start
projects"), its look was approved on 2026-12-20, and it is built (second PR). Each
merge needs its own yes.
**Place in the roadmap**: now, ahead of W4 (critters).

## Summary

1. **A shop** (key B, or a Shop button): 11 things always for sale, 3 specials a
   day, and 1 thing for the season.
2. **Placing:** pick a thing, see it under the mouse, click to put it down. You pay
   only then. Moving is free, and taking something away pays back all of it.
3. **Town projects:** four big things, 500 to 5,000 Sprigs, paid in pieces
   whenever you like. No deadline and no interest.

## What is for sale

| When | Things and prices |
|---|---|
| Always | Dirt path 4, gravel path 6, stone path 10, rail fence 6, picket fence 8, oak, pine, or birch 30, flower bed 40 (four colors), bench 60, lamp 90 |
| Today's specials (3 of these 8) | Stepping stones 12, brick path 14, hedge 14, fruit tree 80, signpost 70, birdbath 120, swing 180, picnic table 220 |
| In season | Spring: blossom tree 150. Summer: paper lanterns 140. Autumn: pumpkin stack 120. Winter: candle arch 260 |
| Town projects, one at a time, in this order | Fountain 500, pavilion 1,200, windmill 2,500, clock tower 5,000 |

Paths, fences, and hedges are priced per tile. Anything you have bought once stays
in your shop for good, at its price.

## Are the prices right?

Income, measured over 60 days in two test worlds: **about 115 a day** if you only
claim the gift, and **about 240** if you do everything (favors not counted).

| Goal | Sprigs | Doing everything | Only the gift |
|---|---|---|---|
| A bench | 60 | a quarter of a day | half a day |
| A corner: 12 gravel path, 2 benches, 2 lamps, 4 flower beds, 10 picket fence, 2 trees | 672 | 3 days | 6 days |
| The candle arch | 260 | 1 day | 2 to 3 days |
| Fountain | 500 | 2 days | 4 to 5 days |
| Clock tower | 5,000 | 3 weeks | 6 weeks |
| All four projects | 9,200 | 5 to 6 weeks | 11 to 12 weeks |

Small things keep the prices planned when a day paid 90 to 130, so somebody who
mostly watches the wallpaper can still buy something every day. The projects take
up what the finds add. All prices are in a data file and easy to change.

## Premises checked (in the code, 2026-12-19)

1. **The save format does not have to change.** The v12 save already holds things
   owned, things placed (with what was paid), and the undo list, all empty. A
   project is a placed thing that is not fully paid yet, so it fits as well.
2. **The roadmap put three things before the shop:** the paper and wood look for
   panels (U1, U2), the lived-in town's art (W6), and a look gate (O0). Going now
   means the shop uses today's dark panels and is re-dressed later, and the decor is
   drawn here, which takes that part out of W6. The look gate stays, as S1.
3. **Decor competes with the town for room.** Villagers build within 14 tiles of the
   fire, where you will want to decorate. They must not build on your things, and
   your things must not stop the town growing (decision S-E).
4. **Placed things have no date in the save**, so shop trees arrive full grown. The
   earlier plan had them grow.
5. **Dragging already moves the view.** While a path, fence, or hedge is in hand,
   dragging lays a line instead, and the arrow keys or WASD move the view.
6. Keys B and R are free. The mouse wheel zooms, so only R turns things.

## Decisions (approval covers these unless you change them)

| # | Decision | Recommendation | Why |
|---|---|---|---|
| S-A | When you pay | On placing, not on picking | Nothing to store, and no bag. Steelman for an inventory: buying ahead feels good. It needs a new save format and another panel |
| S-B | Refund | All of it, any time | Decorating is never punished. Full refund at the same price leaves nothing to exploit |
| S-C | Undo | Ctrl+Z, for the last 100 placements, moves, and removals | A path is many small placements, so the 20 planned earlier is too few |
| S-D | Projects | You choose the spot, then pay 50, 250, or all that is missing | Always something to save for. Taking the site away pays back what went in |
| S-E | Room for the town | A spot is refused if the next building would have nowhere to go: "The town needs that spot to grow" | Keeps the town growing by itself, which the wallpaper depends on |
| S-F | Who is in the shop | Nobody: a plain panel | The roadmap rules out a shopkeeper |
| S-G | On the wallpaper | Everything shows, and lamps and lanterns glow at night. Nothing can be clicked | Same rule as today |
| S-H | Villagers | They walk on paths and around everything else. They do not sit, comment, or ask yet | That is O5, and it changes village behavior |

## Where things can go

- On land the villagers know: grass, sand, forest floor, or a hilltop (added in S3:
  hills were refused at first, and they are much of the open land). Not on water, a building,
  a field, a ramp, a bridge, or a tree or rock, nor on treasure or a planting.
- Never where it would cut anyone off from the fire or a home, or on a villager.
- Nothing grows, gets farmed, or gets built where a thing stands. A daily find in the
  way moves, as it does now.
- At most 120 things in any 32 by 32 area and 1,000 in all, for speed.
- A refused spot shows red, and a click says why.

## Patterns to mirror

| Category | Source | Pattern |
|---|---|---|
| Player input | `finds.rs` `plant`, `sim.rs` `claim_gift` | A direct call, applied and paid at once. Not a `Command`: those belong to powers and their cooldowns |
| Data file | `data/finds.ron`, `FindsConfig::validate` | Every item, price, size, and season; checked on load |
| Daily choice | `neighbors.rs` `CHATTER_SALT` | Own stream from seed and day: village life draws the same numbers |
| Blocking | `world.rs` `set_structure` | A second layer for placed things, rebuilt after loading |
| Cut off or not | `path.rs` `relabel`, `apart` | The walk components already kept for path finding |
| Small art | `render/finds.rs` | Drawn in code at 16 px a tile, outlined, checked in every season |
| Click order | `main.rs` `clicked_on` | A thing in hand first, then as today |

## Steps

### S1. The look (your approval before the rest)
- Every item drawn, on grass and on snow, by day and at night; one decorated corner;
  and the shop panel. All as pictures.
- **You approve or change the look here**, before any of the rest is built.

### S2. Core: the catalog and placing (no visible change)
- `data/catalog.ron` and `catalog.rs`: what is for sale today.
- `place.rs`: `place`, `move_to`, `take_away`, and `undo`.
- **Tests first:**
  - every item has a unique number, a price, a size, and a picture;
  - the specials hold all day, change the next day, and each comes back within a week;
  - seasonal things are for sale only in season, but always once bought;
  - placing takes exactly the price or is refused and takes nothing;
  - place, turn, move, take away, and undo bring back exactly the same state;
  - every refused kind of spot is refused, with its reason;
  - nobody is ever cut off from the fire or their home, over many random placements;
  - the town still reaches its full size with decor packed around it;
  - villagers never build, farm, or grow trees on placed things, days away included;
  - everything survives a save, and a save that names an unknown thing pays it back;
  - with nothing placed, village life and the bench hash are the same as on main.

### S3. On screen: the shop and placing
- The Shop button and panel with Always, Today, and Yours; the thing under the mouse,
  its price, and what you would have left; drag to lay lines; fences and paths that
  join up; R, Ctrl+Z, and Esc. Click a placed thing to move or take it away.
- The morning card names today's specials.
- **Tests first:** the panel fits a 640 by 360 window, click order, lines by dragging,
  nothing clickable on the wallpaper, and drawing 1,000 things within the frame limit.
- **First PR: S1 to S3.** Useful by itself.

### S4. Town projects
- Added while drawing: the sails turn, the fountain runs (it stands frozen in winter),
  and the clock tower shows the real time.
- The site, three building stages that follow what is paid, the pay panel, and a panel
  when it is finished.
- **Tests first:** any amount up to what is missing can be paid, never more; half-paid
  projects survive a save; one at a time, in order; taking a site away pays it all back.
- **Second PR**, with its own pictures to approve.

Both PRs go through the usual gates: all tests, clippy, fmt, and the bench within its
limits. Each merge needs its own yes.

## Risks

| Risk | Likelihood | Mitigation |
|---|---|---|
| A lot of art: 23 things and 4 projects with stages | High | S1 comes first, so changes are cheap. If it drags, ship the 11 basics first |
| Decor chokes the town or traps someone | Medium | Both rules are tested with random placements; taking things away always works |
| Too many Sprigs or too few | Medium | Prices come from measured income and live in a data file |
| Clutter makes the world hard to read | Medium | The limits above, and the season and night pictures |
| The check for the town's next building makes clicks lag | Low | It runs on a click, not on every frame; measured in S2 |
| Too close to one well-known game | Medium | No shopkeeper, loans, housing, or star rating; own names and art |

## Left out, for later
Villagers sitting on benches, asking for decor, and thanking you (O5); Charm and
unlocks (O4); festivals; gifts to villagers; moving buildings; undo for shaping land
and planting forest; trees that grow.

## Acceptance
- [x] S1 look approved by the user
- [ ] S2 to S4 tests pass, with RED and GREEN commits and a report
- [ ] Today's saves open with nothing lost, and the format stays v12
- [ ] Each PR's look approved, then each merge, separately
