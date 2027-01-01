//! The railway (ADR 0118, 0120). Converts types only.

use wasm_bindgen::prelude::*;

use sim::Command;

use crate::Sim;
use crate::budget::BudgetView;

/// One station for the inspector; see `sim::world::RailStationInfo`. `budget` is of the town's trains.
#[wasm_bindgen(getter_with_clone)]
pub struct RailwayView {
    pub state: bool,
    pub joined: bool,
    pub budget: BudgetView,
    pub upkeep: f64,
    pub next: u32,
    pub waiting: u32,
    pub today: u32,
    pub yesterday: u32,
    /// `[x, y]` per corner of its building.
    pub ground: Vec<f32>,
}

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

    /// See `sim::World::write_stations`.
    pub fn rail_stations(&mut self) -> Vec<f32> {
        self.world.write_stations(&mut self.buf);
        self.buf.clone()
    }

    /// Changes whenever a station comes or goes.
    pub fn rail_version(&self) -> u32 {
        self.world.rail_version()
    }

    pub fn place_rail_station(&mut self, x: f32, y: f32) -> bool {
        self.apply(Command::PlaceRailStation { x, y })
    }

    /// See `sim::World::write_rail_station_preview`.
    pub fn rail_station_preview(&mut self, x: f32, y: f32) -> Vec<f32> {
        self.world.write_rail_station_preview(x, y, &mut self.buf);
        self.buf.clone()
    }

    /// The railway station at the point.
    pub fn railway_info(&self, x: f32, y: f32) -> Option<RailwayView> {
        let s = self.world.rail_station_info(x, y)?;
        Some(RailwayView {
            state: s.state,
            joined: s.joined,
            budget: BudgetView {
                units: s.trains,
                min: 0,
                max: s.most,
                upkeep: (i64::from(s.trains) * s.train_upkeep) as f64,
                unit_upkeep: s.train_upkeep as f64,
                jobs: 0,
            },
            upkeep: s.upkeep as f64,
            next: s.next,
            waiting: s.waiting,
            today: s.today,
            yesterday: s.yesterday,
            ground: s.ground.into_iter().flat_map(|p| [p.0, p.1]).collect(),
        })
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
