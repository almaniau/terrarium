#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{WINDOWS, inside};
    use terrarium_core::people::GIFTS;

    const WISHES: [RequestKind; 4] = [
        RequestKind::Tree,
        RequestKind::Bench,
        RequestKind::Hearth,
        RequestKind::Neighbor,
    ];

    fn town() -> (SimConfig, SimState, u32) {
        let mut cfg = SimConfig::embedded().unwrap().with_fast_clock();
        cfg.neighbors.request_daily_ppm = 0;
        let mut sim = SimState::new(42, &cfg).unwrap();
        sim.step(&cfg);
        sim.overseer.grant(5_000, &cfg.economy);
        let id = sim.villagers[0].id;
        (cfg, sim, id)
    }

    #[test]
    fn they_think_of_what_they_like_once_you_know_it() {
        let (cfg, mut sim, id) = town();
        assert_eq!(thoughts(&sim, &cfg, id), [Thought::Unknown]);
        let likes = sim.likes(id);
        sim.give(id, likes[0], &cfg).unwrap();
        let known = thoughts(&sim, &cfg, id);
        assert_eq!(known[0], Thought::Likes(likes[0]));
        let mut fond = cfg.clone();
        fond.people.tells_hearts = 0;
        let all = thoughts(&sim, &fond, id);
        assert_eq!(all, likes.map(Thought::Likes), "a friend tells you both");
    }

    #[test]
    fn a_wish_comes_first() {
        let (mut cfg, mut sim, _) = town();
        cfg.neighbors.request_daily_ppm = 1_000_000;
        while sim.neighbors.requests().is_empty() {
            sim.step(&cfg);
        }
        let r = sim.neighbors.requests()[0].clone();
        let all = thoughts(&sim, &cfg, r.villager);
        assert_eq!(all[0], Thought::Wants(r.kind));
        let f = Friend::new((&sim, &cfg), r.villager, None, 0.0).unwrap();
        assert_eq!(f.thought, Thought::Wants(r.kind));
    }

    #[test]
    fn a_present_is_thanked_for_and_hearts_show() {
        let (cfg, mut sim, id) = town();
        let f = Friend::new((&sim, &cfg), id, Some(true), 0.0).unwrap();
        assert_eq!(f.thought, Thought::Thanks(true));
        assert_eq!(f.hearts, (0, cfg.neighbors.max_hearts));
        let mut much = cfg.clone();
        much.neighbors.visit_points = 300;
        sim.visit(id, &much);
        sim.take_on(id, Job::Cooks);
        let f = Friend::new((&sim, &cfg), id, None, 0.0).unwrap();
        assert_eq!((f.hearts.0, f.job), (3, Some(Job::Cooks)));
        assert_eq!(f.name, sim.villager(id).unwrap().name);
        assert!(Friend::new((&sim, &cfg), 9_999, None, 0.0).is_none());
    }

    #[test]
    fn everything_somebody_can_think_of_has_its_own_picture_and_a_short_name() {
        let gifts = GIFTS.map(Thought::Likes);
        let wants = WISHES.map(Thought::Wants);
        let thanks = [true, false].map(Thought::Thanks);
        let mut all = vec![Thought::Unknown];
        all.extend(gifts.into_iter().chain(wants).chain(thanks));
        let mut seen: Vec<Vec<u8>> = Vec::new();
        let mut names = Vec::new();
        for t in all {
            let c = gather::mark(t.icon()).rgba();
            assert!(!seen.contains(&c), "{t:?}");
            seen.push(c);
            let n = t.name();
            assert!(n.split(' ').count() <= 3 && !names.contains(&n), "{n}");
            names.push(n);
        }
        for j in [Job::Waters, Job::Cooks] {
            assert!(job_name(j).split(' ').count() <= 2);
        }
    }

    #[test]
    fn the_thought_and_the_name_stay_on_the_screen_and_apart() {
        let (cfg, mut sim, id) = town();
        sim.take_on(id, Job::Waters);
        for name in ["Wren", "Wilhelmina Montgomeryham"] {
            sim.rename_villager(id, name).unwrap();
            let f = Friend::new((&sim, &cfg), id, None, 0.0).unwrap();
            for (screen, s) in WINDOWS {
                let (s, floor) = (s.min(screen.x / 480.0).floor().max(1.0), screen.y * 0.75);
                let room = Rect::new(0.0, 0.0, screen.x, floor);
                for (x, y) in (0..=10).flat_map(|x| (0..=10).map(move |y| (x, y))) {
                    let feet = screen * vec2(x as f32, y as f32) / 10.0;
                    for tall in [20.0, 90.0] {
                        let at = f.places(feet, feet.y - tall, room, s);
                        let (a, b) = (at.bubble.rect(), at.tag.rect());
                        assert!(inside(&a, &room) && inside(&b, &room), "{screen} {feet}");
                        assert!(!a.overlaps(&b), "{screen} {feet}");
                    }
                }
                let at = f.places(screen * 0.5, screen.y * 0.4, room, s);
                assert_eq!(at.bubble.rect().center().x.round(), screen.x * 0.5);
                let (name, _) = f.label(&at, at.bubble.rect().center(), room).unwrap();
                assert_eq!(name, f.thought.name());
                let heart = at.tag.rect().point() + vec2(at.tag.w as f32 * 0.5, 4.0) * s;
                assert_eq!(f.label(&at, heart, room).unwrap().0, "0 hearts");
                assert!(f.label(&at, vec2(1.0, 1.0), room).is_none());
            }
        }
    }
}
