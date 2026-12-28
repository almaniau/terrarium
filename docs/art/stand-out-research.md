# How Animal Crossing and similar games make their environment stand out

*2026-12-27. 23 sources read, 15 searches. Confidence: high on ground, detail, and
seasons; medium on weather; low on light and color, which Nintendo's own talk
does not cover.*

## Summary

Animal Crossing does not stand out by drawing more. Its art director describes
the opposite: decide what each thing is for, draw only that, and let the player
fill in the rest. Three things then carry the world: **a ground with a designed
pattern**, **a year that keeps changing**, and **a sky and wind that act on the
land**. Terrarium already has good trees, houses, and night light. It is weakest
in exactly those three.

## 1. The ground is designed, not filled in

- The grass is a pattern built from real grass, and its color carries the
  seasons ([Famitsu, CEDEC 2020, art director Kouji Takahashi][1]).
- Nintendo tried a layer of real grass blades. It hid the weeds players look for,
  so it was cut back to edges and around objects ([Famitsu][1]).
- New Horizons has one pattern for grass (triangles) and another for snow
  (circles) ([Nookipedia][2]).
- Early footage had plain ground and patternless snow. Later footage had the
  pattern nearly everywhere, and in the snow, after fans asked for it
  ([Animal Crossing World][3]; the writer's own comparison, not Nintendo's word).

## 2. Detail goes where it matters

- How symbolic a thing is depends on its role: fish and bugs are detailed, trees
  and flowers are simple with varied outlines so that repeats do not bore
  ([Famitsu][1], [GoNintendo][4]).
- Too much makes the player passive, and too little tires them ([GoNintendo][4]).
- Almost everything on screen except the sky invites play ([Famitsu][1]).
- Dorfromantik checks its colors in gray first: light and dark make it readable,
  hue and saturation make the mood ([80.lv][6]).
- Decide where nothing happens, keep one point of interest per screen, and group
  small details instead of sprinkling them ([GamineAI][7]; one source).
- If contrast is high everywhere, nothing stands out ([Game Developer][8]).

## 3. The year never stands still

- Autumn has three stages, one a month: dull green, orange-yellow, red-brown
  ([Nookipedia][9]).
- Short windows make days special: about ten days of blossom with falling petals
  ([Nookipedia][10]), maple leaves in late autumn ([Nookipedia][9]), and lit firs
  from December 15 to January 6 ([Nookipedia][11]).
- Snow falls before it settles ([Nookipedia][11]).
- The Ghibli painter Kazuo Oga shows seasons through small details and leaves much
  unpainted ([Animation Obsessive][12]; only its free part was read).

## 4. The sky touches the land

- Clouds have about six levels of cover and can change by the hour. Rainbows
  follow heavy rain, and the northern lights come on clear winter nights
  ([Nookipedia][13]).
- Graveyard Keeper bends only some leaves, moves the tops of wheat most, and
  shifts the timing by place, because a still picture looked lifeless
  ([Game Developer][14]).
- A current pixel art grass kit does the same with stepped motion, and draws cloud
  shadows over the whole scene ([Jomoho][15]).
- Rain and snow make a warm place feel warmer, as long as they stay outside it
  ([Project Horseshoe][16]).

## 5. Points of interest and life

- A row that repeats and then breaks draws the eye, and so do moving things
  ([Game Developer][17]).
- Townscaper keeps large shapes calm, small ones varied, and rare set pieces
  special ([Game Developer][18]; partly read through a summary).
- Sound follows place: rivers sound from where the water is
  ([Famitsu, sound talk][19]). Terrarium does this already.

## Where the evidence is thin or disagrees

- **New Horizons is not beyond criticism.** One writer finds its grass and trees
  plainer than the GameCube game's, and the look carried by its lighting
  ([Nintendo Everything][20]). Light matters, then, but this is an opinion.
- **The curved horizon** makes the world feel like a small planet and hides the
  distance ([80.lv][21]). Terrarium looks down from above and has no horizon, so it
  does not carry over.
- I found no developer source for New Horizons' colors, wind, or light by the hour.

## What Terrarium looks like today

Measured on 2026-12-27 on pictures of a copy of Longstead at noon, on the game's
own ground.

| Finding | Number |
|---|---|
| A few colors cover most of the picture | The three most common: 57 to 64% in town from spring to autumn, up to 89% outside it in winter |
| **Snow has no shading on raised ground.** Each step up adds brightness until every tone is pure white | Lightest to darkest snow tone: 1.15 to 1 at the bottom, 1.08 one step up, 1.01 two steps up. Of the tiles within 30 of the fire, 56% are two or more steps up |
| Ground tones are random blobs, the same in every season, with no pattern | By eye, in all pictures |
| Flowers stop at the edge of town | About 1 tile in 10 in town, 1 in 80 to none outside |
| Winter has no flowers and nothing falls from the sky | 0 tiles; showers come in spring, summer, and autumn only |
| Four looks a year | They change overnight, on the first day of a season |
| Falling leaves in autumn only | No petals, no snow in the air |
| No cloud shadows, mist, puddles, or rainbow | Not found in the code |
| Water stands still, except falls | No shore foam, glints, or flow found in the code |

Pictures: `target/pictures/stand-out/` (each sheet shows spring, summer, autumn, and
winter). They leave out flowers, tufts, and critters, which the game draws
separately; the flower numbers are counted from the game's own rules.

## Not checked

The original talk itself (only press reports of it), the paid part of the Oga
article, and two pages that refused to load (Siliconera, Kitfox).

[1]: https://www.famitsu.com/news/202009/05205296.html
[2]: https://nookipedia.com/wiki/Grass
[3]: https://animalcrossingworld.com/2019/09/it-looks-like-the-grass-textures-have-changed-in-new-horizons-just-as-many-fans-requested/
[4]: https://gonintendo.com/stories/368281-animal-crossing-new-horizons-dev-team-talks-about-series-innovat
[6]: https://80.lv/articles/how-dorfromantik-expands-its-cozy-world-through-minimalist-design
[7]: https://gamineai.com/blog/10-pixel-art-composition-rules-readability-in-game-2026
[8]: https://gamedeveloper.com/design/how-to-reduce-visual-confusion-in-your-game
[9]: https://nookipedia.com/wiki/Fall
[10]: https://nookipedia.com/wiki/Spring
[11]: https://nookipedia.com/wiki/Winter
[12]: https://animationobsessive.substack.com/p/what-kazuo-oga-thinks-about-when
[13]: https://nookipedia.com/wiki/Weather
[14]: https://www.gamedeveloper.com/programming/graveyard-keeper-how-the-graphics-effects-are-made
[15]: https://jomoho.itch.io/dynamic-2d-grass
[16]: https://projecthorseshoe.com/reports/featured/ph17r3.htm
[17]: https://gamedeveloper.com/design/6-elements-of-visual-guidance
[18]: https://www.gamedeveloper.com/game-platforms/how-townscaper-works-a-story-four-games-in-the-making
[19]: https://www.famitsu.com/news/202009/08205356.html
[20]: https://nintendoeverything.com/nintendo-needs-to-make-animal-crossing-weird-again/
[21]: https://80.lv/articles/this-is-your-reminder-that-animal-crossing-new-leaf-s-world-is-a-cylinder/

Also read: [Impress on the same talk](https://game.watch.impress.co.jp/docs/news/1275222.html),
[Adam Norwood's notes on the Famitsu report](https://adamnorwood.com/?p=994), and
[Nookipedia on summer](https://nookipedia.com/wiki/Summer).
