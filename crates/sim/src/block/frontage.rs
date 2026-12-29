//! The strips of a block grouped by the street side they face, for zoning by side or by lot
//! (ADR 0083). They are the strips lots are cut from (ADR 0018), so nothing zoned by them can
//! leave a lot across two zones.

use std::collections::BTreeMap;

use super::lots::CutSite;
use super::{Blocks, Cell, LOT_REACH, contains_rect};
use crate::geometry::{Point, dist, lerp, project};
use crate::poly;
use crate::road::LaneId;

/// One strip of land along a road.
pub(crate) struct Front {
    /// The street side it faces: the lowest lane of a run of lanes round the block without a
    /// corner.
    pub side: LaneId,
    pub outline: Vec<Point>,
    /// Zone cells, ascending; no two strips share one.
    pub cells: Vec<u32>,
    /// Cells in reach of a street but in no strip, as in the middle of a tight curve, where
    /// this strip is the nearest. Nothing builds there.
    pub beyond: Vec<u32>,
}

/// What can be zoned in a block, kept until the roads or lots change.
pub(crate) struct Ground {
    /// Every cell off the roads and out of the river.
    pub cells: Vec<Cell>,
    pub fronts: Vec<Front>,
    /// The version of the lots it was worked out round.
    lots: u32,
}

impl Ground {
    /// The strip under `p`; with `near`, else the nearest one.
    pub(crate) fn front_at(&self, p: Point, near: bool) -> Option<usize> {
        let under = self
            .fronts
            .iter()
            .position(|f| poly::contains(&f.outline, p));
        if under.is_some() || !near {
            return under;
        }
        let away = |f: &Front| {
            let n = f.outline.len();
            (0..n)
                .map(|k| {
                    let (a, b) = (f.outline[k], f.outline[(k + 1) % n]);
                    dist(lerp(a, b, project(a, b, p)), p)
                })
                .fold(f32::MAX, f32::min)
        };
        (0..self.fronts.len()).min_by(|&i, &j| {
            let (a, b) = (away(&self.fronts[i]), away(&self.fronts[j]));
            a.total_cmp(&b).then(i.cmp(&j))
        })
    }
}

impl Blocks {
    /// Works block `i`'s ground out, unless it is known already.
    pub(crate) fn survey(&mut self, i: usize, site: CutSite) {
        let (grid, land) = (site.zones, site.land);
        if (self.ground.get(&i)).is_some_and(|g| g.lots == site.lots.version) {
            return;
        }
        let mut cells = self.cells(i, grid);
        cells.retain(|c| !land.unbuildable(c.at));
        let sides = self.sides(i);
        let roads = self.roads_near(self.rect[i]);
        let fronts: Vec<Front> = self
            .pieces(i, &roads, site)
            .into_iter()
            .map(|p| {
                let lane = 2 * p.road + LaneId::from(!p.left);
                let mut cells = p.cells;
                cells.retain(|&c| !land.unbuildable(grid.centre(c)));
                Front {
                    side: sides.get(&lane).copied().unwrap_or(lane),
                    outline: p.ring.iter().map(|&q| poly::to_point(q)).collect(),
                    cells,
                    beyond: Vec::new(),
                }
            })
            .collect();
        let mut taken: Vec<u32> = fronts.iter().flat_map(|f| f.cells.clone()).collect();
        taken.sort_unstable();
        let mut ground = Ground {
            cells,
            fronts,
            lots: site.lots.version,
        };
        for k in 0..ground.cells.len() {
            let c = ground.cells[k];
            if c.dist <= LOT_REACH
                && taken.binary_search(&c.index).is_err()
                && let Some(f) = ground.front_at(c.at, true)
            {
                ground.fronts[f].beyond.push(c.index);
            }
        }
        self.ground.insert(i, ground);
    }

    /// Block `i`'s ground, after `survey`.
    pub(crate) fn ground(&self, i: usize) -> &Ground {
        &self.ground[&i]
    }

    /// Per lane facing block `i`, its street side. A side runs on through junctions and curves
    /// and ends at a corner, where the street turns more than 30° at once, or at a dead end.
    fn sides(&self, i: usize) -> BTreeMap<LaneId, LaneId> {
        let mut out = BTreeMap::new();
        self.join_sides(self.ring_lanes(i), &mut out);
        for (probe, face) in &self.outer {
            let at = [probe.0, probe.1, probe.0, probe.1];
            if contains_rect(self.rect[i], at, 0.0) && self.at(*probe) == Some(i) {
                self.join_sides(face, &mut out);
            }
        }
        out
    }

    fn join_sides(&self, face: &[LaneId], out: &mut BTreeMap<LaneId, LaneId>) {
        for run in self.runs(face) {
            if let Some(&side) = run.iter().min() {
                out.extend(run.into_iter().map(|l| (l, side)));
            }
        }
    }
}
