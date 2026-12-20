# TDD evidence: the shop and placing things

**Source plan:** `.claude/plans/shop.plan.md`, steps S1 to S3.

## User journeys

1. As a player, I want things to spend Sprigs on, so that earning them matters.
2. As a player, I want to put them where I like, move them, and take them back at no
   loss, so that decorating is never a mistake.
3. As a player, I want the town to keep living and growing around what I place.

## Change

- `data/catalog.ron`, `catalog.rs`: 23 things, their prices, and what is for sale today.
- `place.rs`: `can_place`, `place`, `move_placed`, `take_away`, and undo.
- `art/decor.rs`, `render/decor.rs`: the pictures, how they join, light, and shadow.
- `shop.rs`: the panel, the thing in hand, lines, the tag, and the bubble.
- `main.rs`, `ui.rs`, `story.rs`: keys, clicks, the Shop button, and the card.

## Task report

| Step | Commits | RED | GREEN |
|------|---------|-----|-------|
| S1 look | 4f01104, cf942c5, dfa5731 | 6, then 3 failed | 703 passed |
| S2 rules | 4b41a4c, c416786 | 19 failed | 728 passed |
| S3 screen | fe77817, 5547b1a | 26 failed | 420 app tests passed |
| Live trial: hilltops, blocked starts, ledges, panel over powers | c71f6ae | 4 failed | 421 app, 24 placing |
| Live trial: gaps between path tiles, quick drags | a2fd352 | 2 failed | 423 app |
| Live trial: bubble and tag | bcd875a | 3 failed | 425 app |
| Live trial: small window at 150% scaling | e387c18 | 2 failed | 426 app |
| Live trial: lines between hedges, fence shadows | 1440d08 | 2 failed | 428 app |

The failing tests of the five live trial steps were run and seen to fail, then
committed together with their fix.

| Gate | Command | Result |
|------|---------|--------|
| Workspace | `cargo test --workspace --release --no-fail-fast` | 762 passed, 0 failed |
| Lint | clippy `-D warnings`, `cargo fmt --all --check` | clean |
| Bench | `terrarium --bench 36000` | PASS: mean 765 us, p99 2,432 us, catch-up 7.3 s |

Bench hash 0x76833DE8A11214BB, the same as on main: with nothing placed, village life
does not change. The save format stays v12.

## Test specification

| # | What is guaranteed | Test | Type | Result |
|---|--------------------|------|------|--------|
| 1 | Placing takes exactly the price, or nothing; taking away pays all of it back | `place` | integration | PASS |
| 2 | Place, move, turn, take away, and undo bring back the same world | `place` | integration | PASS |
| 3 | Every wrong spot is refused for its own reason; hilltops are fine | `place` | integration | PASS |
| 4 | Nobody is ever cut off, and the town keeps room to grow | `place` | simulation | PASS |
| 5 | Placed things survive a save and the town goes on the same | `place` | integration | PASS |
| 6 | Specials hold all day; seasonal things only in season, or once bought | `place`, `catalog` | unit | PASS |
| 7 | Paths, fences, and hedges join, without gaps, and break at a ledge | `art::decor`, `render::decor` | unit | PASS |
| 8 | Lines have no gaps, even when drawn between two frames | `shop` | unit | PASS |
| 9 | The panel, tag, bubble, and help line fit six window sizes | `shop` | unit | PASS |
| 10 | Click order; nothing can be clicked on the desktop | `main` | unit | PASS |
| 11 | Going over 1,000 placed things takes a small part of a frame | `render::decor` | speed | PASS |

Eight deliberate breaks were each caught: cut-off check off, town room check off,
buying what is not for sale, paying nothing, covering the treasure, clicks on the
desktop, ignoring the thing in hand, and a quick line that goes on after release.

## Run by hand

In a running game on scratch copies: the card, the three tabs, buying, paths and
fences by dragging, a refused spot, turning, moving, taking away, undo, saving and
opening again, lamps at night, and a 960 by 540 window at 150% display scaling.

## Known gaps

- What is placed was not looked at on the real desktop, only in a window.
- The live trial was on a winter night; day and the other seasons were checked in
  the sample pictures.
- Drawing 1,000 things was timed for the game's own work, not the graphics card's.
- Under 960 by 540 at 150% scaling the bottom bar is cut off, as it was before.
