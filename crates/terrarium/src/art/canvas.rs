//! A small RGBA pixel canvas. Pure CPU code, clipped at the edges.

pub type Rgb = [u8; 3];

#[derive(Clone, Debug, PartialEq)]
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    px: Vec<[u8; 4]>,
}

fn mix(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t).round() as u8
}

impl Canvas {
    /// A fully transparent canvas.
    pub fn new(w: i32, h: i32) -> Self {
        Canvas {
            w,
            h,
            px: vec![[0; 4]; (w.max(0) * h.max(0)) as usize],
        }
    }

    /// An opaque canvas of one color.
    pub fn filled(w: i32, h: i32, c: Rgb) -> Self {
        Canvas {
            w,
            h,
            px: vec![[c[0], c[1], c[2], 255]; (w.max(0) * h.max(0)) as usize],
        }
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (y * self.w + x) as usize)
    }

    pub fn get(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        self.index(x, y).map(|i| self.px[i])
    }

    /// The color at a point, ignoring alpha (black outside the canvas).
    pub fn rgb(&self, x: i32, y: i32) -> Rgb {
        self.get(x, y).map_or([0, 0, 0], |p| [p[0], p[1], p[2]])
    }

    /// Sets one pixel, clear ones too; points outside are ignored.
    pub fn set(&mut self, x: i32, y: i32, p: [u8; 4]) {
        if let Some(i) = self.index(x, y) {
            self.px[i] = p;
        }
    }

    /// Sets one opaque pixel; points outside are ignored.
    pub fn put(&mut self, x: i32, y: i32, c: Rgb) {
        if let Some(i) = self.index(x, y) {
            self.px[i] = [c[0], c[1], c[2], 255];
        }
    }

    /// Mixes `c` over the pixel with opacity `a` (0 to 1).
    pub fn blend(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        let Some(i) = self.index(x, y) else {
            return;
        };
        let a = a.clamp(0.0, 1.0);
        let p = &mut self.px[i];
        if p[3] == 0 {
            *p = [c[0], c[1], c[2], (a * 255.0).round() as u8];
            return;
        }
        for k in 0..3 {
            p[k] = mix(p[k], c[k], a);
        }
        p[3] = mix(p[3], 255, a);
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        for yy in y.max(0)..(y + h).min(self.h) {
            for xx in x.max(0)..(x + w).min(self.w) {
                self.put(xx, yy, c);
            }
        }
    }

    pub fn rect_a(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb, a: f32) {
        for yy in y.max(0)..(y + h).min(self.h) {
            for xx in x.max(0)..(x + w).min(self.w) {
                self.blend(xx, yy, c, a);
            }
        }
    }

    fn in_disc(dx: i32, dy: i32, r: i32) -> bool {
        (dx * dx + dy * dy) as f32 <= (r * r) as f32 + r as f32 * 0.6
    }

    /// A filled pixel disc, slightly plump so small discs read as round.
    pub fn disc(&mut self, cx: i32, cy: i32, r: i32, c: Rgb) {
        for dy in -r..=r {
            for dx in -r..=r {
                if Self::in_disc(dx, dy, r) {
                    self.put(cx + dx, cy + dy, c);
                }
            }
        }
    }

    pub fn disc_a(&mut self, cx: i32, cy: i32, r: i32, c: Rgb, a: f32) {
        for dy in -r..=r {
            for dx in -r..=r {
                if Self::in_disc(dx, dy, r) {
                    self.blend(cx + dx, cy + dy, c, a);
                }
            }
        }
    }

    /// A filled ellipse at opacity `a`.
    pub fn oval_a(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, c: Rgb, a: f32) {
        if rx <= 0 || ry <= 0 {
            return;
        }
        let (fx, fy) = ((rx * rx) as f32, (ry * ry) as f32);
        for dy in -ry..=ry {
            for dx in -rx..=rx {
                if (dx * dx) as f32 / fx + (dy * dy) as f32 / fy <= 1.0 {
                    self.blend(cx + dx, cy + dy, c, a);
                }
            }
        }
    }

    /// Draws `src` with its top-left at (x, y), skipping transparent texels.
    pub fn draw(&mut self, src: &Canvas, x: i32, y: i32) {
        self.draw_region(src, 0, 0, src.w, src.h, x, y);
    }

    /// Draws `src` with its top left at (x, y), see-through by `a`.
    pub fn draw_a(&mut self, src: &Canvas, x: i32, y: i32, a: f32) {
        for dy in 0..src.h {
            for dx in 0..src.w {
                if let Some(p) = src.get(dx, dy).filter(|p| p[3] > 0) {
                    let solid = a * f32::from(p[3]) / 255.0;
                    self.blend(x + dx, y + dy, [p[0], p[1], p[2]], solid);
                }
            }
        }
    }

    /// Draws the `w`x`h` region of `src` at (sx, sy) to (dx, dy).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_region(
        &mut self,
        src: &Canvas,
        sx: i32,
        sy: i32,
        w: i32,
        h: i32,
        dx: i32,
        dy: i32,
    ) {
        for y in 0..h {
            for x in 0..w {
                let Some(p) = src.get(sx + x, sy + y) else {
                    continue;
                };
                match p[3] {
                    0 => {}
                    255 => self.put(dx + x, dy + y, [p[0], p[1], p[2]]),
                    a => self.blend(dx + x, dy + y, [p[0], p[1], p[2]], a as f32 / 255.0),
                }
            }
        }
    }

    /// Multiplies every pixel by `c` (a light tint).
    pub fn multiply(&mut self, c: Rgb) {
        for p in &mut self.px {
            for k in 0..3 {
                p[k] = (p[k] as u32 * c[k] as u32 / 255) as u8;
            }
        }
    }

    /// Adds `c` scaled by `a` to every pixel.
    pub fn add(&mut self, c: Rgb, a: f32) {
        for p in &mut self.px {
            for k in 0..3 {
                p[k] = (p[k] as f32 + c[k] as f32 * a).round().min(255.0) as u8;
            }
        }
    }

    /// Adds a soft round light: `strength` at the center, fading to 0 at `r`.
    pub fn glow(&mut self, cx: i32, cy: i32, r: i32, c: Rgb, strength: f32) {
        for dy in -r..=r {
            for dx in -r..=r {
                let d = ((dx * dx + dy * dy) as f32).sqrt();
                let Some(i) = self.index(cx + dx, cy + dy) else {
                    continue;
                };
                if d >= r as f32 {
                    continue;
                }
                let f = (1.0 - d / r as f32) * strength;
                let p = &mut self.px[i];
                for k in 0..3 {
                    p[k] = (p[k] as f32 + c[k] as f32 * f).round().min(255.0) as u8;
                }
            }
        }
    }

    /// The canvas grown `k` times with no smoothing.
    pub fn scaled(&self, k: i32) -> Canvas {
        let k = k.max(1);
        let mut out = Canvas::new(self.w * k, self.h * k);
        for y in 0..out.h {
            for x in 0..out.w {
                out.px[(y * out.w + x) as usize] = self.px[((y / k) * self.w + x / k) as usize];
            }
        }
        out
    }

    /// A canvas from RGBA bytes, rows top to bottom; `None` when the bytes
    /// do not make `w` x `h` pixels.
    pub fn from_rgba(w: i32, h: i32, bytes: &[u8]) -> Option<Canvas> {
        (w >= 0 && h >= 0 && bytes.len() == (w * h * 4) as usize).then(|| Canvas {
            w,
            h,
            px: bytes.as_chunks::<4>().0.to_vec(),
        })
    }

    /// The `w` x `h` pixels at (x, y), copied exactly (alpha included);
    /// pixels past the edge are transparent.
    pub fn crop(&self, x: i32, y: i32, w: i32, h: i32) -> Canvas {
        let mut out = Canvas::new(w, h);
        for dy in 0..h {
            for dx in 0..w {
                if let Some(p) = self.get(x + dx, y + dy) {
                    out.px[(dy * w + dx) as usize] = p;
                }
            }
        }
        out
    }

    /// RGBA bytes, rows top to bottom.
    pub fn rgba(&self) -> Vec<u8> {
        self.px.iter().flatten().copied().collect()
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn luma(c: Rgb) -> f32 {
    0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32
}

/// How far apart two colors look: CIE76 distance in Lab (about 2 is the
/// least anyone notices; under 10 reads as the same color at a glance).
#[cfg(test)]
pub fn delta_e(a: Rgb, b: Rgb) -> f32 {
    fn lab(c: Rgb) -> [f32; 3] {
        let lin = |v: u8| {
            let u = v as f32 / 255.0;
            if u > 0.04045 {
                ((u + 0.055) / 1.055).powf(2.4)
            } else {
                u / 12.92
            }
        };
        let [r, g, b] = c.map(lin);
        let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
        let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
        let f = |t: f32| {
            if t > 0.008856 {
                t.cbrt()
            } else {
                7.787 * t + 16.0 / 116.0
            }
        };
        let (fx, fy, fz) = (f(x), f(y), f(z));
        [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
    }
    let (p, q) = (lab(a), lab(b));
    ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt()
}

/// Hue in degrees (0 to 360).
#[cfg_attr(not(test), allow(dead_code))]
pub fn hue(c: Rgb) -> f32 {
    let [r, g, b] = c.map(|v| v as f32 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    if d == 0.0 {
        return 0.0;
    }
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h * 60.0
}

pub const fn hex(v: u32) -> Rgb {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

/// Parses "#rrggbb".
pub fn parse_hex(s: &str) -> Option<Rgb> {
    let d = s.strip_prefix('#')?;
    if d.len() != 6 || !d.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(d, 16).ok().map(hex)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_canvas_is_transparent() {
        let c = Canvas::new(3, 2);
        assert_eq!(c.get(1, 1), Some([0, 0, 0, 0]));
        assert_eq!(c.get(3, 0), None);
    }

    #[test]
    fn put_ignores_points_outside() {
        let mut c = Canvas::new(3, 2);
        c.put(-1, 0, [9, 9, 9]);
        c.put(3, 0, [9, 9, 9]);
        c.put(0, 2, [9, 9, 9]);
        assert!(c.rgba().iter().all(|&b| b == 0));
        c.put(2, 1, [9, 8, 7]);
        assert_eq!(c.get(2, 1), Some([9, 8, 7, 255]));
    }

    #[test]
    fn rect_fills_only_its_area_and_clips() {
        let mut c = Canvas::new(4, 4);
        c.rect(1, 1, 2, 2, [1, 2, 3]);
        let n = (0..16)
            .filter(|i| c.get(i % 4, i / 4).unwrap()[3] == 255)
            .count();
        assert_eq!(n, 4);
        c.rect(3, 3, 5, 5, [1, 2, 3]);
        assert_eq!(c.get(3, 3).unwrap()[3], 255);
    }

    #[test]
    fn disc_is_symmetric() {
        let mut c = Canvas::new(21, 21);
        c.disc(10, 10, 5, [200, 0, 0]);
        let on = |x: i32, y: i32| c.get(x, y).unwrap()[3] == 255;
        for y in 0..21 {
            for x in 0..21 {
                assert_eq!(on(x, y), on(20 - x, y));
                assert_eq!(on(x, y), on(x, 20 - y));
            }
        }
        assert!(on(10, 5) && on(15, 10) && !on(10, 3));
    }

    #[test]
    fn blend_mixes_by_opacity() {
        let mut c = Canvas::filled(1, 1, [0, 0, 0]);
        c.blend(0, 0, [200, 100, 0], 0.5);
        assert_eq!(c.rgb(0, 0), [100, 50, 0]);
    }

    #[test]
    fn draw_skips_transparent_texels() {
        let mut src = Canvas::new(2, 1);
        src.put(1, 0, [5, 5, 5]);
        let mut dst = Canvas::filled(3, 1, [1, 1, 1]);
        dst.draw(&src, 1, 0);
        assert_eq!(dst.rgb(1, 0), [1, 1, 1]);
        assert_eq!(dst.rgb(2, 0), [5, 5, 5]);
    }

    #[test]
    fn draw_region_copies_a_window() {
        let mut src = Canvas::new(4, 1);
        src.put(2, 0, [7, 7, 7]);
        src.put(3, 0, [8, 8, 8]);
        let mut dst = Canvas::filled(2, 1, [0, 0, 0]);
        dst.draw_region(&src, 2, 0, 1, 1, 0, 0);
        assert_eq!(dst.rgb(0, 0), [7, 7, 7]);
        assert_eq!(dst.rgb(1, 0), [0, 0, 0]);
    }

    #[test]
    fn multiply_tints() {
        let mut c = Canvas::filled(1, 1, [200, 200, 200]);
        c.multiply([128, 255, 0]);
        assert_eq!(c.rgb(0, 0), [100, 200, 0]);
    }

    #[test]
    fn glow_fades_from_the_center() {
        let mut c = Canvas::filled(21, 1, [10, 10, 10]);
        c.glow(10, 0, 8, [255, 200, 100], 0.5);
        let l = |x| luma(c.rgb(x, 0));
        assert!(l(10) > l(14) && l(14) > l(17));
        assert_eq!(c.rgb(19, 0), [10, 10, 10]);
    }

    #[test]
    fn scaled_repeats_texels() {
        let mut c = Canvas::new(2, 1);
        c.put(1, 0, [3, 4, 5]);
        let s = c.scaled(3);
        assert_eq!((s.w, s.h), (6, 3));
        assert_eq!(s.rgb(4, 2), [3, 4, 5]);
        assert_eq!(s.get(2, 2).unwrap()[3], 0);
    }

    #[test]
    fn rgba_is_rows_top_down() {
        let mut c = Canvas::new(2, 2);
        c.put(1, 0, [1, 2, 3]);
        assert_eq!(&c.rgba()[4..8], &[1, 2, 3, 255]);
    }

    #[test]
    fn hex_and_hue() {
        assert_eq!(hex(0x3b2a35), [0x3b, 0x2a, 0x35]);
        assert_eq!(parse_hex("#3b2a35"), Some([0x3b, 0x2a, 0x35]));
        assert_eq!(parse_hex("3b2a35"), None);
        assert_eq!(parse_hex("#3b2a3"), None);
        assert!((hue([255, 0, 0]) - 0.0).abs() < 0.5);
        assert!((hue([0, 0, 255]) - 240.0).abs() < 0.5);
        assert!(luma([255, 255, 255]) > luma([90, 90, 90]));
    }
}
