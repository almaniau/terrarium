//! Probe: can the game window live behind the desktop icons on this
//! machine, and come back as a normal window? Windows only.
//!
//! Run: `cargo run --release -p terrarium --example wallpaper_probe`
//!
//! It opens a small window, logs the desktop's shell windows, parents the
//! window behind the icons for a few seconds while painting a known color,
//! samples a few uncovered screen pixels to see that color, then restores
//! the window and the wallpaper and exits. It prints a report.
//!
//! Window captures do not include OpenGL output, so to see it with your own
//! eyes run with `--hold 12`: each attempt stays up 12 seconds with its
//! name in large letters; press Win+D to show the desktop and look.

#[cfg(not(windows))]
fn main() {
    eprintln!("wallpaper_probe: Windows only");
}

#[cfg(windows)]
fn main() {
    macroquad::Window::from_config(
        macroquad::prelude::Conf {
            window_title: "Terrarium wallpaper probe".into(),
            window_width: 640,
            window_height: 360,
            high_dpi: true,
            ..Default::default()
        },
        probe::run(),
    );
}

#[cfg(windows)]
mod probe {
    use std::ptr::null_mut;
    use std::time::{Duration, Instant};

    use macroquad::prelude::*;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetPixel,
        ReleaseDC, SelectObject,
    };
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    /// The color painted while behind the icons.
    const PROBE: (u8, u8, u8) = (255, 0, 255);

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn class_of(h: HWND) -> String {
        let mut buf = [0u16; 128];
        // SAFETY: buffer and length match.
        let n = unsafe { GetClassNameW(h, buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }

    unsafe extern "system" fn first_visible(h: HWND, out: LPARAM) -> i32 {
        // SAFETY: `out` points at the HWND slot passed by `own_hwnd`.
        unsafe {
            if IsWindowVisible(h) != 0 {
                *(out as *mut HWND) = h;
                return 0;
            }
        }
        1
    }

    fn own_hwnd() -> HWND {
        let mut h: HWND = null_mut();
        // SAFETY: the callback writes one HWND through the pointer.
        unsafe {
            EnumThreadWindows(
                GetCurrentThreadId(),
                Some(first_visible),
                &mut h as *mut HWND as LPARAM,
            )
        };
        h
    }

    struct Shell {
        progman: HWND,
        defview_parent: HWND,
        /// Top-level WorkerW after the icons' host (classic layout).
        classic_workerw: HWND,
        /// WorkerW inside Progman (Windows 11 24H2 and later).
        child_workerw: HWND,
    }

    unsafe extern "system" fn find_defview(h: HWND, out: LPARAM) -> i32 {
        // SAFETY: `out` points at the Shell being filled by `shell`.
        unsafe {
            let dv = w("SHELLDLL_DefView");
            if !FindWindowExW(h, null_mut(), dv.as_ptr(), std::ptr::null()).is_null() {
                let s = &mut *(out as *mut Shell);
                s.defview_parent = h;
                let ww = w("WorkerW");
                s.classic_workerw = FindWindowExW(null_mut(), h, ww.as_ptr(), std::ptr::null());
            }
        }
        1
    }

    fn shell() -> Shell {
        let mut s = Shell {
            progman: null_mut(),
            defview_parent: null_mut(),
            classic_workerw: null_mut(),
            child_workerw: null_mut(),
        };
        // SAFETY: plain Win32 calls with valid, NUL-terminated strings.
        unsafe {
            let pm = w("Progman");
            s.progman = FindWindowW(pm.as_ptr(), std::ptr::null());
            // Ask Explorer to create the WorkerW that sits behind the icons.
            let mut res = 0usize;
            SendMessageTimeoutW(s.progman, 0x052C, 0xD, 0x1, SMTO_NORMAL, 1000, &mut res);
            SendMessageTimeoutW(s.progman, 0x052C, 0, 0, SMTO_NORMAL, 1000, &mut res);
            EnumWindows(Some(find_defview), &mut s as *mut Shell as LPARAM);
            let ww = w("WorkerW");
            s.child_workerw = FindWindowExW(s.progman, null_mut(), ww.as_ptr(), std::ptr::null());
        }
        s
    }

    fn screen_rect() -> RECT {
        // SAFETY: no pointer arguments.
        unsafe {
            RECT {
                left: 0,
                top: 0,
                right: GetSystemMetrics(SM_CXSCREEN),
                bottom: GetSystemMetrics(SM_CYSCREEN),
            }
        }
    }

    /// Put `me` inside `parent`, borderless, covering the primary monitor,
    /// below `below` when given. `layered` adds WS_EX_LAYERED at full
    /// opacity: on Windows 11 24H2 and later Progman has no redirection
    /// bitmap, and plain child windows inside it may never reach the screen.
    fn attach(me: HWND, parent: HWND, below: HWND, layered: bool) -> bool {
        let r = screen_rect();
        // SAFETY: valid window handles; style bits are plain integers.
        unsafe {
            let style = GetWindowLongPtrW(me, GWL_STYLE);
            let style = (style & !((WS_OVERLAPPEDWINDOW | WS_POPUP) as isize)) | WS_CHILD as isize;
            SetWindowLongPtrW(me, GWL_STYLE, style);
            if layered {
                let ex = GetWindowLongPtrW(me, GWL_EXSTYLE) | WS_EX_LAYERED as isize;
                SetWindowLongPtrW(me, GWL_EXSTYLE, ex);
                SetLayeredWindowAttributes(me, 0, 255, LWA_ALPHA);
            }
            if SetParent(me, parent).is_null() {
                return false;
            }
            // Parent client coordinates start at the virtual screen origin.
            let (vx, vy) = (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
            );
            let after = if below.is_null() { HWND_BOTTOM } else { below };
            SetWindowPos(
                me,
                after,
                r.left - vx,
                r.top - vy,
                r.right - r.left,
                r.bottom - r.top,
                SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_NOACTIVATE,
            ) != 0
        }
    }

    fn detach(me: HWND) -> bool {
        // SAFETY: valid window handle.
        unsafe {
            SetParent(me, null_mut());
            let ex = GetWindowLongPtrW(me, GWL_EXSTYLE) & !(WS_EX_LAYERED as isize);
            SetWindowLongPtrW(me, GWL_EXSTYLE, ex);
            let style = GetWindowLongPtrW(me, GWL_STYLE);
            let style = (style & !(WS_CHILD as isize)) | WS_OVERLAPPEDWINDOW as isize;
            SetWindowLongPtrW(me, GWL_STYLE, style);
            SetWindowPos(
                me,
                HWND_TOP,
                120,
                120,
                640,
                360,
                SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
            GetParent(me).is_null() && IsWindowVisible(me) != 0
        }
    }

    /// Scan the primary monitor for points where the desktop (not another
    /// app's window) is on top; count them and those showing the probe color.
    fn sample(me: HWND) -> (u32, u32) {
        let r = screen_rect();
        let (mut open, mut hits) = (0, 0);
        // SAFETY: the screen DC is released before returning.
        unsafe {
            let dc = GetDC(null_mut());
            for gy in 1..12 {
                for gx in 1..16 {
                    let p = POINT {
                        x: r.right * gx / 16,
                        y: r.bottom * gy / 12,
                    };
                    let top = GetAncestor(WindowFromPoint(p), GA_ROOT);
                    let c = class_of(top);
                    let desktop = top == GetAncestor(me, GA_ROOT)
                        || matches!(c.as_str(), "Progman" | "WorkerW");
                    if !desktop {
                        continue;
                    }
                    open += 1;
                    let px = GetPixel(dc, p.x, p.y);
                    let (r8, g8, b8) = (px & 0xFF, (px >> 8) & 0xFF, (px >> 16) & 0xFF);
                    let near = |a: u32, b: u8| a.abs_diff(u32::from(b)) < 24;
                    if near(r8, PROBE.0) && near(g8, PROBE.1) && near(b8, PROBE.2) {
                        hits += 1;
                    }
                }
            }
            ReleaseDC(null_mut(), dc);
        }
        (open, hits)
    }

    fn is_probe(px: u32) -> bool {
        let (r8, g8, b8) = (px & 0xFF, (px >> 8) & 0xFF, (px >> 16) & 0xFF);
        let near = |a: u32, b: u8| a.abs_diff(u32::from(b)) < 24;
        near(r8, PROBE.0) && near(g8, PROBE.1) && near(b8, PROBE.2)
    }

    /// Render the desktop window (wallpaper layer plus icons) into memory,
    /// whatever covers it on screen, and count grid points showing the probe
    /// color. Only pixel counts leave this function.
    fn desktop_render(progman: HWND) -> (u32, u32) {
        render_of(progman, "desktop")
    }

    fn render_of(target: HWND, label: &str) -> (u32, u32) {
        let r = screen_rect();
        let (mut points, mut hits) = (0, 0);
        // SAFETY: every GDI object created here is selected out and deleted.
        unsafe {
            let screen = GetDC(null_mut());
            let mem = CreateCompatibleDC(screen);
            let bmp = CreateCompatibleBitmap(screen, r.right, r.bottom);
            let old = SelectObject(mem, bmp);
            let ok = PrintWindow(target, mem, 2) != 0; // PW_RENDERFULLCONTENT
            let mut colors: std::collections::BTreeMap<u32, u32> = Default::default();
            if ok {
                for gy in 1..12 {
                    for gx in 1..16 {
                        points += 1;
                        let px = GetPixel(mem, r.right * gx / 16, r.bottom * gy / 12);
                        *colors.entry(px & 0xF0F0F0).or_default() += 1;
                        if is_probe(px) {
                            hits += 1;
                        }
                    }
                }
            }
            let mut top: Vec<_> = colors.into_iter().collect();
            top.sort_by_key(|c| std::cmp::Reverse(c.1));
            top.truncate(3);
            let top: Vec<String> = top.iter().map(|(c, n)| format!("{c:06X}x{n}")).collect();
            println!(
                "  render {label}: printwindow={ok} top colors {}",
                top.join(" ")
            );
            SelectObject(mem, old);
            DeleteObject(bmp);
            DeleteDC(mem);
            ReleaseDC(null_mut(), screen);
        }
        (points, hits)
    }

    fn restore_wallpaper() {
        let mut path = [0u16; 520];
        // SAFETY: buffer length in characters matches the call.
        unsafe {
            if SystemParametersInfoW(
                SPI_GETDESKWALLPAPER,
                path.len() as u32,
                path.as_mut_ptr().cast(),
                0,
            ) != 0
            {
                SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, path.as_mut_ptr().cast(), 0);
            }
        }
    }

    async fn frames(secs: f32, color: Color, label: &str) {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs_f32(secs) {
            clear_background(color);
            let x = (get_time() as f32 * 200.0) % screen_width();
            draw_rectangle(x, 0.0, 40.0, screen_height(), WHITE);
            let left = secs - t.elapsed().as_secs_f32();
            let text = format!("{label}  ({left:.0} s)");
            draw_text(
                &text,
                screen_width() * 0.3,
                screen_height() * 0.5,
                64.0,
                BLACK,
            );
            next_frame().await;
        }
    }

    fn hold_seconds() -> f32 {
        let args: Vec<String> = std::env::args().collect();
        args.iter()
            .position(|a| a == "--hold")
            .and_then(|i| args.get(i + 1))
            .and_then(|v| v.parse().ok())
            .unwrap_or(3.0)
    }

    pub async fn run() {
        let magenta = Color::from_rgba(PROBE.0, PROBE.1, PROBE.2, 255);
        frames(1.0, DARKGREEN, "starting").await;
        let me = own_hwnd();
        let s = shell();
        println!("own window      {:?} ({})", me, class_of(me));
        println!("Progman         {:?}", s.progman);
        println!(
            "icons host      {:?} ({})",
            s.defview_parent,
            class_of(s.defview_parent)
        );
        println!("classic WorkerW {:?}", s.classic_workerw);
        println!("child WorkerW   {:?}", s.child_workerw);

        let dv = w("SHELLDLL_DefView");
        // SAFETY: valid strings; a null result is handled below.
        let defview =
            unsafe { FindWindowExW(s.progman, null_mut(), dv.as_ptr(), std::ptr::null()) };
        let mut attempts: Vec<(&str, HWND, HWND, bool)> = Vec::new();
        if !s.classic_workerw.is_null() {
            attempts.push(("classic WorkerW", s.classic_workerw, null_mut(), false));
        }
        if !defview.is_null() {
            attempts.push(("layered, Progman below icons", s.progman, defview, true));
        }
        if !s.child_workerw.is_null() {
            attempts.push((
                "layered, WorkerW in Progman",
                s.child_workerw,
                null_mut(),
                true,
            ));
            attempts.push(("WorkerW in Progman", s.child_workerw, null_mut(), false));
        }
        if !defview.is_null() {
            attempts.push(("Progman below icons", s.progman, defview, false));
        }
        let total = attempts.len();
        let mut verdict = "none worked";
        let hold = hold_seconds();
        for (i, (name, parent, below, layered)) in attempts.into_iter().enumerate() {
            let ok = attach(me, parent, below, layered);
            println!(
                ">>> Attempt {} of {total} running: look at your desktop now (Win+D)",
                i + 1
            );
            use std::io::Write as _;
            let _ = std::io::stdout().flush();
            frames(hold, magenta, &format!("Attempt {}: {name}", i + 1)).await;
            // SAFETY: valid handle.
            let parent_now = unsafe { GetParent(me) };
            let (open, hits) = sample(me);
            let (points, rendered) = desktop_render(s.progman);
            render_of(me, "own window");
            println!(
                "attempt {name:<28} attach={ok} parent_ok={} uncovered_points={open} probe_color_seen={hits} desktop_render={rendered}/{points} fps={}",
                parent_now == parent,
                get_fps()
            );
            if ok && (hits > 0 || rendered > points / 2) {
                verdict = name;
                break;
            }
            detach(me);
            frames(0.5, DARKGREEN, "between attempts").await;
        }
        let back = detach(me);
        frames(2.0, DARKGREEN, "back to a normal window").await;
        restore_wallpaper();
        println!("restored to a normal window: {back}  fps={}", get_fps());
        println!("verdict: {verdict}");
        std::process::exit(0);
    }
}
