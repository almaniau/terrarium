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
