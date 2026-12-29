# Plan: stairs worth saving for, as with the bridges

**Source**: the user, 2026-12-28: "Lets do the thing that we did for bridges but now for the stairs to go up and down", and "Make sure they're customizable just like the bridges".
**Status**: T1 (pictures) and the first failing tests. Building T2 to T4 waits for the user's choice from the pictures; T5 needs its own yes.
**Branch**: `stairs`, on `bridges`.

## What is there today (a copy of the user's town, 2026-12-28)

- 145 ramps on the island, all free and by themselves; 20 within 48 tiles of the fire.
- Without any: all 10 buildings can still be used, 6,123 of the 14,261 tiles in reach stay in reach, and 3 of the 134 rocks within 48 tiles. 8 of 14 people were on another level at the time.
- On eight new islands the town would keep 735 to 6,354 tiles, and next to no stone.

- The west river can be walked around: once more of the world is explored, 5,558 tiles across it are reached over the island next door. Nobody can today. Without free ramps that way closes until a flight leads down to the coast.

## The look (user, 2026-12-28)

The first pictures were turned down: "They look too awkward from the side and front, whyre the stairs going that far onto the cliff? and whyre they the entire width of the cliff". So a flight is one tile wide, cuts 2 pixels into the lip and no more, comes out onto the low ground, and drops step by step when seen from the side.

## How it would work

1. No stairs come by themselves on the home island any more, and the free ones go. Other islands keep theirs: nobody lives there to build any.
2. The shop's Town tab gets five:

| Stairs | Price | Climbs |
|---|---|---|
| Log steps | 800 | 1 step |
| Plank stairs | 1,400 | 1 step |
| Stone stairs | 2,200 | 2 steps |
| Brick stairs | 3,000 | 2 steps |
| Garden stairs | 4,500 | 3 steps |

3. The same choices as for the bridges: pick a style, point at a ledge, and they stand at its lip, one tile wide, facing any of the four ways; move them; take them away for all their Sprigs back, so styles can be swapped. Not while somebody would be shut out by it.
4. The site is free and is paid bit by bit. Once paid, it can be climbed. One flight at a time, next to the town's bridge and its other project.
5. A town never lacks what it needs: where the ground on its own level has no stone, rocks come up there, once. A new town whose level is too small keeps the fewest slopes it cannot live without.
6. Whoever is up or down a ledge when the free ones go is brought to the town's level.
7. Raising and lowering ground makes no stairs either, and is refused where it would cut off a person, a building, or a field.

## Steps

| Step | What | Gate |
|---|---|---|
| T1 | Pictures: the five flights, each way they can face, in the user's own town | the user picks |
| T2 | Stairs: tests, then `passage` reads built stairs in place of making its own; `catalog`, `place`, the shop; save v26 | |
| T3 | Towns: tests, then stone on the town's level, new islands, the user's island once | |
| T4 | Proof: many towns, a copy of the user's town, speed, all tests | |
| T5 | Into the user's game, after a backup | the user's yes |

## Risks

| Risk | How bad | What to do |
|---|---|---|
| A town cannot get stone or room | High | Rule 5, and towns compared with and without free ramps |
| Two things to save for at once: a river and a ledge on the same way | Medium | Cheapest flight 800; the first goals must be reachable with one buy |
| Climbing north is hard to see, as the ledge's face is hidden there | Medium | Pictures of all four ways |
| Leveling could stand in for stairs | Low | It takes time, and a ledge stays a ledge |
