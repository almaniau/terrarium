//! Light by the hour. Every texel takes the color of the sky at that time
//! plus whatever lamplight reaches it, so a lit place shows its own colors
//! again instead of lying under one dark sheet.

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

const DAY: Sky = sky([1.0, 1.0, 1.0], [0.0, 0.0, 0.0]);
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
/// Steps from the middle of a light to its edge.
const STEPS: f32 = 64.0;

impl Lamp {
    /// How strongly it falls on texel (x, y), and in what color.
    fn on(&self, x: i32, y: i32) -> Option<(f32, Lit)> {
        let (dx, dy) = (x as f32 - self.at.0, (y as f32 - self.at.1) * SQUASH);
        let d = (dx * dx + dy * dy) / (self.reach * self.reach);
        if d >= 1.0 {
            return None;
        }
        let f = ((1.0 - d) * (1.0 - d) * STEPS).ceil() / STEPS;
        Some((f * self.power, mix(self.tint[1], self.tint[0], f)))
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
    // The shadow widens and fades as it runs on.
    let wide = half * along / far;
    if side >= wide {
        return 1.0;
    }
    let left = 1.0 - (along - far) / (3.2 * far.min(24.0));
    1.0 - 0.62 * left.clamp(0.0, 1.0)
}

/// The light on every texel of `w` x `h`: the sky's, giving way to the
/// lamps' the more of theirs there is, so that a lit place turns warm and
/// never white.
pub fn field(w: i32, h: i32, sky: &Sky, lamps: &[Lamp], posts: &[Post]) -> Vec<Lit> {
    let dark = sky.dark();
    if dark <= 0.0 {
        return vec![sky.light; (w * h) as usize];
    }
    // How much light there is, and its color times that.
    let mut all = vec![(0.0f32, [0.0f32; 3]); (w * h) as usize];
    for l in lamps {
        let tall = l.reach / SQUASH;
        let (x0, x1) = ((l.at.0 - l.reach) as i32, (l.at.0 + l.reach) as i32 + 1);
        let (y0, y1) = ((l.at.1 - tall) as i32, (l.at.1 + tall) as i32 + 1);
        let near = |p: &&Post| {
            let (dx, dy) = (p.0.0 - l.at.0, (p.0.1 - l.at.1) * SQUASH);
            dx * dx + dy * dy < l.reach * l.reach
        };
        let near: Vec<Post> = posts.iter().filter(near).copied().collect();
        for y in y0.max(0)..y1.min(h) {
            for x in x0.max(0)..x1.min(w) {
                let Some((f, c)) = l.on(x, y) else { continue };
                let f = f * dark * near.iter().map(|&p| past(l, p, x, y)).product::<f32>();
                let to = &mut all[(y * w + x) as usize];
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

#[cfg(test)]
mod tests {
    use super::*;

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
        let lamps = |n: i32, w: i32, h: i32| -> Vec<Lamp> {
            let at = |i: i32| ((i * 97 % w) as f32, (i * 61 % h) as f32);
            let one = |i| Lamp {
                at: at(i),
                reach: if i == 0 { 99.0 } else { 40.0 },
                power: 1.0,
                tint: LAMP,
            };
            (0..n).map(one).collect()
        };
        for (w, h, n) in [(352, 208, 12), (480, 270, 24), (960, 540, 60)] {
            let all = lamps(n, w, h);
            let posts: Vec<Post> = (0..14)
                .map(|i| (((i * 53 % w) as f32, (i * 37 % h) as f32), 3.0))
                .collect();
            let t = std::time::Instant::now();
            for _ in 0..50 {
                std::hint::black_box(field(w, h, &Sky::at(0), &all, &posts));
            }
            println!("{w}x{h}, {n} lamps: {:?} each", t.elapsed() / 50);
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
        let on = |m: u32, posts: &[Post]| field(64, 64, &Sky::at(m), &[lamp], posts);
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
