# TDD evidence: a smoother wallpaper

Branch `desk-smooth`, base `main` (81bf035). User request: "/ecc:tdd-workflow
It is too laggy when on the wallpaper." Asked which lag; the user answered
"Choppy motion" (the world looks jerky, the PC feels fine). No plan file; the
journey below was derived during this run.

## User journey

As a player with Terrarium as my wallpaper, I want the world to move
smoothly on my desktop, so that it feels alive rather than jerky, without
it slowing my computer.

## Diagnosis (before)

- The desktop was capped at 15 frames a second (5 on battery), set in
  `settings.ron`; playing runs at 60. At 15 every sway, step, and drift
  moves in visible jumps.
- The player's machine was on mains power (`ACLineStatus` online), so it
  ran at 15, not 5.
- Cost was not the problem: the running game used 0.3% of one core
  (Intel Core Ultra 9 275HX, RTX 5070 Ti Laptop GPU, 2560x1440).
- The game writes `settings.ron` with its defaults on first run, so the
  player's file held `wallpaper_fps: 15, battery_fps: 5`. Changing only the
  defaults would not have reached them.

## Changes

- The desktop runs at 30 frames a second, 10 on battery
  (`Settings::default`).
- `settings.ron` gains `version` (1). A file from before it (read as 0)
  still on exactly 15 and 5 is moved to 30 and 10 and saved back by
  `Settings::load`. Any other rates are the player's choice and are kept;
  the file is left untouched. After the move, choosing 15 and 5 again is
  respected.
- SPEC frame pacing row and STYLE rule 10 now say 30.

## Task report

| Step | Command | Result |
|------|---------|--------|
| RED (09feeb4) | `cargo test --release -p terrarium settings` | 15 passed, 4 failed: the three default-rate tests (expected 30/10, got 15/5) and the old-file move (got 15) |
| GREEN (14f1f94) | same | 19 passed |
| Workspace | `cargo test --workspace --release --no-fail-fast` | all green, terrarium 343 passed |
| Lint | `cargo clippy --workspace --all-targets --release -- -D warnings`, `cargo fmt --all --check` | clean |
| Bench | `terrarium --bench 36000` (built in a scratch target dir; the running game locks `target/release`) | PASS, world hash 0xB4D373D7222DCB84 unchanged |

## Test specification

| # | What is guaranteed | Test | Type | Result |
|---|--------------------|------|------|--------|
| 1 | A fresh install lives on the desktop at 30 FPS, 10 on battery | `settings::tests::defaults_live_on_the_desktop_with_autostart_off`, `battery_lowers_the_desktop_rate` | unit | PASS |
| 2 | A file missing the rates takes the new ones | `settings::tests::missing_fields_take_defaults` | unit | PASS |
| 3 | The file the game wrote before version 1 (byte for byte, CRLF) moves to 30 and 10 and is saved back | `settings::tests::a_file_still_on_the_old_default_rates_moves_to_the_smoother_ones_and_is_saved` | integration (file) | PASS |
| 4 | Rates the player chose (24/4) are kept and the file is untouched; 15/5 chosen after the move is kept | `settings::tests::rates_the_player_chose_are_kept` | integration (file) | PASS |
| 5 | Settings round-trip with the version field | `settings::tests::ron_round_trips` | unit | PASS |

## Known gaps

- The real game's drawing cost at 30 FPS on the desktop was not measured:
  while a window covers the desktop the game draws nothing, so it could not
  be measured from this session. Expected to scale with the rate (about
  double the cost at 15). Confidence: certain it scales, speculating on the
  exact figure.
- A player who deliberately picked exactly 15 and 5 before this version is
  moved to 30 and 10 once; they can set it back and it then sticks.
- 30 FPS on a high-refresh panel may not divide its refresh rate evenly;
  not addressed here.
