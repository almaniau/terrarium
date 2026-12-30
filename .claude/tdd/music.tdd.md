# Background songs and a small music player

Source: the user, 2026-12-29: Apple Cider, Bossa Town, Cozy Puzzle, "and everything in the second list except bright eyes and cozy puzzle 3", and "add a mini music player to change songs aswell". No plan file.

## RED, then GREEN
| RED | GREEN |
|---|---|
| 87ced0f: the app tests do not build (no `Reader`, `Deck`, `Jukebox`, `Player`, `Settings::music`, `Layout::player`) | 790 app tests and 2 more pass, 5 ignored |

## What is guaranteed
| # | Guarantee | Test |
|---|---|---|
| 1 | What `scripts/qoa.mjs` packs comes out again; a broken file never crashes the reader | `qoa.rs` |
| 2 | All 11 songs play to their end, none is cut off, clips, or stands out in loudness | `music.rs: every_song_plays_to_its_end_and_is_as_loud_as_the_others` |
| 3 | Everyone who made a song is named in `assets/music/CREDITS.md` with a link, and in the player | `whoever_made_a_song_is_named_with_it` |
| 4 | Music fades in and out without a click, and goes on where it was | `music_comes_and_goes_softly_and_goes_on_where_it_was` |
| 5 | Each song comes once before any comes again, never twice in a row | `every_song_comes_once_before_any_comes_again` |
| 6 | 20 s of quiet between songs; whoever presses a button does not wait | `between_two_songs_it_is_quiet_for_a_while`, `whoever_asks_for_a_song_does_not_wait` |
| 7 | A song is about as loud as the town at work | `mixer.rs: music_plays_under_the_sounds_and_no_louder_than_the_town` |
| 8 | On by default, also in older settings; a switch of its own; asking for music turns the sound on | `settings.rs` |
| 9 | The tray menu has Music and Next song | `desktop.rs` |
| 10 | The player overlaps nothing in six window sizes, each button does what it shows and has a name | `ui.rs`, `hud.rs` |

## Measured
- 40 MB of songs, compiled into the game. 88 s of a song take 0.14 s of work.
- Pictures: `TERRARIUM_ART=player`.

## Not covered
- Not heard from real speakers: the tests read the samples. `platform::away` (music stops after 10 min without mouse or keys) has no test.
- The player is hidden while the shop is open, and in small windows with the story open.
