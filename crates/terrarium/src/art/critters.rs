//! The small animals (W4), hand-placed pixel by pixel. All face right.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::book;
    use crate::art::canvas::{Canvas, Rgb, delta_e};
    use crate::art::kit::{CRITTERS, Critter, SEASONS, palette};
    use terrarium_core::time::Season;

    fn pixels(c: &Canvas) -> Vec<(i32, i32, Rgb)> {
        (0..c.w * c.h)
            .map(|i| (i % c.w, i / c.w))
            .filter(|&(x, y)| c.get(x, y).is_some_and(|p| p[3] > 0))
            .map(|(x, y)| (x, y, c.rgb(x, y)))
            .collect()
    }

    fn every() -> Vec<(Critter, u8, Pose, Season, CritterArt)> {
        let mut v = Vec::new();
        for c in CRITTERS {
            for look in 0..looks(c) {
                for &pose in poses(c) {
                    for s in SEASONS {
                        v.push((c, look, pose, s, art(c, look, pose, s)));
                    }
                }
            }
        }
        v
    }

    #[test]
    fn every_critter_is_drawn_smaller_than_a_villager() {
        for (c, look, pose, s, a) in every() {
            let name = format!("{c:?} {look} {pose:?} {s:?}");
            let n = pixels(&a.canvas).len();
            assert!(n >= 2, "{name} has {n} pixels");
            assert!(
                a.canvas.w <= book::WIDTH && a.canvas.h < book::HEIGHT,
                "{name}"
            );
            let (x, y) = a.foot;
            assert!(
                (0..a.canvas.w).contains(&x) && (0..=a.canvas.h).contains(&y),
                "{name}"
            );
            for (_, _, col) in pixels(&a.canvas) {
                assert_ne!(col, [0, 0, 0], "{name}: nothing is pure black");
            }
        }
    }

    #[test]
    fn a_critter_is_one_piece() {
        for (c, look, pose, s, a) in every() {
            let mut left: Vec<(i32, i32)> = pixels(&a.canvas).iter().map(|p| (p.0, p.1)).collect();
            let mut next = vec![left.remove(0)];
            while let Some((x, y)) = next.pop() {
                let near = |p: &(i32, i32)| (p.0 - x).abs() <= 1 && (p.1 - y).abs() <= 1;
                next.extend(left.iter().copied().filter(near));
                left.retain(|p| !near(p));
            }
            assert!(
                left.is_empty(),
                "{c:?} {look} {pose:?} {s:?}: loose at {left:?}"
            );
        }
    }

    #[test]
    fn every_pose_is_another_picture_on_the_same_foot() {
        for c in CRITTERS {
            let all = poses(c);
            assert!(all.len() >= 2, "{c:?} never moves");
            for (i, &p) in all.iter().enumerate() {
                for &q in &all[..i] {
                    let (a, b) = (art(c, 0, p, Season::Summer), art(c, 0, q, Season::Summer));
                    assert_ne!(pixels(&a.canvas), pixels(&b.canvas), "{c:?} {p:?} {q:?}");
                }
            }
        }
    }

    #[test]
    fn looks_are_told_apart_by_color() {
        for c in [Critter::Butterfly, Critter::Bird] {
            assert!(looks(c) >= 3, "{c:?}");
            for i in 0..looks(c) {
                for j in 0..i {
                    let (a, b) = (main_color(c, i), main_color(c, j));
                    assert!(delta_e(a, b) > 20.0, "{c:?} {i} and {j}");
                }
            }
        }
    }

    /// What lives on the grass can be seen on it.
    #[test]
    fn land_critters_stand_out_from_the_grass() {
        for c in [Critter::Butterfly, Critter::Bird] {
            for look in 0..looks(c) {
                for s in SEASONS {
                    let d = delta_e(main_color(c, look), palette(s).grass[1]);
                    assert!(d > 25.0, "{c:?} {look} in {s:?}: {d:.0}");
                }
            }
        }
    }

    #[test]
    fn birds_puff_up_in_winter() {
        let size = |s| pixels(&art(Critter::Bird, 0, Pose::Rest, s).canvas).len();
        assert!(size(Season::Winter) >= size(Season::Summer) + 8);
        assert_eq!(size(Season::Autumn), size(Season::Summer));
    }
}
