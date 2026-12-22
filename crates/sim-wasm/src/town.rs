//! The town's name and its problem signs (ADR 0061): type conversion only.

use wasm_bindgen::prelude::*;

use crate::Sim;

#[wasm_bindgen]
impl Sim {
    pub fn town_name(&self) -> String {
        self.world.town_name().to_owned()
    }

    /// Renames the town; false when nothing changed. See `World::set_town_name`.
    pub fn set_town_name(&mut self, name: &str) -> bool {
        self.world.set_town_name(name)
    }

    /// Names a fresh town from the sim's list, by any `roll`.
    pub fn name_at_random(&mut self, roll: u32) {
        self.world.set_town_name(sim::world::suggested_name(roll));
    }

    /// `[need, count, here, x, y]` per sign, most pressing first; see `World::write_advice`.
    pub fn advice(&mut self) -> Vec<f32> {
        self.world.write_advice(&mut self.buf);
        self.buf.clone()
    }
}
