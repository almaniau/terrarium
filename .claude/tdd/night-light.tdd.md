# Light by the hour: evidence

Plan: `.claude/plans/night-light.plan.md`. Look and building approved by the user on
2026-12-25 ("Yes, build it").

## RED, 9641c68

9 of 13 light tests fail against empty functions: windows by the hour, glass in every
look of a home, a real town's windows, what throws light, the cells of a view, what hides
a window, light in coarse cells, light in water, and light as texels.

## GREEN

- 642 app and 540 sim tests, clippy, and fmt.
- The sim, the data, and the save format (v22) are untouched; the bench's world hash is
  0x83E3F6E51CB66A2F, as on main.

## The pictures and the game share their code

`art/light_sample.rs` draws with the game's own windows, lamps, water, and shine
(`render/light.rs`, `art/light.rs`). What is left to the graphics card was checked with
`target/tools/gl_light.py`: it runs the two shaders and blends of `render/light.rs`
off-screen, in a context whose window is never shown, over random colors.

| Pass | Worst difference from the calculation, of 255 |
|---|---|
| Light times the picture | 0.50, the frame stays solid |
| Shine on top | 0.55 |

## Cost, one core, ten times a second

| A full screen of 1920 x 1080 | Cells | Lamps | Time |
|---|---|---|---|
| Closest zoom | 640 x 360 | 8 | 2.8 ms |
| The usual zoom | 384 x 216 | 24 | 0.9 ms |
| The far map | 640 x 360 | 60 | 2.2 ms |

## A longer, softer fade

Asked for by the user after the first build: "Give it a little more realism, it should fade
out in a larger area and not adruptly stop". Two tests failed first
(`light_fades_a_long_way_and_has_no_edge`, `shadows_have_soft_sides`), then:

- Light drops quickly near its flame and trails off from there, about twice as far as
  before, down to nothing before it ends.
- Shadows have soft sides, and fade out as they run on. The shine around flames has no rim.
- Streaks in water are as long as they were. The test of them uses a lamp with the longer
  reach that lamps now have.

## Changed on the way

- Windows go by the hour, not by who sleeps: people nap around the clock, and 13 of 15
  windows in a real town stayed lit all night.
- A hearth is seen through the windows by day as before; in the dark its unlit windows
  are dark.
- A lit window that somebody stands before is not drawn over them: it then only gets the
  light around it.
- If the shaders do not work on a computer, the plain night is drawn as before.

## Not checked

The game in a live window, and the time of a whole frame there.
