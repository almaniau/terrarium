//! The fog over land nobody has seen yet (explore and fog, P3).

use macroquad::prelude::*;
use terrarium_core::{CHUNK_SIZE, World};

use crate::camera::Camera;

/// Tiles into the fog at which it is as thick as it gets.
pub const THICK: u8 = 20;
/// Depths are kept in steps of 1 / `FINE` tile.
pub const FINE: u8 = 12;
/// How fast the fog draws back from found land, in tiles a second.
const CLEARING: f32 = 4.0;

/// How deep in the fog each tile of a block lies, in steps of 1 / [`FINE`]
/// tile: 0 on known land, else the distance to the nearest known tile, up to
/// [`THICK`]. `x0`, `y0` is the block's top-left tile.
pub fn depths(world: &World, x0: u32, y0: u32, w: u32, h: u32) -> Vec<u8> {
    let cap = i64::from(THICK);
    let (ww, wh) = (i64::from(world.width()), i64::from(world.height()));
    // Up and down each column first, then across the rows.
    let (x0, y0, w, h) = (i64::from(x0), i64::from(y0), i64::from(w), i64::from(h));
    let pw = w + 2 * cap;
    let mut tall = vec![cap; (pw * h) as usize];
    for px in 0..pw {
        let x = x0 - cap + px;
        if x < 0 || x >= ww {
            continue;
        }
        let known = |y: i64| y >= 0 && y < wh && world.is_known(world.idx(x as u32, y as u32));
        let mut since = cap;
        for y in y0 - cap..y0 + h {
            since = if known(y) { 0 } else { cap.min(since + 1) };
            if y >= y0 {
                tall[((y - y0) * pw + px) as usize] = since;
            }
        }
        since = cap;
        for y in (y0..y0 + h + cap).rev() {
            since = if known(y) { 0 } else { cap.min(since + 1) };
            if y < y0 + h {
                let d = &mut tall[((y - y0) * pw + px) as usize];
                *d = since.min(*d);
            }
        }
    }
    let mut out = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let row = &tall[(y * pw + x) as usize..=(y * pw + x + 2 * cap) as usize];
            let near = (-cap..)
                .zip(row)
                .filter(|&(_, &dy)| dy < cap)
                .map(|(dx, &dy)| dx * dx + dy * dy)
                .min()
                .unwrap_or(cap * cap);
            let d = (near as f32).sqrt().min(f32::from(THICK));
            out.push((d * f32::from(FINE)).round() as u8);
        }
    }
    out
}

/// What the fog looks like now: depths that ease toward the true ones, so
/// land is uncovered gently.
pub struct FogField {
    size: (u32, u32),
    /// The depths as shown, and what they ease toward.
    shown: Vec<u8>,
    target: Vec<u8>,
    /// The land known when last looked at, and the world's count of finds.
    known: Vec<bool>,
    rev: u32,
    /// Chunks still easing.
    easing: Vec<bool>,
    /// Part of a step of easing left over from the last frame.
    rest: f32,
}

impl FogField {
    pub fn new(world: &World) -> FogField {
        let (w, h) = (world.width(), world.height());
        let target = if world.has_unknown() {
            depths(world, 0, 0, w, h)
        } else {
            vec![0; world.len()]
        };
        let chunks = world.chunks_x() * world.chunks_y();
        FogField {
            size: (w, h),
            shown: target.clone(),
            target,
            known: (0..world.len()).map(|i| world.is_known(i)).collect(),
            rev: world.known_revision(),
            easing: vec![false; chunks as usize],
            rest: 0.0,
        }
    }

    /// The tiles of chunk (`cx`, `cy`), row by row.
    fn tiles(&self, cx: u32, cy: u32) -> impl Iterator<Item = usize> + use<> {
        let w = self.size.0;
        (0..CHUNK_SIZE * CHUNK_SIZE).map(move |k| {
            let (x, y) = (k % CHUNK_SIZE, k / CHUNK_SIZE);
            ((cy * CHUNK_SIZE + y) * w + cx * CHUNK_SIZE + x) as usize
        })
    }

    /// Follow the known land and ease by `dt` seconds. Returns the chunks
    /// whose look changed.
    pub fn update(&mut self, world: &World, dt: f32) -> Vec<(u32, u32)> {
        let (nx, ny) = (world.chunks_x(), world.chunks_y());
        let mut found = vec![false; self.easing.len()];
        let rev = world.known_revision();
        let news = std::mem::replace(&mut self.rev, rev) != rev;
        for c in (0..found.len()).filter(|_| news).collect::<Vec<_>>() {
            let (cx, cy) = (c as u32 % nx, c as u32 / nx);
            let mut more = false;
            for i in self.tiles(cx, cy) {
                let now = world.is_known(i);
                more |= std::mem::replace(&mut self.known[i], now) != now;
            }
            if more {
                for y in cy.saturating_sub(1)..(cy + 2).min(ny) {
                    for x in cx.saturating_sub(1)..(cx + 2).min(nx) {
                        found[(y * nx + x) as usize] = true;
                    }
                }
            }
        }
        for c in (0..found.len()).filter(|&c| found[c]) {
            let (cx, cy) = (c as u32 % nx, c as u32 / nx);
            let (x0, y0) = (cx * CHUNK_SIZE, cy * CHUNK_SIZE);
            let now = depths(world, x0, y0, CHUNK_SIZE, CHUNK_SIZE);
            for (i, d) in self.tiles(cx, cy).zip(now) {
                self.target[i] = d;
                self.easing[c] |= self.shown[i] != d;
            }
        }
        if !self.easing.contains(&true) {
            self.rest = 0.0;
            return Vec::new();
        }
        self.rest += dt.max(0.0) * CLEARING * f32::from(FINE);
        let step = self.rest.min(255.0) as u8;
        self.rest -= self.rest.floor();
        if step == 0 {
            return Vec::new();
        }
        let mut changed = Vec::new();
        for c in (0..self.easing.len())
            .filter(|&c| self.easing[c])
            .collect::<Vec<_>>()
        {
            let (cx, cy) = (c as u32 % nx, c as u32 / nx);
            let mut more = false;
            for i in self.tiles(cx, cy) {
                let (a, b) = (self.shown[i], self.target[i]);
                self.shown[i] = if a > b {
                    a.saturating_sub(step).max(b)
                } else {
                    a.saturating_add(step).min(b)
                };
                more |= self.shown[i] != b;
            }
            self.easing[c] = more;
            changed.push((cx, cy));
        }
        changed
    }

    /// Whether any fog lies over the tiles from (`x0`, `y0`) up to (`x1`,
    /// `y1`), that row and column left out.
    pub fn over(&self, x0: u32, y0: u32, x1: u32, y1: u32) -> bool {
        let (w, h) = self.size;
        (y0..y1.min(h)).any(|y| {
            let row = (y * w) as usize;
            self.shown[row + x0.min(w) as usize..row + x1.min(w) as usize]
                .iter()
                .any(|&d| d > 0)
        })
    }
}

/// The fog's color where the billows are neither lit nor shaded. Baked into
/// the texture too, so fog still shows where the shader cannot run.
const MIST: [u8; 3] = [170, 182, 208];

const VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
varying highp vec2 uv;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    uv = texcoord;
}"#;

/// `Texture` holds the depth in its alpha, one texel per tile. The edge is
/// moved further in by noise, never out, so known land stays clear and the
/// home island's straight sides do not show. Everything is worked out on a
/// grid of art pixels and drawn in a few flat tones, like the rest.
const FRAGMENT: &str = r#"#version 100
precision highp float;
varying highp vec2 uv;
uniform sampler2D Texture;
uniform vec2 world;
uniform vec2 drift;
uniform float grain;
uniform float close;

float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}
float billow(vec2 p) {
    return 0.60 * noise(p * 0.045 + drift)
         + 0.28 * noise(p * 0.11 + drift * 1.6 + 19.0)
         + 0.12 * noise(p * 0.27 + drift * 2.2 + 47.0);
}
// The round puff in front at `p`, one to a cell, lower ones before higher
// ones: how lit it is there (1 at its top left, -1 at its foot), and whether
// there is one (1) or not (0).
vec2 puff(vec2 p) {
    vec2 cell = floor(p);
    float front = -9.0;
    vec2 best = vec2(-0.6, 0.0);
    for (int y = -1; y <= 1; y++) {
        for (int x = -1; x <= 1; x++) {
            vec2 c = cell + vec2(float(x), float(y));
            vec2 at = vec2(hash(c * 1.31 + 3.7), hash(c.yx * 2.17 + 71.3));
            float r = 0.60 + 0.38 * hash(c * 0.73 + 151.9);
            vec2 d = p - c - at;
            float low = float(y) + at.y;
            if (dot(d, d) < r * r && low > front) {
                front = low;
                best = vec2(dot(d, vec2(-0.35, -0.94)) / r, 1.0);
            }
        }
    }
    return best;
}
void main() {
    vec2 at = (floor(uv * world * grain) + 0.5) / grain;
    float depth = texture2D(Texture, at / world).a * 255.0 / 12.0;
    if (depth < 0.75) discard;
    float inlet = 0.55 * noise(at * 0.035 + drift + 7.0)
                + 0.30 * noise(at * 0.09 + drift * 2.0 + 83.0)
                + 0.15 * noise(at * 0.23 + drift * 3.0 + 31.0);
    // Wider than tall, like a bank of cloud.
    vec2 big = puff(at * vec2(0.20, 0.30) + drift * 3.0);
    vec2 small = puff(at * vec2(0.46, 0.62) + drift * 6.0 + 60.0);
    float edge = depth - 0.75 - 15.0 * smoothstep(0.16, 0.74, inlet)
               - close * (1.8 - 1.2 * big.y - 0.6 * small.y);
    float a = floor(clamp(edge / 2.4, 0.0, 1.0) * 5.0 + 0.5) / 5.0;
    if (a <= 0.0) discard;
    float h = billow(at);
    float lit = h + (h - billow(at + vec2(-2.0, -3.0))) * 1.2 * (1.0 - close)
              + close * (0.13 * big.x + 0.05 * small.x);
    vec3 c = vec3(0.667, 0.714, 0.816);
    if (lit < 0.42) c = vec3(0.612, 0.663, 0.776);
    if (lit > 0.55) c = vec3(0.733, 0.776, 0.863);
    if (lit > 0.65) c = vec3(0.808, 0.843, 0.910);
    gl_FragColor = vec4(c, a);
}"#;

/// The fog as drawn: the field on a texture, one texel per tile.
pub struct FogView {
    field: FogField,
    texture: Option<Texture2D>,
    /// None until the first frame; then the shader, if it works here.
    material: Option<Option<Material>>,
}

impl FogView {
    pub fn new(world: &World) -> FogView {
        FogView {
            field: FogField::new(world),
            texture: None,
            material: None,
        }
    }

    /// Follow the known land over `dt` seconds.
    pub fn update(&mut self, world: &World, dt: f32) {
        let changed = self.field.update(world, dt);
        let Some(texture) = &self.texture else {
            return;
        };
        for (cx, cy) in changed {
            let depths: Vec<u8> = self
                .field
                .tiles(cx, cy)
                .map(|i| self.field.shown[i])
                .collect();
            let image = Image {
                bytes: texels(&depths),
                width: CHUNK_SIZE as u16,
                height: CHUNK_SIZE as u16,
            };
            let side = CHUNK_SIZE as i32;
            let (x, y) = (cx as i32 * side, cy as i32 * side);
            texture.update_part(&image, x, y, side, side);
        }
    }

    /// Draw the fog in view at time `t`, over the land and all that stands
    /// on it.
    pub fn draw(&mut self, cam: &Camera, screen: Vec2, t: f64) {
        let size = vec2(self.field.size.0 as f32, self.field.size.1 as f32);
        let (min, max) = cam.visible_world(screen);
        let (min, max) = (min.floor().max(Vec2::ZERO), max.ceil().min(size));
        if !self
            .field
            .over(min.x as u32, min.y as u32, max.x as u32, max.y as u32)
        {
            return;
        }
        let field = &self.field;
        let texture = self.texture.get_or_insert_with(|| {
            let (w, h) = (field.size.0 as u16, field.size.1 as u16);
            let t = Texture2D::from_rgba8(w, h, &texels(&field.shown));
            t.set_filter(FilterMode::Linear);
            t
        });
        let material = self.material.get_or_insert_with(|| {
            load()
                .inspect_err(|e| eprintln!("fog: drawing it plain, the shader failed: {e}"))
                .ok()
        });
        if let Some(m) = material {
            m.set_uniform("world", size);
            m.set_uniform("drift", drift(t));
            m.set_uniform("grain", grain(cam.scale));
            m.set_uniform("close", close(cam.scale));
            gl_use_material(m);
        }
        let (a, b) = (
            cam.world_to_screen(min, screen),
            cam.world_to_screen(max, screen),
        );
        draw_texture_ex(
            texture,
            a.x,
            a.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(b - a),
                source: Some(Rect::new(min.x, min.y, max.x - min.x, max.y - min.y)),
                ..Default::default()
            },
        );
        gl_use_default_material();
    }
}

/// Depths as texels: the mist's color, with the depth for its alpha.
fn texels(depths: &[u8]) -> Vec<u8> {
    depths
        .iter()
        .flat_map(|&d| [MIST[0], MIST[1], MIST[2], d])
        .collect()
}

/// How far the billows have drifted by time `t`: a slow breeze from the
/// west, a tile in about 3 seconds at the largest billows.
fn drift(t: f64) -> Vec2 {
    vec2((-t * 0.022) as f32, (t * 0.006) as f32)
}

/// Fog blocks to a tile: two art pixels each close up, larger further out,
/// so a block is never smaller than a pixel on screen.
fn grain(scale: f32) -> f32 {
    if scale >= 16.0 {
        8.0
    } else if scale >= 6.0 {
        4.0
    } else {
        2.0
    }
}

/// How much the single puffs show: not at all on the far map, where they
/// would be specks, and in full close up.
fn close(scale: f32) -> f32 {
    ((scale - 4.0) / 8.0).clamp(0.0, 1.0)
}

fn load() -> Result<Material, macroquad::Error> {
    use macroquad::miniquad::{
        BlendFactor, BlendState, BlendValue, Equation, PipelineParams, UniformDesc, UniformType,
    };
    load_material(
        ShaderSource::Glsl {
            vertex: VERTEX,
            fragment: FRAGMENT,
        },
        MaterialParams {
            pipeline_params: PipelineParams {
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::Value(BlendValue::SourceAlpha),
                    BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                )),
                ..Default::default()
            },
            uniforms: vec![
                UniformDesc::new("world", UniformType::Float2),
                UniformDesc::new("drift", UniformType::Float2),
                UniformDesc::new("grain", UniformType::Float1),
                UniformDesc::new("close", UniformType::Float1),
            ],
            textures: vec![],
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrarium_core::{SimConfig, SimState};

    fn sim() -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let sim = SimState::new(42, &cfg).unwrap();
        (cfg, sim)
    }

    /// The distance to the nearest known tile, looked up the slow way.
    fn slow(w: &World, x: u32, y: u32) -> f32 {
        let r = i64::from(THICK) + 1;
        let mut best = f32::from(THICK);
        for dy in -r..=r {
            for dx in -r..=r {
                let (nx, ny) = (i64::from(x) + dx, i64::from(y) + dy);
                let on =
                    nx >= 0 && ny >= 0 && nx < i64::from(w.width()) && ny < i64::from(w.height());
                if on && w.is_known(w.idx(nx as u32, ny as u32)) {
                    best = best.min(((dx * dx + dy * dy) as f32).sqrt());
                }
            }
        }
        best
    }

    #[test]
    fn fog_never_lies_on_known_land_and_is_thick_away_from_it() {
        let (_, s) = sim();
        let w = &s.world;
        let d = depths(w, 0, 0, w.width(), w.height());
        let mut deep = 0;
        for (i, &d) in d.iter().enumerate() {
            assert_eq!(d == 0, w.is_known(i), "tile {i}");
            deep += usize::from(d == THICK * FINE);
        }
        assert!(deep > w.len() / 2, "{deep} tiles in thick fog");
    }

    #[test]
    fn the_fog_thickens_evenly_in_every_direction() {
        let (_, s) = sim();
        let w = &s.world;
        let (ox, oy) = w.origin();
        // Around a corner of the home island, where a lazy distance shows.
        let d = depths(w, ox - 12, oy - 12, 24, 24);
        for y in 0..24 {
            for x in 0..24 {
                let got = f32::from(d[(y * 24 + x) as usize]) / f32::from(FINE);
                let want = slow(w, ox - 12 + x, oy - 12 + y);
                assert!((got - want).abs() < 0.6, "({x}, {y}): {got}, not {want}");
            }
        }
    }

    #[test]
    fn a_block_of_fog_is_its_window_of_the_whole() {
        let (_, s) = sim();
        let w = &s.world;
        let all = depths(w, 0, 0, w.width(), w.height());
        let (ox, oy) = w.origin();
        let (x0, y0) = (ox - 20, oy + 90);
        let part = depths(w, x0, y0, 32, 32);
        for y in 0..32 {
            for x in 0..32 {
                let whole = all[w.idx(x0 + x, y0 + y)];
                assert_eq!(part[(y * 32 + x) as usize], whole, "({x}, {y})");
            }
        }
    }

    #[test]
    fn the_shader_reads_depths_in_the_steps_they_are_kept_in() {
        assert!(FRAGMENT.contains(&format!("a * 255.0 / {FINE}.0;")));
        assert!(u32::from(THICK) * u32::from(FINE) <= 255);
    }

    #[test]
    fn a_block_of_fog_is_never_smaller_than_a_pixel() {
        let mut scale = crate::camera::MIN_SCALE;
        while scale <= crate::camera::MAX_SCALE {
            assert!(scale / grain(scale) >= 1.5, "at {scale} pixels a tile");
            scale += 0.25;
        }
    }

    #[test]
    fn a_world_with_nothing_hidden_has_no_fog() {
        let cfg = SimConfig::embedded().unwrap();
        let w = terrarium_core::worldgen::generate(42, &cfg.worldgen).unwrap();
        let f = FogField::new(&w);
        assert!(!f.over(0, 0, w.width(), w.height()));
    }

    #[test]
    fn found_land_is_uncovered_gently_and_then_matches_the_known_land() {
        let (cfg, mut s) = sim();
        let mut f = FogField::new(&s.world);
        let (ww, wh) = (s.world.width(), s.world.height());
        assert!(f.over(0, 0, ww, wh), "a new world starts under fog");
        let (ox, oy) = s.world.origin();
        assert!(!f.over(ox, oy, ox + ww / 3, oy + wh / 3), "home is clear");
        assert!(f.update(&s.world, 1.0).is_empty(), "nothing has changed");

        let before = s.world.clone();
        s.quiet_day(&cfg);
        let first = f.update(&s.world, 0.05);
        assert!(!first.is_empty(), "explorers found land");
        let found: Vec<usize> = (0..s.world.len())
            .filter(|&i| s.world.is_known(i) && !before.is_known(i))
            .collect();
        assert!(!found.is_empty());
        assert!(
            found.iter().any(|&i| f.shown[i] > 0),
            "the fog does not vanish at once"
        );
        for _ in 0..200 {
            f.update(&s.world, 0.05);
        }
        assert_eq!(
            f.shown,
            depths(&s.world, 0, 0, ww, wh),
            "and then it is gone"
        );
        assert!(f.update(&s.world, 0.05).is_empty(), "nothing left to do");
        for (cx, cy) in first {
            assert!(cx * CHUNK_SIZE < ww && cy * CHUNK_SIZE < wh);
        }
    }
}
