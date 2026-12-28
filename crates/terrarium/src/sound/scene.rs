//! What is heard, and when: only what is on the screen, now and then, with
//! quiet in between.

use super::{Dice, Shot, Sound};
use crate::art::acts;

/// Seconds from one to the next, at the least and at the most.
const WIND: (f32, f32) = (5.0, 13.0);
const WAVES: (f32, f32) = (4.5, 8.0);
const FIRE: (f32, f32) = (0.06, 0.85);
const CRICKETS: (f32, f32) = (0.7, 2.6);
const BIRDS: (f32, f32) = (3.0, 14.0);
/// Between one bout of work that is heard and the next.
const WORK: (f32, f32) = (4.0, 10.0);
/// The first of each comes sooner.
const FIRST: (f32, f32) = (0.1, 1.2);
/// How far ahead a blow is seen coming (s), at a few frames a second.
const AHEAD: f64 = 0.12;
/// Blows are this far apart (s).
const BLOW: f64 = 0.4;
/// Now and then somebody takes a breath.
const BREATH: f32 = 0.2;
/// Marks closer together than this are one sound (s).
const STROKE: f64 = 0.14;

/// Work that makes a sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Craft {
    Chop,
    Hammer,
    Mine,
    Dig,
}

impl Craft {
    /// What is heard, on every how many blows, and how many in a bout. Every
    /// blow would be a rattle.
    fn bout(self) -> (Sound, u32, usize) {
        match self {
            Craft::Chop => (Sound::Chop, 2, 3),
            Craft::Hammer => (Sound::Hammer, 1, 3),
            Craft::Mine => (Sound::Hammer, 2, 2),
            Craft::Dig => (Sound::Dig, 3, 2),
        }
    }
}

/// Somebody at work on the screen, and how far to the left or right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worker {
    pub id: u32,
    pub craft: Craft,
    pub pan: f32,
}

/// What there is to hear on the screen: how much of each, 0 for none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Around {
    pub wind: f32,
    pub waves: f32,
    pub fire: f32,
    pub crickets: f32,
    pub birds: f32,
    pub workers: Vec<Worker>,
}

/// One villager who is heard at work, for a few blows.
struct Bout {
    id: u32,
    craft: Craft,
    left: usize,
    next: f64,
}

/// The pace of it all.
#[derive(Default)]
pub struct Scene {
    /// When each of the layers is next heard.
    layers: [Option<f64>; 5],
    bout: Option<Bout>,
    /// When work is next heard.
    work: Option<f64>,
}

impl Scene {
    /// What starts by `t` (seconds, as animations count).
    pub fn play(&mut self, around: &Around, t: f64, dice: &mut Dice) -> Vec<Shot> {
        let layers = [
            (Sound::Wind, around.wind, WIND),
            (Sound::Wave, around.waves, WAVES),
            (Sound::Fire, around.fire, FIRE),
            (Sound::Cricket, around.crickets, CRICKETS),
            (Sound::Bird, around.birds, BIRDS),
        ];
        let mut out = Vec::new();
        for ((sound, much, every), next) in layers.into_iter().zip(&mut self.layers) {
            if much <= 0.0 {
                *next = None;
                continue;
            }
            let due = *next.get_or_insert_with(|| t + f64::from(dice.between(FIRST.0, FIRST.1)));
            if t >= due {
                out.push(Shot {
                    sound,
                    vol: much,
                    pan: dice.between(-0.7, 0.7),
                    delay: 0.0,
                });
                // Less of it is also heard less often.
                let gap = dice.between(every.0, every.1) / much.max(0.5);
                *next = Some(t + f64::from(gap));
            }
        }
        out.extend(self.blow(&around.workers, t, dice));
        out
    }

    /// The next blow of whoever is heard at work.
    fn blow(&mut self, workers: &[Worker], t: f64, dice: &mut Dice) -> Option<Shot> {
        if self.bout.is_none() && !workers.is_empty() {
            let first = || t + f64::from(FIRST.1);
            if t < *self.work.get_or_insert_with(first) {
                return None;
            }
            let w = workers[dice.below(workers.len())];
            self.bout = Some(Bout {
                id: w.id,
                craft: w.craft,
                left: w.craft.bout().2 + dice.below(3),
                next: acts::next_blow(w.id, t),
            });
        }
        let b = self.bout.as_mut()?;
        let who = workers.iter().find(|w| w.id == b.id && w.craft == b.craft);
        let Some(who) = who.filter(|_| b.left > 0) else {
            self.bout = None;
            self.work = Some(t + f64::from(dice.between(WORK.0, WORK.1)));
            return None;
        };
        // Missed, after a long frame: the one after it.
        if b.next < t - AHEAD {
            b.next = acts::next_blow(b.id, t);
        }
        if b.next > t + AHEAD {
            return None;
        }
        let (sound, every, _) = b.craft.bout();
        let shot = Shot {
            sound,
            vol: dice.between(0.7, 1.0),
            pan: who.pan,
            delay: (b.next - t).max(0.0) as f32,
        };
        let blows = every + u32::from(dice.roll() < BREATH);
        b.next = acts::next_blow(b.id, b.next + BLOW * (f64::from(blows) - 0.5));
        b.left -= 1;
        Some(shot)
    }

    /// Begin afresh: nothing that would have been is caught up on.
    pub fn rest(&mut self) {
        *self = Self::default();
    }
}

/// What the player might hear about, as it stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    pub sprigs: u32,
    pub marks: usize,
    /// Changes when something is put down, moved, or taken back.
    pub laid: u64,
    pub cart: bool,
    /// Treasures on their way home.
    pub treasure: usize,
    /// Changes with every page looked at; 0 with none open.
    pub page: u64,
}

/// Notices what changed.
#[derive(Default)]
pub struct Watch {
    last: Option<Seen>,
    marked: Option<f64>,
}

impl Watch {
    pub fn news(&mut self, now: Seen, t: f64) -> Vec<Sound> {
        let Some(was) = self.last.replace(now) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut hear = |sound, changed: bool| {
            if changed {
                out.push(sound);
            }
        };
        hear(Sound::Coins, now.sprigs > was.sprigs);
        hear(Sound::Place, now.laid != was.laid);
        hear(Sound::Cart, now.cart && !was.cart);
        hear(Sound::Treasure, now.treasure > was.treasure);
        hear(Sound::Page, now.page != 0 && now.page != was.page);
        let marks = now.marks > was.marks && self.marked.is_none_or(|m| t - m >= STROKE);
        hear(Sound::Mark, marks);
        if marks {
            self.marked = Some(t);
        }
        out
    }

    /// What happened unheard stays unheard.
    pub fn rest(&mut self) {
        *self = Self::default();
    }
}

/// Whether anything is heard at all.
#[derive(Clone, Copy, Debug)]
pub struct Ears {
    pub on: bool,
    pub on_desktop: bool,
    /// The world is the wallpaper.
    pub wallpaper: bool,
    /// Covered, minimized, or not drawn.
    pub hidden: bool,
    /// The window is in front.
    pub focused: bool,
    /// Time away is being caught up on.
    pub catching_up: bool,
}

impl Ears {
    pub fn open(self) -> bool {
        let here = if self.wallpaper {
            self.on_desktop
        } else {
            self.focused
        };
        self.on && here && !self.hidden && !self.catching_up
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::acts;

    const FRAME: f64 = 1.0 / 30.0;

    /// Everything over `secs`, with when it is heard.
    fn listen(around: &Around, secs: f64) -> Vec<(f64, Shot)> {
        let (mut s, mut dice) = (Scene::default(), Dice::new(11));
        let mut out = Vec::new();
        for i in 0..(secs / FRAME) as u32 {
            let t = 50.0 + f64::from(i) * FRAME;
            let new = s.play(around, t, &mut dice);
            out.extend(new.into_iter().map(|x| (t + f64::from(x.delay), x)));
        }
        out
    }

    fn worker(id: u32, craft: Craft) -> Worker {
        Worker {
            id,
            craft,
            pan: 0.2,
        }
    }

    #[test]
    fn nothing_around_is_silence() {
        assert!(listen(&Around::default(), 120.0).is_empty());
    }

    #[test]
    fn only_what_is_there_is_heard() {
        let coast = Around {
            waves: 1.0,
            birds: 0.5,
            ..Around::default()
        };
        let all = listen(&coast, 300.0);
        let count = |s: Sound| all.iter().filter(|(_, x)| x.sound == s).count();
        assert!(
            (30..=75).contains(&count(Sound::Wave)),
            "{}",
            count(Sound::Wave)
        );
        assert!(
            (10..=60).contains(&count(Sound::Bird)),
            "{}",
            count(Sound::Bird)
        );
        assert_eq!(count(Sound::Wave) + count(Sound::Bird), all.len());
    }

    #[test]
    fn a_blow_is_heard_as_it_lands() {
        for (craft, id) in [
            (Craft::Chop, 3),
            (Craft::Hammer, 40),
            (Craft::Mine, 7),
            (Craft::Dig, 12),
        ] {
            let around = Around {
                workers: vec![worker(id, craft)],
                ..Around::default()
            };
            let all = listen(&around, 240.0);
            assert!(all.len() > 30, "{craft:?}: {}", all.len());
            for (at, _) in all {
                let off = acts::next_blow(id, at - 0.01) - at;
                assert!(off.abs() < 0.005, "{craft:?} is off by {off}");
            }
        }
    }

    #[test]
    fn work_leaves_room_for_quiet() {
        let around = Around {
            workers: (0..30).map(|i| worker(i, Craft::Chop)).collect(),
            ..Around::default()
        };
        let all = listen(&around, 300.0);
        // Thirty axes would be 75 blows a second.
        assert!((60..=400).contains(&all.len()), "{}", all.len());
        let mut at: Vec<f64> = all.iter().map(|a| a.0).collect();
        at.sort_by(f64::total_cmp);
        let quiet: f64 = at
            .windows(2)
            .map(|w| w[1] - w[0])
            .filter(|d| *d > 1.5)
            .sum();
        assert!(quiet > 90.0, "{quiet}");
    }

    #[test]
    fn who_stops_working_is_no_longer_heard() {
        let (mut s, mut dice) = (Scene::default(), Dice::new(1));
        let busy = Around {
            workers: vec![worker(5, Craft::Chop)],
            ..Around::default()
        };
        let mut t = 0.0;
        while s.play(&busy, t, &mut dice).is_empty() {
            t += FRAME;
            assert!(t < 60.0);
        }
        for i in 0..300 {
            let now = t + f64::from(i + 1) * FRAME;
            assert!(s.play(&Around::default(), now, &mut dice).is_empty());
        }
    }

    #[test]
    fn a_long_break_is_not_caught_up_on() {
        let (mut s, mut dice) = (Scene::default(), Dice::new(1));
        let fire = Around {
            fire: 1.0,
            ..Around::default()
        };
        s.play(&fire, 0.0, &mut dice);
        s.play(&fire, 5.0, &mut dice);
        assert!(s.play(&fire, 5_000.0, &mut dice).len() <= 2);
    }

    fn seen() -> Seen {
        Seen {
            sprigs: 40,
            marks: 2,
            laid: 9,
            ..Seen::default()
        }
    }

    #[test]
    fn opening_the_game_is_no_news() {
        let mut w = Watch::default();
        assert!(w.news(seen(), 0.0).is_empty());
        assert!(w.news(seen(), 1.0).is_empty());
        w.rest();
        let later = Seen {
            sprigs: 900,
            cart: true,
            ..seen()
        };
        assert!(w.news(later, 2.0).is_empty(), "it happened unheard");
    }

    #[test]
    fn each_change_has_its_sound() {
        let s = seen();
        for (now, sound) in [
            (Seen { sprigs: 41, ..s }, Sound::Coins),
            (Seen { marks: 3, ..s }, Sound::Mark),
            (Seen { laid: 10, ..s }, Sound::Place),
            (Seen { cart: true, ..s }, Sound::Cart),
            (Seen { treasure: 1, ..s }, Sound::Treasure),
            (Seen { page: 4, ..s }, Sound::Page),
        ] {
            let mut w = Watch::default();
            w.news(s, 0.0);
            assert_eq!(w.news(now, 1.0), [sound]);
            assert!(w.news(now, 2.0).is_empty(), "once");
            // The way back: money spent, a mark done, the cart gone.
            let back = w.news(s, 3.0);
            let kept = sound == Sound::Place;
            assert_eq!(!back.is_empty(), kept, "{sound:?}: {back:?}");
        }
    }

    #[test]
    fn marks_drawn_in_one_stroke_do_not_rattle() {
        let mut w = Watch::default();
        w.news(seen(), 0.0);
        let mut n = 0;
        for i in 1..=60 {
            let now = Seen {
                marks: 2 + i,
                ..seen()
            };
            n += w.news(now, i as f64 / 60.0).len();
        }
        assert!((4..=9).contains(&n), "{n} in a second");
    }

    #[test]
    fn the_wallpaper_is_silent_unless_asked() {
        let play = Ears {
            on: true,
            on_desktop: false,
            wallpaper: false,
            hidden: false,
            focused: true,
            catching_up: false,
        };
        assert!(play.open());
        assert!(!Ears { on: false, ..play }.open());
        assert!(
            !Ears {
                focused: false,
                ..play
            }
            .open()
        );
        assert!(
            !Ears {
                hidden: true,
                ..play
            }
            .open()
        );
        assert!(
            !Ears {
                catching_up: true,
                ..play
            }
            .open()
        );
        let desk = Ears {
            wallpaper: true,
            focused: false,
            ..play
        };
        assert!(!desk.open());
        let asked = Ears {
            on_desktop: true,
            ..desk
        };
        assert!(asked.open());
        assert!(
            !Ears {
                hidden: true,
                ..asked
            }
            .open()
        );
        assert!(!Ears { on: false, ..asked }.open());
    }
}
