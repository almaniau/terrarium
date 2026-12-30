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
    Dig,
    Gather,
    Eat,
    Chat,
    /// At a gathering, among friends.
    Together,
    /// With a pad and a pencil.
    Draw,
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
    Spade,
}

pub const PROPS: [Prop; 8] = [
    Prop::Axe,
    Prop::Pick,
    Prop::Hammer,
    Prop::Basket,
    Prop::Book,
    Prop::Food,
    Prop::Cane,
    Prop::Spade,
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
    if sleeping {
        return Act::Sleep;
    }
    if moving {
        return Act::Walk;
    }
    if !working {
        return Act::Idle;
    }
    match action {
        Action::Chop | Action::Fell => Act::Chop,
        Action::Quarry | Action::Dig | Action::Clear => Act::Mine,
        Action::DigOut | Action::FillIn | Action::Level | Action::CartOff | Action::Uproot => {
            Act::Dig
        }
        Action::Build | Action::Mend => Act::Hammer,
        Action::Forage | Action::Fetch | Action::Haul | Action::Pack | Action::Plant => Act::Gather,
        Action::Eat => Act::Eat,
        Action::Socialize => Act::Chat,
        Action::Gather => Act::Together,
        Action::Sketch => Act::Draw,
        Action::Sleep => Act::Sleep,
        Action::Idle | Action::Deliver | Action::Wander | Action::Explore | Action::Sit => {
            Act::Idle
        }
    }
}

/// How a tool is swung, in seconds: a few slow blows, `beat` from one to the
/// next, and then a breath. In each it goes up, comes down, and is held there.
struct Swing {
    blows: u32,
    beat: f64,
    rest: f64,
    up: f64,
    down: f64,
    held: f64,
}

/// Earth from the spade lands this long after the spade went in (s).
pub const THROWN: f64 = 1.15;

fn swing(act: Act) -> Option<Swing> {
    let (blows, beat, rest, up, down, held) = match act {
        Act::Chop => (3, 1.7, 3.6, 0.5, 0.95, 0.5),
        Act::Mine => (3, 1.9, 4.0, 0.6, 1.1, 0.5),
        Act::Hammer => (4, 1.0, 3.6, 0.25, 0.5, 0.3),
        Act::Dig => (2, 2.7, 3.4, 0.45, 0.8, 0.6),
        _ => return None,
    };
    Some(Swing {
        blows,
        beat,
        rest,
        up,
        down,
        held,
    })
}

impl Swing {
    fn round(&self) -> f64 {
        f64::from(self.blows) * self.beat + self.rest
    }

    /// The first time from `t` on that one of the first `blows` of a round
    /// lands.
    fn next(&self, blows: u32, t: f64) -> f64 {
        let round = (t / self.round()).floor();
        let lands = |i: u32| {
            let (n, i) = (i / blows, i % blows);
            (round + f64::from(n)) * self.round() + f64::from(i) * self.beat + self.down
        };
        let next = (0..2 * blows).map(lands).find(|b| *b >= t);
        next.unwrap_or_else(|| lands(2 * blows))
    }
}

/// How far villager `id` runs ahead of the clock, in seconds.
fn ahead(id: u32) -> f64 {
    f64::from(id.wrapping_mul(2_654_435_761) >> 16) / 65_536.0 * 10.0
}

/// When the tool of villager `id` next comes down, from `t` on.
pub fn next_blow(act: Act, id: u32, t: f64) -> Option<f64> {
    let s = swing(act)?;
    Some(s.next(s.blows, t + ahead(id)) - ahead(id))
}

/// When the next round of blows of villager `id` begins, from `t` on.
pub fn first_blow(act: Act, id: u32, t: f64) -> Option<f64> {
    Some(swing(act)?.next(1, t + ahead(id)) - ahead(id))
}

/// How many blows there are to a round.
pub fn blows(act: Act) -> usize {
    swing(act).map_or(0, |s| s.blows as usize)
}

/// The tool in hand, `t` seconds as this villager counts: at the ready, down,
/// or held high. A spade has earth on it only on the way up.
fn at_work(f: &mut Frame, tool: Prop, s: &Swing, t: f64) {
    let at = t.rem_euclid(s.round());
    let spade = tool == Prop::Spade;
    let ready = if spade { 2 } else { 0 };
    let blow = at % s.beat;
    let resting = at >= f64::from(s.blows) * s.beat;
    let i = if resting || blow < s.up {
        ready
    } else if blow < s.down {
        // Up on the toes; the head dips on the blow.
        f.lift = -1;
        2
    } else if blow < s.down + s.held {
        f.pose.breath = 1;
        1
    } else if spade && blow < s.down + THROWN {
        0
    } else {
        ready
    };
    f.prop = Some((tool, i));
}

/// The frame for a villager doing `act` at time `t`.
pub fn frame(act: Act, who: Personality, id: u32, age: Age, t: f64) -> Frame {
    // Each villager runs a little ahead or behind the clock, so a crowd
    // never moves in step.
    let phase = ahead(id) / 10.0;
    let tt = (t + ahead(id)) as f32;
    let blink = anim::blink(tt, 3_000 + (id % 7) * 300, 130);
    let breath = anim::breath(tt, 0.55 + phase as f32 * 0.3);
    let mut f = Frame {
        pose: Pose {
            blink,
            ..Pose::default()
        },
        ..Frame::default()
    };
    let child = age == Age::Child;
    let act = match act {
        // Children never work; they play instead.
        Act::Chop | Act::Mine | Act::Hammer | Act::Dig if child => Act::Idle,
        a => a,
    };
    match act {
        Act::Sleep => {
            f.pose.blink = true;
            if tt.rem_euclid(6.0) < 2.5 {
                f.emote = Some(Emote::Sleep);
            }
        }
        Act::Walk => {
            let pace = match age {
                Age::Elder => 0.6,
                Age::Child => 1.2,
                Age::Adult => 1.0,
            };
            f.pose.leg = anim::walk_leg(tt * pace);
            if age == Age::Elder {
                f.prop = Some((Prop::Cane, 0));
            } else if f.pose.leg != 0 {
                // A little hop on each stride.
                f.lift = -1;
            }
        }
        Act::Chop | Act::Mine | Act::Hammer | Act::Dig => {
            let tool = match act {
                Act::Chop => Prop::Axe,
                Act::Mine => Prop::Pick,
                Act::Dig => Prop::Spade,
                _ => Prop::Hammer,
            };
            f.pose.breath = breath;
            if let Some(s) = swing(act) {
                // The game runs for days: the clock has to stay exact.
                at_work(&mut f, tool, &s, t + ahead(id));
            }
        }
        Act::Gather => {
            f.prop = Some((Prop::Basket, 0));
            f.lift = i32::from((tt * 0.8).fract() < 0.4);
        }
        Act::Eat => {
            f.prop = Some((Prop::Food, usize::from((tt * 0.45).fract() >= 0.4)));
            f.pose.breath = breath;
        }
        Act::Chat => {
            f.pose.breath = breath;
            let cycle = (tt / 4.0).floor() as i64 + i64::from(id);
            if tt.rem_euclid(4.0) < 1.6 {
                f.emote =
                    Some([Emote::Heart, Emote::Note, Emote::Dots][cycle.rem_euclid(3) as usize]);
            }
        }
        Act::Together => {
            f.pose.breath = breath;
            let cycle = (tt / 6.0).floor() as i64 + i64::from(id);
            if tt.rem_euclid(6.0) < 1.8 {
                f.emote =
                    Some([Emote::Heart, Emote::Note, Emote::Star][cycle.rem_euclid(3) as usize]);
            }
        }
        Act::Draw => {
            // Looks up, looks down, and is pleased with it now and then.
            f.pose.breath = i32::from((tt * 0.4).fract() < 0.5);
            if tt.rem_euclid(5.0) < 1.4 {
                f.emote = Some(Emote::Heart);
            }
        }
        Act::Idle if child => f.lift = hop(tt * 0.83),
        Act::Idle => {
            f.pose.breath = breath;
            if age == Age::Elder {
                f.prop = Some((Prop::Cane, 0));
            }
            idle(&mut f, who, tt);
        }
    }
    f
}

/// A small hop at the start of every cycle of `x`: up 1, up 2, up 1, down.
fn hop(x: f32) -> i32 {
    match x.fract() {
        p if p < 0.04 => -1,
        p if p < 0.08 => -2,
        p if p < 0.12 => -1,
        _ => 0,
    }
}

/// How each personality passes the time.
fn idle(f: &mut Frame, who: Personality, tt: f32) {
    match who {
        // Bounces on the spot now and then.
        Personality::Cheery => f.lift = hop(tt / 3.0),
        // Stretches side to side, then a hop.
        Personality::Sporty => {
            let p = (tt / 5.0).fract();
            if p < 0.4 {
                f.shift = if (tt * 1.2).fract() < 0.5 { -1 } else { 1 };
            } else {
                f.lift = hop(tt / 5.0 - 0.4);
            }
        }
        // Always reading.
        Personality::Bookish => f.prop = Some((Prop::Book, 0)),
        // Taps a foot.
        Personality::Gruff => {
            if (tt * 1.3).fract() < 0.25 && (tt / 4.0).fract() < 0.5 {
                f.pose.leg = 1;
            }
        }
        // Sways and daydreams.
        Personality::Dreamy => {
            f.shift = anim::sway(tt * 0.7, 0.0).clamp(-1, 1);
            if (tt / 7.0).fract() < 0.22 {
                f.emote = Some(Emote::Star);
            }
        }
        // Thinks warm thoughts.
        Personality::Gentle => {
            if (tt / 8.0).fract() < 0.15 {
                f.emote = Some(Emote::Heart);
            }
        }
    }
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
        assert_eq!(act(DigOut, true, false, false), Act::Dig);
        assert_eq!(act(FillIn, true, false, false), Act::Dig);
        assert_eq!(act(Level, true, false, false), Act::Dig);
        assert_eq!(act(CartOff, true, false, false), Act::Dig);
        assert_eq!(act(Build, true, false, false), Act::Hammer);
        assert_eq!(act(Mend, true, false, false), Act::Hammer);
        assert_eq!(act(Sit, true, false, false), Act::Idle);
        assert_eq!(act(Forage, true, false, false), Act::Gather);
        assert_eq!(act(Eat, true, false, false), Act::Eat);
        assert_eq!(act(Socialize, true, false, false), Act::Chat);
        assert_eq!(act(Gather, true, false, false), Act::Together);
        assert_eq!(act(Sketch, true, false, false), Act::Draw);
        assert_eq!(act(Haul, true, false, false), Act::Gather);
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
            (Act::Dig, Prop::Spade),
        ] {
            let f = run(a, Personality::Gruff, Age::Adult, 12.0);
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
        for a in [Act::Chop, Act::Mine, Act::Hammer, Act::Dig, Act::Idle] {
            for f in run(a, Personality::Bookish, Age::Child, 3.0) {
                assert!(
                    !matches!(
                        f.prop,
                        Some((Prop::Axe | Prop::Pick | Prop::Hammer | Prop::Spade, _))
                    ),
                    "{a:?}"
                );
            }
        }
        let play = run(Act::Idle, Personality::Bookish, Age::Child, 6.0);
        assert!(play.iter().any(|f| f.lift < 0), "children hop");
    }

    #[test]
    fn those_at_a_gathering_are_glad_and_hold_nothing() {
        let f = run(Act::Together, Personality::Gruff, Age::Adult, 24.0);
        assert!(f.iter().all(|f| f.prop.is_none() && f.lift == 0));
        for e in [Emote::Heart, Emote::Note, Emote::Star] {
            assert!(f.iter().any(|f| f.emote == Some(e)), "{e:?}");
        }
        let quiet = f.iter().filter(|f| f.emote.is_none()).count();
        assert!(quiet * 2 > f.len(), "now and then, not all the time");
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
    fn blinks_are_brief_and_not_in_unison() {
        let one = |id| -> Vec<bool> {
            (0..1000)
                .map(|i| {
                    frame(
                        Act::Idle,
                        Personality::Gruff,
                        id,
                        Age::Adult,
                        f64::from(i) * 0.02,
                    )
                    .pose
                    .blink
                })
                .collect()
        };
        let (a, b) = (one(1), one(2));
        let blinking = a.iter().filter(|&&x| x).count();
        assert!(
            blinking > 0 && blinking * 10 < a.len(),
            "{blinking} of {}",
            a.len()
        );
        assert!(
            a.iter().zip(&b).any(|(x, y)| x != y),
            "two villagers blink in unison"
        );
    }

    #[test]
    fn idlers_breathe_and_walkers_stride() {
        let idle = run(Act::Idle, Personality::Gentle, Age::Adult, 6.0);
        assert!(idle.iter().any(|f| f.pose.breath == 0) && idle.iter().any(|f| f.pose.breath == 1));
        assert!(idle.iter().all(|f| f.pose.leg == 0));
        let walk = run(Act::Walk, Personality::Gentle, Age::Adult, 1.0);
        assert!(walk.iter().any(|f| f.pose.leg == 1) && walk.iter().any(|f| f.pose.leg == 2));
        assert!(
            walk.iter().all(|f| f.pose.breath == 0),
            "no breath mid-stride"
        );
    }

    #[test]
    fn motion_stays_small() {
        let acts = [
            Act::Idle,
            Act::Walk,
            Act::Sleep,
            Act::Chop,
            Act::Mine,
            Act::Dig,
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

    const WORK: [(Act, Prop); 4] = [
        (Act::Chop, Prop::Axe),
        (Act::Mine, Prop::Pick),
        (Act::Hammer, Prop::Hammer),
        (Act::Dig, Prop::Spade),
    ];

    #[test]
    fn the_next_blow_is_when_the_tool_comes_down() {
        for (act, tool) in WORK {
            // The game runs for days, and still they keep time.
            for (id, from) in [(0, 100.0), (1, 9_000.0), (17, 400_000.0), (90_000, 50.0)] {
                let down = |t: f64| {
                    let f = frame(act, Personality::Gruff, id, Age::Adult, t);
                    f.prop == Some((tool, 1))
                };
                let mut t = from;
                for _ in 0..20 {
                    let blow = next_blow(act, id, t).unwrap();
                    assert!(blow >= t && blow - t < 8.0, "{act:?} {id}: {}", blow - t);
                    assert!(!down(blow - 0.01) && down(blow + 0.01), "{id} at {blow}");
                    assert!(down(blow + 0.25), "{act:?}: it can be seen to land");
                    t = blow + 0.05;
                }
            }
        }
        assert_eq!(next_blow(Act::Chat, 3, 1.0), None);
    }

    #[test]
    fn work_goes_at_an_easy_pace_with_a_breath_in_between() {
        for (act, _) in WORK {
            let (mut t, mut gaps) = (0.0, Vec::new());
            for _ in 0..40 {
                let next = next_blow(act, 5, t + 0.05).unwrap();
                gaps.push(next - t);
                t = next;
            }
            let gaps = &gaps[1..];
            assert!(gaps.iter().all(|g| *g > 0.95), "{act:?}: {gaps:?}");
            let breaths = gaps.iter().filter(|g| **g > 3.5).count();
            assert!((8..=20).contains(&breaths), "{act:?}: {breaths}");
            // A round begins after each breath.
            let first = first_blow(act, 5, 20.0).unwrap();
            let before = (0..200).map(|i| first - 3.0 + f64::from(i) * 0.0149);
            let still = |t| next_blow(act, 5, t) == Some(first);
            assert!(before.into_iter().all(still), "{act:?}");
        }
    }

    #[test]
    fn a_tool_is_raised_before_it_comes_down() {
        for (act, tool) in WORK {
            let blow = next_blow(act, 9, 30.0).unwrap();
            let f = |t| frame(act, Personality::Gruff, 9, Age::Adult, t);
            assert_eq!(f(blow - 0.05).lift, -1, "{act:?} goes up on the toes");
            assert_ne!(f(blow - 0.05).prop, Some((tool, 0)), "{act:?}: held high");
            assert_eq!(f(blow + 0.05).lift, 0);
        }
    }

    #[test]
    fn earth_leaves_the_spade_when_it_is_heard_to_land() {
        let blow = first_blow(Act::Dig, 4, 30.0).unwrap();
        let spade = |t| frame(Act::Dig, Personality::Gruff, 4, Age::Adult, t).prop;
        let (full, empty) = (Some((Prop::Spade, 0)), Some((Prop::Spade, 2)));
        assert_eq!(spade(blow + THROWN - 0.02), full);
        assert_eq!(spade(blow + THROWN + 0.02), empty);
    }
}
