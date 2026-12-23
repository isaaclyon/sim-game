//! The strips of a block grouped by the street side they face, for zoning by side or by lot
//! (ADR 0083). They are the strips lots are cut from (ADR 0018), so nothing zoned by them can
//! leave a lot across two zones.

use std::collections::BTreeMap;

use super::lots::STRAIGHT_COS;
use super::{Blocks, Cell, LOT_REACH, contains_rect, sub, unit};
use crate::geometry::{Point, dist, lerp, project};
use crate::land::Land;
use crate::poly;
use crate::road::LaneId;
use crate::zone::ZoneGrid;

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

/// What can be zoned in a block, kept until the roads change.
pub(crate) struct Ground {
    /// Every cell off the roads and out of the river.
    pub cells: Vec<Cell>,
    pub fronts: Vec<Front>,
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
    pub(crate) fn survey(&mut self, i: usize, grid: &ZoneGrid, land: &Land) {
        if self.ground.contains_key(&i) {
            return;
        }
        let mut cells = self.cells(i, grid);
        cells.retain(|c| !land.in_river(c.at));
        let sides = self.sides(i);
        let roads = self.roads_near(self.rect[i]);
        let fronts: Vec<Front> = self
            .pieces(i, &roads, grid, land)
            .into_iter()
            .map(|p| {
                let lane = 2 * p.road + LaneId::from(!p.left);
                let mut cells = p.cells;
                cells.retain(|&c| !land.in_river(grid.centre(c)));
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
        let mut ground = Ground { cells, fronts };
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

    /// Whether `p` is under a road of block `i`.
    pub(crate) fn on_road(&self, i: usize, p: Point) -> bool {
        self.ring_lanes(i).iter().any(|&l| {
            self.road_points(l / 2)
                .windows(2)
                .any(|w| dist(lerp(w[0], w[1], project(w[0], w[1], p)), p) < super::ROAD_HALF_WIDTH)
        })
    }

    fn ring_lanes(&self, i: usize) -> &[LaneId] {
        &self.lanes[self.lane_start[i] as usize..self.lane_start[i + 1] as usize]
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
        let n = face.len();
        let ends: Vec<(Point, Point)> = face
            .iter()
            .map(|&l| {
                let p = self.lane_points(l);
                let k = p.len();
                (unit(sub(p[1], p[0])), unit(sub(p[k - 1], p[k - 2])))
            })
            .collect();
        let corner = |j: usize| {
            let (a, b) = (ends[(j + n - 1) % n].1, ends[j].0);
            a.0 * b.0 + a.1 * b.1 < STRAIGHT_COS
        };
        // Without a corner the street goes all the way round.
        let first = (0..n).find(|&j| corner(j)).unwrap_or(0);
        let mut run = Vec::new();
        for k in 0..n {
            let j = (first + k) % n;
            if k > 0 && corner(j) {
                name_side(&mut run, out);
            }
            run.push(face[j]);
        }
        name_side(&mut run, out);
    }
}

fn name_side(run: &mut Vec<LaneId>, out: &mut BTreeMap<LaneId, LaneId>) {
    if let Some(&side) = run.iter().min() {
        out.extend(run.drain(..).map(|l| (l, side)));
    }
}
