# Sounds in time with the work, slower swings, and rain

The user: "The sounds dont feel correct because they aren't synced with the animations, sync and make the animation for things play out slower. Also the thunderstorm sounds dont feel correct at all. Take a look at how animal crossing does their ambiance"

## What was wrong

- Tools came down 2.5 times a second, and a sound was made for only every second or third of them.
- Nothing made up for the way to the speakers: three blocks of 1024 samples, about 70 ms by calculation. Now 35 to 45 ms are on the way (measured with silence), and every sound is started that much earlier.
- The cart was heard to stop as it set out.
- Rain was drawn and made no sound. The wind and the sea were cloth at a quarter of its speed: 83% and 76% of them lay below 300 Hz, where thunder rumbles.

## What is guaranteed

| Guarantee | Test |
|---|---|
| The next blow is when the tool comes down, also after days of running | `art/acts.rs` `the_next_blow_is_when_the_tool_comes_down` |
| A second or more between blows, and a breath after each round | `work_goes_at_an_easy_pace_with_a_breath_in_between` |
| A tool is raised before it comes down | `a_tool_is_raised_before_it_comes_down` |
| Earth leaves the spade when it is heard to land | `earth_leaves_the_spade_when_it_is_heard_to_land` |
| Right beside somebody no blow is silent | `sound/scene.rs` `right_beside_somebody_no_blow_is_silent` |
| A sound is heard when it is due, however much is ahead of it | `sound/speaker.rs` `a_sound_is_heard_when_it_is_due_however_much_is_ahead_of_it` |
| The cart is heard as it stops | `sound/around.rs` `the_cart_is_heard_as_it_stops_and_not_as_it_sets_out` |
| Rain that is drawn is heard, with no wind in it | `rain_that_is_drawn_is_heard_and_no_wind_howls_in_it` |
| Rain has no holes, goes on when the player does something, and only a storm has thunder, seldom | `sound/scene.rs`, two tests |
| Only thunder rumbles | `sound/mixer.rs` `only_thunder_rumbles` |

RED: 9b820e9 does not compile without the new parts. GREEN: 759 app tests, clippy and fmt clean, the same world hash (core untouched), bench targets PASS.

## What Animal Crossing does

- Rain thins the music's high notes so that the drops stay clear ([Famitsu](https://www.famitsu.com/news/202009/08205356.html), [Denfaminico](https://news.denfaminicogamer.jp/kikakuthetower/200906b), one talk), and drums drop out of the music when it rains ([GameMusic](https://gamemusic.net/?p=20207), a player's essay).
- Its rain is falling drops that splatter on the ground, and its storm is that with thunder now and then ([Nookipedia](https://www.nookipedia.com/wiki/Soundscape)). Thunderstorms come only in heavy rain ([Nookipedia](https://nookipedia.com/wiki/Weather), from a caption).
- No source was found on how loud or how often thunder is, or on how swings and sounds are timed.

## Not checked

Nobody has heard it yet but on the listening page (`target/sound-sample/Terrarium sounds, in time.html`), and the timing has not been measured by ear in the running game.
