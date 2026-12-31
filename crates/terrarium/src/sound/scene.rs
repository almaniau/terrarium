//! What is heard, and when: only what is close by, one thing after the other,
//! with quiet in between.

use super::hand::{HUSH, LAP};
use super::{Dice, Shot, Sound};
use crate::art::acts::{self, Act};

/// Seconds from one to the next, at the least and at the most.
const WIND: (f32, f32) = (12.0, 24.0);
const BIRDS: (f32, f32) = (6.0, 14.0);
const FIRE: (f32, f32) = (0.15, 1.3);
/// Now and then the embers are still for a while: how often, and how long.
const EMBERS: (f32, (f32, f32)) = (0.2, (3.0, 8.0));
/// Between one round of work that is heard and the next, half way off.
const WORK: (f32, f32) = (5.0, 11.0);
/// Drops in a shower and in a storm.
const SHOWER: (f32, f32) = (0.12, 0.24);
const POUR: (f32, f32) = (0.07, 0.15);
/// How loud a shower is, next to a storm.
const LIGHT: f32 = 0.8;
/// What is far off is also heard less often, down to this share.
const SELDOM: f32 = 0.25;
/// Birds, wind, and work take turns: this long for each (s).
const TURN: f64 = 1.5;
/// Everything is still this long for what the player should hear (s).
const WAY: f64 = 1.5;
/// Coins are not told of again for this long (s).
const PAID: f64 = 8.0;
/// The first of each comes sooner.
const FIRST: (f32, f32) = (0.1, 1.2);
/// How far ahead a blow is seen coming (s): what the way to the speakers
/// takes, and a slow frame. One that is this late is left out.
const AHEAD: f64 = 0.35;
const LATE: f64 = 0.12;
/// Blows are farther apart than this (s).
const BLOW: f64 = 0.4;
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
    pub fn act(self) -> Act {
        match self {
            Craft::Chop => Act::Chop,
            Craft::Hammer => Act::Hammer,
            Craft::Mine => Act::Mine,
            Craft::Dig => Act::Dig,
        }
    }

    pub fn sound(self) -> Sound {
        match self {
            Craft::Chop => Sound::Chop,
            Craft::Hammer | Craft::Mine => Sound::Hammer,
            Craft::Dig => Sound::Dig,
        }
    }
}

/// Somebody at work on the screen, how far to the left or right, and how close
/// (1: right here, 0: too far to hear).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worker {
    pub id: u32,
    pub craft: Craft,
    pub pan: f32,
    pub near: f32,
}

/// What there is to hear on the screen: how much of each, 0 for none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Around {
    pub wind: f32,
    /// Which side the trees are on that it goes through.
    pub trees: f32,
    pub waves: f32,
    pub fire: f32,
    pub birds: f32,
    pub rain: f32,
    /// It rains hard, at night.
    pub storm: bool,
    pub workers: Vec<Worker>,
}

/// One villager who is heard at work, for a round of blows.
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
    layers: [Option<f64>; 3],
    /// The same for drops, their hush, and the sea.
    beds: [Option<f64>; 3],
    bout: Option<Bout>,
    /// When work is next heard.
    work: f64,
    /// Until when it is somebody's turn, and until when all is still.
    turn: f64,
    still: f64,
}

impl Scene {
    /// What starts by `t` (seconds, as animations count).
    pub fn play(&mut self, around: &Around, t: f64, dice: &mut Dice) -> Vec<Shot> {
        let layers = [
            (Sound::Wind, around.wind, WIND),
            (Sound::Fire, around.fire, FIRE),
            (Sound::Bird, around.birds, BIRDS),
        ];
        // Rain and the sea do not stop for anything.
        let mut out = self.beds(around, t, dice);
        if t < self.still {
            return out;
        }
        let soon = |b: &Bout| b.next < t + TURN;
        let busy = self.bout.as_ref().is_some_and(soon);
        for ((sound, much, every), next) in layers.into_iter().zip(&mut self.layers) {
            if much <= 0.0 {
                *next = None;
                continue;
            }
            let due = *next.get_or_insert_with(|| t + f64::from(dice.between(FIRST.0, FIRST.1)));
            let alone = sound == Sound::Fire;
            if t >= due && (alone || t >= self.turn && !busy) {
                if !alone {
                    self.turn = t + TURN;
                }
                out.push(Shot {
                    sound,
                    vol: much,
                    pan: match sound {
                        Sound::Wind => around.trees + dice.between(-0.1, 0.1),
                        _ => dice.between(-0.7, 0.7),
                    },
                    delay: 0.0,
                });
                // Less of it is also heard less often.
                let mut gap = dice.between(every.0, every.1) / much.max(SELDOM);
                if alone && dice.roll() < EMBERS.0 {
                    gap += dice.between(EMBERS.1.0, EMBERS.1.1);
                }
                *next = Some(t + f64::from(gap));
            }
        }
        out.extend(self.blow(&around.workers, t, dice));
        out
    }

    /// Something the player should hear: all else waits.
    pub fn make_way(&mut self, t: f64) {
        self.still = t + WAY;
    }

    /// The next blow of whoever is heard at work: a whole round of them, each
    /// as it lands.
    fn blow(&mut self, workers: &[Worker], t: f64, dice: &mut Dice) -> Option<Shot> {
        if self.bout.is_none() {
            if workers.is_empty() || t < self.work {
                return None;
            }
            let w = closest(workers, dice)?;
            self.bout = Some(Bout {
                id: w.id,
                craft: w.craft,
                left: acts::blows(w.craft.act()),
                next: acts::first_blow(w.craft.act(), w.id, t.max(self.turn))?,
            });
        }
        let b = self.bout.as_mut()?;
        let act = b.craft.act();
        let who = workers.iter().find(|w| w.id == b.id && w.craft == b.craft);
        let Some(who) = who.filter(|_| b.left > 0) else {
            // Right beside somebody nothing is missed; farther off, more and
            // more of it is.
            let far = 1.0 / who.map_or(1.0, |w| w.near).max(SELDOM) - 1.0;
            self.bout = None;
            self.work = t + f64::from(dice.between(WORK.0, WORK.1) * far);
            return None;
        };
        // Missed, after a long frame: the one after it.
        if b.next < t - LATE {
            b.next = acts::next_blow(act, b.id, t)?;
        }
        if b.next > t + AHEAD {
            return None;
        }
        let shot = Shot {
            sound: b.craft.sound(),
            vol: who.near * dice.between(0.8, 1.0),
            pan: who.pan,
            delay: (b.next - t).max(0.0) as f32,
        };
        self.turn = self.turn.max(b.next + TURN);
        b.next = acts::next_blow(act, b.id, b.next + BLOW)?;
        b.left -= 1;
        Some(shot)
    }

    /// Drops all along with the hush behind them, and the sea.
    fn beds(&mut self, around: &Around, t: f64, dice: &mut Dice) -> Vec<Shot> {
        let mut out = Vec::new();
        let (drops, hard) = if around.storm {
            (POUR, 1.0)
        } else {
            (SHOWER, LIGHT)
        };
        let rain = around.rain * hard;
        let beds = [
            (Sound::Drops, rain, drops, 0.9),
            (Sound::Drizzle, rain, (HUSH, HUSH), 0.3),
            (Sound::Wave, around.waves, (LAP, LAP), 0.3),
        ];
        for ((sound, vol, every, wide), next) in beds.into_iter().zip(&mut self.beds) {
            if vol <= 0.0 {
                *next = None;
                continue;
            }
            if t < *next.get_or_insert(t) {
                continue;
            }
            out.push(Shot {
                sound,
                vol,
                pan: dice.between(-wide, wide),
                delay: 0.0,
            });
            *next = Some(t + f64::from(dice.between(every.0, every.1)));
        }
        out
    }

    /// Begin afresh: nothing that would have been is caught up on.
    pub fn rest(&mut self) {
        *self = Self::default();
    }
}

/// Mostly who is closest; now and then somebody a little farther off.
fn closest(workers: &[Worker], dice: &mut Dice) -> Option<Worker> {
    let weight = |w: &Worker| w.near.powi(3);
    let mut at = dice.roll() * workers.iter().map(weight).sum::<f32>();
    let here = |w: &&Worker| {
        at -= weight(w);
        at <= 0.0 && w.near > 0.0
    };
    workers.iter().find(here).copied()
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
    paid: Option<f64>,
}

impl Watch {
    /// The one thing worth hearing about, if there is any.
    pub fn news(&mut self, now: Seen, t: f64) -> Option<Sound> {
        let was = self.last.replace(now)?;
        let rested = |last: Option<f64>, gap| last.is_none_or(|l| t - l >= gap);
        // Treasure brings coins, and what is taken back does too: what comes
        // first here is what is told.
        let sound = if now.treasure > was.treasure {
            Sound::Treasure
        } else if now.cart && !was.cart {
            Sound::Cart
        } else if now.laid != was.laid {
            Sound::Place
        } else if now.page != 0 && now.page != was.page {
            Sound::Page
        } else if now.marks > was.marks && rested(self.marked, STROKE) {
            self.marked = Some(t);
            Sound::Mark
        } else if now.sprigs > was.sprigs && rested(self.paid, PAID) {
            self.paid = Some(t);
            Sound::Coins
        } else {
            return None;
        };
        Some(sound)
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
    /// The wallpaper may be heard...
    pub on_desktop: bool,
    /// ...by somebody at the desktop, and not in another window.
    pub at_desktop: bool,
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
            self.on_desktop && self.at_desktop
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
            near: 1.0,
        }
    }

    fn at(near: f32, id: u32) -> Worker {
        Worker {
            near,
            ..worker(id, Craft::Chop)
        }
    }

    #[test]
    fn who_is_closest_is_who_is_heard() {
        let around = Around {
            workers: (0..8)
                .map(|i| at(if i == 3 { 0.9 } else { 0.2 }, i))
                .collect(),
            ..Around::default()
        };
        let all = listen(&around, 600.0);
        let close = all.iter().filter(|(_, x)| x.vol > 0.5).count();
        assert!(close * 10 > all.len() * 8, "{close} of {}", all.len());
    }

    #[test]
    fn work_far_off_is_soft_and_seldom() {
        let hear = |near| {
            let workers = vec![at(near, 3)];
            listen(
                &Around {
                    workers,
                    ..Around::default()
                },
                600.0,
            )
        };
        let loud =
            |all: &[(f64, Shot)]| all.iter().map(|x| x.1.vol).sum::<f32>() / all.len() as f32;
        let (here, far) = (hear(1.0), hear(0.2));
        assert!(loud(&far) < 0.3 * loud(&here));
        assert!(2 * far.len() < here.len(), "{} {}", far.len(), here.len());
        assert!(hear(0.0).is_empty());
    }

    /// Everything there is, all at once.
    fn crowd() -> Around {
        Around {
            wind: 1.0,
            waves: 1.0,
            fire: 1.0,
            birds: 1.0,
            workers: (0..12).map(|i| at(0.8, i)).collect(),
            ..Around::default()
        }
    }

    #[test]
    fn a_crowd_takes_turns() {
        let mut all = listen(&crowd(), 600.0);
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let back = |s: Sound| matches!(s, Sound::Bird | Sound::Wind);
        for (i, (t, x)) in all.iter().enumerate().filter(|(_, x)| back(x.1.sound)) {
            let same = |y: &&(f64, Shot)| !matches!(y.1.sound, Sound::Fire | Sound::Wave);
            let next = all[i + 1..].iter().find(same);
            assert!(next.is_none_or(|n| n.0 - t > 1.4), "{:?} at {t}", x.sound);
        }
        let quiet = all.windows(2).map(|w| w[1].0 - w[0].0).filter(|d| *d > 1.0);
        let quiet: f64 = quiet.sum();
        assert!(quiet > 240.0, "{quiet} s of 600");
    }

    #[test]
    fn what_the_player_does_is_not_talked_over() {
        let (mut s, mut dice) = (Scene::default(), Dice::new(5));
        let mut after = 0;
        for i in 0..9_000 {
            let t = f64::from(i) * FRAME;
            if i % 150 == 0 {
                s.make_way(t);
            }
            let mut new = s.play(&crowd(), t, &mut dice);
            new.retain(|x| x.sound != Sound::Wave);
            after += if i % 150 < 24 { new.len() } else { 0 };
        }
        assert_eq!(after, 0);
    }

    #[test]
    fn nothing_around_is_silence() {
        assert!(listen(&Around::default(), 120.0).is_empty());
    }

    #[test]
    fn only_what_is_there_is_heard() {
        let coast = Around {
            waves: 1.0,
            wind: 0.5,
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
            (5..=60).contains(&count(Sound::Wind)),
            "{}",
            count(Sound::Wind)
        );
        assert_eq!(count(Sound::Wave) + count(Sound::Wind), all.len());
    }

    const CRAFTS: [(Craft, u32); 4] = [
        (Craft::Chop, 3),
        (Craft::Hammer, 40),
        (Craft::Mine, 7),
        (Craft::Dig, 12),
    ];

    #[test]
    fn a_blow_is_heard_as_it_lands() {
        for (craft, id) in CRAFTS {
            let around = Around {
                workers: vec![worker(id, craft)],
                ..Around::default()
            };
            let all = listen(&around, 240.0);
            assert!(all.len() > 30, "{craft:?}: {}", all.len());
            for (at, _) in all {
                let off = acts::next_blow(craft.act(), id, at - 0.01).unwrap() - at;
                assert!(off.abs() < 0.005, "{craft:?} is off by {off}");
            }
        }
    }

    #[test]
    fn right_beside_somebody_no_blow_is_silent() {
        for (craft, id) in CRAFTS {
            let around = Around {
                workers: vec![worker(id, craft)],
                wind: 1.0,
                birds: 1.0,
                ..Around::default()
            };
            let all = listen(&around, 240.0);
            let heard: Vec<f64> = all
                .iter()
                .filter(|(_, x)| x.sound == craft.sound())
                .map(|x| x.0)
                .collect();
            let (mut t, mut seen) = (heard[0] - 0.01, 0);
            while t < 285.0 {
                let blow = acts::next_blow(craft.act(), id, t).unwrap();
                let near = heard.iter().any(|h| (h - blow).abs() < 0.005);
                assert!(near, "{craft:?} at {blow} is silent");
                (t, seen) = (blow + 0.1, seen + 1);
            }
            assert!(seen > 30, "{craft:?}: {seen}");
        }
    }

    #[test]
    fn rain_is_there_all_along_and_harder_in_a_storm() {
        let wet = |rain, storm| Around {
            rain,
            storm,
            ..Around::default()
        };
        let of = |all: &[(f64, Shot)], s: Sound| all.iter().filter(|x| x.1.sound == s).count();
        let (shower, storm) = (
            listen(&wet(1.0, false), 600.0),
            listen(&wet(1.0, true), 600.0),
        );
        for all in [&shower, &storm] {
            let hole = all.windows(2).map(|w| w[1].0 - w[0].0).fold(0.0, f64::max);
            assert!(hole < 1.0, "{hole} s without a drop");
        }
        assert!(of(&storm, Sound::Drops) > of(&shower, Sound::Drops) * 5 / 4);
        assert!(listen(&wet(0.0, false), 60.0).is_empty());
    }

    #[test]
    fn the_sea_at_the_shore_never_stops() {
        let coast = Around {
            waves: 0.6,
            ..Around::default()
        };
        let all = listen(&coast, 300.0);
        let gap = all.windows(2).map(|w| w[1].0 - w[0].0).fold(0.0, f64::max);
        assert!(gap < 1.1 * f64::from(LAP), "{gap} s");
    }

    #[test]
    fn rain_goes_on_when_the_player_does_something() {
        let (mut s, mut dice) = (Scene::default(), Dice::new(5));
        let rain = Around {
            rain: 1.0,
            ..Around::default()
        };
        s.make_way(0.0);
        let n: usize = (0..30)
            .map(|i| s.play(&rain, f64::from(i) * FRAME, &mut dice).len())
            .sum();
        assert!(n > 3, "{n}");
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
        assert!(w.news(seen(), 0.0).is_none());
        assert!(w.news(seen(), 1.0).is_none());
        w.rest();
        let later = Seen {
            sprigs: 900,
            cart: true,
            ..seen()
        };
        assert!(w.news(later, 2.0).is_none(), "it happened unheard");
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
            assert_eq!(w.news(now, 1.0), Some(sound));
            assert!(w.news(now, 2.0).is_none(), "once");
            // The way back: money spent, a mark done, the cart gone.
            let back = w.news(s, 3.0);
            let kept = sound == Sound::Place;
            assert_eq!(back.is_some(), kept, "{sound:?}: {back:?}");
        }
    }

    #[test]
    fn one_thing_is_told_at_a_time_and_coins_not_over_and_over() {
        let mut w = Watch::default();
        w.news(seen(), 0.0);
        let sold = Seen {
            sprigs: 60,
            laid: 10,
            treasure: 1,
            ..seen()
        };
        assert_eq!(w.news(sold, 1.0), Some(Sound::Treasure));
        let mut n = 0;
        for i in 1..=60 {
            let sprigs = 60 + i;
            let new = w.news(Seen { sprigs, ..sold }, 1.0 + f64::from(i) * 0.5);
            n += usize::from(new.is_some());
        }
        assert!((2..=5).contains(&n), "{n} times in half a minute");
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
            n += usize::from(w.news(now, i as f64 / 60.0).is_some());
        }
        assert!((4..=9).contains(&n), "{n} in a second");
    }

    #[test]
    fn the_wallpaper_is_heard_only_by_who_is_at_it() {
        let play = Ears {
            on: true,
            on_desktop: false,
            at_desktop: true,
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
        // Looking on while working in another window.
        assert!(
            !Ears {
                at_desktop: false,
                ..asked
            }
            .open()
        );
    }
}
