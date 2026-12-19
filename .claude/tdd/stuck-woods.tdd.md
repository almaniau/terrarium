# TDD evidence: nobody stays stuck in the woods

Branch `stuck-woods`, base `main` (15e5b64). User report (2026-12-14):
"Theres someone stuck in the woods". No plan file.

## User journey

As a caretaker, I want every villager to be able to get home, so that nobody
starves among the trees while I watch.

## Cause

- Copies of the user's save from 2026-12-13 show Wynriwyn on a single open
  forest tile at (191, 69), about 80 tiles from camp, with trees on every
  side, food at 0, idle, and every trip home failing.
- Trees are solid. Cuts through the woods are only made to open ground, not
  to gaps inside the forest. Felled woods grow back and the player can plant
  them, so a gap can close around someone (or a tree can grow on them).
- How this one gap closed is not known: the saves only show it closed.
- By 2026-12-17 the user's save shows her home and fed. What freed her is
  not known either.

## Fix

- `path::trees_in_the_way`: a 0-1 search over the land a villager could walk
  if trees were not there; open ground is free and a tree costs one.
- `ai::process_paths`: when a trip that is searched to the end fails (camp,
  store, home, building site), those trees become a cut
  (`World::cut_through`), saved with the others. Water, ledges, rivers,
  boulders, and buildings are never cut, and then nothing is cleared.

## Task report

| Step | Command | Result |
|------|---------|--------|
| RED | `cargo test --release -p terrarium-core --lib ai::` | 7 passed, 2 failed ("still stuck") |
| GREEN (06e7a26) | same suite, whole core lib | 79 passed |
| Replay | 2026-12-13 save copy, stepped with the fix | home within 20,000 ticks, then fed; 6,350 trees before, 6,353 after 100,001 ticks |
| Gates | workspace tests, clippy, fmt, bench | 598 passed; clean; PASS |

Bench, 500 villagers: mean 1,627 to 1,655 us a tick, against 1,637 to 1,755
on main. The world hash changes, 0xB4D373D7222DCB84 to 0x08A1DBC35AFD8C7E,
because crowded bench towns now clear ways out too.

## Test specification

| # | Guarantee | Test |
|---|-----------|------|
| 1 | A villager the woods closed around gets home and eats, and the wood still stands (60 trees cut at most) | `a_villager_the_woods_closed_around_clears_a_way_home_to_eat` |
| 2 | So does one a tree grew on top of | `a_villager_a_tree_grew_on_top_of_gets_home_too` |
| 3 | No tree is cleared when water is in the way | `no_tree_is_cleared_when_water_is_in_the_way` |

Coverage was not measured. A villager cut off by water or a ledge the player
made is still stuck; that is not changed here.
