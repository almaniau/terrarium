# Water glow, people at night, dig and level marks, and sharp ground

Asked for by the user while playing, 2026-12-26. Drawing only: no change to the sim or the save.

| What was wrong | Cause | Now |
|---|---|---|
| Glow on the water vanishes while zooming | Moon glints were left out below 24 units a tile (the usual zoom is 20), and changed size with the cells | Two sizes blend into each other, gone only between 8 and 4, where the map comes in. Placed lamps fade out from 7 to 5 |
| People hard to see at night | They took the night's color like the land | Taken out again, see below |
| Dig and level look alike | Both a brown wash and a cream string | Dig: blue, waves. Level: yellow, even lines. Fill in: earth, clods. A pond on the shelf for Dig |
| Ground blurs before the people do | The ground's size went by units of the screen, not real pixels: at 150% it was stretched up to 3 times | By real pixels: sharp down to 10.7 units a tile at 150% (16 before). Farther out people, homes, and placed things are smoothed with it |

- RED 7e0aa1a (does not compile), GREEN: 670 app tests, clippy and fmt clean.
- Light: 4.3, 1.4, and 2.9 ms (close, usual, far); main 4.5, 1.3, and 2.9 ms.
- More trees and grass as sprites at 10.7 units a tile on 3840 x 2160 at 150%: about 1.1 ms a frame, 0.5 ms at 16.
- Tried and dropped: drawing people brighter under the night. White is as bright as it gets there, and on snow they stood out less.
- Pictures: `TERRARIUM_ART=fixes` (`art/fixes_sample.rs`). Not seen in the live window.
- Taken out after the user saw it in play, 2026-12-26: the faint light that went with everybody. The light is worked out ten times a second and people move every frame, so it jumped after them, and people looked as if they glowed. 669 app tests after that.
- In its place, chosen by the user from pictures of 1.5, 2, and 3 times: villagers, visitors, and the trader have colors twice as strong at night, coming and going with the dark. RED does not compile, GREEN 671 app tests. A second sheet in those colors is drawn over the first at dusk and dawn, and alone at night; making it takes 12 ms, once at dusk and when somebody with a new look comes at night. White and gray stay as they are.
