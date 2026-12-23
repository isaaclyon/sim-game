//! What the frontend draws for power, and the previews of power tools. Read-only.

use super::super::World;
use super::super::money::line_cost;
use super::End;
use crate::geometry::dist;
use crate::power::{Footprint, PlantKind};

/// Floats per plant in `write_plant_snapshot`.
pub const PLANT_STRIDE: usize = 11;

impl World {
    /// Changes whenever plants, lines, grids or the allocation may have changed.
    pub fn power_version(&self) -> u32 {
        self.power_cache.version
    }

    /// `[kind, x, y, half_size, front_x, front_y, terminal_x, terminal_y, output, grid,
    /// charge]` per active plant in ID order, not indexed by ID. Kind is `PlantKind`; the front
    /// is the unit direction the plant faces (toward its road if it stands at one); the terminal
    /// is where lines join it; output is what it gives now, below 0 for a battery that charges;
    /// charge is how full a battery is, 0 to 1.
    pub fn write_plant_snapshot(&self, out: &mut Vec<f32>) {
        out.clear();
        let c = &self.power_cache;
        let flows = self.plant_flows();
        for p in self.power.active_plants() {
            let i = p as usize;
            let kind = self.power.plant_kind[i];
            let at = self.power.footprint(p);
            let terminal = self.power.terminal(p);
            out.extend([
                kind as u8 as f32,
                at.centre.0,
                at.centre.1,
                at.half,
                at.front.0,
                at.front.1,
                terminal.0,
                terminal.1,
                flows.get(i).copied().unwrap_or(0) as f32,
                c.grids.piece.get(i).copied().unwrap_or(u32::MAX) as f32,
                self.power.plant_level[i] as f32 / kind.capacity().max(1) as f32,
            ]);
        }
    }

    /// `[ax, ay, bx, by]` per active transmission line in ID order.
    pub fn write_line_snapshot(&self, out: &mut Vec<f32>) {
        out.clear();
        for l in self.power.active_lines() {
            let (a, b) = self.power.line(l);
            out.extend([a.0, a.1, b.0, b.1]);
        }
    }

    /// `[x, y, height, grid, powered, n, x0, y0, …]` per active building in ID order: its
    /// footprint's mean point, its height, its grid (-1 when its road is gone), 1 or 0, then
    /// its lot's outline (see `push_lot`).
    pub fn write_power_buildings(&self, out: &mut Vec<f32>) {
        out.clear();
        let c = &self.power_cache;
        for b in self.buildings.active_buildings() {
            let i = b as usize;
            let (x, y) = self.building_centre(b);
            let grid = c.grid.get(i).copied().unwrap_or(u32::MAX);
            out.extend([
                x,
                y,
                self.buildings.height[i],
                if grid == u32::MAX { -1.0 } else { grid as f32 },
                f32::from(u8::from(self.building_powered(b))),
            ]);
            self.push_lot(b, out);
        }
    }

    /// `[n, x0, y0, …]`: the outline of the lot `b` stands on, n = 0 when it has none (a school).
    pub(in crate::world) fn push_lot(&self, b: crate::building::BuildingId, out: &mut Vec<f32>) {
        let lot = self.buildings.lot[b as usize];
        if lot == crate::building::NO_LOT {
            out.push(0.0);
            return;
        }
        let ring = self.lots.outline(lot);
        out.push(ring.len() as f32);
        out.extend(ring.iter().flat_map(|p| [p.0, p.1]));
    }

    /// The mean point of a building's footprint, where markers stand.
    pub(in crate::world) fn building_centre(&self, b: crate::building::BuildingId) -> (f32, f32) {
        let ring = self.buildings.footprint(b);
        let n = ring.len().max(1) as f32;
        let (sx, sy) = ring.iter().fold((0.0, 0.0), |(x, y), p| (x + p.0, y + p.1));
        (sx / n, sy / n)
    }

    /// `[ok, affordable, x0, y0, …]` (see `push_placement`) for a plant of `kind` asked for
    /// here, then the footprint it would take (`plant_spot`, snapped beside a road if it needs one)
    /// as a closed ring. Empty off the map or before the kind's era.
    pub fn write_plant_preview(&self, kind: PlantKind, x: f32, y: f32, out: &mut Vec<f32>) {
        out.clear();
        let Some(at) = self
            .plant_spot(kind, x, y)
            .filter(|_| self.allows_plant(kind))
        else {
            return;
        };
        let fits = self.plant_fits(kind, x, y);
        self.push_placement(fits, crate::world::plant_price(kind).0, out);
        push_ring(at, out);
    }

    /// `[ax, ay, a_join, bx, by, b_join, length, cost, affordable]` for the line `BuildLine` would build, join 1 where an
    /// end meets a line, plant or road and 0 where it stands free, then its length in metres,
    /// what it costs and 1 if the city can pay, else 0; empty if refused for its place.
    pub fn write_line_preview(&self, ax: f32, ay: f32, bx: f32, by: f32, out: &mut Vec<f32>) {
        out.clear();
        if let Some(ends) = self.plan_line(ax, ay, bx, by) {
            for (p, end) in ends {
                out.extend([p.0, p.1, f32::from(u8::from(end == End::Joined))]);
            }
            let metres = dist(ends[0].0, ends[1].0);
            let cost = line_cost(metres);
            let affordable = f32::from(u8::from(self.can_afford(cost)));
            out.extend([metres, cost as f32, affordable]);
        }
    }

    /// Like `write_bulldoze_preview` for a plant (its closed outline) or line (its two ends)
    /// under the point. False when there is none, so a road may be the target.
    pub(in crate::world) fn write_power_bulldoze(
        &self,
        x: f32,
        y: f32,
        out: &mut Vec<f32>,
    ) -> bool {
        match self.power_target(x, y) {
            Some(Ok(p)) => {
                push_ring(self.power.footprint(p), out);
            }
            Some(Err(l)) => {
                let (a, b) = self.power.line(l);
                out.extend([a.0, a.1, b.0, b.1]);
            }
            None => return false,
        }
        true
    }
}

/// The footprint's corners as a closed `[x, y]` ring.
fn push_ring(at: Footprint, out: &mut Vec<f32>) {
    let ring = at.ring();
    for p in ring.iter().chain(&ring[..1]) {
        out.extend([p.0, p.1]);
    }
}
