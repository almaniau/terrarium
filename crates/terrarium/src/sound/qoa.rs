//! Reads songs: QOA (qoaformat.org), a fifth of the size of plain samples and
//! hardly any work, so that a song is read while it plays. `scripts/qoa.mjs`
//! packs them.

/// Samples that share a step, and the ears a song has.
const SLICE: usize = 20;
const EARS: usize = 2;
/// The song's head, a frame's, and what a frame knows of one ear.
const HEAD: usize = 8;
const FRAME_HEAD: usize = 8;
const EAR_HEAD: usize = 16;
const STEPS: [i32; 16] = [
    1, 7, 21, 45, 84, 138, 211, 304, 421, 562, 731, 928, 1157, 1419, 1715, 2048,
];
/// How far off the guess was, in quarters of a step.
const OFF: [i32; 8] = [3, -3, 10, -10, 18, -18, 28, -28];

/// Guesses the next sample of an ear from the last four.
#[derive(Clone, Copy, Default)]
struct Guess {
    last: [i32; 4],
    weigh: [i32; 4],
}

impl Guess {
    fn read(b: &[u8]) -> Self {
        let at = |i: usize| i32::from(i16::from_be_bytes([b[2 * i], b[2 * i + 1]]));
        Self {
            last: std::array::from_fn(at),
            weigh: std::array::from_fn(|i| at(4 + i)),
        }
    }

    /// The next sample, given how far off the guess is.
    fn next(&mut self, off: i32) -> i16 {
        let both = self.last.iter().zip(&self.weigh);
        let guess = both.fold(0i32, |sum, (a, b)| sum.wrapping_add(a.wrapping_mul(*b))) >> 13;
        let x = (guess + off).clamp(i16::MIN.into(), i16::MAX.into());
        let learn = off >> 4;
        for (w, last) in self.weigh.iter_mut().zip(self.last) {
            *w += if last < 0 { -learn } else { learn };
        }
        self.last.rotate_left(1);
        self.last[3] = x;
        x as i16
    }
}

pub struct Reader {
    file: &'static [u8],
    at: usize,
    pub rate: u32,
    /// Samples in all, for each ear.
    pub len: u32,
}

impl Reader {
    /// None if `file` is no song for two ears.
    pub fn new(file: &'static [u8]) -> Option<Self> {
        let word = |i: usize| Some(u32::from_be_bytes(file.get(i..i + 4)?.try_into().ok()?));
        let ok = file.starts_with(b"qoaf") && word(HEAD)? >> 24 == EARS as u32;
        ok.then_some(Self {
            file,
            at: HEAD,
            rate: word(HEAD)? & 0x00FF_FFFF,
            len: word(4)?,
        })
    }

    /// The next stretch of it into `out`. False when it is over.
    pub fn read(&mut self, out: &mut Vec<[i16; EARS]>) -> bool {
        out.clear();
        let Some(rest) = self.file.get(self.at..) else {
            return false;
        };
        if rest.len() < FRAME_HEAD + EARS * EAR_HEAD {
            return false;
        }
        let half = |i: usize| usize::from(u16::from_be_bytes([rest[i], rest[i + 1]]));
        let (n, size) = (half(4), half(6));
        let slices = rest.get(FRAME_HEAD + EARS * EAR_HEAD..size);
        let Some(slices) = slices.filter(|s| s.len() >= n.div_ceil(SLICE) * EARS * 8) else {
            return false;
        };
        self.at += size;
        let mut ears: [Guess; EARS] =
            std::array::from_fn(|c| Guess::read(&rest[FRAME_HEAD + c * EAR_HEAD..]));
        out.resize(n, [0; EARS]);
        for (i, slice) in slices.as_chunks::<8>().0.iter().enumerate() {
            let (c, from) = (i % EARS, i / EARS * SLICE);
            let mut bits = u64::from_be_bytes(*slice);
            let step = STEPS[(bits >> 60) as usize];
            bits <<= 4;
            for x in out.iter_mut().skip(from).take(SLICE) {
                let off = step * OFF[(bits >> 61) as usize];
                // To the nearest whole one, halves away from 0.
                let off = (off.abs() + 2) / 4 * off.signum();
                x[c] = ears[c].next(off);
                bits <<= 3;
            }
        }
        n > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    /// Two notes, packed by `scripts/qoa.mjs`: 6000 samples at 32 kHz.
    const TONE: &[u8] = include_bytes!("testdata/tone.qoa");

    #[test]
    fn what_was_packed_comes_out_again() {
        let mut r = Reader::new(TONE).expect("a song");
        assert_eq!((r.rate, r.len), (32_000, 6_000));
        let mut out = Vec::new();
        let mut part = Vec::new();
        while r.read(&mut part) {
            assert!(!part.is_empty());
            out.extend_from_slice(&part);
        }
        assert_eq!(out.len(), 6_000);
        let at = |i: usize, hz: f64| (TAU * hz * i as f64 / 32_000.0).sin();
        let (mut off, mut all) = (0.0, 0.0);
        for (i, x) in out.iter().enumerate() {
            for (got, was) in [
                (x[0], 8_000.0 * at(i, 440.0)),
                (x[1], 4_000.0 * at(i, 220.0)),
            ] {
                off += (f64::from(got) - was).powi(2);
                all += was.powi(2);
            }
        }
        assert!(off < all / 1e4, "off by {off} of {all}");
    }

    #[test]
    fn what_is_no_song_is_not_read() {
        assert!(Reader::new(b"").is_none());
        assert!(Reader::new(b"RIFF1234WAVE1234").is_none());
        // One that was cut off ends there.
        for cut in [9, 30, 100, TONE.len() - 1] {
            if let Some(mut r) = Reader::new(&TONE[..cut]) {
                let mut part = Vec::new();
                while r.read(&mut part) {}
            }
        }
    }
}
