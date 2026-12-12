# TDD evidence: the seed 5 path thrash

Branch `path-seed5`, base `main` (5c0e611, after PRs #10 to #19 merged).
User request: "Fix seed 5 pathing", the pre-existing W1b issue recorded in
`.claude/tdd/props-v1.tdd.md` ("from tick 800k, failed 20 000-node path
searches every 5 ticks"). No plan file; journeys derived here.

## Diagnosis

Seed 5, real clock, one day (`cargo run --release -p terrarium-core
--example diag -- 0 1 5`) with a temporary log on failed searches (not
committed):

- 20,110 failed searches. 17,224 were one villager (id 7) delivering goods
  from (218,41) to the camp at (102,197), about 180 tiles away, each running
  the full 20,000-node budget and failing. The rest were cheap wander and
  forage failures near camp.
- How it got there: a chain of wanders. Each wander picks a target within 8
  tiles of where the villager stands, so idle villagers random-walk away
  from camp with nothing pulling them back.
- Why it repeats: a gather target that fails is remembered
  (`failed_targets`) and skipped, but a trip home has only one destination.
  The failure ends the task, and the next decision picks the same delivery,
  so it fails again a few ticks later, forever.
- Cost: 351M nodes expanded, 69.6 s for the day (80.6 us per tick).

## Fix

1. **Wander leash** (`ai::wander_target_ok`, `WANDER_LEASH = 32`). A wander
   may end within 32 tiles of camp (Chebyshev), or anywhere no farther from
   camp than the villager stands now. So a villager out past the leash only
   drifts back.
2. **Trips home are searched to the end** (`ai::searched_to_the_end`). The
   camp leg, delivering, eating, sleeping, and building go to places that do
   not change, so they are searched with a cap of the whole map instead of
   `path_max_nodes`. Searches to another walk component still fail before
   searching (`Pathfinder::apart`), so "to the end" is at most the
   villager's own component, and the way is found once. Gathering,
   wandering, and chatting keep the budget, since a failure there picks
   another target.

## User journeys

1. As a player, I want villagers to potter around the village, not wander
   off across the map.
2. As a player, I want a villager far from home with goods to walk back,
   not stand still forever.
3. As the maintainer, I want no seed to spend its time on searches that
   fail the same way every few ticks.

## Test specification

| # | What is guaranteed | Test | Type | RED (55d0ac2) | GREEN (6ebe9da) |
|---|---|---|---|---|---|
| 1 | A wander ends on the leash, or no farther from camp than now | `ai::tests::a_wander_stays_on_the_leash_or_heads_back` | unit | FAIL (`todo!()`) | PASS |
| 2 | Camp legs, delivering, eating, sleeping, and building search to the end; gathering, wandering, and chatting do not | `ai::tests::trips_to_places_that_do_not_change_are_searched_to_the_end` | unit | FAIL (`todo!()`) | PASS |
| 3 | On an open 192 x 192 map, no villager is ever more than 33 tiles from camp over 30,000 ticks | `ai::tests::wanderers_stay_near_camp` | integration | FAIL ("strayed 70 tiles") | PASS |
| 4 | A villager carrying wood 40 tiles out, past a pond wall open only at its far end, delivers at camp with a 400-node budget, with no failed search of its own | `ai::tests::a_villager_far_from_camp_with_goods_gets_home_past_a_long_wall` | integration | FAIL ("the wood was never delivered") | PASS |

Test 4 changed after RED. It first counted every failed search in the
world (at most 2). Other villagers fail wanders to the far side of the
wall, which is expected and keeps the budget, so GREEN showed 72. It now
checks the traveler's own `failed_targets`, which is also non-empty on the
RED code (the delivery fails), so it still proves the fix.

## Commands and results

- RED: `cargo test --release -p terrarium-core --lib`: 70 passed, 4 failed
  (the four above).
- GREEN: same command, 74 passed.
- `cargo test --workspace --release --no-fail-fast`: 567 passed, 0 failed
  (terrarium 330; core lib 74, away 31, clock 21, determinism 4, life 22,
  neighbors 23, passage 7, player 16, save 10, settlement 24, villagers 5).
  The two-week soaks (seeds 13, 7, 1234) still reach their tiers.
- `cargo clippy --workspace --all-targets --release -- -D warnings`: clean.
  `cargo fmt --all --check`: clean.
- Seed 5 diag, one day: 69.6 s -> 2.19 s (2.5 us per tick); nodes 351M ->
  6.0M; failures 20,110 -> 3,311 (cheap wander and forage misses).
- Seed 5 diag, seven days: 15.1 s, Hamlet (Birchbrook), population 10, all
  housed, path queue 0.
- Bench (`./target/release/terrarium --bench 36000`, seed 42, 500
  villagers): mean 699.4 us, p99 2260.5 us, PASS. Same build of `main`:
  mean 707.9 us, p99 2362.7 us; nodes 18.2M -> 16.1M.
- World hash: 0x5D6C01DBE00FE15A -> 0xB4D373D7222DCB84. Intended: the leash
  changes which wander targets are taken, and trips home that used to fail
  now succeed.

## Coverage and gaps

- Coverage not measured (no coverage tool set up in this project).
- No test runs seed 5 itself: a real-clock day takes about 2 s in release
  but far longer in a debug `cargo test`. The diag numbers above are the
  evidence; tests 3 and 4 reproduce both causes on hand-built maps.
- A villager could still reach a far tile by gathering (search radius 48
  from where it stands). Its trip home is now found once, not retried, so
  the cost is one long search, not a thrash.
