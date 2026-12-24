# TDD evidence: no console window beside the game

Source: the user asked for it (2026-12-23).

| RED | GREEN |
|---|---|
| f9b60a8: the exe was marked 3 (console), not 2 (windows) | the commit after it: 547 app and 393 sim tests passed |

| # | Guarantee | Test |
|---|---|---|
| 1 | Windows opens no console for the game | `tests/console.rs` |
| 2 | What it prints still reaches a program that runs it, exit codes too | `tests/console.rs` |

Checked by hand, with a scratch script: `--help` and an unknown flag print to a (hidden) console they are started from, output goes to a pipe and a file, and with nowhere to print at all nothing crashes. PowerShell and cmd do not wait for such a program to end: `| Out-Host` makes PowerShell wait.

Not tried: a double-click on the user's screen.
