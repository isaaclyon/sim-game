//! Service budgets (ADR 0056): type conversion only, like the rest of this crate.

use sim::Command;
use sim::world::{Budget, MAX_UNITS, MIN_UNITS};
use wasm_bindgen::prelude::*;

use crate::Sim;

/// What a fire station or school is given, in trucks or classes, and what that costs in dollars
/// per clock hour.
#[wasm_bindgen]
#[derive(Clone, Copy)]
pub struct BudgetView {
    pub units: u32,
    pub min: u32,
    pub max: u32,
    pub upkeep: f64,
    pub unit_upkeep: f64,
    pub jobs: u32,
}

impl From<Budget> for BudgetView {
    fn from(b: Budget) -> Self {
        Self {
            units: b.units,
            min: MIN_UNITS,
            max: MAX_UNITS,
            upkeep: b.upkeep as f64,
            unit_upkeep: b.unit_upkeep as f64,
            jobs: b.jobs,
        }
    }
}

/// One fire station for the inspector; see `sim::world::StationInfo`.
#[wasm_bindgen(getter_with_clone)]
pub struct StationView {
    pub budget: BudgetView,
    pub home: u32,
    pub out: u32,
    pub nearest: u32,
    /// `[x, y]` per corner of its site.
    pub ground: Vec<f32>,
}

#[wasm_bindgen]
impl Sim {
    /// Gives the station or school at the point this many units; false if refused.
    pub fn set_units(&mut self, x: f32, y: f32, units: u32) -> bool {
        self.apply(Command::SetUnits { x, y, units })
    }

    /// The fire station whose site holds the point.
    pub fn station_info(&self, x: f32, y: f32) -> Option<StationView> {
        let s = self.world.station_info(x, y)?;
        Some(StationView {
            budget: s.budget.into(),
            home: s.home,
            out: s.out,
            nearest: s.nearest,
            ground: s.ground.into_iter().flat_map(|p| [p.0, p.1]).collect(),
        })
    }
}
