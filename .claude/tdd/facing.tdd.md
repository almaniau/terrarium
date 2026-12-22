# TDD evidence: V1 and V2, villagers that face 4 ways

Branch `facing`, from main `cb08828`. Source plan:
`.claude/plans/ui-and-facing.plan.md` (approved), steps V1 (the look) and V2
(facing in the game). The user's request: "Make another plan for reworking the
UI and making directional art for villagers", with answers "4 ways" and
"Villagers first". Visual gates: "Facing approved" (V1 look) and "Approved,
open PR" (V2 in the game).

Commits:

- V1 RED `faba6bc`, GREEN `84b97e0`, fix `29e58d5`
- V2 RED `d3c0a0d`, GREEN `35a3ee6`

## User journeys

1. As a player, I want villagers drawn from the front, the back, and the side,
   so that a villager walking away or across reads as one.
2. As a player, I want a walking villager to face the way they go, without
   flicker on diagonal or zigzag paths.
3. As a player, I want a working villager to face the job, and two talking
   villagers to face each other.
4. As a player, I want idle and sleeping villagers to face me.
5. As a player, I want held tools and carried loads on the hand side, and
   behind the body when seen from the back.
6. As a player, I want the sim, my save, and the speed unchanged.

## Plan to test mapping

| # | What is guaranteed | Test | RED | GREEN |
|---|---|---|---|---|
| 1 | Every look has front, back, and side art | `book::every_look_is_drawn_in_three_views` | no `View` (compile) | pass |
| 2 | Each view is its own picture | `book::each_view_is_its_own_picture` | compile | pass |
| 3 | Every view is one piece on the same feet | `book::every_view_is_one_piece_on_the_same_feet` | compile | pass |
| 4 | Walking moves the legs in every view | `book::walking_moves_the_legs_in_every_view` | compile | pass |
| 5 | Side and back silhouettes differ | `book::side_and_back_silhouettes_are_distinct` | compile | pass |
| 6 | From the side only the eye blinks; from behind nothing | `book::from_the_side_only_the_eye_blinks_and_from_behind_nothing` | compile | pass |
| 7 | A look missing its side view is reported | `book::a_look_without_its_side_view_is_reported` | compile | pass |
| 8 | Walkers face the way they go | `facing::walking_faces_the_way_they_go` | no `Facing` (compile) | pass |
| 9 | Diagonal and staircase walks change facing at most once in 600 frames | `facing::a_diagonal_walk_never_flickers` | compile | pass |
| 10 | A real turn is taken within about half a tile | `facing::a_real_turn_is_taken_soon` | compile | pass |
| 11 | Workers face the job | `facing::working_faces_the_job` | compile | pass |
| 12 | Talkers face each other, even on one spot | `facing::talkers_face_each_other` | compile | pass |
| 13 | Idle and asleep face the viewer | `facing::idle_and_asleep_face_the_viewer` | compile | pass |
| 14 | Waiting for a path keeps the last facing | `facing::waiting_for_a_path_keeps_the_last_facing` | compile | pass |
| 15 | Left and Right use the side view; only Left is mirrored | `facing::each_facing_has_its_view_and_only_left_is_mirrored` | compile | pass |
| 16 | A villager who left is forgotten | `facing::a_villager_who_left_is_forgotten` | compile | pass |
| 17 | Every view is baked to the sheet, and the views differ | `folk::every_view_is_baked_and_differs` | compile | pass |
| 18 | A prop is mirrored with the villager | `folk::a_prop_is_mirrored_with_the_villager` | compile | pass |
| 19 | From behind, the body hides the prop | `folk::from_behind_the_prop_is_hidden_by_the_body` | compile | pass |
| 20 | A carried load stays on the hand side | `entities::a_carried_load_stays_on_the_hand_side` | compile | pass |

## Validation run at GREEN `35a3ee6`

- `cargo test --workspace --release --no-fail-fast`: 831 passed, 0 failed
  (490 in the app).
- `cargo clippy --workspace --all-targets --release -- -D warnings`: clean
  for terrarium (the vendored miniquad warnings were already there).
- `cargo fmt --all --check`: clean.
- `terrarium --bench 36000`: hash `0x76833DE8A11214BB` (unchanged), targets
  PASS, catch-up PASS, heap 31.2 MiB.
- In-game shots from a scratch world (`--new --seed 7`), not the user's save,
  approved by the user.

## Notes and known gaps

- Facing is render-only. It reads the sim and never writes it, so the hash and
  the save format (v12) are unchanged.
- Three views take three times the space, so the sprite sheet grew from
  1024x1024 to 2048x1536 (about 12 MB of texture, up from 4 MB). This was
  found by `a_town_fits_on_the_sheet`, which failed at 1024x1024 with a
  226-villager town.
- Emotes follow the facing side but are never flipped, so their text stays
  readable.
- The frame-time cost of facing was not measured. It is one hash map lookup
  per villager per frame.
- No coverage tool is set up for this workspace. Each new behavior above
  has its own test.
