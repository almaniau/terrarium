# TDD evidence: the new interface

Branch `ui-look`, from main `83ff140`. Source plan:
`.claude/plans/ui-and-facing.plan.md` (U1 look, U2 kit and font, U3 layout and
motion). Visual gate: "UI look approved" (2026-12-21) on the U1 mockups.

Commits: U1 look `d93ed6a`, RED `99e29a9`, GREEN `63b9a96`.

Order of work, stated plainly: the layout in `ui.rs` was written together with
its tests. The painter's, pages', and motion's tests came before the painter:
RED did not compile because `Plan`, `Page`, `Person`, `settle`, and the rest
did not exist.

## User journeys

1. As a player, I want an interface that looks like the world it lies on.
2. As a player, I want to see my town, not bars and boxes over it.
3. As a player, I want every button and key to do what it did before.
4. As a player, I want it to fit any window, and to be readable at night.

## Test specification

| # | What is guaranteed | Test | Result |
|---|---|---|---|
| 1 | Everything fits, with real data, at six window sizes | `hud::the_real_interface_fits_every_window` | pass |
| 2 | A villager's panel fits and always shows the needs | `hud::a_villagers_panel_fits_and_always_shows_the_needs` | pass |
| 3 | Every letter, ledger, and card fits its page | `hud::every_page_fits_its_panel_in_every_window` | pass |
| 4 | Notes keep clear of open panels and letters | `ui::notes_keep_clear_of_what_is_open` | failed at run time (a real overlap), then pass |
| 5 | A modal sits mid screen and takes every click | `ui::a_modal_sits_mid_screen_and_takes_every_click` | pass |
| 6 | The pay buttons stay under the mouse while paying | `shop::the_pay_buttons_stay_under_the_mouse` | failed at run time (a real shift), then pass |
| 7 | A thing is painted once, not every frame | `hud::the_same_thing_is_painted_once` | pass |
| 8 | What moves comes to rest | `hud::what_moves_comes_to_rest` | pass |
| 9 | The mail wiggles once for a new letter | `hud::the_mail_wiggles_once_for_a_new_letter` | pass |
| 10 | A warning can be read, by day and by night | `hud::a_warning_can_be_read` | pass |

## Validation at GREEN `63b9a96`

- Tests, release: 841 passed, 0 failed (345 sim, 496 app; 835 on main).
- `cargo clippy --workspace --all-targets --release -- -D warnings`: exit 0.
- `cargo fmt --all --check`: clean.
- `terrarium --bench 36000`: hash `0x3B2BF9CE4CC07774` (unchanged), targets PASS.
- Work per frame at 1920x1080 on a copy of a real town, median of about 1,030
  frames: 0.35 ms, main 0.26 ms (slowest 0.72 and 1.67). With the shop open: 0.38
  and 0.33. With a villager and the chronicle open: 0.61.
- Live, by clicks on a copy of a real town: follow, rename, close, fold the
  powers, pick a power, open and turn letters, open the shop, and buy a fence
  (567 to 561 Sprigs).

## Known gaps

- Coverage was not measured: no coverage tool is set up for this project.
- With `--dev`, in the smallest window, with the chronicle and a villager open,
  a note can lie over the chronicle. Players never see the speed buttons that
  cause it.
- Not clicked live: paying for a town project and planting in a hole. Both are
  covered by tests only.
