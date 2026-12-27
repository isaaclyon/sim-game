//! Buses (ADR 0069): type conversion only, like the rest of this crate.

use sim::Command;
use sim::world::Fare;
use wasm_bindgen::prelude::*;

use crate::Sim;
use crate::budget::BudgetView;

/// One bus line for the inspector; see `sim::world::LineInfo`.
#[wasm_bindgen]
#[derive(Clone, Copy)]
pub struct LineView {
    pub line: u32,
    pub budget: BudgetView,
    pub stops: u32,
    pub looping: bool,
    pub runs: bool,
    pub round: f32,
    pub every: f32,
    pub waiting: u32,
    pub aboard: u32,
    pub today: u32,
    pub yesterday: u32,
    pub fare: u8,
    pub fares: f64,
    pub x: f32,
    pub y: f32,
}

#[wasm_bindgen]
impl Sim {
    pub fn place_crosswalk(&mut self, x: f32, y: f32) -> bool {
        self.apply(Command::PlaceCrosswalk { x, y })
    }
    pub fn crosswalk_preview(&self, x: f32, y: f32) -> Vec<f32> {
        self.world.crosswalk_preview(x, y)
    }
    pub fn crosswalk_price(&self) -> Vec<i32> {
        self.world.crosswalk_price().to_vec()
    }
    pub fn crosswalk_snapshot(&self) -> Vec<f32> {
        self.world.crosswalk_snapshot()
    }
    /// Adds a stop to the end of `line`, beside the nearest road. False if refused.
    pub fn place_stop(&mut self, line: u32, x: f32, y: f32) -> bool {
        self.apply(self.world.stop_command(line, x, y))
    }

    pub fn place_via(&mut self, line: u32, x: f32, y: f32) -> bool {
        self.apply(Command::PlaceVia { line, x, y })
    }
    pub fn first_stop_at(&self, line: u32, x: f32, y: f32) -> bool {
        self.world.first_stop_at(line, x, y)
    }
    pub fn bus_vias(&mut self) -> Vec<f32> {
        self.world.write_bus_vias(&mut self.buf);
        self.buf.clone()
    }

    /// See `World::write_stop_preview`.
    pub fn stop_preview(&mut self, line: u32, x: f32, y: f32, via: bool) -> Vec<f32> {
        self.world
            .write_stop_preview(line, x, y, via, &mut self.buf);
        self.buf.clone()
    }

    /// Sets what a ride costs on every line, by `Fare` code; false if refused.
    pub fn set_fare(&mut self, fare: u8) -> bool {
        Fare::from_u8(fare).is_some_and(|fare| self.apply(Command::SetFare { fare }))
    }

    /// Dollars a ride, per `Fare` code.
    pub fn fare_prices() -> Vec<u32> {
        Fare::ALL.map(|f| f.dollars() as u32).to_vec()
    }

    /// The number a new line gets.
    pub fn free_line(&self) -> u32 {
        self.world.free_line()
    }

    /// The line of the bus stop at the point.
    pub fn line_at(&self, x: f32, y: f32) -> Option<u32> {
        self.world.line_at(x, y)
    }

    /// The line of the bus in agent slot `agent`.
    pub fn bus_line(&self, agent: u32) -> Option<u32> {
        self.world.bus_info(agent).map(|b| b.0)
    }

    pub fn transit_version(&self) -> u32 {
        self.world.transit.version
    }

    /// `[x, y, front_x, front_y, line]` per stop; see `World::write_bus_stops`.
    pub fn bus_stops(&mut self) -> Vec<f32> {
        self.world.write_bus_stops(&mut self.buf);
        self.buf.clone()
    }

    /// `[line, n, x0, y0, …]` per round trip, including drafts; see `World::write_bus_routes`.
    pub fn bus_routes(&mut self) -> Vec<f32> {
        self.world.write_bus_routes(&mut self.buf);
        self.buf.clone()
    }

    pub fn line_info(&self, line: u32) -> Option<LineView> {
        let l = self.world.line_info(line)?;
        Some(LineView {
            line: l.line,
            budget: l.budget.into(),
            stops: l.stops,
            looping: l.looping,
            runs: l.runs,
            round: l.round,
            every: l.every,
            waiting: l.waiting,
            aboard: l.aboard,
            today: l.today,
            yesterday: l.yesterday,
            fare: l.fare as u8,
            fares: l.fares as f64,
            x: l.at.0,
            y: l.at.1,
        })
    }
}
