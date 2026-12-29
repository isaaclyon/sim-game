//! World-side organic road drafts: parallel offsets, cul-de-sacs and crescents.

use super::{Command, World, money, short_blocks};
use crate::geometry::Shape;
use crate::organic;
use crate::road::{NodeId, RoadClass};
use crate::snap::{self, Join};
use crate::world::sites::Ground;

/// Preset kind codes shared with WASM / frontend.
pub const PRESET_CULDESAC: u32 = 0;
pub const PRESET_CRESCENT: u32 = 1;

impl World {
    /// Raw `[x, y, 0]` draft points for a road parallel to the one nearest `(x, y)` at
    /// `offset` metres on the cursor's side; empty if no road is in reach.
    pub fn parallel_draft_points(&self, x: f32, y: f32, offset: f32) -> Vec<f32> {
        let Some(shape) = organic::parallel_shape(&self.roads, (x, y), offset) else {
            return Vec::new();
        };
        match shape.control {
            None => vec![shape.a.0, shape.a.1, 0.0, shape.b.0, shape.b.1, 0.0],
            Some(c) => vec![
                shape.a.0, shape.a.1, 0.0, c.0, c.1, 0.0, shape.b.0, shape.b.1, 0.0,
            ],
        }
    }

    fn preset_shapes(&self, kind: u32, raw: &[f32]) -> Vec<Shape> {
        let d = self.draft(raw);
        let [a, b] = d.points[..] else {
            return Vec::new();
        };
        match kind {
            PRESET_CULDESAC => organic::culdesac_shapes(a, b),
            PRESET_CRESCENT => organic::crescent_shapes(&self.roads, a, b),
            _ => Vec::new(),
        }
    }

    /// Plans all legs of an organic preset (`kind`: 0 = cul-de-sac, 1 = crescent) on a scratch
    /// copy of the road network, writing `[cost, length, seg_count, ...segments]` where each
    /// segment is `[ax, ay, a_join, bx, by, b_join]`. `cost` is NaN when refused.
    pub fn write_preset_draft(&self, kind: u32, raw: &[f32], class: RoadClass, out: &mut Vec<f32>) {
        out.clear();
        let Some((cost, length, segments)) = self.plan_preset(kind, raw, class) else {
            out.extend([f32::NAN, 0.0, 0.0]);
            return;
        };
        out.extend([cost as f32, length, segments.len() as f32]);
        out.extend(segments.into_iter().flatten());
    }

    /// Commands that build the organic preset as one chained curve undo step, or None if
    /// refused for geometry, era, land, sites or money.
    pub fn preset_commands(
        &self,
        kind: u32,
        raw: &[f32],
        class: RoadClass,
    ) -> Option<Vec<Command>> {
        let (cost, _, _) = self.plan_preset(kind, raw, class)?;
        if !self.can_afford(cost) {
            return None;
        }
        let shapes = self.preset_shapes(kind, raw);
        let mut cmds = Vec::with_capacity(shapes.len());
        for (i, s) in shapes.into_iter().enumerate() {
            let c = s
                .control
                .unwrap_or(((s.a.0 + s.b.0) * 0.5, (s.a.1 + s.b.1) * 0.5));
            cmds.push(Command::BuildCurve {
                ax: s.a.0,
                ay: s.a.1,
                cx: c.0,
                cy: c.1,
                bx: s.b.0,
                by: s.b.1,
                class,
                chain: i > 0,
            });
        }
        Some(cmds)
    }

    fn plan_preset(
        &self,
        kind: u32,
        raw: &[f32],
        class: RoadClass,
    ) -> Option<(i64, f32, Vec<[f32; 6]>)> {
        if !self.allows_road(class) || class == RoadClass::Alley {
            return None;
        }
        let shapes = self.preset_shapes(kind, raw);
        if shapes.is_empty() {
            return None;
        }
        let sites = self.sites();
        let mut scratch = self.roads.clone();
        let old_nodes = self.roads.node_count() as NodeId;
        let mut total_cost = 0i64;
        let mut total_len = 0.0f32;
        let mut segments = Vec::new();
        for shape in shapes {
            let plan = snap::plan(&scratch, shape, Some(class))?;
            if self.land.refuses(&scratch, &plan).is_some() {
                return None;
            }
            if !sites.under(&Ground::of(&scratch, &plan, class)).is_empty() {
                return None;
            }
            total_cost += money::plan_cost(&scratch, &self.land, &plan, class, self.era);
            let code = |join: Join| match join {
                Join::New => 0.0,
                Join::Split(_) => 2.0,
                Join::Node(n) if n < old_nodes => 1.0,
                Join::Node(_) => 0.0,
            };
            for (leg, [a_join, b_join]) in plan.new_legs(&scratch) {
                total_len += leg.lengths().last().copied().unwrap_or(0.0);
                let chords: Vec<_> = leg.segments().collect();
                let last = chords.len().saturating_sub(1);
                for (i, (_, p, _, q)) in chords.into_iter().enumerate() {
                    let aj = if i == 0 { code(a_join) } else { -1.0 };
                    let bj = if i == last { code(b_join) } else { -1.0 };
                    segments.push([p.0, p.1, aj, q.0, q.1, bj]);
                }
            }
            snap::apply(&mut scratch, &plan, class, |_, _| {});
        }
        if segments.is_empty() {
            return None;
        }
        if (class.is_broad() || self.roads.has_wide())
            && !short_blocks::after(&self.roads, &mut scratch).is_empty()
        {
            return None;
        }
        Some((total_cost, total_len, segments))
    }
}
