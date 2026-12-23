//! The river and its bridges (ADR 0074). Converts types only.

use crate::Sim;
use sim::CommandLog;
use sim::road::RoadClass;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl Sim {
    /// A fresh city as `empty` starts one, beside a river `seed` makes.
    pub fn river(seed: u32, cols: u32, rows: u32) -> Sim {
        Self::start(CommandLog::river(seed as u64, cols, rows))
    }

    /// `[min_x, min_y, max_x, max_y]` of the map `river` would make, then its river as in
    /// `river_outline`, for choosing one.
    pub fn river_preview(seed: u32, cols: u32, rows: u32) -> Vec<f32> {
        let sim = Self::river(seed, cols, rows);
        let mut out = sim.world.bounds().to_vec();
        out.extend(sim.river_outline());
        out
    }

    /// `[n, x0, y0, …]` per ring of the river's edge, the river on its left; see
    /// `Land::write_river`. Empty on a flat map.
    pub fn river_outline(&self) -> Vec<f32> {
        let mut out = Vec::new();
        self.world.land.write_river(&mut out);
        out
    }

    /// `[ax, ay, bx, by, class]` per bridge, bank to bank; see `World::write_bridges`.
    pub fn bridges(&mut self) -> Vec<f32> {
        self.world.write_bridges(&mut self.buf);
        self.buf.clone()
    }

    /// `[refusal, dollars]`, then as `bridges` for those the road through these points would
    /// build; see `World::write_draft_bridges`. Unknown classes build nothing.
    pub fn draft_bridges(&mut self, points: &[f32], class: u8) -> Vec<f32> {
        match RoadClass::from_u8(class) {
            Some(class) => self.world.write_draft_bridges(points, class, &mut self.buf),
            None => self.buf.clear(),
        }
        self.buf.clone()
    }
}
