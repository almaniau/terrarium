# TDD evidence: zoom keys and living art phase 2 (villagers act)

Branch `art-phase2`, base `main` at `5922742` (PR #9 merged; CI 6/6). User
request: "Add a key to zoom in, and lets start on phase 2." Source plan: the
phase 2 line in `.claude/plans/next-steps.plan.md` (task animations, emotes,
personality idles, elders and children). The UI and environment plan asked
for in the same message is `.claude/plans/ui-and-environment.plan.md`, which
awaits confirmation; no code from it is here.

## User journeys

1. As a player, I want a key to zoom, so I don't need a mouse wheel.
2. As a player, I want to see what each villager is doing (chopping, mining,
   building, foraging, eating, chatting, sleeping).
3. As a player, I want personalities to show even when villagers are idle.
4. As a player, I want elders and children to look and move their age.

## Task report

| Task | RED | GREEN |
|---|---|---|
| Zoom keys: `=` and keypad `+` zoom in, `-` and keypad `-` zoom out, 2.5x per second when held, about the screen center, ignored while typing | `483dcbc`: camera 9 passed, 2 failed on `todo!()` | `6436b25`: 197 passed |
| Acts: task to activity, frames with tool swings, bubbles, idles, ages | `e92a824`: 197 passed, 14 failed, all on `todo!()` (acts, props, `elder_hair`) with `props.ron` empty | `20561f6`: 211 passed |
| Props and bubbles in `data/art/props.ron`, loaded and checked | in the RED above | 4 props tests pass |
| Silver elder hair (`elder_hair` swap), elders a variant of their own | in the RED above | 16 book tests pass |

## Test specification

| # | What is guaranteed | Test | Result |
|---|---|---|---|
| 1 | Zoom keys give +1/-1, cancel when both are held, and do nothing while typing | `camera::zoom_keys_zoom_unless_typing` | PASS |
| 2 | Held-key zoom is frame-rate independent (2 half-second frames = 1 full second) | `camera::held_zoom_keys_zoom_at_a_steady_rate` | PASS |
| 3 | Every task maps to the right act; asleep wins; walking to a job shows walking | `acts::tasks_map_to_acts` | PASS |
| 4 | Workers hold their tool and both swing frames appear | `acts::workers_swing_their_tools` | PASS |
| 5 | Foragers hold a basket, eaters bite, bookish idlers read | `acts::gatherers_eaters_and_readers_hold_things` | PASS |
| 6 | Children never hold work tools and they hop | `acts::children_play_instead_of_holding_work_tools` | PASS |
| 7 | Elders step more slowly and use a cane; adults don't | `acts::elders_walk_slowly_with_a_cane` | PASS |
| 8 | Chat bubbles come and go, only heart, note, or dots | `acts::chatters_show_brief_bubbles` | PASS |
| 9 | Sleepers keep their eyes closed and dream | `acts::sleepers_close_their_eyes_and_dream` | PASS |
| 10 | All six personalities idle differently | `acts::personalities_idle_differently` | PASS |
| 11 | Every act, personality, and age moves at most 2 px up, 1 down, 1 sideways | `acts::motion_stays_small` | PASS |
| 12 | Blinks are brief and staggered; idlers breathe; walkers stride (moved from `folk::pose`) | `acts::blinks_are_brief_and_not_in_unison`, `idlers_breathe_and_walkers_stride` | PASS |
| 13 | Every prop and bubble exists, tools and food have 2 frames, bubbles share a size | `props::every_prop_and_emote_is_drawn` | PASS |
| 14 | Props stay within reach of the villager; all pixels colored; a missing prop is named | `props::*` (3 more) | PASS |
| 15 | Elders' hair goes silver unless the look fixes it (Mabel); only hair changes | `book::elders_go_gray_unless_their_hair_is_fixed` | PASS |
| 16 | Props and bubbles bake up front; an elder is a separate variant; 500 villagers (1 in 5 elders) fit | `folk::*` (3) | PASS |

## Gates

- `cargo test --workspace --release --no-fail-fast`: 12 of 12 suites ok, 0 FAILED.
- `cargo clippy --workspace --all-targets --release -- -D warnings`: clean
  (it caught `Grid::h` still marked test-only after the release build began
  using it).
- `cargo fmt --all --check`: clean.
- `terrarium --bench 36000`: PASS; world hash `0xF658E5615CD7851C`, unchanged.

## Visual review

- `--shot` after 8 s: the morning card pauses the town, so the frame matches
  phase 1; activities were reviewed through a lineup instead.
- `docs/art/acts.png` (made with the real look book, props, and frames): the
  raised pick and hammer covered the face, so the raised frames moved beside
  the head (`props.ron`), and the lineup was regenerated.

## Known gaps

- The in-game frame doesn't show acts yet (morning card); a `--shot` option
  that skips the card would help reviews (small follow-up).
- Carried goods are still the old colored square; a proper sack or log
  bundle belongs with the UI and environment plan.
- Tool swings aren't synced to the sim's work ticks; they're decorative.
