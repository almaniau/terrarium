//! Player settings kept next to the save as `settings.ron`.
//!
//! A missing file means defaults. A file that cannot be read also means
//! defaults, with a note for the player, and is left untouched so a hand
//! edit is not lost.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Where the game shows itself at startup.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartMode {
    /// Behind the desktop icons, as a living wallpaper.
    #[default]
    Wallpaper,
    /// A normal window.
    Window,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub start_in: StartMode,
    /// Global hotkey that switches between wallpaper and play, such as
    /// `Ctrl+Alt+T`.
    pub hotkey: String,
    /// Frame rate while living on the desktop.
    pub wallpaper_fps: u32,
    /// Frame rate on the desktop while running on battery.
    pub battery_fps: u32,
    /// Start with the computer. Off unless the player turns it on.
    pub autostart: bool,
}

pub const DEFAULT_HOTKEY: &str = "Ctrl+Alt+T";
pub const MAX_FPS: u32 = 60;

impl Default for Settings {
    fn default() -> Self {
        todo!()
    }
}

impl Settings {
    /// Clamp rates into range and replace an unusable hotkey with the
    /// default.
    pub fn sanitized(self) -> Self {
        todo!()
    }

    pub fn from_ron(_text: &str) -> Result<Self, String> {
        todo!()
    }

    pub fn to_ron(&self) -> String {
        todo!()
    }

    /// The settings at `path`, plus a note for the player when the file was
    /// there but could not be used.
    pub fn load(_path: &Path) -> (Self, Option<String>) {
        todo!()
    }

    pub fn save(&self, _path: &Path) -> std::io::Result<()> {
        todo!()
    }

    /// Desktop frame rate, lower on battery.
    pub fn wallpaper_rate(&self, _on_battery: bool) -> u32 {
        todo!()
    }

    pub fn parsed_hotkey(&self) -> Hotkey {
        todo!()
    }
}

/// `settings.ron` beside the save file.
pub fn path_beside(save: &Path) -> PathBuf {
    save.with_file_name("settings.ron")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// `A` to `Z`, uppercase.
    Letter(char),
    /// `0` to `9`.
    Digit(u8),
    /// `F1` to `F24`.
    F(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub key: Key,
}

impl Hotkey {
    /// Parse `Ctrl+Alt+T` style text, any case, spaces allowed around `+`.
    /// Needs Ctrl, Alt, or Win, so plain typing is never captured.
    pub fn parse(_text: &str) -> Result<Self, String> {
        todo!()
    }

    /// Win32 `RegisterHotKey` modifier bits, with no-repeat set.
    pub fn modifiers(&self) -> u32 {
        todo!()
    }

    /// Win32 virtual-key code.
    pub fn vk(&self) -> u32 {
        todo!()
    }
}

impl std::fmt::Display for Hotkey {
    fn fmt(&self, _f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "terrarium-settings-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn defaults_live_on_the_desktop_with_autostart_off() {
        let s = Settings::default();
        assert_eq!(s.start_in, StartMode::Wallpaper);
        assert_eq!(s.hotkey, DEFAULT_HOTKEY);
        assert_eq!((s.wallpaper_fps, s.battery_fps), (15, 5));
        assert!(!s.autostart);
    }

    #[test]
    fn ron_round_trips() {
        let s = Settings {
            start_in: StartMode::Window,
            hotkey: "Ctrl+Shift+F9".into(),
            wallpaper_fps: 24,
            battery_fps: 4,
            autostart: true,
        };
        assert_eq!(Settings::from_ron(&s.to_ron()).unwrap(), s);
    }

    #[test]
    fn missing_fields_take_defaults() {
        let s = Settings::from_ron("(start_in: Window)").unwrap();
        assert_eq!(s.start_in, StartMode::Window);
        assert_eq!(s.hotkey, DEFAULT_HOTKEY);
        assert_eq!(s.wallpaper_fps, 15);
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(Settings::from_ron("not ron at all {").is_err());
        assert!(Settings::from_ron("(start_in: Sideways)").is_err());
    }

    #[test]
    fn sanitized_clamps_rates_and_fixes_hotkey() {
        let s = Settings {
            wallpaper_fps: 0,
            battery_fps: 99,
            hotkey: "T".into(),
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(s.wallpaper_fps, 1);
        assert_eq!(s.battery_fps, 1, "never above the desktop rate");
        assert_eq!(s.hotkey, DEFAULT_HOTKEY);
        let s = Settings {
            wallpaper_fps: 500,
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(s.wallpaper_fps, MAX_FPS);
    }

    #[test]
    fn battery_lowers_the_desktop_rate() {
        let s = Settings::default();
        assert_eq!(s.wallpaper_rate(false), 15);
        assert_eq!(s.wallpaper_rate(true), 5);
    }

    #[test]
    fn load_missing_file_gives_defaults_without_a_note() {
        let d = temp_dir("missing");
        let (s, note) = Settings::load(&d.join("settings.ron"));
        assert_eq!(s, Settings::default());
        assert!(note.is_none());
    }

    #[test]
    fn load_broken_file_gives_defaults_and_keeps_the_file() {
        let d = temp_dir("broken");
        let p = d.join("settings.ron");
        std::fs::write(&p, "(hotkey: ").unwrap();
        let (s, note) = Settings::load(&p);
        assert_eq!(s, Settings::default());
        assert!(note.is_some());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "(hotkey: ");
    }

    #[test]
    fn save_then_load_and_sanitize_on_load() {
        let d = temp_dir("save");
        let p = d.join("nested").join("settings.ron");
        let s = Settings {
            wallpaper_fps: 30,
            ..Settings::default()
        };
        s.save(&p).unwrap();
        assert_eq!(Settings::load(&p), (s, None));
        std::fs::write(&p, "(wallpaper_fps: 0)").unwrap();
        assert_eq!(Settings::load(&p).0.wallpaper_fps, 1);
    }

    #[test]
    fn settings_sit_beside_the_save() {
        assert_eq!(
            path_beside(Path::new("/a/Terrarium/world.sav")),
            Path::new("/a/Terrarium/settings.ron")
        );
    }

    #[test]
    fn parses_hotkeys() {
        let h = Hotkey::parse("Ctrl+Alt+T").unwrap();
        assert!(h.ctrl && h.alt && !h.shift && !h.win);
        assert_eq!(h.key, Key::Letter('T'));
        let h = Hotkey::parse(" win + shift + f12 ").unwrap();
        assert!(h.win && h.shift && !h.ctrl);
        assert_eq!(h.key, Key::F(12));
        let h = Hotkey::parse("control+alt+7").unwrap();
        assert_eq!(h.key, Key::Digit(7));
    }

    #[test]
    fn rejects_bad_hotkeys() {
        for bad in [
            "", "T", "Shift+T", "Ctrl+Alt", "Ctrl+T+U", "Ctrl+Ctrl+T", "Ctrl+F25", "Ctrl+F0",
            "Ctrl+Space", "Ctrl++T",
        ] {
            assert!(Hotkey::parse(bad).is_err(), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn hotkey_win32_codes() {
        let h = Hotkey::parse("Ctrl+Alt+T").unwrap();
        // MOD_ALT 1 | MOD_CONTROL 2 | MOD_NOREPEAT 0x4000
        assert_eq!(h.modifiers(), 0x4003);
        assert_eq!(h.vk(), 'T' as u32);
        let h = Hotkey::parse("Shift+Win+F1").unwrap();
        // MOD_SHIFT 4 | MOD_WIN 8 | MOD_NOREPEAT
        assert_eq!(h.modifiers(), 0x400C);
        assert_eq!(h.vk(), 0x70);
        assert_eq!(Hotkey::parse("Alt+0").unwrap().vk(), '0' as u32);
    }

    #[test]
    fn hotkey_displays_canonically() {
        let h = Hotkey::parse("t+alt+CTRL").unwrap();
        assert_eq!(h.to_string(), "Ctrl+Alt+T");
        let h = Hotkey::parse("win+shift+ctrl+alt+f3").unwrap();
        assert_eq!(h.to_string(), "Ctrl+Alt+Shift+Win+F3");
    }
}
