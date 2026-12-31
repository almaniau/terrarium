//! Tray icon and global hotkey, on a thread of their own so they answer
//! even while the game only draws a few frames a second.

use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::Signal;
use crate::desktop::{Event, Switches, tray_menu};
use crate::settings::Hotkey;

const WM_TRAY: u32 = WM_APP + 1;
const HOTKEY_ID: i32 = 1;
const ICON_ID: u32 = 1;

struct Ctx {
    tx: Sender<Signal>,
    paused: Arc<AtomicBool>,
    needs: Arc<AtomicBool>,
    sound: Arc<AtomicBool>,
    desktop_sound: Arc<AtomicBool>,
    music: Arc<AtomicBool>,
    icon: HICON,
    taskbar_created: u32,
}

thread_local! {
    static CTX: std::cell::RefCell<Option<Ctx>> = const { std::cell::RefCell::new(None) };
}

pub struct Tray {
    rx: Receiver<Signal>,
    hwnd: Arc<AtomicIsize>,
    paused: Arc<AtomicBool>,
    needs: Arc<AtomicBool>,
    sound: Arc<AtomicBool>,
    desktop_sound: Arc<AtomicBool>,
    music: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Tray {
    pub fn start(hotkey: Hotkey, icon_rgba: Vec<u8>) -> Self {
        let (tx, rx) = channel();
        let hwnd = Arc::new(AtomicIsize::new(0));
        let paused = Arc::new(AtomicBool::new(false));
        let off = || Arc::new(AtomicBool::new(false));
        let [needs, sound, desktop_sound, music] = [off(), off(), off(), off()];
        let (h, p) = (hwnd.clone(), paused.clone());
        let switches = [&needs, &sound, &desktop_sound, &music].map(Arc::clone);
        let thread = std::thread::Builder::new()
            .name("tray".into())
            .spawn(move || run(tx, h, p, switches, hotkey, icon_rgba))
            .ok();
        Self {
            rx,
            hwnd,
            paused,
            needs,
            sound,
            desktop_sound,
            music,
            thread,
        }
    }

    pub fn poll(&self) -> Vec<Signal> {
        self.rx.try_iter().collect()
    }

    pub fn set_rendering_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }

    pub fn set_switches(&self, on: Switches) {
        self.needs.store(on.needs, Ordering::Relaxed);
        self.sound.store(on.sound, Ordering::Relaxed);
        self.desktop_sound
            .store(on.desktop_sound, Ordering::Relaxed);
        self.music.store(on.music, Ordering::Relaxed);
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let h = self.hwnd.load(Ordering::Relaxed);
        if h != 0 {
            // SAFETY: posting to a window handle that may already be gone is
            // harmless; PostMessageW then just fails.
            unsafe { PostMessageW(h as HWND, WM_CLOSE, 0, 0) };
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn run(
    tx: Sender<Signal>,
    hwnd_out: Arc<AtomicIsize>,
    paused: Arc<AtomicBool>,
    [needs, sound, desktop_sound, music]: [Arc<AtomicBool>; 4],
    hotkey: Hotkey,
    icon_rgba: Vec<u8>,
) {
    let class = wide("TerrariumTray");
    // SAFETY: standard window-class and message-loop calls on this thread;
    // every pointer passed lives until the call returns.
    unsafe {
        let hinst = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let title = wide("Terrarium tray");
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        if hwnd.is_null() {
            eprintln!("tray: could not create the tray window");
            return;
        }
        let icon = make_icon(&icon_rgba, 32);
        let taskbar_created = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        CTX.with(|c| {
            *c.borrow_mut() = Some(Ctx {
                tx: tx.clone(),
                paused,
                needs,
                sound,
                desktop_sound,
                music,
                icon,
                taskbar_created,
            })
        });
        add_icon(hwnd, icon);
        if RegisterHotKey(hwnd, HOTKEY_ID, hotkey.modifiers(), hotkey.vk()) == 0 {
            let _ = tx.send(Signal::HotkeyTaken(hotkey.to_string()));
        }
        hwnd_out.store(hwnd as isize, Ordering::Relaxed);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if !icon.is_null() {
            DestroyIcon(icon);
        }
    }
}

/// SAFETY: `hwnd` is the tray window; `icon` may be null.
unsafe fn add_icon(hwnd: HWND, icon: HICON) {
    // SAFETY: the struct is plain data, fully initialized before the call.
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = ICON_ID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        nid.hIcon = if icon.is_null() {
            LoadIconW(null_mut(), IDI_APPLICATION)
        } else {
            icon
        };
        let tip = wide("Terrarium");
        nid.szTip[..tip.len()].copy_from_slice(&tip);
        Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

/// SAFETY: `hwnd` is the tray window.
unsafe fn remove_icon(hwnd: HWND) {
    // SAFETY: as above.
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = ICON_ID;
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

/// A `size` x `size` icon from RGBA pixels, alpha kept. Null on failure.
fn make_icon(rgba: &[u8], size: i32) -> HICON {
    if rgba.len() != (size * size * 4) as usize {
        return null_mut();
    }
    // SAFETY: the DIB section is size*size*4 bytes and we write exactly
    // that many; GDI objects are deleted after the icon copies them.
    unsafe {
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let mut bits: *mut std::ffi::c_void = null_mut();
        let color = CreateDIBSection(null_mut(), &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if color.is_null() || bits.is_null() {
            return null_mut();
        }
        let out = std::slice::from_raw_parts_mut(bits as *mut u8, rgba.len());
        for (dst, src) in out
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(rgba.as_chunks::<4>().0)
        {
            *dst = [src[2], src[1], src[0], src[3]];
        }
        let mask_bits = vec![0u8; (size * size / 8) as usize];
        let mask = CreateBitmap(size, size, 1, 1, mask_bits.as_ptr().cast());
        let info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = CreateIconIndirect(&info);
        DeleteObject(color);
        DeleteObject(mask);
        icon
    }
}

fn send(event: Event) {
    CTX.with(|c| {
        if let Some(ctx) = c.borrow().as_ref() {
            let _ = ctx.tx.send(Signal::Desktop(event));
        }
    });
}

/// SAFETY: `hwnd` is the tray window.
unsafe fn show_menu(hwnd: HWND) {
    let (paused, switches) = CTX.with(|c| {
        c.borrow()
            .as_ref()
            .map_or((false, Switches::default()), |x| {
                let on = |b: &AtomicBool| b.load(Ordering::Relaxed);
                let switches = Switches {
                    needs: on(&x.needs),
                    sound: on(&x.sound),
                    desktop_sound: on(&x.desktop_sound),
                    music: on(&x.music),
                };
                (on(&x.paused), switches)
            })
    });
    let items = tray_menu(paused, switches);
    // SAFETY: menu handles are created and destroyed here; label buffers
    // outlive the AppendMenuW calls.
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        for (i, item) in items.iter().enumerate() {
            let text = wide(item.label);
            let tick = if item.ticked { MF_CHECKED } else { 0 };
            AppendMenuW(menu, MF_STRING | tick, i + 1, text.as_ptr());
        }
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        // Without this the menu does not close when clicking elsewhere.
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            hwnd,
            null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        if let Some(item) = usize::try_from(cmd)
            .ok()
            .and_then(|c| c.checked_sub(1))
            .and_then(|i| items.get(i))
        {
            send(item.event);
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (icon, taskbar_created) = CTX.with(|c| {
        c.borrow()
            .as_ref()
            .map_or((null_mut(), 0), |x| (x.icon, x.taskbar_created))
    });
    // SAFETY: called by the system with this thread's tray window.
    unsafe {
        match msg {
            WM_HOTKEY if wp == HOTKEY_ID as usize => {
                send(Event::Hotkey);
                0
            }
            WM_TRAY => {
                match (lp & 0xFFFF) as u32 {
                    WM_LBUTTONUP => send(Event::TrayPlay),
                    WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
                    _ => {}
                }
                0
            }
            WM_CLOSE => {
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                remove_icon(hwnd);
                UnregisterHotKey(hwnd, HOTKEY_ID);
                PostQuitMessage(0);
                0
            }
            // Explorer restarted: the tray is new and empty.
            m if m != 0 && m == taskbar_created => {
                add_icon(hwnd, icon);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
