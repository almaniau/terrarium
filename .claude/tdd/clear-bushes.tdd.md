# TDD evidence: bushes can be cleared

Source: the user, 2026-12-28 ("Let me be able to clear bushes too or at least move them since theyre covering the area I want to put stuff in"). RED: f4f0ae4 (6 tests failing: a bush could not be asked to go).

The Clear tool takes bushes. Somebody digs the bush up, the ground stays free, and the bush comes up again by itself elsewhere with its berries, so the town keeps its food.

| What must hold | Test (`tests/land.rs`, and `shelf.rs` for the last) |
|---|---|
| A bush can be cleared, not felled or planted over | `trees_are_felled_rocks_cleared_and_open_ground_planted` |
| As many bushes to walk up to as before; the new ones at least 8 tiles from anything cleared, not by the fire, mostly beside another bush | `a_bush_that_is_cleared_comes_up_again_out_of_the_way` |
| It keeps its berries, and nobody gets stone for it | `a_bush_keeps_its_berries_when_it_is_moved` |
| Every bush in reach can be asked to go at once | `all_the_bushes_can_be_asked_to_go_and_the_town_still_eats` |
| Also while away, and the same after a reload | `bushes_are_moved_while_the_player_is_away_and_after_a_reload` |
| Pointing at a bush, or at its top, marks it; a second click takes the mark back | `clear_takes_a_bush_wherever_one_points_at_it` |

## Found on the way

- With all bushes moved at once, two were walled in by the others. A bush now never closes off its neighbor.
- In review: the move now checks that the tile still holds a bush.

## Proof

- Core: 30 programs, all pass, no pinned result moved. App: 747 pass. Clippy and fmt are clean.
- A copy of the user's town: 30 bushes nearest the fire asked for at 21:00, all gone by 07:00, 30 came up 32 to 44 tiles from the fire; longest step 3 ms; the other 124 marks were worked on as well.
- The same town through three winter weeks with 0, 30, and 93 bushes moved: the store is empty by day 14 to 16 in all three, nobody was without food for longer than 0.03 of the 3 days after which somebody leaves, and all who were lost retired of age.

- In the user's game since 2026-12-28 22:05; two autosaves are good, with the same people, Sprigs, placed things, and marks as before.

## Gaps

- If there is no room anywhere, the bush stays and its mark goes.
- Coverage was not measured: `cargo-llvm-cov` is not installed.
- Not seen in a live window. The flag beside a marked bush is the one rocks have.
