//! Road drafting, grids and class changes: guided previews, quotes and builds.

use sim::Command;
use sim::road::RoadClass;
use wasm_bindgen::prelude::*;

use crate::Sim;

#[wasm_bindgen]
impl Sim {
    /// `[at a, at b]` per segment of `road_segments`; see `World::write_road_mouths`.
    pub fn road_mouths(&mut self) -> Vec<f32> {
        self.world.write_road_mouths(&mut self.buf);
        self.buf.clone()
    }

    /// `[until, from, hands]` per segment of `road_segments`; see `World::write_road_bays`.
    pub fn road_bays(&mut self) -> Vec<f32> {
        self.world.write_road_bays(&mut self.buf);
        self.buf.clone()
    }

    /// A click `[x,y]` or a raw draft: which buildings would go, or why it cannot widen.
    pub fn road_clearance(&mut self, points: &[f32], class: u32) -> Vec<f32> {
        if let Some(class) = self.world.class_of(class) {
            self.world.write_clearance(points, class, &mut self.buf);
            self.buf.clone()
        } else {
            Vec::new()
        }
    }

    /// Guides raw `[x, y, snap]` points (then optionally one float, the snap reach in metres;
    /// `guide::draft_within`) and, if `plan`, previews the road of `class` through
    /// them; see `World::write_road_draft` (ADR 0038, 0048). Unknown classes plan nothing.
    pub fn road_draft(&mut self, points: &[f32], plan: bool, class: u32) -> Vec<f32> {
        let (plan, class) = match self.world.class_of(class) {
            Some(class) => (plan, class),
            None => (false, RoadClass::Street),
        };
        self.world
            .write_road_draft(points, plan, class, &mut self.buf);
        self.buf.clone()
    }

    /// Builds the road through guided raw `[x, y, snap]` points (two, or three for a curve),
    /// optionally followed by the snap reach, as in `road_draft`.
    /// Returns the guided end `[x, y]`, or nothing if refused. `class` is 0 = street,
    /// 1 = main road, 2 = alley; unknown values build nothing.
    pub fn build_draft(&mut self, points: &[f32], class: u32) -> Vec<f32> {
        let Some(class) = self.world.class_of(class) else {
            return Vec::new();
        };
        let Some(cmd) = self.world.draft_command(points, class) else {
            return Vec::new();
        };
        let end = match cmd {
            Command::BuildRoad { bx, by, .. } | Command::BuildCurve { bx, by, .. } => vec![bx, by],
            _ => Vec::new(),
        };
        if self.apply(cmd) { end } else { Vec::new() }
    }

    /// What `build_draft` would charge in dollars (ADR 0036), or undefined if it would be
    /// refused for its shape. Unknown classes cost nothing to quote and build nothing.
    pub fn draft_cost(&self, points: &[f32], class: u32) -> Option<f64> {
        let class = self.world.class_of(class)?;
        Some(self.world.draft_cost(points, class)? as f64)
    }

    /// How much less that is than on untouched land, for the old lanes, field edges and crossings the road
    /// runs along (ADR 0113).
    pub fn draft_saving(&self, points: &[f32], class: u32) -> f64 {
        let class = self.world.class_of(class);
        class.map_or(0.0, |c| self.world.draft_saving(points, c) as f64)
    }

    /// Buildings a one-way road through these points would cut off by car: how many, then
    /// `[n, x0, y0, …]` per road they stand on; empty = nobody.
    pub fn draft_cut_off(&mut self, points: &[f32], class: u32) -> Vec<f32> {
        match self.world.class_of(class) {
            Some(class) => self.world.write_draft_cut_off(points, class, &mut self.buf),
            None => self.buf.clear(),
        }
        self.buf.clone()
    }

    /// The same for `set_road_class`.
    pub fn class_cut_off(&mut self, x: f32, y: f32, class: u32) -> Vec<f32> {
        match self.world.class_of(class) {
            Some(class) => self.world.write_class_cut_off(x, y, class, &mut self.buf),
            None => self.buf.clear(),
        }
        self.buf.clone()
    }

    /// Whether the city can pay `cost` dollars now; see `World::can_afford`.
    pub fn can_afford(&self, cost: f64) -> bool {
        self.world.can_afford(cost as i64)
    }

    /// Gives the road nearest the point `class` in place (ADR 0050). Unknown classes change
    /// nothing.
    pub fn set_road_class(&mut self, x: f32, y: f32, class: u32) -> bool {
        let Some(class) = self.world.class_of(class) else {
            return false;
        };
        self.apply(Command::SetRoadClass { x, y, class })
    }

    /// `[x, y]` per centreline sample of the road `set_road_class` would change, or empty.
    pub fn class_preview(&mut self, x: f32, y: f32, class: u32) -> Vec<f32> {
        match self.world.class_of(class) {
            Some(class) => self.world.write_class_preview(x, y, class, &mut self.buf),
            None => self.buf.clear(),
        }
        self.buf.clone()
    }

    /// The class that road has now, or undefined if nothing would change.
    pub fn class_from(&self, x: f32, y: f32, class: u32) -> Option<u32> {
        let class = self.world.class_of(class)?;
        Some(self.world.class_from(x, y, class)?.code())
    }

    /// What `set_road_class` would charge in dollars, or undefined if it would change nothing.
    pub fn class_cost(&self, x: f32, y: f32, class: u32) -> Option<f64> {
        let class = self.world.class_of(class)?;
        Some(self.world.class_cost(x, y, class)? as f64)
    }

    /// Guides a grid's first edge, two raw `[x, y, snap]` points and an optional snap reach as
    /// in `road_draft`, and previews the grid of
    /// `cell`-metre blocks reaching `cursor` (`[x, y]`, or empty while the edge is drawn); see
    /// `World::write_grid_draft` (ADR 0049). Unknown classes plan nothing.
    pub fn grid_draft(
        &mut self,
        points: &[f32],
        cursor: &[f32],
        cell: f32,
        class: u32,
    ) -> Vec<f32> {
        let class = self.world.class_of(class).unwrap_or(RoadClass::Alley);
        self.world
            .write_grid_draft(points, cursor_of(cursor), cell, class, &mut self.buf);
        self.buf.clone()
    }

    /// Builds the grid `grid_draft` previews; false if refused. Unknown classes build nothing.
    pub fn build_grid_draft(
        &mut self,
        points: &[f32],
        cursor: &[f32],
        cell: f32,
        class: u32,
    ) -> bool {
        let Some(class) = self.world.class_of(class) else {
            return false;
        };
        let cmd = self
            .world
            .grid_command(points, cursor_of(cursor), cell, class);
        cmd.is_some_and(|cmd| self.apply(cmd))
    }

    /// Raw `[x, y, 0]` draft points for a road parallel to the one nearest `(x, y)` at `offset`
    /// metres on the cursor's side; empty if no road is in reach.
    pub fn parallel_points(&self, x: f32, y: f32, offset: f32) -> Vec<f32> {
        self.world.parallel_draft_points(x, y, offset)
    }

    /// Previews an organic preset (`kind`: 0 = cul-de-sac, 1 = crescent) through guided raw
    /// `[x, y, snap]` points (plus optional reach); writes `[cost, length, n, ...segments]`.
    pub fn preset_draft(&mut self, kind: u32, points: &[f32], class: u32) -> Vec<f32> {
        match self.world.class_of(class) {
            Some(class) => self
                .world
                .write_preset_draft(kind, points, class, &mut self.buf),
            None => self.buf.clear(),
        }
        self.buf.clone()
    }

    /// Builds the organic preset `preset_draft` previews as one chained curve undo step.
    pub fn build_preset_draft(&mut self, kind: u32, points: &[f32], class: u32) -> bool {
        let Some(class) = self.world.class_of(class) else {
            return false;
        };
        let Some(cmds) = self.world.preset_commands(kind, points, class) else {
            return false;
        };
        cmds.into_iter().all(|cmd| self.apply(cmd))
    }
}

fn cursor_of(cursor: &[f32]) -> Option<(f32, f32)> {
    match *cursor {
        [x, y] => Some((x, y)),
        _ => None,
    }
}
