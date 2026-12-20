# Plan: Overseer mode (the unseen caretaker)

**Source**: user request (`/ecc:plan`, 2026-12-11), free-form.
**Complexity**: Large (7 milestones, O0 to O6).
**Status**: approved. O1 built (`.claude/tdd/overseer-o1.tdd.md`); each later
step needs its own yes. O1 landed as save v11, not v9: cuts and islands took
v9 and v10 first.

## Summary

You stay unseen and have no avatar. You earn a currency from the village's
life, buy decor and landscaping from a catalog drawn with the W0 world kit,
and place it on the tile grid. Villagers live in what you make: they sit on
your benches, walk your paths, comment, ask for things, and write thanks.
A town appeal score unlocks items and visiting guests. Villagers keep
building their own homes, farms, and stores, and you curate everything
around them.

## Premises checked

1. **A currency already half exists.** Influence (`player.rs`,
   `data/powers.ron`) regenerates per day and per villager, is capped at
   100, pays for the five powers, and is what the morning gift grants. A
   second currency would give you two meters. **Recommendation: one wallet.**
   Influence becomes the new currency: old saves convert 1:1, powers keep
   their costs and cooldowns, and the cap is lifted (the wallet is
   bounded at 99,999).
   - Steelman for two meters: influence for "miracles" (gift supplies,
     bless, traveler) and currency for things. It keeps power pacing exactly
     as today. Rejected: two meters is more to read, and both are "points I
     earn by the village existing".
2. **"16 px tile grid"**: the running world is still drawn at 8 art px per
   tile. It becomes 16 px in W1, so placement (O3) waits for W1.
3. **The hash cannot stay identical.** `SimState::hash` hashes the whole
   save encoding (`sim.rs:940`). Adding any saved field (wallet, placed
   items) changes the bench hash, even when it is empty. The plan limits this
   to **two intentional changes**, each recorded with its new value:
   - O1 adds the overseer block to the schema and turns influence into the
     wallet.
   - O5 adds new request kinds, which shifts the daily request draws.

   Every other milestone must leave the bench hash bit-identical, and the
   determinism tests (same seed and commands give the same hash) keep
   guarding every milestone.

## Roadmap placement

```
W0 done -> W1 ground (16 px) -> O1 wallet (core and HUD; can run in parallel)
        -> W2 flora -> W4 critters -> W3 water -> W6 lived-in town
        -> O0 overseer sample gate -> O2 catalog -> O3 placement -> O4 appeal
        -> O5 villagers respond -> O6 visitors and plots -> W5 weather -> W7 sound
```

- O1 needs no new art, so it can land right after W1.
- O2 to O6 reuse W6's decor art (fences, lanterns, flower boxes, gardens),
  so they follow W6 rather than duplicate it.
- W6's "decorations appear as the town grows" becomes partly yours: W6
  draws the art, and O3 lets you place it.

## Decisions (recommended; approval covers them unless you change them)

| # | Decision | Recommendation | Why |
|---|---|---|---|
| D1 | Currency | One wallet that replaces influence. Working name **Sprigs**; the name lives in RON, so it can change | One number to read; earned from village life; original name |
| D2 | Who builds | **Villagers keep building** homes, farms, stores, and wells on their own. You place decor and landscaping, can mark a **plot** they use next, and can move finished buildings | The away and desktop loop depends on the town growing while you're gone; tiers, AI, and the bench measure it. Steelman for "only what I place": full control. Offered later as a setting if wanted, not the default |
| D3 | Refunds | Removing decor refunds **100%** of what you paid. Land shaping and forest planting are not refunded, but **undo** reverses them exactly | Redecorating is never punished (cozy), and there is nothing to exploit when the refund equals the price |
| D4 | Undo | The last **20** overseer edits, kept in the save, exact (land edits store the elevations they replaced) | Exact undo of land shaping needs the old heights; a bounded journal keeps it small and deterministic |
| D5 | Grid | Items have 1x1, 2x1, or 2x2 footprints on world tiles and 4 rotations | Matches the 16 px kit and the tile sim |
| D6 | Rotation of specials | Seeded by (world seed, calendar day) on its own salted stream | Never shifts sim draws (mirrors `NAME_SALT`), and is the same for everyone on that day of the world |

## 1. Currency (Sprigs)

**Earning.** Everything is settled once per game day at the rollover, in
`terrarium-core`, and is deterministic.

| Source | Amount (starting values, in `data/economy.ron`) |
|---|---|
| The village itself | 20 + 4 per villager |
| Harvests | 1 per 4 food the fields brought in that day |
| Crafts | 25 when a building finishes; 5 per 10 wood or stone stored |
| Visitors | 15 when a traveler settles; guests (O6) tip 10 to 40 |
| Town appeal | appeal level x 8 per day (O4) |
| Morning gift | 40 (it gave influence before, so it carries over) |
| Answered requests | 30 (O5) |

A town of 12 makes roughly 90 to 130 a day. A bench is about half a day,
a lamp about one day, and a pond or a big special 3 to 6 days. All of it
is tunable in RON and checked by an economy test.

**Stored.** A new overseer block holds:

- the wallet: `u32`, at most 99,999;
- today's ledger: amounts by source;
- the catalog you own;
- placed items;
- the undo journal;
- the appeal score.

It is appended after the player block, the same way the player block was
added in save v3. This is save v9; the v8 body is frozen in `save/v8.rs`
per the existing pattern. On loading a v8 save:

- influence becomes Sprigs 1:1;
- the catalog starts empty and nothing is placed;
- appeal is computed on the first day.

**Shown.**

- **HUD:** the wallet with a small sprig glyph replaces the influence meter,
  and powers show their cost in Sprigs.
- **Ledger panel:** clicking the wallet opens a panel showing where today's
  Sprigs came from (ledger lines), so earning is visible and readable.

## 2. Catalog and shop

**Data.** `data/catalog.ron` holds the items and `data/economy.ron` holds the
income, refund, and appeal numbers. Each item has:

- a stable numeric `id`;
- a name, a category, a footprint, and a price;
- an `appeal` value;
- the kit art it uses;
- an `availability`, one of `Always`, `Rotating`, `Season(S)`,
  `Event(name)`, or `Appeal(level)`, plus `Owned` re-order.

| Category | Always (basics) | Examples of specials |
|---|---|---|
| Paths | dirt 4, gravel 6, stone 10 per tile | brick 14, stepping stones 12 |
| Fences | picket 8, rail 6 per segment | hedge 14, woven willow 16 |
| Seating | bench 60 | swing 180, picnic table 220 |
| Light | lamp 90 | paper lanterns 140 (summer), candle arch 260 (winter) |
| Flowers | flower bed 40 (4 colors) | wildflower patch 30, tulip row 70 (spring) |
| Trees | oak, pine, birch sapling 30 each | fruit tree 80, blossom tree 150 (spring), maple 120 (autumn) |
| Water | none | small pond 2x2 300, fountain 450 (appeal 3) |
| Home decor (for villagers' homes) | window box 50, mailbox 40 | weather vane 160, wind chime 120, porch lantern 110 |
| Land tools (powers 4 and 5) | raise or lower land 10 per stroke, plant forest 15 | none |

**Availability rules.**

- **Basics** (paths, fences, bench, lamp, flower beds, oak, pine, and birch,
  and the land tools) are always in stock.
- **Today's specials:** 4 items from the `Rotating` pool, chosen per
  calendar day (D6). They change at the day rollover.
- **Seasonal:** `Season(S)` items are in stock all season, every year.
  **Events** are short original festivals on fixed calendar dates that
  return each year:
  - Blossom Fair (spring);
  - Long Evening (summer solstice week);
  - Lantern Walk (autumn);
  - First Frost Market (the first winter week).

  The dates live in RON.
- **Owned:** anything bought once can be re-ordered at any time, at its
  price, from the "Mine" tab, whatever the season or rotation.
- **Unlocks:** `Appeal(n)` items show as locked, with a hint, until appeal
  level n.

**Shop UI.** The shop is an original panel in the existing UI style. It has
four tabs: Basics, Today, Season and event, and Mine. Each card shows the
art, name, price, and footprint. Picking a card goes straight into placement
with that item (buy-on-place): nothing is charged until you confirm the
placement.

## 3. Placement mode

- **Opening it:** a key (B, "build") or the shop opens it. Keys 4 and 5 open
  it with the land tool or the forest tool armed, so the old powers are now
  tools in this mode.
- **Ghost preview:** a translucent item follows the cursor, snapped to
  tiles, and is tinted valid or invalid. A tag shows the cost and your
  balance after paying. A click confirms; R or the wheel rotates; Esc
  leaves.
- **Editing:** move (pick up and put down, free), rotate in place (free),
  remove (refund per D3), and undo (Ctrl+Z, journal per D4).
- **Validity, checked in core:**
  - the item is in bounds and on suitable ground (ponds on land, nothing on
    water except bridges later);
  - it is not on the camp, a building footprint, its door tile, crop fields,
    or a villager's reserved site;
  - after placing it, every home and the camp still connect by walkable
    tiles (flood fill);
  - there is a per-chunk item cap (clutter and performance).
- **Sim commands:** `Place { item, tile, rot }`, `Move { id, tile, rot }`,
  `Remove { id }`, and `Undo`. They are appended to `Command`, so the
  existing variants and their encoding are untouched and the bench is
  unaffected. Rejections reuse `Rejection` with new appended reasons
  (`NotEnoughSprigs`, `Blocked`, `WouldCutOffHome`, `TooCrowded`).
- **Ornamental trees** are placed objects that grow through sapling, young,
  and full by days. Villagers never chop them. Fruit trees drop a little
  food into the camp in summer and autumn. Forest tiles from the forest tool
  stay terrain, as today.

## 4. Villagers respond, and town appeal

- **Appeal.** A daily score computed in core and shown as **Charm**, levels
  1 to 5:
  - the appeal of items within the town radius;
  - plus variety (distinct categories);
  - plus paths that link homes to the camp;
  - plus average hearts;
  - minus crowding, above a density per chunk.

  Each new level unlocks catalog items and income (section 1), and from
  level 2, guests (O6). Charm shows as blooms on the town sign, not as a
  star rating. A level gained is a chronicle event and a letter.
- **Benches and paths.** Idle and social villagers walk to a free bench
  within range and sit (the art already has a seated pose). Placed path
  tiles cost less to the pathfinder, so routes bend onto them and worn paths
  follow your layout.
- **Comments.** New chatter templates react to recent placements in view of
  their home, for example "{name} has been sitting by the new lamp every
  evening." They are chosen on the existing chatter stream.
- **Requests and thanks.** New `RequestKind` variants are appended: a bench,
  flowers, light, or a tree near home. You answer one by placing an item of
  that category within `request_radius`. The existing `Thanks` letter flow
  (`away.rs`) sends the thank-you, and the existing kinds still work.

## 5. Interaction without an avatar

- **Inspect** (click a villager): their likes (2 categories by
  personality), their open request, the decor at their home, and their
  hearts.
- **Gifts:** from a villager's panel, "Send a gift" opens your Mine tab, a
  filtered view of items you own. A gift costs its price. A liked category
  gives more friendship points, and the item appears at their home (window
  box, wind chime). Gifts are limited to one per villager per day, the same
  as visits.
- **Mail (M):** requests, thanks, appeal-level letters, and guest notes
  arrive here. No new mail system.

## 6. Balance

D2 decides it: villagers keep building on their own, and you shape and
decorate around them. A placed **plot sign** (free, one at a time) is the
next site the camp builds on if it is valid, which gives you a say without
taking the town's autonomy away. Moving a finished building costs Sprigs
and keeps its owner.

## Milestones and acceptance (each is its own TDD cycle: RED commit, GREEN commit, docs and evidence, and a stacked PR)

### O0. Overseer sample gate (approval, like W0)

- The world sample gains `--scene overseer`: the shop panel, a ghost bench
  (valid and invalid), the cost tag, a villager seated on a placed bench, and
  a Charm badge.
- **Accept:** you approve the look; the panel has an original layout, uses
  no borrowed names, and passes the grayscale read test.

### O1. Sprigs wallet and income (core and HUD)

- Save v9 with the whole overseer block defined up front (so later
  milestones add no save version), migration from v8, the daily income
  ledger, powers paid in Sprigs, and the HUD wallet and ledger panel.
- **Tests:**
  - v8 fixtures load with wallet = influence;
  - a v9 round trip;
  - income per source on a scripted day;
  - the cap at 99,999;
  - the gift pays 40;
  - a 60-day economy run lands within the target band.
- **Accept:** all suites pass, and the bench hash changes once, recorded
  with its reason in SPEC and the evidence report.

### O2. Catalog and shop

- `catalog.ron` and `economy.ron`, availability (always, rotating, season,
  event, appeal, owned), and the shop panel with its 4 tabs.
- **Tests:**
  - every item validates (unique ids, art exists, sane footprint and
    price);
  - basics are always in stock;
  - the rotation is stable for a day, changes the next day, and never
    touches the sim stream (the hash is unchanged);
  - seasonal items show only in season and again the next year;
  - event items show only on their dates;
  - an owned item re-orders out of season.
- **Accept:** the bench hash is unchanged.

### O3. Placement mode

- The four commands, validity, the ghost and cost preview, move, rotate,
  remove with refund, the undo journal, land and forest folded in as tools,
  decor drawn with the kit and W6 art, and ornamental trees that grow.
- **Tests:**
  - place, move, rotate, remove, and undo round-trip the state exactly;
  - removal refunds 100%;
  - a land undo restores the elevations byte-for-byte;
  - placements that would cut off a home are rejected;
  - nothing goes on buildings, fields, or doors;
  - the per-chunk cap holds;
  - old Terraform and PlantForest commands still apply (the bench uses
    them).
- **Accept:** the bench hash is unchanged.

### O4. Charm (town appeal)

- The daily score, levels, unlocks, the income share, and the chronicle and
  letter on a level gained.
- **Tests:**
  - the score is monotonic in item value and variety;
  - crowding lowers it;
  - a level unlocks exactly its items;
  - it is deterministic for the same state.
- **Accept:** the bench hash is unchanged (no placed items in the bench).

### O5. Villagers respond

- Bench sitting, path preference, reactive chatter, decor requests answered
  by placement, gifts with likes, and the inspect panel additions.
- **Tests:**
  - an idle villager near a free bench sits, and two never share a seat;
  - a route over placed paths is preferred when it is at most 1.5 times
    longer;
  - a decor request is answered only by a matching category within radius
    and yields a Thanks letter;
  - a liked gift gives more points;
  - one gift per villager per day;
  - old requests and letters still decode.
- **Accept:** the bench hash changes once (new request kinds), recorded
  with its reason.

### O6. Guests and plots

- Charm-unlocked one-day guests, all original: a peddler with 2 extra
  specials, and a cartographer who mails you a print of the town's map.
  A villager-hosted campfire evening replaces a visiting musician (see the
  originality guard in `roadmap.plan.md`). Guests tip Sprigs. Also the plot
  sign and moving buildings.
- **Tests:**
  - a guest arrives only at or above its level, at most one a day, and
    leaves at the rollover;
  - the camp builds next on a valid plot and ignores an invalid one;
  - a moved building keeps its owner and its stock.
- **Accept:** the bench hash is unchanged (no plots or guests in the bench).

## Patterns to mirror

| Category | Source | Pattern |
|---|---|---|
| Commands | `terrarium-core/src/player.rs:57`, `sim.rs:371` | `Command` enum queued in saved state, applied at the next tick, with typed `Rejection` and `message()` |
| Data | `terrarium-core/src/config.rs:268` | `include_str!` RON plus `validate()` returning `ConfigError` |
| Saves | `terrarium-core/src/save.rs:1-27` | freeze `vN`, bump `FORMAT_VERSION`, migrate; append new blocks or enum variants so old data decodes |
| Side RNG streams | `settlement.rs` `NAME_SALT`, `neighbors.rs` `CHATTER_SALT` | salted streams that never shift the sim's draws |
| Letters | `away.rs:85` `LetterBody` | append variants; reuse `Thanks` |
| Aimed input | `terrarium/src/targeting.rs` | pure-logic targeting, tested without a window |
| UI | `terrarium/src/ui.rs` `Layout`, `UiAction`, `Modal` | layout as pure data with tests for overlap and clicks |
| Tests | inline `#[cfg(test)]` modules; `terrarium-core/tests/{save,determinism,player}.rs` with fixtures | v8 save fixtures for migration |

## Files to change (by milestone)

| File | Action | Milestone |
|---|---|---|
| `data/economy.ron`, `data/catalog.ron` | CREATE | O1, O2 |
| `terrarium-core/src/overseer/{mod,wallet,catalog,place,appeal}.rs` | CREATE | O1 to O4 |
| `terrarium-core/src/save.rs`, `save/v8.rs` | UPDATE, CREATE | O1 |
| `terrarium-core/src/player.rs`, `sim.rs`, `config.rs` | UPDATE | O1, O3 |
| `terrarium-core/src/neighbors.rs`, `away.rs`, `ai.rs`, `path.rs` | UPDATE | O5 |
| `terrarium-core/src/camp.rs` | UPDATE | O6 |
| `terrarium/src/ui.rs`, `targeting.rs`, `main.rs` | UPDATE | O1 to O3 |
| `terrarium/src/art/decor.rs`, `render/entities.rs` | CREATE, UPDATE | O0, O3 |
| `docs/art/STYLE.md`, `SPEC.md`, `.claude/tdd/overseer-oN.tdd.md` | UPDATE, CREATE | each |

## Validation (every milestone)

```bash
cargo test --workspace --release --no-fail-fast
cargo clippy --workspace --all-targets --release -- -D warnings
cargo fmt --all -- --check
./target/release/terrarium --bench 36000   # hash identical, or the planned change recorded
```

Plus shots for review: `--art-shot --scene overseer` (O0) and `--shot`
with a fixture save that holds placed decor (O3 onward).

## Risks

| Risk | Likelihood | Mitigation |
|---|---|---|
| Save churn: a version bump per milestone | High without a plan | Define the whole overseer block in O1 (v9); later milestones only fill it |
| Economy too slow or too fast | Medium | All numbers in RON; a 60-day economy test with a target band; the ledger panel shows sources |
| Placement blocks villagers or fields | Medium | A connectivity flood fill and reserved tiles checked in core; rejected with a reason |
| Clutter hurts readability and frame time | Medium | Per-chunk cap, a crowding penalty in Charm, and a per-chunk spatial index; frame time in F3 |
| Hash drift outside the two planned changes | Medium | New stream salts, appended variants, and a bench hash check in every milestone's gates |
| Land undo is not exact | Low | The journal stores the replaced elevations; byte-for-byte test |
| Losing the "town grows by itself" feel | Low | D2: villagers keep building; plots are a suggestion |
| Look or names drift toward a well-known cozy game | Medium | O0 gate; original names (Sprigs, Charm, festival names), an original panel layout, and genre principles only |
| Desktop wallpaper mode catches placement input | Low | Placement only in play mode; tested like the existing desktop input gate |

## Acceptance (whole plan)

- [ ] O0 to O6 merged, each with RED, GREEN, docs, and an evidence report.
- [ ] Old worlds load with Sprigs = influence, nothing lost.
- [ ] The bench hash changed only at O1 and O5, each recorded with its reason.
- [ ] Basics are always buyable; specials rotate daily; seasonal and event
      items return every year; owned items re-order any time.
- [ ] Villagers visibly use what you place, and ask and thank by mail.
