//! With the Dig tool in hand: the ground that cannot be dug, the line where
//! the land steps, and in a few words why not here. Plain data, so it is
//! tested without a window.

#[cfg(test)]
mod tests {
    use super::*;
    use terrarium_core::camp::chebyshev;

    fn town() -> (SimConfig, SimState) {
        let cfg = SimConfig::embedded().unwrap().with_fast_clock();
        let mut sim = SimState::new(42, &cfg).unwrap();
        for _ in 0..3 * cfg.time.ticks_per_day {
            sim.step(&cfg);
        }
        (cfg, sim)
    }

    fn around(sim: &SimState, r: u32) -> (Vec2, Vec2) {
        let (x, y) = sim.world.xy(sim.camp.tile as usize);
        let mid = vec2(x as f32, y as f32);
        (mid - r as f32, mid + r as f32)
    }

    #[test]
    fn what_is_red_cannot_be_dug_and_the_rest_of_the_ground_mostly_can() {
        let (cfg, mut sim) = town();
        let (from, to) = around(&sim, 30);
        let g = Ground::of(&sim, &cfg, from, to);
        let w = sim.world.width();
        let red = |t: u32| {
            let (x, y) = ((t % w) as i32, (t / w) as i32);
            let on = |r: &(i32, i32, i32)| r.1 == y && (r.0..r.0 + r.2).contains(&x);
            g.red.iter().any(on)
        };
        let near = (0..sim.world.len() as u32).filter(|&t| chebyshev(w, t, sim.camp.tile) <= 28);
        let (mut open, mut no, mut late) = (0, 0, 0);
        for t in near.collect::<Vec<_>>() {
            let i = t as usize;
            if !sim.world.is_known(i) || sim.world.terrain_at(i).is_water() {
                assert!(!red(t), "nobody would dig there");
                continue;
            }
            match (red(t), sim.can_mark(t, Job::Dig, &cfg)) {
                (true, can) => {
                    assert!(can.is_err(), "{t} is red and can be dug");
                    no += 1;
                }
                (false, Ok(())) => open += 1,
                // Only what takes a search is found out under the mouse.
                (false, Err(why)) => {
                    let slow = [Refusal::CutsOff, Refusal::TownNeedsIt];
                    assert!(slow.contains(&why), "{t}: {why:?}");
                    late += 1;
                }
            }
        }
        assert!(open > 100 && no > 100, "{open} open, {no} red, {late} late");
    }

    #[test]
    fn a_line_runs_wherever_the_land_steps_and_nowhere_else() {
        let (cfg, sim) = town();
        let (from, to) = around(&sim, 40);
        let g = Ground::of(&sim, &cfg, from, to);
        assert!(g.steps.len() > 20, "{}", g.steps.len());
        let level = |x: i32, y: i32| {
            let i = sim.world.idx(x as u32, y as u32);
            assert!(!sim.world.terrain_at(i).is_water() && sim.world.is_known(i));
            sim.world.level_at(i)
        };
        for &Step { x, y, across } in &g.steps {
            let (nx, ny) = if across { (x, y + 1) } else { (x + 1, y) };
            assert_ne!(level(x, y), level(nx, ny));
        }
        // A tile beside such a line is red.
        let s = g.steps.iter().find(|s| s.across).unwrap();
        let on = |r: &(i32, i32, i32)| r.1 == s.y && (r.0..r.0 + r.2).contains(&s.x);
        assert!(g.red.iter().any(on));
    }

    #[test]
    fn why_not_is_said_in_a_few_words_and_fits_the_place() {
        let (cfg, mut sim) = town();
        let w = sim.world.width();
        let mut said: std::collections::BTreeMap<&str, u32> = Default::default();
        let near = |t: &u32| chebyshev(w, *t, sim.camp.tile) <= 40;
        for t in (0..sim.world.len() as u32).filter(near).collect::<Vec<_>>() {
            if let Err(r) = sim.can_mark(t, Job::Dig, &cfg) {
                said.entry(why(&sim, t, r)).or_insert(t);
            }
        }
        for words in said.keys() {
            assert!(words.split(' ').count() <= 5, "{words}");
            assert!(!words.ends_with('.'), "{words}");
        }
        for expected in ["Not level", "Too close to a house", "Already water"] {
            assert!(said.contains_key(expected), "{expected}: {said:?}");
        }
        let house = said["Too close to a house"];
        let beside = sim
            .buildings
            .iter()
            .any(|b| chebyshev(w, b.tile, house) <= 2);
        assert!(beside);
        // The rest of them, wherever they are.
        for r in [
            Refusal::TooFar,
            Refusal::CutsOff,
            Refusal::TownNeedsIt,
            Refusal::TooMany,
        ] {
            assert!(!why(&sim, 0, r).is_empty());
        }
    }

    #[test]
    fn it_is_only_worked_out_again_when_it_may_have_changed() {
        let (cfg, sim) = town();
        let (from, to) = around(&sim, 20);
        let mut kept = Digging::default();
        assert!(kept.look(&sim, &cfg, (from, to), 1.0));
        assert!(!kept.look(&sim, &cfg, (from, to), 1.1));
        assert!(
            !kept.look(&sim, &cfg, (from + 0.2, to + 0.2), 1.2),
            "within a tile"
        );
        assert!(
            kept.look(&sim, &cfg, (from + 3.0, to + 3.0), 1.3),
            "the view moved"
        );
        assert!(
            kept.look(&sim, &cfg, (from + 3.0, to + 3.0), 2.5),
            "time went by"
        );
    }
}
