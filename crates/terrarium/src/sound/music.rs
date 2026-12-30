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
            let twice = SONGS[..i].iter().any(|o| o.name == s.name || o.file == s.file);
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
        assert!((1..20).any(|s| first(s) != first(0)), "in another order each time");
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
