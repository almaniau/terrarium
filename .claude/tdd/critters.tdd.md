# TDD evidence: critters

**Source plan:** `.claude/plans/roadmap.plan.md`, step W4 (critters). The look was approved
before the animals went into the world.

## User journeys

1. As a player, I want small animals living in my world, so that it feels alive.
2. As a player, I want them to follow the land, the season, and the hour, so that a
   summer night looks different from a winter noon.
3. As a player, I want the world to feel lived in but never crowded, and the game as
   light as before.
4. As a player, I want them to notice my villagers: birds take off when someone comes close.

## Change

- `art/critters.rs`: the animals, their looks and poses, and the owl's "hoo" bubble.
- `render/critters.rs`: where each kind lives, when it is out, how it moves, birds taking
  off, the owl's call, fading by zoom and by hour, the glow at night.
- `render/clutter.rs`, `render/paint.rs`: `flower_at` and `stand_at`, so butterflies find
  flowers and owls find full-grown trees exactly where the ground draws them.
- `render/entities.rs`: animals on the ground are sorted with villagers and trees.
- `main.rs`: the animals each frame; `--hour H` for pictures at another hour.
- `art/atlas.rs`: every animal on the sprite sheet.

## Task report

| Step | Commits | RED | GREEN |
|------|---------|-----|-------|
| Look | cd7d5e6, 476d4bc | did not compile: nothing existed yet | 453 app tests passed |
| In the world | 05030c3, ad0c132 | did not compile: nothing existed yet | 468 app |
| Live trial: no birds in the real town | 958cb4a | 1 bird about town | 469 app |
| Night pictures by day (`--hour`) | 92cf4e4, 60c8f6f | did not compile: no such flag | 470 app |
| Live trial: fireflies too faint | d38b0dd | seen in a picture, not a test | 470 app |
| Sprite sheet | c8a4e4a, d227696 | did not compile: no labels yet | 470 app |
| Deliberate break missed: fresh lists every frame | 94c20f5, a04c7a1 | did not compile: no counter yet | 470 app |

| Gate | Command | Result |
|------|---------|--------|
| Workspace | `cargo test --workspace --release --no-fail-fast` | 811 passed, 0 failed |
| Lint | clippy `-D warnings`, `cargo fmt --all --check` | clean |
| Bench | `terrarium --bench 36000` | PASS: mean 794 us, p99 2,518 us |
| Frame cost | a timing test, not committed | 80 us per frame at most (widest summer day view, 127 shown) |
| CPU | main and this branch, 30 s each, twice, window hidden | 0.6 to 0.9% of a core, both |

Bench hash 0x76833DE8A11214BB, the same as on main: animals are drawing only. The save
format stays v12.

## Test specification

| # | What is guaranteed | Test | Type | Result |
|---|--------------------|------|------|--------|
| 1 | Each kind is out in its seasons and hours only | `who_is_about_follows_the_season_and_the_hour` | unit | PASS |
| 2 | Each kind lives on its own ground, off the camp and anything built | `everyone_lives_where_they_belong` | unit | PASS |
| 3 | Homes do not depend on where the camera looks | `homes_stay_put_whatever_is_in_view` | unit | PASS |
| 4 | They move house overnight, never while out | `the_animals_move_house_overnight_and_never_while_they_are_out` | unit | PASS |
| 5 | None in the fog | `nobody_is_seen_in_the_fog` | unit | PASS |
| 6 | Birds are thickest about town | `birds_are_thickest_around_town` | unit | PASS |
| 7 | Some life in view, never a crowd, at near and far zoom | `there_is_life_in_view_but_never_a_crowd` | unit | PASS |
| 8 | Birds take off near a villager and come back | `birds_fly_off_when_a_villager_comes_close_and_come_back_later` | unit | PASS |
| 9 | A bird already scared does not pop into view | `a_bird_already_scared_when_it_comes_into_view_is_not_there` | unit | PASS |
| 10 | No jumps or blinks over 3,600 frames | `nobody_jumps_or_blinks_out` | unit | PASS |
| 11 | They come and go one by one at dusk | `they_come_and_go_softly_at_dusk` | unit | PASS |
| 12 | Still smooth after a month of play | `they_still_move_smoothly_after_a_month` | unit | PASS |
| 13 | The owl calls 2 to 12% of the time | `an_owl_calls_now_and_then` | unit | PASS |
| 14 | They fade out when zoomed far | `they_fade_out_before_the_picture_gets_too_small` | unit | PASS |
| 15 | A frame makes no allocation at all, counted by the allocator | `a_frame_needs_no_new_memory` | unit | PASS |
| 16 | The owl is drawn in front of its own tree | `an_owl_sits_in_front_of_its_own_tree` | unit | PASS |
| 17 | Smaller than a villager, one piece, poses on one foot, told apart by color, seen on grass, puffed in winter | `art::critters` | unit | PASS |
| 18 | Every animal is on the sprite sheet as the game draws it, and keeps the outline rule | `art::atlas`, `art::assets` | unit | PASS |
| 19 | `--hour` only with `--shot` | `hour_flag_is_for_pictures_only` | unit | PASS |

Fifteen deliberate breaks, each run against the critter tests and put back: birds never
take off, birds never come back, homes that follow the view, everyone out at every hour,
all leaving at once at dusk, animals in the fog, owls on stumps, time that wears out
after a month, owls calling all the time, a crowd of fireflies, animals shown when zoomed
far out, a scared bird popping into view, birds that never puff up, birds that keep away
from town, and new lists every frame. Fourteen were caught at once. The last passed,
because the test compared list sizes only; the allocator now counts each thread's
allocations, and the test catches it (as two breaks: a new list of homes, and of what
is shown).

## Run by hand

On scratch copies of the user's save and on a new southern (summer) world: the town at
winter noon (puffed birds about town, one pecking), a summer shore (butterflies, birds,
crabs, dragonflies, fish shadows), a summer night (fireflies), and a winter night (owls
in the trees, eyes glowing). The "hoo" bubble was checked in a throwaway build where
every owl calls, since a real call lasts 3 s a minute.

## Known gaps

- Fish shadows are faint on deep water, on purpose; easy to miss.
- The `--hour` shift is only for pictures. Should an autosave catch it, the next start
  sets the clock right.
- The real desktop (not a window) was not tried.
