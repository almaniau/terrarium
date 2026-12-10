//! Thin OS-specific helpers that macroquad does not expose.

#[cfg(windows)]
mod windows;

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
