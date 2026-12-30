# A whole mound can be marked and dug away

The user, 2026-12-29: "I should be able to dig like a whole mound even if you technically cant reach it because in the future after you clear the area you can reach it"

Why not before: ground nobody could walk to or stand beside was refused ("Nobody can get there"), rock could not be brought to another height ("Solid rock"), and there was room for 300 marks. A piece also came down only when all of it was worked, so marks out of reach would have waited forever.

RED: 3 fail (`Beyond`, `Ground`). GREEN: every sim test program and the app tests, clippy, and fmt.

| What is guaranteed | Test |
|---|---|
| All of a mound nobody can climb can be marked, of earth or rock, and it comes down from its rim inward | `tests/level.rs` `a_whole_mound_can_be_marked_and_comes_down_from_its_rim` |
| The same while the player is away, and after a reload | `a_whole_mound_goes_while_the_player_is_away_and_after_a_reload` |
| Only land counts that is joined by explored land within reach of the tools; across a river it is still refused | `tests/rivers.rs` `nothing_is_asked_for_where_nobody_can_get` |

On a copy of the user's town: all 859 open tiles of the southern mound come down, by one step or by two, with nothing left over. While people are at it, about 65 tiles a day.

Not done: trees on a mound stay until they are felled, and the ground under them is marked after that. Water cannot be dug into rock before it is brought down. Not seen in a live window.
