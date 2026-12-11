//! Frame pacing: 60 FPS focused, 5 FPS unfocused, no rendering when minimized.
//!
//! The simulation is driven from the same loop, so even when rendering is
//! paused the loop keeps pumping at the background rate and the sim keeps
//! ticking.

use std::time::{Duration, Instant};

use macroquad::input::utils::{register_input_subscriber, repeat_all_miniquad_input};
use macroquad::miniquad::EventHandler;

use crate::platform;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowState {
    Focused,
    Unfocused,
    Minimized,
    /// Living on the desktop at this many frames per second.
    Wallpaper(u32),
    /// On the desktop but hidden behind a window, or drawing paused from
    /// the tray: the world keeps living, nothing is drawn.
    Hidden,
}

impl WindowState {
    pub fn frame_interval(self) -> Duration {
        match self {
            WindowState::Focused => Duration::from_micros(1_000_000 / 60),
            WindowState::Unfocused | WindowState::Minimized => Duration::from_millis(200),
            WindowState::Wallpaper(fps) => Duration::from_micros(1_000_000 / u64::from(fps.max(1))),
            WindowState::Hidden => Duration::from_millis(200),
        }
    }

    pub fn renders(self) -> bool {
        !matches!(self, WindowState::Minimized | WindowState::Hidden)
    }
}

/// Receives miniquad's window events. On every desktop backend miniquad
/// reports focus loss as `window_minimized_event` and focus gain as
/// `window_restored_event`, so this tracks focus, not iconification.
struct FocusTracker {
    focused: bool,
}

impl EventHandler for FocusTracker {
    fn update(&mut self) {}
    fn draw(&mut self) {}
    fn window_minimized_event(&mut self) {
        self.focused = false;
    }
    fn window_restored_event(&mut self) {
        self.focused = true;
    }
}

pub struct FramePacer {
    subscriber: usize,
    tracker: FocusTracker,
    frame_start: Instant,
    state: WindowState,
}

impl FramePacer {
    pub fn new() -> Self {
        Self {
            subscriber: register_input_subscriber(),
            tracker: FocusTracker { focused: true },
            frame_start: Instant::now(),
            state: WindowState::Focused,
        }
    }

    /// Call once at the top of each frame, before drawing.
    pub fn begin_frame(&mut self) -> WindowState {
        self.frame_start = Instant::now();
        repeat_all_miniquad_input(&mut self.tracker, self.subscriber);
        self.state = if platform::is_minimized() {
            WindowState::Minimized
        } else if platform::is_focused().unwrap_or(self.tracker.focused) {
            WindowState::Focused
        } else {
            WindowState::Unfocused
        };
        self.state
    }

    /// Call after drawing and before `next_frame().await`. Sleeps off the rest
    /// of the frame budget. Vsync usually caps the focused case already; the
    /// sleep covers high-refresh monitors and drivers that ignore vsync.
    pub fn end_frame(&self) {
        let budget = self.state.frame_interval();
        let spent = self.frame_start.elapsed();
        if let Some(rest) = budget.checked_sub(spent) {
            // Leave ~1 ms for the swap so the focused case does not miss vsync.
            let rest = if self.state == WindowState::Focused {
                rest.saturating_sub(Duration::from_millis(1))
            } else {
                rest
            };
            if !rest.is_zero() {
                std::thread::sleep(rest);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wallpaper_runs_at_its_own_rate() {
        assert_eq!(
            WindowState::Wallpaper(15).frame_interval(),
            Duration::from_micros(66_666)
        );
        assert_eq!(
            WindowState::Wallpaper(5).frame_interval(),
            Duration::from_millis(200)
        );
        // Zero would spin; treat it as one frame a second.
        assert_eq!(
            WindowState::Wallpaper(0).frame_interval(),
            Duration::from_secs(1)
        );
        assert!(WindowState::Wallpaper(15).renders());
    }

    #[test]
    fn hidden_keeps_the_world_ticking_without_drawing() {
        assert!(!WindowState::Hidden.renders());
        assert_eq!(
            WindowState::Hidden.frame_interval(),
            Duration::from_millis(200)
        );
    }

    #[test]
    fn existing_rates_are_unchanged() {
        assert_eq!(
            WindowState::Focused.frame_interval(),
            Duration::from_micros(16_666)
        );
        assert!(WindowState::Unfocused.renders());
        assert!(!WindowState::Minimized.renders());
    }
}
