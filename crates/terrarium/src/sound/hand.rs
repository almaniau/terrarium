//! Every sound is something handled: cloth, a book, leather, wood. What the
//! world does by itself is slowed down and muffled until it is round and soft.
//! What the player and the town do is struck (see `struck`): crisp, and then a
//! small playful touch, a hop or a plop. What means something is the same each
//! time but for a hair, so that it is known by ear; work is never twice alike.
//! No squeaks, no jingle, and no tunes.

use super::clips::Clip;
use super::struck::{Hit, Kind};
use super::{Dice, Group};
use crate::art::acts::THROWN;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Place,
    Mark,
    Coins,
    Treasure,
    Cart,
    Page,
    Chop,
    Hammer,
    Dig,
    Bird,
    Fire,
    Wave,
    Wind,
    Drops,
    Drizzle,
    Thunder,
}

impl Sound {
    pub fn group(self) -> Group {
        match self {
            Sound::Bird | Sound::Fire | Sound::Wave | Sound::Wind => Group::Ambience,
            Sound::Drops | Sound::Drizzle | Sound::Thunder => Group::Ambience,
            _ => Group::Effects,
        }
    }
}

/// A piece of a recording: how fast, how loud, when (s), from where and for
/// how long (s of the recording), the highest pitch let through (Hz), and the
/// share of it that it swells for (none: it starts at once).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grain {
    pub clip: Clip,
    pub rate: f32,
    pub level: f32,
    pub at: f32,
    pub from: f32,
    pub len: f32,
    pub hz: f32,
    /// What is lower than this (Hz) is taken out, or it rumbles like thunder.
    pub floor: f32,
    pub swell: Option<f32>,
    /// How much it rings at `hz` (1: not at all), and what `hz` has slid to
    /// by its end, as a factor.
    pub ring: f32,
    pub bend: f32,
}

/// Lower than this (Hz) nothing is heard, only felt.
const FLOOR: f32 = 84.0;
/// To the end of the recording.
const ALL_OF_IT: f32 = 9.0;

/// One of `clips` at a speed, a level, a time, and up to a pitch.
fn grain(d: &mut Dice, clips: &[Clip], rate: (f32, f32), level: f32, at: f32, hz: f32) -> Grain {
    Grain {
        clip: clips[d.below(clips.len())],
        rate: d.between(rate.0, rate.1),
        level,
        at,
        from: 0.0,
        len: ALL_OF_IT,
        hz,
        floor: FLOOR,
        swell: None,
        ring: 1.0,
        bend: 1.0,
    }
}

/// How loud each sound is, so that none stands out.
fn trim(sound: Sound) -> f32 {
    match sound {
        Sound::Place => 0.28,
        Sound::Mark => 0.38,
        Sound::Coins => 0.72,
        Sound::Treasure => 0.50,
        Sound::Cart => 0.39,
        Sound::Page => 1.696,
        Sound::Chop => 0.16,
        Sound::Hammer => 0.16,
        Sound::Dig => 0.35,
        Sound::Bird => 0.375,
        Sound::Fire => 2.587,
        Sound::Wave => 0.95,
        Sound::Wind => 0.75,
        Sound::Drops => 0.16,
        Sound::Drizzle => 1.6,
        Sound::Thunder => 0.3,
    }
}

/// A tap that rings at `hz` for a moment. With `bend` it slides, like a bubble.
fn tok(d: &mut Dice, hz: f32, ring: f32, level: f32, at: f32, bend: f32) -> Grain {
    use Clip::*;
    Grain {
        len: 0.2,
        ring,
        bend,
        ..grain(d, &[BookPlace1, BookPlace3], (1.1, 1.3), level, at, hz)
    }
}

/// One take of a sound: what is muffled, and what is struck.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Take {
    pub grains: Vec<Grain>,
    pub hits: Vec<Hit>,
}

/// One take of `sound`.
pub fn take(sound: Sound, d: &mut Dice) -> Take {
    let mut take = Take {
        grains: muffled(sound, d),
        hits: struck(sound, d),
    };
    let trim = trim(sound);
    take.grains.iter_mut().for_each(|g| g.level *= trim);
    take.hits.iter_mut().for_each(|h| h.level *= trim);
    take
}

/// What means something: always this pitch and loudness, but for a hair.
fn hair(d: &mut Dice, hz: f32) -> f32 {
    hz * d.between(0.994, 1.006)
}

fn firm(d: &mut Dice) -> f32 {
    d.between(0.93, 1.0)
}

fn one_of<T: Copy>(d: &mut Dice, all: &[T]) -> T {
    all[d.below(all.len())]
}

fn hit(at: f32, clip: Clip, level: f32, kind: Kind) -> Hit {
    Hit {
        kind,
        clip,
        level,
        at,
    }
}

/// A little wooden bar at `hz`.
fn knock(at: f32, clip: Clip, hz: f32, ring: f32, level: f32) -> Hit {
    let (bend, top) = (1.0, 0.25);
    let kind = Kind::Knock {
        hz,
        ring,
        bend,
        top,
    };
    hit(at, clip, level, kind)
}

/// A bubble that slides up from `hz`: the playful touch.
fn plop(at: f32, hz: f32, ring: f32, level: f32, bend: f32) -> Hit {
    let kind = Kind::Knock {
        hz,
        ring,
        bend,
        top: 0.0,
    };
    hit(at, Clip::BookPlace3, level, kind)
}

fn edge(at: f32, level: f32) -> Hit {
    let (low, high) = (1_800.0, 5_200.0);
    hit(at, Clip::Chop, level, Kind::Edge { low, high })
}

/// The edge of something small.
fn click(at: f32, level: f32) -> Hit {
    let (low, high) = (2_200.0, 5_600.0);
    hit(at, Clip::SmallLeather2, level, Kind::Edge { low, high })
}

fn body(at: f32, clip: Clip, rate: f32, hz: f32, secs: f32, level: f32) -> Hit {
    hit(at, clip, level, Kind::Body { rate, hz, secs })
}

/// What the player and the town do.
fn struck(sound: Sound, d: &mut Dice) -> Vec<Hit> {
    use Clip::*;
    match sound {
        // It is set down with a pat, and plops into its place.
        Sound::Place => {
            let brush = Kind::Brush {
                rate: 1.1,
                hz: 2_600.0,
                secs: 0.09,
                from: 0.0,
            };
            vec![
                body(0.0, BookPlace2, 0.85, 1_100.0, 0.07, 0.8 * firm(d)),
                knock(0.0, BookPlace3, hair(d, 523.0), 20.0, 0.5),
                edge(0.0, 0.62),
                plop(0.095, hair(d, 330.0), 9.0, 0.5, 1.75),
                hit(0.02, Cloth2, 0.16, brush),
            ]
        }
        // A bubble, and a small one after it.
        Sound::Mark => vec![
            plop(0.0, hair(d, 470.0), 16.0, 0.8 * firm(d), 1.6),
            edge(0.0, 0.36),
            plop(0.075, hair(d, 700.0), 10.0, 0.32, 1.45),
        ],
        // Beads hop into a purse, and it plops shut.
        Sound::Coins => {
            let mut all = Vec::new();
            for (at, level) in [(0.0, 1.0), (0.066, 0.62), (0.119, 0.4), (0.16, 0.24)] {
                let bead = 0.6 * level * firm(d);
                all.push(knock(at, BookPlace1, hair(d, 988.0), 36.0, bead));
                all.push(click(at, 0.26 * level));
            }
            all.push(body(0.2, SmallLeather1, 0.9, 1_500.0, 0.06, 0.35));
            all.push(plop(0.2, hair(d, 392.0), 9.0, 0.42, 1.5));
            all
        }
        // A lid goes up, beads bounce about, closer and closer, and it shuts.
        Sound::Treasure => {
            let lid = Kind::Brush {
                rate: 1.0,
                hz: 2_400.0,
                secs: 0.16,
                from: 0.0,
            };
            let mut all = vec![
                hit(0.0, Cloth4, 0.3, lid),
                body(0.15, BookPlace2, 0.75, 900.0, 0.09, 0.7),
                knock(0.15, BookPlace3, hair(d, 392.0), 14.0, 0.45),
                edge(0.15, 0.22),
                plop(0.17, 300.0, 9.0, 0.85, 2.1),
            ];
            let (mut at, mut gap, mut level) = (0.36, 0.17, 0.5);
            for _ in 0..7 {
                all.push(knock(at, BookPlace1, hair(d, 784.0), 30.0, level));
                all.push(click(at, 0.36 * level));
                at += gap;
                gap *= 0.78;
                level *= 0.8;
            }
            all.push(body(at + 0.05, SmallLeather1, 0.9, 1_500.0, 0.06, 0.35));
            all.push(plop(at + 0.05, hair(d, 392.0), 9.0, 0.6, 1.7));
            all.push(plop(at + 0.15, hair(d, 392.0), 9.0, 0.3, 1.7));
            all
        }
        // Hooves that slow down and stop, and a hop of the load.
        Sound::Cart => {
            let (mut all, mut at, mut gap) = (Vec::new(), 0.0, 0.14);
            for i in 0..6 {
                let (hz, less) = ([523.0, 440.0][i % 2], 1.0 - 0.07 * i as f32);
                let hoof = 0.6 * less * firm(d);
                all.push(knock(at, BookPlace3, hair(d, hz), 12.0, hoof));
                all.push(body(at, Step2, 1.1, 900.0, 0.035, 0.3));
                all.push(edge(at, 0.38 * less));
                at += gap;
                gap *= 1.13;
            }
            all.push(body(at + 0.04, Leather, 0.85, 1_000.0, 0.08, 0.6));
            all.push(click(at + 0.04, 0.12));
            all.push(plop(at + 0.14, hair(d, 392.0), 9.0, 0.45, 1.7));
            all
        }
        // The axe bites, and a chip hops away.
        Sound::Chop => {
            let hz = one_of(d, &[392.0, 415.0, 440.0, 466.0]);
            let (hz, level) = (hair(d, hz), d.between(0.8, 1.0));
            let chip = one_of(d, &[880.0, 988.0, 1_047.0]);
            let (chip, hops) = (hair(d, chip), d.between(0.1, 0.14));
            let rate = d.between(0.8, 0.92);
            vec![
                body(0.0, Chop, rate, 2_400.0, 0.075, 0.8 * level),
                knock(0.0, BookPlace3, hz, 13.0, 0.55 * level),
                edge(0.0, 0.34 * level),
                plop(hops, chip, 10.0, 0.16, 1.0),
                plop(hops + 0.07, chip, 10.0, 0.12, 1.0),
                plop(hops + 0.115, chip, 10.0, 0.07, 1.0),
            ]
        }
        // A knock, and the hammer bounces.
        Sound::Hammer => {
            let hz = one_of(d, &[659.0, 698.0, 740.0]);
            let (hz, level) = (hair(d, hz), d.between(0.8, 1.0));
            vec![
                knock(0.0, BookPlace3, hz, 26.0, 0.7 * level),
                body(0.0, BookPlace3, 1.2, 1_500.0, 0.03, 0.45 * level),
                edge(0.0, 0.6 * level),
                knock(0.075, BookPlace3, hz, 12.0, 0.2 * level),
                edge(0.075, 0.13),
            ]
        }
        // The spade goes in, and the earth it threw plops down.
        Sound::Dig => {
            let (level, lands) = (d.between(0.85, 1.0), THROWN as f32);
            let scoop = Kind::Brush {
                rate: d.between(1.1, 1.3),
                hz: 2_600.0,
                secs: 0.15,
                from: 0.05,
            };
            let (cloth, step) = (one_of(d, &[Cloth1, Cloth3]), one_of(d, &[Step1, Step2]));
            let hz = one_of(d, &[220.0, 247.0, 262.0]);
            vec![
                click(0.0, 0.18),
                hit(0.0, cloth, 0.42 * level, scoop),
                body(lands, step, 0.9, 1_100.0, 0.08, 0.75 * level),
                plop(lands, hz, 7.0, 0.35 * level, 1.0),
                edge(lands, 0.08),
                plop(lands + 0.08, hair(d, 294.0), 8.0, 0.34 * level, 1.6),
                plop(lands + 0.15, hair(d, 330.0), 8.0, 0.18 * level, 1.6),
            ]
        }
        // Two or three drops: most pat a leaf, some are round, and now and
        // then one drips into a puddle.
        Sound::Drops => {
            let one = |d: &mut Dice| {
                let (at, soft) = (d.between(0.0, 0.16), d.roll().powi(2));
                let level = 0.25 + 0.75 * soft;
                match d.roll() {
                    k if k < 0.7 => {
                        let clip = one_of(d, &[Step2, BookPlace1, SmallLeather1]);
                        let (rate, hz) = (d.between(1.3, 2.1), d.between(1_300.0, 2_400.0));
                        body(at, clip, rate, hz, d.between(0.016, 0.03), 0.8 * level)
                    }
                    k if k < 0.92 => plop(at, d.between(520.0, 900.0), 3.0, 0.2 * level, 1.25),
                    _ => plop(at, d.between(380.0, 520.0), 5.0, 0.3 * level, 1.6),
                }
            };
            let mut all: Vec<Hit> = (0..2 + d.below(2)).map(|_| one(d)).collect();
            // On a leaf it has a small edge.
            let pats = all.iter().filter(|h| matches!(h.kind, Kind::Body { .. }));
            let edges: Vec<Hit> = pats.map(|h| click(h.at, 0.5 * h.level)).collect();
            all.extend(edges);
            all
        }
        _ => Vec::new(),
    }
}

/// What the world does by itself, and a page that is turned.
fn muffled(sound: Sound, d: &mut Dice) -> Vec<Grain> {
    use Clip::*;
    match sound {
        Sound::Page => {
            let clips = [BookFlip2, BookFlip3];
            vec![grain(d, &clips, (0.8, 0.95), 0.24, 0.0, 2_800.0)]
        }
        // Two to four quick pips, each sliding up a little.
        Sound::Bird => {
            let (hz, level) = (d.between(1_250.0, 1_750.0), d.between(0.1, 0.2));
            let (mut all, mut at) = (Vec::new(), 0.0);
            for _ in 0..2 + d.below(3) {
                let (hz, bend) = (hz * d.between(0.9, 1.12), d.between(1.15, 1.4));
                all.push(tok(d, hz, 16.0, level, at, bend));
                at += d.between(0.09, 0.16);
            }
            all
        }
        // A soft pop in the embers, now and then a round one.
        Sound::Fire => {
            let level = d.between(0.03, 0.08);
            if d.roll() < 0.2 {
                let hz = d.between(523.0, 784.0);
                vec![tok(d, hz, 6.0, 0.25 * level, 0.0, 1.2)]
            } else {
                let hz = d.between(800.0, 2_200.0);
                let clips = [BookFlip2, BookOpen, SmallLeather2];
                let g = grain(d, &clips, (0.7, 1.2), level, 0.0, hz);
                vec![Grain {
                    from: d.between(0.0, 0.03),
                    len: d.between(0.03, 0.08),
                    ..g
                }]
            }
        }
        // It washes up, and runs back over the sand.
        Sound::Wave => {
            let foam = d.between(0.6, 0.9);
            let (sea, wash) = ([Cloth1, Cloth3], [Cloth4, Cloth2]);
            let up = grain(d, &sea, (0.3, 0.36), 0.4, 0.0, 1_500.0);
            let back = grain(d, &wash, (0.32, 0.4), 0.26, foam, 2_600.0);
            let floor = |g: Grain, floor| Grain { floor, ..g };
            vec![
                swell(floor(up, 320.0), 0.4),
                swell(floor(back, 600.0), 0.35),
            ]
        }
        // A breeze in the leaves: two gusts, one into the other.
        Sound::Wind => {
            let gust = |d: &mut Dice, level, at| {
                let hz = d.between(1_700.0, 2_300.0);
                let g = grain(d, &[Cloth4, Cloth3, Cloth2], (0.3, 0.38), level, at, hz);
                swell(Grain { floor: 480.0, ..g }, 0.5)
            };
            let at = d.between(0.6, 1.0);
            vec![gust(d, 0.34, 0.0), gust(d, 0.22, at)]
        }
        // The hush of many drops too far off to tell apart.
        Sound::Drizzle => {
            let g = grain(
                d,
                &[Cloth1, Cloth2, Cloth3, Cloth4],
                (0.4, 0.55),
                0.3,
                0.0,
                2_600.0,
            );
            vec![swell(Grain { floor: 500.0, ..g }, 0.5)]
        }
        // Far off, it rolls over and away.
        Sound::Thunder => {
            let (mut all, mut at, mut level) = (Vec::new(), 0.0, 0.7);
            for _ in 0..4 + d.below(2) {
                let hz = d.between(170.0, 260.0);
                let g = grain(d, &[Cloth1, Cloth3, Cloth4], (0.16, 0.22), level, at, hz);
                all.push(swell(Grain { floor: 55.0, ..g }, 0.4));
                at += d.between(0.5, 1.0);
                level *= d.between(0.6, 0.95);
            }
            all
        }
        _ => Vec::new(),
    }
}

fn swell(g: Grain, share: f32) -> Grain {
    Grain {
        swell: Some(share),
        ..g
    }
}

#[cfg(test)]
pub(super) const ALL: [Sound; 16] = [
    Sound::Place,
    Sound::Mark,
    Sound::Coins,
    Sound::Treasure,
    Sound::Cart,
    Sound::Page,
    Sound::Chop,
    Sound::Hammer,
    Sound::Dig,
    Sound::Bird,
    Sound::Fire,
    Sound::Wave,
    Sound::Wind,
    Sound::Drops,
    Sound::Drizzle,
    Sound::Thunder,
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The highest pitch that is let through (Hz). Above it things squeak.
    const HIGHEST: f32 = 3_000.0;

    #[test]
    fn every_take_is_a_little_different() {
        for s in ALL {
            let mut dice = Dice::new(7);
            let takes: Vec<_> = (0..12).map(|_| take(s, &mut dice)).collect();
            for (i, t) in takes.iter().enumerate() {
                assert!(t.grains.len() + t.hits.len() > 0, "{s:?}");
                assert!(!takes[..i].contains(t), "{s:?} repeats itself");
            }
        }
    }

    #[test]
    fn grains_are_playable() {
        let mut dice = Dice::new(3);
        for s in ALL {
            for h in (0..50).flat_map(|_| take(s, &mut dice).hits) {
                assert!(h.level > 0.0 && h.level < 1.0, "{s:?} {h:?}");
                assert!(h.at >= 0.0 && h.sound().len() > 100, "{s:?} {h:?}");
            }
            for g in (0..200).flat_map(|_| take(s, &mut dice).grains) {
                assert!((0.1..=4.0).contains(&g.rate), "{s:?} {g:?}");
                assert!(g.level > 0.0 && g.level < 1.0, "{s:?} {g:?}");
                assert!(g.at >= 0.0 && g.from >= 0.0 && g.len > 0.0, "{s:?} {g:?}");
                // Only thunder is that low.
                let low = if s == Sound::Thunder { 150.0 } else { 250.0 };
                assert!((low..=HIGHEST).contains(&g.hz), "{s:?} {g:?}");
                assert!(g.floor < 0.5 * g.hz, "{s:?} {g:?}");
                let whole = g.clip.samples().len() as f32 / super::super::clips::RATE as f32;
                assert!(g.from < whole, "{s:?} starts past the end of {:?}", g.clip);
            }
        }
    }

    #[test]
    fn what_the_world_does_by_itself_is_ambience() {
        for s in ALL {
            use Sound::*;
            let alone = matches!(s, Bird | Fire | Wave | Wind | Drops | Drizzle | Thunder);
            assert_eq!(s.group() == Group::Ambience, alone, "{s:?}");
        }
    }
}
