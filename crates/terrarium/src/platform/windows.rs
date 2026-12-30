use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, Ordering};

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumThreadWindows, EnumWindows, FindWindowExW, FindWindowW, GWL_EXSTYLE, GWL_STYLE,
    GetClassNameW, GetCursorPos, GetForegroundWindow, GetParent, GetSystemMetrics,
    GetWindowLongPtrW, GetWindowRect, HWND_BOTTOM, HWND_TOP, IsIconic, IsWindowVisible, IsZoomed,
    LWA_ALPHA, SM_CXSCREEN, SM_CYSCREEN, SMTO_NORMAL, SW_RESTORE, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SendMessageTimeoutW, SetForegroundWindow, SetLayeredWindowAttributes,
    SetParent, SetWindowLongPtrW, SetWindowPos, ShowWindow, WS_CHILD, WS_EX_LAYERED,
    WS_EX_TOOLWINDOW, WS_OVERLAPPEDWINDOW, WS_POPUP, WindowFromPoint,
};

use crate::desktop::{Foreground, InFront, Rect};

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

/// The window under the mouse is the game's.
pub fn mouse_is_here() -> bool {
    let mut at = POINT { x: 0, y: 0 };
    // SAFETY: `at` lives until the call returns; WindowFromPoint takes any point.
    let under = unsafe {
        if GetCursorPos(&mut at) == 0 {
            return false;
        }
        WindowFromPoint(at)
    };
    game_hwnd() == Some(under)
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

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn class_of(h: HWND) -> String {
    let mut buf = [0u16; 64];
    // SAFETY: buffer and length match.
    let n = unsafe { GetClassNameW(h, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

unsafe extern "system" fn find_classic_workerw(hwnd: HWND, out: LPARAM) -> i32 {
    let dv = wide("SHELLDLL_DefView");
    let ww = wide("WorkerW");
    // SAFETY: `out` points at the HWND slot owned by `classic_workerw`.
    unsafe {
        if !FindWindowExW(hwnd, null_mut(), dv.as_ptr(), null()).is_null() {
            *(out as *mut HWND) = FindWindowExW(null_mut(), hwnd, ww.as_ptr(), null());
            return 0;
        }
    }
    1
}

/// The desktop window to live in and the sibling to sit just below, if any.
/// Windows 11 24H2 and later keep the icons view inside Progman; older
/// builds put it in a top-level WorkerW and paint the wallpaper in the
/// WorkerW after it.
fn desktop_host() -> Option<(HWND, HWND)> {
    let pm = wide("Progman");
    let dv = wide("SHELLDLL_DefView");
    // SAFETY: plain Win32 lookups; strings outlive the calls.
    unsafe {
        let progman = FindWindowW(pm.as_ptr(), null());
        if progman.is_null() {
            return None;
        }
        // Ask Progman to create the wallpaper worker windows.
        let mut res = 0usize;
        SendMessageTimeoutW(progman, 0x052C, 0xD, 0x1, SMTO_NORMAL, 1000, &mut res);
        SendMessageTimeoutW(progman, 0x052C, 0, 0, SMTO_NORMAL, 1000, &mut res);
        let defview = FindWindowExW(progman, null_mut(), dv.as_ptr(), null());
        if !defview.is_null() {
            return Some((progman, defview));
        }
        let mut worker: HWND = null_mut();
        EnumWindows(
            Some(find_classic_workerw),
            &mut worker as *mut HWND as LPARAM,
        );
        (!worker.is_null()).then_some((worker, null_mut()))
    }
}

fn primary_rect() -> RECT {
    // SAFETY: no pointer arguments.
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    }
}

/// The window style for playing: a frameless popup, so the window can
/// cover the whole monitor like the wallpaper it came from.
fn play_style(style: isize) -> isize {
    (style & !((WS_CHILD | WS_OVERLAPPEDWINDOW) as isize)) | WS_POPUP as isize
}

/// The window style on the desktop: a child of the desktop window, with no
/// frame and no popup bit left over from playing.
fn desktop_style(style: isize) -> isize {
    (style & !((WS_OVERLAPPEDWINDOW | WS_POPUP) as isize)) | WS_CHILD as isize
}

/// Where the window goes to play: the whole primary monitor, the same
/// place it covers as the wallpaper.
fn play_rect() -> RECT {
    play_rect_for(primary_rect())
}

/// One row taller than the monitor. A window exactly the monitor's size
/// is shown by the graphics driver directly instead of through the desktop
/// compositor, and once back inside the desktop its frames no longer reach
/// the screen. The extra row is off screen and the taskbar still hides.
fn play_rect_for(monitor: RECT) -> RECT {
    RECT {
        bottom: monitor.bottom + 1,
        ..monitor
    }
}

/// Move the game window into the desktop, covering the primary monitor.
/// False when the desktop cannot host it; the window is then unchanged.
pub fn attach_to_desktop() -> bool {
    let Some(me) = game_hwnd() else {
        return false;
    };
    let Some((parent, below)) = desktop_host() else {
        return false;
    };
    let r = primary_rect();
    // SAFETY: valid window handles; style values are plain integers.
    unsafe {
        SetWindowLongPtrW(
            me,
            GWL_STYLE,
            desktop_style(GetWindowLongPtrW(me, GWL_STYLE)),
        );
        // A plain child of Progman never reaches the screen on 24H2; a
        // layered one at full opacity does.
        let ex = GetWindowLongPtrW(me, GWL_EXSTYLE) | WS_EX_LAYERED as isize;
        SetWindowLongPtrW(me, GWL_EXSTYLE, ex);
        SetLayeredWindowAttributes(me, 0, 255, LWA_ALPHA);
        if SetParent(me, parent).is_null() || GetParent(me) != parent {
            detach_from_desktop();
            return false;
        }
        let mut origin = POINT {
            x: r.left,
            y: r.top,
        };
        ScreenToClient(parent, &mut origin);
        let after = if below.is_null() { HWND_BOTTOM } else { below };
        SetWindowPos(
            me,
            after,
            origin.x,
            origin.y,
            r.right - r.left,
            r.bottom - r.top,
            SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_NOACTIVATE,
        ) != 0
    }
}

/// Bring the game window forward to play: frameless and covering the
/// primary monitor, so the wallpaper itself seems to come to the front.
/// The taskbar hides while it has focus.
pub fn detach_from_desktop() {
    let Some(me) = game_hwnd() else {
        return;
    };
    let r = play_rect();
    // SAFETY: valid window handle; style values are plain integers.
    unsafe {
        SetParent(me, null_mut());
        let ex = GetWindowLongPtrW(me, GWL_EXSTYLE) & !(WS_EX_LAYERED as isize);
        SetWindowLongPtrW(me, GWL_EXSTYLE, ex);
        SetWindowLongPtrW(me, GWL_STYLE, play_style(GetWindowLongPtrW(me, GWL_STYLE)));
        SetWindowPos(
            me,
            HWND_TOP,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            SWP_FRAMECHANGED | SWP_SHOWWINDOW,
        );
    }
    raise_window();
}

/// Restore and focus the game window.
pub fn raise_window() {
    if let Some(me) = game_hwnd() {
        // SAFETY: valid window handle.
        unsafe {
            if IsIconic(me) != 0 {
                ShowWindow(me, SW_RESTORE);
            }
            SetForegroundWindow(me);
        }
    }
}

fn kind_of(class: &str) -> InFront {
    match class {
        "Progman" | "WorkerW" => InFront::Desktop,
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" => InFront::Taskbar,
        _ => InFront::Window,
    }
}

/// Stops at the first window somebody could be working in.
unsafe extern "system" fn find_open(hwnd: HWND, out: LPARAM) -> i32 {
    // SAFETY: `out` is the bool owned by `nothing_open`, `hwnd` comes from
    // EnumWindows, and the attribute is a u32 of the size given.
    unsafe {
        let tool = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW as isize != 0;
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 || tool {
            return 1;
        }
        // An app put to sleep still says that it is visible.
        let mut cloaked = 0u32;
        let size = size_of::<u32>() as u32;
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), size);
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut r);
        let seen = cloaked == 0 && r.right > r.left && r.bottom > r.top;
        if !seen || kind_of(&class_of(hwnd)) != InFront::Window || game_hwnd() == Some(hwnd) {
            return 1;
        }
        *(out as *mut bool) = true;
    }
    0
}

/// How long ago the mouse or a key was last touched, in any program.
pub fn untouched() -> std::time::Duration {
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: `last` has its size filled in and lives until the call returns.
    let ago = unsafe {
        if GetLastInputInfo(&mut last) == 0 {
            0
        } else {
            GetTickCount().wrapping_sub(last.dwTime)
        }
    };
    std::time::Duration::from_millis(ago.into())
}

/// No window is open on any screen: they are all closed or put away.
pub fn nothing_open() -> bool {
    let mut open = false;
    // SAFETY: the callback only writes the bool while this call lasts.
    unsafe { EnumWindows(Some(find_open), &raw mut open as LPARAM) };
    !open
}

/// The window in front, or None when nothing is.
pub fn foreground() -> Option<Foreground> {
    // SAFETY: plain Win32 queries on a handle the system just gave us.
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return None;
        }
        let what = match class_of(fg).as_str() {
            _ if game_hwnd() == Some(fg) => InFront::Desktop,
            class => kind_of(class),
        };
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        GetWindowRect(fg, &mut r);
        Some(Foreground {
            rect: Rect {
                left: r.left,
                top: r.top,
                right: r.right,
                bottom: r.bottom,
            },
            maximized: IsZoomed(fg) != 0,
            what,
        })
    }
}

pub fn monitor_rect() -> Rect {
    let r = primary_rect();
    Rect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

pub fn on_battery() -> bool {
    // SAFETY: the struct is plain data written by the call.
    unsafe {
        let mut s: SYSTEM_POWER_STATUS = std::mem::zeroed();
        GetSystemPowerStatus(&mut s) != 0 && s.ACLineStatus == 0
    }
}

/// Without a parent that has a console, as when the game is double-clicked,
/// this does nothing. Output that goes to a file or a program stays there.
pub fn print_to_terminal() {
    // SAFETY: no pointers; it fails with an error code, which is fine here.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

/// Make the per-user Run entry match `enabled`: present with `command`, or
/// gone. Touches the registry only when it differs.
pub fn sync_autostart(enabled: bool, command: &str) -> Result<(), String> {
    let path = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let name = wide("Terrarium");
    // SAFETY: the key handle is opened and closed here; buffers and their
    // byte lengths match.
    unsafe {
        let mut key: HKEY = null_mut();
        let r = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            0,
            KEY_QUERY_VALUE | KEY_SET_VALUE,
            &mut key,
        );
        if r != ERROR_SUCCESS {
            return Err(format!("could not open the Run key (error {r})"));
        }
        let mut buf = [0u16; 2048];
        let mut bytes = (buf.len() * 2) as u32;
        let mut kind = 0u32;
        let present = RegQueryValueExW(
            key,
            name.as_ptr(),
            null(),
            &mut kind,
            buf.as_mut_ptr().cast(),
            &mut bytes,
        ) == ERROR_SUCCESS;
        let current = present.then(|| {
            let n = (bytes as usize / 2).min(buf.len());
            String::from_utf16_lossy(&buf[..n])
                .trim_end_matches('\0')
                .to_owned()
        });
        let r = match (enabled, current) {
            (true, Some(c)) if c == command => ERROR_SUCCESS,
            (true, _) => {
                let v = wide(command);
                RegSetValueExW(
                    key,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    v.as_ptr().cast(),
                    (v.len() * 2) as u32,
                )
            }
            (false, Some(_)) => RegDeleteValueW(key, name.as_ptr()),
            (false, None) => ERROR_SUCCESS,
        };
        RegCloseKey(key);
        if r == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!("could not update the Run key (error {r})"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{WS_CAPTION, WS_THICKFRAME, WS_VISIBLE};

    const fn has(style: isize, bits: u32) -> bool {
        style & bits as isize == bits as isize
    }

    #[test]
    fn playing_from_the_desktop_leaves_no_frame_around_the_world() {
        let on_desktop = (WS_CHILD | WS_VISIBLE) as isize;
        let s = play_style(on_desktop);
        assert!(has(s, WS_POPUP), "a popup can cover the monitor");
        assert!(!has(s, WS_CHILD), "no longer part of the desktop");
        assert!(s & WS_CAPTION as isize == 0, "no title bar");
        assert!(s & WS_THICKFRAME as isize == 0, "no resize border");
        assert!(has(s, WS_VISIBLE), "other bits are kept");
    }

    #[test]
    fn playing_covers_the_whole_monitor_like_the_wallpaper() {
        let (p, m) = (play_rect(), primary_rect());
        assert!(p.left <= m.left && p.top <= m.top && p.right >= m.right && p.bottom >= m.bottom);
        assert!(p.right > p.left && p.bottom > p.top);
    }

    #[test]
    fn the_play_window_reaches_one_row_past_the_monitor_so_the_desktop_can_show_it_again() {
        // A window exactly the size of the monitor makes the graphics driver
        // send its frames straight to the screen, and after going back into
        // the desktop they never reach it again: the plain wallpaper shows.
        let monitor = RECT {
            left: 0,
            top: 0,
            right: 3840,
            bottom: 2160,
        };
        let p = play_rect_for(monitor);
        assert_eq!((p.left, p.top, p.right), (0, 0, 3840), "edge to edge");
        assert_eq!(p.bottom, 2161, "one row past the bottom of the monitor");
    }

    #[test]
    fn going_back_to_the_desktop_drops_the_play_style() {
        let playing = play_style((WS_OVERLAPPEDWINDOW | WS_VISIBLE) as isize);
        let s = desktop_style(playing);
        assert!(has(s, WS_CHILD));
        assert!(s & WS_POPUP as isize == 0);
        assert!(s & WS_OVERLAPPEDWINDOW as isize == 0);
        assert!(has(s, WS_VISIBLE));
    }
}
