//! The grid tool's world side: the command from raw input, previews and the build.

use super::{GridPlan, Lattice, MAX_BLOCKS, plan};
use crate::geometry::dist;
use crate::road::RoadClass;
use crate::world::{Command, World};

/// What a `BuildGrid` would build, for tests and tools. Changes nothing.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct GridPreview {
    /// `[ax, ay, a_join, bx, by, b_join]` per new leg; join 0 = new end, 1 = existing node,
    /// 2 = splits a road.
    pub roads: Vec<[f32; 6]>,
    /// `[ax, ay, bx, by]` per lattice edge left out.
    pub dropped: Vec<[f32; 4]>,
    /// The first placed piece edges were left out for and every such footprint, as
    /// `World::write_clearance`; empty without one (ADR 0085).
    pub clearance: Vec<f32>,
    /// The buildings and crossings its roads would demolish, `[count, n, x0, y0, …]`; empty for none.
    pub lost: Vec<f32>,
    /// Dollars, None when nothing would be built.
    pub cost: Option<i64>,
    /// Dollars saved along old lanes and field edges (ADR 0113).
    pub saved: i64,
}

/// The lattice and class of a `BuildGrid` the sim accepts; None for any other command, an
/// alley grid or numbers out of range.
fn lattice_of(cmd: &Command) -> Option<(Lattice, RoadClass)> {
    let &Command::BuildGrid {
        ox,
        oy,
        ux,
        uy,
        cell,
        cols,
        rows,
        class,
        bend,
    } = cmd
    else {
        return None;
    };
    let lattice = Lattice {
        origin: (ox, oy),
        axis: (ux, uy),
        cell,
        cols,
        rows,
        bend,
    };
    (lattice.valid() && class != RoadClass::Alley).then_some((lattice, class))
}

impl World {
    /// The `BuildGrid` for the first edge's two raw `[x, y, snap]` points, guided as a road's
    /// (ADR 0038), and the area `cursor`, rounded to whole blocks of `cell` metres, at least
    /// one and at most `MAX_BLOCKS` each way. Without a cursor, the edge's end stands in.
    /// None if the points are not an edge, `cell` is out of range or the era has not unlocked
    /// `class` (ADR 0059).
    pub fn grid_command(
        &self,
        raw: &[f32],
        cursor: Option<(f32, f32)>,
        cell: f32,
        class: RoadClass,
    ) -> Option<Command> {
        if !self.allows_road(class) {
            return None;
        }
        let [o, e] = self.draft(raw).points[..] else {
            return None;
        };
        let len = dist(o, e);
        if !len.is_finite() || len < 1e-3 || !(super::MIN_CELL..=super::MAX_CELL).contains(&cell) {
            return None;
        }
        let (ux, uy) = ((e.0 - o.0) / len, (e.1 - o.1) / len);
        let c = cursor.unwrap_or(e);
        let w = (c.0 - o.0, c.1 - o.1);
        let blocks = |along: f32| {
            let n = (along / cell)
                .round()
                .clamp(-MAX_BLOCKS as f32, MAX_BLOCKS as f32) as i32;
            match n {
                0 if along < 0.0 => -1,
                0 => 1,
                n => n,
            }
        };
        if !w.0.is_finite() || !w.1.is_finite() {
            return None;
        }
        Some(Command::BuildGrid {
            ox: o.0,
            oy: o.1,
            ux,
            uy,
            cell,
            cols: blocks(w.0 * ux + w.1 * uy),
            rows: blocks(w.1 * ux - w.0 * uy),
            class,
            bend: raw[2] as u8 & crate::guide::GUIDES != 0 && !self.land.past.is_empty(),
        })
    }

    fn plan_grid(&self, lattice: &Lattice, class: RoadClass) -> GridPlan {
        let sites = self.sites();
        plan(&self.roads, &self.land, lattice, class, self.era, &sites)
    }

    /// What `cmd`, a `BuildGrid`, would build (ADR 0049); None if it would be refused for its
    /// numbers or class (not for money). Changes nothing.
    pub fn grid_preview(&self, cmd: &Command) -> Option<GridPreview> {
        let (lattice, class) = lattice_of(cmd)?;
        let p = self.plan_grid(&lattice, class);
        let mut clearance = Vec::new();
        p.in_the_way.write(&mut clearance);
        let mut lost = Vec::new();
        let (lots, crosswalks) = self.preview_recut(&p.plans, class);
        let ground = self.ground_for(&p.plans, class);
        self.write_losses(
            |ring| ground.hits(ring),
            |l| lots.as_ref().is_some_and(|lots| lots.contains(&l)),
            &mut lost,
        );
        for p in crosswalks {
            crate::world::crosswalk::write_loss(&mut lost, p);
        }
        Some(GridPreview {
            clearance,
            lost,
            cost: (!p.plans.is_empty()).then_some(p.cost),
            saved: p.saved,
            roads: p.roads,
            dropped: p.dropped,
        })
    }

    /// Guides the first edge and writes `[n, m, length, angle, k, cols, rows, cost, r, l, g, saved]`, then
    /// `[x, y]` per guided point, `[x0, y0, x1, y1]` per guide line, `[x, y, rx, ry, dx, dy]`
    /// per angle mark (the edge's start, then its end), `[ax, ay, a_join, bx, by, b_join]` per
    /// new leg, `[ax, ay, bx, by]` per left-out lattice edge (`l` of them), the
    /// preview's `lost` (`g` floats) and its `clearance` to the end. Cols and rows are 0
    /// and cost NaN when nothing is planned. Changes nothing.
    pub fn write_grid_draft(
        &self,
        raw: &[f32],
        cursor: Option<(f32, f32)>,
        cell: f32,
        class: RoadClass,
        out: &mut Vec<f32>,
    ) {
        out.clear();
        let d = self.draft(raw);
        let marks: Vec<_> = d.start_mark.into_iter().chain(d.end_mark).collect();
        let cmd = self.grid_command(raw, cursor, cell, class);
        let (cols, rows) = match cmd {
            Some(Command::BuildGrid { cols, rows, .. }) => (cols, rows),
            _ => (0, 0),
        };
        let preview = cmd.and_then(|c| self.grid_preview(&c));
        let p = preview.unwrap_or_default();
        out.extend([
            d.points.len() as f32,
            d.lines.len() as f32,
            d.length,
            d.angle,
            marks.len() as f32,
            cols as f32,
            rows as f32,
            p.cost.map_or(f32::NAN, |c| c as f32),
            p.roads.len() as f32,
            p.dropped.len() as f32,
            p.lost.len() as f32,
            p.saved as f32,
        ]);
        out.extend(d.points.iter().flat_map(|p| [p.0, p.1]));
        out.extend(d.lines.iter().flatten());
        out.extend(marks.iter().flatten());
        out.extend(p.roads.iter().flatten());
        out.extend(p.dropped.iter().flatten());
        out.extend(p.lost);
        out.extend(p.clearance);
    }

    /// Builds `cmd`, a `BuildGrid`, all or nothing: refused for its numbers or class, when
    /// nothing would be built, or when the city cannot pay for all of it (ADR 0036, 0049).
    pub(in crate::world) fn build_grid(&mut self, cmd: &Command) -> bool {
        let Some((lattice, class)) = lattice_of(cmd) else {
            return false;
        };
        let GridPlan { plans, cost, .. } = self.plan_grid(&lattice, class);
        self.build_plans(plans, cost, class)
    }
}
