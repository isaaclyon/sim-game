//! Undo and redo (ADR 0051): type conversion only, like the rest of this crate.

use sim::Command;
use sim::power::PlantKind;
use sim::water::WaterKind;
use sim::world::{SchoolKind, StepKind};
use wasm_bindgen::prelude::*;

use crate::Sim;

/// What the undo and redo buttons show; see `sim::HistoryView`. Kinds are names the frontend
/// labels: road, curve, grid, quarter, class, bulldoze, coal, solar, wind, gas, geothermal, nuclear, battery, line, pump, tower, station, primary, high, park, stop, via, zone, unzone.
#[wasm_bindgen(getter_with_clone)]
pub struct HistoryView {
    pub undo: Option<String>,
    pub redo: Option<String>,
    pub undo_refund: Option<f64>,
    pub redo_cost: Option<f64>,
    pub redo_affordable: bool,
}

fn name(kind: StepKind) -> String {
    match kind {
        StepKind::Road => "road",
        StepKind::Curve => "curve",
        StepKind::Grid => "grid",
        StepKind::Quarter => "quarter",
        StepKind::Class => "class",
        StepKind::Bulldoze => "bulldoze",
        StepKind::Plant(PlantKind::Coal) => "coal",
        StepKind::Plant(PlantKind::Solar) => "solar",
        StepKind::Plant(PlantKind::Wind) => "wind",
        StepKind::Plant(PlantKind::Gas) => "gas",
        StepKind::Plant(PlantKind::Geothermal) => "geothermal",
        StepKind::Plant(PlantKind::Nuclear) => "nuclear",
        StepKind::Plant(PlantKind::Battery) => "battery",
        StepKind::Line => "line",
        StepKind::Water(WaterKind::Pump) => "pump",
        StepKind::Water(WaterKind::Tower) => "tower",
        StepKind::Crosswalk => "crosswalk",
        StepKind::Stop => "stop",
        StepKind::Via => "via",
        StepKind::Park(_) => "park",
        StepKind::Garage(sim::world::GarageKind::SurfaceLot) => "parkingLot",
        StepKind::Garage(sim::world::GarageKind::Garage) => "parkingGarage",
        StepKind::Station => "station",
        StepKind::RailStation => "railStation",
        StepKind::School(SchoolKind::Primary) => "primary",
        StepKind::School(SchoolKind::High) => "high",
        StepKind::Zone => "zone",
        StepKind::Unzone => "unzone",
    }
    .to_owned()
}

#[wasm_bindgen]
impl Sim {
    /// Takes back the newest undoable edit; false if there is none or it no longer fits.
    pub fn undo(&mut self) -> bool {
        self.apply(Command::Undo)
    }

    /// Makes the newest undone edit again; false if there is none, it no longer fits or the
    /// city cannot pay.
    pub fn redo(&mut self) -> bool {
        self.apply(Command::Redo)
    }

    pub fn history_view(&self) -> HistoryView {
        let v = self.world.history_view();
        HistoryView {
            undo: v.undo.map(name),
            redo: v.redo.map(name),
            undo_refund: v.undo_refund.map(|d| d as f64),
            redo_cost: v.redo_cost.map(|d| d as f64),
            redo_affordable: v.redo_affordable,
        }
    }

    /// `[ok, remove_floats, restore_floats, zone_floats, closing_floats, remove…, restore…, zones…,
    /// closing…, clearance…]`: whether undo (or `redo`) would succeed, how
    /// many floats of removed records follow, then the removed and restored records, each
    /// `[n, x0, y0, …]`; see `World::write_history_preview`, and `write_zone_history_preview` for
    /// `zones` and `closing`.
    pub fn history_preview(&mut self, redo: bool) -> Vec<f32> {
        let mut restore = Vec::new();
        let mut clearance = Vec::new();
        let ok =
            self.world
                .write_history_preview(redo, &mut self.buf, &mut restore, &mut clearance);
        let (mut zones, mut closing) = (Vec::new(), Vec::new());
        (self.world).write_zone_history_preview(redo, &mut zones, &mut closing);
        let mut out = vec![f32::from(u8::from(ok))];
        let lists = [&self.buf, &restore, &zones, &closing];
        out.extend(lists.map(|l| l.len() as f32));
        for list in lists {
            out.extend(list);
        }
        out.extend(clearance);
        out
    }
}
