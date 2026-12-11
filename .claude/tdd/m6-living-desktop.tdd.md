# M6 Living desktop: TDD evidence

**Source plan:** the M6 to M10 "living desktop" replan approved in conversation ("Perfect, I like the plan. Please execute"). There is no plan file; the journeys below were derived from that plan.

## User journeys

1. As a player, I want the world to be my wallpaper, so it lives on my desktop all day without costing CPU.
2. As a player, I want a hotkey and a tray icon that bring the world forward to play and send it back, so switching is instant.
3. As a player, I want the desktop view to drift around the world by itself and show me when mail or a gift is waiting.
4. As a player, I want my choices (start mode, hotkey, frame rates, autostart) kept in an editable file, with autostart off unless I turn it on.

## Spike: can the window live in the desktop?

`examples/wallpaper_probe.rs` (commit `5e6390b`). On Windows 11 10.0.26300 the icons view and a WorkerW sit inside Progman (24H2 layout). A plain child window never reached the screen (user check: no magenta; desktop capture 0/165). A `WS_EX_LAYERED` child of Progman placed below `SHELLDLL_DefView` did. In the user-run check, 162 of 163 uncovered screen points showed the probe color (desktop capture 164/165), and the window was restored to a normal window afterward.

## Task report

| Cycle | RED commit | GREEN commit | RED result | GREEN result |
|---|---|---|---|---|
| Settings, hotkey, mode machine, wallpaper pacing | `8d41c12` | `ec173e5` | 85 passed, 27 failed (all new, `todo!()` stubs) | 112 passed |
| Start flags, tray menu, frame-state choice; platform wiring | `525e898` | `f55ae79` | 112 passed, 4 failed (all new) | 116 passed |
| Diorama camera, glide, news marks | `2b86206` | `5b4547c` | 115 passed, 10 failed (9 new + follow, which now delegates to glide) | 125 passed |
| Autostart command | `5294ca7` | `c57a1a5` | 125 passed, 1 failed (new) | 126 passed |

Command for every cycle: `cargo test -p terrarium --release`.

## Test specification

| # | What is guaranteed | Test | Type | Result |
|---|---|---|---|---|
| 1 | Defaults: start on the desktop, Ctrl+Alt+T, 15/5 fps, autostart off | `settings::defaults_live_on_the_desktop_with_autostart_off` | unit | PASS |
| 2 | Settings round-trip through RON; missing fields take defaults; garbage is an error | `ron_round_trips`, `missing_fields_take_defaults`, `garbage_is_an_error` | unit | PASS |
| 3 | Rates are clamped (1 to 60, battery never above the desktop rate); a bad hotkey falls back to the default | `sanitized_clamps_rates_and_fixes_hotkey`, `battery_lowers_the_desktop_rate` | unit | PASS |
| 4 | A missing file gives defaults silently; a broken file gives defaults and a note, and is left untouched; save then load round-trips and sanitizes | `load_missing_file_...`, `load_broken_file_...`, `save_then_load_and_sanitize_on_load` | integration (temp files) | PASS |
| 5 | Hotkeys parse in any order and case; plain or shift-only keys, duplicates, and unknown or out-of-range keys are rejected; Win32 codes and canonical text are right | `parses_hotkeys`, `rejects_bad_hotkeys`, `hotkey_win32_codes`, `hotkey_displays_canonically` | unit | PASS |
| 6 | The mode machine: hotkey toggles; Esc or close returns to the desktop only when play was opened from it; the tray opens, raises, pauses, and quits; a refused desktop falls back to a window for good; play always draws | `desktop::tests::*` (9 tests) | unit | PASS |
| 7 | The desktop counts as covered only when a non-shell window hides at least 95% of the monitor, or is maximized over at least half of it | `nothing_in_front_...`, `maximized_or_fullscreen_...`, `small_or_other_monitor_...` | unit | PASS |
| 8 | Frame states: `Wallpaper(fps)` paces at its rate (0 means 1 fps), `Hidden` never draws, and the wallpaper view takes priority over focus and minimize | `pacing::tests::*` | unit | PASS |
| 9 | `--window` and `--wallpaper` override the settings, and the last flag wins | `tests::start_mode_flags_override_settings` | unit | PASS |
| 10 | The tray menu reads Play, Pause or Resume drawing, Quit | `tray_menu_offers_play_pause_and_quit` | unit | PASS |
| 11 | The diorama opens on the camp, holds each spot for 40 s, never repeats a spot back to back, tours 4 or more spots, is deterministic per seed, and is safe when spots shrink | `diorama::tests::*` (7 tests) | unit | PASS |
| 12 | Glide is slower than follow and independent of frame rate | `camera::tests::glide_is_slower_than_follow_...` | unit | PASS |
| 13 | News marks show unread mail and the ready gift | `news_marks_show_what_is_waiting` | unit | PASS |
| 14 | The autostart command quotes the exe, starts on the desktop, and keeps `--save` | `autostart_starts_on_the_desktop` | unit | PASS |

## Manual and runtime checks

- **Smoke run** (scratch save, seed 7, Windows): the game window `MINIQUADAPP` had parent Progman with exstyle `0xC0010` (layered).
  - CPU while the desktop was covered: 0.016 s over 5 s and 0.031 s over 10 s, about 0.3% of one core. Working set was 76 MB.
  - `WM_CLOSE` on the desktop window quit cleanly, wrote `world.sav`, and wrote the default `settings.ron`.
- **Autostart:** with autostart off (the default), the `HKCU\...\Run` key has no Terrarium value after runs.
- **Benchmark:** `terrarium --bench 36000` (500 villagers) passed the tick and catch-up targets. Catch-up of 30 quiet days plus 40000 ticks took 2.5 s.
- **Release binary:** 1,636,864 bytes.
- **Lint and format:** clippy `-D warnings` is clean on Windows and `x86_64-unknown-linux-gnu`, and fmt is clean.

## Coverage and known gaps

- **Not unit tested:** the Win32 code in `platform/windows.rs` and `platform/tray.rs` (attach, detach, registry, tray, hotkey). It was exercised by the smoke runs above; the hotkey and tray still need the user to try them interactively.
- **Not measured:** CPU while the desktop is visible at 15 fps, because measuring it would mean minimizing the user's windows.
- **Not exercised on the user's machine:** turning autostart on.
- **Explorer restart:** probably destroys the desktop window (speculative). Recovery is listed in SPEC section 12 for M10.
- **macOS and Linux:** start as a window. Wallpaper mode there is listed for M10.
- **Coverage tool:** none is configured for this workspace (the same as earlier milestones). Coverage is argued from the test list above.
