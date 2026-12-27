# Families go on while you are away

Towns lost people on days the game was closed, 2026-12-27. The save stays v24.

| Cause | Now |
|---|---|
| Homes were handed out only by the camp's planning, which quiet days never run. Grown children had no home, and couples without one have no children | `camp::house` runs every life day of a quiet day as well |
| Single people spent every quiet day with the same best friend, often somebody married | They look for another single adult who could be a partner (`life::single_company`) |
| Friends who had left kept their places among the four a villager knows | Forgotten on the next life day |
| Brothers and sisters, or parent and child, could become partners | Never. Couples there already are stay |

- RED: 4 of 5 new tests fail. GREEN: 580 sim and 671 app tests, clippy and fmt clean.
- On the game's own clock (`target/tools/examples/zz_people.rs`), 8 futures each, 6 for the third line, main and then this:
  - the user's town (14 people), 30 closed days: 8.4 and 10.2 people; 60 closed days: 4.1 and 17.1
  - the same town, one day in seven played, 8 weeks: 18.0 and 17.7
  - new towns, one day in seven played, 8 weeks: 14.6 and 14.9
  - couples in close family over all of these: 47 and 0
- The dip at 30 days is the town's ages: few between its small children and those of 38 and up.
- Tried and dropped: at most 15 years between partners. In play it cost a town of 15.3 people 1.7 of them.
- Do not run a real save on the fast clock to look at ages: it counts them three times as fast.
