# TDD evidence: living art, phase 1 (villagers in the world)

Branch `art-phase1`, base `main` at `27df39c` (PR #8 merged after the user
approved the style: "Art looks good, approved to continue"). Source plan: the
pocket diorama phases in `.claude/plans/next-steps.plan.md`; no separate plan
file. Interpretation: phase 1 is the pipeline (sprite sheet, depth order)
proven end to end by its first consumer, the real villagers, so it ships a
visible change instead of plumbing alone. Phase 2 deepens villagers (task
animations, emotes, personality idles, elders).

## User journeys

1. As a player, I want every villager drawn in the new style, so the town
   looks like the approved sample.
2. As a player, I want to tell personalities apart and not see clones, so a
   town of dozens still feels like individuals.
3. As a player, I want villagers to pass behind buildings, so the
   three-quarter view reads as depth.
4. As a desktop user, I want this to stay cheap, so idle CPU stays low.
5. As the reviewer, I want a frame of the real game as a PNG.

## Task report

| Task | Summary | RED | GREEN |
|---|---|---|---|
| Looks and swaps | 6 looks (Bram, Juniper, Tove added), `beard` and `sleepy` faces, skin/hair/cloth swaps, `vary` | 6 tests: `todo!()` in `Book`, and the book had 3 looks | 15 book tests pass |
| Sprite sheet | shelf packer with a 1 px gap, paint once, dirty flag | 5 tests panic on `todo!()` | pass; one real bug fixed (below) |
| Folk | poses from id and time, bake 5 parts per variant, upload, draw | 5 tests panic | pass; 500 villagers fit on one 1024 x 1024 sheet |
| Depth order | camp, buildings, villagers sorted by ground line | 1 test panics | pass |
| `--shot` | save a frame of the running game | compile error: no field `shot` | pass |

RED commit `167f528`: `cargo test -p terrarium --release` 177 passed, 17
failed, every failure new. GREEN commit `c340c53`: 195 passed.

## Test specification

| # | What is guaranteed | Test | Result |
|---|---|---|---|
| 1 | Every personality in the sim has a look | `book::every_personality_has_a_look` | PASS |
| 2 | The same villager always wears the same variant | `book::a_villager_always_wears_the_same_variant` | PASS |
| 3 | 120 villagers of one personality span at least 4 skins, hairs, and cloths, and 60 distinct outfits | `book::a_town_is_not_a_row_of_clones` | PASS |
| 4 | Swaps touch only their color groups; Mabel's hair never changes; outlines never swap | `book::dressing_swaps_only_the_groups_a_look_varies` | PASS |
| 5 | A swap missing a color is an error naming it | `book::a_swap_missing_a_color_is_reported` | PASS |
| 6 | All six silhouettes differ by at least 6 pixels; blinks touch only eye rows; no pure black | existing book tests, now over 6 looks | PASS |
| 7 | Sheet slots never touch, stay on the sheet, paint once, and a full sheet says so without corrupting later inserts | `sheet::*` (5) | PASS |
| 8 | Walkers stride, idlers stand and breathe, blinks are brief and not in unison | `folk::walkers_stride_and_idlers_stand`, `idlers_breathe`, `blinks_are_brief_and_not_in_unison` | PASS |
| 9 | A variant bakes 5 parts once; 500 villagers fit | `folk::a_variant_is_baked_once`, `a_town_fits_on_the_sheet` | PASS |
| 10 | Things further back draw first; ties left to right | `entities::things_further_back_are_drawn_first` | PASS |
| 11 | `--shot PATH --at S` parses; a missing path is an error | `tests::game_shot_flag` | PASS |

## Gates

- `cargo test --workspace --release --no-fail-fast`: 12 of 12 suites ok.
- `cargo clippy --workspace --all-targets --release -- -D warnings`: clean.
- `cargo fmt --all --check`: clean.
- `terrarium --bench 36000`: PASS; the sim is untouched, world hash
  `0xF658E5615CD7851C` as before.

## Bug found by the tests

`a_full_sheet_says_so` failed in GREEN: when the sheet was full, the insert
had already reset the shelf height, so the next insert started a "new shelf"
one pixel down and overlapped placed sprites. The insert now leaves the sheet
untouched when it fails.

## Visual review

- `--shot` frame of a new world (seed 7, winter): villagers render with their
  looks, outlines, and blush; variants visible (two Mabels in different skin
  and cardigans).
- `docs/art/villagers.png` (all six looks, five variants each): Tove's sun hat
  read as a headband, so the crown was made taller (silhouette tests rerun).

## Known gaps

- Terrain is still baked at 8 px per tile, so its pixels are coarser than the
  villagers' 16 per tile. Phase 3 re-bakes it.
- Buildings and the camp keep their old rectangle art until phase 4.
- White hair is low-contrast on snow; the outline keeps it readable.
- Drawing (`Folk::draw`, `upload`) is GPU code with no unit tests; it was
  checked through the `--shot` frame.
