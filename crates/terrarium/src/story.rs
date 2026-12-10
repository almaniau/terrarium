//! Words for what the sim records: chronicle lines, lineage, buildings, and
//! the settlement's label. Pure functions, so the wording is unit-tested and
//! the drawing code only lays text out.

#[cfg(test)]
mod tests {
    use super::*;
    use terrarium_core::camp::{Building, BuildingKind};
    use terrarium_core::chronicle::{Entry, Event};
    use terrarium_core::settlement::{Settlement, Tier};
    use terrarium_core::villager::DAYS_PER_YEAR_DEFAULT;
    use terrarium_core::{SimConfig, SimState};

    fn s(x: &str) -> String {
        x.to_string()
    }

    #[test]
    fn every_event_reads_as_a_sentence() {
        let cases = [
            (Event::Founded { camp: 0 }, "The band made camp"),
            (Event::RecordsBegin, "Records begin"),
            (Event::NewYear { year: 3 }, "Year 3 begins"),
            (
                Event::Born {
                    id: 1,
                    name: s("Ada"),
                    parents: [s("Bo"), s("Cy")],
                },
                "Ada was born to Bo and Cy",
            ),
            (
                Event::Partnered {
                    a: s("Bo"),
                    b: s("Cy"),
                },
                "Bo and Cy became partners",
            ),
            (
                Event::Died {
                    id: 1,
                    name: s("Bo"),
                    age: 71,
                },
                "Bo died at 71",
            ),
            (
                Event::Left {
                    id: 1,
                    name: s("Bo"),
                },
                "Bo left to find food",
            ),
            (
                Event::Arrived {
                    id: 1,
                    name: s("Eli"),
                },
                "Eli arrived as a traveler",
            ),
            (
                Event::TierReached {
                    tier: Tier::Village,
                },
                "The settlement became a Village",
            ),
            (
                Event::Built {
                    kind: BuildingKind::Storehouse,
                },
                "Villagers finished a storehouse",
            ),
            (
                Event::Renamed {
                    id: 1,
                    old: s("Bo"),
                    new: s("Bob"),
                },
                "Bo is now called Bob",
            ),
            (
                Event::SettlementRenamed {
                    old: s("Ashford"),
                    new: s("Elmby"),
                },
                "Ashford was renamed Elmby",
            ),
        ];
        for (e, want) in cases {
            assert_eq!(event_text(&e), want);
        }
    }

    #[test]
    fn chronicle_lines_lead_with_the_date() {
        let cfg = SimConfig::embedded().unwrap();
        let tpd = u64::from(cfg.time.ticks_per_day);
        let dps = u64::from(cfg.time.days_per_season);
        assert_eq!(date_label(0, &cfg.time), "Year 1, Spring 1");
        assert_eq!(date_label(dps * tpd, &cfg.time), "Year 1, Summer 1");
        let e = Entry {
            tick: 0,
            event: Event::Founded { camp: 0 },
        };
        assert_eq!(
            chronicle_line(&e, &cfg.time),
            "Year 1, Spring 1: The band made camp"
        );
    }

    #[test]
    fn the_settlement_label_names_its_tier() {
        let st = Settlement {
            name: s("Fernley"),
            tier: Tier::Hamlet,
        };
        assert_eq!(settlement_text(&st), "Fernley (Hamlet)");
    }

    #[test]
    fn long_text_is_clipped_with_an_ellipsis() {
        assert_eq!(fit_chars("Short", 10), "Short");
        assert_eq!(fit_chars("A very long line", 8), "A ver...");
        assert_eq!(fit_chars("Anything", 2), "An");
        assert_eq!(fit_chars("", 5), "");
    }

    /// A sim where villager 0 and 1 are partners with a child (villager 2's
    /// slot reused), and villager 3 is a first-generation single.
    fn family() -> (SimConfig, SimState, [u32; 3]) {
        let cfg = SimConfig::embedded().unwrap();
        let mut sim = SimState::new(42, &cfg).unwrap();
        let (a, b, c) = (
            sim.villagers[0].id,
            sim.villagers[1].id,
            sim.villagers[2].id,
        );
        sim.villagers[0].partner = Some(b);
        sim.villagers[1].partner = Some(a);
        sim.villagers[0].children = 1;
        sim.villagers[1].children = 1;
        sim.villagers[2].parents = [Some(a), Some(b)];
        sim.villagers[2].age_days_at_spawn = 3 * DAYS_PER_YEAR_DEFAULT;
        (cfg, sim, [a, b, c])
    }

    #[test]
    fn lineage_names_partner_parents_and_children() {
        let (cfg, sim, [a, b, c]) = family();
        let name = |id| sim.villager(id).unwrap().name.clone();
        let lines = lineage_lines(&sim, sim.villager(a).unwrap(), &cfg);
        assert_eq!(lines[0], format!("Partner: {}", name(b)));
        assert_eq!(lines[1], "Parents: first of the line");
        assert_eq!(lines[2], format!("Children: {}", name(c)));

        let kid = lineage_lines(&sim, sim.villager(c).unwrap(), &cfg);
        assert_eq!(kid[0], "Partner: none (child)");
        assert_eq!(kid[1], format!("Parents: {} and {}", name(a), name(b)));
        assert_eq!(kid[2], "Children: none");

        let single = lineage_lines(&sim, &sim.villagers[3], &cfg);
        assert_eq!(single[0], "Partner: none");
    }

    #[test]
    fn lineage_remembers_family_who_are_gone() {
        let (cfg, mut sim, [a, b, c]) = family();
        let b_name = sim.villager(b).unwrap().name.clone();
        let i = sim.villagers.iter().position(|v| v.id == b).unwrap();
        sim.villagers.remove(i);
        let kid = lineage_lines(&sim, sim.villager(c).unwrap(), &cfg);
        let a_name = sim.villager(a).unwrap().name.clone();
        assert_eq!(kid[1], format!("Parents: {a_name} and one now gone"));
        assert!(!kid[1].contains(&b_name));
        // Children counted by the parent even if some are gone.
        sim.villagers[0].children = 2;
        let parent = lineage_lines(&sim, sim.villager(a).unwrap(), &cfg);
        let c_name = sim.villager(c).unwrap().name.clone();
        assert_eq!(parent[2], format!("Children: {c_name} and 1 gone"));
    }

    fn building(kind: BuildingKind, progress: u32, residents: Vec<u32>) -> Building {
        Building {
            id: 4,
            kind,
            tile: 0,
            progress,
            required: 200,
            capacity: 2,
            residents,
        }
    }

    #[test]
    fn building_lines_describe_progress_and_purpose() {
        let (cfg, sim, [a, b, _]) = family();
        let name = |id| sim.villager(id).unwrap().name.clone();

        let site = building_lines(&sim, &building(BuildingKind::Farm, 50, vec![]), &cfg);
        assert_eq!(site[0], "Farm (building, 25%)");

        let hut = building_lines(&sim, &building(BuildingKind::Hut, 200, vec![a, b]), &cfg);
        assert_eq!(hut[0], "Hut");
        assert_eq!(hut[1], format!("Home to {} and {}", name(a), name(b)));
        let empty = building_lines(&sim, &building(BuildingKind::Hut, 200, vec![]), &cfg);
        assert_eq!(empty[1], "Nobody lives here yet");

        let well = building_lines(&sim, &building(BuildingKind::Well, 200, vec![]), &cfg);
        assert_eq!(
            well[1],
            format!(
                "Waters farms within {} tiles",
                cfg.buildings.crops.well_radius
            )
        );
        let store = building_lines(&sim, &building(BuildingKind::Storehouse, 200, vec![]), &cfg);
        assert_eq!(store[1], "Villagers drop off and take goods here");
        let farm = building_lines(&sim, &building(BuildingKind::Farm, 200, vec![]), &cfg);
        assert!(farm[1].starts_with("Fields: "), "{}", farm[1]);
    }
}
