//! Starting the game opens the game, and no console window beside it, but
//! what it prints still reaches whoever runs it from a program or a script.

use std::process::Command;

const GAME: &str = env!("CARGO_BIN_EXE_terrarium");

/// Windows opens a console for a program marked 3 (console), and none for
/// one marked 2 (windows).
#[cfg(windows)]
#[test]
fn the_game_opens_no_console_window() {
    let exe = std::fs::read(GAME).unwrap();
    let word = |at: usize| u16::from_le_bytes([exe[at], exe[at + 1]]);
    let header = usize::from(word(0x3c));
    assert_eq!(&exe[header..header + 4], b"PE\0\0");
    assert_eq!(word(header + 0x5c), 2);
}

#[test]
fn what_it_prints_can_still_be_read() {
    let help = Command::new(GAME).arg("--help").output().unwrap();
    assert!(help.status.success());
    let said = String::from_utf8(help.stderr).unwrap();
    assert!(said.contains("--art-preview"), "{said}");

    let wrong = Command::new(GAME).arg("--no-such-flag").output().unwrap();
    assert_eq!(wrong.status.code(), Some(2));
    assert!(!wrong.stderr.is_empty());
}
