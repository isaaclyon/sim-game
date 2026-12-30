//! The land (ADR 0074): one height every `LAND_CELL` metres, made from a seed once and saved.
//! Between grid points the ground is flat triangles, so every line here is exact and every
//! reader gets the same answer. A flat map has no heights at all.

mod bridge;
mod canvas;
mod check;
mod climate;
mod coasts;
mod courses;
mod crags;
#[cfg(test)]
mod crags_tests;
mod custom;
mod kind;
#[cfg(test)]
mod kinds_tests;
mod outline;
#[doc(hidden)]
pub mod prototype;
mod river;
mod shore;
mod slopes;
#[cfg(test)]
mod tests;

pub use bridge::Refusal;
pub(crate) use bridge::{build_rate, upkeep_rate};
pub use climate::{Climate, MapSettings};
pub use kind::MapKind;
pub(crate) use shore::SHORE_NOTABLE;
pub use slopes::CLIFF_GRADE;
pub(crate) use slopes::VIEW_NOTABLE;

use serde::{Deserialize, Serialize};

use crate::block::Rect;
use crate::geometry::{Point, Shape};
use crate::poly::{self, Ring};

/// Side of one height cell, metres.
pub const LAND_CELL: f32 = 16.0;
/// The river is all ground below this, centimetres.
pub(crate) const EDGE: i16 = -240;
/// The riverbed, centimetres.
const BED: i16 = -560;
/// The bed of the sea, centimetres. Being deeper than any river is what makes it the sea (ADR 0101).
const SEABED: i16 = -1000;
/// How far the ground falls towards the river and under it, centimetres a metre.
const FALL: f32 = 10.0;
/// A road whose centreline is this close to the river stands on a bridge, metres: its kerb and
/// pavement would hang over the edge.
pub(crate) const BRIDGE_REACH: f32 = 6.0;
/// `BRIDGE_REACH` as a height: the ground falls evenly there.
const BRINK: i16 = EDGE + (BRIDGE_REACH * FALL) as i16;

#[derive(Clone, Default)]
pub struct Land {
    x0: f32,
    y0: f32,
    /// Grid points across and up; 0 on a flat map.
    cols: u32,
    rows: u32,
    /// Centimetres above flat ground, row-major.
    heights: Vec<i16>,
    /// Whether any height is above 0; derived.
    hilly: bool,
    /// The river's edge, the river on the left; derived from the heights.
    rings: Vec<Vec<Point>>,
    /// `rings` for polygon operations.
    clip: Vec<Ring>,
    /// What everything below `BRINK` lies in.
    low: Option<Rect>,
    /// Biome and climate of this map (ADR 0102); temperate by default.
    climate: Climate,
}

/// What a save holds: the steps from each height to the next, which are small and pack well.
#[derive(Default, Serialize, Deserialize)]
pub(crate) struct SavedLand {
    cols: u32,
    rows: u32,
    steps: Vec<i16>,
}

impl Land {
    /// The land of a kind of map, over at least `bounds`.
    pub(crate) fn new(kind: MapKind, seed: u64, bounds: Rect) -> Self {
        if kind == MapKind::Flat {
            return Self::default();
        }
        let [cols, rows] = grid_size(bounds);
        let heights = kind::heights(kind, seed, bounds, cols, rows);
        Self::of(bounds, cols, rows, heights, Climate::TEMPERATE)
    }

    /// The land of a dynamic custom map (ADR 0102), over at least `bounds`.
    pub(crate) fn custom(settings: MapSettings, seed: u64, bounds: Rect) -> Self {
        let climate = settings.climate();
        let [cols, rows] = grid_size(bounds);
        let heights = custom::heights(settings, seed, bounds, cols, rows);
        if heights.is_empty() {
            return Self {
                climate,
                ..Self::default()
            };
        }
        Self::of(bounds, cols, rows, heights, climate)
    }

    fn of(bounds: Rect, cols: u32, rows: u32, heights: Vec<i16>, climate: Climate) -> Self {
        let mut land = Self {
            x0: bounds[0],
            y0: bounds[1],
            cols,
            rows,
            hilly: heights.iter().any(|&h| h > 0),
            heights,
            climate: climate.clamped(),
            ..Self::default()
        };
        land.rings = outline::trace(&land);
        land.clip = land
            .rings
            .iter()
            .map(|r| poly::ring(r.iter().copied()))
            .collect();
        // A cell with a low corner may be low right up to its other corners.
        land.low = (0..land.heights.len() as u32)
            .filter(|&i| land.heights[i as usize] < BRINK)
            .map(|i| {
                let (x, y) = land.at((i % cols) as i32, (i / cols) as i32);
                let c = LAND_CELL;
                [x - c, y - c, x + c, y + c]
            })
            .reduce(crate::block::union);
        land
    }

    pub fn is_flat(&self) -> bool {
        self.heights.is_empty()
    }

    /// Biome and climate of this map (ADR 0102).
    pub fn climate(&self) -> Climate {
        self.climate
    }

    /// Whether a point cannot be built on (water or cliff).
    pub(crate) fn unbuildable(&self, p: Point) -> bool {
        self.in_river(p) || self.on_cliff(p)
    }

    /// Whether a footprint ring touches water or an unbuildable cliff.
    pub(crate) fn blocked_ring(&self, ring: &[Point]) -> bool {
        self.wets(ring) || self.ring_on_cliff(ring)
    }

    /// `[min_x, min_y, max_x, max_y]` of the grid, where rivers leave the map; empty on a flat one.
    pub fn edges(&self) -> Vec<f32> {
        if self.is_flat() {
            return Vec::new();
        }
        let far = self.at(self.cols as i32 - 1, self.rows as i32 - 1);
        vec![self.x0, self.y0, far.0, far.1]
    }

    /// Where grid point `(i, j)` is.
    fn at(&self, i: i32, j: i32) -> Point {
        (
            self.x0 + i as f32 * LAND_CELL,
            self.y0 + j as f32 * LAND_CELL,
        )
    }

    fn sample(&self, i: usize, j: usize) -> f64 {
        f64::from(self.heights[j * self.cols as usize + i])
    }

    /// Height at a point in centimetres; past the map's edge, the height at the edge.
    fn height_cm(&self, x: f64, y: f64) -> f64 {
        if self.is_flat() {
            return 0.0;
        }
        let cell = |v: f64, origin: f32, n: u32| {
            let v = ((v - f64::from(origin)) / f64::from(LAND_CELL)).clamp(0.0, f64::from(n - 1));
            let i = (v.floor() as usize).min(n as usize - 2);
            (i, v - i as f64)
        };
        let ((i, u), (j, v)) = (cell(x, self.x0, self.cols), cell(y, self.y0, self.rows));
        let (a, c) = (self.sample(i, j), self.sample(i + 1, j + 1));
        if u >= v {
            let b = self.sample(i + 1, j);
            a + (b - a) * u + (c - b) * v
        } else {
            let d = self.sample(i, j + 1);
            a + (d - a) * v + (c - d) * u
        }
    }

    /// Whether the point is in the river.
    pub fn in_river(&self, p: Point) -> bool {
        self.height_cm(p.0.into(), p.1.into()) < f64::from(EDGE)
    }

    /// Whether the open sea is within `reach` metres.
    pub(crate) fn sea_within(&self, (x, y): Point, reach: f32) -> bool {
        if self.is_flat() {
            return false;
        }
        let cells = |v: f32, origin: f32, n: u32| {
            let at = |v: f32| ((v - origin) / LAND_CELL).clamp(0.0, (n - 1) as f32);
            at(v - reach).ceil() as u32..=at(v + reach).floor() as u32
        };
        cells(y, self.y0, self.rows).any(|j| {
            cells(x, self.x0, self.cols).any(|i| {
                let p = self.at(i as i32, j as i32);
                self.heights[(j * self.cols + i) as usize] < BED
                    && crate::geometry::dist(p, (x, y)) <= reach
            })
        })
    }

    /// Whether a road's centreline here would stand on a bridge.
    pub(crate) fn needs_bridge(&self, p: Point) -> bool {
        self.height_cm(p.0.into(), p.1.into()) < f64::from(BRINK)
    }

    /// Whether the point is off a map that has an edge. Flat maps have none (ADR 0074).
    pub(crate) fn off_map(&self, p: Point) -> bool {
        let size = |n: u32| n.saturating_sub(1) as f32 * LAND_CELL;
        let (x, y) = (p.0 - self.x0, p.1 - self.y0);
        !(self.is_flat()
            || ((0.0..=size(self.cols)).contains(&x) && (0.0..=size(self.rows)).contains(&y)))
    }

    /// The parts of the line from `a` to `b` on ground below `level`, as fractions of it, in
    /// order.
    fn below(&self, a: Point, b: Point, level: i16) -> Vec<(f64, f64)> {
        let clear = self.low.is_none_or(|low| {
            let line = [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)];
            !crate::block::intersects(low, line)
        });
        if clear {
            return Vec::new();
        }
        let cell = f64::from(LAND_CELL);
        let local = |p: Point| (f64::from(p.0 - self.x0), f64::from(p.1 - self.y0));
        let (p, q) = (local(a), local(b));
        // The height is a straight line between the grid lines and diagonals this crosses.
        let mut cuts = vec![0.0, 1.0];
        for (from, to) in [(p.0, q.0), (p.1, q.1), (p.0 - p.1, q.0 - q.1)] {
            let (lo, hi) = (from.min(to), from.max(to));
            if hi - lo < 1e-9 {
                continue;
            }
            for k in (lo / cell).ceil() as i64..=(hi / cell).floor() as i64 {
                cuts.push(((k as f64 * cell - from) / (to - from)).clamp(0.0, 1.0));
            }
        }
        cuts.sort_by(f64::total_cmp);
        let height = |t: f64| {
            let (x, y) = (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
            self.height_cm(f64::from(self.x0) + x, f64::from(self.y0) + y) - f64::from(level)
        };
        let mut out: Vec<(f64, f64)> = Vec::new();
        for w in cuts.windows(2) {
            let (h, k) = (height(w[0]), height(w[1]));
            if w[1] - w[0] < 1e-12 || (h >= 0.0 && k >= 0.0) {
                continue;
            }
            let cross = w[0] + (w[1] - w[0]) * h / (h - k);
            let from = if h >= 0.0 { cross } else { w[0] };
            let to = if k >= 0.0 { cross } else { w[1] };
            match out.last_mut() {
                Some(last) if from - last.1 < 1e-9 => last.1 = to,
                _ => out.push((from, to)),
            }
        }
        out
    }

    /// The bridges a straight road from `a` to `b` needs, as fractions of it, in order.
    pub(crate) fn bridges(&self, a: Point, b: Point) -> Vec<(f64, f64)> {
        self.below(a, b, BRINK)
    }

    /// Metres of `shape` on a bridge.
    pub(crate) fn bridge_m(&self, shape: Shape) -> f64 {
        let on = |a, b| -> f64 {
            let parts = self.bridges(a, b);
            let share: f64 = parts.iter().map(|(from, to)| to - from).sum();
            share * f64::from(crate::geometry::dist(a, b))
        };
        match shape.control {
            _ if self.is_flat() => 0.0,
            None => on(shape.a, shape.b),
            Some(_) => shape.segments().map(|(_, a, _, b)| on(a, b)).sum(),
        }
    }

    /// Whether any of the area inside `ring` is in the river, for areas narrower than it.
    pub(crate) fn wets(&self, ring: &[Point]) -> bool {
        (0..ring.len()).any(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            !self.below(a, b, EDGE).is_empty()
        })
    }

    /// The river's outline for polygon operations, or nothing where `rect` is clear of it.
    pub(crate) fn river_in(&self, rect: Rect) -> &[Ring] {
        if self
            .low
            .is_none_or(|low| !crate::block::intersects(low, rect))
        {
            return &[];
        }
        let first = |v: f32, origin: f32| (((v - origin) / LAND_CELL).floor().max(0.0)) as usize;
        let last = |v: f32, origin: f32, n: u32| {
            ((((v - origin) / LAND_CELL).ceil()).max(0.0) as usize).min(n as usize - 1)
        };
        let wet = (first(rect[1], self.y0)..=last(rect[3], self.y0, self.rows)).any(|j| {
            (first(rect[0], self.x0)..=last(rect[2], self.x0, self.cols))
                .any(|i| self.heights[j * self.cols as usize + i] < EDGE)
        });
        if wet { &self.clip } else { &[] }
    }

    /// `[n, x0, y0, …]` per ring of the river's edge, the river on its left. Rings run along the
    /// edge of the map where the river leaves it.
    pub fn write_river(&self, out: &mut Vec<f32>) {
        out.clear();
        for ring in &self.rings {
            out.push(ring.len() as f32);
            out.extend(ring.iter().flat_map(|p| [p.0, p.1]));
        }
    }

    pub(crate) fn saved(&self) -> SavedLand {
        let mut last = 0;
        SavedLand {
            cols: self.cols,
            rows: self.rows,
            steps: self
                .heights
                .iter()
                .map(|&h| {
                    std::mem::replace(&mut last, h)
                        .wrapping_sub(h)
                        .wrapping_neg()
                })
                .collect(),
        }
    }

    /// The land `saved` holds, over a map of `bounds`, with `climate`.
    pub(crate) fn restore(
        saved: SavedLand,
        bounds: Rect,
        climate: Climate,
    ) -> Result<Self, &'static str> {
        let SavedLand { cols, rows, steps } = saved;
        if steps.is_empty() && cols == 0 && rows == 0 {
            return Ok(Self {
                climate: climate.clamped(),
                ..Self::default()
            });
        }
        crate::check::ensure(
            [cols, rows] == grid_size(bounds) && steps.len() == cols as usize * rows as usize,
            "land size",
        )?;
        let mut last = 0i16;
        let heights: Vec<i16> = steps
            .into_iter()
            .map(|step| {
                last = last.wrapping_add(step);
                last
            })
            .collect();
        crate::check::ensure(
            heights
                .iter()
                .all(|h| (SEABED..=slopes::SUMMIT).contains(h)),
            "land heights",
        )?;
        Ok(Self::of(bounds, cols, rows, heights, climate))
    }

    pub(crate) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        // Nothing for a flat temperate map, so cities from before the land keep their hashes.
        for &h in &self.heights {
            mix(h as u16 as u64);
        }
        if !self.climate.is_temperate() {
            for b in self.climate.as_bytes() {
                mix(u64::from(b));
            }
        }
    }
}

/// Grid points needed to cover `bounds`, at least one cell each way.
fn grid_size(bounds: Rect) -> [u32; 2] {
    [bounds[2] - bounds[0], bounds[3] - bounds[1]]
        .map(|size| (size / LAND_CELL).ceil().max(1.0) as u32 + 1)
}
