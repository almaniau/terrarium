//! Hands sounds to the computer, from a thread of its own. With nothing to
//! hear it sleeps, and lets go of the speakers so the computer can too.

use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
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
    Volumes(f32, f32),
}

pub struct Speaker {
    tx: Option<Sender<Word>>,
    thread: Option<JoinHandle<()>>,
    volumes: (f32, f32),
}

impl Speaker {
    pub fn start(seed: u64) -> Self {
        let (tx, rx) = channel();
        let thread = std::thread::Builder::new()
            .name("sound".into())
            .spawn(move || run(&rx, Dice::new(seed)));
        Self {
            tx: Some(tx),
            thread: thread.ok(),
            volumes: (0.0, 0.0),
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

    /// How loud the world is, and how loud everything else: 0 is off, 1 is
    /// as it was made.
    pub fn volumes(&mut self, ambience: f32, effects: f32) {
        if self.volumes != (ambience, effects) {
            self.volumes = (ambience, effects);
            self.say(Word::Volumes(ambience, effects));
        }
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

fn run(rx: &Receiver<Word>, mut dice: Dice) {
    // Made before it is needed, so that no sound waits for it.
    Clip::Sea.samples();
    let mut mixer = Mixer::new(&mut dice);
    let mut out: Option<SoundOut> = None;
    let mut heard = Instant::now();
    let mut refused: Option<Instant> = None;
    let mut block = vec![0i16; 2 * BLOCK];
    let mut asked: Vec<(Shot, Instant)> = Vec::new();
    loop {
        let mut take = |word| match word {
            Word::Play(shot, at) => asked.push((shot, at)),
            Word::Volumes(ambience, effects) => mixer.volumes(ambience, effects),
        };
        // With the speakers closed there is nothing to do but wait.
        if out.is_none() {
            match rx.recv() {
                Ok(word) => take(word),
                Err(_) => return,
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
        if out.is_none() && !asked.is_empty() && refused.is_none_or(|r| r.elapsed() >= AGAIN) {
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
