//! The living desktop: whether the world is the wallpaper or a window you
//! play in, and when the wallpaper is hidden behind other windows.
#![cfg_attr(
    not(windows),
    allow(
        dead_code,
        reason = "the tray, hotkey, and cover checks are Windows-only for now"
    )
)]

use crate::settings::StartMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Behind the desktop icons; no input.
    Wallpaper,
    /// Focused and taking input: full screen when it came from the
    /// desktop, a normal window when started as one.
    Play,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The global hotkey.
    Hotkey,
    /// Esc with nothing else on screen to close.
    Escape,
    /// Tray menu: Play.
    TrayPlay,
    /// Tray menu: pause or resume drawing (the world keeps living).
    TrayToggleRendering,
    /// Tray menu: whether the town ever needs anything.
    TrayToggleNeeds,
    /// Tray menu: sound while playing.
    TrayToggleSound,
    /// Tray menu: sound as the wallpaper too.
    TrayToggleDesktopSound,
    /// Tray menu: background songs, and another one.
    TrayToggleMusic,
    TrayNextSong,
    /// Tray menu: Quit.
    TrayQuit,
    /// The window's close button.
    CloseRequested,
    /// The window could not be placed on the desktop.
    AttachFailed,
}

/// What the platform layer has to do after an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    /// Move the window into the desktop.
    Attach,
    /// Bring the window forward full screen and focus it.
    Detach,
    /// Already a window: bring it to the front.
    Raise,
    /// Switch the needs of the town, and remember it.
    ToggleNeeds,
    /// Switch the sound, and remember it.
    ToggleSound,
    /// Switch the sound of the wallpaper, and remember it.
    ToggleDesktopSound,
    /// Switch the music, and remember it.
    ToggleMusic,
    /// Play another song.
    NextSong,
    /// Save and exit.
    Quit,
}

#[derive(Clone, Debug)]
pub struct ModeMachine {
    mode: Mode,
    wallpaper_ok: bool,
    rendering_paused: bool,
    /// Play was opened from the desktop, so Esc and close go back there.
    from_wallpaper: bool,
}

impl ModeMachine {
    /// The machine and the effect to apply at startup.
    pub fn new(start: StartMode) -> (Self, Effect) {
        let (mode, effect) = match start {
            StartMode::Wallpaper => (Mode::Wallpaper, Effect::Attach),
            StartMode::Window => (Mode::Play, Effect::None),
        };
        let m = Self {
            mode,
            wallpaper_ok: true,
            rendering_paused: false,
            from_wallpaper: false,
        };
        (m, effect)
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// False once the desktop refused the window; then the game stays a
    /// window and the hotkey only raises it.
    #[cfg(test)]
    pub fn wallpaper_ok(&self) -> bool {
        self.wallpaper_ok
    }

    pub fn rendering_paused(&self) -> bool {
        self.rendering_paused
    }

    pub fn handle(&mut self, event: Event) -> Effect {
        use Event as E;
        match (self.mode, event) {
            (_, E::TrayQuit) => Effect::Quit,
            (_, E::TrayToggleNeeds) => Effect::ToggleNeeds,
            (_, E::TrayToggleSound) => Effect::ToggleSound,
            (_, E::TrayToggleDesktopSound) => Effect::ToggleDesktopSound,
            (_, E::TrayToggleMusic) => Effect::ToggleMusic,
            (_, E::TrayNextSong) => Effect::NextSong,
            (_, E::AttachFailed) => {
                self.wallpaper_ok = false;
                self.rendering_paused = false;
                self.mode = Mode::Play;
                Effect::Raise
            }
            (Mode::Wallpaper, E::Hotkey | E::TrayPlay) => {
                self.mode = Mode::Play;
                self.rendering_paused = false;
                self.from_wallpaper = true;
                Effect::Detach
            }
            (Mode::Wallpaper, E::TrayToggleRendering) => {
                self.rendering_paused = !self.rendering_paused;
                Effect::None
            }
            (Mode::Wallpaper, E::Escape) => Effect::None,
            // The desktop has no close button; treat a stray request as quit.
            (Mode::Wallpaper, E::CloseRequested) => Effect::Quit,
            (Mode::Play, E::Hotkey) if self.wallpaper_ok => self.go_to_wallpaper(),
            (Mode::Play, E::Escape | E::CloseRequested)
                if self.wallpaper_ok && self.from_wallpaper =>
            {
                self.go_to_wallpaper()
            }
            (Mode::Play, E::CloseRequested) => Effect::Quit,
            (Mode::Play, E::Hotkey | E::TrayPlay) => Effect::Raise,
            (Mode::Play, E::Escape | E::TrayToggleRendering) => Effect::None,
        }
    }

    fn go_to_wallpaper(&mut self) -> Effect {
        self.mode = Mode::Wallpaper;
        Effect::Attach
    }
}

/// An entry of the tray menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrayItem {
    pub label: &'static str,
    pub event: Event,
    /// A switch that is on.
    pub ticked: bool,
}

/// The switches in the tray menu, as they stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Switches {
    pub needs: bool,
    pub sound: bool,
    pub desktop_sound: bool,
    pub music: bool,
}

/// Tray menu entries, top to bottom, for the current state.
pub fn tray_menu(rendering_paused: bool, on: Switches) -> [TrayItem; 8] {
    let pause = if rendering_paused {
        "Resume drawing"
    } else {
        "Pause drawing"
    };
    let item = |label, event| TrayItem {
        label,
        event,
        ticked: false,
    };
    [
        item("Play", Event::TrayPlay),
        item(pause, Event::TrayToggleRendering),
        TrayItem {
            ticked: on.needs,
            ..item("Town needs", Event::TrayToggleNeeds)
        },
        TrayItem {
            ticked: on.sound,
            ..item("Sound", Event::TrayToggleSound)
        },
        TrayItem {
            ticked: on.desktop_sound,
            ..item("Sound on the desktop", Event::TrayToggleDesktopSound)
        },
        TrayItem {
            ticked: on.music,
            ..item("Music", Event::TrayToggleMusic)
        },
        item("Next song", Event::TrayNextSong),
        item("Quit", Event::TrayQuit),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn area(&self) -> i64 {
        i64::from((self.right - self.left).max(0)) * i64::from((self.bottom - self.top).max(0))
    }
}

/// What kind of window is in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InFront {
    /// The desktop itself, or the game.
    Desktop,
    Taskbar,
    Window,
}

/// The window in front, as the platform layer sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Foreground {
    pub rect: Rect,
    pub maximized: bool,
    pub what: InFront,
}

/// Share of the monitor a window must hide before drawing stops.
pub const COVERED_SHARE: f64 = 0.95;

/// True when the front window hides (nearly) all of `monitor`, so drawing
/// the wallpaper would be wasted.
pub fn desktop_covered(front: Option<Foreground>, monitor: Rect) -> bool {
    // The desktop, the taskbar, and the game never cover the world.
    let Some(f) = front.filter(|f| f.what == InFront::Window) else {
        return false;
    };
    let overlap = Rect {
        left: f.rect.left.max(monitor.left),
        top: f.rect.top.max(monitor.top),
        right: f.rect.right.min(monitor.right),
        bottom: f.rect.bottom.min(monitor.bottom),
    };
    let share = overlap.area() as f64 / monitor.area().max(1) as f64;
    share >= COVERED_SHARE || (f.maximized && share >= 0.5)
}

/// Whether somebody is at the desktop, and not in a window on any screen.
/// `bare` tells whether no window is open, and `was` is how it was before:
/// the taskbar is in front on the way from one window to the next.
pub fn at_desktop(front: Option<Foreground>, bare: impl Fn() -> bool, was: bool) -> bool {
    match front.map(|f| f.what) {
        Some(InFront::Desktop) => true,
        Some(InFront::Window) => false,
        Some(InFront::Taskbar) => was || bare(),
        None => was,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MON: Rect = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };

    fn machine(start: StartMode) -> ModeMachine {
        ModeMachine::new(start).0
    }

    #[test]
    fn starts_where_the_settings_say() {
        let (m, e) = ModeMachine::new(StartMode::Wallpaper);
        assert_eq!((m.mode(), e), (Mode::Wallpaper, Effect::Attach));
        let (m, e) = ModeMachine::new(StartMode::Window);
        assert_eq!((m.mode(), e), (Mode::Play, Effect::None));
        assert!(m.wallpaper_ok() && !m.rendering_paused());
    }

    #[test]
    fn hotkey_toggles_between_wallpaper_and_play() {
        let mut m = machine(StartMode::Wallpaper);
        assert_eq!(m.handle(Event::Hotkey), Effect::Detach);
        assert_eq!(m.mode(), Mode::Play);
        assert_eq!(m.handle(Event::Hotkey), Effect::Attach);
        assert_eq!(m.mode(), Mode::Wallpaper);
    }

    #[test]
    fn escape_and_close_return_to_the_desktop() {
        let mut m = machine(StartMode::Wallpaper);
        m.handle(Event::Hotkey);
        assert_eq!(m.handle(Event::Escape), Effect::Attach);
        m.handle(Event::Hotkey);
        assert_eq!(m.handle(Event::CloseRequested), Effect::Attach);
        assert_eq!(m.mode(), Mode::Wallpaper);
        // Esc cannot reach the wallpaper, but if it did, nothing happens.
        assert_eq!(m.handle(Event::Escape), Effect::None);
    }

    #[test]
    fn tray_play_opens_or_raises() {
        let mut m = machine(StartMode::Wallpaper);
        assert_eq!(m.handle(Event::TrayPlay), Effect::Detach);
        assert_eq!(m.handle(Event::TrayPlay), Effect::Raise);
        assert_eq!(m.mode(), Mode::Play);
    }

    #[test]
    fn quit_only_from_the_tray_while_on_the_desktop_works() {
        let mut m = machine(StartMode::Wallpaper);
        assert_eq!(m.handle(Event::TrayQuit), Effect::Quit);
        let mut m = machine(StartMode::Window);
        assert_eq!(m.handle(Event::TrayQuit), Effect::Quit);
    }

    #[test]
    fn window_start_still_lets_the_hotkey_go_to_the_desktop() {
        let mut m = machine(StartMode::Window);
        assert_eq!(
            m.handle(Event::Escape),
            Effect::None,
            "Esc does not hide a window start"
        );
        assert_eq!(m.handle(Event::Hotkey), Effect::Attach);
        assert_eq!(m.mode(), Mode::Wallpaper);
        assert_eq!(m.handle(Event::Escape), Effect::None);
        assert_eq!(m.handle(Event::Hotkey), Effect::Detach);
        assert_eq!(
            m.handle(Event::Escape),
            Effect::Attach,
            "back where it came from"
        );
    }

    #[test]
    fn window_start_close_button_quits() {
        let mut m = machine(StartMode::Window);
        assert_eq!(m.handle(Event::CloseRequested), Effect::Quit);
    }

    #[test]
    fn refused_desktop_falls_back_to_a_window_for_good() {
        let mut m = machine(StartMode::Wallpaper);
        assert_eq!(m.handle(Event::AttachFailed), Effect::Raise);
        assert_eq!(m.mode(), Mode::Play);
        assert!(!m.wallpaper_ok());
        assert_eq!(m.handle(Event::Hotkey), Effect::Raise);
        assert_eq!(m.handle(Event::Escape), Effect::None);
        assert_eq!(m.handle(Event::CloseRequested), Effect::Quit);
        assert_eq!(m.mode(), Mode::Play);
    }

    #[test]
    fn tray_pauses_and_resumes_drawing() {
        let mut m = machine(StartMode::Wallpaper);
        assert_eq!(m.handle(Event::TrayToggleRendering), Effect::None);
        assert!(m.rendering_paused());
        // Opening the game to play resumes drawing.
        m.handle(Event::Hotkey);
        assert!(!m.rendering_paused());
        m.handle(Event::TrayToggleRendering);
        assert!(
            !m.rendering_paused(),
            "a window you are playing in always draws"
        );
        m.handle(Event::Hotkey);
        m.handle(Event::TrayToggleRendering);
        m.handle(Event::TrayToggleRendering);
        assert!(!m.rendering_paused());
    }

    #[test]
    fn tray_menu_offers_play_pause_the_switches_and_quit() {
        let item = |label, event, ticked| TrayItem {
            label,
            event,
            ticked,
        };
        assert_eq!(
            tray_menu(
                false,
                Switches {
                    needs: true,
                    sound: true,
                    desktop_sound: false,
                    music: true
                }
            ),
            [
                item("Play", Event::TrayPlay, false),
                item("Pause drawing", Event::TrayToggleRendering, false),
                item("Town needs", Event::TrayToggleNeeds, true),
                item("Sound", Event::TrayToggleSound, true),
                item("Sound on the desktop", Event::TrayToggleDesktopSound, false),
                item("Music", Event::TrayToggleMusic, true),
                item("Next song", Event::TrayNextSong, false),
                item("Quit", Event::TrayQuit, false),
            ]
        );
        let other = tray_menu(
            true,
            Switches {
                desktop_sound: true,
                ..Switches::default()
            },
        );
        assert_eq!(other[1].label, "Resume drawing");
        let ticked = other.map(|i| i.ticked);
        assert_eq!(
            ticked,
            [false, false, false, false, true, false, false, false]
        );
    }

    #[test]
    fn the_switches_work_from_anywhere() {
        for start in [StartMode::Wallpaper, StartMode::Window] {
            let (mut m, _) = ModeMachine::new(start);
            let was = m.mode();
            assert_eq!(m.handle(Event::TrayToggleNeeds), Effect::ToggleNeeds);
            assert_eq!(m.handle(Event::TrayToggleSound), Effect::ToggleSound);
            let desk = m.handle(Event::TrayToggleDesktopSound);
            assert_eq!(desk, Effect::ToggleDesktopSound);
            assert_eq!(m.handle(Event::TrayToggleMusic), Effect::ToggleMusic);
            assert_eq!(m.handle(Event::TrayNextSong), Effect::NextSong);
            assert_eq!(m.mode(), was, "and nothing else changes");
        }
    }

    #[test]
    fn nothing_in_front_or_the_shell_in_front_is_not_covered() {
        assert!(!desktop_covered(None, MON));
        let shell = Foreground {
            rect: MON,
            maximized: true,
            what: InFront::Desktop,
        };
        assert!(!desktop_covered(Some(shell), MON));
    }

    fn front(what: InFront) -> Option<Foreground> {
        Some(Foreground {
            rect: MON,
            maximized: false,
            what,
        })
    }

    #[test]
    fn somebody_is_at_the_desktop_once_it_is_in_front() {
        for was in [false, true] {
            assert!(at_desktop(front(InFront::Desktop), || true, was));
            assert!(at_desktop(front(InFront::Desktop), || false, was));
            for bare in [false, true] {
                // On any screen, and however small it is.
                assert!(!at_desktop(front(InFront::Window), || bare, was));
            }
        }
    }

    #[test]
    fn the_taskbar_counts_only_with_nothing_else_open() {
        let bar = front(InFront::Taskbar);
        // The last window was put away from there.
        assert!(at_desktop(bar, || true, false));
        // On the way from one window to the next.
        assert!(!at_desktop(bar, || false, false));
        // Clicked from the desktop, with a window open on another screen.
        assert!(at_desktop(bar, || false, true));
        // Nothing is in front for a moment while windows change places.
        assert!(!at_desktop(None, || true, false));
        assert!(at_desktop(None, || false, true));
    }

    #[test]
    fn maximized_or_fullscreen_windows_cover_the_desktop() {
        let max = Foreground {
            rect: Rect {
                left: -8,
                top: -8,
                right: 1928,
                bottom: 1040,
            },
            maximized: true,
            what: InFront::Window,
        };
        assert!(desktop_covered(Some(max), MON));
        let full = Foreground {
            rect: MON,
            maximized: false,
            what: InFront::Window,
        };
        assert!(desktop_covered(Some(full), MON));
    }

    #[test]
    fn small_or_other_monitor_windows_do_not() {
        let small = Foreground {
            rect: Rect {
                left: 100,
                top: 100,
                right: 900,
                bottom: 700,
            },
            maximized: false,
            what: InFront::Window,
        };
        assert!(!desktop_covered(Some(small), MON));
        let elsewhere = Foreground {
            rect: Rect {
                left: 1920,
                top: 0,
                right: 3840,
                bottom: 1080,
            },
            maximized: true,
            what: InFront::Window,
        };
        assert!(!desktop_covered(Some(elsewhere), MON));
    }
}
