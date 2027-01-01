//! The railway (ADR 0118). Converts types only.

use wasm_bindgen::prelude::*;

use crate::Sim;

#[wasm_bindgen]
impl Sim {
    /// See `sim::World::write_rail_line`.
    pub fn rail_line(&mut self) -> Vec<f32> {
        self.world.write_rail_line(&mut self.buf);
        self.buf.clone()
    }

    /// See `sim::World::write_rail_bridges`.
    pub fn rail_bridges(&mut self) -> Vec<f32> {
        self.world.write_rail_bridges(&mut self.buf);
        self.buf.clone()
    }

    /// See `sim::World::write_station`.
    pub fn rail_station(&mut self) -> Vec<f32> {
        self.world.write_station(&mut self.buf);
        self.buf.clone()
    }

    /// See `sim::World::write_trains`.
    pub fn trains(&mut self) -> Vec<f32> {
        self.world.write_trains(&mut self.buf);
        self.buf.clone()
    }

    /// See `sim::World::write_level_crossings`.
    pub fn level_crossings(&mut self) -> Vec<f32> {
        self.world.write_level_crossings(&mut self.buf);
        self.buf.clone()
    }
}
