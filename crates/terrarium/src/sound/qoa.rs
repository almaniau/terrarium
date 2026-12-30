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
            for (got, was) in [(x[0], 8_000.0 * at(i, 440.0)), (x[1], 4_000.0 * at(i, 220.0))] {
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
