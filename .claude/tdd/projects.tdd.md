# TDD evidence: town projects

**Source plan:** `.claude/plans/shop.plan.md`, step S4.

## User journeys

1. As a player, I want something big to save for, so that Sprigs keep their worth.
2. As a player, I want to pay a little whenever I like, and to see it rise.
3. As a player, I want to lose nothing if I change my mind.

## Change

- `data/catalog.ron`, `catalog.rs`: the four projects, whose turn it is, what is missing.
- `place.rs`: free sites, `pay_towards`, and undo around both.
- `art/decor.rs`, `render/decor.rs`: turning sails, running water, the clock, the stages.
- `shop.rs`, `main.rs`: the Town page, the pay panel, the finish, the way to the site.

## Task report

| Step | Commits | RED | GREEN |
|------|---------|-----|-------|
| Look | 1de1f08, 9d5f311 | 4 failed | 431 app tests passed |
| Paying | af631ce, 3cec1a1 | 7 failed | 341 core tests passed |
| Screen | 691f0f9, ccbf970 | did not compile: nothing existed yet | 440 app |
| Live trial: panel over the building, way to the site, page text | 81c9441, afb8505 | did not compile: nothing existed yet | 443 app |
| Live trial: panel moved while the building grew | 477ae1f, 787251b | 1 failed | 445 app |

| Gate | Command | Result |
|------|---------|--------|
| Workspace | `cargo test --workspace --release --no-fail-fast` | 786 passed, 0 failed |
| Lint | clippy `-D warnings`, `cargo fmt --all --check` | clean |
| Bench | `terrarium --bench 36000` | PASS: mean 788 us, p99 2,567 us, catch-up 7.3 s |

Bench hash 0x76833DE8A11214BB, the same as on main: with nothing placed, village life
does not change. The save format stays v12.

## Test specification

| # | What is guaranteed | Test | Type | Result |
|---|--------------------|------|------|--------|
| 1 | A site is free; any amount up to what is missing can be paid, never more | `place` | integration | PASS |
| 2 | Paying without enough, or for nothing, takes nothing | `place` | integration | PASS |
| 3 | One at a time and in order, also after one is taken away | `place` | integration | PASS |
| 4 | Taking away pays back all that went in, finished or not | `place` | integration | PASS |
| 5 | Undo never takes what was paid into, and never makes a second one | `place` | integration | PASS |
| 6 | A half-paid project survives a save | `place` | integration | PASS |
| 7 | The picture follows what is paid | `render::decor` | unit | PASS |
| 8 | Only sails and water move; the clock follows the day | `art::decor`, `render::decor` | unit | PASS |
| 9 | Every stage, beat, and clock face fits on the sheet in every season | `render::decor` | unit | PASS |
| 10 | The pay panel fits six window sizes and hides nothing of its building | `shop` | unit | PASS |
| 11 | Pay 50 stays under the mouse until the project is done | `shop`, `render::decor` | unit | PASS |

Nine of ten deliberate breaks were caught by the tests: paying too much, several at
once, any order, a site at full price, undo taking away what was paid into, undo making
a second one, a half-built one looking whole, the panel moving, and no finish message.
The tenth, sails that are never turned, passes the tests; clippy stops it.

## Run by hand

In a running game on scratch copies of a real save: the Town page, a later project
refused, marking out a site, paying in steps, both finish messages, saving and opening
again, the way back to a site out of view, taking away, undo, and all four at night.

## Known gaps

- The live trial was on a winter night, in a window. Day and summer were checked in the
  sample pictures; the real desktop was not.
- Raising a project's price in the catalog would put finished ones back under way.
