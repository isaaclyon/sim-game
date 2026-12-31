//! The streams in and near an outline (ADR 0105). They stop nobody, but a quarter leaves their banks
//! open and its streets cross them rather than run along them.

use super::ring::nearest;
use crate::block::{Rect, intersects};
use crate::geometry::{Point, Shape, dist, lerp};
use crate::land::Land;

/// Open ground each side of a stream, metres.
const BANK: f32 = 7.0;
/// Between two points of a street that are looked at, metres.
const EVERY: f32 = 8.0;

/// Pieces of streams: both ends and the reach of the banks.
#[derive(Default)]
pub(super) struct Streams(Vec<([Point; 2], f32)>);

impl Streams {
    pub fn near(land: &Land, near: Rect) -> Self {
        let mut out = Vec::new();
        for line in land.streams() {
            for w in line.windows(2) {
                let ((a, r), (b, s)) = (w[0], w[1]);
                let rect = [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)];
                if intersects(rect, near) {
                    out.push(([a, b], r.max(s) + BANK));
                }
            }
        }
        Self(out)
    }

    /// Whether `p` is on a stream or its banks.
    pub fn bank(&self, p: Point) -> bool {
        self.0.iter().any(|(line, reach)| {
            let x =
                line[0].0.min(line[1].0) - reach <= p.0 && p.0 <= line[0].0.max(line[1].0) + reach;
            x && nearest(line, p).0 < *reach
        })
    }

    /// How much of a street lies on banks, metres.
    pub fn under(&self, street: Shape) -> f32 {
        if self.0.is_empty() {
            return 0.0;
        }
        (street.segments())
            .map(|(_, a, _, b)| {
                let len = dist(a, b);
                let n = (len / EVERY).ceil().max(1.0) as u32;
                let on = (0..n).filter(|&k| self.bank(lerp(a, b, (k as f32 + 0.5) / n as f32)));
                on.count() as f32 * len / n as f32
            })
            .sum()
    }
}
