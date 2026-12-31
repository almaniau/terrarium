# SPEC: Living World Desktop Simulation (working title "Terrarium")

## 1. Vision

A living desktop. The world is the player's wallpaper: villagers live, build, and grow on the desktop all day, in real time, at almost no cost to the machine. A hotkey or the tray icon brings it forward to play; Esc sends it back.

The player is NOT a character in the world. The player is an unseen overseer who shapes conditions (land, resources, weather, gifts) while autonomous villagers live on their own and, over time, become neighbors with personalities, friendships, and requests.

Inspirations: cozy real-time life sims (persistent world on the real clock, slow daily growth, seasonal critters and festivals, letters, decorating, reasons to check in daily). Genre mechanics only: every name, character, item, currency, and piece of art is original. The world must feel alive and keep developing across days and weeks.

## 2. Hard constraints

| Area | Requirement |
|---|---|
| Platform | Native desktop app, single executable, runs offline. Must build on Windows, macOS, and Linux. |
| Performance | Idle CPU under 5% on a mid-range laptop. RAM under 150 MB at 500 villagers. Launch to playable under 2 seconds. |
| Frame pacing | Playing: capped at 60 FPS, 5 FPS unfocused, no rendering when minimized. On the desktop: 30 FPS (10 on battery, both set in `settings.ron`; a file still on the old 15 and 5 defaults moves up to these, rates the player chose are kept), and no rendering while a window covers the desktop or drawing is paused from the tray. The simulation keeps ticking in every state. |
| Simulation | Fixed-timestep simulation, decoupled from rendering. Deterministic given a seed (same seed + same player actions = same world). |
| Size | Release binary under 60 MB (30 MB before the background songs, which are 41 MB). No runtime installs required for the player. |
| Assets | All art is original: drawn in code or hand-placed as pixel grids in `data/art/` (embedded in the binary). No third-party or copyrighted assets. |
| Save | Autosave every 60 seconds and on exit. Single versioned save file with migration support. Corrupt-save recovery via a rolling backup. |

## 3. Tech stack (default, confirm in planning)

- Language: Rust (stable).
- Rendering/input/window: `macroquad` (tiny binary, no engine install, cross-platform).
- Serialization: `serde` + `bincode` (save files), `ron` or TOML for tunable game data.
- Noise for world gen: `noise` crate.
- Architecture: plain data-oriented structs (Vec-of-structs or struct-of-arrays). Avoid a full ECS framework unless profiling justifies it.

Alternatives the planner may propose if it has a strong reason: Godot 4 (GDScript), Love2D (Lua). Justify any change against Section 2.

## 4. Core loop

1. World is procedurally generated from a seed: terrain (water, sand, grass, forest, hills, mountains), rivers, resource deposits.
2. A small band of villagers spawns. They run on their own needs-based AI.
3. The world lives on the desktop. A slow camera drifts between the camp, buildings, and villagers. Signs in the world say when something is waiting: a mailbox flag for unread letters.
4. When the player wants to, a hotkey brings the world forward. They read letters, inspect villagers, and shape the town with Sprigs, which the village earns by living. Esc sends it back to the desktop.
5. The world keeps evolving in real time. Glancing at the desktop shows small changes; coming back after a break shows visible ones.

## 5. Systems

### 5.1 Time
- Real-time clock tied to the system clock (Animal Crossing style, decided in M5). One in-game day is one real day: the world shows the player's local date and time, and the game day turns at 05:00.
- Seasons follow the calendar months (March to May is spring in the north; a hemisphere setting flips them) and affect crops, weather, and villager behavior. Winter slows growth rather than stopping it.
- Pace: the sim ticks 10 times a second so villagers walk at normal speed, but needs, work, and the land advance every 7.2 seconds, so a real day holds the same amount of living at any tick rate. Life (aging, partnering, births) runs hourly: a life year is 28 hours, so a child grows up in about 19 days.
- Offline progression (M5b, decided): when the world is more than a minute behind the clock (on launch or after a sleep), it catches up oldest time first. Anything older than 30 days plus the lived window simply rests. Then up to 30 quiet days pass: daily life only (meals from a food ledger, crops, aging, partnering, births, deaths, and visits), with no walking. Then the most recent hours are lived in full: up to 12, capped at 20 million villager-ticks so big towns live fewer hours and catching up stays under about 20 seconds. A progress screen shows meanwhile, with Skip to let the rest pass quietly.
- "While you were away" letter (M5b): after an absence of an hour or more, a letter tells how long you were gone, population and food before and after, a tier rise, counts of births, deaths, departures, arrivals, couples, buildings, and milestone birthdays, how the time was spent, and up to 8 dated highlights. A mailbox (M, or the Mail button with an unread count) keeps the latest 30 letters.
- Milestone birthdays (M5b): a life year is 28 hours, so birthdays cannot follow the real calendar. Instead the chronicle and the letter mark coming of age (16) and becoming an elder (60).
- Speed controls are for developers only (`--dev`): the world keeps the player's time.

### 5.2 World
- Tile grid, chunked for culling and dirty-region rendering: a 3 x 3 grid of islands, each 256x256 and generated on its own, with the home island in the middle exactly as a one-island world of the same seed (explore and fog, P1). Sandbars two tiles wide join the islands. Only land the villagers know is theirs to walk on and gather from; at first that is the home island, and time stands still on the rest. Saves move to format v10, which adds where the home island sits and the known land; a one-island save is placed in the middle of the grid with everything where it was. Exploring trips (P2) grow the known land: now and then one villager with time on their hands, the curious first, walks to its edge, sees about 6 tiles around, goes on to the next edge for up to 60 tiles, and walks home. A town gets one trip a day for every 4 villagers and finished buildings (1 to 8 a day, `data/explore.ron`). The first sight of each island brings a letter and a chronicle line. Time away makes the same trips. Building and powers keep to known land. Near the lines where islands meet, the one further from home takes on its neighbor's heights and moisture over 28 tiles, so coasts and woods run on across. Drifting fog lies over land nobody has seen, near and far alike, and draws back when explorers find it; it never covers known land (P3, `.claude/plans/explore-fog.plan.md`).
- Terrain can change: forests regrow, rivers can flood, land erodes slowly, farmland expands.

### 5.3 Villagers
- Individual agents with name, age, traits (2 to 3 from a pool), needs (food, rest, shelter, social), and a current job.
- Utility-based AI: score candidate actions each decision tick, pick the best. Decisions run at a lower frequency than movement (staggered across agents to spread CPU load).
- Life cycle: birth, aging, relationships, and (since M7) retirement in place of death: elders leave town with a farewell letter. Family lineage tracked. Somebody who has gone hungry for 3 days leaves too, but only for want of food in the store: whoever is shut in by houses, bushes, or ledges comes out on the nearest open tile with a way to the fire (never across water), whoever has no way home sleeps where they are, and whoever has no way to the nearest store eats at the fire. Food, wood, and stone are fetched from the nearest place that can be walked to.
- Neighbors (M7): each villager has one of six original personalities (Cheery, Bookish, Gruff, Dreamy, Sporty, Gentle), fixed by the seed and their id. Friendship with the player is counted in hearts (100 points each, up to 5): opening a villager's panel is a visit worth 10 points once per game day, and granting a wish is worth 60. Each villager has a line of chatter for the day. On lived days a neighbor may wish for something (at most 2 open, each for 3 game days): a tree or a bench set down near home (shop), a hearth in their home, or a new neighbor (a postcard answered). They think of it in a bubble over their head. A granted wish brings a thank-you letter; friends with 2 or more hearts sometimes write notes. Tunable in `data/neighbors.ron`.
- Pathfinding: A* on the tile grid with a path cache and a per-tick budget. Nobody stays sealed in by the woods: when a trip to the camp, a home, or a building site fails and only trees stand in it, the villager clears the fewest and goes, and the way stays open (a saved cut).

### 5.4 Settlements and progression
- Settlement tiers: Camp, Hamlet, Village, Town, City. Unlocked by population and buildings.
- Buildings placed by villagers (not the player): huts, farms, storehouses, workshops, wells, roads, walls, temples, markets.
- One cozy town, not an empire: the population is capped at 16 neighbors (M7): births wait and travelers are turned away when it is full, so each one is known by name. Tiers need 10, 12, 14, and 16 villagers plus their buildings. Tech eras, multiple settlements, and trade are out (decided when M6 was replanned).
- Charm (track O, was M9): levels 1 to 5 from decorations, variety, and happiness, shown as blooms on the town sign (not stars); it draws move-ins, and unhappy neighbors may move out with a letter. See `.claude/plans/overseer.plan.md`.

### 5.5 The overseer and Sprigs (no avatar)
Sprigs are the town's one currency (O1, `data/economy.ron`; before save v11 it was influence, which turned into Sprigs one for one). The village earns them by living: 60 a day and 4 for each villager, 1 for every 4 food from the fields, 25 for a finished building, 5 for every 10 wood or stone brought to the store, and 15 for a traveler who stays. The day is paid when it turns at 05:00, on days away too; a world that rested past the turn is paid once. (Before save v16, 40 of that was a morning gift, claimed on a daily card.) The wallet (first in the top bar) holds at most 99,999, and a click or L opens the ledger: today's page beside the last payday's. An untouched village of 11 earned 153 and 150 a day over 60 days in two worlds, finds included.

Villagers find things (save v16, `data/finds.ron`; before that the player clicked them). The player only watches:

- Gatherings (`data/gatherings.ron`): on a nice day a few friends have a picnic, some evenings bring people to the campfire, and once the town has a market stall there is a market about once a week. These start by themselves and cost nothing. The player pays for what is used up or hired: a feast (150), a puppet show (250), or fireworks (400), held on the evening they are paid for, one at a time; a second click calls it off and pays back. Whoever comes makes friends there and is in good spirits for 1 to 4 days, in which their work takes two thirds of the time. A feast is shipped in and leaves the store alone. Saves move to format v17.
- The trader's cart (`data/trade.ron`): every other morning at 9 a trader leads a donkey cart in along open ground and stops by the fire, with up to three crates: food, wood, and stone, sized to the grown-ups in town, each with its own price that moves by up to 40% from visit to visit. The player picks one, or none. Villagers with nothing better to do fill it by day: wood thins the trees nearby, stone comes from the rocks, and food from the store, but never the last 3 for each villager. At 18:00 the next day the cart leaves and pays for what is in the crate, in part if it is not full. Nothing is built where it stands, and it is not missed while time is away: it comes on a morning when somebody is there. Saves move to format v18.
- Visitors (`data/visitors.ron`): people from elsewhere come over for the day to see what the player placed. Each different thing worth seeing brings one a day, and a finished town project two; another of the same brings nobody more, and paths, fences, hedges, and stepping stones bring nobody. They walk in between 8:30 and 15:30 from out of town, leave 2 Sprigs at what they came for, look around, and are home before dark. Up to 20 come a day and 5 at a time. Four more come for a market, a feast, a puppet show, or fireworks (6 at a time). Something bought before 16:30 is usually seen the same day. They are not villagers: nobody makes way for them, and nothing in the town depends on them. Time away pays each day's visitors as a plain amount. The shop shows how many more would come for the thing in hand, the town sign how many are here, and pointing at one lights up what they came to see. Saves move to format v19.
- Needs (`data/troubles.ron`): now and then the town could do with something, one thing at a time, with at least two days of peace after each. A home without a fireplace is cold in winter (3 days); farms more than 8 tiles from a well dry out in a summer week (7 days); a roof leaks after a night of rain, all year (4 days, though somebody with nothing better to do mends it on the third); a grown-up has no bed in a town where everybody had one (5 days); and those who have been to no gathering for 6 days are in low spirits (4 days). A need slows those who have it: 70 to 80% of the pace at work, half the growth in a dry field. A fireplace (90), a well (100), Mend roof (30), a home or a bigger one (120, 180), or any gathering ends it, and an event that is paid for lifts low spirits at once. The limit is tested: a need passes by itself, takes nothing away, and none begins while nobody is there; it never slows the gathering of food, nobody sleeps worse, and with less in the store than 5 food for each villager a need slows nobody at anything. The town sign shows what is needed as a small picture with a name; the home, the field, or the person shows it too. Town needs in the tray menu switches them off (`needs` in `settings.ron`). Saves move to format v20.
- Daily finds: 4 small things turn up through the day, 3 within 32 tiles of the camp and 1 on the nearest shore within 64. Shells, sea glass, buttons, clovers, pinecones, feathers, pebbles, and the like pay 5, 12, or 40.
- Somebody who would only wander goes for one they notice, carries it home in their hands, and it pays when they get there. Children notice from twice as far. Looking for things comes after every need and all work, never at night.
- On 1 day in 5 there is a treasure: a mound within 48 tiles. A grown-up digs it up in five digs and carries the chest home for 30.
- On days away nobody walks: 80 in 100 of what turns up is found and paid. Sprigs planted in an older save were paid out in full when it was loaded.
- Favors: answering a request pays back what it cost, and 20 more for each villager it answers.

Doing everything but favors earned 235 and 244 a day over 60 days in two worlds, the village included. Things lie in plain sight on known land, never two on a tile, and move if they get covered. On the desktop they show without their glint and cannot be clicked. Spend Sprigs on:
- Buildings (save v13, `data/buildings.ron`): a home (120), a farm (150), a well (100), or a storehouse (200), where the player says. The Sprigs pay for the materials and the villagers build it next, on top of what the town plans by itself. Every storehouse lets the town keep 30 more food in reserve. Moving a finished building costs 40, and its people, fields, and food go along. Sites follow the town's own rules.
- Land (10) and trees (15), from the shop's Land tab.
- Postcards (save v15, `data/people.ron`): two a day from people who would like to move in, each with their looks, their name, and the two presents they like. A click on the stamp (80) invites them, if there is a bed free and the town is not full; they land on the shore and look just like their card.
- Presents: flowers (15), cake (20), a book (30), a kite (35), tools (45), or a scarf (60), one a day for each villager. Each likes 2 of the 6, and one they like brings two and a half times the friendship.
- Hearts do something: from 1 they tell what they like, from 2 they work half again as fast on what the player had built, from 3 they now and then give something back, and at 5 they take on watering the fields or cooking for good.
- A click on a villager lights up their home: a yellow edge around the house, over the dark at night, and around its marker on the map view. A wish for a fireplace counts only there.
- Light touch: name villagers and settlements, mark favorites to follow.
- Decorating (the shop, `data/catalog.ron`), below.

The shop (B, or its button) is a plain panel with no shopkeeper: 11 things always for sale, 3 specials a day out of 8, and 1 thing for the season. Whatever was bought once stays for sale under Yours. Pick a thing, see it under the mouse with its price, and click to put it down; only then is it paid. Dragging lays paths, fences, and hedges in a line. R turns, Ctrl+Z undoes the last 100 placements, moves, removals, changes to the land, and buildings not finished yet, and Esc or a right click puts the thing away. A click on a placed thing offers Move (free) and Take away (all of its price back). The daily card names the specials.

Things go on known, level, open ground. A spot is refused, and the thing in hand turns red, on water, rock, ramps, fields, buildings, trees, or the treasure; where it would cut anybody off from the fire, a home, or a field; and where the town's next buildings would lose their site. At most 120 things in any 32 by 32 tiles and 1,000 in all. Villagers walk on paths and around the rest, and nothing is built, farmed, or grown over a placed thing. On the desktop everything shows and lamps glow at night, but nothing can be clicked.

Town projects stand on the shop's Town page: a fountain (500), a pavilion (1,200), a windmill (2,500), and a clock tower (5,000). The town builds them in that order, one at a time. Marking out the site is free, under the same rules as any other thing. From then on the player pays towards it whenever they like, 50, 250, or all that is missing, with no deadline and no interest. The site shows three stages, at a third and two thirds of the price, before the finished building. Moving is free, and taking one away pays back all that went in, finished or not; undo never takes away what was paid into. Finished, the sails turn, the fountain runs (it stands frozen in winter), and the clock shows the time of day. A project is a placed thing not fully paid yet, so saves did not change.

No direct control of villagers. The player shapes the town; villagers decide what they do in it.

### 5.6 Events
- Random and seasonal events: festivals, births, droughts, wildfires, discoveries, migrations, disease (non-graphic).
- Event frequency scales with world size. Tunable in data files.

### 5.7 Chronicle
- Auto-generated history log: founding of settlements, notable villagers, disasters, inventions, era changes.
- Viewable in-game as a scrollable timeline. This is the "story" the player reads when checking in.

## 6. UI and controls

- Desktop (M6): on Windows the game window becomes part of the desktop, below the icons, covering the primary monitor. It shows only the world (no panels). `settings.ron` beside the save sets where it starts (`Wallpaper` or `Window`), the hotkey (default Ctrl+Alt+T), the desktop and battery frame rates, and autostart (off unless turned on). `--window` and `--wallpaper` override the start for one run. Other systems, or a desktop that refuses the window, fall back to a normal window.
- Switching: the hotkey or a left click on the tray icon brings the game forward full screen (a frameless window covering the primary monitor and one row past it, so the wallpaper itself seems to come forward and the graphics driver keeps drawing it through the desktop after it goes back; the taskbar hides while it has focus); the hotkey or Esc with nothing left to close sends it back. Started with `--window` (or `start_in: Window`), it plays in a normal window. The tray menu has Play, Pause or Resume drawing, and Quit. If the hotkey is taken by another program, a notice says so.
- Mouse lock: the game never frees a mouse it did not grab, so games in front of the wallpaper keep their mouse lock (a one-line change to miniquad, kept in `vendor/miniquad`).
- Camera: mouse drag or WASD to pan, scroll to zoom, double-click to center. The desktop has its own drifting camera, so playing resumes the player's view. It drifts to each spot in 3 to 16 seconds, soft at both ends, then holds still. Everything drawn lands on the display's real pixels by one shared rule (`Camera::on_pixel`), so neighbors never shift against each other as the view moves. Neither view ever shows past the edge of the world: panning stops where the view's edge meets the world's, and zooming out stops once the world fills the screen one way (on a large screen that is before the far map fades in).
- Click a villager: what they think of shows over their head, their hearts and name below, and the six presents stand on the shelf, with Follow, Rename, and About beside them. About opens the side panel, with personality and today's chatter. The daily card points to a villager with a wish. Click a building other than a home to inspect it in the side panel. In a small window the panel leaves out the rows that do not fit.
- Bottom: a shelf without a word of help. Build (4) puts the four buildings on it, each with its price on a string; Invite (5) stands beside it and lays the day's postcards over the town. A building in hand hangs see-through over its site, red where it does not fit, and a well lights up the fields it would water. With the buildings out, a click on one in town picks it up. Names show only under the mouse. Top bar: Sprigs, population, era, date, season, mail.
- Speed controls: pause, 1x, 2x, 4x, for developers only (`--dev`).
- Overlays toggle: resources, happiness, territory.
- Cozy, readable art style. Soft palette. Day/night tint.
- Art direction (living art, phase 0): the "pocket diorama" style in `docs/art/STYLE.md`: a three-quarter view, hand-placed pixel sprites with warm outlines and hue-shifted shading, deliberate imperfections, and small constant motion. `--art-preview` shows the style sample in a window and `--art-shot PATH` writes it to a PNG; the world itself moves to this style in later phases. Phase 1: villagers in the world use the look book (one look per personality, colors varied per villager) from a shared sprite sheet, drawn back to front with buildings. `--shot PATH` saves a frame of the running game (after `--at SECONDS`, default 3) for art review. Phase 2: villagers act out their tasks (tools, emote bubbles, personality idles), elders go silver with a cane, and children play. `=`/`-` (and keypad `+`/`-`) zoom. Zooming out (E1): terrain is never shrunk (a half-size texture from 4 to 8 px per tile), a hand-styled map of the world fades in below 6 px per tile, the town shows as a marker with roofs, and the camera stops at 3 px per tile. `--zoom PX` starts at a zoom. The cozy world kit (W0): soft ground, organic terrain edges, ledges, water with depth, trees by species, season, and stage, flowers, and critters, all drawn in code at 16 px per tile; `--scene world` (with `--season`) shows its sample in the art preview and art shot, and it is the approval gate before the world itself is rebuilt with it. W1: the world's ground is drawn with the kit at 16 px per tile in seamless chunks: soft ledges from height, tilled fields, worn paths from the camp to every building (drawn only; the sim is unchanged), trees in the woods, one seasonal sea color, and a quarter-size zoom level, with at most 24 full chunks in memory. W1b: villagers respect the world: trees, boulders, bushes, and buildings block their tile and villagers work beside them; ledges are climbed only on ramps (drawn as steps) and rivers crossed only on plank bridges; the woods keep cuts so no meadow is walled in, and a cut never closes; trees are sprites in the depth order at full size; worn paths keep to the same way. Saves move to format v9, which adds the cuts; v8 saves load and find them afresh. W1c: props at villager scale: huts, barns, and stores stand on 2 x 2 tiles that all block (wells on one) and fields ring the whole barn; buildings, the campfire, and stockpiles are outlined sprites sized against villagers, with snow on winter roofs and frames while building; bare winter trees keep a crown of twigs; nothing stands against water or a bridge; worn paths end at each door and every reached house stands on a worn yard; ramps are worn slopes and ledge sides soft shadows, and the back edges of higher ground stay quiet. New worlds from a seed differ; saves are unaffected. A1 phase 1: `--atlas PATH` (with `--scale K`, 1 to 16, default 4) writes every baked sprite on one labeled sheet, each row on one ground line with the foot marked, for review and as the reference for hand-drawn sprites. A1 phase 2: building kinds and tree species can be drawn by hand in Aseprite (`scripts/import-art.ps1` starts a family from its bakes, `scripts/export-art.ps1` exports it to a sheet and manifest built into the game); a frame without hand-drawn art is baked as before, tests check every exported family against its source, frame size, foot, and the style, and the hut and pine are imported unchanged. A1 phase 3: the pilot; the hut and pine are drawn over their bakes in Aseprite (seasonal snow, new growth, cones, icicles, and site details), ready for the user's touch-up. A1 phase 4: Aseprite animations; a tag over several frames plays for its frame durations; the campfire is an Aseprite family (burning as before) and every finished hut's chimney smokes, hand-drawn. Seed 5's path thrash is fixed: wandering stays within 32 tiles of camp, and trips to places that do not change (the camp, stores, homes, sites) are searched to the end. W2a: trees that grow and sway; a tree shows how far it is felled (full, young, stump, from the wood left), open ground in the woods grows saplings that never block, lowland trees within 10 tiles of camp are fruit trees (blossom, apples, autumn gold), shadows shrink with the tree, and at full size every crown leans up to a texel in a gust wave over a still trunk. Drawing only: the sim and its hash are unchanged. W2b: ground clutter; flower clusters (thickest near camp, none in winter), tall-grass tufts and bank reeds that sway a texel in the gust wave, rocks, mushrooms in the woods (most in autumn), and lily pads by the shore, scattered off paths, fields, and anything standing; still bits are part of the ground, swaying bits are sprites at full size (at most 2000 a frame) and baked at the smaller sizes; leaves drift from broadleaf trees in autumn. Drawing only. Readable villagers: drawn 1.25 times bigger (about 1.5 tiles tall, shorter than a hut), with a soft shadow under their feet, and no shirt in a grass color. Facing: villagers are drawn from the front, the back, and the side, and face the way they walk, their job, or whoever they talk to, and the viewer when idle. They walk only north, east, south, and west; a turn costs a tenth of a step in the path search, so trips are a few long straight runs, and they turn at the corner. Saves keep their format; diagonal steps in older ones are walked as two straight steps. New worlds from a seed differ. W4: critters; butterflies over flowers and dragonflies along the shore in spring and summer, songbirds all year (puffed up in winter, thickest about town and in the fields), crabs on the sand except in winter, fish shadows in open water, fireflies on summer nights, and owls in full-grown trees at night that call "hoo" about once a minute. Who lives where follows the land and the day (new places every day, changed while they sleep), they come and go one by one at dawn and dusk, and none live in the fog. A bird flies off when a villager comes within 2.5 tiles and comes back a few seconds after they leave. They show from 12 px per tile in (fading in to 15), at most 200 a frame. Drawing only: the sim and its hash are unchanged. `--hour H` with `--shot` takes the picture at H o'clock.

## 7. Performance plan

- Fixed sim tick (default 10 Hz). Interpolate rendering between ticks.
- Spatial hash grid for neighbor queries.
- Stagger expensive work (AI decisions, pathfinding) across ticks with per-tick budgets.
- Render only visible chunks. Cache static terrain chunks to textures; redraw only dirty chunks.
- Batch draw calls. No per-frame heap allocation in the hot loop.
- Built-in debug overlay (F3): FPS, tick time, agent count, memory.
- Headless benchmark mode: `--bench` runs N ticks with 500 villagers and reports tick timings, plus the time to catch up on the longest absence that is not rested (target about 20 seconds).

## 8. Project structure (suggested)

```
src/
  main.rs          # window, main loop, frame pacing
  sim/             # world, time, villagers, ai, settlements, tech, events
  worldgen/        # seeded terrain generation
  render/          # chunk cache, sprites, overlays, ui
  player/          # powers, input
  overseer/        # Sprigs: the wallet, its ledger, and what they buy
  save/            # serialization, versioning, backups
  chronicle/       # history log
data/              # tunable values (balance, events, buildings, tech tree)
tests/
```

## 9. Milestones (build in this order, each one playable)

1. **M1 Skeleton:** window, camera, seeded terrain gen, chunked rendering, debug overlay, save/load.
2. **M2 Life:** villagers with needs, utility AI, gathering, simple huts, day/night, seasons.
3. **M3 Player:** influence (since O1, Sprigs) and first 5 powers.
4. **M4 Growth:** settlements and tiers, more buildings, births/deaths, chronicle.
5. **M5 Persistence:** real-time clock, offline catch-up, "While you were away" summary.
6. **M6 Living desktop:** wallpaper mode, desktop and covered frame pacing, diorama camera, in-world news signs, hotkey and tray, `settings.ron`, opt-in autostart.
7. **M7 Neighbors:** population cap of about 12 to 16, original personalities, friendship hearts, daily chatter, requests the player fulfills with powers, villager letters; elders retire with a farewell letter.
8. **M8 Seasons (now track L, `.claude/plans/roadmap.plan.md`):** critters and field notes by real month, hour, and weather; rain, snow, rainbows, aurora and lamp-moth nights; festivals on real dates; a weekly traveler.
9. **M9 Cozy town (now track O, the overseer mode, `.claude/plans/overseer.plan.md`):** decorating paid with Sprigs (which replace influence 1:1), Charm, move-ins and move-outs.
10. **M10 Polish and release:** first-run welcome, balance, optional ambient sound, performance against Section 2, release builds for all 3 OSes.

## 10. Quality gates (every milestone)

- Unit tests for sim logic (needs, AI scoring, worldgen determinism, save round-trip).
- Determinism test: same seed + same inputs produce identical world hash after N ticks.
- Benchmark run must meet Section 2 targets before the milestone is marked done.
- Code review pass before moving on.

## 11. Out of scope (v1)

Multiplayer, mods, combat simulation, 3D, audio beyond simple optional ambient sounds, mobile.

## 12. Open questions for the planner to raise

- Default world size and day length (balance vs. performance). Day length: decided in M5, one real day.
- Whether offline catch-up should be capped harder to keep launch time under 2 seconds. Decided in M5b: no hard cap; the world is drawn at once behind a catch-up progress screen with Skip, so the player is never stuck waiting.
- Desktop companion mode: superseded in M6 by the living desktop (the world is the wallpaper).
- Which monitor the desktop uses on multi-monitor setups: M6 uses the primary monitor; a `settings.ron` choice can follow.
- Restarting Explorer destroys the desktop window the game lives in (speculative, not yet tested); M10 should detect and recover from it.
- Wallpaper mode on macOS and Linux: not in M6 (they start as a window); revisit in M10.
