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
| Rain has no holes, goes on when the player does something, and falls harder in a storm | `sound/scene.rs`, two tests |
| No weather rumbles or hisses | `sound/mixer.rs` `no_weather_rumbles_or_hisses` |
| No drop or bird stands out from the weather | `no_drop_or_bird_stands_out_from_the_weather` |
| Wind, sea, and the hush of rain are smooth and take their time | `wind_and_sea_are_smooth_and_take_their_time` |
| A minute of rain is quickly mixed | `a_minute_of_rain_is_quickly_mixed` (0.3 s) |

RED: 9b820e9 does not compile without the new parts. GREEN: 765 app tests, clippy and fmt clean, the same world hash (core untouched), bench targets PASS.

## The second try at the weather

The user, on the page: "Why does the weather sound like thunder? its not even thundering and it doesnt match the vibe at all. Just simple wind effects/whnatever fits the weather like animal crossings". With the low part gone it still rolled: single strokes of cloth, slowed down, get louder and softer in lumps (the wind strayed 72% from its own slow rise and fall). Now wind, sea, and the hush of rain are cut from moving air: many short strokes one into the other (7%; noise of the same shape has 5%). RED 0.56 in the game's own test. Thunder is gone.

## The third try at the weather

The user: "It sounds harsh instead of smooth". It was even, but 42% of the wind and 71% of the rain's hush lay above 1 kHz, drops had an edge, and a bird was six times as loud as the breeze (RED). Now 3% and 4% do, drops have no edge, and birds are half as loud. `SOFT` in `hand.rs` moves all of it up or down; 1.0 and 0.68 were put on the page.

## The fourth try at the weather

The user: "Just look at how animal crossing does their ambience, this version is hard to listen to because its scaratchy". All of it was still made of cloth, and each raindrop was a scrap of it (roughness 1.68, where even noise has 0.34). RED: `no_weather_is_made_of_cloth`, `wind_is_heard_in_the_trees_and_nowhere_else`.

Now sea and leaves are two CC0 recordings by BigSoundBank (0265, 0659), softened and warmed (`target/tools/nature.py`: 150 Hz to 2.6 kHz, minus 4.5 dB an octave), drops are round, wind is heard only where trees are and from their side, and the sea laps all along at the shore (`the_sea_at_the_shore_never_stops`). `OPEN` in `hand.rs` is how high it reaches: 950 (Warm) and 2400 (Natural) are on the page.

## What Animal Crossing does

- Wind is heard through the trees, at each tree, and not as a background; rain sounds different on trees, ground, and roofs ([Brandon Cole](http://www.brandoncole.net/?p=439)).
- The music steps back at the shore so that the waves are heard ([GameMusic](https://gamemusic.net/the-sound-of-animal-crossing-new-horizons/)).
- Gaps between sounds are left on purpose, and what is far from the middle is dampened; real recordings are used for some animals and things (Famitsu and Denfaminico, below).

- Rain thins the music's high notes so that the drops stay clear ([Famitsu](https://www.famitsu.com/news/202009/08205356.html), [Denfaminico](https://news.denfaminicogamer.jp/kikakuthetower/200906b), one talk), and drums drop out of the music when it rains ([GameMusic](https://gamemusic.net/?p=20207), a player's essay).
- Its rain is falling drops that splatter on the ground, and its storm is that with thunder now and then ([Nookipedia](https://www.nookipedia.com/wiki/Soundscape)). Thunderstorms come only in heavy rain ([Nookipedia](https://nookipedia.com/wiki/Weather), from a caption).
- No source was found on how loud or how often thunder is, or on how swings and sounds are timed.

## Not checked

Nobody has heard it yet but on the listening page (`target/sound-sample/Terrarium sounds, in time.html`), and the timing has not been measured by ear in the running game.
