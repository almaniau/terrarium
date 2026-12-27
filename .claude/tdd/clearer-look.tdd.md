# Clearer: who sits, and where can be dug

Both reported by the user while playing (2026-12-26); pictures approved the same day ("Build both").

| Step | Commit | What it showed |
|---|---|---|
| RED | fae8513 | 57 compile errors: no seats, no digging view |
| GREEN | the next one | 658 app tests, 563 sim tests, 0 failed; clippy and fmt clean |

- Sitting has three kinds: behind a table (legs hidden, as before), on the edge of a log (bent legs from the front, up on the log from behind), and on the ground (legs out to both sides).
- With the Dig tool: red over what the ground refuses, a line where the land steps, and the reason over the tile under the mouse.
- Whether a hole would block somebody's way or take the town's last room needs a search, so those two show only under the mouse, not in red.
- Zoomed out, dashes were thinner than a pixel; there it is one thin line. On the map view farthest out nothing is drawn.
- Time to look at the ground, twice a second at most: 0.08 ms at a usual zoom, 0.9 ms (worst 2.4) at 384 by 216 tiles.
- The sim itself is unchanged: `ground_for_digging` only asks. World hashes and save v23 as before.
