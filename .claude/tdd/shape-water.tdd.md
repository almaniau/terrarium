# Ponds and channels: evidence

Plan: `.claude/plans/shape-water.plan.md`. Look and building approved by the user on
2026-12-26 ("Yes build ponds and channels").

## RED

- 370db40: the sim's tests do not compile, as nothing can be dug.
- 9deb908: the game's tests do not compile: no Dig or Fill in on the shelf, no spade, no
  pegs, no heaps.

## GREEN

- 643 app and 547 sim tests, clippy, and fmt.
- Six new towns and a copy of the user's, 12 days each with nothing dug: the sim and world
  hashes are the same as with the code of main (a4ec45a), `target/tools/examples/zz_hash.rs`.
- The bench's world hash is now 0x8E9A94488F087F64. The bench used to raise and lower land,
  which is gone, and asks for digging instead.
- Saves: v23. A v22 save opens with nothing dug (fixture `v22_seed42.sav`).

## Found by the proof, and fixed with a test first

| Found | Now |
|---|---|
| A new town built its next house right beside a marked pond, and the marks were lost | The town builds elsewhere |
| Filling in part of a channel left the rest too short to have a bridge, with somebody behind it | Such a fill is refused |
| Several pits filled in the same tick, a hitch of 189 ms | One at a time |

## Many towns

`target/tools/examples/zz_ponds.rs`: 250 new towns, 10 days each, lines, blocks, and holes
dug all over the town every day and some filled in again. 24,370 tiles of water, 321
bridges. Four looks a day: nobody and no building was ever cut off by water.

Five homes had every free side closed by wild trees or market stalls for a while. The same
happens with nothing dug (2 of 260 towns), so it is not from this step.

## Speed, in a copy of the user's town

| What | Time |
|---|---|
| Asking about one tile | 0.7 ms, 9 ms at worst |
| Water coming into a pond, or a tile filled in | 67 ms at worst, once each |

## Pictures

`target/tools/water.sh`, from the copy of the town, with the game's own shelf, marks,
villagers, and light. Not tried in a live window.
