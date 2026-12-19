# TDD evidence: explore and fog, P1 (islands, sandbars, saves v10)

**Source plan:** `.claude/plans/explore-fog.plan.md`, phase P1.

## User journeys

1. As a player, I want new land past the edge of my world, so that there is
   something to discover.
2. As a player with a town, I want my save to keep everything where it is, so
   that new land costs me nothing.
3. As a player, I want the game to stay as quick as it was.

## Change

- `regions.rs`: the world is a 3 x 3 grid of islands. The middle one is the
  one-island world of the same seed; the others use seeds derived from it.
  Sandbars two tiles wide join them.
- `world.rs`, `sim.rs`, `save.rs`: known land, format v10, and every older
  save moved into the middle of the grid.
- `path.rs`, `sim.rs`, `world.rs`: nobody walks onto, or looks for work on,
  land not yet known, and time stands still there.
- `passage.rs`: one tree that grows or falls mends the cuts around it instead
  of working out the whole map again.
- Render: hashes follow the home island's own coordinates, so it draws as
  before.

## Task report

| Step | Command | Result |
|------|---------|--------|
| RED 1 (fa1f36f) | `cargo test --release -p terrarium-core --test regions`, paint test | 0 passed, 7 failed; 0 passed, 1 failed |
| RED 2 (448fa6d), speed and unseen land | the 3 new tests | 0 passed, 3 failed |
| RED 3, work on unseen land | `... --test regions -- looks_for_work` | 0 passed, 1 failed (food offered on unseen land) |
| GREEN (07f85f2) | `... --test regions` | 11 passed |
| Friendship fix (429aeb2) | `... --lib forgets` | RED 1 failed, GREEN passed |
| Workspace | `cargo test --workspace --release --no-fail-fast` | 612 passed, 0 failed (at 07f85f2) |
| Lint | clippy `-D warnings`, `cargo fmt --all --check` | clean |
| Bench | `terrarium --bench 36000` | PASS, see below |

## Bench (`--bench 36000`, same machine, back to back)

| | main's sim | P1, two runs | target |
|---|---|---|---|
| Mean tick | 1,514 us | 1,485 and 1,496 us | 2,000 us |
| p99 tick | 4,970 us | 4,861 and 4,855 us | 10,000 us |
| Slowest tick | 15 ms | 73 and 73 ms | none |
| Catch-up | 5.3 s | 7.1 and 7.2 s | 20 s |
| World hash | 0xB4D373D7222DCB84 | 0x4B24CCBC5CF9CC59 | changes by design |

Twelve lived hours (432,000 ticks) of a copy of the user's save, 9 villagers:
2.7 s, main 2.4 s (timed in scratch copies).

Before the speed work a 3,000-tick run took 66 s to catch up. Two causes,
both found by timing each part: every tree that came or went had the whole map
worked out again, and villagers looked for work on islands they could not
reach.

## Test specification

| # | What is guaranteed | Test | Type | Result |
|---|--------------------|------|------|--------|
| 1 | A new world is a 3 x 3 grid with the camp on the middle island | `regions.rs: a_new_world_is_a_grid_of_islands_with_home_in_the_middle` | integration | PASS |
| 2 | The home island is the old world, tile for tile; trees drawn may differ on at most 1% of wooded tiles, and only at the island's edge (11 of 6,415 for seed 42) | `the_home_island_is_kept_tile_for_tile` | integration | PASS |
| 3 | The other islands come from the seed | `the_new_islands_come_from_the_seed` | integration | PASS |
| 4 | Every island can be walked to from camp | `every_new_island_can_be_walked_to_from_camp` | integration | PASS |
| 5 | Only the home island is known at first | `the_home_island_is_known_and_the_new_land_is_not` | integration | PASS |
| 6 | A v9 save moves with every saved tile in place | `a_v9_save_moves_into_the_middle_with_everything_in_place` | integration | PASS |
| 7 | v10 round trip | `a_moved_save_keeps_everything_through_a_round_trip` | integration | PASS |
| 8 | Saves from v1 to v9 move and run on for 200 ticks | `every_older_save_moves_into_the_grid_and_lives_on` | integration | PASS |
| 9 | Unseen land does not change | `time_stands_still_on_land_nobody_has_seen` | integration | PASS |
| 10 | No way leads onto unseen land | `nobody_finds_a_way_into_land_not_yet_known` | integration | PASS |
| 11 | No food, wood, or stone is offered there | `nobody_looks_for_work_on_land_not_yet_known` | integration | PASS |
| 12 | A single tree never needs a look at the whole map | `world::tests::a_tree_grows_or_falls_without_a_new_look_at_the_whole_map` | unit | PASS |
| 13 | After trees come and go, working the whole map out again changes no ledge, crossing, or cut | `world::tests::a_fresh_look_never_has_a_cut_to_add_after_a_tree_grows_or_falls` | unit | PASS |
| 14 | The home island draws the same | `paint: the_home_island_draws_the_same_inside_the_grid_of_islands` | unit | PASS |

## Tests changed, and why

- 12 tests that pin what an old save decodes to (9 in away, clock, life,
  neighbors, and player, 2 in settlement, 1 in villagers) now decode the save as written,
  before the move. Their recorded numbers are unchanged, so the old formats
  still read exactly; test 8 covers the move.
- `golden_hash_seed_42_after_1000_ticks` has a new value: new worlds are
  bigger.
- `save_is_compact`: the limit goes from 400 KB to nine islands of 420 KB.

## A bug found on the way (also on main)

`close_adults_become_partners` failed once the world changed. A villager with
a full list of friends is meant to forget the weakest one, but the lowest id
was dropped instead, even a closest friend. The test had passed by luck of
the seed. Fixed in its own commit, with
`villager::tests::a_full_list_of_friends_forgets_the_weakest_not_the_closest`.

## Seen on a copy of the user's save

The town stands where it did, and the far map shows the new islands around
the home island.

## After merging main (#26, #27, #28)

The numbers above are from before this merge.

- The rescue from #27 (trees cleared for a villager sealed in) could have led
  over land not yet known. RED: `no_trees_are_cleared_for_a_way_over_land_not_yet_known`
  failed without the check; GREEN: regions tests 12 passed.
- It also set up two lists the size of the world on every try, which took
  catch-up to 19.3 s. It now reuses the path finder's own: 5.2 s, same hash.
- Workspace: 619 passed, 0 failed. Clippy and fmt clean.
- Bench: PASS, mean 1,499 us (main 1,640), p99 4,425 us (main 5,486),
  slowest tick 70 ms (main 15), catch-up 5.2 s (main 5.2). World hash
  0x20BBAAB3B35E4BC2.

## Known gaps

- **Straight coasts**: where an island reaches the edge of its square, the
  coast there is a straight line, plain to see on the far map. Left for P3's
  visual gate.

- **Saves are nine times bigger**: about 3.6 MB, written every minute, up
  from about 0.4 MB.
- **A rare hitch**: when the whole map is worked out again (a power that
  changes water or plants a patch of woods) one tick takes about 75 ms, up
  from about 15.
- **No way back**: once this build saves a world, older builds cannot read it.
- The new islands are drawn without fog, and nobody can go there, until P2
  and P3.
