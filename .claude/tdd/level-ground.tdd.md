# Leveling ground (L3)

Plan: `shape-level.plan.md`; pictures approved with "Build it", 2026-12-26.

| Step | Commit | What it showed |
|---|---|---|
| RED, sim | 4af42be | does not compile: there is no leveling |
| GREEN, sim | 0fc928e | 575 sim tests, 0 failed |
| RED, app | 54dc5a1 | does not compile: no Level on the shelf |
| GREEN, app | afd8ba3 | 663 app tests, 0 failed; clippy and fmt clean |

- **200 towns**, 22,051 tiles asked for in nine days: 20,787 done, 1,052 still marked at the end, 212 given up. Every save opened the same.
- **Copy of the user's town**, six ways: 749 of 760 done, nobody shut in. The step between the two ponds came down and one pond went over it.
- **Two of the 200 had something cut off at the end of a day**, both by a wild tree growing in the last gap beside a building, which `cuts_after` does not see as in the way. Town 3618 has it with nothing leveled as well. In town 2020 it was half the town, for 324 ticks, until the town cut a way (`trees_in_the_way`). The same 200 without leveling had none at the end of a day. Not changed here.
- **Speed:** the bench ends in the same world as before (0x28F218B8D0D1B4D8 at 500 villagers). It misses its target there before and after. A piece that is done takes up to about 64 ms, once.
- **Saves:** v24. v23 opens (fixture), v24 does not open in older versions.
- Not seen in the live window.
