# Plan: Villagers that face the way they go, and a reworked UI

**Source**: user request, 2026-12-20: "Make another plan for reworking the UI and making
directional art for villagers". Answers the same day: look and layout, 4 ways, villagers
first.
**Replaces**: the UI steps U1 to U3 of `ui-and-environment.plan.md` (2026-12-11), which
were never built. Their good parts are folded in below. One change from that plan: it
kept the current font; this one replaces it.
**Complexity**: Large (2 tracks, 5 steps; 2 or 3 PRs).
**Status**: approved 2026-12-20 ("Approve the plan"). V1 started the same day on branch
`facing`. Each look and each merge needs its own yes.
**Place in the roadmap**: now, ahead of L1 (field notes) and W3 (water).

## Summary

1. **Villagers face the way they go**: front, back, and side (mirrored for left and
   right), with walking frames for each, for all 6 looks, elders, and children.
2. **A reworked UI**: every bar and panel restyled to match the pixel art (paper and
   wood frames, a new rounder font, icons), and a tidier layout with less on screen at
   once.

## Premises checked (in the code, 2026-12-20)

- Villagers are 14 x 19 grids in `data/art/looks.ron`: 6 looks (a hair or hat `top`, a
  face kind, colors), a shared `body` and 3 `legs` frames, and color variants. They
  always face front; walking only changes the legs (`render/folk.rs`).
- Tools and emote bubbles sit at fixed offsets for the front view (`art/props.rs`,
  `data/art/props.ron`).
- The sim keeps each villager's position at the start of the last tick (`prev_fp`), so
  the way they are going can be worked out when drawing. No save change is needed.
- The UI is `ui.rs` (top bar, speed buttons, 5 power cards, inspect panel, chronicle, 5
  kinds of centered panel) and `shop.rs` (shop pages, placing, the pay panel, tags,
  help). Text is a built-in 5 x 7 dot-matrix font (`font.rs`), every letter the same
  width. Panels are dark see-through rectangles. On the desktop wallpaper the HUD is
  hidden.

## Decisions (approval covers these unless you change them)

- **4 ways.** The side view is drawn once, facing right, and mirrored for left, the same
  as the critters. The light-from-top-left rule bends for mirrored side views.
- **Which way they face.** Walking: the way they move. Villagers walk only in the 4 ways
  they are drawn (changed 2026-12-21, after the first try kept diagonal walks and turned
  early at corners), in long straight runs, and turn at the corner.
  Working: toward the job. Talking: toward each other. Idle: front. Asleep: as today.
- **Nothing saved.** Facing is worked out each frame. The bench hash and the save (v12)
  stay the same.
- **Original UI art and font**, drawn in code like everything else. No third-party font
  or icon set.
- **Same keys.** Every keyboard shortcut stays as it is.
- **The wallpaper keeps the HUD hidden**, as today. The rework is for play mode.
- **Originality guard:** no phone-style app menu and no leaf motifs. Panels are our own
  paper-and-wood look.

## Steps

### V1. Villager look in 4 ways (your approval before V2)

- Back and side views of each of the 6 hair or hat tops, each face kind (a side
  profile; the back shows hair), the body, and 3 walk frames per view. Elder hair and
  the cane, children, and every color variant come from the same grids.
- Tools for chopping, mining, carrying, and so on, placed for each view.
- **Visual gate:** a looping GIF of every look walking in 4 directions, a sheet of every
  frame, and a picture of a few villagers in the town. Changes come before V2.
- Tests: style rules (outline, no black, one piece), the same height and foot in every
  view, every frame a different picture, and every part on the sprite sheet.

### V2. In the game

- Facing from movement, work, and talk, as above. Props and bubbles follow the view.
- The sprite sheet holds 3 views of everything. If it outgrows 1024 x 1024, it grows,
  with a test on its size.
- Tests: facing for each direction, no flicker over 600 frames of a diagonal walk,
  facing the job and each other, drawing only (hash unchanged).
- Live trial on a copy of your save, deliberate breaks, docs, then **PR 1** and your
  merge yes.

### U1. UI look (your approval before U2)

- **A UI kit:**
  - Frames that stretch to any size without blurring and never stretch their corners:
    paper for panels, wood for bars and buttons, a darker one for night.
  - Button states: normal, hover, pressed, and off. Powers you can't afford look faded,
    not gray.
  - Icons of 12 to 16 px: Sprig, population, shop, mail, ledger, pause and the 3
    speeds, the 5 powers, close, and arrows.
- **A new font:** a softer pixel font with lowercase letters and different letter
  widths, plus a bigger one for titles. Every printable character.
- **A layout map:**
  - The town name, Sprigs, and population on one sign at the top left.
  - Round icon buttons at the top right (shop, mail with a count up to "9+", ledger).
  - The speed control as one small clock.
  - Powers on a tool belt at the bottom that folds away (keys 4 to 8 still work).
  - The inspect panel docked at the side with the villager's portrait (their new front
    view, blinking), hearts as icons, and needs as small painted bars.
  - The chronicle as a journal page, letters on paper with a stamp, the daily card and
    other centered panels as postcards.
  - Notices as small notes that slide in, not a wide banner.
- **Visual gate:** mockups of the HUD, the inspect panel, a letter, and the shop, at
  1280 x 720 and two larger window sizes, day and night.

### U2. The kit and font in the game (layout unchanged)

- Every bar, panel, button, and text in the new look, in their current places.
- Tests: every glyph drawn, text widths measured so nothing overflows, frames crisp at
  every UI scale, text on paper at a contrast of 4.5:1 or more.

### U3. The new layout and a little motion

- Everything moves to the layout map. The tool belt, the clock, and the notes are new.
- Panels pop in and settle, buttons dip when pressed, and the mail icon wiggles once
  when a letter comes. All motion stops once it settles, so an idle screen costs no CPU.
- Tests: six window sizes with nothing overlapping or off screen, every button clickable
  where it is drawn, the inspect panel never covering who it shows, every shortcut
  unchanged, motion that ends.
- Live trial on a copy of your save, deliberate breaks, docs, then **PR 2** and your
  merge yes. U2 and U3 can be one PR or two, whichever is easier to review.

## Patterns to mirror

| What | Where |
|---|---|
| Hand-placed grids and their style tests | `data/art/looks.ron`, `art/book.rs`, `art/assets.rs::style_problems` |
| Baked sprite sheet | `render/folk.rs`, `art/sheet.rs` |
| Mirrored sprites | `render/critters.rs` (`flip_x`) |
| Pure layout math, tested without a window | `ui.rs::Layout`, `shop.rs` tests at six window sizes |
| Visual gates and pictures | `--art-shot` scenes, `--shot`, `--hour` |
| Tests and evidence | RED commit, GREEN commit, `.claude/tdd/*.tdd.md` |

## Risks

| Risk | Likelihood | Mitigation |
|---|---|---|
| Side and back views read poorly at 14 px wide | Medium | The V1 gate is a GIF at game size, before any game code |
| Facing flickers on diagonal paths | Medium | A margin before switching, with a 600-frame test |
| A font with varied letter widths breaks fixed-width layouts | High | U2 measures every string; layout tests at six sizes |
| The UI rework breaks click targets | Medium | Hit areas come from the same rects that are drawn, and are tested |
| The UI rework is large for usage | Medium | Two gates and two PRs; pause at 80 to 85% weekly usage, as you asked |
| Tools look wrong in the back view | Low | Hidden behind the body where that reads better |

## Left out, for later

- 8 directions, and turning animations.
- Hand-drawing the villagers in Aseprite. The grids stay the source; an import can come
  later, like the hut and pine.
- Controller support and changing keys.

## Acceptance

- [ ] V1 and U1 approved by picture before their code.
- [ ] Villagers face 4 ways everywhere they are drawn; nothing in the save or sim
      changes.
- [ ] Every panel in the new look and layout; every shortcut unchanged.
- [ ] Workspace tests, clippy, fmt, and the bench pass, with the hash unchanged.
- [ ] Each PR merged only on your yes.
