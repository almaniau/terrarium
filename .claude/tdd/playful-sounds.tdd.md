# Playful sounds

The user heard Today, Crisp, and Playful side by side and chose Playful.

**RED** (four new tests, on the sounds as they were): Place takes 34 ms to answer; its first 10 ms have 0.06% above 2 kHz; its pitch is anywhere from 400 to 785 Hz; Hammer rings on in the room.

**GREEN**: `sound/struck.rs`. Eight sounds are cut from where a thing really hits, with an edge of 10 ms, no room, and a small touch after. Place, Mark, Coins, Treasure, and Cart keep their pitch.

**Checked**
- 732 app tests, 591 sim tests, clippy, and fmt.
- The engine against the page the user chose from: the same loudness within 0.4 dB (Dig 1.0), the same length, and a best match of 0.93 to 1.00 for all eight.
- Birds, fire, waves, wind, and pages are made as before.
- Heard by nobody in the game yet.
