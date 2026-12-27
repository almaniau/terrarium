//! Light by the hour, in the game: which windows are lit, every lamp and
//! fire with what it reaches, and the light drawn over the world.
//! `art::light` works out what falls where.

use std::collections::HashMap;

use macroquad::miniquad::{
    BlendFactor, BlendState, BlendValue, Equation, PipelineParams, UniformDesc,
};
use macroquad::prelude::*;
use terrarium_core::camp::BuildingKind;
use terrarium_core::time::Season;
use terrarium_core::villager::Villager;
use terrarium_core::{SimState, World};

use crate::art::canvas::Rgb;
use crate::art::homes::{self, BRIGHT, DARK, Home, Warmth};
use crate::art::light::{self, Area, Lamp, Post, Sky};
use crate::camera::Camera;
use crate::render::entities::{indoors, villager_pos};
use crate::render::folk::FEET;
use crate::render::lod::{self, Tier};
use crate::render::paint::TILE_PX;
use crate::render::{cart, gather, structures};
use crate::tend::home_look;

const TILE: f32 = TILE_PX as f32;
/// How dark it is once lit windows show.
const SHOWS: f32 = 0.15;
/// How often the light is worked out, in seconds: fires flicker at this beat.
const BEAT: f64 = 0.1;

/// A window of a home, and what is behind it now.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    /// The building, and where it meets the ground, in tiles.
    pub home: u32,
    pub foot: Vec2,
    /// That foot in the picture of the home, from its top left.
    pub corner: (i32, i32),
    /// Its middle, in texels from the foot.
    pub at: (i32, i32),
    pub lit: bool,
    pub hearth: bool,
    /// Its glass, texel by texel from the foot, and which of it glints.
    pub glass: Vec<((i32, i32), bool)>,
}

impl Window {
    /// Its middle in texels of the world.
    fn middle(&self) -> (f32, f32) {
        let foot = self.foot * TILE;
        (foot.x + self.at.0 as f32, foot.y + self.at.1 as f32)
    }

    /// Its middle in tiles.
    pub fn place(&self) -> Vec2 {
        vec2(self.middle().0, self.middle().1) / TILE
    }

    /// Its glass, as it is in the dark. `after` the night was drawn only lit
    /// panes need it.
    fn draw(&self, after: bool, cam: &Camera, screen: Vec2) {
        let colors: [Rgb; 2] = match (self.lit, self.hearth) {
            (true, _) => BRIGHT,
            // By day a hearth is seen through the windows.
            (false, true) if !after => DARK,
            _ => return,
        };
        let k = cam.scale / TILE;
        // From the same corner as the home, so that they never come apart.
        let (cx, cy) = self.corner;
        let from = cam.on_pixel(self.foot - vec2(cx as f32, cy as f32) / TILE, screen);
        for &((x, y), glint) in &self.glass {
            let (x, y) = (x + cx, y + cy);
            let a = cam.pixel(from + vec2(x as f32, y as f32) * k);
            let b = cam.pixel(from + vec2(x as f32 + 1.0, y as f32 + 1.0) * k);
            let [r, g, bl] = colors[usize::from(glint)];
            let ink = Color::from_rgba(r, g, bl, 255);
            draw_rectangle(a.x, a.y, b.x - a.x, b.y - a.y, ink);
        }
    }
}

/// Whether window `i` of home `id` is lit at `minute`. Every home has hours
/// of its own: lights come on at dusk one by one, go out between half past
/// nine and one, and some are up early. A hearth glows on all night.
pub fn lit(id: u32, i: usize, minute: u32, hearth: bool) -> bool {
    let own = |salt: u32, span: u32| {
        let n = id.wrapping_mul(31).wrapping_add(i as u32 * 7 + salt);
        (n.wrapping_mul(2_654_435_761) >> 16) % span
    };
    let (on, off, up) = (1050 + own(1, 60), 1290 + own(2, 210), 310 + own(3, 80));
    // Counted from noon, so that midnight is in the middle.
    let since = |m: u32| (m + 1440 - 720) % 1440;
    let now = since(minute);
    let evening = (since(on)..since(off)).contains(&now);
    let morning = (since(up)..since(480)).contains(&now);
    let glows = hearth && i == 0 && (since(on)..since(480)).contains(&now);
    evening || morning || glows
}

/// A fire or a lamp: where, in texels of the world, and how large it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Source {
    pub at: (f32, f32),
    pub size: f32,
    pub fire: bool,
    /// How much of it there is: what fades out on the way to the map.
    pub on: f32,
}

/// A window from the foot of its home: its middle, and its glass.
type Pane = ((i32, i32), Vec<((i32, i32), bool)>);

/// The windows of one look of a home, and the foot in its picture.
struct Look {
    panes: Vec<Pane>,
    foot: (i32, i32),
}

/// The windows of homes, each look worked out once.
#[derive(Default)]
pub struct Panes {
    looks: HashMap<(Home, u8), Look>,
}

impl Panes {
    fn of(&mut self, home: Home, season: Season) -> &Look {
        self.looks.entry((home, season as u8)).or_insert_with(|| {
            let a = homes::look(home, season);
            let from = |(x, y): (i32, i32)| (x - a.foot.0, y - a.foot.1);
            let one = |i: usize| {
                let (x, y, _) = a.lights[i];
                let glass = a.glass(i).into_iter().map(|(at, g)| (from(at), g));
                (from((x, y)), glass.collect())
            };
            Look {
                panes: (0..a.lights.len()).map(one).collect(),
                foot: a.foot,
            }
        })
    }

    /// Every window in town at `minute`. A cold home has no light in it.
    pub fn windows(&mut self, sim: &SimState, season: Season, minute: u32) -> Vec<Window> {
        let mut out = Vec::new();
        for b in &sim.buildings {
            if b.kind != BuildingKind::Hut || !b.complete() {
                continue;
            }
            let look = home_look(sim, b.id);
            let foot = structures::foot(b.kind, b.tile, sim.world.width());
            let hearth = look.warmth == Warmth::Hearth;
            let own = self.of(look, season);
            for (i, (at, glass)) in own.panes.iter().enumerate() {
                out.push(Window {
                    corner: own.foot,
                    home: b.id,
                    foot,
                    at: *at,
                    lit: look.warmth != Warmth::Cold && lit(b.id, i, minute, hearth),
                    hearth,
                    glass: glass.clone(),
                });
            }
        }
        out
    }
}

/// How much of the light of placed things there is at this zoom: none on the
/// map, where they are not drawn.
pub fn presence(scale: f32) -> f32 {
    ((scale - lod::FAR_BELOW) / 2.0).clamp(0.0, 1.0)
}

/// Every fire and lamp in town. `things` are the lights of what the player
/// placed: where, in tiles, and how large; and `on` how much of them there is.
pub fn sources(sim: &SimState, things: impl Iterator<Item = (Vec2, f32)>, on: f32) -> Vec<Source> {
    let source = |at: Vec2, size: f32, fire: bool| Source {
        at: (at.x * TILE, at.y * TILE),
        size,
        fire,
        on: 1.0,
    };
    let mut out = Vec::new();
    let w = sim.world.width();
    let (x, y) = (sim.camp.tile % w, sim.camp.tile / w);
    // On a campfire evening a taller one burns in its place.
    if !gather::tall(sim) {
        out.push(source(vec2(x as f32 + 0.5, y as f32 + 0.4), 60.0, true));
    }
    for (at, reach) in gather::lights(sim) {
        out.push(source(at, reach * TILE * 0.45, reach > 7.0));
    }
    if let Some((at, reach)) = cart::light(sim) {
        out.push(source(at, reach * TILE * 0.8, false));
    }
    out.extend(things.map(|(at, reach)| Source {
        on,
        ..source(at, reach * TILE, false)
    }));
    out
}

/// What all of them light up. `flame` is how high the fires burn, about 1.
pub fn lamps(windows: &[Window], sources: &[Source], flame: f32) -> Vec<Lamp> {
    let window = |w: &Window| {
        let (reach, power) = if w.hearth { (80.0, 0.50) } else { (64.0, 0.42) };
        let (x, y) = w.middle();
        Lamp {
            // Light falls out of a window onto the ground before it.
            at: (x, y + 7.0),
            reach,
            power,
            tint: light::WINDOW,
            soft: false,
        }
    };
    let source = |s: &Source| {
        let (x, y) = s.at;
        if s.fire {
            Lamp {
                at: (x, y + 4.0),
                reach: s.size * 3.4 * flame,
                power: 1.5 * flame * s.on,
                tint: light::FIRE,
                soft: false,
            }
        } else {
            // The lamp is up on its post, the light on the ground.
            Lamp {
                at: (x, y + 14.0),
                reach: s.size * 2.6,
                power: s.on,
                tint: light::LAMP,
                soft: false,
            }
        }
    };
    let windows = windows.iter().filter(|w| w.lit).map(window);
    windows.chain(sources.iter().map(source)).collect()
}

/// The little light everybody outdoors has with them, so that they can be made
/// out in the dark. It is about the middle of them.
pub fn carried(posts: &[Post]) -> impl Iterator<Item = Lamp> + '_ {
    posts.iter().map(|&((x, y), _)| Lamp {
        at: (x, y - 11.0),
        reach: 30.0,
        power: 0.30,
        tint: light::CARRIED,
        soft: true,
    })
}

/// The shine of flames and lit windows in the air: where, in texels, how
/// far, its color, and how strong in the dark.
pub fn shine(windows: &[Window], sources: &[Source]) -> Vec<((f32, f32), f32, Rgb, f32)> {
    let window = |w: &Window| (w.middle(), 16.0, [255, 170, 80], 0.24);
    let source = |s: &Source| {
        [
            (s.at, s.size * 0.55, [255, 180, 90], 0.28 * s.on),
            (s.at, s.size * 1.9, [255, 140, 60], 0.09 * s.on),
        ]
    };
    let windows = windows.iter().filter(|w| w.lit).map(window);
    windows.chain(sources.iter().flat_map(source)).collect()
}

/// How high the fires burn at time `t`.
pub fn flame(t: f64) -> f32 {
    let (a, b) = ((t * 5.3).sin(), (t * 8.9 + 1.7).sin());
    1.0 + 0.030 * a as f32 + 0.022 * b as f32
}

/// Texels to a cell of the light at this zoom: a cell is never smaller than
/// three pixels.
pub fn step(scale: f32) -> i32 {
    let mut s = 1;
    while s < 64 && (s as f32) * scale / TILE < 3.0 {
        s *= 2;
    }
    s
}

/// Tiles worked out past each edge of the view.
const SPARE: f32 = 2.0;

/// The cells to work out for a view from `min` to `max`, in tiles: some to
/// spare on every side, so that moving a little needs nothing new.
pub fn area(min: Vec2, max: Vec2, scale: f32) -> Area {
    let step = step(scale);
    let cell = |v: f32| (v * TILE / step as f32).floor() as i32;
    let (x0, y0) = (cell(min.x - SPARE), cell(min.y - SPARE));
    let (x1, y1) = (cell(max.x + SPARE) + 1, cell(max.y + SPARE) + 1);
    Area {
        x: x0 * step,
        y: y0 * step,
        w: x1 - x0,
        h: y1 - y0,
        step,
    }
}

/// Whether what stands with its foot at `foot`, `half` a width to each side
/// and `tall`, hides point `p` behind it.
pub fn hides(foot: Vec2, (half, tall): (f32, f32), p: Vec2) -> bool {
    (p.x - foot.x).abs() < half && p.y < foot.y && p.y > foot.y - tall
}

/// The windows of one home, on the picture of it, under everything that
/// stands before it. Nothing while it is light.
pub fn draw_glass(windows: &[Window], home: u32, dark: f32, cam: &Camera, screen: Vec2) {
    if dark > SHOWS {
        for w in windows.iter().filter(|w| w.home == home) {
            w.draw(false, cam, screen);
        }
    }
}

/// Everybody whose shadow falls away from a fire. Whoever lies down throws
/// none.
pub fn posts(
    sim: &SimState,
    alpha: f32,
    shift: impl Fn(&Villager) -> Vec2,
    others: impl Iterator<Item = Vec2>,
) -> Vec<Post> {
    let w = sim.world.width();
    let up = sim.villagers.iter();
    let up = up.filter(|v| !v.sleeping && !indoors(v, &sim.buildings, w));
    let feet = up.map(|v| villager_pos(v, w, alpha) + shift(v) + vec2(0.0, FEET));
    feet.chain(others)
        .map(|p| ((p.x * TILE, p.y * TILE), 3.0))
        .collect()
}

/// Whether texel (x, y) of the world is water.
pub fn wet(world: &World, x: i32, y: i32) -> bool {
    let (x, y) = (x.div_euclid(TILE_PX as i32), y.div_euclid(TILE_PX as i32));
    let on = |v: i32, n: u32| v >= 0 && v < n as i32;
    on(x, world.width()) && on(y, world.height()) && world.terrain(x as u32, y as u32).is_water()
}

const VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying highp vec2 uv;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    uv = texcoord;
    color = color0 / 255.0;
}"#;

const FRAGMENT: &str = r#"#version 100
precision highp float;
varying highp vec2 uv;
varying lowp vec4 color;
uniform sampler2D Texture;
void main() {
    gl_FragColor = vec4(texture2D(Texture, uv).rgb * color.rgb * color.a, 1.0);
}"#;

/// How the two passes go onto what is there: the light times it, twice, as
/// it is kept half as bright; and what shines on top of it.
fn times() -> BlendState {
    let of = BlendFactor::Value;
    BlendState::new(
        Equation::Add,
        of(BlendValue::DestinationColor),
        of(BlendValue::SourceColor),
    )
}

fn plus() -> BlendState {
    BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::One)
}

struct Tools {
    times: Material,
    plus: Material,
    /// A soft round spot, brightest in the middle.
    spot: Texture2D,
}

fn load() -> Result<Tools, macroquad::Error> {
    let material = |blend: BlendState| {
        load_material(
            ShaderSource::Glsl {
                vertex: VERTEX,
                fragment: FRAGMENT,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    color_blend: Some(blend),
                    // What is there stays as solid as it is.
                    alpha_blend: Some(BlendState::new(
                        Equation::Add,
                        BlendFactor::Zero,
                        BlendFactor::One,
                    )),
                    ..Default::default()
                },
                uniforms: Vec::<UniformDesc>::new(),
                textures: vec![],
            },
        )
    };
    const N: i32 = 64;
    let mut bytes = Vec::new();
    for y in 0..N {
        for x in 0..N {
            let half = N as f32 / 2.0;
            let d = vec2(x as f32 + 0.5 - half, y as f32 + 0.5 - half).length() / half;
            let v = (light::spot(d) * 255.0).round() as u8;
            bytes.extend([v, v, v, 255]);
        }
    }
    let spot = Texture2D::from_rgba8(N as u16, N as u16, &bytes);
    spot.set_filter(FilterMode::Linear);
    Ok(Tools {
        times: material(times())?,
        plus: material(plus())?,
        spot,
    })
}

/// What throws light and shadow in this frame.
pub struct Now<'a> {
    pub sky: Sky,
    pub windows: &'a [Window],
    /// Which windows somebody or something stands before.
    pub hidden: &'a [usize],
    pub sources: &'a [Source],
    pub posts: &'a [Post],
}

/// The light over the world, on a texture that is worked out ten times a
/// second.
#[derive(Default)]
pub struct LightView {
    pub panes: Panes,
    /// None until the first dusk; then the shaders, if they work here.
    tools: Option<Option<Tools>>,
    texture: Option<Texture2D>,
    area: Option<Area>,
    since: f64,
}

impl LightView {
    /// Whether the last light still does for this view at time `t`.
    fn fresh(&self, min: Vec2, max: Vec2, scale: f32, t: f64) -> bool {
        self.area.is_some_and(|a| {
            let end = (a.x + a.w * a.step, a.y + a.h * a.step);
            let (min, max) = (min * TILE, max * TILE);
            let there = a.x as f32 <= min.x
                && a.y as f32 <= min.y
                && end.0 as f32 >= max.x
                && end.1 as f32 >= max.y;
            there && a.step == step(scale) && (0.0..BEAT).contains(&(t - self.since))
        })
    }

    fn work_out(&mut self, now: &Now, world: &World, a: Area, scale: f32, t: f64) {
        let mut lamps = lamps(now.windows, now.sources, flame(t));
        lamps.extend(carried(now.posts));
        let mut f = light::field(a, &now.sky, &lamps, now.posts);
        let wet = |x: i32, y: i32| wet(world, x, y);
        light::water(&mut f, a, &now.sky, &lamps, wet, t, scale);
        let image = Image {
            bytes: light::bytes(&f),
            width: a.w as u16,
            height: a.h as u16,
        };
        let size = vec2(a.w as f32, a.h as f32);
        let fits = |x: &Texture2D| x.width() >= size.x && x.height() >= size.y;
        if !self.texture.as_ref().is_some_and(fits) {
            // Room to grow, as zooming changes the size a little every frame.
            let up = |v: i32| (v as u32).div_ceil(128) * 128;
            let blank = Image::gen_image_color(up(a.w) as u16, up(a.h) as u16, WHITE);
            self.texture = Some(Texture2D::from_image(&blank));
        }
        if let Some(texture) = &self.texture {
            texture.update_part(&image, 0, 0, a.w, a.h);
            // Close up each cell is an art pixel; further out they blend.
            texture.set_filter(if a.step == 1 {
                FilterMode::Nearest
            } else {
                FilterMode::Linear
            });
        }
        self.area = Some(a);
        self.since = t;
    }

    /// The shaders, loaded when they are first needed.
    fn tools(&mut self) -> Option<&Tools> {
        let tools = self.tools.get_or_insert_with(|| {
            load()
                .inspect_err(|e| eprintln!("light: drawing the plain night, a shader failed: {e}"))
                .ok()
        });
        tools.as_ref()
    }

    /// Put the light on everything drawn so far. False if the shaders do not
    /// work here: then it is up to the plain night.
    pub fn draw(&mut self, now: &Now, world: &World, cam: &Camera, screen: Vec2, t: f64) -> bool {
        if now.sky == light::DAY {
            return true;
        }
        if self.tools().is_none() {
            return false;
        }
        let (min, max) = cam.visible_world(screen);
        if !self.fresh(min, max, cam.scale, t) {
            self.work_out(now, world, area(min, max, cam.scale), cam.scale, t);
        }
        let (Some(Some(tools)), Some(texture), Some(a)) = (&self.tools, &self.texture, self.area)
        else {
            return false;
        };
        let dark = now.sky.dark();
        let to_screen = |x: f32, y: f32| cam.world_to_screen(vec2(x, y) / TILE, screen);
        gl_use_material(&tools.times);
        let from = cam.on_pixel(vec2(a.x as f32, a.y as f32) / TILE, screen);
        let size = vec2(a.w as f32, a.h as f32);
        draw_texture_ex(
            texture,
            from.x,
            from.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(size * a.step as f32 * cam.scale / TILE),
                source: Some(Rect::new(0.0, 0.0, size.x, size.y)),
                ..Default::default()
            },
        );
        gl_use_material(&tools.plus);
        let [r, g, b] = now.sky.haze;
        draw_rectangle(0.0, 0.0, screen.x, screen.y, Color::new(r, g, b, 1.0));
        gl_use_default_material();
        let far = lod::tier(cam.scale) == Tier::Far;
        if dark > SHOWS && !far {
            let windows = now.windows.iter().enumerate();
            for (_, w) in windows.filter(|(i, _)| !now.hidden.contains(i)) {
                w.draw(true, cam, screen);
            }
        }
        gl_use_material(&tools.plus);
        for ((x, y), reach, [r, g, b], strong) in shine(now.windows, now.sources) {
            let (p, r1) = (to_screen(x, y), reach * cam.scale / TILE);
            let seen =
                p.x + r1 > 0.0 && p.y + r1 > 0.0 && p.x - r1 < screen.x && p.y - r1 < screen.y;
            if !seen {
                continue;
            }
            let part = |c: u8| f32::from(c) / 255.0;
            let ink = Color::new(part(r), part(g), part(b), strong * dark);
            draw_texture_ex(
                &tools.spot,
                p.x - r1,
                p.y - r1,
                ink,
                DrawTextureParams {
                    dest_size: Some(vec2(2.0, 2.0) * r1),
                    ..Default::default()
                },
            );
        }
        gl_use_default_material();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_light_up_at_dusk_and_go_out_one_by_one() {
        let on = |minute: u32, hearth: bool| {
            let all = (0..40).flat_map(|id| [(id, 0), (id, 1)]);
            all.filter(|&(id, i)| lit(id, i, minute, hearth)).count()
        };
        assert_eq!(on(12 * 60, true), 0);
        assert_eq!(on(20 * 60, false), 80);
        assert_eq!(on(3 * 60, false), 0);
        // One window of every home with a hearth.
        assert_eq!(on(3 * 60, true), 40);
        assert_eq!(on(7 * 60, false), 80);
        for m in (21 * 60 + 30..25 * 60).step_by(5) {
            let (now, then) = (on(m % 1440, false), on((m + 5) % 1440, false));
            assert!(then <= now && now - then <= 12, "{m}: {now} to {then}");
        }
    }

    #[test]
    fn every_look_of_a_home_has_glass_in_its_windows() {
        let mut panes = Panes::default();
        for season in [Season::Summer, Season::Winter] {
            for big in [false, true] {
                for warmth in [Warmth::Plain, Warmth::Hearth, Warmth::Cold] {
                    let home = Home {
                        big,
                        warmth,
                        ..Home::default()
                    };
                    let n = if big { 5 } else { 2 };
                    let all = &panes.of(home, season).panes;
                    let own = |p: &Pane| warmth == Warmth::Cold || p.1.len() >= 4;
                    assert!(all.iter().all(own), "{home:?} {season:?}");
                    assert_eq!(all.len(), n, "{home:?} {season:?}");
                }
            }
        }
    }

    #[test]
    fn a_town_has_lit_windows_in_the_evening_and_none_at_noon() {
        let (_, sim) = crate::art::gather_sample::town();
        let homes = sim.buildings.iter();
        let homes = homes.filter(|b| b.kind == BuildingKind::Hut && b.complete());
        let homes = homes.count();
        assert!(homes > 0, "nobody built a home");
        let mut panes = Panes::default();
        let mut on = |minute: u32| {
            let all = panes.windows(&sim, Season::Summer, minute);
            assert!(all.len() >= 2 * homes);
            assert!(all.iter().all(|w| !w.glass.is_empty()));
            all.iter().filter(|w| w.lit).count()
        };
        assert_eq!(on(12 * 60), 0);
        assert!(on(20 * 60) >= 2 * homes);
    }

    #[test]
    fn only_lit_windows_and_every_flame_throw_light() {
        let window = |lit| Window {
            home: 1,
            foot: vec2(10.0, 10.0),
            corner: (16, 40),
            at: (-8, -10),
            lit,
            hearth: false,
            glass: Vec::new(),
        };
        let fire = Source {
            at: (80.0, 80.0),
            size: 60.0,
            fire: true,
            on: 1.0,
        };
        let lamp = Source {
            fire: false,
            ..fire
        };
        let of = |flame| lamps(&[window(true), window(false)], &[fire, lamp], flame);
        let (low, high) = (of(0.95), of(1.05));
        assert_eq!(low.len(), 3);
        // The window lights the ground before it.
        assert_eq!(low[0].at.0, 152.0);
        assert!(low[0].at.1 > 150.0);
        // Fires flicker, windows and lamps do not.
        assert_eq!(low[0], high[0]);
        assert!(low[1].reach < high[1].reach);
        assert_eq!(low[2], high[2]);
    }

    #[test]
    fn the_light_is_worked_out_for_all_of_the_view_and_never_too_finely() {
        let screen = vec2(1920.0, 1080.0);
        let mut scale = 3.0;
        while scale <= 48.0 {
            let half = screen * 0.5 / scale;
            let mid = vec2(120.3, 77.7);
            let (min, max) = (mid - half, mid + half);
            let a = area(min, max, scale);
            let cell = a.step as f32 * scale / 16.0;
            assert!((3.0..6.01).contains(&cell), "{scale}: {cell} pixels");
            let (x1, y1) = (a.x + a.w * a.step, a.y + a.h * a.step);
            assert!((a.x as f32) < min.x * 16.0 && (a.y as f32) < min.y * 16.0);
            assert!(x1 as f32 > max.x * 16.0 && y1 as f32 > max.y * 16.0);
            assert_eq!((a.x % a.step, a.y % a.step), (0, 0), "it would swim");
            assert!(a.w * a.h < 330_000, "{scale}: {} cells", a.w * a.h);
            scale *= 1.07;
        }
        assert_eq!(step(48.0), 1);
    }

    #[test]
    fn everybody_carries_a_little_light_that_warms_them_from_head_to_foot() {
        let sky = Sky::at(0);
        let feet = ((160.0, 160.0), 3.0);
        let on = |all: &[Lamp], x: i32, y: i32| {
            let a = Area {
                x,
                y,
                w: 1,
                h: 1,
                step: 1,
            };
            light::field(a, &sky, all, &[feet])[0]
        };
        let own: Vec<Lamp> = carried(&[feet]).collect();
        let night = on(&[], 160, 160);
        for up in [2, 10, 20] {
            let lit = on(&own, 160, 160 - up);
            assert!(lit[0] > 1.35 * night[0], "{up}: {lit:?}");
            // Far less than a lamp, and warmer than the night.
            assert!(lit[0] < 0.75, "{up}: {lit:?}");
            assert!(lit[0] / lit[2] > 1.2 * night[0] / night[2]);
        }
        assert_eq!(on(&own, 160 + 40, 160), night, "it is only around them");
        // No streak in the water, and no shadow of their own.
        let a = Area {
            x: 100,
            y: 100,
            w: 120,
            h: 120,
            step: 1,
        };
        let streak = |lamps: &[Lamp]| {
            let mut f = vec![[0.0; 3]; 120 * 120];
            light::water(&mut f, a, &sky, lamps, |_, _| true, 0.0, 48.0);
            f
        };
        assert_eq!(streak(&own), streak(&[]));
    }

    #[test]
    fn placed_lamps_fade_out_before_the_map() {
        assert_eq!(presence(lod::FAR_BELOW), 0.0);
        assert_eq!(presence(20.0), 1.0);
        assert!((presence(6.0) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn a_window_is_hidden_by_what_stands_before_it_only() {
        let p = vec2(10.0, 9.3);
        assert!(hides(vec2(10.2, 10.4), (0.5, 1.4), p));
        assert!(!hides(vec2(11.0, 10.4), (0.5, 1.4), p), "beside it");
        assert!(!hides(vec2(10.0, 9.0), (0.5, 1.4), p), "behind it");
        assert!(!hides(vec2(10.0, 11.0), (0.5, 1.4), p), "too far before it");
    }
}
