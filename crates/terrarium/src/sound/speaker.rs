//! Hands sounds to the computer, from a thread of its own.

use super::Shot;

pub struct Speaker {}

impl Speaker {
    pub fn start(_seed: u64) -> Self {
        Self {}
    }

    pub fn play(&self, _shot: Shot) {}

    pub fn volumes(&mut self, _ambience: f32, _effects: f32) {}
}
