# The stuck-towns and planting fixes together

Branch `towns-and-planting`: `claude/silly-vaughan-6fcb1d` (2632526), `claude/busy-wilson-d29acb` (7b18082), and main with ponds (82de71c). Merged with no conflicts and no code changed by hand. The rules and their RED and GREEN are in `free-towns.tdd.md` and `shut-off-marks.tdd.md`.

## Checked on Windows, 2026-12-26

1,201 tests passed, 0 failed, 1 ignored. Clippy with `-D warnings` and fmt are clean.

| | Result |
|---|---|
| Seeds 0 to 179, 300,000 ticks: people without a home, towns with no building or a shut-in fire | 0 |
| Buildings and failed ways, same towns | 1,180 and 320,192, as before ponds |
| Seeds 1 to 200, 6 marks, 12 days: towns not done | 0 (152 now finishes too) |
| Trees planted, of 1,200 | 1,197 |
| Seeds 1 to 100, 20 marks, 6 days: towns not done | 0 |
| Trees planted, of 2,000 | 1,986 |

## Not covered

- Marks not planted (3 and 14) were given up. Why was not looked into.
- Speed was not compared: the counts ran next to other work.
- Nothing was looked at in the running game.
