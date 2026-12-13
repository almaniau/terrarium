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

## Follow-up: the world vanished on the way back

The user tried it: "It does but when I presssed it again it disappeared",
then "Still disappears" after a first fix.

- First fix, wrong and reverted (25eccc2, f0a555e, reverted in 2b01870):
  a `PrintWindow` capture of the desktop window was all black, read as the
  driver dropping a layered window after full screen, so play was kept
  layered. It changed nothing for the user.
- Diagnosis with a temporary logging build (uncommitted): after Esc the
  window drew about 30 frames a second for 2.5 s with the desktop
  uncovered, then a maximized Discord window became the front window and
  drawing stopped as covered. The black capture had only shown a window
  that was not drawing because it was covered. The user confirmed "Discord
  comes back".
- Cause: Windows' "show desktop" only hides windows until another window
  takes focus; the full-screen game taking focus ends it, so the windows
  come back behind the game and are in front of the world on return.
- Fix: the cover check tells `ModeMachine` whether the desktop is in plain
  view (`set_desktop_showing`, only counted on the desktop). Play begun
  from a clear desktop comes back with `Effect::AttachClearingDesktop`,
  which attaches and then posts the taskbar's "minimize all" (`WM_COMMAND`
  419 to `Shell_TrayWnd`). Play begun over a window comes back with plain
  `Attach`, leaving windows alone.

| Step | Command | Result |
|------|---------|--------|
| RED (a0ffbcd) | `cargo test --release -p terrarium desktop::` | 14 passed, 2 failed |
| GREEN (93987f7) | same | 16 passed |
| Workspace | `cargo test --workspace --release --no-fail-fast` | 597 passed, 0 failed |
| Lint | clippy `-D warnings`, `cargo fmt --all --check` | clean |
| Bench | `terrarium --bench 36000` | PASS, world hash 0xB4D373D7222DCB84 unchanged |

| # | What is guaranteed | Test | Type | Result |
|---|--------------------|------|------|--------|
| 5 | Play begun from a clear desktop (hotkey or tray) returns clearing it again | `desktop::tests::coming_back_to_a_clear_desktop_clears_it_again` | unit | PASS |
| 6 | Play begun over a window returns leaving windows alone | `desktop::tests::coming_back_over_a_window_leaves_the_windows_alone` | unit | PASS |
| 7 | The desktop as it was when play began decides, not what is seen while playing | `desktop::tests::the_desktop_as_it_was_when_play_began_decides` | unit | PASS |

Gaps: that "minimize all" (419) still works on this Windows 11 build is
checked by the user on the real desktop. The cover check runs every
0.5 s, so a press within half a second of uncovering the desktop may be
judged by the state just before. Clicking the tray icon makes the taskbar
the front window, which counts as the desktop showing even with a window
behind it.

## Follow-up 2: the real cause, and the minimize-all fix reverted

The user tried the minimize-all fix: "Still disappears".

- Logging build with screen captures (uncommitted; patch kept outside the
  repo): "minimize all" was sent and accepted, and for 1.5 s after Esc no
  window covered the desktop. The screen captures at that moment showed the
  plain Windows wallpaper, not the world. So windows coming back was never
  the cause, and the first black `PrintWindow` capture had been right.
- Self-test (uncommitted): the game made one round trip on its own on a
  copy of the save and captured its own window with `PrintWindow` at each
  step. Window exactly the monitor's size: drawn before playing (mean 202)
  and while playing (196), black after going back (0) in 3 of 3 runs. Play
  window one row taller: drawn after going back (202) in 3 of 3 runs. A
  screen capture while playing showed the taskbar still hidden.
- Cause (the effect is measured; the mechanism is our best reading): a
  borderless window exactly the size of the monitor is shown by the
  graphics driver directly rather than through the desktop compositor, and
  it does not switch back once the window is inside the desktop.
- Fix: `play_rect_for` makes the play window one row taller than the
  monitor. The extra row is off screen.
- The minimize-all change (a0ffbcd, 93987f7) is reverted in b8ce1d0: its
  premise was wrong, and in the self-test it minimized windows it should
  have left alone. Rows 5 to 7 above no longer apply.

| Step | Command | Result |
|------|---------|--------|
| RED (see `git log`) | `cargo test --release -p terrarium platform::windows` | 3 passed, 1 failed |
| GREEN (27eb6eb) | same | 4 passed |
| Workspace | `cargo test --workspace --release --no-fail-fast` | 595 passed, 0 failed |
| Lint | clippy `-D warnings`, `cargo fmt --all --check` | clean |
| Bench | `terrarium --bench 36000` | PASS, world hash 0xB4D373D7222DCB84 unchanged |

| # | What is guaranteed | Test | Type | Result |
|---|--------------------|------|------|--------|
| 8 | The play window covers the monitor edge to edge and one row past the bottom | `platform::windows::tests::the_play_window_reaches_one_row_past_the_monitor_so_the_desktop_can_show_it_again` | unit | PASS |
| 9 | The play window still covers the whole primary monitor | `platform::windows::tests::playing_covers_the_whole_monitor_like_the_wallpaper` | unit | PASS |

Gaps: the unit test fixes the rectangle, not the driver behavior; the
self-test that shows the driver behavior needs the real desktop and is not
in the suite. Tested on one machine (RTX 5070 Ti Laptop, OpenGL); other
drivers may not need the extra row, and it does no harm there.
