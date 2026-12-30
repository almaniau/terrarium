//! Terrarium: window, main loop, frame pacing, autosave.

// No console window beside the game. Tests keep theirs, to report in.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod art;
mod bench;
mod camera;
mod cards;
mod cart;
mod clock;
mod debug;
mod desktop;
mod diorama;
mod fieldbook;
mod friend;
mod hud;
mod naming;
mod pacing;
mod platform;
mod render;
mod settings;
mod shelf;
mod shop;
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "only Windows plays sound for now")
)]
mod sound;
mod story;
mod tend;
mod ui;
mod visits;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use macroquad::miniquad::conf::Icon;
use macroquad::prelude::*;
use terrarium_core::away::CatchUp;
use terrarium_core::camp::BuildingKind;
use terrarium_core::place::Refusal;
use terrarium_core::rng::SplitMix64;
use terrarium_core::save::{self, LoadOutcome};
use terrarium_core::time::{Hemisphere, WorldClock};
use terrarium_core::{SimConfig, SimState};

use camera::{Camera, CameraController};
use cards::{Album, Cards};
use cart::{Offer, Stand};
use clock::SimClock;
use debug::DebugOverlay;
use desktop::{Effect, Event as DeskEvent, Mode, ModeMachine, Switches};
use diorama::Diorama;
use fieldbook::FieldBook;
use friend::{Friend, Portrait};
use hud::{Hud, Plan, View};
use naming::{NameEntry, NameTarget};
use pacing::{FramePacer, WallpaperView};
use platform::{DesktopLink, Signal};
use render::cart::CartSprites;
use render::decor::{self, DecorSprites, Piece};
use render::entities::{self, Selection};
use render::finds;
use render::fog::FogView;
use render::gather::{self, GatherSprites};
use render::needs;
use render::paint::{icon_rgba, sea};
use render::visitors::VisitorSprites;
use render::{ChunkCache, MapView};
use settings::Settings;
use shelf::{Rack, Shelf};
use shop::{Bubble, Counter, Panel, Shop};
use sound::music::Jukebox;
use sound::scene::{Ears, Scene, Watch};
use sound::{Dice, Shot, Speaker};
use tend::{Tend, Tokens, Yard};
use ui::{Modal, Mouse, SPEEDS, Side, UiAction, browse};

#[global_allocator]
static GLOBAL: debug::CountingAlloc = debug::CountingAlloc;

const AUTOSAVE_EVERY: Duration = Duration::from_secs(60);
const MAX_TICKS_PER_FRAME: u32 = 20;
/// Extra ticks a frame may run to close a small gap with the real clock.
const KEEP_UP_EXTRA: u32 = 20;
/// Seconds behind the real clock after which the world catches up on the
/// time away (rest, quiet days, then a lived window) behind a progress
/// screen instead of tick by tick.
const KEEP_UP_GAP_SECONDS: u64 = 60;
/// Time a frame spends catching up, so the progress screen stays live.
const CATCH_UP_FRAME: Duration = Duration::from_millis(12);
/// On the desktop nobody is waiting on input, so catching up may use more of
/// each (rarer) frame.
const CATCH_UP_FRAME_DESKTOP: Duration = Duration::from_millis(50);
const COVER_CHECK_EVERY: Duration = Duration::from_millis(500);
const BATTERY_CHECK_EVERY: Duration = Duration::from_secs(30);
/// Music stops when nobody has touched the computer for this long.
const AWAY_AFTER: Duration = Duration::from_secs(10 * 60);
/// Villagers the desktop view may drift to, spread across the population.
const DIORAMA_VILLAGERS: usize = 8;
const DESKTOP_REFUSED: &str = "The desktop could not host the world, so it stays a window.";
/// Simulated ticks per catch-up chunk (the frame budget is checked between
/// chunks).
const CATCH_UP_CHUNK: u64 = 64;
/// How often to look for a time zone or daylight saving change.
const OFFSET_CHECK_EVERY: Duration = Duration::from_secs(60);
/// Terrain chunks baked per frame after the first: a 16 px chunk takes about
/// 10 ms, so one keeps a pan smooth at 60 FPS.
const BAKES_PER_FRAME: u32 = 1;
const NOTICE_SECONDS: f64 = 8.0;
/// How long somebody shows what they think of a present.
const THANKS_SECONDS: f64 = 3.0;
/// Power outcome notices are short-lived.
const OUTCOME_SECONDS: f64 = 3.5;
const DEFAULT_BENCH_TICKS: u64 = 36_000; // one real hour at 10 Hz
const DEFAULT_BENCH_VILLAGERS: u32 = 500;
/// Night tint strength at full darkness.
pub(crate) const NIGHT_ALPHA: f32 = 0.55;
/// Where the mouse is for all the rest while the open book has it.
const OFF_SCREEN: Vec2 = Vec2::new(-1e4, -1e4);
/// Initial zoom in screen pixels per tile.
const START_SCALE: f32 = 20.0;

/// Image pixels per art pixel for `--atlas` when `--scale` is not given.
const ATLAS_SCALE: i32 = 4;

const USAGE: &str = "\
usage: terrarium [--seed N] [--new] [--southern] [--save PATH] [--dev]
                 [--window | --wallpaper] [--bench [TICKS]] [--villagers N]
  --seed N        world seed for a new world (ignored when a save is loaded)
  --new           start a new world; an existing save is kept as <save>.replaced-<unix time>
  --southern      a new world follows southern hemisphere seasons
  --dev           developer controls: pause and 2x/4x speed (the world then
                  runs ahead of your clock until real time catches up)
  --save PATH     save file location (default: <user data dir>/Terrarium/world.sav)
  --window        start as a normal window this time
  --wallpaper     start on the desktop this time (Windows)
  --bench [TICKS] headless benchmark, default 36000 ticks; prints timings and exits
  --villagers N   population for --bench (default 500)
  --art-preview   show the art style sample (1/2/3 or L change the light, Esc quits)
  --art-shot PATH write the art style sample to a PNG and exit; --at SECONDS
                  picks the moment and --light day|gold|night the light
  --scene NAME    which art sample: cottage (default) or world (the cozy world kit;
                  --season spring|summer|autumn|winter, S cycles it in the preview)
  --shot PATH     save a frame of the game to a PNG after --at SECONDS (default 3), then quit;
                  --hour H pretends the local time is H o'clock (0 to 23)
  --zoom PX       start zoomed to PX screen pixels per tile (3 to 48; default 20)
  --look X,Y      start looking X tiles east and Y tiles south of the camp
  --ledger        start with the ledger of Sprigs open
  --open NAME     start with the villager, building, chronicle, or mail panel
                  open; may be given more than once
  --shop          start with the shop open
  --atlas PATH    write every sprite on one labeled sheet to a PNG and exit;
                  --scale K sets image pixels per art pixel (1 to 16; default 4)
  --export-bakes DIR FAMILY...
                  write families' baked frames (hut, pine, ...) for scripts/import-art
controls: WASD/arrows or drag to pan, wheel or +/- to zoom, double-click to center,
          click a villager to inspect, F to follow them, Esc to close,
          C chronicle, M mail, L ledger of Sprigs, B shop, N rename,
          F3 debug overlay
          (with --dev: Space to pause, 1/2/3 for 1x/2x/4x speed)
desktop:  Ctrl+Alt+T (set in settings.ron) or the tray icon brings the world
          forward full screen to play; Ctrl+Alt+T or Esc sends it back to the
          desktop; quit from the tray menu. The wallpaper is heard while
          the desktop is in front, and not while another window is
shop:     pick a thing, then click where it goes (drag for paths, fences,
          and hedges); R turns it, Ctrl+Z undoes, right-click or Esc puts it
          away; click a placed thing to move it or take it away. Town
          projects take a free site: pay towards them as you like
shelf:    4 build: take a building and click where it goes, or click one of
          the town's to pick it up (or click any building, and then the
          arrows beside it: moving is free); 5 invite somebody; 6 an event for the
          whole town, and a second click calls it off; 7 the land: take an
          axe, a rock, a sapling, a spade, or a heap of earth and drag over
          the map to mark what the town should fell, clear, plant, dig out
          for water, or fill in when it has time, and drag over marks to
          take them away; right-click or Esc puts things back
trader:   every other day a cart stops by the fire: click it to see its
          crates, and one of them to have the town fill it
visitors: people from elsewhere come for the day to see each different
          thing that was placed, and leave a little there
undo:     Ctrl+Z takes back what was placed last";

#[derive(Debug, Default, PartialEq)]
struct Args {
    seed: Option<u64>,
    new_world: bool,
    save: Option<PathBuf>,
    bench_ticks: Option<u64>,
    bench_villagers: Option<u32>,
    southern: bool,
    dev: bool,
    /// `--window` or `--wallpaper`: overrides the settings for this run.
    start_in: Option<settings::StartMode>,
    /// `--art-preview`: show the art style sample instead of the world.
    art_preview: bool,
    /// `--art-shot PATH`: write the style sample to a PNG and exit.
    art_shot: Option<PathBuf>,
    /// Save a frame of the running game to this PNG, then quit.
    shot: Option<PathBuf>,
    /// `--hour H`: pretend the local time is H o'clock, for a `--shot`.
    hour: Option<u32>,
    /// `--zoom PX`: start zoom in screen pixels per tile.
    zoom: Option<f32>,
    /// `--look X,Y`: where to look first, in tiles from the camp.
    look: Option<(f32, f32)>,
    /// `--ledger`: start with the ledger open.
    ledger: bool,
    /// `--open NAME`: panels that start open.
    open: Vec<StartOpen>,
    /// `--shop`: start with the shop open.
    shop: bool,
    /// `--at SECONDS`: the moment of the style sample to capture.
    art_at: Option<f32>,
    /// `--scene cottage|world`: which style sample.
    art_scene: Option<art::world_sample::SampleScene>,
    /// `--scene decor|corner|projects`: a picture of the shop's things.
    decor_scene: Option<art::decor_sample::Scene>,
    /// `--season spring|summer|autumn|winter` for the world sample.
    art_season: Option<terrarium_core::time::Season>,
    /// `--light day|gold|night` for the style sample.
    art_light: Option<art::preview::Light>,
    /// `--atlas PATH`: write every sprite on one labeled sheet and exit.
    atlas: Option<PathBuf>,
    /// `--scale K`: image pixels per art pixel for `--atlas` (1 to 16).
    atlas_scale: Option<i32>,
    /// `--export-bakes DIR ROW...`: write families' bakes as frames for
    /// `scripts/import-art`.
    export_bakes: Option<(PathBuf, Vec<String>)>,
}

fn parse_args(mut it: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut a = Args::default();
    let mut pending: Option<String> = it.next();
    while let Some(arg) = pending.take() {
        match arg.as_str() {
            "--seed" => {
                let v = it.next().ok_or("--seed needs a value")?;
                a.seed = Some(v.parse().map_err(|_| format!("bad seed: {v}"))?);
            }
            "--new" => a.new_world = true,
            "--southern" => a.southern = true,
            "--dev" => a.dev = true,
            "--window" => a.start_in = Some(settings::StartMode::Window),
            "--wallpaper" => a.start_in = Some(settings::StartMode::Wallpaper),
            "--save" => a.save = Some(it.next().ok_or("--save needs a path")?.into()),
            "--bench" => {
                a.bench_ticks = Some(DEFAULT_BENCH_TICKS);
                if let Some(next) = it.next() {
                    match next.parse() {
                        Ok(n) => a.bench_ticks = Some(n),
                        Err(_) => pending = Some(next),
                    }
                }
            }
            "--villagers" => {
                let v = it.next().ok_or("--villagers needs a value")?;
                a.bench_villagers =
                    Some(v.parse().map_err(|_| format!("bad villager count: {v}"))?);
            }
            "--art-preview" => a.art_preview = true,
            "--art-shot" => a.art_shot = Some(it.next().ok_or("--art-shot needs a path")?.into()),
            "--atlas" => a.atlas = Some(it.next().ok_or("--atlas needs a path")?.into()),
            "--scale" => {
                let v = it.next().ok_or("--scale needs a number from 1 to 16")?;
                let k = v.parse::<i32>().ok().filter(|k| (1..=16).contains(k));
                a.atlas_scale = Some(k.ok_or_else(|| format!("bad scale: {v} (1 to 16)"))?);
            }
            "--export-bakes" => {
                let dir = it
                    .next()
                    .ok_or("--export-bakes needs a folder and at least one family")?;
                let mut rows = Vec::new();
                for next in it.by_ref() {
                    if next.starts_with("--") {
                        pending = Some(next);
                        break;
                    }
                    rows.push(next);
                }
                if rows.is_empty() {
                    return Err(
                        "--export-bakes needs at least one family (a building kind or tree species)"
                            .to_string(),
                    );
                }
                a.export_bakes = Some((dir.into(), rows));
            }
            "--shot" => a.shot = Some(it.next().ok_or("--shot needs a path")?.into()),
            "--hour" => {
                let v = it.next().ok_or("--hour needs an hour from 0 to 23")?;
                let h = v.parse::<u32>().ok().filter(|h| *h < 24);
                a.hour = Some(h.ok_or_else(|| format!("bad hour: {v} (0 to 23)"))?);
            }
            "--at" => {
                let v = it.next().ok_or("--at needs a number of seconds")?;
                let t = v.parse::<f32>().ok().filter(|t| t.is_finite() && *t >= 0.0);
                a.art_at = Some(t.ok_or_else(|| format!("bad time: {v}"))?);
            }
            "--zoom" => {
                let v = it.next().ok_or("--zoom needs pixels per tile")?;
                let z = v.parse::<f32>().ok().filter(|z| z.is_finite() && *z > 0.0);
                a.zoom = Some(z.ok_or_else(|| format!("bad zoom: {v}"))?);
            }
            "--ledger" => a.ledger = true,
            "--open" => {
                let name = it.next().ok_or("--open needs a panel's name")?;
                let panel = StartOpen::parse(&name);
                a.open
                    .push(panel.ok_or(format!("there is no {name} panel to open"))?);
            }
            "--shop" => a.shop = true,
            "--look" => {
                let v = it.next().ok_or("--look needs X,Y in tiles from the camp")?;
                let at = v
                    .split_once(',')
                    .and_then(|(x, y)| Some((x.parse::<f32>().ok()?, y.parse::<f32>().ok()?)))
                    .filter(|(x, y)| x.is_finite() && y.is_finite())
                    .ok_or(format!("invalid place to look: {v}"))?;
                a.look = Some(at);
            }
            "--scene" => {
                let v = it.next().ok_or("--scene needs a name")?;
                a.art_scene = art::world_sample::SampleScene::parse(&v);
                a.decor_scene = art::decor_sample::Scene::parse(&v);
                if a.art_scene.is_none() && a.decor_scene.is_none() {
                    return Err(format!(
                        "bad scene: {v} (cottage, world, decor, corner, or projects)"
                    ));
                }
            }
            "--season" => {
                let v = it
                    .next()
                    .ok_or("--season needs spring, summer, autumn, or winter")?;
                let s = art::world_sample::parse_season(&v);
                a.art_season = Some(s.ok_or_else(|| {
                    format!("bad season: {v} (spring, summer, autumn, or winter)")
                })?);
            }
            "--light" => {
                let v = it.next().ok_or("--light needs day, gold, or night")?;
                let l = art::preview::Light::parse(&v);
                a.art_light =
                    Some(l.ok_or_else(|| format!("bad light: {v} (day, gold, or night)"))?);
            }
            "-h" | "--help" => return Err(String::new()),
            other => return Err(format!("unknown argument: {other}")),
        }
        if pending.is_none() {
            pending = it.next();
        }
    }
    if a.hour.is_some() && a.shot.is_none() {
        return Err("--hour only works with --shot".into());
    }
    Ok(a)
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn unix_now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// The player's local time minus UTC, in seconds.
fn local_utc_offset() -> i32 {
    chrono::Local::now().offset().local_minus_utc()
}

fn random_seed() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    SplitMix64::new(nanos ^ u64::from(std::process::id()).rotate_left(32)).next_u64()
}

fn default_save_path() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Terrarium")
        .join("world.sav")
}

/// Load the save (with backup recovery) or create a new world. Returns the
/// sim plus an optional message to show the player.
fn load_or_create(args: &Args, cfg: &SimConfig, path: &Path) -> (SimState, Option<String>) {
    let new_world = |note: Option<String>| {
        let seed = args.seed.unwrap_or_else(random_seed);
        let mut sim = SimState::new(seed, cfg).expect("embedded config produces a valid world");
        // The world starts now, on the player's clock.
        let hemisphere = if args.southern {
            Hemisphere::South
        } else {
            Hemisphere::North
        };
        sim.clock = WorldClock::starting_at(unix_now() as i64, local_utc_offset(), hemisphere);
        (sim, note)
    };
    if args.new_world {
        // Keep the old world under a new name. Leaving it in place would let
        // two autosave rotations push it out of `.bak` and lose it.
        if path.exists() {
            let mut dest = path.as_os_str().to_owned();
            dest.push(format!(".replaced-{}", unix_now()));
            if let Err(e) = std::fs::rename(path, &dest) {
                eprintln!("save: could not set aside {}: {e}", path.display());
            }
        }
        return new_world(None);
    }
    match save::load_with_recovery(path, unix_now(), cfg) {
        LoadOutcome::NoSave => new_world(None),
        LoadOutcome::Loaded(l) => (l.sim, None),
        LoadOutcome::RecoveredFromBackup {
            loaded,
            main_error,
            set_aside,
        } => {
            eprintln!(
                "save: main file unreadable ({main_error}); loaded backup; set aside as {set_aside:?}"
            );
            (
                loaded.sim,
                Some("Your last save was damaged, so the previous autosave was restored.".into()),
            )
        }
        LoadOutcome::Unrecoverable {
            main_error,
            backup_error,
            set_aside,
        } => {
            eprintln!(
                "save: unrecoverable (main: {main_error}; backup: {backup_error}); set aside as {set_aside:?}"
            );
            new_world(Some(
                "Your save could not be read, so a new world was started. The old file was kept."
                    .into(),
            ))
        }
    }
}

fn write_save(path: &Path, sim: &SimState) -> Result<(), save::SaveError> {
    let r = save::write(path, sim, unix_now());
    if let Err(e) = &r {
        eprintln!("save: write to {} failed: {e}", path.display());
    }
    r
}

fn window_conf() -> Conf {
    let (window_width, window_height) = platform::initial_window_size(1280, 720);
    Conf {
        window_title: "Terrarium".into(),
        window_width,
        window_height,
        // Render at native resolution; otherwise Windows bitmap-stretches the
        // window on scaled displays and the pixel art turns blurry.
        high_dpi: true,
        icon: Some(Icon {
            small: icon_rgba(16),
            medium: icon_rgba(32),
            big: icon_rgba(64),
        }),
        ..Default::default()
    }
}

/// What a click on the world is for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Clicked {
    /// Where to put the thing in hand.
    Put,
    /// Something placed.
    Placed(u32),
    /// The trader's cart.
    Cart,
    Villager(u32),
    Building(u32),
    Ground,
}

/// What a click at `at` (in tiles) is for: the thing in hand first, then
/// a villager, something placed, and a building. On the
/// desktop nothing is.
#[allow(clippy::too_many_arguments)]
fn clicked_on(
    sim: &SimState,
    cfg: &SimConfig,
    playing: bool,
    holding: bool,
    at: Vec2,
    scale: f32,
    alpha: f32,
) -> Clicked {
    if !playing {
        return Clicked::Ground;
    }
    if holding {
        return Clicked::Put;
    }
    let radius = (8.0 / scale).max(0.8);
    entities::pick_villager(sim, at, alpha, radius)
        .map(Clicked::Villager)
        .or_else(|| render::cart::over(sim, at).then_some(Clicked::Cart))
        .or_else(|| decor::pick(sim, cfg, at).map(Clicked::Placed))
        .or_else(|| entities::pick_building(sim, at).map(Clicked::Building))
        .unwrap_or(Clicked::Ground)
}

/// A panel that `--open` starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StartOpen {
    Villager,
    Building,
    Chronicle,
    Mail,
    Book,
}

impl StartOpen {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "villager" => StartOpen::Villager,
            "building" => StartOpen::Building,
            "chronicle" => StartOpen::Chronicle,
            "mail" => StartOpen::Mail,
            "book" => StartOpen::Book,
            _ => return None,
        })
    }
}

/// Panels the player has opened.
#[derive(Clone, Copy, Debug, Default)]
struct Panels {
    /// The open letter (index into the mailbox, oldest first).
    letter: Option<usize>,
    ledger: bool,
}

/// What the centered panel shows, its lines, and the catch-up progress.
/// Catching up comes first, then an open letter or the ledger.
fn modal_view(
    sim: &SimState,
    cfg: &SimConfig,
    catch_up: Option<&CatchUp>,
    open: Panels,
) -> (Option<Modal>, Vec<String>, Option<f32>) {
    if let Some(c) = catch_up {
        let p = c.progress();
        let lines = vec![
            story::catch_up_text(p),
            "Skip lets the rest of the time pass quietly.".into(),
        ];
        return (Some(Modal::CatchingUp), lines, Some(p));
    }
    if let Some(i) = open.letter
        && let Some(l) = sim.mailbox.letters().nth(i)
    {
        let n = sim.mailbox.len();
        let date = story::date_label(l.tick, &sim.clock, &cfg.time);
        let mut lines = vec![format!("{} of {n}\t{date}", i + 1)];
        lines.extend(story::letter_lines(l, &sim.clock, cfg));
        return (Some(Modal::Letter), lines, None);
    }
    if open.ledger {
        return (Some(Modal::Ledger), story::ledger_lines(sim, cfg), None);
    }
    (None, Vec::new(), None)
}

/// Carry out a mode change. True when the game should quit.
fn apply(effect: Effect, desk: &mut ModeMachine, notice: &mut Option<(String, f64)>) -> bool {
    match effect {
        // The needs are switched where the settings are.
        Effect::None
        | Effect::ToggleNeeds
        | Effect::ToggleSound
        | Effect::ToggleDesktopSound
        | Effect::ToggleMusic
        | Effect::NextSong => false,
        Effect::Attach => {
            if platform::attach_to_desktop() {
                false
            } else {
                *notice = Some((DESKTOP_REFUSED.into(), get_time() + NOTICE_SECONDS));
                let next = desk.handle(DeskEvent::AttachFailed);
                apply(next, desk, notice)
            }
        }
        Effect::Detach => {
            platform::detach_from_desktop();
            // A message that arrived while on the desktop is shown afresh.
            if let Some((_, until)) = notice.as_mut() {
                *until = get_time() + NOTICE_SECONDS;
            }
            false
        }
        Effect::Raise => {
            platform::raise_window();
            false
        }
        Effect::Quit => true,
    }
}

/// Write down how the switches stand.
fn keep_switches(now: &Settings, path: &Path) {
    let kept = Settings::remember(path, |s| {
        s.needs = now.needs;
        s.sound = now.sound;
        s.sound_on_desktop = now.sound_on_desktop;
        s.music = now.music;
    });
    if let Err(e) = kept {
        eprintln!("settings: {}: {e}", path.display());
    }
}

/// Open the newest letter and mark it read.
fn open_newest(sim: &mut SimState) -> Option<usize> {
    let i = sim.mailbox.len().checked_sub(1)?;
    sim.mailbox.mark_read(i);
    Some(i)
}

async fn game(args: Args, cfg: SimConfig, started: Instant) {
    let save_path = args.save.clone().unwrap_or_else(default_save_path);
    let (mut sim, first_notice) = load_or_create(&args, &cfg, &save_path);
    sim.set_utc_offset(local_utc_offset());
    // A picture at another hour: --hour only comes with --shot. Should an
    // autosave catch the moved clock, the next start sets it right above.
    let shift = args.hour.map_or(0, |h| {
        let now = sim.calendar(&cfg).minute_of_day as i32;
        (h as i32 * 60 - now) * 60
    });
    sim.set_utc_offset(local_utc_offset() + shift);
    let mut last_offset_check = Instant::now();
    let keep_up_gap = KEEP_UP_GAP_SECONDS * cfg.time.ticks_per_hour() / 3600;
    // Message and the time it disappears.
    let mut notice = first_notice.map(|n| (n, get_time() + NOTICE_SECONDS));

    let settings_path = settings::path_beside(&save_path);
    let (mut settings, settings_note) = Settings::load(&settings_path);
    sim.set_needs(settings.needs);
    if !settings_path.exists() {
        // Write the defaults so they can be edited by hand.
        if let Err(e) = settings.save(&settings_path) {
            eprintln!("settings: could not write {}: {e}", settings_path.display());
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let command = settings::autostart_command(&exe, args.save.as_deref());
        if let Err(e) = platform::sync_autostart(settings.autostart, &command) {
            eprintln!("autostart: {e}");
        }
    }
    if let Some(n) = settings_note {
        notice.get_or_insert((n, get_time() + NOTICE_SECONDS));
    }
    let (mut desk, start_effect) = ModeMachine::new(args.start_in.unwrap_or(settings.start_in));
    let mut pending = Some(start_effect);
    let link = DesktopLink::start(settings.parsed_hotkey(), icon_rgba::<4096>(32).to_vec());
    let mut covered = false;
    // Not known yet, and silence is no surprise.
    let mut at_desktop = false;
    let mut on_battery = platform::on_battery();
    let mut last_cover_check = Instant::now();
    let mut last_battery_check = Instant::now();
    let mut quit = false;

    let world_size = vec2(sim.world.width() as f32, sim.world.height() as f32);
    // Open on the camp, close enough to see the villagers.
    let w = sim.world.width();
    let camp = vec2(
        (sim.camp.tile % w) as f32 + 0.5,
        (sim.camp.tile / w) as f32 + 0.5,
    );
    let look = args.look.map_or(Vec2::ZERO, Vec2::from);
    let mut camera = Camera::new(camp + look, args.zoom.unwrap_or(START_SCALE));
    // The desktop has its own view, so playing picks up where you left off.
    let mut desk_camera = camera;
    let mut diorama = Diorama::new(random_seed());
    let mut controller = CameraController::default();
    let mut chunks = ChunkCache::new(&sim.world);
    let mut worn = render::paths::WornPaths::new(&sim.world);
    let ground_rules = render::ground::GroundRules::embedded();
    let mut map = MapView::new(&sim.world);
    let mut fog = FogView::new(&sim.world);
    let mut lights = render::light::LightView::default();
    let mut folk = render::folk::Folk::new();
    let mut tree_sprites = render::trees::TreeSprites::new();
    let mut mark_sprites = render::marks::MarkSprites::default();
    let mut digging = render::digging::Digging::default();
    let mut clutter_sprites = render::clutter::ClutterSprites::default();
    let mut find_sprites = finds::FindSprites::default();
    let mut gathering = GatherSprites::default();
    let mut cart_sprites = CartSprites::default();
    let mut visitor_sprites = VisitorSprites::default();
    let mut boards = visits::Boards::default();
    let mut sights = render::sights::Sights::default();
    let mut fieldbook = FieldBook::default();
    let mut critters = render::critters::Critters::default();
    let mut structure_sprites = render::structures::StructureSprites::new();
    let mut pacer = FramePacer::new();
    let mut clock = SimClock::new(Instant::now(), MAX_TICKS_PER_FRAME);
    let mut overlay = DebugOverlay::new(0.0);
    let mut last_save = Instant::now();
    let mut first_frame = true;
    let mut hud = Hud::default();
    let mut counter = Counter::default();
    let mut shelf = Shelf::default();
    let mut rack = Rack::default();
    // What the trader would take.
    let mut offer = Offer::default();
    let mut crate_rack = cart::Rack::default();
    let mut sources = cart::Sources::default();
    // The home that was clicked, and what stands around it.
    let mut tend = Tend::default();
    let mut tokens = Tokens::default();
    // The side the panel is on.
    let mut side = Side::default();
    let mut speed = 0usize;
    let starts = |p: StartOpen| args.open.contains(&p);
    let first = sim.villagers.first().map(|v| v.id);
    let mut selected: Option<u32> = first.filter(|_| starts(StartOpen::Villager));
    let first = sim.buildings.first().map(|b| b.id);
    let mut selected_building: Option<u32> = first.filter(|_| starts(StartOpen::Building));
    let mut following = false;
    // The panel about who was clicked, and how they took a present, until when.
    let mut about = starts(StartOpen::Villager);
    let mut thanks: Option<(u32, bool, f64)> = None;
    let mut album = Album::default();
    let mut portrait = Portrait::default();
    let mut chronicle_open = starts(StartOpen::Chronicle);
    let mut chronicle_scroll = 0usize;
    let mut naming: Option<NameEntry> = None;
    let mut catch_up: Option<CatchUp> = None;
    // The open letter (index into the mailbox, oldest first).
    let mut letter: Option<usize> = if starts(StartOpen::Mail) {
        open_newest(&mut sim)
    } else {
        None
    };
    if starts(StartOpen::Book) && sim.has_book(&cfg) {
        fieldbook.open(&sim);
    }
    let mut ledger_open = args.ledger;
    let mut shop = Shop::default();
    shop.open = args.shop;
    let mut decor_sprites = DecorSprites::default();
    let mut placed: Vec<Piece> = Vec::new();
    // A picture makes no sound.
    let mut speaker = args.shot.is_none().then(|| Speaker::start(random_seed()));
    let mut jukebox = Jukebox::new(random_seed());
    let mut peek = hud::Peek::default();
    let mut dice = Dice::new(random_seed());
    let mut scene = Scene::default();
    let mut watch = Watch::default();
    prevent_quit();
    loop {
        if let Some(e) = pending.take() {
            quit |= apply(e, &mut desk, &mut notice);
        }
        for signal in link.poll() {
            match signal {
                Signal::Desktop(e) => {
                    let effect = desk.handle(e);
                    if effect == Effect::NextSong {
                        jukebox.next();
                        settings.play(true);
                    }
                    if settings.switch(effect) || effect == Effect::NextSong {
                        sim.set_needs(settings.needs);
                        keep_switches(&settings, &settings_path);
                    }
                    quit |= apply(effect, &mut desk, &mut notice);
                }
                Signal::HotkeyTaken(k) => {
                    let text =
                        format!("{k} is taken by another program; set another in settings.ron");
                    notice = Some((text, get_time() + NOTICE_SECONDS));
                }
            }
        }
        link.set_rendering_paused(desk.rendering_paused());
        link.set_switches(Switches {
            needs: settings.needs,
            sound: settings.sound,
            desktop_sound: settings.sound_on_desktop,
            music: settings.music,
        });
        let on_desktop = desk.mode() == Mode::Wallpaper;
        if on_desktop && last_cover_check.elapsed() >= COVER_CHECK_EVERY {
            covered = platform::desktop_covered();
            at_desktop = platform::at_desktop(at_desktop);
            last_cover_check = Instant::now();
        }
        if last_battery_check.elapsed() >= BATTERY_CHECK_EVERY {
            on_battery = platform::on_battery();
            last_battery_check = Instant::now();
        }
        let view = on_desktop.then(|| WallpaperView {
            fps: settings.wallpaper_rate(on_battery),
            hidden: covered || desk.rendering_paused(),
        });
        let window = pacer.begin_frame(view);
        let catch_up_frame = if on_desktop {
            CATCH_UP_FRAME_DESKTOP
        } else {
            CATCH_UP_FRAME
        };

        let planned = clock.advance(Instant::now());
        // Keep the world on the player's clock (unless paused in dev mode).
        let ticks = if let Some(c) = catch_up.as_mut() {
            let t = Instant::now();
            while !c.done() && t.elapsed() < catch_up_frame {
                c.run(&mut sim, &cfg, CATCH_UP_CHUNK);
            }
            if c.done() {
                let c = catch_up.take().expect("catching up");
                // A review frame shows what was asked for, not the news.
                if c.finish(&mut sim, &cfg) && args.shot.is_none() {
                    letter = open_newest(&mut sim);
                }
                if write_save(&save_path, &sim).is_err() {
                    notice = Some((
                        "Save failed. Check disk space and permissions.".into(),
                        get_time() + NOTICE_SECONDS,
                    ));
                }
                last_save = Instant::now();
            }
            0
        } else if clock.paused {
            planned
        } else {
            let real = clock::real_tick(&sim.clock, unix_now_ms(), &cfg.time);
            let k = clock::keep_up(sim.tick, real, planned, keep_up_gap, KEEP_UP_EXTRA);
            if k.rest_to.is_some() {
                catch_up = CatchUp::begin(&mut sim, real, &cfg);
                0
            } else {
                k.steps
            }
        };
        if last_offset_check.elapsed() >= OFFSET_CHECK_EVERY {
            let offset = local_utc_offset() + shift;
            if offset != sim.clock.utc_offset_s {
                sim.set_utc_offset(offset);
            }
            last_offset_check = Instant::now();
        }
        if ticks > 0 {
            let t = Instant::now();
            for _ in 0..ticks {
                sim.step(&cfg);
            }
            overlay.record_tick(t.elapsed().as_secs_f32() * 1e3 / ticks as f32);
            // The map shows what came of it.
            sim.take_outcomes();
        }
        // Looking in on a villager is a visit (counted once per game day).
        if catch_up.is_none()
            && let Some(id) = selected
        {
            sim.visit(id, &cfg);
        }

        if catch_up.is_none() && last_save.elapsed() >= AUTOSAVE_EVERY {
            if write_save(&save_path, &sim).is_err() {
                notice = Some((
                    "Autosave failed. Check disk space and permissions.".into(),
                    get_time() + NOTICE_SECONDS,
                ));
            }
            last_save = Instant::now();
        }
        if is_quit_requested() {
            let effect = desk.handle(DeskEvent::CloseRequested);
            quit |= apply(effect, &mut desk, &mut notice);
        }
        if quit {
            // Quitting mid catch-up lets the rest of the time pass quietly,
            // so the letter still arrives.
            if let Some(mut c) = catch_up.take() {
                c.skip(&mut sim);
                c.finish(&mut sim, &cfg);
            }
            let _ = write_save(&save_path, &sim);
            break;
        }

        let ears = Ears {
            on: settings.sound,
            on_desktop: settings.sound_on_desktop,
            at_desktop,
            wallpaper: desk.mode() == Mode::Wallpaper,
            hidden: !window.renders(),
            focused: platform::is_focused().unwrap_or(true),
            catching_up: catch_up.is_some(),
        };
        if let Some(s) = &mut speaker {
            jukebox.turn(s.music(), get_time());
            if let Some((song, ticket)) = jukebox.cue() {
                s.song(song, ticket);
            }
            if ears.open() {
                let loud = Settings::loudness;
                // Nobody plays to an empty room, and a computer that plays
                // does not go to sleep.
                let music = settings.plays() && !platform::away(AWAY_AFTER);
                s.volumes(
                    loud(settings.ambience_volume),
                    loud(settings.effects_volume),
                    if music {
                        loud(settings.music_volume)
                    } else {
                        0.0
                    },
                );
            } else {
                s.volumes(0.0, 0.0, 0.0);
                scene.rest();
                watch.rest();
            }
        }

        if window.renders() {
            let playing = desk.mode() == Mode::Play;
            let screen = vec2(screen_width(), screen_height());
            let s = ui::ui_scale(screen_dpi_scale());
            let alpha = clock.alpha();
            if selected.is_some_and(|id| sim.villager(id).is_none()) {
                selected = None;
            }
            if selected_building.is_some_and(|id| !sim.buildings.iter().any(|b| b.id == id)) {
                selected_building = None;
            }
            following &= selected.is_some();
            about &= selected.is_some();
            shelf.meet(selected);
            let (modal, modal_lines, progress) = modal_view(
                &sim,
                &cfg,
                catch_up.as_ref(),
                Panels {
                    letter,
                    ledger: ledger_open,
                },
            );
            // The panel moves out of the way of who it is about.
            let w = sim.world.width();
            let who = selected.and_then(|id| sim.villager(id));
            let who = who.map(|v| entities::villager_pos(v, w, alpha));
            let site = selected_building.and_then(|id| sim.buildings.iter().find(|b| b.id == id));
            let site = site.map(|b| vec2((b.tile % w) as f32 + 0.5, (b.tile / w) as f32 + 0.5));
            if let Some(at) = who.or(site) {
                side = ui::dock_side(side, camera.world_to_screen(at, screen), screen, s);
            }
            // All there is to show, as things stand when it is asked.
            macro_rules! view {
                ($modal:expr, $lines:expr, $progress:expr) => {
                    View {
                        speed: (!clock.paused).then_some(speed),
                        selected: selected.filter(|_| about).and_then(|id| sim.villager(id)),
                        // A home has everything beside it, and no panel.
                        building: selected_building
                            .filter(|&id| !tend::is_home(&sim, id))
                            .and_then(|id| sim.buildings.iter().find(|b| b.id == id)),
                        following,
                        chronicle: chronicle_open,
                        scroll: chronicle_scroll,
                        naming: naming.as_ref(),
                        shop: shop.open && $modal.is_none() && catch_up.is_none(),
                        // The cards lie where it stands in a small window.
                        shelf: if shelf.cards() {
                            0
                        } else {
                            shelf.spots().len()
                        },
                        friend: selected.is_some() && !shelf.busy(),
                        dev: args.dev,
                        modal: $modal.map(|kind| (kind, &$lines[..], $progress)),
                        player: (peek.seen() > 0.0).then(|| hud::Playing {
                            song: jukebox.song(),
                            on: settings.plays(),
                            share: jukebox.share(),
                            seen: peek.seen(),
                        }),
                    }
                };
            }
            let st = view!(modal, modal_lines, progress);
            let layout = Plan::new(screen, s, side, (&sim, &cfg), &st, get_time()).layout;

            if !playing {
                shop.open = false;
                shop.put_away();
                shelf.put_away();
                offer.put_away();
            }
            if !playing || modal.is_some() || catch_up.is_some() || !sim.has_book(&cfg) {
                fieldbook.close();
            }
            // The open book has the mouse and the keys until it closes.
            let reading = fieldbook.is_open();
            offer.tidy(&sim);
            shop.tidy(&sim);
            shelf.tidy(&sim);
            let buying = modal.is_none() && catch_up.is_none();
            let panel = (shop.open && buying).then(|| Panel::new(&shop, &layout, &sim, &cfg));
            let bubble = Bubble::over(
                &shop,
                (&decor_sprites, &placed),
                (&sim, &cfg),
                &camera,
                &layout,
            );
            let bubble = bubble.filter(|_| buying);
            // Where what can be done to the clicked home is on the screen.
            macro_rules! yard {
                ($cam:expr) => {{
                    let free = playing
                        && modal.is_none()
                        && catch_up.is_none()
                        && !shelf.busy()
                        && shop.hand().is_none();
                    let id = selected_building.filter(|_| free);
                    let facts = id.and_then(|id| tend.facts(id, &mut sim, &cfg));
                    facts.and_then(|f| {
                        let b = sim.buildings.iter().find(|b| Some(b.id) == id)?;
                        let foot = render::structures::foot(b.kind, b.tile, sim.world.width());
                        let texel = $cam.scale / render::paint::TILE_PX as f32;
                        let at = ($cam.world_to_screen(foot, screen), texel);
                        let yard = Yard::new(&f, tend.painting(), at, screen, layout.s);
                        Some((yard, f))
                    })
                }};
            }
            // The trader's crates, over the cart.
            macro_rules! crates {
                ($cam:expr) => {{
                    let free = playing
                        && modal.is_none()
                        && catch_up.is_none()
                        && !shelf.cards()
                        && !shelf.busy()
                        && shop.hand().is_none();
                    let v = sim.trade.visit().filter(|_| free);
                    let top = render::cart::top(&sim).map(|p| $cam.world_to_screen(p, screen));
                    v.zip(top)
                        .map(|(v, top)| (Stand::new(v, offer.open(), top, screen, layout.s), top))
                }};
            }
            // The day's postcards, over the town.
            macro_rules! cards {
                () => {
                    (playing && shelf.cards() && modal.is_none() && catch_up.is_none())
                        .then(|| Cards::new((&sim, &cfg), &layout))
                };
            }
            // What is around who was clicked, and the room there is for it.
            macro_rules! met {
                ($cam:expr, $layout:expr) => {{
                    let free = playing && !shelf.cards() && !shelf.busy();
                    let id = selected.filter(|_| free);
                    let now = get_time();
                    let said = thanks.filter(|t| Some(t.0) == id && now < t.2);
                    let who = id.and_then(|id| sim.villager(id));
                    let who = who.and_then(|v| {
                        let child = v.is_child(sim.tick, &cfg);
                        let w = sim.world.width();
                        let (feet, head) = entities::standing(v, child, w, alpha, ($cam, screen));
                        let seen = Rect::new(0.0, 0.0, screen.x, screen.y).contains(feet);
                        let f = Friend::new((&sim, &cfg), v.id, said.map(|t| t.1), now)?;
                        seen.then_some((f, feet, head))
                    });
                    who.map(|(f, feet, head)| {
                        let l: &ui::Layout = $layout;
                        let floor = l.shelf.map_or(screen.y, |f| f.at.y);
                        let room = Rect::new(0.0, l.top, screen.x, floor - l.top);
                        let at = f.places(feet, head, room, l.s);
                        (f, at, room)
                    })
                }};
            }
            let postcards = cards!();
            let near = met!(&camera, &layout).map(|(_, at, _)| at);
            let crates = crates!(camera).map(|c| c.0);
            let around = yard!(camera);
            if around.is_none() {
                tend.put_away();
            }
            let over_ui = |p: Vec2| {
                reading
                    || layout.contains(p)
                    || around.as_ref().is_some_and(|(y, _)| y.contains(p))
                    || postcards.as_ref().is_some_and(|c| c.contains(p))
                    || crates.as_ref().is_some_and(|c| c.contains(p))
                    || near.is_some_and(|at| at.contains(p))
                    || panel.as_ref().is_some_and(|x| x.contains(p))
                    || bubble.as_ref().is_some_and(|x| x.f.contains(p))
            };
            let mut say: Option<String> = None;

            let mut ui_action = None;
            if let Some(entry) = naming.as_mut() {
                // The rename box has the keyboard until it closes.
                while let Some(c) = get_char_pressed() {
                    entry.type_char(c);
                }
                if is_key_pressed(KeyCode::Backspace) {
                    entry.backspace();
                }
                if is_key_pressed(KeyCode::Delete) {
                    entry.clear();
                }
                if is_key_pressed(KeyCode::Escape) {
                    naming = None;
                } else if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
                    let text = match entry.commit(&mut sim) {
                        Ok(()) => {
                            let done = match entry.target() {
                                NameTarget::Villager(_) => "Name saved",
                                NameTarget::Settlement => "The settlement has a new name",
                            };
                            naming = None;
                            done
                        }
                        Err(e) => e.message(),
                    };
                    notice = Some((text.into(), get_time() + OUTCOME_SECONDS));
                }
            } else if reading {
                if is_key_pressed(KeyCode::Escape) {
                    fieldbook.close();
                }
                while get_char_pressed().is_some() {}
            } else {
                if is_key_pressed(KeyCode::F3) {
                    overlay.visible = !overlay.visible;
                }
                if is_key_pressed(KeyCode::M) {
                    ui_action = Some(UiAction::Mail);
                }
                if is_key_pressed(KeyCode::L) {
                    ui_action = Some(UiAction::Wallet);
                }
                if playing && is_key_pressed(KeyCode::V) {
                    settings.sound = !settings.sound;
                    keep_switches(&settings, &settings_path);
                    let text = if settings.sound {
                        "Sound on"
                    } else {
                        "Sound off"
                    };
                    say = Some(text.into());
                }
                if is_key_pressed(KeyCode::B) {
                    ui_action = Some(UiAction::Shop);
                }
                if buying && is_key_pressed(KeyCode::R) {
                    shop.turn(&cfg);
                }
                let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
                if buying && playing && ctrl && is_key_pressed(KeyCode::Z) {
                    say = shop.undo(&mut sim, &cfg);
                }
                if is_key_pressed(KeyCode::Escape) {
                    if matches!(modal, Some(Modal::Letter | Modal::Ledger)) {
                        ui_action = Some(UiAction::CloseModal);
                    } else if buying && shop.back() {
                        // Put away, or closed.
                    } else if shelf.back() {
                        // Put back.
                    } else if offer.back() || tend.back() {
                        // The paint is put away.
                    } else if selected.is_some() || selected_building.is_some() {
                        selected = None;
                        selected_building = None;
                        following = false;
                    } else {
                        // Nothing left to close: back to the desktop.
                        let effect = desk.handle(DeskEvent::Escape);
                        quit |= apply(effect, &mut desk, &mut notice);
                    }
                }
                if is_key_pressed(KeyCode::F) && selected.is_some() {
                    following = !following;
                }
                if is_key_pressed(KeyCode::C) {
                    chronicle_open = !chronicle_open;
                    chronicle_scroll = 0;
                }
                if args.dev {
                    if is_key_pressed(KeyCode::Space) {
                        ui_action = Some(UiAction::TogglePause);
                    }
                    for (key, i) in [(KeyCode::Key1, 0), (KeyCode::Key2, 1), (KeyCode::Key3, 2)] {
                        if is_key_pressed(key) {
                            ui_action = Some(UiAction::SetSpeed(i));
                        }
                    }
                }
                for (key, spot) in [
                    (KeyCode::Key4, shelf::Spot::Build),
                    (KeyCode::Key5, shelf::Spot::Invite),
                    (KeyCode::Key6, shelf::Spot::Gather),
                    (KeyCode::Key7, shelf::Spot::Land),
                ] {
                    if buying && playing && is_key_pressed(key) {
                        shop.open = false;
                        shop.put_away();
                        shelf.put_away();
                        (selected, following) = (None, false);
                        shelf.press(spot, &mut sim, &cfg);
                    }
                }
                if modal.is_none() && is_key_pressed(KeyCode::N) {
                    naming = Some(
                        selected
                            .and_then(|id| NameEntry::for_villager(&sim, id))
                            .unwrap_or_else(|| NameEntry::for_settlement(&sim)),
                    );
                }
                // Typed characters only count while the rename box is open
                // (this also drops the 'n' that opened it).
                while get_char_pressed().is_some() {}
            }
            if is_mouse_button_pressed(MouseButton::Right) {
                fieldbook.close();
                shelf.back();
                tend.back();
                offer.back();
                if buying {
                    shop.back();
                }
            }
            // Nothing under the open book is pointed at.
            let mouse_now = if reading {
                OFF_SCREEN
            } else {
                Vec2::from(mouse_position())
            };
            // The music player comes to a mouse with nothing else to do.
            let there = speaker.is_some()
                && playing
                && modal.is_none()
                && layout.over_music(mouse_now)
                && platform::mouse_is_here();
            let free = !is_mouse_button_down(MouseButton::Left)
                && !shelf.busy()
                && shop.hand().is_none()
                && !over_ui(mouse_now);
            peek.turn(there, free, get_frame_time());
            let wheel = mouse_wheel().1;
            if wheel != 0.0 && layout.over_chronicle(mouse_now) {
                let len = sim.chronicle.len();
                let most = ui::max_scroll(len, layout.chronicle_rows());
                chronicle_scroll = if wheel > 0.0 {
                    (chronicle_scroll + 3).min(most)
                } else {
                    chronicle_scroll.min(most).saturating_sub(3)
                };
            }
            if reading {
                if is_mouse_button_pressed(MouseButton::Left) {
                    let at = Vec2::from(mouse_position());
                    fieldbook.press(at, (screen, s), &mut sim, &cfg);
                }
            } else if is_mouse_button_pressed(MouseButton::Left) {
                let pressed = panel.as_ref().and_then(|x| x.press(mouse_now));
                let pressed = pressed.or(bubble.as_ref().and_then(|x| x.press(mouse_now)));
                if let Some(c) = &postcards
                    && !layout.contains(mouse_now)
                {
                    if let Some(slot) = c.press(mouse_now) {
                        match sim.invite(slot, &cfg) {
                            // There they are.
                            Ok(id) => {
                                shelf.put_away();
                                (selected, selected_building) = (Some(id), None);
                                (following, about) = (true, false);
                            }
                            Err(r @ Refusal::NoShore) => say = Some(r.message().into()),
                            Err(_) => {}
                        }
                    } else if !c.contains(mouse_now) {
                        shelf.back();
                    }
                } else if let Some(p) = pressed {
                    say = shop.press(p, &mut sim, &cfg).or(say);
                    if let Some(there) = shop.visit(&sim, &cfg) {
                        camera.center = there;
                        following = false;
                    }
                } else if let Some(c) = &crates
                    && !layout.contains(mouse_now)
                    && let Some(i) = c.pointed(mouse_now)
                {
                    offer.press(i, &mut sim);
                } else if let Some((y, _)) = &around
                    && !layout.contains(mouse_now)
                    && y.contains(mouse_now)
                {
                    if let (Some(b), Some(id)) = (y.pointed(mouse_now), selected_building) {
                        if b == tend::Button::Move {
                            shelf.pick_up(id, &sim, &cfg);
                        } else {
                            tend.press(id, b, &mut sim, &cfg);
                        }
                    }
                } else {
                    ui_action = layout.click(mouse_now).or(ui_action);
                }
            }
            // One thing at a time: the rest closes the shop.
            if matches!(
                ui_action,
                Some(UiAction::Slot(_) | UiAction::Mail | UiAction::Wallet)
            ) {
                shop.open = false;
                shop.put_away();
            }
            match ui_action {
                Some(UiAction::Follow) => following = !following,
                Some(UiAction::About) => about = true,
                Some(UiAction::Rename) => {
                    naming = selected.and_then(|id| NameEntry::for_villager(&sim, id));
                }
                Some(UiAction::TogglePause) => clock.paused = !clock.paused,
                Some(UiAction::SetSpeed(i)) => {
                    speed = i;
                    clock.set_speed(SPEEDS[i]);
                    clock.paused = false;
                }
                // Closing the panel about somebody is not leaving them.
                Some(UiAction::CloseInspect) if about => about = false,
                Some(UiAction::CloseInspect) => {
                    selected = None;
                    selected_building = None;
                    following = false;
                }
                Some(UiAction::Slot(i)) => {
                    shop.put_away();
                    let spot = shelf.spots().get(i).copied();
                    if let Some(spot) = spot
                        && let Some(liked) = shelf.press(spot, &mut sim, &cfg)
                        && let Some(id) = selected
                    {
                        thanks = Some((id, liked, get_time() + THANKS_SECONDS));
                    }
                }
                Some(UiAction::Mail | UiAction::Wallet) if catch_up.is_some() => {}
                Some(UiAction::Wallet) => {
                    ledger_open = !ledger_open;
                    letter = None;
                }
                Some(UiAction::Mail) => {
                    if letter.is_some() {
                        letter = None;
                    } else if sim.mailbox.is_empty() {
                        notice = Some(("No letters yet".into(), get_time() + OUTCOME_SECONDS));
                    } else {
                        letter = open_newest(&mut sim);
                        ledger_open = false;
                    }
                }
                Some(UiAction::SkipCatchUp) => {
                    if let Some(c) = catch_up.as_mut() {
                        c.skip(&mut sim);
                    }
                }
                Some(a @ (UiAction::OlderLetter | UiAction::NewerLetter)) => {
                    if let Some(i) = letter {
                        let older = a == UiAction::OlderLetter;
                        let i = browse(i, older, sim.mailbox.len());
                        sim.mailbox.mark_read(i);
                        letter = Some(i);
                    }
                }
                Some(UiAction::CloseModal) => match modal {
                    Some(Modal::Letter) => letter = None,
                    Some(Modal::Ledger) => ledger_open = false,
                    _ => {}
                },
                Some(UiAction::Shop) => {
                    if catch_up.is_none() {
                        shop.toggle();
                        shelf.put_away();
                        (letter, ledger_open) = (None, false);
                        (selected, selected_building, following) = (None, None, false);
                    }
                }
                Some(a @ (UiAction::SongBack | UiAction::Song | UiAction::SongNext)) => {
                    let on = a != UiAction::Song || !settings.plays();
                    match a {
                        UiAction::SongBack => jukebox.back(),
                        UiAction::SongNext => jukebox.next(),
                        _ if on => jukebox.go_on(),
                        _ => {}
                    }
                    settings.play(on);
                    keep_switches(&settings, &settings_path);
                }
                Some(UiAction::Nothing) | None => {}
            }

            controller.no_double_click = shop.hand().is_some() || shelf.busy();
            controller.drawing = shop.drawing() || shelf.shaping();
            controller.typing = naming.is_some() || reading;
            let clicked =
                controller.update(&mut camera, get_frame_time(), screen, world_size, over_ui);
            let ww = sim.world.width();
            let under = camera.screen_to_world(mouse_now, screen);
            let begun = is_mouse_button_pressed(MouseButton::Left) && !over_ui(mouse_now);
            let down = is_mouse_button_down(MouseButton::Left) && buying;
            shop.mouse(under, begun && buying, down, &mut sim, &cfg);
            shelf.shape(under, begun && buying, down, &mut sim, &cfg);
            let clicked = clicked.filter(|&click| {
                let at = camera.screen_to_world(click, screen);
                let house = entities::pick_building(&sim, at);
                if playing && buying && shelf.held().is_some() {
                    shelf.put(at, &mut sim, &cfg);
                    return false;
                }
                // While building, a click on a house picks it up.
                let free = playing && buying && shop.hand().is_none();
                !(free && house.is_some_and(|id| shelf.lift(id, &sim, &cfg)))
            });
            if let Some(click) = clicked {
                let world_pt = camera.screen_to_world(click, screen);
                let holding = shop.hand().is_some();
                let on = clicked_on(&sim, &cfg, playing, holding, world_pt, camera.scale, alpha);
                let shopping = shop.open;
                if on != Clicked::Put {
                    shop.open = false;
                    shop.put_away();
                }
                if on != Clicked::Cart {
                    offer.put_away();
                }
                match on {
                    Clicked::Put => shop.put(world_pt, &mut sim, &cfg),
                    Clicked::Cart => {
                        (selected, selected_building) = (None, None);
                        shelf.put_away();
                        offer.click(&sim);
                    }
                    Clicked::Placed(id) => {
                        (selected, selected_building) = (None, None);
                        // With the shop open the stand is a thing like any
                        // other, to move or to take back.
                        if fieldbook::is_stand(&sim, &cfg, id) && !shopping {
                            shelf.put_away();
                            fieldbook.open(&sim);
                        } else {
                            shop.pick(id);
                        }
                    }
                    Clicked::Villager(_) | Clicked::Building(_) | Clicked::Ground => {
                        selected = match on {
                            Clicked::Villager(id) => Some(id),
                            _ => None,
                        };
                        if selected.is_some() {
                            shelf.put_away();
                        }
                        selected_building = match on {
                            Clicked::Building(id) => Some(id),
                            _ => None,
                        };
                    }
                }
            }
            if let Some(text) = say {
                notice = Some((text, get_time() + OUTCOME_SECONDS));
            }
            if following && (controller.is_dragging() || controller.keys_panning()) {
                following = false;
            }
            if following && let Some(v) = selected.and_then(|id| sim.villager(id)) {
                let target = entities::villager_pos(v, ww, alpha);
                camera.follow(target, get_frame_time());
                camera.clamp_to(world_size, screen);
            }

            if !playing {
                let alpha = clock.alpha();
                let w = sim.world.width();
                let at = |tile: u32| vec2((tile % w) as f32 + 0.5, (tile / w) as f32 + 0.5);
                let mut spots = vec![at(sim.camp.tile)];
                spots.extend(sim.buildings.iter().map(|b| at(b.tile)));
                let step = (sim.villagers.len() / DIORAMA_VILLAGERS).max(1);
                spots.extend(
                    sim.villagers
                        .iter()
                        .step_by(step)
                        .take(DIORAMA_VILLAGERS)
                        .map(|v| entities::villager_pos(v, w, alpha)),
                );
                desk_camera.clamp_to(world_size, screen);
                let reach = |center: Vec2| {
                    let mut c = Camera {
                        center,
                        ..desk_camera
                    };
                    c.clamp_to(world_size, screen);
                    c.center
                };
                desk_camera.center = diorama.view(get_time(), &spots, desk_camera.center, reach);
            }
            // The screen can change size (going to play, a new monitor).
            camera.clamp_to(world_size, screen);
            desk_camera.clamp_to(world_size, screen);
            let view = if playing { camera } else { desk_camera };
            // Everything drawn shares the display's own pixels.
            let view = view.snapped(screen, screen_dpi_scale());
            let cal = sim.calendar(&cfg);
            // Beyond the world lies the same open sea as in it.
            let look = art::year::Look::today(&sim, &cfg);
            let deep = sea(look);
            clear_background(Color::from_rgba(deep[0], deep[1], deep[2], 255));
            // What was placed, with the thing in hand where it would go.
            let aim = (playing && buying && !over_ui(mouse_now))
                .then(|| shop.aim(camera.screen_to_world(mouse_now, screen), &mut sim, &cfg))
                .flatten();
            let house = (playing && buying && !over_ui(mouse_now))
                .then(|| shelf.aim(camera.screen_to_world(mouse_now, screen), &mut sim, &cfg))
                .flatten();
            let shape = (playing && buying && !over_ui(mouse_now))
                .then(|| shelf.aim_shape(camera.screen_to_world(mouse_now, screen), &mut sim, &cfg))
                .flatten();
            let fits = aim.filter(|a| a.can.is_ok());
            let fits = fits.map(|a| (a.hand.item, a.tile, a.hand.turn));
            let hidden = aim.and_then(|a| a.hand.moving);
            placed = decor::pieces(&sim, &cfg, hidden, fits);
            let ghost = match (fits, aim) {
                (Some(_), _) => placed.pop(),
                (None, Some(a)) => {
                    let hand = (a.hand.item, a.tile, a.hand.turn);
                    decor::held(&sim, &cfg, hand, a.hand.moving)
                }
                _ => None,
            };
            decor::stir(&mut placed, get_time());
            decor_sprites.prepare(look, &placed);
            decor_sprites.prepare(look, ghost.as_slice());
            decor_sprites.upload();
            decor_sprites.soften(&view);
            let budget = if first_frame {
                u32::MAX
            } else {
                BAKES_PER_FRAME
            };
            let built: Vec<_> = sim.buildings.iter().map(|b| (b.kind, b.tile)).collect();
            worn.update(&sim.world, sim.camp.tile, &built, ground_rules.path_nodes);
            chunks.set_town(Some(sim.camp.tile));
            // A well in hand shows what it would water.
            let well = house.filter(|a| a.kind == BuildingKind::Well && a.can.is_ok());
            chunks.set_fields(needs::fields(&sim, &cfg, well.map(|a| a.tile)));
            chunks.update(&sim.world, look, &worn.on, &view, screen, budget);
            chunks.draw(&view, screen);
            let t = get_time();
            render::falls::draw(&sim, t, &view, screen);
            let marks_found = finds::marks(&sim);
            if render::critters::presence(view.scale) > 0.0 {
                let d = cal.date;
                let scene = render::critters::Scene {
                    world: &sim.world,
                    camp: sim.camp.tile,
                    paths: &worn.on,
                    season: cal.season,
                    look,
                    day: terrarium_core::time::days_from_civil(d.year, d.month, d.day),
                    minute: cal.minute_of_day,
                };
                let feet = vec2(0.0, render::folk::FEET);
                let people = sim.villagers.iter().filter(|v| !v.sleeping);
                let people = people.map(|v| entities::villager_pos(v, ww, alpha) + feet);
                let seen = view.visible_world(screen);
                critters.prepare(cal.season);
                critters.update(&scene, seen, people, t, get_frame_time());
                critters.draw_water(&view, screen);
            } else {
                critters.clear();
            }
            sights.update(&sim, get_frame_time());
            sights.prepare(cal.season);
            sights.draw_water(&sim, t, &view, screen);
            // Close up, tufts, reeds, and flowers sway as sprites.
            if render::lod::chunk_level(view.real_scale()) == render::lod::Level::Full
                && render::lod::tier(view.scale) != render::lod::Tier::Far
            {
                let (min, max) = view.visible_world(screen);
                let bits = render::clutter::scatter(
                    &sim.world,
                    &worn.on,
                    Some(sim.camp.tile),
                    look,
                    min.x as i32 - 1,
                    min.y as i32 - 1,
                    max.x as i32 + 1,
                    max.y as i32 + 1,
                );
                // Nothing grows over a find.
                let mut bits = bits;
                bits.retain(|b| !marks_found.iter().any(|m| m.tile == b.tile));
                clutter_sprites.prepare(look);
                clutter_sprites.draw(&bits, t as f32, &view, screen);
            }
            let (from, to) = view.visible_world(screen);
            if render::lod::map_alpha(view.scale) < 1.0 {
                for p in placed.iter().filter(|p| p.item.flat()) {
                    if decor::in_view(p, from, to) {
                        decor_sprites.draw(p, WHITE, &view, screen);
                    }
                }
            }
            // What an event would look like, with the mouse on it.
            let mut spots = 0..layout.shelf.map_or(0, |_| shelf.spots().len());
            let on = |i: &usize| layout.slot(*i).is_some_and(|r| r.contains(mouse_now));
            let on = spots.find(on).filter(|_| playing);
            let planned = shelf.planned(on, &sim, &cfg);
            gathering.prepare(&sim, planned.as_ref());
            gathering.settle(&sim, get_frame_time());
            let laid = gather::laid(&sim);
            let mut guests = render::visitors::seen(&sim, &cfg, alpha, cal.season);
            for g in &mut guests {
                g.foot += decor::on_deck(&placed, g.foot - vec2(0.0, render::folk::FEET));
            }
            if render::lod::map_alpha(view.scale) < 1.0 {
                for l in laid.iter().filter(|l| l.bit.flat()) {
                    gathering.draw(l, t, WHITE, &view, screen);
                }
            }
            let darkness = 1.0 - terrarium_core::time::daylight(cal.minute_of_day) as f32 / 1000.0;
            let trader = render::cart::seen(&sim, darkness, offer.open());
            cart_sprites.prepare(&sim, trader.as_ref());
            // What the crate with the mouse on it would be filled from.
            let crates = crates!(view);
            let asked = crates.as_ref().and_then(|(c, _)| {
                let i = c
                    .pointed(mouse_now)
                    .filter(|_| !layout.contains(mouse_now))?;
                Some(sim.trade.visit()?.crates[i])
            });
            let sources = asked.map_or(Vec::new(), |o| sources.of(o, &sim, &cfg));
            // The visitor the mouse is on, and what they came to see.
            let free = playing
                && buying
                && !shelf.cards()
                && !shelf.busy()
                && shop.hand().is_none()
                && !crates.as_ref().is_some_and(|c| c.0.contains(mouse_now));
            let near = view.screen_to_world(mouse_now, screen);
            let guest = (free && !layout.contains(mouse_now))
                .then(|| render::visitors::over(&guests, near))
                .flatten();
            let sight = guest.and_then(|v| {
                let v = sim.visitors.here().iter().find(|x| x.id == v.id)?;
                Some(v.sees)
            });
            for p in placed.iter() {
                if sight == Some(terrarium_core::visitors::Sees::Thing(p.id)) {
                    decor_sprites.prepare_rim(p);
                }
            }
            let fair = sight == Some(terrarium_core::visitors::Sees::Fair);
            visitor_sprites.prepare(&guests, &laid, fair);
            map.update(&sim.world, look, &view);
            map.draw(&view, screen);
            find_sprites.draw(&marks_found, sim.world.width(), &view, screen);
            // As it is now: a click may have changed the home.
            let around = yard!(view);
            let preview = around.as_ref().filter(|_| !layout.contains(mouse_now));
            let preview = preview.and_then(|(y, f)| f.preview(y.pointed(mouse_now)?));
            let selection = Selection {
                villager: selected,
                building: selected_building.filter(|&id| !tend::is_home(&sim, id)),
                placed: shop.picked(),
                lifted: shelf.lifted().filter(|_| house.is_some()),
                preview,
                sight,
                lifts: planned.as_ref().is_some_and(|p| {
                    let paid = cfg.gatherings.def(p.kind).price > 0;
                    paid && sim.gather.booked().is_none()
                }),
            };
            // What the town needs has a name where it shows.
            let lack = (free && guest.is_none() && selected_building.is_none())
                .then_some(near)
                .filter(|_| selected.is_none() && !layout.contains(mouse_now))
                .and_then(|p| needs::pointed(&sim, &cfg, p, alpha));
            let sky = art::light::Sky::at(cal.minute_of_day);
            let windows = lights.panes.windows(&sim, cal.season, cal.minute_of_day);
            let hidden = entities::draw(
                &sim,
                &cfg,
                &view,
                screen,
                alpha,
                selection,
                t,
                &mut folk,
                &mut tree_sprites,
                &mut structure_sprites,
                look,
                (&marks_found, &find_sprites),
                (&decor_sprites, &placed),
                (&laid, &gathering),
                (trader.as_ref(), &cart_sprites, &sources),
                (&guests, &visitor_sprites),
                &critters,
                &sights,
                &mut mark_sprites,
                (&windows, sky.dark()),
            );
            critters.draw_air(&view, screen);
            // Over everything on the ground, and under the night.
            fog.update(&sim.world, get_frame_time());
            fog.draw(&view, screen, t);

            let far = render::lod::tier(view.scale) == render::lod::Tier::Far;
            let (from, to) = view.visible_world(screen);
            let own = placed
                .iter()
                .filter(|p| !far && decor::in_view(p, from - 12.0, to + 12.0));
            let own = own.flat_map(|p| decor_sprites.lights(p));
            let on = render::light::presence(view.scale);
            let mut sources = render::light::sources(&sim, own, on);
            sources.extend(render::light::firs(&sim, look, (from - 4.0, to + 4.0), on));
            let others = guests.iter().map(|g| g.foot);
            let others = others.chain(trader.iter().map(|c| c.trader.foot));
            let posts = render::light::posts(&sim, alpha, |v| gathering.shift(v.id), others);
            let now = render::light::Now {
                sky,
                windows: &windows,
                hidden: &hidden,
                sources: &sources,
                posts: &posts,
            };
            if let Some(speaker) = speaker.as_ref().filter(|_| ears.open()) {
                let birds = critters.shown().iter();
                let sight = sound::around::Sight {
                    cam: &view,
                    screen,
                    alpha,
                    dark: darkness,
                    birds: birds.filter(|c| c.who == art::kit::Critter::Bird).count(),
                    fires: &sources,
                };
                let around = sound::around::around(&sim, &cfg, &sight);
                let page = if fieldbook.is_open() {
                    1 + fieldbook.page() as u64
                } else if let Some(i) = letter {
                    1_000 + i as u64
                } else {
                    u64::from(ledger_open) * 999
                };
                let news = watch.news(sound::around::seen(&sim, page), t);
                if news.is_some() {
                    scene.make_way(t);
                }
                let news = news.map(|sound| Shot {
                    sound,
                    vol: 1.0,
                    pan: 0.0,
                    delay: 0.0,
                });
                let all = scene.play(&around, t, &mut dice);
                for shot in all.into_iter().chain(news) {
                    speaker.play(shot);
                }
            }
            let done = lights.draw(&now, &sim.world, &view, screen, t);
            if !done && darkness > 0.0 {
                draw_rectangle(
                    0.0,
                    0.0,
                    screen.x,
                    screen.y,
                    Color::new(0.04, 0.06, 0.18, darkness * NIGHT_ALPHA),
                );
                entities::draw_lights(&sim, &view, screen, darkness, (&decor_sprites, &placed));
            }
            if darkness > 0.0 {
                let all = &structure_sprites;
                entities::draw_home_light(&sim, selection, all, darkness, &view, screen);
                critters.draw_lights(&view, screen, t);
                sights.draw_lights(&sim, t, darkness, &view, screen);
            }
            needs::draw_rain(&sim, &cfg, t, &view, screen);
            gathering.draw_sky(&sim, t, &view, screen);
            entities::draw_mailbox(&sim, &view, screen, t);
            if let Some(p) = &planned {
                gathering.draw_plan(p, &sim, t, &view, screen);
            }

            // Far out the map is drawn, and nobody digs from there.
            let near_enough = render::lod::tier(view.scale) != render::lod::Tier::Far;
            if let Some(spade) = shelf.spade().filter(|_| playing && buying && near_enough) {
                digging.draw((&sim, &cfg, spade), &view, screen, t);
            }
            if let Some(s) = &shape {
                mark_sprites.draw_shape(s, &sim, &view, screen);
            }
            if let (Some(p), Some(a)) = (&ghost, aim) {
                decor_sprites.draw_ghost(p, a.can.is_ok(), &view, screen);
            }
            // The house in hand, or one that could be picked up: moving it
            // has its price on it.
            let priced = if let Some(a) = &house {
                let all = (&sim, &cfg);
                let foot = shelf::draw_held(a, &mut structure_sprites, all, &view, screen);
                matches!(a.held, shelf::Held::Moving(_)).then_some(foot)
            } else if playing
                && shelf.building()
                && shelf.held().is_none()
                && shop.hand().is_none()
                && !over_ui(mouse_now)
            {
                let at = camera.screen_to_world(mouse_now, screen);
                let id = entities::pick_building(&sim, at);
                let b = sim.buildings.iter().find(|b| Some(b.id) == id);
                b.filter(|b| b.complete()).map(|b| {
                    let foot = render::structures::foot(b.kind, b.tile, sim.world.width());
                    view.world_to_screen(foot, screen)
                })
            } else {
                None
            };

            let (modal, modal_lines, progress) = modal_view(
                &sim,
                &cfg,
                catch_up.as_ref(),
                Panels {
                    letter,
                    ledger: ledger_open,
                },
            );
            let st = view!(modal, modal_lines, progress);
            let plan = Plan::new(screen, s, side, (&sim, &cfg), &st, t);
            let layout = plan.layout;
            overlay.record_frame(get_frame_time() * 1e3);
            // The desktop shows only the world.
            if playing {
                let night = hud::by_night(darkness);
                let mouse = Mouse {
                    at: mouse_now,
                    down: is_mouse_button_down(MouseButton::Left),
                };
                if let Some(foot) = priced {
                    rack.hang_price(foot, layout.s, &cfg, night);
                }
                if let Some((yard, facts)) = &around {
                    let on = if layout.contains(mouse.at) {
                        Mouse::AWAY
                    } else {
                        mouse
                    };
                    tokens.draw(yard, facts, on, night);
                }
                if let Some((who, at, room)) = met!(&view, &layout) {
                    let on = if layout.contains(mouse.at) {
                        Mouse::AWAY
                    } else {
                        mouse
                    };
                    portrait.draw(&who, &at, room, on, night);
                }
                hud.draw(&plan, (&sim, &cfg), &st, mouse, night, t);
                portrait.draw_knobs(&layout, following, mouse, night);
                if let Some(c) = cards!() {
                    album.draw(&c, mouse, night);
                }
                if let (Some((all, top)), Some(v)) = (&crates, sim.trade.visit()) {
                    let free = !layout.contains(mouse.at);
                    let at = view.screen_to_world(mouse.at, screen);
                    let on = free && render::cart::over(&sim, at);
                    let on = on && !v.roll(sim.tick).moving;
                    crate_rack.draw(all, v, free.then_some(mouse.at), on, night);
                    if let Some(n) = cart::paying(&sim) {
                        crate_rack.draw_paid(n, *top, layout.s, night);
                    }
                }
                if modal.is_none() && render::lod::tier(view.scale) != render::lod::Tier::Far {
                    let gifts = render::visitors::gifts(&sim, &cfg);
                    let left = visits::left_at(&gifts, &guests, &placed, &decor_sprites);
                    boards.draw(&left, guest, layout.s, night, (&view, screen));
                    let spot = lack.and_then(|l| l.on_screen(&sim, &cfg, alpha, (&view, screen)));
                    if let (Some(l), Some(at)) = (lack, spot) {
                        boards.name_need(l.need, at, (layout.s, night), screen);
                    }
                }
                // An animal, where nothing else has the mouse.
                let animal = (free && guest.is_none() && lack.is_none() && !over_ui(mouse.at))
                    .then(|| sights.over(&sim, t, near))
                    .flatten()
                    .filter(|_| render::critters::presence(view.scale) > 0.5);
                if let Some((w, top)) = animal {
                    let top = view.world_to_screen(top, screen);
                    boards.name_animal(art::notes::name(w), top, (layout.s, night), screen);
                }
                let refused = shape.filter(|s| !s.marked).zip(shelf.spade());
                if let Some((s, r, spade)) = refused.and_then(|(s, d)| Some((s, s.can.err()?, d))) {
                    let (x, y) = sim.world.xy(s.tile as usize);
                    let top = view.world_to_screen(vec2(x as f32 + 0.5, y as f32), screen);
                    let why = render::digging::why(&sim, s.tile, r, spade);
                    boards.say_why(why, top, (layout.s, night), screen);
                }
                rack.draw(&shelf, &layout, (&sim, &cfg), mouse, night);
                if modal.is_none() && catch_up.is_none() {
                    let panel = shop.open.then(|| Panel::new(&shop, &layout, &sim, &cfg));
                    let bubble = Bubble::over(
                        &shop,
                        (&decor_sprites, &placed),
                        (&sim, &cfg),
                        &view,
                        &layout,
                    );
                    let held = aim.as_ref().map(|a| {
                        let top = ghost.map_or(Vec2::ZERO, |p| decor_sprites.top(&p));
                        (a, view.world_to_screen(top, screen))
                    });
                    let parts = (panel.as_ref(), bubble.as_ref(), held);
                    counter.draw(&shop, parts, &layout, (&sim, &cfg), mouse, night, t);
                }
                if let Some(text) = overlay.text(&sim, chunks.stats, window, &camera) {
                    hud.debug(&layout, text);
                }
                fieldbook.draw(&sim, mouse_position().into(), screen, s, t);
                match &notice {
                    Some((text, until)) if t < *until => {
                        hud.note(&layout, (text, *until), &cfg.economy.name, night, t);
                    }
                    _ => notice = None,
                }
            }

            if first_frame {
                first_frame = false;
                let ms = started.elapsed().as_secs_f32() * 1e3;
                overlay.set_startup_ms(ms);
                eprintln!("startup_ms={ms:.0}");
            }
        }

        if let Some(path) = &args.shot
            && get_time() >= f64::from(args.art_at.unwrap_or(3.0))
        {
            // Screen rows come bottom-up, which is what export_png expects.
            get_screen_data().export_png(&path.to_string_lossy());
            println!("wrote {}", path.display());
            std::process::exit(0);
        }
        pacer.end_frame();
        next_frame().await;
    }
}

fn main() -> ExitCode {
    let started = Instant::now();
    if std::env::args().len() > 1 {
        platform::print_to_terminal();
    }
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(msg) => {
            if !msg.is_empty() {
                eprintln!("{msg}");
            }
            eprintln!("{USAGE}");
            return if msg.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(2)
            };
        }
    };
    let cfg = match SimConfig::embedded() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("internal data error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let light = args.art_light.unwrap_or(art::preview::Light::Day);
    let world = args.art_scene == Some(art::world_sample::SampleScene::World);
    let season = args
        .art_season
        .unwrap_or(terrarium_core::time::Season::Summer);
    if let Some((dir, rows)) = &args.export_bakes {
        return match art::atlas::export_bakes(dir, rows) {
            Ok(n) => {
                println!("wrote {n} frames to {}", dir.display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("export bakes: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if let Some(path) = &args.atlas {
        let k = args.atlas_scale.unwrap_or(ATLAS_SCALE);
        return match art::atlas::shot(path, k) {
            Ok(n) => {
                println!("wrote {} ({n} sprites at {k}x)", path.display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("atlas: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if let Some(path) = &args.art_shot {
        let at = args.art_at.unwrap_or(2.0);
        let written = if let Some(scene) = args.decor_scene {
            art::decor_sample::shot(path, scene, season, light, at)
        } else if world {
            art::world_sample::shot(path, at, light, season, 3)
        } else {
            art::preview::shot(path, at, light, 4)
        };
        return match written {
            Ok(()) => {
                println!("wrote {}", path.display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("art shot: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if args.art_preview {
        if world {
            macroquad::Window::from_config(window_conf(), art::world_sample::run(light, season));
        } else {
            macroquad::Window::from_config(window_conf(), art::preview::run(light));
        }
        return ExitCode::SUCCESS;
    }
    if let Some(ticks) = args.bench_ticks {
        let villagers = args.bench_villagers.unwrap_or(DEFAULT_BENCH_VILLAGERS);
        bench::run(&cfg, args.seed.unwrap_or(42), ticks, villagers);
        return ExitCode::SUCCESS;
    }
    macroquad::Window::from_config(window_conf(), game(args, cfg, started));
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Result<Args, String> {
        parse_args(s.split_whitespace().map(String::from))
    }

    #[test]
    fn parses_flags() {
        let a = parse("--seed 9 --new --save x.sav").unwrap();
        assert_eq!(a.seed, Some(9));
        assert!(a.new_world);
        assert_eq!(a.save, Some(PathBuf::from("x.sav")));
    }

    #[test]
    fn a_click_goes_to_villagers_and_never_to_finds() {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        let tile = sim.finds.items()[0].tile;
        let w = sim.world.width();
        let at = vec2((tile % w) as f32 + 0.5, (tile / w) as f32 + 0.5);
        let on = |sim: &SimState, playing| clicked_on(sim, &cfg, playing, false, at, 24.0, 1.0);
        assert_eq!(on(&sim, true), Clicked::Ground, "it is not yours to take");
        // A villager stands right on it.
        let v = &mut sim.villagers[0];
        (v.tile, v.next, v.progress) = (tile, None, 0);
        v.prev_fp = v.fp(w);
        let id = v.id;
        assert_eq!(on(&sim, true), Clicked::Villager(id));
        let desktop = on(&sim, false);
        assert_eq!(desktop, Clicked::Ground, "nothing to click there");
    }

    #[test]
    fn a_click_puts_down_what_is_in_hand_or_opens_what_was_placed() {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        sim.overseer.grant(500, &cfg.economy);
        let (camp, w) = (sim.camp.tile, sim.world.width());
        let tile = (0..20 * w)
            .map(|k| camp - 10 * w + k)
            .find(|&t| sim.can_place(1, t, 0, None, &cfg).is_ok())
            .unwrap();
        let path = sim.place(1, tile, 0, &cfg).unwrap();
        let mut somebody = sim.villagers[0].clone();
        sim.villagers.clear();
        let at = vec2((tile % w) as f32 + 0.5, (tile / w) as f32 + 0.5);
        let on = |sim: &SimState, playing, holding| {
            clicked_on(sim, &cfg, playing, holding, at, 24.0, 1.0)
        };
        assert_eq!(on(&sim, true, false), Clicked::Placed(path));
        assert_eq!(on(&sim, true, true), Clicked::Put);
        for holding in [false, true] {
            assert_eq!(on(&sim, false, holding), Clicked::Ground, "the desktop");
        }
        // Somebody walking there is easier to lose than a path.
        let v = &mut somebody;
        (v.tile, v.next, v.progress) = (tile, None, 0);
        v.prev_fp = v.fp(w);
        sim.villagers.push(somebody);
        assert!(matches!(on(&sim, true, false), Clicked::Villager(_)));
        assert_eq!(on(&sim, true, true), Clicked::Put);
    }

    #[test]
    fn bench_tick_count_is_optional() {
        assert_eq!(
            parse("--bench").unwrap().bench_ticks,
            Some(DEFAULT_BENCH_TICKS)
        );
        assert_eq!(parse("--bench 500").unwrap().bench_ticks, Some(500));
        assert_eq!(
            parse("--bench --villagers 50").unwrap().bench_villagers,
            Some(50)
        );
        let a = parse("--bench --seed 3").unwrap();
        assert_eq!(
            (a.bench_ticks, a.seed),
            (Some(DEFAULT_BENCH_TICKS), Some(3))
        );
    }

    #[test]
    fn start_mode_flags_override_settings() {
        use settings::StartMode;
        assert_eq!(parse("").unwrap().start_in, None);
        assert_eq!(parse("--window").unwrap().start_in, Some(StartMode::Window));
        assert_eq!(
            parse("--wallpaper --seed 1").unwrap().start_in,
            Some(StartMode::Wallpaper)
        );
        assert_eq!(
            parse("--wallpaper --window").unwrap().start_in,
            Some(StartMode::Window)
        );
    }

    #[test]
    fn rejects_unknown_and_bad_values() {
        assert!(parse("--wat").is_err());
        let a = parse("--southern --dev").unwrap();
        assert!(a.southern && a.dev);
        let a = parse("--new").unwrap();
        assert!(!a.southern && !a.dev);
        assert!(parse("--seed abc").is_err());
        assert!(parse("--seed").is_err());
        assert!(parse("--villagers many").is_err());
    }

    #[test]
    fn art_sample_flags() {
        assert!(parse("--art-preview").unwrap().art_preview);
        assert!(!parse("").unwrap().art_preview);
        let a = parse("--art-shot a.png --at 3.5 --light night").unwrap();
        assert_eq!(a.art_shot, Some(PathBuf::from("a.png")));
        assert_eq!(a.art_at, Some(3.5));
        assert_eq!(a.art_light, Some(art::preview::Light::Night));
        assert!(parse("--light noon").is_err());
        assert!(parse("--at soon").is_err());
        assert!(parse("--art-shot").is_err());
    }

    #[test]
    fn sample_scene_and_season_flags() {
        use art::world_sample::SampleScene;
        use terrarium_core::time::Season;
        let a = parse("--art-shot w.png --scene world --season autumn").unwrap();
        assert_eq!(a.art_scene, Some(SampleScene::World));
        assert_eq!(a.art_season, Some(Season::Autumn));
        assert_eq!(parse("").unwrap().art_scene, None);
        assert!(parse("--scene").is_err());
        assert!(parse("--scene castle").is_err());
        let a = parse("--art-shot s.png --scene corner").unwrap();
        assert_eq!(a.decor_scene, Some(art::decor_sample::Scene::Corner));
        assert_eq!(a.art_scene, None);
        assert!(parse("--season monsoon").is_err());
    }

    #[test]
    fn zoom_flag() {
        assert_eq!(parse("--zoom 3.5").unwrap().zoom, Some(3.5));
        assert_eq!(parse("").unwrap().zoom, None);
        assert!(parse("--zoom").is_err());
        assert!(parse("--zoom far").is_err());
        assert!(parse("--zoom -2").is_err());
        assert_eq!(parse("--look -40,12.5").unwrap().look, Some((-40.0, 12.5)));
        assert!(parse("--look").is_err());
        assert!(parse("--ledger").unwrap().ledger && !parse("--dev").unwrap().ledger);
        let a = parse("--open villager --open chronicle").unwrap();
        assert_eq!(a.open, [StartOpen::Villager, StartOpen::Chronicle]);
        assert!(parse("--open").is_err() && parse("--open sesame").is_err());
        assert!(parse("--shop").unwrap().shop && !parse("--dev").unwrap().shop);
        assert!(parse("--look 4").is_err());
        assert!(parse("--look a,b").is_err());
    }

    #[test]
    fn game_shot_flag() {
        let a = parse("--shot w.png --at 4").unwrap();
        assert_eq!(a.shot, Some(PathBuf::from("w.png")));
        assert_eq!(a.art_at, Some(4.0));
        assert_eq!(parse("").unwrap().shot, None);
        assert!(parse("--shot").is_err());
    }

    /// Night pictures by day: only for a picture, so no real save changes.
    #[test]
    fn hour_flag_is_for_pictures_only() {
        assert_eq!(parse("--shot w.png --hour 22").unwrap().hour, Some(22));
        assert_eq!(parse("--hour 0 --shot w.png").unwrap().hour, Some(0));
        assert_eq!(parse("--shot w.png").unwrap().hour, None);
        assert!(parse("--hour 22").is_err(), "not without --shot");
        assert!(parse("--shot w.png --hour 24").is_err());
        assert!(parse("--shot w.png --hour dusk").is_err());
        assert!(parse("--shot w.png --hour").is_err());
    }

    #[test]
    fn atlas_flags() {
        let a = parse("--atlas sprites.png").unwrap();
        assert_eq!(a.atlas, Some(PathBuf::from("sprites.png")));
        assert_eq!(a.atlas_scale, None, "the default scale is picked later");
        assert_eq!(
            parse("--atlas s.png --scale 4").unwrap().atlas_scale,
            Some(4)
        );
        assert_eq!(parse("--scale 16").unwrap().atlas_scale, Some(16));
        assert_eq!(parse("").unwrap().atlas, None);
        assert!(parse("--atlas").is_err());
        assert!(parse("--scale").is_err());
        assert!(parse("--scale 0").is_err());
        assert!(parse("--scale 17").is_err());
        assert!(parse("--scale big").is_err());
    }

    #[test]
    fn export_bakes_flag() {
        let a = parse("--export-bakes out hut pine").unwrap();
        assert_eq!(
            a.export_bakes,
            Some((
                PathBuf::from("out"),
                vec!["hut".to_string(), "pine".to_string()]
            ))
        );
        let a = parse("--export-bakes out well --scale 2").unwrap();
        assert_eq!(
            a.export_bakes,
            Some((PathBuf::from("out"), vec!["well".to_string()]))
        );
        assert_eq!(a.atlas_scale, Some(2), "the next flag is read as a flag");
        assert_eq!(parse("").unwrap().export_bakes, None);
        assert!(parse("--export-bakes").is_err());
        assert!(parse("--export-bakes out").is_err(), "needs a family");
    }
}
