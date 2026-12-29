//! Drawing rivers and islands into the land's heights (ADR 0080). Only adds, multiplies, divides
//! and takes square roots, so every machine draws the same.

use super::{BED, EDGE, FALL, LAND_CELL, SEABED};
use crate::block::Rect;
use crate::geometry::{Point, lerp, project};

/// Distances are kept up to this far from a river's edge, metres; the ground is flat by then.
const FAR: f32 = 100.0;
/// Shores that come within this of each other are eased together, metres.
const BLEND: f32 = 40.0;
/// Courses are drawn with pieces about this long.
const PIECE: f32 = 10.0;

/// A point a course is pulled towards, and half its width there. Points are in metres from the
/// middle of the map, before the map is turned.
pub(super) type Pull = (Point, f32);

pub(super) struct Canvas {
    x0: f32,
    y0: f32,
    cols: u32,
    rows: u32,
    middle: Point,
    /// Which of the eight ways round and mirrored the map is.
    turn: u32,
    /// Metres from the river's edge at each grid point, negative in it.
    dry: Vec<f32>,
    /// Whether it is at sea, where the bed is deeper.
    sea: Vec<bool>,
}

impl Canvas {
    pub(super) fn new(bounds: Rect, cols: u32, rows: u32, turn: u32) -> Self {
        Self {
            x0: bounds[0],
            y0: bounds[1],
            cols,
            rows,
            middle: ((bounds[0] + bounds[2]) / 2.0, (bounds[1] + bounds[3]) / 2.0),
            turn,
            dry: vec![FAR; cols as usize * rows as usize],
            sea: vec![false; cols as usize * rows as usize],
        }
    }

    pub(super) fn river(&mut self, course: &[Pull]) {
        let layer = self.layer(course);
        for (dry, d) in self.dry.iter_mut().zip(layer) {
            *dry = nearer(*dry, d);
        }
    }

    pub(super) fn island(&mut self, course: &[Pull]) {
        let layer = self.layer(course);
        for (dry, d) in self.dry.iter_mut().zip(layer) {
            *dry = -nearer(-*dry, d);
        }
    }

    /// The sea is everything the coast does not go round: `coast` runs from one side of the map to
    /// another and `behind` closes it round the land.
    pub(super) fn sea(&mut self, coast: &[Pull], behind: &[Point]) {
        let shore = self.layer(coast);
        let mut ring: Vec<Point> = smooth(coast).into_iter().map(|(p, _)| p).collect();
        ring.extend(behind);
        let ring: Vec<Point> = ring.into_iter().map(|p| self.place(p)).collect();
        for j in 0..self.rows {
            let y = self.y0 + j as f32 * LAND_CELL;
            // Where the ring crosses this row of grid points; the land is between pairs of them.
            let mut cuts: Vec<f32> = (0..ring.len())
                .map(|k| (ring[k], ring[(k + 1) % ring.len()]))
                .filter(|(a, b)| (a.1 > y) != (b.1 > y))
                .map(|(a, b)| a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1))
                .collect();
            cuts.sort_by(f32::total_cmp);
            for i in 0..self.cols {
                let x = self.x0 + i as f32 * LAND_CELL;
                let k = (j * self.cols + i) as usize;
                self.sea[k] = cuts.iter().filter(|&&c| c < x).count() % 2 == 0;
                let d = if self.sea[k] { -shore[k] } else { shore[k] };
                self.dry[k] = nearer(self.dry[k], d);
            }
        }
    }

    pub(super) fn heights(&self) -> Vec<i16> {
        let height = |(d, &sea): (&f32, &bool)| {
            let bed = if sea { SEABED } else { BED };
            (f32::from(EDGE) + d * FALL)
                .round()
                .clamp(f32::from(bed), 0.0) as i16
        };
        self.dry.iter().zip(&self.sea).map(height).collect()
    }

    /// Where a course's point is on the map.
    fn place(&self, (x, y): Point) -> Point {
        let (x, y) = if self.turn & 1 == 1 { (y, x) } else { (x, y) };
        let x = if self.turn & 2 == 2 { -x } else { x };
        let y = if self.turn & 4 == 4 { -y } else { y };
        (self.middle.0 + x, self.middle.1 + y)
    }

    /// Metres from the edge of a course at each grid point, at most `FAR`.
    fn layer(&self, course: &[Pull]) -> Vec<f32> {
        let mut out = vec![FAR; self.dry.len()];
        let line: Vec<Pull> = smooth(course)
            .into_iter()
            .map(|(p, half)| (self.place(p), half))
            .collect();
        let cells = |lo: f32, hi: f32, origin: f32, n: u32| {
            let first = ((lo - origin) / LAND_CELL).ceil().max(0.0) as u32;
            let end = ((hi - origin) / LAND_CELL).floor().max(-1.0) + 1.0;
            first..(end as u32).min(n)
        };
        for w in line.windows(2) {
            let ((a, wa), (b, wb)) = (w[0], w[1]);
            let reach = wa.max(wb) + FAR;
            for j in cells(
                a.1.min(b.1) - reach,
                a.1.max(b.1) + reach,
                self.y0,
                self.rows,
            ) {
                for i in cells(
                    a.0.min(b.0) - reach,
                    a.0.max(b.0) + reach,
                    self.x0,
                    self.cols,
                ) {
                    let p = (
                        self.x0 + i as f32 * LAND_CELL,
                        self.y0 + j as f32 * LAND_CELL,
                    );
                    let t = project(a, b, p);
                    let q = lerp(a, b, t);
                    let (dx, dy) = (p.0 - q.0, p.1 - q.1);
                    let d = (dx * dx + dy * dy).sqrt() - (wa + (wb - wa) * t);
                    let slot = &mut out[(j * self.cols + i) as usize];
                    *slot = slot.min(d);
                }
            }
        }
        out
    }
}

/// The lesser of two distances, eased where they are alike.
fn nearer(a: f32, b: f32) -> f32 {
    let h = (BLEND - (a - b).abs()).max(0.0) / BLEND;
    a.min(b) - h * h * BLEND / 4.0
}

/// The course as a line of short pieces: a cubic B-spline, which has no corner or sudden bend and
/// never leaves the shape its points span. It starts and ends at the first and last point.
fn smooth(course: &[Pull]) -> Vec<Pull> {
    let (first, last) = (course[0], course[course.len() - 1]);
    let mut pulls = vec![first; 2];
    pulls.extend_from_slice(course);
    pulls.extend([last; 2]);
    let mut out = vec![first];
    for w in pulls.windows(4) {
        let span = crate::geometry::dist(w[1].0, w[2].0).max(crate::geometry::dist(w[0].0, w[3].0));
        let n = (span / PIECE).ceil().max(1.0) as u32;
        for k in 1..=n {
            let t = k as f32 / n as f32;
            let s = 1.0 - t;
            let f = [
                s * s * s / 6.0,
                (3.0 * t * t * t - 6.0 * t * t + 4.0) / 6.0,
                (3.0 * s * s * s - 6.0 * s * s + 4.0) / 6.0,
                t * t * t / 6.0,
            ];
            let sum = |of: &dyn Fn(&Pull) -> f32| (0..4).map(|i| f[i] * of(&w[i])).sum::<f32>();
            out.push(((sum(&|p| p.0.0), sum(&|p| p.0.1)), sum(&|p| p.1)));
        }
    }
    out
}
