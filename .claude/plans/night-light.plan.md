# Light by the hour

The user asked (2026-12-25): "is there any way to improve general lighting?
especially nighttime? like dyanmic lighting that gives a mood and ambiance
instead of boring lighting". "Pictures of light" (2026-12-25) covers the
pictures and this plan. Building it needs its own yes, then its PR, merge, and
game update.

## Today

Night is one dark blue sheet over everything, up to 55% (`NIGHT_ALPHA`), with
orange see-through rings on top for fires, lamps, and homes. Dark and light
places lose their colors alike, dusk and dawn are only a weaker sheet, and lit
windows look like windows by day.

## The look

- **The sky has a color for every hour:** gold before sunset, pink and violet at
  dusk, blue at night, rose at dawn, no tint by day.
- **Light brings colors back.** Each texel is multiplied by the sky's light, which
  gives way to lamplight where there is some. Nothing burns out to white.
- **Windows shine** and light falls from them onto the ground. Every home has
  hours of its own: lights come on one by one at dusk and go out between half
  past nine and one. A hearth leaves one window glowing all night. A cold home
  stays dark.
- **Fires flicker,** and people near one throw long shadows.
- **Water:** the moon glints on it, and lamps by it stand in it as streaks.

Who sleeps in the sim does not decide the windows: people nap around the clock,
and going by that 13 of 15 windows in the user's town stay lit all night.

## How

- `art/light.rs` (written, tested): `Sky::at(minute)`, `Lamp`, and `field`, the
  light on every texel.
- The field goes to a small texture about ten times a second, one texel per art
  pixel close up and coarser further out, and is drawn over the world with a
  blend that multiplies and can brighten a little (twice destination times
  source). Haze and the flames' own shine are added after it.
- It takes the place of the sheet and the rings in `main.rs` and
  `entities::draw_lights`. Fireflies, the northern lights, the owl, and
  fireworks stay as they are, over it. The interface is not touched.
- If the blend does not work on a computer, today's night is drawn.
- Only the app changes: no sim, no save format, no world hash.

## Cost, measured on the user's computer, one core

| Texels | Lamps | Time |
|---|---|---|
| 352 x 208 | 12 | 0.6 ms |
| 480 x 270 | 24 | 1.1 ms |
| 960 x 540 | 60 | 5.1 ms |

Ten times a second, not every frame. The last row is why the field is coarser
when far out.

## Tests

- No jump in color from one minute to the next; no change at all by day.
- Lamps do nothing by day; a shadow falls away from the lamp only.
- Windows by the hour, for homes with and without a hearth, and cold ones.
- The drawn picture against the field, for near, far, and the map; the fallback.
- A frame's time before and after, on the user's town (a copy).

## Risks

- Too dark to read on a dim screen: the night's light is one line in the table.
- Far out, many small lights: only homes and fires count there, as today.

Pictures: `target/pictures/light` (`art/light_sample.rs`).
