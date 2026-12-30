//! Background songs: which one is on (`Jukebox`, beside the window) and how
//! it sounds (`Deck`, in the mixer). Who made them is in
//! `assets/music/CREDITS.md`.

use super::Dice;
use super::mixer::OUT_RATE;
use super::qoa::Reader;

pub struct Song {
    pub name: &'static str,
    pub by: &'static str,
    file: &'static [u8],
}

macro_rules! songs {
    ($($name:literal, $by:literal, $file:literal;)*) => {
        [$(Song {
            name: $name,
            by: $by,
            file: include_bytes!(concat!("../../../../assets/music/", $file, ".qoa")),
        }),*]
    };
}

pub static SONGS: [Song; 11] = songs! {
    "Apple Cider", "Zane Little Music", "apple_cider";
    "Bossa Town", "KarateStudios", "bossa_town";
    "Cozy Puzzle", "MintoDog", "cozy_puzzle";
    "Cutie Pie", "FrancisLeeMusic", "cutie_pie";
    "Chill-evator", "Haley Halcyon", "chill_evator";
    "more ice, please?", "toveno", "more_ice";
    "Shop Theme", "CleytonKauffman", "shop_theme";
    "Headscratcher", "congusbongus", "headscratcher";
    "Green Salon", "Yubatake", "green_salon";
    "Tuesday Vibraphone", "Pro Sensory", "tuesday_vibraphone";
    "Vintage Hawaii", "Tarush Singhal", "vintage_hawaii";
};

/// How loud a song is beside the town: about as loud as people at work.
const LEVEL: f32 = 0.08;
/// Music comes and goes this slowly (s).
const FADE: f32 = 0.8;
/// How far a song has come, in thousandths; from here on it is over.
pub const OVER: u32 = 1_000;
/// How long it is quiet between two songs (s).
pub const REST: f64 = 20.0;

/// A song on its way out, at the speakers' rate.
struct Tape {
    song: Reader,
    part: Vec<[i16; 2]>,
    at: usize,
    /// The samples around the one that is due, which is between the second and
    /// the third, `between` of the way.
    near: [[f32; 2]; 4],
    between: f32,
    step: f32,
    /// Samples read so far, and those of silence after the last.
    gone: u32,
    after: u32,
}

impl Tape {
    fn new(song: usize) -> Self {
        let song = Reader::new(SONGS[song].file).expect("the songs can be read");
        let step = song.rate as f32 / OUT_RATE as f32;
        let mut tape = Self {
            song,
            part: Vec::new(),
            at: 0,
            near: [[0.0; 2]; 4],
            between: 0.0,
            step,
            gone: 0,
            after: 0,
        };
        tape.pull();
        tape.pull();
        tape
    }

    fn pull(&mut self) {
        if self.at == self.part.len() {
            self.at = 0;
            if !self.song.read(&mut self.part) {
                self.part.clear();
            }
        }
        self.near.rotate_left(1);
        self.near[3] = match self.part.get(self.at) {
            Some(x) => {
                self.at += 1;
                self.gone += 1;
                x.map(|v| f32::from(v) / 32_768.0)
            }
            None => {
                self.after += 1;
                [0.0; 2]
            }
        };
    }

    /// None when it is over.
    fn next(&mut self) -> Option<[f32; 2]> {
        while self.between >= 1.0 {
            self.between -= 1.0;
            self.pull();
        }
        if self.after > 2 {
            return None;
        }
        let u = self.between;
        self.between += self.step;
        let [a, b, c, d] = self.near;
        // A smooth line through all four.
        Some(std::array::from_fn(|e| {
            let one = (c[e] - a[e]) / 2.0;
            let two = a[e] - 2.5 * b[e] + 2.0 * c[e] - d[e] / 2.0;
            let three = (d[e] - a[e]) / 2.0 + 1.5 * (b[e] - c[e]);
            b[e] + u * (one + u * (two + u * three))
        }))
    }

    fn share(&self) -> u32 {
        let share = u64::from(self.gone) * u64::from(OVER) / u64::from(self.song.len.max(1));
        (share as u32).min(OVER - 1)
    }
}

/// Plays one song at a time, and stops and starts without a click.
#[derive(Default)]
pub struct Deck {
    tape: Option<Tape>,
    /// The song that comes once this one has faded out.
    cue: Option<(usize, u32)>,
    /// What the song on now was asked for with.
    ticket: u32,
    over: bool,
    /// How loud it is, and should be: 1 is as loud as it was meant.
    now: f32,
    to: f32,
}

impl Deck {
    /// Put on `song`, from its beginning. `ticket` is what `state` calls it.
    pub fn put(&mut self, song: usize, ticket: u32) {
        self.cue = Some((song, ticket));
        if self.now == 0.0 || self.tape.is_none() {
            self.change();
        }
    }

    fn change(&mut self) {
        if let Some((song, ticket)) = self.cue.take() {
            self.tape = Some(Tape::new(song));
            (self.ticket, self.over, self.now) = (ticket, false, 0.0);
        }
    }

    /// 0 holds the song where it is.
    pub fn volume(&mut self, to: f32) {
        self.to = to;
    }

    /// There is something to hear, now or in a moment.
    pub fn plays(&self) -> bool {
        self.tape.is_some() && (self.now > 0.0 || self.to > 0.0)
    }

    /// Which song is on, by its ticket, and how far it has come.
    pub fn state(&self) -> (u32, u32) {
        let share = match &self.tape {
            _ if self.over => OVER,
            Some(t) => t.share(),
            None => 0,
        };
        (self.ticket, share)
    }

    pub fn next(&mut self) -> [f32; 2] {
        if !self.plays() {
            return [0.0; 2];
        }
        let to = if self.cue.is_some() { 0.0 } else { self.to };
        let step = 1.0 / (FADE * OUT_RATE as f32);
        self.now += (to - self.now).clamp(-step, step);
        if self.now == 0.0 {
            self.change();
            return [0.0; 2];
        }
        match self.tape.as_mut().and_then(Tape::next) {
            Some(x) => x.map(|v| v * self.now * LEVEL),
            None => {
                self.tape = None;
                (self.over, self.now) = (true, 0.0);
                self.change();
                [0.0; 2]
            }
        }
    }
}

/// Chooses the songs: all of them in some order, then all of them in another.
pub struct Jukebox {
    dice: Dice,
    order: Vec<usize>,
    at: usize,
    /// One for each time a song is put on.
    ticket: u32,
    share: f32,
    /// Quiet until then.
    rest: Option<f64>,
}

impl Jukebox {
    pub fn new(seed: u64) -> Self {
        let mut all = Self {
            dice: Dice::new(seed),
            order: (0..SONGS.len()).collect(),
            at: 0,
            ticket: 1,
            share: 0.0,
            rest: None,
        };
        all.shuffle();
        all
    }

    fn shuffle(&mut self) {
        let last = self.order.last().copied();
        for i in (1..self.order.len()).rev() {
            self.order.swap(i, self.dice.below(i + 1));
        }
        // Not the one that was just on.
        if self.order.first().copied() == last {
            let end = self.order.len() - 1;
            self.order.swap(0, end);
        }
    }

    /// The song that is on, or comes next.
    pub fn song(&self) -> usize {
        self.order[self.at]
    }

    /// How far it has come, 0 to 1.
    pub fn share(&self) -> f32 {
        self.share
    }

    /// The song to put on, and its ticket: none while it is quiet.
    pub fn cue(&self) -> Option<(usize, u32)> {
        self.rest.is_none().then(|| (self.song(), self.ticket))
    }

    fn step(&mut self) {
        self.at += 1;
        if self.at == self.order.len() {
            self.at = 0;
            self.shuffle();
        }
    }

    fn start(&mut self) {
        self.ticket += 1;
        (self.share, self.rest) = (0.0, None);
    }

    pub fn next(&mut self) {
        self.step();
        self.start();
    }

    pub fn back(&mut self) {
        self.at = self.at.checked_sub(1).unwrap_or(self.order.len() - 1);
        self.start();
    }

    /// Whoever wants music now does not wait.
    pub fn go_on(&mut self) {
        if self.rest.is_some() {
            self.start();
        }
    }

    /// `ticket` has come `share` of its way, at time `t`.
    pub fn turn(&mut self, (ticket, share): (u32, u32), t: f64) {
        if let Some(until) = self.rest {
            if t >= until {
                self.start();
            }
        } else if ticket == self.ticket {
            if share >= OVER {
                self.step();
                (self.share, self.rest) = (0.0, Some(t + REST));
            } else {
                self.share = share as f32 / OVER as f32;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::mixer::OUT_RATE;
    use super::*;

    const SECOND: usize = OUT_RATE as usize;

    fn hear(d: &mut Deck, secs: f32) -> Vec<f32> {
        let n = (secs * SECOND as f32) as usize;
        (0..n).map(|_| d.next()[0]).collect()
    }

    fn top(x: &[f32]) -> f32 {
        x.iter().fold(0.0, |a, v| a.max(v.abs()))
    }

    /// The largest step from one sample to the next.
    fn jump(x: &[f32]) -> f32 {
        x.windows(2).fold(0.0, |a, w| a.max((w[1] - w[0]).abs()))
    }

    #[test]
    fn every_song_plays_to_its_end_and_is_as_loud_as_the_others() {
        for (i, s) in SONGS.iter().enumerate() {
            let mut r = Reader::new(s.file).expect(s.name);
            let secs = r.len as f32 / r.rate as f32;
            assert!((60.0..320.0).contains(&secs), "{}: {secs} s", s.name);
            let (mut n, mut sum, mut top) = (0u32, 0.0f64, 0i32);
            let mut part = Vec::new();
            while r.read(&mut part) {
                n += part.len() as u32;
                for v in part.iter().flatten() {
                    sum += f64::from(*v).powi(2);
                    top = top.max(i32::from(*v).abs());
                }
            }
            assert_eq!(n, r.len, "{} is cut off", s.name);
            let rms = 10.0 * (sum / f64::from(2 * n) / 32_768f64.powi(2)).log10();
            assert!((-27.0..-15.0).contains(&rms), "{}: {rms} dB", s.name);
            assert!((8_000..32_000).contains(&top), "{}: {top}", s.name);
            assert!(!s.name.is_empty() && !s.by.is_empty());
            let twice = SONGS[..i]
                .iter()
                .any(|o| o.name == s.name || o.file == s.file);
            assert!(!twice, "{} is there twice", s.name);
        }
    }

    #[test]
    fn whoever_made_a_song_is_named_with_it() {
        let credits = include_str!("../../../../assets/music/CREDITS.md");
        for s in &SONGS {
            let line = credits.lines().find(|l| l.contains(s.name));
            let line = line.unwrap_or_else(|| panic!("{} has no credit", s.name));
            assert!(line.contains(s.by) && line.contains("https://"), "{line}");
        }
    }

    #[test]
    fn a_song_is_as_long_and_as_high_here_as_where_it_was_made() {
        let len = |i: usize| {
            let r = Reader::new(SONGS[i].file).unwrap();
            r.len as f32 / r.rate as f32
        };
        let short = (0..SONGS.len()).min_by(|&a, &b| len(a).total_cmp(&len(b)));
        let i = short.unwrap();
        let mut tape = Tape::new(i);
        let mut n = 0;
        while tape.next().is_some() {
            n += 1;
        }
        let secs = n as f32 / SECOND as f32;
        assert!((secs - len(i)).abs() < 0.01, "{secs} for {}", len(i));
    }

    #[test]
    fn music_comes_and_goes_softly_and_goes_on_where_it_was() {
        let mut d = Deck::default();
        assert!(!d.plays() && top(&hear(&mut d, 0.1)) == 0.0);
        d.put(0, 1);
        assert!(!d.plays(), "nobody asked to hear it yet");
        assert_eq!(top(&hear(&mut d, 0.5)), 0.0);
        assert_eq!(d.state(), (1, 0), "and it waits");
        d.volume(1.0);
        assert!(d.plays());
        let x = hear(&mut d, 6.0);
        assert!(top(&x[..SECOND / 50]) < 0.1 * top(&x), "it fades in");
        d.volume(0.0);
        let out = hear(&mut d, 1.5);
        assert_eq!(top(&out[SECOND..]), 0.0, "and out");
        assert!(jump(&out) <= 1.5 * jump(&x), "without a click");
        assert!(!d.plays());
        let was = d.state();
        assert!(was.1 > 0);
        hear(&mut d, 3.0);
        assert_eq!(d.state(), was, "it stays where it was");
        d.volume(1.0);
        hear(&mut d, 3.0);
        assert!(d.state().1 > was.1);
    }

    #[test]
    fn another_song_starts_from_its_beginning_and_without_a_click() {
        let mut d = Deck::default();
        d.volume(1.0);
        d.put(0, 1);
        let x = hear(&mut d, 8.0);
        d.put(3, 2);
        let y = hear(&mut d, 3.0);
        assert!(jump(&y) <= 2.0 * jump(&x), "{} {}", jump(&y), jump(&x));
        assert_eq!(d.state().0, 2);
        assert!(d.state().1 < 30, "from the beginning: {:?}", d.state());
        // The last one asked for is the one that comes.
        for t in 3..8 {
            d.put(t as usize, t);
        }
        hear(&mut d, 2.0);
        assert_eq!(d.state().0, 7);
    }

    #[test]
    fn it_says_when_a_song_is_over() {
        let mut d = Deck::default();
        d.volume(1.0);
        d.put(0, 9);
        while d.state().1 < OVER {
            assert!(d.plays());
            hear(&mut d, 5.0);
        }
        assert_eq!(d.state(), (9, OVER));
        assert!(!d.plays() && top(&hear(&mut d, 0.1)) == 0.0);
        d.put(1, 10);
        assert!(d.plays() && d.state() == (10, 0));
    }

    #[test]
    fn every_song_comes_once_before_any_comes_again() {
        for seed in 0..20 {
            let mut j = Jukebox::new(seed);
            let mut last = None;
            for round in 0..4 {
                let mut heard = Vec::new();
                for _ in 0..SONGS.len() {
                    let now = j.song();
                    assert_ne!(Some(now), last, "round {round}: twice in a row");
                    last = Some(now);
                    heard.push(now);
                    j.next();
                }
                heard.sort_unstable();
                assert_eq!(heard, (0..SONGS.len()).collect::<Vec<_>>());
            }
        }
        let first = |seed| Jukebox::new(seed).song();
        assert!(
            (1..20).any(|s| first(s) != first(0)),
            "in another order each time"
        );
    }

    #[test]
    fn back_is_where_it_came_from() {
        let mut j = Jukebox::new(4);
        let mut was = vec![j.song()];
        for _ in 0..SONGS.len() - 1 {
            j.next();
            was.push(j.song());
        }
        for s in was.iter().rev() {
            assert_eq!(j.song(), *s);
            j.back();
        }
        assert!(j.song() < SONGS.len(), "before the first there is one, too");
    }

    #[test]
    fn between_two_songs_it_is_quiet_for_a_while() {
        let mut j = Jukebox::new(2);
        let (one, t) = j.cue().expect("one is on");
        j.turn((t, 500), 10.0);
        assert_eq!((j.cue(), j.share()), (Some((one, t)), 0.5));
        j.turn((t, OVER), 20.0);
        assert_ne!(j.song(), one, "it says what comes next");
        assert_eq!((j.cue(), j.share()), (None, 0.0));
        j.turn((t, OVER), 20.0 + REST - 0.1);
        assert_eq!(j.cue(), None);
        j.turn((t, OVER), 20.0 + REST);
        let (two, u) = j.cue().expect("the next one");
        assert!(two == j.song() && u != t);
        // It may take a while until that is known where songs are played.
        j.turn((t, OVER), 21.0 + REST);
        assert_eq!(j.cue(), Some((two, u)), "none is skipped");
        assert_eq!(j.share(), 0.0);
    }

    #[test]
    fn whoever_asks_for_a_song_does_not_wait() {
        let mut j = Jukebox::new(2);
        for ask in [Jukebox::next, Jukebox::back, Jukebox::go_on] {
            let (_, t) = j.cue().unwrap();
            j.turn((t, OVER), 5.0);
            assert_eq!(j.cue(), None);
            ask(&mut j);
            assert!(j.cue().is_some_and(|(s, u)| s == j.song() && u != t));
        }
        let on = j.cue();
        j.go_on();
        assert_eq!(j.cue(), on, "a song that plays does not start again");
    }
}
