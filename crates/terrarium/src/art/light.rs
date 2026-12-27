//! Light by the hour. Every texel takes the color of the sky at that time
//! plus whatever lamplight reaches it, so a lit place shows its own colors
//! again instead of lying under one dark sheet.

use super::canvas::Canvas;

/// Light on something: 1 leaves its color as it is.
pub type Lit = [f32; 3];

/// The sky at one time of day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    /// What everything is multiplied by.
    pub light: Lit,
    /// Haze over everything, added.
    pub haze: Lit,
}

/// The sky by the minute of the day; between two it blends.
const HOURS: [(u32, Sky); 13] = [
    (0, NIGHT),
    (270, NIGHT),
    (330, sky([0.44, 0.44, 0.72], [0.03, 0.02, 0.06])),
    (380, sky([0.86, 0.76, 0.82], [0.07, 0.03, 0.05])),
    (440, sky([1.02, 0.90, 0.84], [0.04, 0.02, 0.01])),
    (540, DAY),
    (960, DAY),
    (1060, sky([1.06, 0.93, 0.76], [0.03, 0.01, 0.0])),
    (1110, sky([1.02, 0.80, 0.66], [0.07, 0.02, 0.02])),
    (1150, sky([0.72, 0.64, 0.80], [0.06, 0.01, 0.06])),
    (1190, sky([0.44, 0.48, 0.76], [0.03, 0.02, 0.07])),
    (1260, NIGHT),
    (1440, NIGHT),
];

pub const DAY: Sky = sky([1.0, 1.0, 1.0], [0.0, 0.0, 0.0]);
const NIGHT: Sky = sky([0.24, 0.32, 0.56], [0.01, 0.015, 0.045]);

const fn sky(light: Lit, haze: Lit) -> Sky {
    Sky { light, haze }
}

fn mix(a: Lit, b: Lit, k: f32) -> Lit {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k)
}

impl Sky {
    pub fn at(minute: u32) -> Sky {
        let m = minute % 1440;
        let i = HOURS.iter().rposition(|h| h.0 <= m).unwrap_or(0);
        let ((from, a), (to, b)) = (HOURS[i], HOURS[(i + 1).min(HOURS.len() - 1)]);
        let k = (m - from) as f32 / to.saturating_sub(from).max(1) as f32;
        Sky {
            light: mix(a.light, b.light, k),
            haze: mix(a.haze, b.haze, k),
        }
    }

    /// How much lamps count: nothing by day, everything at night.
    pub fn dark(&self) -> f32 {
        let bright = self.light.iter().sum::<f32>() / 3.0;
        ((0.92 - bright) / 0.40).clamp(0.0, 1.0)
    }
}

/// A light: where it stands on the ground, in texels, how far it reaches,
/// how strong it is, and its color from the middle to the edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub at: (f32, f32),
    pub reach: f32,
    pub power: f32,
    pub tint: [Lit; 2],
}

pub const FIRE: [Lit; 2] = [[1.12, 0.80, 0.46], [0.86, 0.42, 0.26]];
pub const LAMP: [Lit; 2] = [[1.10, 0.88, 0.56], [0.78, 0.54, 0.36]];
pub const WINDOW: [Lit; 2] = [[1.06, 0.80, 0.48], [0.76, 0.48, 0.32]];

/// Seen from above at a slant, a round pool of light is wider than tall.
const SQUASH: f32 = 1.35;
/// How quickly light gives way close to its flame: the more, the longer it
/// trails off after that.
const FALL: f32 = 14.0;

/// How strong a light is at `d` of the way to where it ends, squared: as
/// real light it drops at once near the flame and then trails off, and it
/// is down to nothing before it ends.
fn fade(d: f32) -> f32 {
    let left = 1.0 - d;
    left * left / (1.0 + FALL * d)
}

/// From 0 at `from` to 1 at `to`, easing in and out.
fn ease(from: f32, to: f32, v: f32) -> f32 {
    let k = ((v - from) / (to - from)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

impl Lamp {
    /// How strongly it falls on texel (x, y), and in what color.
    fn on(&self, x: i32, y: i32) -> Option<(f32, Lit)> {
        let (dx, dy) = (x as f32 - self.at.0, (y as f32 - self.at.1) * SQUASH);
        let d = (dx * dx + dy * dy) / (self.reach * self.reach);
        if d >= 1.0 {
            return None;
        }
        let f = fade(d);
        Some((f * self.power, mix(self.tint[1], self.tint[0], f.sqrt())))
    }
}

/// Somebody or something that stands in the light: its foot, and half its
/// width.
pub type Post = ((f32, f32), f32);

/// How much of `lamp` gets past `post` to (x, y).
fn past(lamp: &Lamp, ((px, py), half): Post, x: i32, y: i32) -> f32 {
    let (vx, vy) = (px - lamp.at.0, (py - lamp.at.1) * SQUASH);
    let (qx, qy) = (x as f32 - lamp.at.0, (y as f32 - lamp.at.1) * SQUASH);
    let far = (vx * vx + vy * vy).sqrt();
    if far < half || far > lamp.reach {
        return 1.0;
    }
    let along = (qx * vx + qy * vy) / far;
    if along < far {
        return 1.0;
    }
    let side = (qx * vy - qy * vx).abs() / far;
    // The shadow widens and fades as it runs on, and its sides are soft.
    let wide = half * along / far;
    let within = 1.0 - ease(0.0, 2.0 * wide, side);
    let left = 1.0 - ease(0.0, 4.0 * far.min(24.0), along - far);
    // It starts under their feet, not at a line across them.
    1.0 - 0.62 * within * left * ease(0.0, half, along - far)
}

/// How bright the shine of a flame is `d` of the way out from it.
pub fn spot(d: f32) -> f32 {
    let left = (1.0 - d).max(0.0);
    left * left
}

/// Which texels of the world to light: from (x, y), `w` x `h` cells of
/// `step` texels each way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub step: i32,
}

/// The light on every texel of `w` x `h`: the sky's, giving way to the
/// lamps' the more of theirs there is, so that a lit place turns warm and
/// never white.
pub fn field(a: Area, sky: &Sky, lamps: &[Lamp], posts: &[Post]) -> Vec<Lit> {
    let (w, h) = (a.w, a.h);
    let dark = sky.dark();
    if dark <= 0.0 || lamps.is_empty() {
        return vec![sky.light; (w * h) as usize];
    }
    // How much light there is, and its color times that.
    let mut all = vec![(0.0f32, [0.0f32; 3]); (w * h) as usize];
    // A cell shows what its middle gets.
    let mid = |c: i32, from: i32| from + c * a.step + a.step / 2;
    let cell = |v: f32, from: i32| ((v - from as f32) / a.step as f32).floor() as i32;
    for l in lamps {
        let tall = l.reach / SQUASH;
        let (x0, x1) = (cell(l.at.0 - l.reach, a.x), cell(l.at.0 + l.reach, a.x) + 1);
        let (y0, y1) = (cell(l.at.1 - tall, a.y), cell(l.at.1 + tall, a.y) + 1);
        let near = |p: &&Post| {
            let (dx, dy) = (p.0.0 - l.at.0, (p.0.1 - l.at.1) * SQUASH);
            dx * dx + dy * dy < l.reach * l.reach
        };
        let near: Vec<Post> = posts.iter().filter(near).copied().collect();
        for cy in y0.max(0)..y1.min(h) {
            for cx in x0.max(0)..x1.min(w) {
                let (x, y) = (mid(cx, a.x), mid(cy, a.y));
                let Some((f, c)) = l.on(x, y) else { continue };
                let f = f * dark * near.iter().map(|&p| past(l, p, x, y)).product::<f32>();
                let to = &mut all[(cy * w + cx) as usize];
                to.0 += f;
                for k in 0..3 {
                    to.1[k] += c[k] * f;
                }
            }
        }
    }
    let over = |(sum, c): (f32, Lit)| {
        if sum <= 0.0 {
            return sky.light;
        }
        mix(sky.light, c.map(|v| v / sum), 1.0 - (-1.7 * sum).exp())
    };
    all.into_iter().map(over).collect()
}

/// A number from 0 to 255 that is always the same for the same place.
fn chance(x: i32, y: i32) -> i32 {
    let n = (x.wrapping_mul(374_761_393)).wrapping_add(y.wrapping_mul(668_265_263));
    ((n ^ (n >> 13)).wrapping_mul(1_274_126_177) >> 8) & 0xff
}

/// What the moon and a lamp add to the water they show in.
const MOON: Lit = [0.55, 0.62, 0.60];
const IN_WATER: f32 = 0.7;

/// Units of the screen to a tile below which the glow on the water starts to
/// go, and where the last of it is gone: from there on a map is drawn.
const GLOWS: (f32, f32) = (4.0, 8.0);

/// How large, in texels, the glints and ripples are in cells of `step` at
/// `scale`, and how strong each size is. Zooming out, one size gives way to
/// the next, so that they look alike from anywhere and nothing jumps when
/// the cells change.
fn ripples(step: i32, scale: f32) -> [(i32, f32); 2] {
    let all = ease(GLOWS.0, GLOWS.1, scale);
    // 0 where these cells give way to finer ones, 1 to coarser ones.
    let k = ease(0.0, 1.0, (96.0 / (scale * step as f32)).log2());
    [(step, (1.0 - k) * all), (2 * step, k * all)]
}

/// What water does with light: lamps by it stand in it as broken streaks,
/// and the moon glints on it here and there, elsewhere the next second.
/// `scale` is how many units of the screen a tile takes.
pub fn water(
    f: &mut [Lit],
    a: Area,
    sky: &Sky,
    lamps: &[Lamp],
    wet: impl Fn(i32, i32) -> bool,
    t: f64,
    scale: f32,
) {
    let dark = sky.dark();
    if dark <= 0.0 {
        return;
    }
    let mut add = |x: i32, y: i32, c: Lit, k: f32| {
        let (cx, cy) = ((x - a.x).div_euclid(a.step), (y - a.y).div_euclid(a.step));
        if (0..a.w).contains(&cx) && (0..a.h).contains(&cy) && wet(x, y) {
            let to = &mut f[(cy * a.w + cx) as usize];
            for (v, c) in to.iter_mut().zip(c) {
                *v += c * k;
            }
        }
    };
    let cells = |from: i32, n: i32| (from..from + n).step_by(a.step as usize);
    for (size, strong) in ripples(a.step, scale) {
        if strong <= 0.0 {
            continue;
        }
        // A glint is three times as wide as it is high.
        let wide = 3 * size;
        let (x1, y1) = (a.x + a.w * a.step, a.y + a.h * a.step);
        for gy in a.y.div_euclid(size)..=y1.div_euclid(size) {
            for gx in a.x.div_euclid(wide)..=x1.div_euclid(wide) {
                if chance(gx, gy) >= 9 {
                    continue;
                }
                let beat = t * 0.7 + f64::from(chance(gy, gx)) / 85.0;
                if beat.rem_euclid(3.0) < 1.0 {
                    for y in cells(gy * size, size) {
                        cells(gx * wide, wide).for_each(|x| add(x, y, MOON, dark * strong));
                    }
                }
            }
        }
        for l in lamps {
            let long = l.reach * 0.7;
            let (x, top) = (l.at.0 as i32, l.at.1 as i32);
            let end = top + long as i32;
            for row in top.div_euclid(size)..=end.div_euclid(size) {
                // Ripples: some rows are missing, the others a little aside.
                if chance(0, row + (t * 1.5) as i32) <= 90 {
                    continue;
                }
                let west = x + (row * 5).rem_euclid(7) / 2 - 4;
                for y in cells(row * size, size) {
                    let down = (y + a.step / 2 - top) as f32 / long;
                    if !(0.0..1.0).contains(&down) {
                        continue;
                    }
                    let k = (1.0 - down) * l.power * dark * IN_WATER * strong;
                    // As much of a cell as the streak covers.
                    let mut at = west.div_euclid(a.step) * a.step;
                    while at < west + 7 {
                        let over = (at + a.step).min(west + 7) - at.max(west);
                        add(at, y, l.tint[0], k * over as f32 / a.step as f32);
                        at += a.step;
                    }
                }
            }
        }
    }
}

/// How strong the colors of people are at night, so that they stand out from
/// the land: the night takes the color out of both.
pub const NIGHT_COLORS: f32 = 2.0;

/// A color `k` times as strong, and as bright as before.
pub fn vivid(c: [u8; 3], k: f32) -> [u8; 3] {
    let [r, g, b] = c.map(f32::from);
    let gray = 0.299 * r + 0.587 * g + 0.114 * b;
    c.map(|v| (gray + (f32::from(v) - gray) * k).round().clamp(0.0, 255.0) as u8)
}

/// Somebody's picture as it is at night.
pub fn by_night(c: &Canvas) -> Canvas {
    let mut out = c.clone();
    for y in 0..c.h {
        for x in 0..c.w {
            if c.get(x, y).is_some_and(|p| p[3] == 255) {
                out.put(x, y, vivid(c.rgb(x, y), NIGHT_COLORS));
            }
        }
    }
    out
}

/// How to draw somebody when it is `dark` (0 to 1): whether in their own
/// colors, and how much of those of the night to put over that.
pub fn coats(dark: f32) -> (bool, f32) {
    (dark < 1.0, dark.clamp(0.0, 1.0))
}

/// The light as texels, half as bright, so that there is room above 1.
pub fn bytes(f: &[Lit]) -> Vec<u8> {
    let part = |v: f32| (v.clamp(0.0, 2.0) * 127.5).round() as u8;
    f.iter()
        .flat_map(|l| [part(l[0]), part(l[1]), part(l[2]), 255])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(w: i32, h: i32) -> Area {
        Area {
            x: 0,
            y: 0,
            w,
            h,
            step: 1,
        }
    }

    const ONE: Lamp = Lamp {
        at: (32.0, 32.0),
        reach: 24.0,
        power: 1.0,
        tint: LAMP,
    };

    #[test]
    fn a_coarse_or_moved_area_shows_the_same_light() {
        let sky = Sky::at(0);
        let post = ((40.0, 32.0), 3.0);
        let fine = field(all(64, 64), &sky, &[ONE], &[post]);
        let part = Area {
            x: 16,
            y: 8,
            w: 10,
            h: 12,
            step: 4,
        };
        let coarse = field(part, &sky, &[ONE], &[post]);
        for cy in 0..part.h {
            for cx in 0..part.w {
                // A cell shows what its middle gets.
                let (x, y) = (16 + cx * 4 + 2, 8 + cy * 4 + 2);
                let (a, b) = (coarse[(cy * 10 + cx) as usize], fine[(y * 64 + x) as usize]);
                assert_eq!(a, b, "cell {cx}, {cy}");
            }
        }
    }

    /// The red of the light from the middle of `ONE` straight east.
    fn eastward(lamp: Lamp, posts: &[Post]) -> Vec<f32> {
        let f = field(all(160, 64), &Sky::at(0), &[lamp], posts);
        (32..160).map(|x| f[32 * 160 + x][0]).collect()
    }

    #[test]
    fn light_fades_a_long_way_and_has_no_edge() {
        let far = Lamp {
            reach: 100.0,
            ..ONE
        };
        let red = eastward(far, &[]);
        let night = NIGHT.light[0];
        // Always less further out, quickly near the flame and slowly far off.
        assert!(red.windows(2).all(|w| w[1] <= w[0]));
        let drop = |a: usize, b: usize| (red[a] - red[b]) / (b - a) as f32;
        assert!(drop(10, 30) > 2.0 * drop(50, 70), "it does not trail off");
        assert!(drop(50, 70) > 3.0 * drop(80, 100), "it stops at an edge");
        // Half way out there is still some, and at the end nothing to see.
        assert!(red[50] > night + 0.05, "{} of {night}", red[50]);
        assert!(red[92] < night + 0.004, "{} of {night}", red[92]);
    }

    #[test]
    fn shadows_have_soft_sides() {
        let post = ((60.0, 32.0), 3.0);
        let far = Lamp {
            reach: 100.0,
            ..ONE
        };
        let at = |y: i32| {
            let part = Area {
                x: 66,
                y,
                w: 1,
                h: 1,
                step: 1,
            };
            let on = |posts: &[Post]| field(part, &Sky::at(0), &[far], posts)[0][0];
            on(&[]) - on(&[post])
        };
        let sides: Vec<f32> = (32..46).map(at).collect();
        assert!(sides[0] > 0.02, "no shadow");
        assert!(sides[13].abs() < 1e-6);
        let most = sides.windows(2).map(|w| (w[0] - w[1]).abs());
        assert!(most.fold(0.0, f32::max) < 0.45 * sides[0], "{sides:?}");
    }

    #[test]
    fn lamps_stand_in_the_water_below_them_and_the_moon_glints() {
        let (a, sky) = (all(64, 96), Sky::at(0));
        let lamp = Lamp { reach: 52.0, ..ONE };
        let dry = field(a, &sky, &[lamp], &[]);
        let changed = |wet: &dyn Fn(i32, i32) -> bool, t: f64, minute: u32| -> Vec<usize> {
            let sky = Sky::at(minute);
            let was = field(a, &sky, &[lamp], &[]);
            let mut f = was.clone();
            water(&mut f, a, &sky, &[lamp], wet, t, 48.0);
            (0..f.len()).filter(|&i| f[i] != was[i]).collect()
        };
        assert_eq!(dry.len(), 64 * 96);
        assert!(changed(&|_, _| false, 0.0, 0).is_empty(), "on dry land");
        assert!(changed(&|_, _| true, 0.0, 720).is_empty(), "by day");
        let low = changed(&|_, y| y >= 40, 0.0, 0);
        let streak = low.iter().filter(|&&i| (i as i32 % 64 - 32).abs() < 7);
        assert!(streak.count() > 40, "no lamp in the water");
        let far = |all: &[usize]| -> Vec<usize> {
            let far = all.iter().filter(|&&i| (i as i32 % 64 - 32).abs() > 10);
            far.copied().collect()
        };
        assert!(!far(&low).is_empty(), "no moon in the water");
        assert!(far(&low).len() < 200, "the moon is everywhere");
        assert_ne!(far(&low), far(&changed(&|_, y| y >= 40, 5.0, 0)));
    }

    #[test]
    fn the_glow_on_the_water_never_jumps_while_zooming() {
        // The same open water, from as close as it gets to the map.
        let lamp = Lamp {
            at: (256.0, 100.0),
            reach: 160.0,
            ..ONE
        };
        let sky = Sky::at(0);
        let glow = |scale: f32| -> (f32, f32) {
            let step = crate::render::light::step(scale);
            let a = Area {
                w: 512 / step,
                h: 512 / step,
                step,
                ..all(0, 0)
            };
            let sum = |lamps: &[Lamp]| {
                let mut f = vec![[0.0; 3]; (a.w * a.h) as usize];
                water(&mut f, a, &sky, lamps, |_, _| true, 3.0, scale);
                f.iter().map(|l| l[0]).sum::<f32>() * (step * step) as f32
            };
            (sum(&[]), sum(&[lamp]) - sum(&[]))
        };
        let near = glow(48.0);
        assert!(near.0 > 0.0 && near.1 > 0.0);
        let mut last = near;
        let mut scale = 48.0;
        while scale > 3.0 {
            scale /= 1.01;
            let now = glow(scale);
            assert!((now.0 - last.0).abs() < 0.12 * near.0, "moon at {scale}");
            assert!((now.1 - last.1).abs() < 0.12 * near.1, "lamp at {scale}");
            if scale > 9.0 {
                assert!(now.0 > 0.3 * near.0, "no moon at {scale}: {now:?} {near:?}");
                assert!(now.1 > 0.3 * near.1, "no lamp at {scale}: {now:?} {near:?}");
            }
            last = now;
        }
        assert_eq!(last, (0.0, 0.0), "specks on the map");
    }

    #[test]
    fn light_keeps_room_above_full_daylight() {
        let to = bytes(&[[1.0, 0.0, 1.12], [2.0, 3.0, 0.24]]);
        assert_eq!(to, [128, 0, 143, 255, 255, 255, 31, 255]);
    }

    #[test]
    fn the_sky_changes_without_a_jump_all_day() {
        for m in 0..1440 {
            let (a, b) = (Sky::at(m), Sky::at(m + 1));
            for k in 0..3 {
                assert!((a.light[k] - b.light[k]).abs() < 0.012, "{m}");
                assert!((a.haze[k] - b.haze[k]).abs() < 0.004, "{m}");
            }
        }
        assert_eq!(Sky::at(720), DAY);
        assert_eq!(Sky::at(720).dark(), 0.0);
        assert_eq!(Sky::at(1400).dark(), 1.0);
    }

    #[test]
    #[ignore = "a measurement, not a check"]
    fn how_long_the_light_takes() {
        let some = |n: i32, w: i32, h: i32| -> Vec<Lamp> {
            let at = |i: i32| ((i * 97 % w) as f32, (i * 61 % h) as f32);
            let one = |i| Lamp {
                at: at(i),
                reach: if i == 0 { 99.0 } else { 40.0 },
                power: 1.0,
                tint: LAMP,
            };
            (0..n).map(one).collect()
        };
        // A full screen of 1920 x 1080 close up, at the usual zoom, and far
        // out: texels to a cell, and lamps in view.
        for (step, n) in [(1, 8), (4, 24), (16, 60)] {
            let (w, h) = (
                if step == 4 { 384 } else { 640 },
                if step == 4 { 216 } else { 360 },
            );
            let lamps = some(n, w * step, h * step);
            let posts: Vec<Post> = (0..14)
                .map(|i| (((i * 53 % w) as f32, (i * 37 % h) as f32), 3.0))
                .collect();
            let area = Area { step, ..all(w, h) };
            let t = std::time::Instant::now();
            for _ in 0..50 {
                let mut f = field(area, &Sky::at(0), &lamps, &posts);
                water(
                    &mut f,
                    area,
                    &Sky::at(0),
                    &lamps,
                    |x, _| x % 3 == 0,
                    0.0,
                    48.0,
                );
                std::hint::black_box(bytes(&f));
            }
            println!("{w}x{h} of {step}, {n} lamps: {:?}", t.elapsed() / 50);
        }
    }

    #[test]
    fn people_have_stronger_colors_by_night_and_their_own_by_day() {
        let coat = [200u8, 90, 70];
        let strong = vivid(coat, NIGHT_COLORS);
        let spread = |c: [u8; 3]| i32::from(c[0]) - i32::from(c[1]);
        assert!(spread(strong) > spread(coat) * 3 / 2);
        // White, gray, and the dark line around them stay what they are.
        for v in [0, 60, 128, 255] {
            assert_eq!(vivid([v; 3], NIGHT_COLORS), [v; 3]);
        }
        // Holes stay holes.
        let mut c = Canvas::new(2, 1);
        c.put(0, 0, coat);
        let c2 = by_night(&c);
        assert_eq!((c2.rgb(0, 0), c2.get(1, 0)), (strong, c.get(1, 0)));
    }

    #[test]
    fn stronger_colors_come_with_dusk_without_a_jump() {
        // Their own picture, and how much of the night's goes over it.
        assert_eq!(coats(Sky::at(720).dark()), (true, 0.0));
        assert_eq!(coats(Sky::at(0).dark()), (false, 1.0));
        let shown = |m: u32| coats(Sky::at(m).dark()).1;
        for m in 0..1440 {
            let (own, k) = coats(Sky::at(m).dark());
            assert!(own || k == 1.0, "nobody there at {m}");
            assert!((shown(m) - shown(m + 1)).abs() < 0.04, "{m}");
        }
    }

    #[test]
    fn a_lamp_brings_colors_back_and_does_nothing_by_day() {
        let lamp = Lamp {
            at: (32.0, 32.0),
            reach: 24.0,
            power: 1.0,
            tint: LAMP,
        };
        let on = |m: u32, posts: &[Post]| field(all(64, 64), &Sky::at(m), &[lamp], posts);
        let (night, noon) = (on(0, &[]), on(720, &[]));
        assert!(noon.iter().all(|l| *l == DAY.light));
        let at = |f: &[Lit], x: i32, y: i32| f[(y * 64 + x) as usize][0];
        assert!(at(&night, 32, 32) > 0.85);
        assert_eq!(at(&night, 2, 2), NIGHT.light[0]);
        // Somebody in the way throws a shadow, away from the lamp only.
        let shade = on(0, &[((40.0, 32.0), 3.0)]);
        assert!(at(&shade, 46, 32) < at(&night, 46, 32));
        assert_eq!(at(&shade, 20, 32), at(&night, 20, 32));
    }
}
