//! Which way each villager faces: along their walk, toward their job, toward
//! whoever they are talking to, and at the viewer when idle. Drawing only:
//! nothing here is saved or touches the sim.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::book::View;
    use terrarium_core::ai::{Action, Leg, Stage};
    use terrarium_core::villager::{STEP, Villager};
    use terrarium_core::{SimConfig, SimState};

    const FPS: f64 = 60.0;
    /// Frames per sim tick at 60 fps and 10 ticks a second.
    const PER_TICK: usize = 6;

    fn one() -> (Villager, u32) {
        let cfg = SimConfig::embedded().unwrap();
        let sim = SimState::new(42, &cfg).unwrap();
        let w = sim.world.width();
        let mut v = sim.villagers[0].clone();
        v.tile = 20 * w + 20;
        v.next = None;
        v.progress = 0;
        v.path.clear();
        v.sleeping = false;
        v.task.action = Action::Wander;
        v.task.stage = Stage::Walk(Leg::Target);
        v.task.target = None;
        v.task.partner = None;
        (v, w)
    }

    fn step_to(tile: u32, d: (i32, i32), w: u32) -> u32 {
        let x = (tile % w) as i32 + d.0;
        let y = (tile / w) as i32 + d.1;
        y as u32 * w + x as u32
    }

    /// Walks `v` along `dirs`, a tile each 4 ticks, and returns the facing
    /// drawn on every frame.
    fn walk(v: &mut Villager, w: u32, dirs: &[(i32, i32)], f: &mut Facings) -> Vec<Facing> {
        let mut at = v.tile;
        let mut tiles = Vec::new();
        for &d in dirs {
            at = step_to(at, d, w);
            tiles.push(at);
        }
        tiles.reverse();
        v.path = tiles;
        let mut seen = Vec::new();
        let mut frame = 0usize;
        while v.next.is_some() || !v.path.is_empty() {
            if v.next.is_none() {
                v.next = v.path.pop();
            }
            for _ in 0..PER_TICK {
                let t = frame as f64 / FPS;
                seen.push(f.face(v.id, want(v, w, None), t));
                frame += 1;
            }
            v.progress += STEP / 4;
            if v.progress >= STEP {
                v.tile = v.next.take().unwrap();
                v.progress = 0;
            }
        }
        seen
    }

    fn changes(seen: &[Facing]) -> usize {
        seen.windows(2).filter(|p| p[0] != p[1]).count()
    }

    #[test]
    fn walking_faces_the_way_they_go() {
        for (d, expect) in [
            ((1, 0), Facing::Right),
            ((-1, 0), Facing::Left),
            ((0, -1), Facing::Back),
            ((0, 1), Facing::Front),
        ] {
            let (mut v, w) = one();
            let mut f = Facings::default();
            let seen = walk(&mut v, w, &[d; 6], &mut f);
            assert_eq!(seen[seen.len() / 2], expect, "walking {d:?}");
            assert_eq!(*seen.last().unwrap(), expect, "walking {d:?}");
        }
    }

    #[test]
    fn a_diagonal_walk_never_flickers() {
        let diagonal = [(1, 1); 25];
        let stairs: Vec<(i32, i32)> = (0..25).flat_map(|_| [(1, 0), (0, 1)]).collect();
        let other_way: Vec<(i32, i32)> = (0..25).flat_map(|_| [(0, -1), (-1, 0)]).collect();
        for dirs in [&diagonal[..], &stairs[..], &other_way[..]] {
            let (mut v, w) = one();
            let mut f = Facings::default();
            let seen = walk(&mut v, w, dirs, &mut f);
            assert!(seen.len() >= 600, "{} frames", seen.len());
            let body = &seen[..600];
            assert!(
                changes(body) <= 1,
                "{} turns over 600 frames of {:?}...",
                changes(body),
                &dirs[..4]
            );
        }
    }

    #[test]
    fn a_real_turn_is_taken_soon() {
        let (mut v, w) = one();
        let mut f = Facings::default();
        let mut dirs = vec![(1, 0); 8];
        dirs.extend([(0, 1); 8]);
        let seen = walk(&mut v, w, &dirs, &mut f);
        let first = seen
            .iter()
            .position(|&x| x == Facing::Front)
            .expect("turned");
        // The corner tile starts 8 tiles in; the turn may come up to a tile
        // early or a little late, never a whole second late.
        let corner = 8 * 4 * PER_TICK;
        assert!(
            first + 4 * PER_TICK >= corner && first <= corner + 60,
            "turned at frame {first}, corner at {corner}"
        );
        assert_eq!(changes(&seen), 1, "one turn, no wobble");
    }

    #[test]
    fn working_faces_the_job() {
        for (d, expect) in [
            ((1, 0), Facing::Right),
            ((-1, 0), Facing::Left),
            ((0, -1), Facing::Back),
            ((0, 1), Facing::Front),
            ((0, 0), Facing::Front),
        ] {
            let (mut v, w) = one();
            v.task.action = Action::Forage;
            v.task.stage = Stage::Work;
            v.task.target = Some(step_to(v.tile, d, w));
            let mut f = Facings::default();
            let mut last = Facing::Front;
            for i in 0..60 {
                last = f.face(v.id, want(&v, w, None), i as f64 / FPS);
            }
            assert_eq!(last, expect, "job at {d:?}");
        }
    }

    #[test]
    fn talkers_face_each_other() {
        let (mut a, w) = one();
        let mut b = a.clone();
        b.id = a.id + 1;
        b.tile = step_to(a.tile, (2, 0), w);
        for v in [&mut a, &mut b] {
            v.task.action = Action::Socialize;
            v.task.stage = Stage::Work;
        }
        a.task.partner = Some(b.id);
        b.task.partner = Some(a.id);
        let mut f = Facings::default();
        let (mut fa, mut fb) = (Facing::Front, Facing::Front);
        for i in 0..60 {
            let t = i as f64 / FPS;
            fa = f.face(a.id, want(&a, w, Some((b.id, b.fp(w)))), t);
            fb = f.face(b.id, want(&b, w, Some((a.id, a.fp(w)))), t);
        }
        assert_eq!((fa, fb), (Facing::Right, Facing::Left));
        // On one spot they still turn to each other.
        b.tile = a.tile;
        let mut f = Facings::default();
        for i in 0..60 {
            let t = i as f64 / FPS;
            fa = f.face(a.id, want(&a, w, Some((b.id, b.fp(w)))), t);
            fb = f.face(b.id, want(&b, w, Some((a.id, a.fp(w)))), t);
        }
        assert_ne!(fa, fb);
        assert!(fa.view() == View::Side && fb.view() == View::Side);
    }

    #[test]
    fn idle_and_asleep_face_the_viewer() {
        let (mut v, w) = one();
        let mut f = Facings::default();
        walk(&mut v, w, &[(1, 0); 4], &mut f);
        v.task.stage = Stage::Idle;
        let mut last = Facing::Right;
        for i in 0..60 {
            last = f.face(v.id, want(&v, w, None), 100.0 + i as f64 / FPS);
        }
        assert_eq!(last, Facing::Front, "idle");
        let (mut v, w) = one();
        let mut f = Facings::default();
        walk(&mut v, w, &[(-1, 0); 4], &mut f);
        v.task.action = Action::Sleep;
        v.task.stage = Stage::Work;
        v.sleeping = true;
        for i in 0..60 {
            last = f.face(v.id, want(&v, w, None), 100.0 + i as f64 / FPS);
        }
        assert_eq!(last, Facing::Front, "asleep");
    }

    #[test]
    fn waiting_for_a_path_keeps_the_last_facing() {
        let (mut v, w) = one();
        let mut f = Facings::default();
        walk(&mut v, w, &[(-1, 0); 4], &mut f);
        v.task.stage = Stage::AwaitPath(Leg::Target);
        let mut last = Facing::Front;
        for i in 0..60 {
            last = f.face(v.id, want(&v, w, None), 100.0 + i as f64 / FPS);
        }
        assert_eq!(last, Facing::Left);
    }

    #[test]
    fn each_facing_has_its_view_and_only_left_is_mirrored() {
        assert_eq!(Facing::Front.view(), View::Front);
        assert_eq!(Facing::Back.view(), View::Back);
        assert_eq!(Facing::Left.view(), View::Side);
        assert_eq!(Facing::Right.view(), View::Side);
        let mirrored: Vec<Facing> = [Facing::Front, Facing::Back, Facing::Left, Facing::Right]
            .into_iter()
            .filter(|f| f.mirrored())
            .collect();
        assert_eq!(mirrored, [Facing::Left]);
    }

    #[test]
    fn a_villager_who_left_is_forgotten() {
        let (v, w) = one();
        let mut f = Facings::default();
        for id in 0..200 {
            f.face(id, want(&v, w, None), 0.0);
        }
        f.keep_only(&[3, 7]);
        assert_eq!(f.len(), 2);
    }
}
