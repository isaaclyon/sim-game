//! Hills (ADR 0100): what a slope does to those who climb it. `terrain` makes them.

use super::{LAND_CELL, Land};
use crate::geometry::{Point, Shape, dist};
use crate::road::RoadNetwork;

/// Highest the land of a map may be, centimetres.
pub(super) const SUMMIT: i16 = 20_000;
/// Slope at or above this (metres of rise per metre horizontally, ~19°) is an unbuildable cliff (ADR 0102).
pub const CLIFF_GRADE: f32 = 0.35;
/// Land value gained on high ground, from the first height to the second, metres.
const VIEW_BOOST: f32 = 0.15;
const VIEW_M: (f32, f32) = (12.0, 55.0);
/// A boost from here on is worth naming on a home's card.
pub(crate) const VIEW_NOTABLE: f32 = 0.03;
/// Each metre a road climbs or falls costs as much to build as this many metres of flat road.
const CLIMB_COST: f64 = 6.0;
/// How often a road's height is looked up, metres.
const STEP: f32 = 8.0;

impl Land {
    /// Whether any of it is higher than the plain.
    pub fn has_hills(&self) -> bool {
        self.hilly
    }

    /// Metres above the plain of what stands at a point; bridges are level with it.
    pub fn height(&self, p: Point) -> f32 {
        if !self.hilly {
            return 0.0;
        }
        (self.height_cm(p.0.into(), p.1.into()).max(0.0) / 100.0) as f32
    }

    /// Exact terrain slope (rise over run, metres per metre) at `p`; 0 on flat maps.
    pub fn slope(&self, p: Point) -> f32 {
        if !self.hilly {
            return 0.0;
        }
        let cell = |v: f64, origin: f32, n: u32| {
            let v = ((v - f64::from(origin)) / f64::from(LAND_CELL)).clamp(0.0, f64::from(n - 1));
            let i = (v.floor() as usize).min(n as usize - 2);
            (i, v - i as f64)
        };
        let ((i, u), (j, v)) = (
            cell(p.0.into(), self.x0, self.cols),
            cell(p.1.into(), self.y0, self.rows),
        );
        let (a, c) = (self.sample(i, j), self.sample(i + 1, j + 1));
        let (dx, dy) = if u >= v {
            let b = self.sample(i + 1, j);
            (b - a, c - b)
        } else {
            let d = self.sample(i, j + 1);
            (c - d, d - a)
        };
        let run = f64::from(LAND_CELL) * 100.0;
        ((dx * dx + dy * dy).sqrt() / run) as f32
    }

    /// Whether `p` is dry ground too steep to build on (ADR 0102).
    pub fn on_cliff(&self, p: Point) -> bool {
        self.hilly && !self.in_river(p) && self.slope(p) >= CLIFF_GRADE
    }

    /// Whether any point along `shape` lies on an unbuildable cliff.
    pub(crate) fn crosses_cliff(&self, shape: Shape) -> bool {
        if !self.hilly {
            return false;
        }
        let leg = |a: Point, b: Point| {
            let n = (dist(a, b) / STEP).ceil().max(1.0) as u32;
            (0..=n).any(|k| self.on_cliff(crate::geometry::lerp(a, b, k as f32 / n as f32)))
        };
        match shape.control {
            None => leg(shape.a, shape.b),
            Some(_) => shape.segments().any(|(_, a, _, b)| leg(a, b)),
        }
    }

    /// Whether any point along the perimeter of `ring` lies on a cliff.
    pub(crate) fn ring_on_cliff(&self, ring: &[Point]) -> bool {
        if !self.hilly || ring.is_empty() {
            return false;
        }
        (0..ring.len()).any(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let n = (dist(a, b) / STEP).ceil().max(1.0) as u32;
            (0..n).any(|k| self.on_cliff(crate::geometry::lerp(a, b, k as f32 / n as f32)))
        })
    }

    /// Every height in centimetres, row by row from the corner of `edges`; empty without hills.
    pub fn heights(&self) -> &[i16] {
        if self.hilly { &self.heights } else { &[] }
    }

    /// How many metres a road of this shape goes up from its first end to its second, and down.
    pub(crate) fn climb(&self, shape: Shape) -> (f32, f32) {
        if !self.hilly {
            return (0.0, 0.0);
        }
        let (mut up, mut down) = (0.0, 0.0);
        let mut leg = |a: Point, b: Point| {
            let n = (dist(a, b) / STEP).ceil().max(1.0) as u32;
            let mut last = self.height(a);
            for k in 1..=n {
                let next = self.height(crate::geometry::lerp(a, b, k as f32 / n as f32));
                up += (next - last).max(0.0);
                down += (last - next).max(0.0);
                last = next;
            }
        };
        match shape.control {
            None => leg(shape.a, shape.b),
            Some(_) => shape.segments().for_each(|(_, a, _, b)| leg(a, b)),
        }
        (up, down)
    }

    /// What each lane of `net` climbs, metres a metre; empty without hills.
    pub(crate) fn grades(&self, net: &RoadNetwork) -> Vec<f32> {
        if !self.hilly {
            return Vec::new();
        }
        let mut out = vec![0.0; net.lane_count()];
        for road in net.active_roads() {
            let l = 2 * road as usize;
            let (up, down) = self.climb(net.shape(road));
            let len = net.lane_len[l].max(1.0);
            (out[l], out[l + 1]) = (up / len, down / len);
        }
        out
    }

    /// Metres of flat road that cost as much to build as what this one climbs and falls.
    pub(crate) fn slope_m(&self, shape: Shape) -> f64 {
        let (up, down) = self.climb(shape);
        f64::from(up + down) * CLIMB_COST
    }

    /// What the view adds to the land value of each cell of a grid, as `shore_boost`; empty
    /// without hills.
    pub(crate) fn view_boost(&self, origin: Point, cell: f32, [cols, rows]: [u32; 2]) -> Vec<f32> {
        if !self.hilly {
            return Vec::new();
        }
        (0..cols * rows)
            .map(|k| {
                let (i, j) = ((k % cols) as f32 + 0.5, (k / cols) as f32 + 0.5);
                let h = self.height((origin.0 + i * cell, origin.1 + j * cell));
                VIEW_BOOST * ((h - VIEW_M.0) / (VIEW_M.1 - VIEW_M.0)).clamp(0.0, 1.0)
            })
            .collect()
    }
}
