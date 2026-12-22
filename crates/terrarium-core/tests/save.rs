//! Save round-trip, corruption detection, and backup recovery.

use std::fs;
use std::path::PathBuf;

use terrarium_core::save::{self, LoadOutcome, SaveError};
use terrarium_core::{SimConfig, SimState};

fn sim(ticks: u64) -> (SimConfig, SimState) {
    let cfg = SimConfig::embedded().unwrap().with_fast_clock();
    let mut s = SimState::new(5, &cfg).unwrap();
    for _ in 0..ticks {
        s.step(&cfg);
    }
    (cfg, s)
}

/// Fresh, empty directory per test under the target dir.
fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn encode_decode_round_trip_preserves_hash() {
    let (_, s) = sim(50);
    let bytes = save::encode(&s, 1_700_000_000).unwrap();
    let loaded = save::decode(&bytes, &SimConfig::embedded().unwrap().with_fast_clock()).unwrap();
    assert_eq!(loaded.sim.hash(), s.hash());
    assert_eq!(loaded.saved_at_unix, 1_700_000_000);
}

#[test]
fn loaded_sim_continues_identically() {
    let (cfg, mut a) = sim(50);
    let mut b = save::decode(&save::encode(&a, 0).unwrap(), &cfg)
        .unwrap()
        .sim;
    for _ in 0..500 {
        a.step(&cfg);
        b.step(&cfg);
    }
    assert_eq!(a.hash(), b.hash());
}

#[test]
fn save_is_compact() {
    let (_, s) = sim(0);
    let bytes = save::encode(&s, 0).unwrap();
    // Nine islands of about 400 KB each.
    assert!(
        bytes.len() < 9 * 420 * 1024,
        "save is {} bytes",
        bytes.len()
    );
}

#[test]
fn detects_corruption() {
    let (_, s) = sim(0);
    let mut bytes = save::encode(&s, 0).unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0xFF;
    assert!(matches!(
        save::decode(&bytes, &SimConfig::embedded().unwrap().with_fast_clock()),
        Err(SaveError::Checksum { .. })
    ));
}

#[test]
fn detects_truncation_and_bad_magic() {
    let (_, s) = sim(0);
    let bytes = save::encode(&s, 0).unwrap();
    assert!(matches!(
        save::decode(
            &bytes[..bytes.len() - 10],
            &SimConfig::embedded().unwrap().with_fast_clock()
        ),
        Err(SaveError::Truncated)
    ));
    assert!(matches!(
        save::decode(
            b"PNG\0not a save at all",
            &SimConfig::embedded().unwrap().with_fast_clock()
        ),
        Err(SaveError::BadMagic)
    ));
}

#[test]
fn rejects_newer_format_version() {
    let (_, s) = sim(0);
    let mut bytes = save::encode(&s, 0).unwrap();
    bytes[4..8].copy_from_slice(&(save::FORMAT_VERSION + 1).to_le_bytes());
    assert!(matches!(
        save::decode(&bytes, &SimConfig::embedded().unwrap().with_fast_clock()),
        Err(SaveError::TooNew(_))
    ));
}

#[test]
fn write_rotates_backup() {
    let dir = temp_dir("rotate");
    let path = dir.join("world.sav");
    let (cfg, mut s) = sim(0);
    save::write(&path, &s, 1).unwrap();
    let first = s.hash();
    s.step(&cfg);
    save::write(&path, &s, 2).unwrap();

    let main = save::decode(&fs::read(&path).unwrap(), &cfg).unwrap();
    let bak = save::decode(&fs::read(save::backup_path(&path)).unwrap(), &cfg).unwrap();
    assert_eq!(main.sim.hash(), s.hash());
    assert_eq!(bak.sim.hash(), first);
}

#[test]
fn recovers_from_backup_and_sets_corrupt_file_aside() {
    let dir = temp_dir("recover");
    let path = dir.join("world.sav");
    let (cfg, mut s) = sim(0);
    save::write(&path, &s, 1).unwrap();
    let good = s.hash();
    s.step(&cfg);
    save::write(&path, &s, 2).unwrap();
    fs::write(&path, b"TRRM garbage").unwrap();

    match save::load_with_recovery(&path, 99, &cfg) {
        LoadOutcome::RecoveredFromBackup {
            loaded, set_aside, ..
        } => {
            assert_eq!(loaded.sim.hash(), good);
            assert!(set_aside.unwrap().exists());
            assert!(!path.exists(), "corrupt main must be moved aside");
        }
        other => panic!("expected recovery, got {other:?}"),
    }
    // The next write must not rotate garbage over the good backup.
    save::write(&path, &s, 3).unwrap();
    let bak = save::decode(&fs::read(save::backup_path(&path)).unwrap(), &cfg).unwrap();
    assert_eq!(bak.sim.hash(), good);
}

#[test]
fn missing_save_is_reported_as_no_save() {
    let dir = temp_dir("missing");
    assert!(matches!(
        save::load_with_recovery(
            &dir.join("world.sav"),
            0,
            &SimConfig::embedded().unwrap().with_fast_clock()
        ),
        LoadOutcome::NoSave
    ));
}

#[test]
fn both_files_bad_is_unrecoverable_and_nothing_is_deleted() {
    let dir = temp_dir("unrecoverable");
    let path = dir.join("world.sav");
    fs::write(&path, b"junk").unwrap();
    fs::write(save::backup_path(&path), b"junk").unwrap();
    assert!(matches!(
        save::load_with_recovery(&path, 7, &SimConfig::embedded().unwrap().with_fast_clock()),
        LoadOutcome::Unrecoverable { .. }
    ));
    let kept = fs::read_dir(&dir).unwrap().count();
    assert_eq!(kept, 2, "both bad files must be preserved under new names");
}

/// Saves from before villagers walked in 4 directions hold paths with
/// diagonal steps. They load as they are, and each is walked as two
/// straight steps over open ground.
#[test]
fn a_saved_path_with_diagonal_steps_is_walked_in_straight_ones() {
    use terrarium_core::ai::{Action, Leg, Stage};
    use terrarium_core::path::passable;
    let cfg = SimConfig::embedded().unwrap();
    let mut s = SimState::new(42, &cfg).unwrap();
    let (n, w) = (s.world.len() as u32, s.world.width());
    // Level open ground, 4 tiles each way.
    let at = (0..n - 5 * w)
        .find(|&t| {
            t % w < w - 5
                && (0..16).all(|k| {
                    let i = t + k / 4 * w + k % 4;
                    passable(&s.world, i)
                        && s.world.is_known(i as usize)
                        && s.world.level_at(i as usize) == s.world.level_at(t as usize)
                })
        })
        .expect("a clearing");
    let end = at + 3 * w + 3;
    let v = &mut s.villagers[0];
    let id = v.id;
    (v.tile, v.next, v.progress) = (at, None, 0);
    (v.task.action, v.task.stage) = (Action::Wander, Stage::Walk(Leg::Target));
    v.task.score = 1_000_000; // nothing better to do on the way
    // Last step first: three diagonal steps to the south-east.
    v.path = vec![end, at + 2 * w + 2, at + w + 1];
    let bytes = save::encode(&s, 0).unwrap();
    let mut back = save::decode(&bytes, &cfg).unwrap().sim;
    assert_eq!(back.hash(), s.hash(), "loading changes nothing");
    let mut steps = 0;
    for _ in 0..200 {
        let before = back.villager(id).unwrap().tile;
        back.step(&cfg);
        let here = back.villager(id).unwrap().tile;
        if here != before {
            let d = here.abs_diff(before);
            assert!(d == 1 || d == w, "a diagonal step");
            steps += 1;
        }
        if here == end {
            break;
        }
    }
    assert_eq!(back.villager(id).unwrap().tile, end, "they got there");
    assert_eq!(steps, 6);
}
