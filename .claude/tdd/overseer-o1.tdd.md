# TDD evidence: overseer O1 (Sprigs, the wallet and its ledger)

**Source plan:** `.claude/plans/overseer.plan.md`, step O1.

## User journeys

1. As a player, I want the village to earn a currency by living, so that a busy
   town is worth something to me.
2. As a player, I want to see where the day's Sprigs came from.
3. As a player with a town, I want my influence to carry over, so that the
   change costs me nothing.

## Change

- `data/economy.ron`: the currency's name and every amount.
- `overseer.rs`: the wallet, the day's tally, the ledger, and payday. The parts
  later steps fill in (catalog owned, placed items, undo journal, Charm) are
  already in the saved block.
- `save.rs`, `save/v10.rs`: format v11. Older saves turn influence into Sprigs
  one for one. The plan said v9; cuts and islands took v9 and v10 first.
- Influence is gone, and its slow refill with it. The gift went from 20
  influence to 40 Sprigs, as planned.
- HUD: the wallet with a drawn sprig, the ledger (click or L), prices in Sprigs.

## Task report

| Step | Command | Result |
|------|---------|--------|
| RED core (33ea7cb) | `cargo test --release -p terrarium-core --test overseer` | 0 passed, 15 failed |
| GREEN core (22b14b3) | same | 15 passed |
| RED HUD | `cargo test --release -p terrarium` | 367 passed, 6 failed |
| GREEN HUD | same | 373 passed |
| Workspace | `cargo test --workspace --release --no-fail-fast` | 662 passed, 0 failed |
| Lint | clippy `-D warnings`, `cargo fmt --all --check` | clean |
| Bench | `terrarium --bench 36000` | PASS: mean 729 us, p99 2,320 us, catch-up 7.2 s |

Bench hash: 0xC60D2255EA40B714 to 0x743F9D4447586E67, on purpose, the one
change the plan allows here. The save layout moved; the village did not:
everything but the player and overseer blocks hashes the same on main and here,
for two seeds on both clocks with quiet days after, and all ten older save
fixtures load with the same contents. (Scratch programs, not committed.)

## Test specification

| # | What is guaranteed | Test | Type | Result |
|---|--------------------|------|------|--------|
| 1 | A day is paid when it turns, once, and the ledger keeps its page | `overseer`: a_days_earnings_are_paid... | integration | PASS |
| 2 | Harvests and crafts match what villagers were seen bringing in | harvests_and_crafts_pay... | integration | PASS |
| 3 | Supplies bought with a power earn nothing | a_gift_of_supplies... | integration | PASS |
| 4 | Quiet days pay; a day turned at rest pays once; clock changes pay nothing | three tests | integration | PASS |
| 5 | The wallet stops at 99,999 and never overdraws | two tests | unit, integration | PASS |
| 6 | A v10 save's 100 influence becomes 100 Sprigs, all else kept | a_v10_save_turns... | migration | PASS |
| 7 | The whole block survives a save, and the day's pay with it | the_whole_overseer_block... | integration | PASS |
| 8 | 60 untouched days pay 90 to 130 a day | sixty_days_of_village_life... | simulation | PASS (118 and 113) |
| 9 | The wallet, the ledger, and prices fit a 640 by 360 window | `ui`, `story` tests | unit | PASS |

Five deliberate breaks (no cap, rest not paid, a clock moved back pays twice,
influence lost, berries counted as harvest) were each caught by its own test.

## Known gaps

- The wallet was not clicked in a running game: the click, the L key, and the
  hover tip are covered by layout tests and still pictures only.
- A copy of the user's save earned 96 to 151 a day over 8 simulated winter days.
- Nothing new to buy yet: until the shop (O2) and placement (O3), Sprigs pile up.
- O5 and O6 may still need a format change (gifts given today, guests, plots):
  the block holds what the plan listed, no more.
- Save format v11 is one-way: an older build cannot open a saved v11 world.
