//! Hands sounds to the computer, from a thread of its own. With nothing to
//! hear it sleeps, and lets go of the speakers so the computer can too.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::clips::Clip;
use super::mixer::{Mixer, OUT_RATE};
use super::{Dice, Shot, hand};
use crate::platform::SoundOut;

/// Samples handed over at once, for each ear.
const BLOCK: usize = 512;
/// The speakers are kept this long after the last sound.
const KEEP: Duration = Duration::from_secs(2);
/// How long to leave speakers alone that would not open.
const AGAIN: Duration = Duration::from_secs(5);

enum Word {
    /// And when it was asked for.
    Play(Shot, Instant),
    Volumes(f32, f32, f32),
    /// Which song, and its ticket.
    Song(usize, u32),
}

pub struct Speaker {
    tx: Option<Sender<Word>>,
    thread: Option<JoinHandle<()>>,
    volumes: (f32, f32, f32),
    ticket: u32,
    /// The ticket of the song that is on, and how far it has come.
    music: Arc<AtomicU64>,
}

impl Speaker {
    pub fn start(seed: u64) -> Self {
        let (tx, rx) = channel();
        let music = Arc::new(AtomicU64::new(0));
        let tell = music.clone();
        let thread = std::thread::Builder::new()
            .name("sound".into())
            .spawn(move || run(&rx, Dice::new(seed), &tell));
        Self {
            tx: Some(tx),
            thread: thread.ok(),
            volumes: (0.0, 0.0, 0.0),
            ticket: 0,
            music,
        }
    }

    fn say(&self, word: Word) {
        if let Some(tx) = &self.tx {
            // Without its thread there is just no sound.
            let _ = tx.send(word);
        }
    }

    pub fn play(&self, shot: Shot) {
        self.say(Word::Play(shot, Instant::now()));
    }

    /// How loud the world is, how loud everything else, and the music: 0 is
    /// off, 1 is as it was made.
    pub fn volumes(&mut self, ambience: f32, effects: f32, music: f32) {
        if self.volumes != (ambience, effects, music) {
            self.volumes = (ambience, effects, music);
            self.say(Word::Volumes(ambience, effects, music));
        }
    }

    /// Put on a song, unless this ticket was used for it before.
    pub fn song(&mut self, song: usize, ticket: u32) {
        if self.ticket != ticket {
            self.ticket = ticket;
            self.say(Word::Song(song, ticket));
        }
    }

    /// The ticket of the song that is on, and how far it has come.
    pub fn music(&self) -> (u32, u32) {
        let both = self.music.load(Ordering::Relaxed);
        ((both >> 32) as u32, both as u32)
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn run(rx: &Receiver<Word>, mut dice: Dice, tell: &AtomicU64) {
    // Made before it is needed, so that no sound waits for it.
    Clip::Sea.samples();
    let mut mixer = Mixer::new(&mut dice);
    let mut out: Option<SoundOut> = None;
    let mut heard = Instant::now();
    let mut refused: Option<Instant> = None;
    let mut block = vec![0i16; 2 * BLOCK];
    let mut asked: Vec<(Shot, Instant)> = Vec::new();
    loop {
        let unheard = mixer.plays_music();
        let mut take = |word| match word {
            Word::Play(shot, at) => asked.push((shot, at)),
            Word::Volumes(ambience, effects, music) => mixer.volumes(ambience, effects, music),
            Word::Song(song, ticket) => mixer.put(song, ticket),
        };
        // With the speakers closed there is nothing to do but wait, if there is
        // music for them just until they can be tried again.
        if out.is_none() {
            let long = if unheard { AGAIN } else { Duration::MAX };
            match rx.recv_timeout(long) {
                Ok(word) => take(word),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        loop {
            match rx.try_recv() {
                Ok(word) => take(word),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        asked.retain(|(s, _)| mixer.hears(s.sound.group()));
        // They take a moment to open, which counts too.
        let wanted = !asked.is_empty() || mixer.plays_music();
        if out.is_none() && wanted && refused.is_none_or(|r| r.elapsed() >= AGAIN) {
            out = SoundOut::open(OUT_RATE, BLOCK);
            refused = out.is_none().then(Instant::now);
            heard = Instant::now();
        }
        let Some(speakers) = &mut out else {
            // Nobody hears it, now or later.
            asked.clear();
            mixer.hush();
            continue;
        };
        let ahead = speakers.ahead() as f32 / OUT_RATE as f32;
        for (s, at) in asked.drain(..) {
            let take = hand::take(s.sound, &mut dice);
            let delay = wait(s.delay, at.elapsed().as_secs_f32(), ahead);
            mixer.play(&take, s.sound.group(), s.vol, s.pan, delay);
        }
        if !mixer.silent() {
            heard = Instant::now();
        }
        mixer.fill(&mut block);
        let (ticket, share) = mixer.music();
        tell.store(
            u64::from(ticket) << 32 | u64::from(share),
            Ordering::Relaxed,
        );
        let lost = !speakers.write(&block);
        if lost {
            // Unplugged, most likely.
            refused = Some(Instant::now());
        }
        if lost || heard.elapsed() >= KEEP {
            out = None;
        }
    }
}

/// How long a sound still has to wait in the mixer: it is due `delay` after it
/// was asked for, some time has gone by, and what is `ahead` of it on the way
/// to the speakers takes its time.
fn wait(delay: f32, gone: f32, ahead: f32) -> f32 {
    (delay - gone - ahead).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_is_heard_when_it_is_due_however_much_is_ahead_of_it() {
        for (gone, ahead) in [(0.0, 0.0), (0.01, 0.05), (0.03, 0.09)] {
            let heard = gone + ahead + wait(0.2, gone, ahead);
            assert!((heard - 0.2).abs() < 1e-6, "{heard}");
        }
        assert_eq!(wait(0.0, 0.01, 0.05), 0.0, "at once is as soon as it can");
    }
}
