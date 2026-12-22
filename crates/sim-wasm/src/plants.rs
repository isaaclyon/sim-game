//! What plants give and do, for the build menu and the inspector (ADR 0073). Converts types only.

use crate::Sim;
use sim::power::PlantKind;
use wasm_bindgen::prelude::*;

/// One plant or battery for the inspector; see `sim::world::PlantInfo`.
#[wasm_bindgen(getter_with_clone)]
pub struct PlantView {
    pub kind: u8,
    pub output: f64,
    pub stored: u32,
    pub upkeep: f64,
    pub fuel: f64,
    pub joined: bool,
    /// `[x, y]` per corner of its footprint.
    pub ground: Vec<f32>,
}

#[wasm_bindgen]
impl Sim {
    /// `[most, night, least, capacity, air, noise, fuel]` per plant by kind; see
    /// `sim::world::PlantFacts`.
    pub fn plant_facts() -> Vec<f64> {
        PlantKind::ALL
            .into_iter()
            .map(sim::world::plant_facts)
            .flat_map(|f| {
                [
                    f64::from(f.most),
                    f64::from(f.night),
                    f64::from(f.least),
                    f64::from(f.capacity),
                    f64::from(f.air),
                    f64::from(f.noise),
                    f.fuel as f64,
                ]
            })
            .collect()
    }

    /// The plant or battery whose footprint holds the point.
    pub fn plant_info(&self, x: f32, y: f32) -> Option<PlantView> {
        let p = self.world.plant_info(x, y)?;
        Some(PlantView {
            kind: p.kind as u8,
            output: p.output as f64,
            stored: p.stored,
            upkeep: p.upkeep as f64,
            fuel: p.fuel as f64,
            joined: p.joined,
            ground: p.ground.into_iter().flat_map(|p| [p.0, p.1]).collect(),
        })
    }
}
