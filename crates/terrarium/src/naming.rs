//! The rename box (N): a one-line text entry for a villager's or the
//! settlement's name. Naming is free and applies as soon as it is saved.

use terrarium_core::SimState;
use terrarium_core::settlement::{NAME_MAX_CHARS, NameError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameTarget {
    Villager(u32),
    Settlement,
}

#[derive(Clone, Debug)]
pub struct NameEntry {
    target: NameTarget,
    old: String,
    text: String,
}

impl NameEntry {
    pub fn for_villager(sim: &SimState, id: u32) -> Option<Self> {
        let name = sim.villager(id)?.name.clone();
        Some(Self {
            target: NameTarget::Villager(id),
            text: name.clone(),
            old: name,
        })
    }

    pub fn for_settlement(sim: &SimState) -> Self {
        let name = sim.settlement.name.clone();
        Self {
            target: NameTarget::Settlement,
            text: name.clone(),
            old: name,
        }
    }

    pub fn target(&self) -> NameTarget {
        self.target
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn prompt(&self) -> String {
        format!("Rename {}", self.old)
    }

    pub fn clear(&mut self) {
        self.text.clear();
    }

    /// Add a character. Only printable ASCII (what the built-in font draws)
    /// is taken, up to the name length limit.
    pub fn type_char(&mut self, c: char) {
        if (' '..='~').contains(&c) && self.text.chars().count() < NAME_MAX_CHARS {
            self.text.push(c);
        }
    }

    pub fn backspace(&mut self) {
        self.text.pop();
    }

    /// Apply the name. On error nothing changes and the box can stay open.
    pub fn commit(&self, sim: &mut SimState) -> Result<(), NameError> {
        match self.target {
            NameTarget::Villager(id) => sim.rename_villager(id, &self.text),
            NameTarget::Settlement => sim.rename_settlement(&self.text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrarium_core::settlement::{NAME_MAX_CHARS, NameError};
    use terrarium_core::{SimConfig, SimState};

    fn sim() -> SimState {
        SimState::new(42, &SimConfig::embedded().unwrap()).unwrap()
    }

    #[test]
    fn the_box_starts_with_the_current_name() {
        let sim = sim();
        let v = &sim.villagers[1];
        let e = NameEntry::for_villager(&sim, v.id).unwrap();
        assert_eq!(e.text(), v.name);
        assert_eq!(e.target(), NameTarget::Villager(v.id));
        let t = NameEntry::for_settlement(&sim);
        assert_eq!(t.text(), sim.settlement.name);
        assert!(NameEntry::for_villager(&sim, 9_999).is_none());
    }

    #[test]
    fn typing_takes_printable_ascii_up_to_the_limit() {
        let sim = sim();
        let mut e = NameEntry::for_settlement(&sim);
        e.clear();
        for c in "Oak\nford\t\u{e9}!".chars() {
            e.type_char(c);
        }
        assert_eq!(e.text(), "Oakford!", "control and non-ASCII are dropped");
        for _ in 0..100 {
            e.type_char('x');
        }
        assert_eq!(e.text().chars().count(), NAME_MAX_CHARS);
        e.backspace();
        assert_eq!(e.text().chars().count(), NAME_MAX_CHARS - 1);
        e.clear();
        e.backspace();
        assert_eq!(e.text(), "");
    }

    #[test]
    fn saving_renames_the_target() {
        let mut sim = sim();
        let id = sim.villagers[0].id;
        let mut e = NameEntry::for_villager(&sim, id).unwrap();
        e.clear();
        for c in "Ada".chars() {
            e.type_char(c);
        }
        assert_eq!(e.commit(&mut sim), Ok(()));
        assert_eq!(sim.villager(id).unwrap().name, "Ada");

        let mut t = NameEntry::for_settlement(&sim);
        t.clear();
        assert_eq!(t.commit(&mut sim), Err(NameError::Empty));
        for c in "Elmby".chars() {
            t.type_char(c);
        }
        assert_eq!(t.commit(&mut sim), Ok(()));
        assert_eq!(sim.settlement.name, "Elmby");
    }

    #[test]
    fn the_prompt_says_what_is_being_named() {
        let sim = sim();
        let v = &sim.villagers[0];
        let e = NameEntry::for_villager(&sim, v.id).unwrap();
        assert_eq!(e.prompt(), format!("Rename {}", v.name));
        let t = NameEntry::for_settlement(&sim);
        assert_eq!(t.prompt(), format!("Rename {}", sim.settlement.name));
    }
}
