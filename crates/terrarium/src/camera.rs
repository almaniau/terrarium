//! 2D camera in tile units, plus mouse/keyboard control. Never feeds into
//! sim state.

use macroquad::prelude::*;

pub const MIN_SCALE: f32 = 3.0;
pub const MAX_SCALE: f32 = 48.0;
const ZOOM_STEP: f32 = 1.15;
/// Holding a zoom key zooms by this factor per second.
const ZOOM_KEY_RATE: f32 = 2.5;
const PAN_SPEED_PX: f32 = 900.0;

/// How far held zoom keys zoom over `dt` seconds, frame-rate independent.
fn key_zoom_factor(dir: f32, dt: f32) -> f32 {
    ZOOM_KEY_RATE.powf(dir * dt)
}
const DRAG_THRESHOLD_PX: f32 = 4.0;
const DOUBLE_CLICK_S: f64 = 0.35;
const DOUBLE_CLICK_SLOP_PX: f32 = 6.0;
/// Follow-cam catch-up rate, per second.
const FOLLOW_RATE: f32 = 6.0;

/// The tile under a world point, if it is on the map.
pub fn tile_at(p: Vec2, w: u32, h: u32) -> Option<u32> {
    if p.x < 0.0 || p.y < 0.0 {
        return None;
    }
    let (x, y) = (p.x as u32, p.y as u32);
    (x < w && y < h).then(|| y * w + x)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// World position (in tiles) at the screen center.
    pub center: Vec2,
    /// Screen units per tile.
    pub scale: f32,
    /// Real pixels to a screen unit: 1.5 on a display scaled to 150%.
    pub dpi: f32,
}

impl Camera {
    pub fn new(center: Vec2, scale: f32) -> Self {
        Self {
            center,
            scale: scale.clamp(MIN_SCALE, MAX_SCALE),
            dpi: 1.0,
        }
    }

    /// This view moved less than a pixel, so that the whole world lands on
    /// the real pixels of a display with `dpi` of them to a screen unit. A
    /// slow drift then moves everything at once, a pixel at a time.
    pub fn snapped(&self, screen: Vec2, dpi: f32) -> Self {
        let mut c = Self { dpi, ..*self };
        c.center = (screen * 0.5 - c.pixel(c.origin(screen))) / c.scale;
        c
    }

    /// Real pixels per tile.
    pub fn real_scale(&self) -> f32 {
        self.scale * self.dpi
    }

    /// Where the world's corner lands on the screen.
    fn origin(&self, screen: Vec2) -> Vec2 {
        screen * 0.5 - self.center * self.scale
    }

    /// The nearest real pixel edge.
    pub fn pixel(&self, at: Vec2) -> Vec2 {
        (at * self.dpi).round() / self.dpi
    }

    /// The real pixel world point `p` lands on. The point and the view are
    /// rounded apart, so what stands still keeps its place among its
    /// neighbors however the view moves.
    pub fn on_pixel(&self, p: Vec2, screen: Vec2) -> Vec2 {
        let (at, by) = (p * self.scale * self.dpi, self.origin(screen) * self.dpi);
        (at.round() + by.round()) / self.dpi
    }

    pub fn world_to_screen(&self, p: Vec2, screen: Vec2) -> Vec2 {
        (p - self.center) * self.scale + screen * 0.5
    }

    pub fn screen_to_world(&self, s: Vec2, screen: Vec2) -> Vec2 {
        (s - screen * 0.5) / self.scale + self.center
    }

    /// Ease the view toward `target` (follow-cam). Frame-rate independent
    /// and never overshoots.
    pub fn follow(&mut self, target: Vec2, dt: f32) {
        self.glide(target, dt, FOLLOW_RATE);
    }

    /// Ease toward `target` at `rate` per second.
    pub fn glide(&mut self, target: Vec2, dt: f32, rate: f32) {
        let k = 1.0 - (-rate * dt.max(0.0)).exp();
        self.center += (target - self.center) * k;
    }

    /// Zoom by `factor`, keeping the world point under `cursor` fixed.
    pub fn zoom_at(&mut self, cursor: Vec2, factor: f32, screen: Vec2) {
        let before = self.screen_to_world(cursor, screen);
        self.scale = (self.scale * factor).clamp(MIN_SCALE, MAX_SCALE);
        let after = self.screen_to_world(cursor, screen);
        self.center += before - after;
    }

    /// Move the view so content follows a screen-space drag of `delta` px.
    pub fn drag_by(&mut self, delta: Vec2) {
        self.center -= delta / self.scale;
    }

    /// Keep the view on the world: nothing past its edge is ever shown.
    /// Zooming out stops once the world fills the screen one way, and the
    /// view slides no further than its own edge meeting the world's.
    pub fn clamp_to(&mut self, world_size: Vec2, screen: Vec2) {
        let fill = (screen / world_size).max_element();
        self.scale = self.scale.max(fill).min(MAX_SCALE.max(fill));
        let half = (screen * 0.5 / self.scale).min(world_size * 0.5);
        self.center = self.center.clamp(half, world_size - half);
    }

    /// Visible world rectangle in tiles: (min, max).
    pub fn visible_world(&self, screen: Vec2) -> (Vec2, Vec2) {
        (
            self.screen_to_world(Vec2::ZERO, screen),
            self.screen_to_world(screen, screen),
        )
    }
}

#[derive(Default)]
pub struct CameraController {
    press_pos: Option<Vec2>,
    last_mouse: Vec2,
    dragging: bool,
    last_click: Option<(f64, Vec2)>,
    /// Double-click recenters the view. Off while a power is armed, so
    /// repeated clicks with a brush do not jump the camera.
    pub no_double_click: bool,
    /// The mouse draws a line of paths or fences instead of moving the view.
    pub drawing: bool,
    /// True while the rename box has the keyboard: pan keys are letters.
    pub typing: bool,
}

impl CameraController {
    /// True while the mouse is dragging the view.
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// Pan direction from the keys `down` reports held (unnormalized), or
    /// zero while typing.
    pub fn pan_dir(&self, down: impl Fn(KeyCode) -> bool) -> Vec2 {
        let mut dir = Vec2::ZERO;
        if self.typing {
            return dir;
        }
        if down(KeyCode::W) || down(KeyCode::Up) {
            dir.y -= 1.0;
        }
        if down(KeyCode::S) || down(KeyCode::Down) {
            dir.y += 1.0;
        }
        if down(KeyCode::A) || down(KeyCode::Left) {
            dir.x -= 1.0;
        }
        if down(KeyCode::D) || down(KeyCode::Right) {
            dir.x += 1.0;
        }
        dir
    }

    /// +1 while a zoom-in key (= or keypad +) is held, -1 for zoom-out
    /// (- or keypad -), 0 for neither, both, or while typing.
    pub fn zoom_dir(&self, down: impl Fn(KeyCode) -> bool) -> f32 {
        if self.typing {
            return 0.0;
        }
        let mut dir = 0.0;
        if down(KeyCode::Equal) || down(KeyCode::KpAdd) {
            dir += 1.0;
        }
        if down(KeyCode::Minus) || down(KeyCode::KpSubtract) {
            dir -= 1.0;
        }
        dir
    }

    /// True if the pan keys are moving the view.
    pub fn keys_panning(&self) -> bool {
        self.pan_dir(is_key_down) != Vec2::ZERO
    }

    /// Pan, zoom, and click handling. Presses and wheel events where
    /// `over_ui` is true belong to the UI and are ignored. Returns the screen
    /// position of a completed single click (no drag) on the world.
    pub fn update(
        &mut self,
        cam: &mut Camera,
        dt: f32,
        screen: Vec2,
        world_size: Vec2,
        over_ui: impl Fn(Vec2) -> bool,
    ) -> Option<Vec2> {
        let mut clicked = None;
        let dir = self.pan_dir(is_key_down);
        if dir != Vec2::ZERO {
            cam.center += dir.normalize() * PAN_SPEED_PX * dt / cam.scale;
        }

        let mouse = Vec2::from(mouse_position());
        if is_mouse_button_pressed(MouseButton::Left) && !self.drawing && !over_ui(mouse) {
            self.press_pos = Some(mouse);
            self.dragging = false;
            self.last_mouse = mouse;
        }
        if let Some(press) = self.press_pos {
            if is_mouse_button_down(MouseButton::Left) {
                if !self.dragging && press.distance(mouse) > DRAG_THRESHOLD_PX {
                    self.dragging = true;
                }
                if self.dragging {
                    cam.drag_by(mouse - self.last_mouse);
                }
                self.last_mouse = mouse;
            }
            if is_mouse_button_released(MouseButton::Left) {
                if !self.dragging {
                    self.on_click(cam, mouse, screen);
                    clicked = Some(mouse);
                }
                self.press_pos = None;
                self.dragging = false;
            }
        }

        // Zoom keys zoom about the middle of the screen.
        let keys = self.zoom_dir(is_key_down);
        if keys != 0.0 {
            cam.zoom_at(screen * 0.5, key_zoom_factor(keys, dt), screen);
        }

        let wheel = mouse_wheel().1;
        if wheel != 0.0 && !over_ui(mouse) {
            let factor = if wheel > 0.0 {
                ZOOM_STEP
            } else {
                1.0 / ZOOM_STEP
            };
            cam.zoom_at(mouse, factor, screen);
        }

        cam.clamp_to(world_size, screen);
        clicked
    }

    fn on_click(&mut self, cam: &mut Camera, mouse: Vec2, screen: Vec2) {
        let now = get_time();
        if self.no_double_click {
            self.last_click = None;
            return;
        }
        match self.last_click {
            Some((t, p))
                if now - t <= DOUBLE_CLICK_S && p.distance(mouse) <= DOUBLE_CLICK_SLOP_PX =>
            {
                cam.center = cam.screen_to_world(mouse, screen);
                self.last_click = None;
            }
            _ => self.last_click = Some((now, mouse)),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn tiles_under_points() {
        assert_eq!(tile_at(vec2(3.5, 2.2), 10, 10), Some(23));
        assert_eq!(tile_at(vec2(-0.1, 2.0), 10, 10), None);
        assert_eq!(tile_at(vec2(10.0, 2.0), 10, 10), None);
        assert_eq!(tile_at(vec2(3.0, 10.0), 10, 10), None);
    }

    #[test]
    fn glide_is_slower_than_follow_and_frame_rate_independent() {
        let target = vec2(100.0, 0.0);
        let mut slow = Camera::new(Vec2::ZERO, 20.0);
        slow.glide(target, 1.0, 0.25);
        let mut fast = Camera::new(Vec2::ZERO, 20.0);
        fast.follow(target, 1.0);
        assert!(
            slow.center.x > 10.0 && slow.center.x < 30.0,
            "{}",
            slow.center.x
        );
        assert!(fast.center.x > slow.center.x);
        let mut stepped = Camera::new(Vec2::ZERO, 20.0);
        for _ in 0..15 {
            stepped.glide(target, 1.0 / 15.0, 0.25);
        }
        assert!((stepped.center.x - slow.center.x).abs() < 0.01);
    }

    use super::*;

    #[test]
    fn the_farthest_zoom_still_has_room_for_detail() {
        // The map view shows the whole 256-tile world at this zoom on a
        // 1280-wide window; going farther out only makes it tiny.
        const {
            assert!(MIN_SCALE >= 3.0, "the farthest zoom is too far");
            assert!(256.0 * MIN_SCALE <= 1280.0);
        }
    }

    #[test]
    fn zoom_keys_zoom_unless_typing() {
        let mut c = CameraController::default();
        assert_eq!(c.zoom_dir(|k| k == KeyCode::Equal), 1.0);
        assert_eq!(c.zoom_dir(|k| k == KeyCode::KpAdd), 1.0);
        assert_eq!(c.zoom_dir(|k| k == KeyCode::Minus), -1.0);
        assert_eq!(c.zoom_dir(|k| k == KeyCode::KpSubtract), -1.0);
        assert_eq!(c.zoom_dir(|_| false), 0.0);
        assert_eq!(
            c.zoom_dir(|k| k == KeyCode::Equal || k == KeyCode::Minus),
            0.0,
            "both at once cancel"
        );
        c.typing = true;
        assert_eq!(c.zoom_dir(|k| k == KeyCode::Equal), 0.0);
    }

    #[test]
    fn held_zoom_keys_zoom_at_a_steady_rate() {
        assert_eq!(key_zoom_factor(0.0, 0.5), 1.0);
        assert!((key_zoom_factor(1.0, 1.0) - ZOOM_KEY_RATE).abs() < 1e-5);
        assert!((key_zoom_factor(-1.0, 1.0) * ZOOM_KEY_RATE - 1.0).abs() < 1e-5);
        // Two half-second frames zoom as far as one whole-second frame.
        let half = key_zoom_factor(1.0, 0.5);
        assert!((half * half - key_zoom_factor(1.0, 1.0)).abs() < 1e-4);
    }

    #[test]
    fn pan_keys_steer_the_view_unless_typing() {
        let mut c = CameraController::default();
        assert_eq!(c.pan_dir(|k| k == KeyCode::A), vec2(-1.0, 0.0));
        assert_eq!(
            c.pan_dir(|k| k == KeyCode::Down || k == KeyCode::D),
            vec2(1.0, 1.0)
        );
        assert_eq!(c.pan_dir(|_| false), Vec2::ZERO);
        // While the rename box is open, letters are typing, not panning.
        c.typing = true;
        assert_eq!(c.pan_dir(|k| k == KeyCode::A), Vec2::ZERO);
        assert_eq!(c.pan_dir(|k| k == KeyCode::Up), Vec2::ZERO);
    }

    #[test]
    fn follow_eases_toward_target_without_overshoot() {
        let target = vec2(10.0, -4.0);
        let mut cam = Camera::new(Vec2::ZERO, 16.0);
        cam.follow(target, 0.0);
        assert_eq!(cam.center, Vec2::ZERO);
        let mut last = cam.center.distance(target);
        for _ in 0..30 {
            cam.follow(target, 1.0 / 60.0);
            let d = cam.center.distance(target);
            assert!(d < last, "follow must close the distance every frame");
            last = d;
        }
        cam.follow(target, 10.0);
        assert!(cam.center.distance(target) < 1e-3);
        assert!(cam.center.x <= target.x && cam.center.y >= target.y);
    }

    const SCREEN: Vec2 = Vec2::new(1280.0, 720.0);

    #[test]
    fn screen_world_round_trip() {
        let c = Camera::new(vec2(100.0, 50.0), 8.0);
        let p = vec2(37.5, 91.25);
        let back = c.screen_to_world(c.world_to_screen(p, SCREEN), SCREEN);
        assert!((back - p).length() < 1e-4);
    }

    /// Real screen pixels: whole numbers are pixel edges.
    fn px(v: Vec2, dpi: f32) -> Vec2 {
        v * dpi
    }

    fn whole(v: Vec2) -> bool {
        (v - v.round()).abs().max_element() < 0.01
    }

    /// Views a slow drift passes through, at every display scaling.
    fn drifting() -> impl Iterator<Item = (Camera, f32)> {
        [1.0, 1.25, 1.5, 2.0].into_iter().flat_map(|dpi| {
            [6.3, 20.0, 33.7].into_iter().flat_map(move |scale| {
                (0..200).map(move |i| {
                    let at = vec2(100.0, 90.0) + vec2(0.0137, 0.0071) * i as f32;
                    (Camera::new(at, scale).snapped(SCREEN, dpi), dpi)
                })
            })
        })
    }

    #[test]
    fn what_stands_still_never_shifts_against_its_neighbors() {
        // Every quarter texel for a few tiles: ground, trees, and houses.
        let spots: Vec<Vec2> = (0..256)
            .map(|i| vec2(97.0 + i as f32 / 64.0, 88.0 + i as f32 / 48.0))
            .collect();
        let mut first: Option<(f32, f32, Vec<Vec2>)> = None;
        for (cam, dpi) in drifting() {
            let a = px(cam.on_pixel(spots[0], SCREEN), dpi);
            let gaps: Vec<Vec2> = spots
                .iter()
                .map(|p| (px(cam.on_pixel(*p, SCREEN), dpi) - a).round())
                .collect();
            match &first {
                Some((s, d, want)) if (*s, *d) == (cam.scale, dpi) => assert_eq!(&gaps, want),
                _ => first = Some((cam.scale, dpi, gaps)),
            }
        }
    }

    #[test]
    fn things_land_on_real_pixels_close_to_where_they_belong() {
        for (cam, dpi) in drifting() {
            for p in [vec2(97.03, 88.4), vec2(101.5, 91.0), vec2(104.77, 95.2)] {
                let at = cam.on_pixel(p, SCREEN);
                assert!(whole(px(at, dpi)), "{at} at {dpi}");
                let off = px(at - cam.world_to_screen(p, SCREEN), dpi);
                assert!(off.abs().max_element() <= 0.51, "{off} pixels away");
            }
            assert!(whole(px(cam.pixel(vec2(3.3, -7.9)), dpi)));
        }
    }

    #[test]
    fn a_snapped_view_moves_by_whole_pixels() {
        for (cam, dpi) in drifting() {
            assert!(whole(px(cam.world_to_screen(Vec2::ZERO, SCREEN), dpi)));
        }
        let c = Camera::new(vec2(41.237, 17.911), 20.0);
        let moved = (c.snapped(SCREEN, 1.5).center - c.center) * c.scale * 1.5;
        assert!(moved.abs().max_element() <= 0.51, "less than a pixel");
    }

    #[test]
    fn center_maps_to_screen_middle() {
        let c = Camera::new(vec2(10.0, 20.0), 4.0);
        assert_eq!(c.world_to_screen(vec2(10.0, 20.0), SCREEN), SCREEN * 0.5);
    }

    #[test]
    fn zoom_keeps_point_under_cursor() {
        let mut c = Camera::new(vec2(128.0, 128.0), 8.0);
        let cursor = vec2(200.0, 600.0);
        let before = c.screen_to_world(cursor, SCREEN);
        c.zoom_at(cursor, 1.5, SCREEN);
        let after = c.screen_to_world(cursor, SCREEN);
        assert!((before - after).length() < 1e-3);
        assert!((c.scale - 12.0).abs() < 1e-5);
    }

    #[test]
    fn zoom_is_clamped() {
        let mut c = Camera::new(Vec2::ZERO, 8.0);
        for _ in 0..100 {
            c.zoom_at(Vec2::ZERO, 2.0, SCREEN);
        }
        assert_eq!(c.scale, MAX_SCALE);
        for _ in 0..100 {
            c.zoom_at(Vec2::ZERO, 0.5, SCREEN);
        }
        assert_eq!(c.scale, MIN_SCALE);
    }

    #[test]
    fn drag_moves_content_with_cursor() {
        let mut c = Camera::new(vec2(50.0, 50.0), 10.0);
        let p = vec2(55.0, 52.0);
        let s0 = c.world_to_screen(p, SCREEN);
        c.drag_by(vec2(30.0, -20.0));
        let s1 = c.world_to_screen(p, SCREEN);
        assert!((s1 - s0 - vec2(30.0, -20.0)).length() < 1e-3);
    }

    const WORLD: Vec2 = Vec2::new(256.0, 256.0);

    fn inside_world(c: &Camera, screen: Vec2) -> bool {
        let (min, max) = c.visible_world(screen);
        let eps = 1e-3;
        min.x >= -eps && min.y >= -eps && max.x <= WORLD.x + eps && max.y <= WORLD.y + eps
    }

    #[test]
    fn the_view_stops_at_the_edge_of_the_world() {
        for start in [
            vec2(-10.0, 300.0),
            vec2(0.0, 0.0),
            vec2(256.0, 128.0),
            vec2(3.0, 250.0),
        ] {
            let mut c = Camera::new(start, 8.0);
            c.clamp_to(WORLD, SCREEN);
            assert!(
                inside_world(&c, SCREEN),
                "from {start}: {:?}",
                c.visible_world(SCREEN)
            );
            assert_eq!(c.scale, 8.0, "panning alone keeps the zoom");
        }
    }

    #[test]
    fn zooming_out_stops_when_the_world_fills_the_screen() {
        let screen = vec2(3840.0, 2161.0);
        let mut c = Camera::new(vec2(128.0, 128.0), MIN_SCALE);
        c.clamp_to(WORLD, screen);
        assert!(inside_world(&c, screen), "{:?}", c.visible_world(screen));
        let (min, max) = c.visible_world(screen);
        assert!(
            (max.x - min.x - WORLD.x).abs() < 1e-2 || (max.y - min.y - WORLD.y).abs() < 1e-2,
            "fully zoomed out, the world just fills the screen one way"
        );
    }

    #[test]
    fn a_view_well_inside_the_world_is_left_alone() {
        let mut c = Camera::new(vec2(128.0, 120.0), 16.0);
        c.clamp_to(WORLD, SCREEN);
        assert_eq!((c.center, c.scale), (vec2(128.0, 120.0), 16.0));
    }
}
