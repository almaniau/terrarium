# TDD evidence: other games keep their mouse lock

Branch `mouse-lock`, base `main` (15e5b64). User report (2026-12-13): "my
mouse doesnt lock with games like roblox", then "it stopped doing it when i
closed terrarium". No plan file.

## User journey

As a player with Terrarium as my wallpaper, when I play another game, I want
its mouse lock to hold, so that I never have to close Terrarium first.

## Cause

- macroquad 0.4.16 calls `set_cursor_grab(false)` once a frame
  (`src/lib.rs:739`). miniquad 0.4.11 turns that into `ClipCursor(NULL)`,
  which on Windows frees the cursor for every program.
- Covered by another window, the game runs 5 frames a second, so a game in
  front lost its lock every 200 ms. Both crates are at their latest release.

## Fix

`vendor/miniquad`: miniquad 0.4.11 with one guard, used through
`[patch.crates-io]`: do nothing when asked to free a mouse this window never
grabbed. Why and how to update: `vendor/miniquad/TERRARIUM.md`.

## Evidence

`scripts/mouse-lock-check.ps1` confines the cursor to the screen less one
pixel and counts how often that is undone. It is run by hand with the game
as the wallpaper on a scratch save.

| Step | Command | Result |
|------|---------|--------|
| RED, live | check with the game off | freed 0 times in 10 s |
| RED, live | check with the old build on | freed 50 times in 10 s, and 20 in 4 s |
| RED | `cargo test --release -p terrarium the_window_layer_is` | 0 passed, 1 failed |
| GREEN | same | 1 passed |
| GREEN, live | check with the fixed build on | freed 1 and 0 times in 15 s |
| Gates | workspace tests, clippy, fmt, bench | 596 passed; clean; PASS; hash 0xB4D373D7222DCB84 unchanged |

## Known gaps

- The unit test only proves our copy is the one built (a version bump that
  silently dropped the patch would fail it). The behavior itself needs a
  desktop, so it is the script's job.
- The single release in one 15 s run is unexplained. Another game was in
  front and may have freed its own lock. It did not repeat.
- Not yet confirmed in Roblox itself.
- The copy's own 2 compiler warnings (from upstream) show in builds.
