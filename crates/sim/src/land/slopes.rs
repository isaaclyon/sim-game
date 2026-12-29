//! Hills (ADR 0100): raising the dry land of a map, and what a slope does to those who climb it.
//! The generator only adds, multiplies, divides and takes square roots, so every machine makes the same hills.

use super::river::ease;
use super::{LAND_CELL, Land};
use crate::geometry::{Point, Shape, dist};
use crate::rng::mix;
use crate::road::RoadNetwork;

/// Highest the land may be in any save, centimetres.
pub(super) const SUMMIT: i16 = 20_000;
/// Broad hills and the bumps on them: height and distance between tops, metres.
const BROAD: (f32, f32) = (71.0, 900.0);
const BUMPS: (f32, f32) = (8.0, 380.0);
/// The valley floor is flat this far from the river, and hills are full from the second, metres.
const VALLEY: (f32, f32) = (100.0, 650.0);
/// The same from the middle of the map: level ground for the first streets.
const SITE: (f32, f32) = (240.0, 750.0);
/// Land value gained on high ground, from the first height to the second, metres.
const VIEW_BOOST: f32 = 0.15;
const VIEW_M: (f32, f32) = (12.0, 55.0);
/// A boost from here on is worth naming on a home's card.
pub(crate) const VIEW_NOTABLE: f32 = 0.03;
/// Each metre a road climbs or falls costs as much to build as this many metres of flat road.
const CLIMB_COST: f64 = 6.0;
/// How often a road's height is looked up, metres.
const STEP: f32 = 8.0;

/// Smooth noise over the plane, 0 to 1.
fn noise(seed: u64, x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let at = |di: f32, dj: f32| {
        let row = mix(seed, (j + dj) as i64 as u64);
        (mix(row, (i + di) as i64 as u64) >> 40) as f32 / (1u64 << 24) as f32
    };
    let (u, v) = (ease(x - i, 0.0, 1.0), ease(y - j, 0.0, 1.0));
    let low = at(0.0, 0.0) + (at(1.0, 0.0) - at(0.0, 0.0)) * u;
    let high = at(0.0, 1.0) + (at(1.0, 1.0) - at(0.0, 1.0)) * u;
    low + (high - low) * v
}

/// Metres from each grid point to the river, near enough: steps along the grid and its diagonals.
fn from_river(heights: &[i16], cols: usize, rows: usize) -> Vec<f32> {
    let across = LAND_CELL * 2f32.sqrt();
    let mut away: Vec<f32> = (heights.iter())
        .map(|&h| if h < 0 { 0.0 } else { f32::MAX })
        .collect();
    let mut sweep = |back: bool| {
        for k in 0..cols * rows {
            let (i, j) = (k % cols, k / cols);
            // The four neighbours already done, seen from this end.
            for (di, dj, step) in [
                (1, 0, LAND_CELL),
                (0, 1, LAND_CELL),
                (1, 1, across),
                (-1, 1, across),
            ] {
                let (ni, nj) = (i as i32 - di, j as i32 - dj);
                if ni < 0 || nj < 0 || ni >= cols as i32 {
                    continue;
                }
                let n = nj as usize * cols + ni as usize;
                let last = cols * rows - 1;
                let (at, from) = if back { (last - k, last - n) } else { (k, n) };
                away[at] = away[at].min(away[from] + step);
            }
        }
    };
    sweep(false);
    sweep(true);
    away
}

/// Raises the dry land of `heights`, a row-major grid `cols` wide, into hills.
pub(super) fn raise(seed: u64, heights: &mut [i16], cols: u32, rows: u32) {
    let (cols, rows) = (cols as usize, rows as usize);
    let away = from_river(heights, cols, rows);
    let seed = mix(seed, 0x68_696c_6c73);
    let (broad, bumps) = (mix(seed, 1), mix(seed, 2));
    let middle = (cols as f32 / 2.0, rows as f32 / 2.0);
    for (k, h) in heights.iter_mut().enumerate().filter(|(_, h)| **h >= 0) {
        let (i, j) = ((k % cols) as f32, (k / cols) as f32);
        let (x, y) = (i * LAND_CELL, j * LAND_CELL);
        let site = dist((i, j), middle) * LAND_CELL;
        let room = ease(away[k], VALLEY.0, VALLEY.1) * ease(site, SITE.0, SITE.1);
        // Valleys between the hills, not only dents in a plateau.
        let top = (noise(broad, x / BROAD.1, y / BROAD.1) - 0.2).max(0.0) / 0.8;
        let rise = BROAD.0 * top + BUMPS.0 * noise(bumps, x / BUMPS.1, y / BUMPS.1) * top.min(0.5);
        *h = (rise * room * 100.0).round().clamp(0.0, f32::from(SUMMIT)) as i16;
    }
}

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
