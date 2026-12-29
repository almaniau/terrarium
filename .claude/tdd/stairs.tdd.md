# TDD evidence: stairs worth saving for

Source: the user, 2026-12-28 ("Lets do the thing that we did for bridges but now for the stairs to go up and down", "Make sure they're customizable just like the bridges"), pictures approved with "Build it". Plan: `.claude/plans/stairs.plan.md`, steps T2 to T4. RED: cb3e433 (5 tests failing: nothing for sale, 145 free slopes).

| What must hold | Test |
|---|---|
| Five flights from 800 to 4,500 Sprigs, each climbs as many steps as it says; no slope comes by itself on the home island | `tests/stairs.rs`, `render/paint.rs` `no_stairs_are_painted_on_the_home_island` |
| The site is free, it is paid bit by bit, and climbed only when done | `tests/stairs.rs` |
| Pick a style, point at a ledge, turn it any of four ways, move it, take it away for every Sprig, unless somebody would be shut out | `tests/stairs.rs`, `shop.rs` `stairs_find_the_ledge_and_are_paid_for_bit_by_bit` |
| A town has stone, berries, and room on its own level; nobody begins where they cannot walk to the fire | `tests/stairs.rs` `everybody_begins_where_they_can_walk_to_the_fire` |
| A platform over the edge of the island can be taken down again | `tests/level.rs` `a_platform_over_the_edge_of_the_island_goes_down_again_too` |
| Saves from before (v25) open, their free slopes go once, and who is on another level is brought to town | `tests/stairs.rs` with `tests/fixtures/v25_seed42.sav` |
| Every flight grows from its foot, no two look alike, only brick has lanterns | `art/stairs.rs` |
| People go up and down with the steps, without a jump, the near rail in front of them | `render/decor.rs` `whoever_climbs_stairs_goes_up_and_down_with_the_steps` |

## Found on the way

- New towns starved in winter on their smaller ground (45 bushes: 5 of 32 winter towns lost somebody). With 90 brought up once, 56 winter towns lost nobody.
- Seed 221 began with a person one level below the town, who could never get back.
- A platform across the edge of the island could not be lowered.
- Not new, not changed: every tile dug, filled in, or leveled works out the whole map's levels again, 55 to 70 ms in one step. The version in play does it as well (36 such steps in 100,000 in the user's town, 22 now).

## Proof

- Core: 30 programs, all pass (the pinned result of `determinism` moved on purpose: the map and what grows on it differ). App: 746 pass. Clippy and fmt are clean.
- 32 winter towns, 25 days: people 311 before and 356 now, buildings 194 and 232. 24 towns through the year, 20 days: 253 and 258, 162 and 166 (before the last bushes were added).
- A copy of the user's town: opens; 14 people, 10 buildings, 5 placed things, and 593 Sprigs kept; everybody and every building can be got to; food steady over 3 real days. People walk on 4,170 open tiles without stairs (6,123 with trees and rocks counted); log steps in the best place make it 18,349, three flights 20,870.
- That town and seven new ones bought three flights each and lived 2 to 6 days: every flight was climbed, everybody went beyond the ledge, nobody was cut off at any time, nobody was lost.
- Speed, 100 people: 36 to 42 us a step before, 36 to 38 now; catching up on time away 15.4 s before, 13.3 s now.

## Gaps

- Coverage was not measured: `cargo-llvm-cov` is not installed.
- Not seen in a live window: pictures only.
- The west river can be walked around over the next island once more of the world is explored; not part of this.
