//! Which way each villager faces: along their walk, toward their job, toward
//! whoever they are talking to, and at the viewer when idle. Drawing only:
//! nothing here is saved or touches the sim.

use std::collections::HashMap;

use terrarium_core::ai::{Action, Stage};
use terrarium_core::villager::{STEP, Villager};

use crate::art::book::View;

/// Which way a villager faces on screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Facing {
    /// Toward the viewer (south).
    #[default]
    Front,
    /// Away from the viewer (north).
    Back,
    Left,
    Right,
}

impl Facing {
    /// The look book's drawing for this facing.
    pub fn view(self) -> View {
        match self {
            Facing::Front => View::Front,
            Facing::Back => View::Back,
            Facing::Left | Facing::Right => View::Side,
        }
    }

    /// The side view is drawn facing right; facing left it is mirrored.
    pub fn mirrored(self) -> bool {
        self == Facing::Left
    }
}

/// What a villager would face this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    /// Nothing new: keep facing as before.
    Keep,
    /// The way they walk, by this offset: shown at once, so they turn at
    /// the corner.
    Walk(i32, i32),
    Face(Facing),
    /// Toward this offset, in fixed-point tiles (east and south positive).
    Toward(i32, i32),
}

/// To turn from one axis to the other, the new axis must lead by this much.
const LEAD: i32 = 2;
/// Seconds a new facing must be wanted before it is drawn, unless they walk:
/// a moment between two walks does not turn them to the viewer.
const HOLD: f64 = 0.2;

fn fp_of(tile: u32, w: u32) -> (i32, i32) {
    let s = STEP as i32;
    ((tile % w) as i32 * s, (tile / w) as i32 * s)
}

/// What `v` would face: the way they are drawn moving when walking, toward
/// the job when working, toward their partner (`(id, fixed-point position)`)
/// when talking, and at the viewer when idle or asleep.
pub fn want(v: &Villager, w: u32, partner: Option<(u32, (i32, i32))>) -> Want {
    if v.sleeping {
        return Want::Face(Facing::Front);
    }
    let here = v.fp(w);
    let toward = |at: (i32, i32)| Want::Toward(at.0 - here.0, at.1 - here.1);
    // They are drawn on the way from where the last tick found them, so the
    // step under their feet counts, not the one the sim takes next.
    let moved = (here.0 - v.prev_fp.0, here.1 - v.prev_fp.1);
    if moved != (0, 0) {
        return Want::Walk(moved.0, moved.1);
    }
    if let Some(n) = v.next.or(v.path.last().copied()) {
        let to = fp_of(n, w);
        return Want::Walk(to.0 - here.0, to.1 - here.1);
    }
    match v.task.stage {
        Stage::Idle => Want::Face(Facing::Front),
        Stage::Work => {
            if v.task.action == Action::Socialize
                && let Some((id, at)) = partner
            {
                if at == here {
                    // On one spot: the lower id looks right, the other left.
                    let f = if v.id < id {
                        Facing::Right
                    } else {
                        Facing::Left
                    };
                    return Want::Face(f);
                }
                return toward(at);
            }
            match v.task.target {
                Some(t) if t != v.tile => toward(fp_of(t, w)),
                _ => Want::Face(Facing::Front),
            }
        }
        Stage::Walk(_) | Stage::AwaitPath(_) => Want::Keep,
    }
}

/// The facing for offset (`dx`, `dy`), keeping `now` unless the other axis
/// clearly leads.
fn resolve(dx: i32, dy: i32, now: Option<Facing>) -> Option<Facing> {
    if dx == 0 && dy == 0 {
        return None;
    }
    let across = if dx > 0 { Facing::Right } else { Facing::Left };
    let along = if dy > 0 { Facing::Front } else { Facing::Back };
    let (ax, ay) = (i64::from(dx).abs(), i64::from(dy).abs());
    let lead = i64::from(LEAD);
    match now {
        Some(n) if n == across && dx != 0 && ay < lead * ax => Some(n),
        Some(n) if n == along && dy != 0 && ax < lead * ay => Some(n),
        // A tie goes sideways: the side view reads best on a diagonal.
        _ => Some(if ax >= ay { across } else { along }),
    }
}

#[derive(Clone, Copy, Debug)]
struct Held {
    now: Facing,
    /// What is wanted instead, and since when.
    next: Facing,
    since: f64,
}

/// Every villager's facing, held steady: a new one shows only once it has
/// been wanted for `HOLD` seconds.
#[derive(Debug, Default)]
pub struct Facings {
    held: HashMap<u32, Held>,
}

impl Facings {
    /// Villager `id`'s facing at time `t` (seconds), given what they want.
    pub fn face(&mut self, id: u32, want: Want, t: f64) -> Facing {
        let Some(h) = self.held.get_mut(&id) else {
            let f = match want {
                Want::Face(f) => f,
                Want::Walk(dx, dy) | Want::Toward(dx, dy) => {
                    resolve(dx, dy, None).unwrap_or_default()
                }
                Want::Keep => Facing::Front,
            };
            self.held.insert(
                id,
                Held {
                    now: f,
                    next: f,
                    since: t,
                },
            );
            return f;
        };
        let wanted = match want {
            Want::Face(f) => f,
            Want::Walk(dx, dy) | Want::Toward(dx, dy) => {
                resolve(dx, dy, Some(h.now)).unwrap_or(h.now)
            }
            Want::Keep => h.now,
        };
        if wanted == h.now {
            h.next = h.now;
            return h.now;
        }
        if wanted != h.next {
            h.next = wanted;
            h.since = t;
        }
        if matches!(want, Want::Walk(..)) || t - h.since >= HOLD {
            h.now = wanted;
        }
        h.now
    }

    /// Forgets everyone not in `ids`.
    pub fn keep_only(&mut self, ids: &[u32]) {
        self.held.retain(|id, _| ids.contains(id));
    }

    /// Villagers remembered.
    pub fn len(&self) -> usize {
        self.held.len()
    }
}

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
        v.prev_fp = v.fp(w);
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
            // One sim tick, then the frames drawn on the way from where they
            // were to where they are.
            v.prev_fp = v.fp(w);
            if v.next.is_none() {
                v.next = v.path.pop();
            }
            v.progress += STEP / 4;
            if v.progress >= STEP {
                v.tile = v.next.take().unwrap();
                v.progress = 0;
            }
            for _ in 0..PER_TICK {
                let t = frame as f64 / FPS;
                seen.push(f.face(v.id, want(v, w, None), t));
                frame += 1;
            }
        }
        v.prev_fp = v.fp(w);
        seen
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
    fn they_turn_at_the_corner_not_before_and_not_after() {
        // Around a house: along its wall, up its side, and on.
        let legs = [((1, 0), 8), ((0, -1), 3), ((1, 0), 5), ((0, 1), 2)];
        let faces = [Facing::Right, Facing::Back, Facing::Right, Facing::Front];
        let dirs: Vec<(i32, i32)> = legs.iter().flat_map(|&(d, n)| vec![d; n]).collect();
        let (mut v, w) = one();
        let seen = walk(&mut v, w, &dirs, &mut Facings::default());
        let expect: Vec<Facing> = legs
            .iter()
            .zip(faces)
            .flat_map(|(&(_, n), f)| vec![f; n * 4 * PER_TICK])
            .collect();
        let wrong = seen.iter().zip(&expect).position(|(a, b)| a != b);
        assert_eq!(wrong, None, "the first frame that faces another way");
        assert_eq!(seen.len(), expect.len());
    }

    #[test]
    fn a_moment_between_two_walks_does_not_turn_them_to_the_viewer() {
        let (mut v, w) = one();
        let mut f = Facings::default();
        walk(&mut v, w, &[(1, 0); 4], &mut f);
        v.task.stage = Stage::Idle;
        for i in 0..PER_TICK {
            let at = 100.0 + i as f64 / FPS;
            assert_eq!(f.face(v.id, want(&v, w, None), at), Facing::Right);
        }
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
        b.prev_fp = b.fp(w);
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
        b.prev_fp = b.fp(w);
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
