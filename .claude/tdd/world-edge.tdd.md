# TDD evidence: the view stops at the edge of the world

**Source:** the user's request, 2026-12-13: "make it so that you cant go past
the current boundary where the land ends so it doesnt look out of place".
No plan file.

## User journey

As a player, I want the view to stop at the edge of the world, so that I never
see the flat sea drawn beyond it.

Reading of "where the land ends": the edge of the 256 x 256 world. Before this
change the view's center was kept inside the world, so half a screen past the
edge could show, and zooming out to 3 px per tile showed the square world in a
field of flat sea.

## Change (`camera.rs`, `main.rs`)

- `Camera::clamp_to(world_size, screen)`:
  - zoom never goes below the scale at which the world fills the screen one
    way (`screen / world`, larger component);
  - the center stays at least half a view from every edge.
- `main.rs`: both the play camera and the desktop camera are clamped every
  frame with the current screen size, so a window that changes size (going to
  play, another monitor) is covered too.

## Task report

| Step | Command | Result |
|------|---------|--------|
| RED (see `git log`) | `cargo test --release -p terrarium camera::` | 12 passed, 2 failed |
| GREEN (see `git log`) | same | 14 passed |
| Workspace | `cargo test --workspace --release --no-fail-fast` | 597 passed, 0 failed |
| Lint | clippy `-D warnings`, `cargo fmt --all --check` | clean |
| Bench | `terrarium --bench 36000` | PASS, world hash 0xB4D373D7222DCB84 unchanged |
| Look | `--window --zoom 3 --shot`, before and after, on a copy of the user's save | `docs/art/world-edge.png`: before, the world in flat sea; after, the world fills the screen |

## Test specification

| # | What is guaranteed | Test | Type | Result |
|---|--------------------|------|------|--------|
| 1 | From any start, even outside the world, the view shows nothing past the edge, and panning alone keeps the zoom | `camera::tests::the_view_stops_at_the_edge_of_the_world` | unit | PASS |
| 2 | Zoomed all the way out on the 4K play window, the world just fills the screen one way | `camera::tests::zooming_out_stops_when_the_world_fills_the_screen` | unit | PASS |
| 3 | A view well inside the world is not moved or rezoomed | `camera::tests::a_view_well_inside_the_world_is_left_alone` | unit | PASS |

## Known gaps

- On the user's 4K screen the lowest zoom is now 15 px per tile, so the far
  map (which fades in below 6) no longer appears there. That follows from the
  request: a 16:9 screen cannot show the whole square world without showing
  past its edge.
- The world is square and the screen is wide, so fully zoomed out the top and
  bottom of the world are off screen and reached by panning.
- Drawing only; the sim is untouched.
