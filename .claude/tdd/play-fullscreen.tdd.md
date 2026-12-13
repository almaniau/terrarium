# TDD evidence: play full screen

Branch `play-fullscreen`, base `main` (4bdcf51). User request:
"/ecc:tdd-workflow When i want to actually interact with the game I dont
want it to open into a window instead it should either stay as the
wallpaper or fullscreen itself. Whichever is better". No plan file; the
journey below was derived during this run.

## User journey

As a player with Terrarium as my wallpaper, when I press the hotkey or the
tray icon to play, I want the world I was looking at to come forward and
fill my screen, not shrink into a framed window, so that playing feels like
the wallpaper waking up.

## Choice: full screen, not an interactive wallpaper

- On the desktop the game is a child of Progman (or WorkerW) below
  `SHELLDLL_DefView`, which holds the icons and takes the mouse; Windows
  does not give keyboard focus to a window inside the desktop. Playing in
  place would mean fighting Explorer for input, and the icons would sit on
  top of the game.
- A frameless popup covering the same monitor looks identical, takes input
  normally, and Windows hides the taskbar while it has focus.

## Changes (`platform/windows.rs`)

- `detach_from_desktop` now unparents the window, sets `play_style`
  (popup; no child, caption, or resize border) and moves it over
  `play_rect` (the primary monitor, the rect the wallpaper covers), then
  focuses it. Before, it restored a framed window at its last normal
  position.
- `attach_to_desktop` uses `desktop_style` (child; no popup or frame). The
  saved normal-window rect (`NORMAL_RECT`) is gone: nothing returns to it.
- `--window` / `start_in: Window` still start in a normal window. After a
  round trip through the desktop, play is full screen.
- `--help`, SPEC (switching line), and `desktop::Mode`/`Effect` docs
  updated.

## Task report

| Step | Command | Result |
|------|---------|--------|
| RED (6771cf2) | `cargo test --release -p terrarium platform::windows` | 0 passed, 3 failed (todo stubs) |
| GREEN (91b894b) | `cargo test --release -p terrarium platform` | 4 passed |
| Workspace | `cargo test --workspace --release --no-fail-fast` | 594 passed, 0 failed; terrarium 355 |
| Lint | `cargo clippy --workspace --all-targets --release -- -D warnings`, `cargo fmt --all --check` | clean |
| Bench | `terrarium --bench 36000` (scratch target dir; the running game locks `target/release`) | PASS, world hash 0xB4D373D7222DCB84 unchanged |

## Test specification

| # | What is guaranteed | Test | Type | Result |
|---|--------------------|------|------|--------|
| 1 | Coming forward from the desktop leaves no frame: popup, not child, no title bar or resize border, other bits kept | `platform::windows::tests::playing_from_the_desktop_leaves_no_frame_around_the_world` | unit | PASS |
| 2 | Play covers exactly the monitor the wallpaper covers | `platform::windows::tests::playing_covers_the_whole_monitor_like_the_wallpaper` | unit (real system metrics) | PASS |
| 3 | Going back to the desktop drops the popup and any frame and becomes a child again | `platform::windows::tests::going_back_to_the_desktop_drops_the_play_style` | unit | PASS |
| 4 | Mode switching (hotkey, tray, Esc, close, refused desktop) is unchanged | existing `desktop::tests` | unit | PASS |

## Known gaps

- The Win32 calls themselves (SetParent, SetWindowPos, focus, the taskbar
  hiding) are not covered by tests; they need the real desktop. The user
  checks them by pressing the hotkey on this build.
- Only the primary monitor is used, as for the wallpaper.
- A player who wants a framed window after visiting the desktop must
  restart with `--window`; no setting for it (not asked for).

## Follow-up: the way back drew nothing

The user tried it: "It does but when I presssed it again it disappeared",
then picked "Gone from desktop" (going back showed the plain Windows
wallpaper, not the world).

- Diagnosis: the window was in place (child of Progman between
  `SHELLDLL_DefView` and `WorkerW`, layered, alpha 255, 2560x1440), but a
  `PrintWindow` capture of it was all black. A throwaway `--window` copy on
  a scratch save captured fine (173 colors), so the capture works and the
  desktop window was not getting frames.
- Cause (confidence: likely, not proven): `detach_from_desktop` dropped
  `WS_EX_LAYERED`, and a plain frameless window exactly covering the
  monitor is handed to the driver's direct full-screen path; after
  reparenting into the desktop it did not come back to composition.
- Fix: `play_ex_style` keeps the window layered (alpha 255) while playing,
  so it never leaves the composited path.

| Step | Command | Result |
|------|---------|--------|
| RED (25eccc2) | `cargo test --release -p terrarium platform::windows` | 3 passed, 1 failed (todo stub) |
| GREEN | `cargo test --release -p terrarium platform` | 5 passed |
| Workspace | `cargo test --workspace --release --no-fail-fast` | 595 passed, 0 failed |
| Bench | `terrarium --bench 36000` | PASS, world hash unchanged |

| # | What is guaranteed | Test | Type | Result |
|---|--------------------|------|------|--------|
| 5 | Playing keeps the window layered, so going back to the desktop still draws | `platform::windows::tests::playing_stays_layered_so_the_way_back_to_the_desktop_still_draws` | unit | PASS |

Gap: whether the world now shows after a round trip is checked by the
user on the real desktop; it cannot be checked here while another window
covers the desktop (the game draws nothing then).
