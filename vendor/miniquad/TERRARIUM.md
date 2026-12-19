# Why this copy exists

This is miniquad 0.4.11 from crates.io (MIT or Apache-2.0, licenses beside
this file) with one change, in `src/native/windows.rs`, `set_cursor_grab`:
it returns early when asked to free a mouse this window never grabbed.

macroquad 0.4.16 calls `set_cursor_grab(false)` once a frame. On Windows that
is `ClipCursor(NULL)`, which frees the cursor for every program, so any game
running over the wallpaper lost its mouse lock up to 30 times a second.

Left out: the `java`, `js`, and `.github` folders, and packaging files.

To update: copy the new release over this folder, put the change back, and
run `scripts/mouse-lock-check.ps1` with Terrarium as the wallpaper (0 is
right). Drop the copy and the `[patch.crates-io]` entry once miniquad or
macroquad no longer frees a cursor it did not grab.
