//! What a villager is doing, as a picture: a pure function from their task,
//! personality, age, and the time to a frame (pose, hop or sway, the tool in
//! hand and its swing, and an emote bubble). Nothing here touches the sim.

use terrarium_core::ai::Action;
use terrarium_core::neighbors::Personality;

use super::anim;
use super::book::Pose;

/// The activity shown on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    Idle,
    Walk,
    Sleep,
    Chop,
    Mine,
    Hammer,
    Gather,
    Eat,
    Chat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Age {
    Child,
    Adult,
    Elder,
}

/// Something held in the hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Prop {
    Axe,
    Pick,
    Hammer,
    Basket,
    Book,
    Food,
    Cane,
}

pub const PROPS: [Prop; 7] = [
    Prop::Axe,
    Prop::Pick,
    Prop::Hammer,
    Prop::Basket,
    Prop::Book,
    Prop::Food,
    Prop::Cane,
];

/// A thought bubble.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Emote {
    Heart,
    Note,
    Dots,
    Star,
    Sleep,
}

pub const EMOTES: [Emote; 5] = [
    Emote::Heart,
    Emote::Note,
    Emote::Dots,
    Emote::Star,
    Emote::Sleep,
];

/// One frame of a villager.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub pose: Pose,
    /// Whole-body offset in art pixels; negative is up.
    pub lift: i32,
    /// Sideways sway in art pixels.
    pub shift: i32,
    /// The prop in hand and which of its frames to show.
    pub prop: Option<(Prop, usize)>,
    pub emote: Option<Emote>,
}

/// The activity for a task: `working` is true once the villager has reached
/// the job and is doing it.
pub fn act(action: Action, working: bool, moving: bool, sleeping: bool) -> Act {
    let _ = (action, working, moving, sleeping);
    todo!()
}

/// The frame for a villager doing `act` at time `t`.
pub fn frame(act: Act, who: Personality, id: u32, age: Age, t: f64) -> Frame {
    let _ = (act, who, id, age, t, anim::WALK_FPS);
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrarium_core::neighbors::PERSONALITIES;

    fn run(a: Act, who: Personality, age: Age, secs: f64) -> Vec<Frame> {
        (0..(secs * 50.0) as u32)
            .map(|i| frame(a, who, 4, age, f64::from(i) * 0.02))
            .collect()
    }

    #[test]
    fn tasks_map_to_acts() {
        use Action::*;
        assert_eq!(act(Chop, true, false, false), Act::Chop);
        assert_eq!(act(Quarry, true, false, false), Act::Mine);
        assert_eq!(act(Build, true, false, false), Act::Hammer);
        assert_eq!(act(Forage, true, false, false), Act::Gather);
        assert_eq!(act(Eat, true, false, false), Act::Eat);
        assert_eq!(act(Socialize, true, false, false), Act::Chat);
        assert_eq!(act(Chop, false, true, false), Act::Walk, "on the way");
        assert_eq!(
            act(Chop, false, false, false),
            Act::Idle,
            "waiting for a path"
        );
        assert_eq!(act(Deliver, true, false, false), Act::Idle);
        assert_eq!(act(Wander, false, true, false), Act::Walk);
        assert_eq!(act(Sleep, true, false, true), Act::Sleep);
        assert_eq!(act(Idle, false, false, true), Act::Sleep, "asleep wins");
    }

    #[test]
    fn workers_swing_their_tools() {
        for (a, tool) in [
            (Act::Chop, Prop::Axe),
            (Act::Mine, Prop::Pick),
            (Act::Hammer, Prop::Hammer),
        ] {
            let f = run(a, Personality::Gruff, Age::Adult, 1.5);
            assert!(f.iter().all(|f| f.prop.map(|p| p.0) == Some(tool)), "{a:?}");
            assert!(f.iter().any(|f| f.prop == Some((tool, 0))), "{a:?} raises");
            assert!(f.iter().any(|f| f.prop == Some((tool, 1))), "{a:?} strikes");
        }
    }

    #[test]
    fn gatherers_eaters_and_readers_hold_things() {
        assert!(
            run(Act::Gather, Personality::Cheery, Age::Adult, 1.0)
                .iter()
                .all(|f| f.prop.map(|p| p.0) == Some(Prop::Basket))
        );
        let eat = run(Act::Eat, Personality::Cheery, Age::Adult, 4.0);
        assert!(eat.iter().all(|f| f.prop.map(|p| p.0) == Some(Prop::Food)));
        assert!(eat.iter().any(|f| f.prop == Some((Prop::Food, 0))));
        assert!(eat.iter().any(|f| f.prop == Some((Prop::Food, 1))), "bites");
        assert!(
            run(Act::Idle, Personality::Bookish, Age::Adult, 1.0)
                .iter()
                .all(|f| f.prop.map(|p| p.0) == Some(Prop::Book))
        );
    }

    #[test]
    fn children_play_instead_of_holding_work_tools() {
        for a in [Act::Chop, Act::Mine, Act::Hammer, Act::Idle] {
            for f in run(a, Personality::Bookish, Age::Child, 3.0) {
                assert!(
                    !matches!(f.prop, Some((Prop::Axe | Prop::Pick | Prop::Hammer, _))),
                    "{a:?}"
                );
            }
        }
        let play = run(Act::Idle, Personality::Bookish, Age::Child, 6.0);
        assert!(play.iter().any(|f| f.lift < 0), "children hop");
    }

    #[test]
    fn elders_walk_slowly_with_a_cane() {
        let steps = |age| {
            let f = run(Act::Walk, Personality::Gentle, age, 3.0);
            f.windows(2)
                .filter(|w| w[0].pose.leg != w[1].pose.leg)
                .count()
        };
        assert!(steps(Age::Elder) < steps(Age::Adult));
        assert!(
            run(Act::Walk, Personality::Gentle, Age::Elder, 1.0)
                .iter()
                .all(|f| f.prop.map(|p| p.0) == Some(Prop::Cane))
        );
        assert!(
            run(Act::Walk, Personality::Gentle, Age::Adult, 1.0)
                .iter()
                .all(|f| f.prop.is_none())
        );
    }

    #[test]
    fn chatters_show_brief_bubbles() {
        let f = run(Act::Chat, Personality::Cheery, Age::Adult, 20.0);
        let shown = f.iter().filter(|f| f.emote.is_some()).count();
        assert!(shown > 0 && shown < f.len(), "bubbles come and go");
        assert!(f.iter().all(|f| matches!(
            f.emote,
            None | Some(Emote::Heart | Emote::Note | Emote::Dots)
        )));
    }

    #[test]
    fn sleepers_close_their_eyes_and_dream() {
        let f = run(Act::Sleep, Personality::Dreamy, Age::Adult, 10.0);
        assert!(f.iter().all(|f| f.pose.blink && f.prop.is_none()));
        assert!(f.iter().any(|f| f.emote == Some(Emote::Sleep)));
    }

    #[test]
    fn personalities_idle_differently() {
        let sig = |p| {
            let f = run(Act::Idle, p, Age::Adult, 12.0);
            let lift: i32 = f.iter().map(|f| f.lift).sum();
            let shift: i32 = f.iter().map(|f| f.shift.abs()).sum();
            let prop = f.iter().find_map(|f| f.prop.map(|p| p.0));
            let emote = f.iter().find_map(|f| f.emote);
            format!("{lift} {shift} {prop:?} {emote:?}")
        };
        let mut all: Vec<String> = PERSONALITIES.iter().map(|&p| sig(p)).collect();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), PERSONALITIES.len(), "{all:?}");
    }

    #[test]
    fn motion_stays_small() {
        let acts = [
            Act::Idle,
            Act::Walk,
            Act::Sleep,
            Act::Chop,
            Act::Mine,
            Act::Hammer,
            Act::Gather,
            Act::Eat,
            Act::Chat,
        ];
        for a in acts {
            for p in PERSONALITIES {
                for age in [Age::Child, Age::Adult, Age::Elder] {
                    for f in run(a, p, age, 6.0) {
                        assert!((-2..=1).contains(&f.lift), "{a:?} {p:?} lift {}", f.lift);
                        assert!((-1..=1).contains(&f.shift), "{a:?} {p:?} shift");
                    }
                }
            }
        }
    }
}
