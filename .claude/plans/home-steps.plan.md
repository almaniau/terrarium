# Plan: homes that grow in steps, worth saving for

**Source**: the user, 2026-12-29: "how does upgrading houses work in animal crossing", and 2026-12-30: "Yes, plan it".
**Status**: H1 is drawn (branch `home-steps`, `TERRARIUM_ART=steps`), and waits for the user's pick. No rule is built.
**Seen in the pictures**: homes wall to wall cover each other's sides, and a home three tiles behind a tall one loses its door. With two free tiles between homes, all of each shows.
**Size**: medium without interiors, large with them.

## What is there today (a copy of the user's town, 2026-12-30)

- 7 homes, 14 people, 16 beds, room for 18 people. One home is Bigger, four have a hearth, none has a garden or paint.
- A home can get: Bigger 180 (4 beds, not 2), hearth 90, garden 60, paint 20. All at once, in any order: a home is finished after a day's earnings, and then there is nothing left to do.
- The town earned 494 Sprigs on that day; around 200 a day was counted two days before. 255 are held.
- Three homes stand wall to wall. There is no room to make them wider.

## How Animal Crossing does it, and what fits here

| There | Here |
|---|---|
| One step at a time, each dearer than the last | The same |
| You see it change from tent to house, overnight | Scaffolding for a day, and people go on living there |
| A loan: the house first, paid back without a deadline | Paid bit by bit first, then built, as with bridges and stairs |
| More choice outside with each step | The same: walls, then roof and door shapes |
| Your own house, with rooms to furnish | The homes are the villagers'. Rooms are left for later |

## The steps

| Step | Sprigs | What changes | What it opens |
|---|---|---|---|
| Cottage | as today | 2 beds | roof and door colors, as today |
| House | 180, as today | 4 beds, a room under the roof | |
| Two floors | 1,200 (3 to 6 days) | a full upper floor with its own windows, a porch | walls: timber, brick, stone, or painted |
| Manor | 3,000 (6 to 15 days) | a balcony, a bay window, a grand chimney | roof and door shapes |

1. Every home on its own, in this order. Hearth, garden, and paint stay as they are, at any step and any time.
2. All seven homes to the top cost about 30,000 Sprigs: two to five months. Nobody has to.
3. No more beds after House: the town holds 24 people at most, and homes are not the limit. Who lives in a better home is in better spirits and wishes for less.
4. Nothing is taken away: a Bigger home becomes a House, for nothing.
5. The home shows the next step before it is paid for, as today: the mouse on the button turns it into it.
6. A step can be taken back for all its Sprigs until its building starts. Walls and shapes can be swapped at any time.
7. No materials, and no upkeep.

## Stages

| Stage | What | Gate |
|---|---|---|
| H1 | Pictures: the four steps, the walls, and the shapes, in the user's own town, by day, by night, and in snow | the user picks |
| H2 | Rules: tests, then steps in place of `big`, paying bit by bit, a day of building, spirits, save v27 | |
| H3 | Clicking and looks: the button for the next step, scaffolding, light from the upper windows, smoke from the new chimneys | |
| H4 | Proof: hundreds of towns over winters, a copy of the user's town, speed | |
| H5 | Into the user's game, after a backup | the user's yes |
| Later | A look inside: a small room that fills with the presents you gave | its own yes |

## Patterns to follow

| What | Where |
|---|---|
| Upgrades and undoing them | `homes.rs` `Upgrade`, `improve`, `unimprove` |
| What the player made of a home | `build.rs` `Lot` |
| Paid bit by bit | `place.rs` `pay_towards` |
| How a home is painted | `art/homes.rs` `Home`, `bake` |
| The buttons beside a home | `tend.rs` `Button`, `Yard` |
| Old saves | `save.rs`, a new version and a migration |

## Risks

| Risk | How bad | What to do |
|---|---|---|
| Tall homes hide homes and people behind them: some rows in the user's town are three tiles apart | High | The ground a home stands on stays 2 by 2, the height gets a limit, and H1 shows it in the real town. Moving homes is free |
| Homes that stand wall to wall look crowded with porches and balconies | Medium | They stay within today's width; H1 shows the three in a row |
| Many looks: 4 steps, 4 walls, 3 shapes, 5 colors, 12 times of the year | Medium | Painted from parts, and only those in the town |
| Prices feel like a chore | Medium | One table in `buildings.ron`, easy to change |
| Better spirits change how the town does | Medium | H4 compares towns with and without |
| Saves do not open in older versions | Certain | Backup |

## Left out

- Homes on more ground: three of the seven have no room, and every rule about sites and ways would change.
- A loan. It can take the place of paying first if the user would like that better.
- A home for the player: nobody in the town is the player.
