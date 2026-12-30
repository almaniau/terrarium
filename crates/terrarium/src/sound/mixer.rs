//! Puts grains together into what goes to the speakers.

use std::f32::consts::{FRAC_PI_2, SQRT_2, TAU};

use super::clips;
use super::hand::{Grain, Take};
use super::music::Deck;
use super::{Dice, Group};

/// Samples a second, for each ear.
pub const OUT_RATE: u32 = 44_100;
const SECOND: f32 = OUT_RATE as f32;
/// How fast a sound is there once it starts (s).
const ATTACK: f32 = 0.002;
/// A pitch that slides moves on after this many samples.
const SLIDE: u32 = 32;
/// The share of a sound after which it fades.
const HOLD: f32 = 0.6;
/// Going from silence to the volume things were made at takes this long (s).
const FADE: f32 = 0.3;
/// A small room around it all: how long it rings (s), in how many echoes, and
/// how loud they are together.
const ROOM: f32 = 0.22;
const ECHOES: usize = 40;
const ROOM_LEVEL: f32 = 0.105;
/// How much of each new sample the walls give back.
const WALLS: f32 = 0.22;
/// Louder than this is pressed down, up to `TOP`.
const KNEE: f32 = 0.7;
const TOP: f32 = 0.95;

/// Lets through what is lower than `hz`.
struct Lowpass {
    b: f32,
    a: [f32; 2],
    x: [f32; 2],
    y: [f32; 2],
}

impl Lowpass {
    fn new(hz: f32, ring: f32) -> Self {
        let mut low = Self {
            b: 0.0,
            a: [0.0; 2],
            x: [0.0; 2],
            y: [0.0; 2],
        };
        low.tune(hz, ring);
        low
    }

    /// Without a ring, as flat as it gets up to `hz`.
    fn tune(&mut self, hz: f32, ring: f32) {
        let w = TAU * hz / SECOND;
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * 1.035 * ring);
        let a0 = 1.0 + alpha;
        self.b = (1.0 - cos) / 2.0 / a0;
        self.a = [-2.0 * cos / a0, (1.0 - alpha) / a0];
    }

    fn next(&mut self, x: f32) -> f32 {
        let sum = x + 2.0 * self.x[0] + self.x[1];
        let y = self.b * sum - self.a[0] * self.y[0] - self.a[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

/// A grain on its way out.
struct Voice {
    samples: &'static [f32],
    /// Where in the recording it starts, and how much of it goes by for each
    /// sample out.
    from: f32,
    step: f32,
    /// Samples out: still to wait, gone by, and in all.
    wait: u32,
    age: u32,
    lasts: u32,
    swell: Option<f32>,
    ears: [f32; 2],
    group: Group,
    low: Lowpass,
    hz: f32,
    ring: f32,
    bend: f32,
    /// What is too low so far, and how much of each new sample is.
    rumble: [f32; 2],
    floor: f32,
}

impl Voice {
    fn new(g: &Grain, group: Group, vol: f32, pan: f32, delay: f32) -> Self {
        let rate = clips::RATE as f32;
        let samples = g.clip.samples();
        let left = (samples.len() as f32 / rate - g.from).max(0.0);
        Self {
            samples,
            from: g.from * rate,
            step: g.rate * rate / SECOND,
            wait: ((delay.max(0.0) + g.at) * SECOND) as u32,
            age: 0,
            lasts: (g.len.min(left) / g.rate * SECOND) as u32,
            swell: g.swell,
            ears: ears(g.level * vol, pan),
            group,
            low: Lowpass::new(g.hz, g.ring),
            hz: g.hz,
            ring: g.ring,
            bend: g.bend,
            rumble: [0.0; 2],
            floor: 1.0 - (-TAU * g.floor / SECOND).exp(),
        }
    }

    fn done(&self) -> bool {
        self.age >= self.lasts
    }

    /// How open it is by now, 0 to 1.
    fn shape(&self) -> f32 {
        let (t, all) = (self.age as f32, self.lasts as f32);
        let (up, down) = match self.swell {
            Some(share) => (all * share, all * share),
            None => (ATTACK * SECOND, all * HOLD),
        };
        let open = (t / up).min((all - t) / (all - down)).min(1.0);
        // What swells has no corners.
        if self.swell.is_some() {
            open * open * (3.0 - 2.0 * open)
        } else {
            open
        }
    }

    fn next(&mut self) -> f32 {
        if self.wait > 0 {
            self.wait -= 1;
            return 0.0;
        }
        if self.age.is_multiple_of(SLIDE) {
            if self.swell.is_some() {
                // Louder air is brighter, too.
                self.low
                    .tune(self.hz * (0.6 + 0.4 * self.shape()), self.ring);
            } else if self.bend != 1.0 {
                let gone = self.age as f32 / self.lasts as f32;
                self.low.tune(self.hz * self.bend.powf(gone), self.ring);
            }
        }
        let at = self.from + self.age as f32 * self.step;
        let (i, part) = (at as usize, at.fract());
        let sample = |i: usize| self.samples.get(i).copied().unwrap_or(0.0);
        let x = sample(i) * (1.0 - part) + sample(i + 1) * part;
        let mut y = self.low.next(x);
        for low in &mut self.rumble {
            *low += self.floor * (y - *low);
            y -= *low;
        }
        y *= self.shape();
        self.age += 1;
        y
    }
}

/// A struck piece on its way out: made already, and in no room.
struct Dry {
    samples: Vec<f32>,
    wait: u32,
    at: usize,
    ears: [f32; 2],
    group: Group,
}

impl Dry {
    fn next(&mut self) -> f32 {
        if self.wait > 0 {
            self.wait -= 1;
            return 0.0;
        }
        let x = self.samples.get(self.at).copied().unwrap_or(0.0);
        self.at += 1;
        x
    }
}

/// How loud it is for each ear, from the left (-1) to the right (1).
fn ears(level: f32, pan: f32) -> [f32; 2] {
    let side = (pan.clamp(-1.0, 1.0) + 1.0) / 2.0 * FRAC_PI_2;
    [level * SQRT_2 * side.cos(), level * SQRT_2 * side.sin()]
}

/// The volume of a group, on its way to where it should be.
#[derive(Clone, Copy, Default)]
struct Volume {
    now: f32,
    to: f32,
}

impl Volume {
    fn next(&mut self) -> f32 {
        let step = 1.0 / (FADE * SECOND);
        self.now += (self.to - self.now).clamp(-step, step);
        self.now
    }

    fn off(self) -> bool {
        self.now == 0.0 && self.to == 0.0
    }
}

pub struct Mixer {
    voices: Vec<Voice>,
    dry: Vec<Dry>,
    /// By `Group`.
    volumes: [Volume; 2],
    /// Echoes for each ear: how long ago, and how loud.
    echoes: [Vec<(usize, f32)>; 2],
    /// What the walls heard, around and around.
    walls: Vec<f32>,
    at: usize,
    dull: f32,
    /// Samples the room still rings for.
    rings: usize,
    /// Music is not in the room, but over it.
    deck: Deck,
}

impl Mixer {
    pub fn new(dice: &mut Dice) -> Self {
        let size = (ROOM * SECOND) as usize;
        let mut ear = || {
            let mut all: Vec<(usize, f32)> = (0..ECHOES)
                .map(|_| {
                    let ago = 1 + dice.below(size - 1);
                    let sign = if dice.roll() < 0.5 { -1.0 } else { 1.0 };
                    (ago, sign * (-7.0 * ago as f32 / size as f32).exp())
                })
                .collect();
            let power: f32 = all.iter().map(|e| e.1 * e.1).sum();
            for e in &mut all {
                e.1 *= ROOM_LEVEL / power.sqrt();
            }
            all
        };
        Self {
            voices: Vec::new(),
            dry: Vec::new(),
            volumes: [Volume::default(); 2],
            echoes: [ear(), ear()],
            walls: vec![0.0; size],
            at: 0,
            dull: 0.0,
            rings: 0,
            deck: Deck::default(),
        }
    }

    pub fn play(&mut self, take: &Take, group: Group, vol: f32, pan: f32, delay: f32) {
        if self.hears(group) {
            let voice = |g: &Grain| Voice::new(g, group, vol, pan, delay);
            self.voices.extend(take.grains.iter().map(voice));
            let dry = take.hits.iter().map(|h| Dry {
                samples: h.sound(),
                wait: ((delay.max(0.0) + h.at) * SECOND) as u32,
                at: 0,
                ears: ears(vol, pan),
                group,
            });
            self.dry.extend(dry);
        }
    }

    /// Whether anybody would hear something of `group`.
    pub fn hears(&self, group: Group) -> bool {
        self.volumes[group as usize].to > 0.0
    }

    /// Put on a song. `ticket` is what `music` calls it.
    pub fn put(&mut self, song: usize, ticket: u32) {
        self.deck.put(song, ticket);
    }

    /// Which song is on, by its ticket, and how far it has come.
    pub fn music(&self) -> (u32, u32) {
        self.deck.state()
    }

    pub fn plays_music(&self) -> bool {
        self.deck.plays()
    }

    /// How loud the two groups and the music are: 0 is off, 1 is as they were
    /// made. It gets there without a click.
    pub fn volumes(&mut self, ambience: f32, effects: f32, music: f32) {
        self.deck.volume(music);
        let at_once = self.voices.is_empty() && self.dry.is_empty() && self.rings == 0;
        for (v, to) in self.volumes.iter_mut().zip([ambience, effects]) {
            v.to = to;
            if at_once {
                v.now = to;
            }
        }
    }

    /// Drop every sound. A song waits where it is.
    pub fn hush(&mut self) {
        self.voices.clear();
        self.dry.clear();
        self.walls.fill(0.0);
        (self.dull, self.rings) = (0.0, 0);
    }

    /// Nothing left to hear.
    pub fn silent(&self) -> bool {
        self.voices.is_empty() && self.dry.is_empty() && self.rings == 0 && !self.deck.plays()
    }

    /// The next stretch, left and right by turns.
    pub fn fill(&mut self, out: &mut [i16]) {
        for ears in out.as_chunks_mut::<2>().0 {
            let volumes = [self.volumes[0].next(), self.volumes[1].next()];
            let mut sum = [0.0f32; 2];
            for v in &mut self.voices {
                let x = v.next() * volumes[v.group as usize];
                sum[0] += x * v.ears[0];
                sum[1] += x * v.ears[1];
            }
            self.echo(&mut sum);
            for d in &mut self.dry {
                let x = d.next() * volumes[d.group as usize];
                sum[0] += x * d.ears[0];
                sum[1] += x * d.ears[1];
            }
            let music = self.deck.next();
            sum[0] += music[0];
            sum[1] += music[1];
            *ears = sum.map(|x| (press(x) * 32_767.0) as i16);
        }
        let volumes = self.volumes;
        self.voices
            .retain(|v| !v.done() && !volumes[v.group as usize].off());
        self.dry
            .retain(|d| d.at < d.samples.len() && !volumes[d.group as usize].off());
    }

    fn echo(&mut self, sum: &mut [f32; 2]) {
        if !self.voices.is_empty() {
            self.rings = self.walls.len();
        } else if self.rings == 0 {
            return;
        } else {
            self.rings -= 1;
            if self.rings == 0 {
                self.walls.fill(0.0);
                self.dull = 0.0;
                return;
            }
        }
        let size = self.walls.len();
        self.dull += WALLS * ((sum[0] + sum[1]) / 2.0 - self.dull);
        self.walls[self.at] = self.dull;
        for (ear, echoes) in sum.iter_mut().zip(&self.echoes) {
            let heard = |&(ago, level): &(usize, f32)| {
                let i = self.at + size - ago;
                self.walls[if i >= size { i - size } else { i }] * level
            };
            *ear += echoes.iter().map(heard).sum::<f32>();
        }
        self.at = (self.at + 1) % size;
    }
}

/// Keeps a crowd of sounds from breaking up.
fn press(x: f32) -> f32 {
    let over = x.abs() - KNEE;
    if over <= 0.0 {
        return x;
    }
    let room = TOP - KNEE;
    (KNEE + room * (over / room).tanh()).copysign(x)
}

#[cfg(test)]
mod tests {
    use super::super::hand::{ALL, take};
    use super::super::{Shot, Sound};
    use super::*;

    fn mixer() -> Mixer {
        let mut m = Mixer::new(&mut Dice::new(1));
        m.volumes(1.0, 1.0, 0.0);
        let mut out = vec![0; 2 * OUT_RATE as usize];
        m.fill(&mut out);
        m
    }

    fn hear(m: &mut Mixer, secs: f32) -> Vec<i16> {
        let mut out = vec![0; 2 * (secs * OUT_RATE as f32) as usize];
        for part in out.chunks_mut(1024) {
            m.fill(part);
        }
        out
    }

    fn play(m: &mut Mixer, s: Shot, dice: &mut Dice) {
        m.play(&take(s.sound, dice), s.sound.group(), s.vol, s.pan, s.delay);
    }

    fn shot(sound: Sound) -> Shot {
        Shot {
            sound,
            vol: 1.0,
            pan: 0.0,
            delay: 0.0,
        }
    }

    fn top(x: &[i16]) -> i32 {
        x.iter().map(|&v| i32::from(v).abs()).max().unwrap_or(0)
    }

    #[test]
    fn every_sound_is_heard_and_ends() {
        let mut dice = Dice::new(5);
        for s in ALL {
            let mut m = mixer();
            assert!(m.silent());
            play(&mut m, shot(s), &mut dice);
            assert!(!m.silent(), "{s:?}");
            // A breeze takes its time.
            let x = hear(&mut m, 12.0);
            assert!((60..30_000).contains(&top(&x)), "{s:?}: {}", top(&x));
            assert!(m.silent(), "{s:?} never ends");
            assert_eq!(top(&hear(&mut m, 0.1)), 0, "{s:?}");
        }
    }

    #[test]
    fn music_plays_under_the_sounds_and_no_louder_than_the_town() {
        let mut m = mixer();
        m.put(0, 1);
        assert!(m.silent(), "it was not asked for yet");
        m.volumes(1.0, 1.0, 1.0);
        assert!(!m.silent());
        hear(&mut m, 5.0);
        let x = hear(&mut m, 20.0);
        let mean: f64 = x.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>() / x.len() as f64;
        let db = 10.0 * (mean / 32_768f64.powi(2)).log10();
        assert!((-52.0..-38.0).contains(&db), "{db} dB");
        assert!(m.music().1 > 0);
        m.hush();
        assert!(!m.silent(), "only the sounds are dropped");
        m.volumes(0.0, 0.0, 0.0);
        hear(&mut m, 1.0);
        assert!(m.silent() && top(&hear(&mut m, 0.1)) == 0);
    }

    #[test]
    fn a_crowd_of_sounds_never_breaks_up() {
        let (mut m, mut dice) = (mixer(), Dice::new(9));
        for s in ALL.iter().cycle().take(140) {
            play(&mut m, shot(*s), &mut dice);
        }
        let x = hear(&mut m, 3.0);
        assert!(top(&x) < 32_000, "{}", top(&x));
    }

    #[test]
    fn a_sound_waits_its_time_and_comes_from_its_side() {
        let (mut m, mut dice) = (mixer(), Dice::new(2));
        let left = Shot {
            pan: -0.8,
            delay: 0.5,
            ..shot(Sound::Chop)
        };
        play(&mut m, left, &mut dice);
        assert_eq!(top(&hear(&mut m, 0.45)), 0);
        let x = hear(&mut m, 1.0);
        let ear = |i: usize| x.iter().skip(i).step_by(2).map(|&v| f64::from(v).powi(2));
        let (l, r): (f64, f64) = (ear(0).sum(), ear(1).sum());
        assert!(l > 3.0 * r && r > 0.0, "{l} {r}");
    }

    #[test]
    fn turned_down_it_fades_and_then_nothing_is_kept() {
        let (mut m, mut dice) = (mixer(), Dice::new(4));
        play(&mut m, shot(Sound::Wind), &mut dice);
        hear(&mut m, 0.8);
        m.volumes(0.0, 0.0, 0.0);
        // The volume goes first, and then the room falls quiet.
        let x = hear(&mut m, 0.7);
        let steps = x.as_chunks::<2>().0.iter().map(|p| i32::from(p[0]));
        let jump = steps.clone().zip(steps.skip(1)).map(|(a, b)| (a - b).abs());
        assert!(jump.max().unwrap() < 3_000, "a click");
        assert_eq!(top(&x[x.len() - 200..]), 0);
        assert!(m.silent());
        play(&mut m, shot(Sound::Chop), &mut dice);
        assert!(m.silent(), "nothing starts while it is off");
    }

    #[test]
    fn the_first_sound_after_a_quiet_time_is_whole() {
        let mut m = Mixer::new(&mut Dice::new(1));
        m.volumes(1.0, 1.0, 0.0);
        let grains = take(Sound::Chop, &mut Dice::new(8));
        m.play(&grains, Group::Effects, 1.0, 0.0, 0.0);
        let first = top(&hear(&mut m, 1.0));
        m.play(&grains, Group::Effects, 1.0, 0.0, 0.0);
        let second = top(&hear(&mut m, 1.0));
        assert!((first - second).abs() < second / 10, "{first} {second}");
        m.play(&grains, Group::Effects, 1.0, 0.0, 0.0);
        m.hush();
        assert!(m.silent() && top(&hear(&mut m, 0.2)) == 0);
    }

    #[test]
    fn each_group_has_its_own_volume() {
        let (mut m, mut dice) = (mixer(), Dice::new(4));
        m.volumes(0.0, 1.0, 0.0);
        hear(&mut m, 1.0);
        play(&mut m, shot(Sound::Wave), &mut dice);
        assert!(m.silent());
        play(&mut m, shot(Sound::Place), &mut dice);
        assert!(top(&hear(&mut m, 0.5)) > 60);
    }

    /// Eight takes of `s`, for one ear, from where each is first heard.
    fn takes(s: Sound) -> Vec<Vec<f32>> {
        let (mut m, mut dice) = (mixer(), Dice::new(21));
        let mut one = || {
            play(&mut m, shot(s), &mut dice);
            let long = if s.group() == Group::Ambience {
                9.5
            } else {
                4.0
            };
            let x = hear(&mut m, long);
            let x: Vec<f32> = x.iter().step_by(2).map(|&v| f32::from(v)).collect();
            let faint = 0.05 * most(&x);
            let from = x.iter().position(|v| v.abs() > faint).unwrap();
            x[from..].to_vec()
        };
        (0..8).map(|_| one()).collect()
    }

    fn most(x: &[f32]) -> f32 {
        x.iter().fold(0.0, |a, v| a.max(v.abs()))
    }

    fn ms(n: f32) -> usize {
        (n * SECOND / 1000.0) as usize
    }

    /// How much of `x` is at `hz`.
    fn at(x: &[f32], hz: f32) -> f32 {
        let wave = |(i, v): (usize, &f32)| {
            let fade = 0.5 - 0.5 * (TAU * i as f32 / x.len() as f32).cos();
            let (s, c) = (TAU * hz * i as f32 / SECOND).sin_cos();
            (v * fade * s, v * fade * c)
        };
        let sum = |a: (f32, f32), b: (f32, f32)| (a.0 + b.0, a.1 + b.1);
        let (s, c) = x.iter().enumerate().map(wave).fold((0.0, 0.0), sum);
        s * s + c * c
    }

    /// The share of `x` that is higher than `hz`.
    fn above(x: &[f32], hz: f32) -> f32 {
        let all = |from: f32| -> f32 {
            let steps = (0..).map(|i| from + 50.0 * i as f32);
            steps.take_while(|&f| f < 10_000.0).map(|f| at(x, f)).sum()
        };
        all(hz) / all(100.0)
    }

    fn middle(mut all: Vec<f32>) -> f32 {
        all.sort_by(f32::total_cmp);
        all[all.len() / 2]
    }

    #[test]
    fn what_the_player_does_answers_at_once() {
        use Sound::*;
        for s in [Place, Mark, Coins, Cart, Chop, Hammer] {
            let rise = |x: &Vec<f32>| {
                let hit = &x[..ms(50.0)];
                let there = hit.iter().position(|v| v.abs() > 0.9 * most(hit));
                there.unwrap() as f32 * 1000.0 / SECOND
            };
            let rise = middle(takes(s).iter().map(rise).collect());
            assert!(rise < 6.0, "{s:?} takes {rise} ms");
        }
    }

    #[test]
    fn a_hit_has_an_edge_and_no_squeak() {
        use Sound::*;
        for s in [Place, Mark, Coins, Cart, Chop, Hammer, Dig] {
            let all = takes(s);
            let edge = |x: &Vec<f32>| above(&x[..ms(10.0)], 2_000.0);
            let edge = middle(all.iter().map(edge).collect());
            assert!(edge > 0.01, "{s:?} is dull: {edge}");
            let after = |x: &Vec<f32>| above(&x[ms(25.0)..ms(60.0)], 3_000.0);
            let after = middle(all.iter().map(after).collect());
            assert!(after < 0.04, "{s:?} squeaks: {after}");
        }
    }

    #[test]
    fn what_means_something_sounds_the_same_each_time() {
        for s in [Sound::Place, Sound::Mark, Sound::Coins, Sound::Cart] {
            let pitch = |x: &Vec<f32>| {
                let all = (0..220).map(|i| 200.0 + 5.0 * i as f32);
                let hit = &x[..ms(60.0)];
                all.max_by(|&a, &b| at(hit, a).total_cmp(&at(hit, b)))
                    .unwrap()
            };
            let all: Vec<f32> = takes(s).iter().map(pitch).collect();
            let (low, high) = (
                most(&all.iter().map(|p| 1.0 / p).collect::<Vec<_>>()),
                most(&all),
            );
            assert!(high * low < 1.05, "{s:?}: {all:?}");
        }
    }

    #[test]
    fn what_the_player_does_leaves_no_echo() {
        let (mut m, mut dice) = (mixer(), Dice::new(3));
        for s in [Sound::Hammer, Sound::Mark, Sound::Place] {
            play(&mut m, shot(s), &mut dice);
            hear(&mut m, 0.36);
            assert!(m.silent(), "{s:?} rings on");
        }
    }

    /// The share of `x` that is lower than `hz`.
    fn below(x: &[f32], hz: f32) -> f32 {
        let mut low = [Lowpass::new(hz, 0.7), Lowpass::new(hz, 0.7)];
        let pass = |v: &f32| low.iter_mut().fold(*v, |v, l| l.next(v)).powi(2);
        x.iter().map(pass).sum::<f32>() / x.iter().map(|v| v * v).sum::<f32>()
    }

    #[test]
    fn no_weather_rumbles_or_hisses() {
        for s in [Sound::Wind, Sound::Wave, Sound::Drizzle, Sound::Drops] {
            let share = |hz| middle(takes(s).iter().map(|x| below(x, hz)).collect());
            let (low, high) = (share(130.0), 1.0 - share(1_300.0));
            assert!(low < 0.25, "{s:?}: {low} of it is a rumble");
            assert!(high < 0.12, "{s:?}: {high} of it is a hiss");
        }
    }

    #[test]
    fn no_drop_or_bird_stands_out_from_the_weather() {
        let loud = |s: Sound| middle(takes(s).iter().map(|x| most(x)).collect());
        let (rain, wind) = (loud(Sound::Drizzle), loud(Sound::Wind));
        let (drop, bird) = (loud(Sound::Drops), loud(Sound::Bird));
        assert!(drop < 2.5 * rain, "a drop {drop} over {rain}");
        assert!(bird < 3.0 * wind, "a bird {bird} over {wind}");
    }

    /// How much the loudness of `x` jumps about, next to its slow rise and
    /// fall: thunder rolls in lumps, a breeze does not.
    fn lumps(x: &[f32]) -> f32 {
        let loud: Vec<f32> = x
            .chunks_exact(ms(60.0))
            .map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt())
            .collect();
        let top = most(&loud);
        let off = loud.windows(9).filter(|w| w[4] > 0.25 * top).map(|w| {
            let slow = w.iter().sum::<f32>() / 9.0;
            ((w[4] - slow) / slow).powi(2)
        });
        let off: Vec<f32> = off.collect();
        (off.iter().sum::<f32>() / off.len().max(1) as f32).sqrt()
    }

    #[test]
    fn wind_and_sea_are_smooth_and_take_their_time() {
        // Small waves break, one after the other; air does not.
        let all = [
            (Sound::Wind, 0.1),
            (Sound::Wave, 0.25),
            (Sound::Drizzle, 0.1),
        ];
        for (s, even) in all {
            let all = takes(s);
            let rough = middle(all.iter().map(|x| lumps(x)).collect());
            assert!(rough < even, "{s:?}: {rough}");
            for x in &all {
                let half = most(x) / 2.0;
                let up = x.iter().position(|v| v.abs() > half).unwrap() as f32 / SECOND;
                assert!(up > 0.4, "{s:?} is there after {up} s");
            }
        }
    }

    /// Rain goes on for hours: it has to cost next to nothing.
    #[test]
    fn a_minute_of_rain_is_quickly_mixed() {
        use super::super::scene::{Around, Scene};
        let rain = Around {
            rain: 1.0,
            storm: true,
            ..Around::default()
        };
        let (mut m, mut scene, mut dice) = (mixer(), Scene::default(), Dice::new(4));
        hear(&mut m, 0.1);
        let since = std::time::Instant::now();
        for i in 0..60 * 30 {
            for s in scene.play(&rain, f64::from(i) / 30.0, &mut dice) {
                play(&mut m, s, &mut dice);
            }
            hear(&mut m, 1.0 / 30.0);
        }
        let took = since.elapsed().as_secs_f32();
        println!("{took} s for a minute");
        // Far more than it takes, for computers that are slow or busy.
        assert!(cfg!(debug_assertions) || took < 6.0, "{took} s");
    }

    /// Writes what the game would play, to listen to: every sound eight
    /// times, and a minute of each scene. `TERRARIUM_SOUND` is the folder.
    #[test]
    #[ignore = "writes files to listen to"]
    fn write_samples() {
        use super::super::scene::{Around, Craft, Scene, Worker};
        let dir = std::path::PathBuf::from(std::env::var("TERRARIUM_SOUND").unwrap());
        let write = |name: &str, x: &[i16]| {
            let bytes = (2 * x.len()) as u32;
            let mut f = b"RIFF".to_vec();
            f.extend((36 + bytes).to_le_bytes());
            f.extend(b"WAVEfmt ");
            f.extend(
                [16u32, 0x0002_0001, OUT_RATE, OUT_RATE * 4, 0x0010_0004]
                    .map(u32::to_le_bytes)
                    .concat(),
            );
            f.extend(b"data");
            f.extend(bytes.to_le_bytes());
            f.extend(x.iter().flat_map(|v| v.to_le_bytes()));
            std::fs::write(dir.join(format!("{name}.wav")), f).unwrap();
        };
        let mut dice = Dice::new(21);
        for s in ALL {
            let mut m = mixer();
            let mut x = Vec::new();
            for _ in 0..8 {
                play(&mut m, shot(s), &mut dice);
                x.extend(hear(&mut m, 4.0));
            }
            write(&format!("{s:?}"), &x);
        }
        let workers = [Craft::Chop, Craft::Dig, Craft::Hammer];
        let workers = workers.into_iter().zip(1..).map(|(craft, id)| Worker {
            id,
            craft,
            pan: id as f32 * 0.4 - 0.8,
            near: 0.8,
        });
        let quiet = Around::default();
        let scenes = [
            (
                "wind in the trees",
                Around {
                    wind: 1.0,
                    ..quiet.clone()
                },
            ),
            (
                "day in the meadow",
                Around {
                    wind: 1.0,
                    birds: 0.8,
                    ..quiet.clone()
                },
            ),
            (
                "day by the coast",
                Around {
                    waves: 1.0,
                    birds: 0.6,
                    ..quiet.clone()
                },
            ),
            (
                "town at work",
                Around {
                    wind: 0.6,
                    fire: 0.5,
                    birds: 0.6,
                    workers: workers.collect(),
                    ..quiet.clone()
                },
            ),
            (
                "summer night by the fire",
                Around {
                    wind: 0.6,
                    fire: 1.0,
                    ..quiet.clone()
                },
            ),
            (
                "shower",
                Around {
                    rain: 0.9,
                    ..quiet.clone()
                },
            ),
            (
                "stormy night",
                Around {
                    rain: 0.9,
                    storm: true,
                    ..quiet
                },
            ),
        ];
        for (name, around) in scenes {
            let (mut m, mut scene, mut x) = (mixer(), Scene::default(), Vec::new());
            for i in 0..60 * 30 {
                for s in scene.play(&around, f64::from(i) / 30.0, &mut dice) {
                    play(&mut m, s, &mut dice);
                }
                x.extend(hear(&mut m, 1.0 / 30.0));
            }
            write(name, &x);
        }
    }
}
