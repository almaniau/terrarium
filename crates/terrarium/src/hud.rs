#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{WINDOWS, inside};
    use crate::ui::{dock_room, modal_room};
    use terrarium_core::away::{AwayReport, Letter, LetterBody};
    use terrarium_core::chronicle::{Entry, Event};
    use terrarium_core::settlement::{NAME_MAX_CHARS, Tier};

    fn town() -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap();
        let sim = SimState::new(42, &cfg).unwrap();
        (cfg, sim)
    }

    /// A town where every name is as long as names get.
    fn long_names() -> (SimConfig, SimState) {
        let (cfg, mut sim) = town();
        let long = "Wilhelmina Montgomeryham";
        assert_eq!(long.len(), NAME_MAX_CHARS);
        sim.rename_settlement(long).unwrap();
        for i in 0..sim.villagers.len() {
            let id = sim.villagers[i].id;
            sim.rename_villager(id, long).unwrap();
        }
        let ids: Vec<u32> = sim.villagers.iter().map(|v| v.id).collect();
        sim.villagers[0].partner = Some(ids[1]);
        sim.villagers[0].parents = [Some(ids[1]), Some(ids[2])];
        for v in &mut sim.villagers[3..6] {
            v.parents = [Some(ids[0]), Some(ids[1])];
        }
        sim.visit(ids[0], &cfg);
        (cfg, sim)
    }

    fn quiet<'a>() -> View<'a> {
        View {
            speed: Some(0),
            ..View::default()
        }
    }

    /// The panels, each in turn, with real texts.
    fn pages(cfg: &SimConfig, sim: &SimState) -> Vec<(Modal, Vec<String>, Option<f32>)> {
        let t = &cfg.time;
        let name = "Wilhelmina Montgomeryham".to_string();
        let highlight = |i: u64| Entry {
            tick: i * t.ticks_per_hour(),
            event: Event::Partnered {
                a: name.clone(),
                b: name.clone(),
            },
        };
        let away = AwayReport {
            from_tick: 0,
            to_tick: 75 * t.ticks_per_hour(),
            rested_ticks: 39 * t.ticks_per_hour(),
            quiet_days: 12,
            simulated_ticks: 12 * t.ticks_per_hour(),
            population_before: 19,
            population_after: 114,
            food_before: 1_050,
            food_after: 1_084,
            tier_before: Tier::Camp,
            tier_after: Tier::Hamlet,
            born: 14,
            died: 11,
            left: 10,
            arrived: 11,
            partnered: 12,
            built: 13,
            birthdays: 22,
            highlights: (0..8).map(highlight).collect(),
        };
        let farewell = LetterBody::Farewell {
            id: 1,
            name: name.clone(),
            age: 82,
            hearts: 3,
        };
        let letter = |body: LetterBody| {
            let l = Letter {
                tick: 0,
                read: false,
                body,
            };
            let mut lines = vec!["40 of 40\tDec 21, 2026".to_string()];
            lines.extend(story::letter_lines(&l, &sim.clock, t));
            (Modal::Letter, lines, None)
        };
        let busy = vec![
            story::catch_up_text(0.42),
            "Skip lets the rest of the time pass quietly.".into(),
        ];
        vec![
            (Modal::CatchingUp, busy, Some(0.42)),
            letter(LetterBody::Away(away)),
            letter(farewell),
            (Modal::Ledger, story::ledger_lines(sim, cfg), None),
            (Modal::Hole, crate::render::finds::hole_lines(cfg), None),
            (Modal::Card, story::daily_card_lines(sim, cfg), None),
        ]
    }

    #[test]
    fn the_same_thing_is_painted_once() {
        let mut p: Painted<Tab> = Painted::default();
        let tab = Tab {
            folded: false,
            press: Press::Normal,
            night: false,
        };
        let first = p.repaint(tab.clone());
        assert!(first.is_some_and(|c| c.rgba().iter().any(|&b| b > 0)));
        assert!(p.repaint(tab.clone()).is_none(), "nothing changed");
        assert!(p.repaint(Tab { night: true, ..tab }).is_some());
    }

    #[test]
    fn the_real_interface_fits_every_window() {
        for (cfg, sim) in [town(), long_names()] {
            for (screen, want) in WINDOWS {
                let whole = Rect::new(0.0, 0.0, screen.x, screen.y);
                for selected in [None, sim.villagers.first()] {
                    for (chronicle, dev) in [(false, true), (true, false)] {
                        let v = View {
                            selected,
                            chronicle,
                            dev,
                            ..quiet()
                        };
                        let p = Plan::new(screen, want, Side::Right, (&sim, &cfg), &v, 0.0);
                        let all = p.layout.frames();
                        for (i, a) in all.iter().enumerate() {
                            assert!(inside(&a.rect(), &whole), "{screen} {a:?}");
                            for b in &all[..i] {
                                let tab = Some(*a) == p.layout.tab;
                                let apart = tab || !a.rect().overlaps(&b.rect());
                                assert!(apart, "{screen} {a:?} over {b:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_villagers_panel_fits_and_always_shows_the_needs() {
        let (cfg, mut sim) = long_names();
        sim.villagers[0].carrying = Some((terrarium_core::villager::Good::Food, 12));
        for (screen, want) in WINDOWS {
            let room = dock_room(screen, want);
            let p = Person::new((&sim, &cfg), &sim.villagers[0], false, 0.0, room);
            assert!(p.height() <= room, "{screen}: {} in {room}", p.height());
            for (label, value) in &p.facts {
                assert!(ui::width(label) < FACT_X, "{label}");
                assert!(ui::width(value) <= FACT_W, "{value}");
            }
            for l in p.said.iter().chain(&p.wish) {
                assert!(ui::width(l) <= DOCK_W - 20, "{l}");
            }
            let has = |l: &str| p.facts.iter().any(|(x, _)| x == l);
            assert!(has("Doing") && has("Holds") && has("Home"));
        }
        let all = Person::new((&sim, &cfg), &sim.villagers[0], false, 0.0, 999);
        let least = Person::new((&sim, &cfg), &sim.villagers[0], false, 0.0, 0);
        assert!(least.height() < all.height());
        assert_eq!(least.needs, all.needs);
        assert!(all.facts.iter().any(|(l, _)| l == "Children"));
    }

    #[test]
    fn a_sleeper_has_closed_eyes_and_others_blink() {
        let (cfg, mut sim) = town();
        let blinks = |sim: &SimState, t: f64| {
            Person::new((sim, &cfg), &sim.villagers[0], false, t, 999).blink
        };
        let shut = (0..400).filter(|i| blinks(&sim, f64::from(*i) * 0.05));
        assert!((1..80).contains(&shut.count()), "now and then");
        sim.villagers[0].sleeping = true;
        assert!((0..400).all(|i| blinks(&sim, f64::from(i) * 0.05)));
    }

    #[test]
    fn every_page_fits_its_panel_in_every_window() {
        let (cfg, sim) = long_names();
        for (kind, lines, progress) in pages(&cfg, &sim) {
            for (screen, want) in WINDOWS {
                let room = modal_room(screen, want);
                let p = Page::new(kind, &lines, progress, room);
                assert!(p.h <= room, "{kind:?} at {screen}: {} in {room}", p.h);
                for l in &p.lines {
                    if let Line::Text(s) = l {
                        assert!(ui::width(s) <= p.w - 32, "{s}");
                    }
                }
                for t in &p.title {
                    assert!(ui::title_width(t) <= p.w - 32, "{t}");
                }
                assert!(!p.title.is_empty() && !p.lines.is_empty());
            }
        }
    }

    #[test]
    fn a_villagers_letter_is_signed_and_the_ledger_has_columns() {
        let (cfg, sim) = town();
        let all = pages(&cfg, &sim);
        let page = |i: usize| Page::new(all[i].0, &all[i].1, all[i].2, 292);
        assert_eq!(page(1).sign, None, "nobody signs the news from away");
        let bye = page(2);
        assert_eq!(bye.sign.as_deref(), Some("Wilhelmina Montgomeryham"));
        assert_eq!(bye.count, "40 of 40");
        assert_eq!(bye.under, "Dec 21, 2026");
        let rows = page(3).lines;
        let row = |l: &&Line| matches!(l, Line::Row(..));
        assert!(rows.iter().filter(row).count() >= 8);
        let card = page(5);
        assert_eq!(card.title, ["Good morning!"]);
        assert_eq!(card.under, "Sat, Mar 21, 2026");
    }

    #[test]
    fn hints_take_two_lines_at_most() {
        let (cfg, _) = town();
        for kind in POWERS {
            for armed in [false, true] {
                let n = Note::hint(&power_help(kind, armed, &cfg), false);
                assert!(n.lines.len() <= 2, "{kind:?}: {:?}", n.lines);
                assert!(n.w() <= crate::ui::HINT_W && n.h() <= crate::ui::HINT_H);
            }
        }
    }

    #[test]
    fn a_power_shows_its_price_or_how_long_it_rests() {
        let (cfg, mut sim) = town();
        let belt = |sim: &SimState, armed| Belt::new((sim, &cfg), armed, [Press::Normal; 5], false);
        let price = cfg.powers.cost(POWERS[0]).to_string();
        assert_eq!(belt(&sim, None).powers[0].tag, price);
        assert_eq!(belt(&sim, Some(POWERS[1])).powers[1].press, Press::Down);
        sim.command(terrarium_core::player::Command::Bless);
        sim.step(&cfg);
        let resting = belt(&sim, None).powers[3].clone();
        assert!(resting.tag.ends_with('h'), "{}", resting.tag);
        assert_eq!(resting.press, Press::Off);
        for tag in ["500", "23h"] {
            assert!(ui::width(tag) <= 17, "beside its picture");
        }
        for kind in POWERS {
            assert!(ui::width(power_label(kind)) <= crate::ui::POWER.0 - 6);
        }
    }

    #[test]
    fn what_moves_comes_to_rest() {
        assert_eq!(settle(0.0, POP), 1.0);
        for t in [POP, POP * 2.0, 1e4] {
            assert_eq!(settle(t, POP), 0.0, "at rest from then on");
        }
        for i in 0..=20 {
            let x = settle(POP * i as f32 / 20.0, POP);
            assert!((-0.15..=1.0).contains(&x), "{x}");
        }
        assert!(wiggle(0.1) != 0.0 && wiggle(WIGGLE) == 0.0 && wiggle(1e4) == 0.0);
    }

    #[test]
    fn each_thing_that_opens_starts_its_own_clock() {
        let mut s: Since<u32> = Since::default();
        assert_eq!(s.age(None, 1.0), 0.0);
        assert_eq!(s.age(Some(1), 2.0), 0.0);
        assert_eq!(s.age(Some(1), 2.5), 0.5);
        assert_eq!(s.age(Some(2), 3.0), 0.0, "somebody else");
        s.age(None, 4.0);
        assert_eq!(s.age(Some(2), 5.0), 0.0, "opened again");
    }

    #[test]
    fn the_mail_wiggles_once_for_a_new_letter() {
        let mut m = Mail::default();
        assert_eq!(m.age(2, 0.0), f32::INFINITY, "old news at the start");
        assert_eq!(m.age(3, 1.0), 0.0);
        assert_eq!(m.age(3, 1.5), 0.5);
        assert_eq!(m.age(0, 2.0), 1.0, "reading them starts nothing");
    }

    #[test]
    fn pointing_at_a_sign_tells_more() {
        let (cfg, sim) = town();
        let l = Plan::new(
            vec2(1280.0, 720.0),
            2.0,
            Side::Right,
            (&sim, &cfg),
            &quiet(),
            0.0,
        )
        .layout;
        let says = |f: crate::ui::Frame| {
            let tip = tip_at(&l, f.rect().center(), (&sim, &cfg));
            tip.map(|(lines, _)| lines.join("; ")).unwrap_or_default()
        };
        assert!(says(l.sign).contains("Food") && says(l.sign).contains("home"));
        assert!(says(l.clock).contains("Mar 21, 2026"), "{}", says(l.clock));
        for (f, key) in [(l.shop, "(B)"), (l.mail, "(M)"), (l.ledger, "(L)")] {
            assert!(says(f).contains(key), "{}", says(f));
        }
        assert_eq!(tip_at(&l, vec2(640.0, 300.0), (&sim, &cfg)), None);
    }

    #[test]
    fn lamplight_comes_with_the_dark() {
        assert!(!by_night(0.0) && !by_night(0.3));
        assert!(by_night(0.7) && by_night(1.0));
    }

    #[test]
    fn a_warning_can_be_read() {
        for night in [false, true] {
            let k = ui::skin(night);
            assert!(ui::contrast(BAD_INK, k.paper) >= 4.5, "night {night}");
        }
    }
}
