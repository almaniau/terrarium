//! Thin OS-specific helpers that macroquad does not expose.

#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod wave;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use wave::SoundOut;

use crate::desktop::{Event, Switches};
use crate::settings::Hotkey;

/// What the tray and the hotkey tell the game.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "only the Windows tray sends signals")
)]
pub enum Signal {
    Desktop(Event),
    /// Another program already owns this hotkey.
    HotkeyTaken(String),
}

/// The tray icon and global hotkey. Inert where not supported.
pub struct DesktopLink {
    #[cfg(windows)]
    tray: tray::Tray,
}

impl DesktopLink {
    pub fn start(hotkey: Hotkey, icon_rgba: Vec<u8>) -> Self {
        #[cfg(windows)]
        {
            Self {
                tray: tray::Tray::start(hotkey, icon_rgba),
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (hotkey, icon_rgba);
            Self {}
        }
    }

    pub fn poll(&self) -> Vec<Signal> {
        #[cfg(windows)]
        {
            self.tray.poll()
        }
        #[cfg(not(windows))]
        {
            Vec::new()
        }
    }

    /// Keeps the tray menu's pause entry in step.
    pub fn set_rendering_paused(&self, paused: bool) {
        #[cfg(windows)]
        self.tray.set_rendering_paused(paused);
        #[cfg(not(windows))]
        let _ = paused;
    }

    /// Keeps the ticks beside the switches in step.
    pub fn set_switches(&self, on: Switches) {
        #[cfg(windows)]
        self.tray.set_switches(on);
        #[cfg(not(windows))]
        let _ = on;
    }
}

/// The speakers. Never there where not supported.
#[cfg(not(windows))]
pub struct SoundOut;

#[cfg(not(windows))]
impl SoundOut {
    pub fn open(_rate: u32, _block: usize) -> Option<Self> {
        None
    }

    pub fn write(&mut self, _block: &[i16]) -> bool {
        false
    }

    pub fn ahead(&self) -> u32 {
        0
    }
}

/// Move the game window into the desktop. False where unsupported or when
/// the desktop refuses it.
pub fn attach_to_desktop() -> bool {
    #[cfg(windows)]
    {
        windows::attach_to_desktop()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Bring the game window back as a normal, focused window.
pub fn detach_from_desktop() {
    #[cfg(windows)]
    windows::detach_from_desktop();
}

/// Print to the terminal this was started from, if it was: on Windows a
/// program without a console of its own has to ask.
pub fn print_to_terminal() {
    #[cfg(windows)]
    windows::print_to_terminal();
}

/// Restore and focus the game window.
pub fn raise_window() {
    #[cfg(windows)]
    windows::raise_window();
}

/// True when another window hides the desktop the game lives on.
pub fn desktop_covered() -> bool {
    #[cfg(windows)]
    {
        crate::desktop::desktop_covered(windows::foreground(), windows::monitor_rect())
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// The mouse is on the game, and not on another window or screen. The last
/// place it had in the window does not tell.
pub fn mouse_is_here() -> bool {
    #[cfg(windows)]
    {
        windows::mouse_is_here()
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// Nobody has touched the mouse or the keys for `long`.
pub fn away(long: std::time::Duration) -> bool {
    #[cfg(windows)]
    {
        windows::untouched() >= long
    }
    #[cfg(not(windows))]
    {
        let _ = long;
        false
    }
}

/// True while the player is at the desktop the game lives on, and not in
/// another window. `was` is what it said before.
pub fn at_desktop(was: bool) -> bool {
    #[cfg(windows)]
    {
        crate::desktop::at_desktop(windows::foreground(), windows::nothing_open, was)
    }
    #[cfg(not(windows))]
    {
        was
    }
}

/// Start with the computer, or not, to match the settings.
pub fn sync_autostart(enabled: bool, command: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::sync_autostart(enabled, command)
    }
    #[cfg(not(windows))]
    {
        let _ = command;
        if enabled {
            Err("starting with the computer is not supported here yet".into())
        } else {
            Ok(())
        }
    }
}

pub fn on_battery() -> bool {
    #[cfg(windows)]
    {
        windows::on_battery()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// True when the game window is iconified (minimized to the taskbar/dock).
///
/// macroquad reports focus loss and minimize through the same event on
/// Windows, so the frame pacer asks the OS directly. On platforms without an
/// implementation this returns `false`, and the pacer falls back to the
/// unfocused frame rate.
pub fn is_minimized() -> bool {
    #[cfg(windows)]
    {
        windows::is_minimized()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Focus as reported by the OS, or `None` where we rely on miniquad's
/// focus events instead.
pub fn is_focused() -> Option<bool> {
    #[cfg(windows)]
    {
        windows::is_focused()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Initial window size in physical pixels for a design size given in
/// logical (100% scale) pixels. On Windows the window is created in physical
/// pixels, so without this a 1280x720 window is tiny on a 4K display. The
/// result is capped to 80% of the screen. Elsewhere the OS scales for us.
pub fn initial_window_size(logical_w: i32, logical_h: i32) -> (i32, i32) {
    #[cfg(windows)]
    {
        windows::initial_window_size(logical_w, logical_h)
    }
    #[cfg(not(windows))]
    {
        (logical_w, logical_h)
    }
}

/// Scale `(w, h)` by `scale`, then shrink (keeping aspect) to fit 80% of
/// `screen`. Never returns less than the logical size's half.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "only the Windows backend sizes windows itself")
)]
pub fn fit_window(w: i32, h: i32, scale: f32, screen: (i32, i32)) -> (i32, i32) {
    let (mut fw, mut fh) = (w as f32 * scale.max(1.0), h as f32 * scale.max(1.0));
    if screen.0 > 0 && screen.1 > 0 {
        let fit = (screen.0 as f32 * 0.8 / fw)
            .min(screen.1 as f32 * 0.8 / fh)
            .min(1.0);
        fw *= fit;
        fh *= fit;
    }
    ((fw as i32).max(w / 2), (fh as i32).max(h / 2))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// macroquad frees the mouse every frame "so it stays grabbed", and on
    /// Windows that frees it for every program: a game on top of the
    /// wallpaper could not hold its own mouse lock. Our copy of miniquad
    /// only frees a mouse this game grabbed, so it must be the one built.
    #[test]
    fn the_window_layer_is_our_copy_that_leaves_other_games_mouse_lock_alone() {
        let lock = include_str!("../../../../Cargo.lock").replace("\r\n", "\n");
        let entry = lock
            .split("\n\n")
            .find(|e| e.contains("name = \"miniquad\""))
            .expect("miniquad is in Cargo.lock");
        assert!(
            !entry.contains("source ="),
            "built from crates.io, not vendor/miniquad:\n{entry}"
        );
    }

    #[test]
    fn scales_with_dpi_and_fits_screen() {
        assert_eq!(fit_window(1280, 720, 1.5, (3840, 2160)), (1920, 1080));
        assert_eq!(fit_window(1280, 720, 1.0, (1920, 1080)), (1280, 720));
        // 4K at 300%: capped to 80% of the screen, aspect kept.
        assert_eq!(fit_window(1280, 720, 3.0, (3840, 2160)), (3072, 1728));
        // Small screen: shrink to fit.
        assert_eq!(fit_window(1280, 720, 1.0, (1366, 768)), (1092, 614));
    }
}
