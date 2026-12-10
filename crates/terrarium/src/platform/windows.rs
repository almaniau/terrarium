use std::sync::atomic::{AtomicIsize, Ordering};

use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumThreadWindows, GetForegroundWindow, GetSystemMetrics, IsIconic, IsWindowVisible,
    SM_CXSCREEN, SM_CYSCREEN,
};

/// Cached handle of the game window. miniquad creates it on the main thread
/// and does not expose it, so we find it once by enumerating that thread's
/// top-level windows.
static GAME_HWND: AtomicIsize = AtomicIsize::new(0);

unsafe extern "system" fn find_visible(hwnd: HWND, out: LPARAM) -> i32 {
    // SAFETY: `out` is the address of the AtomicIsize passed by `game_hwnd`,
    // and `hwnd` is a valid window handle supplied by EnumThreadWindows.
    unsafe {
        if IsWindowVisible(hwnd) != 0 {
            (*(out as *const AtomicIsize)).store(hwnd as isize, Ordering::Relaxed);
            return 0; // stop enumeration
        }
    }
    1
}

fn game_hwnd() -> Option<HWND> {
    let cached = GAME_HWND.load(Ordering::Relaxed);
    if cached != 0 {
        return Some(cached as HWND);
    }
    // SAFETY: plain Win32 calls; the callback only writes through the pointer
    // to a static that outlives the call.
    unsafe {
        EnumThreadWindows(
            GetCurrentThreadId(),
            Some(find_visible),
            &GAME_HWND as *const AtomicIsize as LPARAM,
        );
    }
    match GAME_HWND.load(Ordering::Relaxed) {
        0 => None,
        h => Some(h as HWND),
    }
}

pub fn is_minimized() -> bool {
    // SAFETY: IsIconic accepts any HWND and returns 0 for invalid handles.
    game_hwnd().is_some_and(|h| unsafe { IsIconic(h) != 0 })
}

/// miniquad fires its "restored" event from WM_SIZE even when the window is
/// restored without activation, so focus is read from the OS instead.
pub fn is_focused() -> Option<bool> {
    // SAFETY: GetForegroundWindow has no preconditions.
    game_hwnd().map(|h| unsafe { GetForegroundWindow() } == h)
}

pub fn initial_window_size(logical_w: i32, logical_h: i32) -> (i32, i32) {
    // SAFETY: plain Win32 calls with no pointer arguments. Declaring DPI
    // awareness first makes GetDpiForSystem and GetSystemMetrics report real
    // pixels; miniquad declares the same awareness later (high_dpi), and a
    // repeated call just fails harmlessly.
    let (dpi, screen) = unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        (
            GetDpiForSystem(),
            (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)),
        )
    };
    let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
    super::fit_window(logical_w, logical_h, scale, screen)
}
