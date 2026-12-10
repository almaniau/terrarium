//! Terrarium: window, main loop, frame pacing, autosave.

mod bench;
mod camera;
mod clock;
mod debug;
mod pacing;
mod platform;
mod render;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use macroquad::miniquad::conf::Icon;
use macroquad::prelude::*;
use terrarium_core::rng::SplitMix64;
use terrarium_core::save::{self, LoadOutcome};
use terrarium_core::{SimConfig, SimState};

use camera::{Camera, CameraController};
use clock::SimClock;
use debug::DebugOverlay;
use pacing::FramePacer;
use render::ChunkCache;
use render::paint::{DEEP, icon_rgba};

#[global_allocator]
static GLOBAL: debug::CountingAlloc = debug::CountingAlloc;

const AUTOSAVE_EVERY: Duration = Duration::from_secs(60);
const MAX_TICKS_PER_FRAME: u32 = 20;
const BAKES_PER_FRAME: u32 = 4;
const NOTICE_SECONDS: f64 = 8.0;
const DEFAULT_BENCH_TICKS: u64 = 36_000; // one real hour at 10 Hz

const USAGE: &str = "\
usage: terrarium [--seed N] [--new] [--save PATH] [--bench [TICKS]]
  --seed N        world seed for a new world (ignored when a save is loaded)
  --new           start a new world; an existing save is kept as <save>.replaced-<unix time>
  --save PATH     save file location (default: <user data dir>/Terrarium/world.sav)
  --bench [TICKS] headless benchmark, default 36000 ticks; prints timings and exits
controls: WASD/arrows or drag to pan, wheel to zoom, double-click to center, F3 debug overlay";

#[derive(Debug, Default, PartialEq)]
struct Args {
    seed: Option<u64>,
    new_world: bool,
    save: Option<PathBuf>,
    bench_ticks: Option<u64>,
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
            "-h" | "--help" => return Err(String::new()),
            other => return Err(format!("unknown argument: {other}")),
        }
        if pending.is_none() {
            pending = it.next();
        }
    }
    Ok(a)
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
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
        let sim = SimState::new(seed, cfg).expect("embedded config produces a valid world");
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
    match save::load_with_recovery(path, unix_now()) {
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
    Conf {
        window_title: "Terrarium".into(),
        window_width: 1280,
        window_height: 720,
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

fn draw_notice(text: &str, screen: Vec2) {
    let dims = measure_text(text, None, 22, 1.0);
    let x = (screen.x - dims.width) * 0.5;
    draw_rectangle(
        x - 12.0,
        screen.y - 56.0,
        dims.width + 24.0,
        36.0,
        Color::new(0.0, 0.0, 0.0, 0.6),
    );
    draw_text(text, x, screen.y - 31.0, 22.0, WHITE);
}

async fn game(args: Args, cfg: SimConfig, started: Instant) {
    let save_path = args.save.clone().unwrap_or_else(default_save_path);
    let (mut sim, first_notice) = load_or_create(&args, &cfg, &save_path);
    let mut notice = first_notice.map(|n| (n, get_time()));

    let world_size = vec2(sim.world.width() as f32, sim.world.height() as f32);
    let mut camera = Camera::new(world_size * 0.5, 4.0);
    let mut controller = CameraController::default();
    let mut chunks = ChunkCache::new(&sim.world);
    let mut pacer = FramePacer::new();
    let mut clock = SimClock::new(Instant::now(), MAX_TICKS_PER_FRAME);
    let mut overlay = DebugOverlay::new(0.0);
    let mut last_save = Instant::now();
    let mut first_frame = true;
    let sea = Color::from_rgba(DEEP[0], DEEP[1], DEEP[2], 255);

    prevent_quit();
    loop {
        let window = pacer.begin_frame();

        let ticks = clock.advance(Instant::now());
        if ticks > 0 {
            let t = Instant::now();
            for _ in 0..ticks {
                sim.step(&cfg);
            }
            overlay.record_tick(t.elapsed().as_secs_f32() * 1e3 / ticks as f32);
        }

        if last_save.elapsed() >= AUTOSAVE_EVERY {
            if write_save(&save_path, &sim).is_err() {
                notice = Some((
                    "Autosave failed. Check disk space and permissions.".into(),
                    get_time(),
                ));
            }
            last_save = Instant::now();
        }
        if is_quit_requested() {
            let _ = write_save(&save_path, &sim);
            break;
        }

        if window.renders() {
            let screen = vec2(screen_width(), screen_height());
            if is_key_pressed(KeyCode::F3) {
                overlay.visible = !overlay.visible;
            }
            controller.update(&mut camera, get_frame_time(), screen, world_size);

            clear_background(sea);
            let budget = if first_frame {
                u32::MAX
            } else {
                BAKES_PER_FRAME
            };
            chunks.update(&sim.world, &camera, screen, budget);
            chunks.draw(&camera, screen);
            overlay.record_frame(get_frame_time() * 1e3);
            overlay.draw(&sim, chunks.stats, window, &camera);

            if let Some((text, since)) = &notice {
                if get_time() - since < NOTICE_SECONDS {
                    draw_notice(text, screen);
                } else {
                    notice = None;
                }
            }

            if first_frame {
                first_frame = false;
                let ms = started.elapsed().as_secs_f32() * 1e3;
                overlay.set_startup_ms(ms);
                eprintln!("startup_ms={ms:.0}");
            }
        }

        pacer.end_frame();
        next_frame().await;
    }
}

fn main() -> ExitCode {
    let started = Instant::now();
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
    if let Some(ticks) = args.bench_ticks {
        bench::run(&cfg, args.seed.unwrap_or(42), ticks);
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
    fn bench_tick_count_is_optional() {
        assert_eq!(
            parse("--bench").unwrap().bench_ticks,
            Some(DEFAULT_BENCH_TICKS)
        );
        assert_eq!(parse("--bench 500").unwrap().bench_ticks, Some(500));
        let a = parse("--bench --seed 3").unwrap();
        assert_eq!(
            (a.bench_ticks, a.seed),
            (Some(DEFAULT_BENCH_TICKS), Some(3))
        );
    }

    #[test]
    fn rejects_unknown_and_bad_values() {
        assert!(parse("--wat").is_err());
        assert!(parse("--seed abc").is_err());
        assert!(parse("--seed").is_err());
    }
}
