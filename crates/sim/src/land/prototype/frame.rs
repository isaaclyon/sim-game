//! A grid of points at some spacing over some part of the plain, and smooth noise to fill it with.

use super::super::river::ease;
use crate::geometry::Point;
use crate::rng::mix;

/// Where a grid of heights lies. The playable map is one, and so is the coarse land far past it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub x0: f32,
    pub y0: f32,
    pub cell: f32,
    pub cols: usize,
    pub rows: usize,
}

impl Frame {
    pub fn len(&self) -> usize {
        self.cols * self.rows
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn at(&self, k: usize) -> Point {
        let (i, j) = ((k % self.cols) as f32, (k / self.cols) as f32);
        (self.x0 + i * self.cell, self.y0 + j * self.cell)
    }

    pub fn far(&self) -> Point {
        self.at(self.len() - 1)
    }

    pub fn middle(&self) -> Point {
        let far = self.far();
        ((self.x0 + far.0) / 2.0, (self.y0 + far.1) / 2.0)
    }

    /// This one with a border at least `by` metres wide, on spacing `cell`. A whole number of these
    /// cells fits each new one, so the points of a finer grid lie on those of the coarser.
    pub(super) fn wider(&self, by: f32, cell: f32) -> Self {
        let far = self.far();
        let pad = (by / cell).ceil();
        let count = |size: f32| (size / cell).ceil() as usize + 1 + 2 * pad as usize;
        Self {
            x0: self.x0 - pad * cell,
            y0: self.y0 - pad * cell,
            cell,
            cols: count(far.0 - self.x0),
            rows: count(far.1 - self.y0),
        }
    }

    pub(super) fn holds(&self, p: Point) -> bool {
        let far = self.far();
        p.0 >= self.x0 && p.1 >= self.y0 && p.0 <= far.0 && p.1 <= far.1
    }

    /// The point of the grid nearest to `p`.
    pub(super) fn nearest(&self, p: Point) -> usize {
        let near = |v: f32, origin: f32, n: usize| {
            (((v - origin) / self.cell + 0.5).max(0.0) as usize).min(n - 1)
        };
        near(p.1, self.y0, self.rows) * self.cols + near(p.0, self.x0, self.cols)
    }

    /// `v`, one value a grid point, at any point: straight lines between them.
    pub fn sample(&self, v: &[f32], p: Point) -> f32 {
        let cell = |v: f32, origin: f32, n: usize| {
            let v = ((v - origin) / self.cell).clamp(0.0, (n - 1) as f32);
            let i = (v as usize).min(n - 2);
            (i, v - i as f32)
        };
        let ((i, u), (j, t)) = (cell(p.0, self.x0, self.cols), cell(p.1, self.y0, self.rows));
        let k = j * self.cols + i;
        let low = v[k] + (v[k + 1] - v[k]) * u;
        let high = v[k + self.cols] + (v[k + self.cols + 1] - v[k + self.cols]) * u;
        low + (high - low) * t
    }

    /// Metres from the grid to a point outside it; 0 inside.
    pub fn past(&self, p: Point) -> f32 {
        let far = self.far();
        let dx = (self.x0 - p.0).max(p.0 - far.0).max(0.0);
        let dy = (self.y0 - p.1).max(p.1 - far.1).max(0.0);
        (dx * dx + dy * dy).sqrt()
    }

    /// As `sample`, but evened out, so that the corners of a coarse grid's cells do not show.
    pub fn smooth(&self, v: &[f32], p: Point) -> f32 {
        let cell = |v: f32, origin: f32, n: usize| {
            let v = ((v - origin) / self.cell).clamp(0.0, (n - 1) as f32);
            let i = ((v + 0.5) as usize).clamp(1, n - 2);
            let t = (v - i as f32).clamp(-0.5, 0.5);
            // A quadratic B-spline.
            (
                i,
                [
                    0.5 * (0.5 - t) * (0.5 - t),
                    0.75 - t * t,
                    0.5 * (0.5 + t) * (0.5 + t),
                ],
            )
        };
        let ((i, wx), (j, wy)) = (cell(p.0, self.x0, self.cols), cell(p.1, self.y0, self.rows));
        let mut out = 0.0;
        for (b, wy) in wy.iter().enumerate() {
            let k = (j + b - 1) * self.cols + i - 1;
            out += wy * (v[k] * wx[0] + v[k + 1] * wx[1] + v[k + 2] * wx[2]);
        }
        out
    }
}

/// Metres between two points. `geometry::dist` takes `hypot`, which builds round differently.
pub(super) fn dist(a: Point, b: Point) -> f32 {
    let (x, y) = (a.0 - b.0, a.1 - b.1);
    (x * x + y * y).sqrt()
}

/// A grid whose points are pushed about, so that what follows its lines still bends: water on a
/// grid only runs eight ways, and long straight valleys along them give it away.
pub(super) struct Bent {
    pub frame: Frame,
    seed: u64,
    /// Cells a point may be pushed each way; 0 for a grid as it is.
    push: f32,
}

/// Cells between bends. With `push` of 2 neighbours never change places.
const BEND: f32 = 13.0;

impl Bent {
    pub fn new(frame: Frame, seed: u64, push: f32) -> Self {
        Self { frame, seed, push }
    }

    fn shift(&self, p: Point) -> Point {
        if self.push <= 0.0 {
            return (0.0, 0.0);
        }
        let by = 2.0 * self.push * self.frame.cell;
        let size = BEND * self.frame.cell;
        let one = |n: u64| by * (noise(mix(self.seed, n), p, size) - 0.5);
        (one(1), one(2))
    }

    /// Where a point of the grid really is.
    pub fn at(&self, k: usize) -> Point {
        let p = self.frame.at(k);
        let by = self.shift(p);
        (p.0 + by.0, p.1 + by.1)
    }

    /// What place on the grid `p` has.
    pub fn back(&self, p: Point) -> Point {
        let mut q = p;
        for _ in 0..if self.push > 0.0 { 5 } else { 0 } {
            let by = self.shift(q);
            q = (p.0 - by.0, p.1 - by.1);
        }
        q
    }
}

/// Smooth noise over the plane, 0 to 1, with a bump about every `size` metres.
pub(super) fn noise(seed: u64, p: Point, size: f32) -> f32 {
    // Turned by a 3-4-5 triangle, or its own grid would lie along the map's.
    let (x, y) = (
        (0.8 * p.0 + 0.6 * p.1) / size,
        (0.8 * p.1 - 0.6 * p.0) / size,
    );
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

/// Three sizes of `noise` in one, still 0 to 1.
pub(super) fn rough(seed: u64, p: Point, size: f32) -> f32 {
    0.58 * noise(mix(seed, 1), p, size)
        + 0.28 * noise(mix(seed, 2), p, size * 0.47)
        + 0.14 * noise(mix(seed, 3), p, size * 0.21)
}
