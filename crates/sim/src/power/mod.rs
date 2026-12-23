//! Power plants and transmission lines (ADR 0041). Only what the player placed is stored here;
//! grids, supply and which buildings are powered are derived from it (`grid`, `world::power`).

pub mod flow;
pub mod forecast;
mod geom;
pub mod grid;
mod kind;

use serde::{Deserialize, Serialize};

use crate::geometry::Point;
pub use geom::Footprint;
pub(crate) use geom::segment_hits_ring;
pub use kind::PlantKind;

pub type PlantId = u32;
pub type LineId = u32;

/// Power everyone shares before any plant's, given to the oldest buildings wherever they stand.
pub const STARTER_POWER: u32 = 150;
/// A plant joins a road whose centreline comes this close to its footprint, metres.
pub const PLANT_REACH: f32 = 12.0;
/// A plant's line terminal stands this far behind its back edge, metres.
pub const TERMINAL_GAP: f32 = 2.0;
/// A coal plant's front edge keeps this far outside the kerb of the road it faces, metres.
pub const COAL_SETBACK: f32 = 1.0;
/// A coal plant snaps to a road whose centreline is this close to the cursor, metres.
pub const COAL_SNAP: f32 = 80.0;
/// A line end joins the plant, road or line end it lies this close to, metres.
pub const LINE_REACH: f32 = 8.0;
/// Shorter lines are refused, metres.
const MIN_LINE: f32 = 4.0;
/// Clock seconds between updates of solar and wind output.
pub const OUTPUT_STEP_S: u64 = 600;

/// What the player built for power. IDs are indices and append-only; removal tombstones.
#[derive(Default, Serialize, Deserialize)]
pub struct Power {
    pub plant_kind: Vec<PlantKind>,
    pub plant_x: Vec<f32>,
    pub plant_y: Vec<f32>,
    /// Unit direction the plant's front faces: toward its road if it stands at one, else +y.
    pub plant_fx: Vec<f32>,
    pub plant_fy: Vec<f32>,
    pub plant_active: Vec<bool>,
    /// What each battery holds, in units for one output step; 0 for plants (ADR 0073). Saved
    /// after the world, so older saves still read.
    #[serde(skip)]
    pub plant_level: Vec<u32>,
    pub line_ax: Vec<f32>,
    pub line_ay: Vec<f32>,
    pub line_bx: Vec<f32>,
    pub line_by: Vec<f32>,
    pub line_active: Vec<bool>,
    /// Bumped on every change.
    pub version: u32,
}

impl Power {
    pub fn active_plants(&self) -> impl Iterator<Item = PlantId> + '_ {
        let on = &self.plant_active;
        (0..on.len()).filter(|&p| on[p]).map(|p| p as PlantId)
    }

    pub fn active_lines(&self) -> impl Iterator<Item = LineId> + '_ {
        let on = &self.line_active;
        (0..on.len()).filter(|&l| on[l]).map(|l| l as LineId)
    }

    pub fn footprint(&self, p: PlantId) -> Footprint {
        let i = p as usize;
        Footprint {
            centre: (self.plant_x[i], self.plant_y[i]),
            front: (self.plant_fx[i], self.plant_fy[i]),
            half: self.plant_kind[i].half_size(),
        }
    }

    /// Where lines join the plant: just behind its back edge, away from its road.
    pub fn terminal(&self, p: PlantId) -> Point {
        self.footprint(p).behind(TERMINAL_GAP)
    }

    /// Footprints by plant ID; `None` for removed plants.
    pub(crate) fn footprints(&self) -> Vec<Option<Footprint>> {
        (0..self.plant_active.len())
            .map(|p| self.plant_active[p].then(|| self.footprint(p as PlantId)))
            .collect()
    }

    /// Ends by line ID; `None` for removed lines.
    pub(crate) fn lines(&self) -> Vec<Option<(Point, Point)>> {
        (0..self.line_active.len())
            .map(|l| self.line_active[l].then(|| self.line(l as LineId)))
            .collect()
    }

    pub(crate) fn line(&self, l: LineId) -> (Point, Point) {
        let i = l as usize;
        (
            (self.line_ax[i], self.line_ay[i]),
            (self.line_bx[i], self.line_by[i]),
        )
    }

    /// The active plant whose footprint, grown by `margin`, contains the point.
    pub fn plant_at(&self, x: f32, y: f32, margin: f32) -> Option<PlantId> {
        self.active_plants()
            .find(|&p| self.footprint(p).contains((x, y), margin))
    }

    pub(crate) fn add_plant(&mut self, kind: PlantKind, at: Footprint) {
        self.plant_kind.push(kind);
        self.plant_x.push(at.centre.0);
        self.plant_y.push(at.centre.1);
        self.plant_fx.push(at.front.0);
        self.plant_fy.push(at.front.1);
        self.plant_active.push(true);
        self.plant_level.push(0);
        self.version = self.version.wrapping_add(1);
    }

    /// Whether a line from `a` to `b` is long enough and duplicates no standing line.
    pub(crate) fn line_fits(&self, a: Point, b: Point) -> bool {
        let same = |l| {
            let (p, q) = self.line(l);
            (p == a && q == b) || (p == b && q == a)
        };
        crate::geometry::dist(a, b) >= MIN_LINE && !self.active_lines().any(same)
    }

    /// Refuses short lines and duplicates of a standing line.
    pub(crate) fn add_line(&mut self, a: Point, b: Point) -> bool {
        if !self.line_fits(a, b) {
            return false;
        }
        self.line_ax.push(a.0);
        self.line_ay.push(a.1);
        self.line_bx.push(b.0);
        self.line_by.push(b.1);
        self.line_active.push(true);
        self.version = self.version.wrapping_add(1);
        true
    }

    pub(crate) fn remove_plant(&mut self, p: PlantId) {
        self.plant_active[p as usize] = false;
        self.plant_level[p as usize] = 0;
        self.version = self.version.wrapping_add(1);
    }

    pub(crate) fn remove_line(&mut self, l: LineId) {
        self.line_active[l as usize] = false;
        self.version = self.version.wrapping_add(1);
    }

    pub(crate) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        mix(self.plant_active.len() as u64);
        for p in 0..self.plant_active.len() {
            mix(self.plant_active[p] as u64 | (self.plant_kind[p] as u64) << 1);
            mix(u64::from(self.plant_x[p].to_bits()) << 32 | u64::from(self.plant_y[p].to_bits()));
            mix(u64::from(self.plant_fx[p].to_bits()) << 32 | u64::from(self.plant_fy[p].to_bits()));
            // Only batteries, so cities without one hash as they did.
            if self.plant_level[p] > 0 {
                mix(u64::from(self.plant_level[p]));
            }
        }
        mix(self.line_active.len() as u64);
        for l in 0..self.line_active.len() {
            let (a, b) = self.line(l as LineId);
            mix(self.line_active[l] as u64);
            mix(u64::from(a.0.to_bits()) << 32 | u64::from(a.1.to_bits()));
            mix(u64::from(b.0.to_bits()) << 32 | u64::from(b.1.to_bits()));
        }
    }

    /// Internal consistency of loaded power (ADR 0033).
    pub(crate) fn check(&self) -> crate::check::Check {
        use crate::check::{finite, lens};
        let plants = self.plant_active.len();
        lens(
            &[
                self.plant_kind.len(),
                self.plant_x.len(),
                self.plant_y.len(),
                self.plant_fx.len(),
                self.plant_fy.len(),
                self.plant_level.len(),
            ],
            plants,
            "plant fields",
        )?;
        let lines = self.line_active.len();
        let ends = [&self.line_ax, &self.line_ay, &self.line_bx, &self.line_by];
        lens(&ends.map(Vec::len), lines, "line fields")?;
        crate::check::ensure(
            (0..plants).all(|p| {
                let on = self.plant_active[p];
                self.plant_level[p] <= if on { self.plant_kind[p].capacity() } else { 0 }
            }),
            "battery levels",
        )?;
        finite(self.plant_x.iter().chain(&self.plant_y), "plant positions")?;
        let unit = |(x, y): (&f32, &f32)| ((x * x + y * y) - 1.0).abs() < 1e-3;
        crate::check::ensure(
            self.plant_fx.iter().zip(&self.plant_fy).all(unit),
            "plant fronts",
        )?;
        finite(ends.into_iter().flatten(), "line ends")
    }
}
