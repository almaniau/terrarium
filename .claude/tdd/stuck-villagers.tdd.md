# Nobody starves beside a full store

Found while measuring needs (`sprigs-needs.tdd.md`): now and then somebody left town for want of food with plenty in the store.

## Journey

My town has food. Nobody in it goes hungry for long, wherever they were born and whatever was built or grew around them.

## Causes

People walk north, east, south, and west, and not through houses, bushes, or up ledges.

1. **Shut in a house.** A child is born on its home's own corner tile, and a house can go up around somebody. Two sides are walls. With a bush, a ledge, or another house on the other two there was no way out.
2. **Shut in on open ground**, by bushes, walls, and ledges together. Only trees were cleared.
3. **A home or a store nobody can get to.** Somebody tired set out for bed, found no way, and set out again, and never slept or ate. The same with the nearest store.
4. **Starving and exhausted at night.** They went to bed, hunger woke them at once, and they went to bed again.

## What changed

- With no way at all to the fire they come out on the nearest open tile that has one, at most 2 tiles off: through the house, through a bush, or over a ledge, never across water. As before, trees are cleared first.
- With no way home found that day they sleep where they are. With no way to the nearest store they use the fire.
- Too hungry to sleep, they eat first.

## RED and GREEN

| Part | RED | GREEN |
|---|---|---|
| Out of a house | 529d78b: "still in the house"; three towns | 335b98b: 487 sim tests |
| Out of bushes, walls, and ledges | b4b0049: "still among the bushes"; four more towns | 45bebc6: 488 |
| No way home, no way to the store, eat before bed | a2920c4: "slept false, ate false", "they stand by the water"; one more town | 6e999f1: 490 |

At the end: 490 sim and 605 app tests passed, clippy and fmt clean.

## What is guaranteed

| # | Guarantee | Test |
|---|---|---|
| 1 | Out of a house on another side, 2 tiles at most at once | sim `ai.rs`: `whoever_is_boxed_in_a_house_comes_out_on_its_other_side` |
| 2 | Out of a ring of bushes, which stay | `whoever_the_bushes_closed_around_pushes_through` |
| 3 | Never across water | `nobody_comes_out_of_a_house_across_water` |
| 4 | With no way home they sleep and eat | `whoever_cannot_get_home_sleeps_where_they_are_and_eats` |
| 5 | With no way to the store they eat at the fire | `whoever_cannot_get_to_the_store_eats_at_the_fire` |
| 6 | Eight real towns in which it happened: nobody is hungry for half a day beside a full store | sim `tests/villagers.rs`: `nobody_goes_hungry_for_long_beside_a_full_store` |

## Measured

The same 300 towns begun all year, 20 short days, main (4e7fff9) against this. A full store holds 2 food or more for everybody.

| | Before | After |
|---|---|---|
| Hungry for half a day or more beside a full store | 36 people | 0 |
| Days starved beside a full store, all together | 129 | 0 |
| Left town for want of food | 56, in 30 towns | 29, in 8 towns |
| People at the end, a town | 10.23 | 10.36 |

- The 29 who still leave had nothing in the store, nearly all in towns begun in winter or early spring. That is another matter and not changed here.
- 239 of the 300 towns came out exactly as before.
- A copy of the user's save, 60 short days in each season: nobody hungry, nobody left, all 10 buildings kept.
- Bench, 36,000 ticks: passes. The world hash is new (0xB530E9BF65019C1D), as people act differently.
- The save format is the same.

Not tested: how the step out of a house looks in the running game.
