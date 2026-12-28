# What the town sounds like

**Asked for:** ambient noise and small sound effects. Turned down on the way: field recordings ("too real"), and tones made in code ("sounds claude"). Chosen: handled objects ("Yes, much better").

| Guarantee | Test |
|---|---|
| No two takes of a sound are alike | `sound/hand.rs`: every_take_is_a_little_different |
| Every sound is heard, ends, and never breaks up, even in a crowd | `sound/mixer.rs`: every_sound_is_heard_and_ends, a_crowd_of_sounds_never_breaks_up |
| Off fades out without a click, and nothing starts while it is off | turned_down_it_fades_and_then_nothing_is_kept |
| A blow is heard as the tool comes down | `sound/scene.rs`: a_blow_is_heard_as_it_lands; `acts.rs`: the_next_blow_is_when_the_tool_comes_down |
| Thirty people at work still leave quiet | work_leaves_room_for_quiet |
| Only what is on the screen is heard | `sound/around.rs`: the_fire_is_heard_where_it_burns_and_from_close_by, birds_by_day_and_crickets_by_night, the_sea_drowns_the_wind, who_is_drawn_at_work_is_heard_at_work |
| Opening the game, or coming back to it, replays nothing | opening_the_game_is_no_news, a_long_break_is_not_caught_up_on |
| The wallpaper is silent unless asked, and so is a window behind another | the_wallpaper_is_silent_unless_asked |
| The switches are in the tray and remembered | `desktop.rs`: the_switches_work_from_anywhere; `settings.rs`: a_switch_flips_only_its_own_setting |

RED: 16 failed. GREEN: 701 app tests. By hand: `write_samples` writes what the game would play; it is within about 2 dB of the page that was approved. `blocks_go_out_as_fast_as_they_are_heard` plays two seconds of silence on real speakers.

No new library: Windows' own wave output. Linux and macOS stay silent for now. The world and the save format (v24) are untouched. The recordings are Kenney's (CC0), 0.5 MB.
