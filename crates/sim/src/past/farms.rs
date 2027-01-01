//! Farms (ADR 0113): a patchwork of fields that share their edges, each farm turned its own way, on
//! open ground gentle enough to plough.

use super::{dist, minus};
use crate::block::Rect;
use crate::geometry::Point;
use crate::land::Land;
use crate::rng::Rng;

/// A field wider than this is split, metres.
const FIELD: f32 = 150.0;
/// Nobody ploughs steeper ground than this, metres up per metre.
const STEEPEST: f32 = 0.08;
/// Ground kept round a farm, and between it and the roads, metres.
const MARGIN: f32 = 24.0;
const OFF_ROAD: f32 = 34.0;
/// Farms lie at least this far apart, middle to middle, and this far inside the map, metres.
const APART: f32 = 560.0;
const INSIDE: f32 = 120.0;
const TRIES: u32 = 60;

pub(super) struct Farm {
    pub middle: Point,
    pub corners: [Point; 4],
    pub fields: Vec<[Point; 4]>,
    /// All round it, then every line its fields meet at.
    pub edges: Vec<Vec<Point>>,
}

/// Whether ground can be farmed.
pub(super) fn open(land: &Land, [x0, y0, x1, y1]: Rect, p: Point) -> bool {
    let inside = (p.0 - x0).min(x1 - p.0).min(p.1 - y0).min(y1 - p.1);
    inside > INSIDE && !land.needs_bridge(p) && land.slope(p) < STEEPEST
}

/// A farm from `range.0` to `range.1` metres from `from`, on ground that is `clear` with so many metres
/// to spare.
pub(super) fn find(
    rng: &mut Rng,
    from: Point,
    range: (f32, f32),
    others: &[Farm],
    clear: impl Fn(Point, f32) -> bool,
) -> Option<Farm> {
    for _ in 0..TRIES {
        let (dx, dy) = (rng.range(-range.1, range.1), rng.range(-range.1, range.1));
        let middle = (from.0 + dx, from.1 + dy);
        let turn = (rng.range(-1.0, 1.0), rng.range(-1.0, 1.0));
        let size = (rng.range(250.0, 400.0), rng.range(190.0, 310.0));
        let (far, length) = (dist(middle, from), dist((0.0, 0.0), turn));
        if far < range.0
            || far > range.1
            || length < 0.1
            || others.iter().any(|f| dist(f.middle, middle) < APART)
        {
            continue;
        }
        let u = (turn.0 / length, turn.1 / length);
        let at = |x: f32, y: f32| (middle.0 + x * u.0 - y * u.1, middle.1 + x * u.1 + y * u.0);
        let (w, d) = (size.0 / 2.0 + MARGIN, size.1 / 2.0 + MARGIN);
        let step = |k: i32| k as f32 / 4.0;
        if (-4..=4).all(|i| (-4..=4).all(|j| clear(at(w * step(i), d * step(j)), OFF_ROAD))) {
            return Some(Farm::new(rng, middle, size, at));
        }
    }
    None
}

impl Farm {
    fn new(
        rng: &mut Rng,
        middle: Point,
        (w, d): (f32, f32),
        at: impl Fn(f32, f32) -> Point,
    ) -> Self {
        let ring = |[x, y, w, d]: Rect| [at(x, y), at(x + w, y), at(x + w, y + d), at(x, y + d)];
        let whole = [-w / 2.0, -d / 2.0, w, d];
        let corners = ring(whole);
        let mut round = corners.to_vec();
        round.push(corners[0]);
        let (mut fields, mut edges) = (Vec::new(), vec![round]);
        let mut left = vec![whole];
        while let Some([x, y, w, d]) = left.pop() {
            if w.max(d) <= FIELD {
                fields.push(ring([x, y, w, d]));
                continue;
            }
            let part = rng.range(0.38, 0.62);
            if w > d {
                let w0 = w * part;
                left.extend([[x, y, w0, d], [x + w0, y, w - w0, d]]);
                edges.push(vec![at(x + w0, y), at(x + w0, y + d)]);
            } else {
                let d0 = d * part;
                left.extend([[x, y, w, d0], [x, y + d0, w, d - d0]]);
                edges.push(vec![at(x, y + d0), at(x + w, y + d0)]);
            }
        }
        Self {
            middle,
            corners,
            fields,
            edges,
        }
    }

    /// The corner nearest to `p`, where its lane comes in.
    pub fn gate(&self, p: Point) -> Point {
        let by = |q: &Point| dist(*q, p);
        *(self.corners.iter())
            .min_by(|a, b| by(a).total_cmp(&by(b)))
            .expect("four corners")
    }

    pub fn holds(&self, p: Point) -> bool {
        (0..4).all(|k| {
            let (a, b) = (self.corners[k], self.corners[(k + 1) % 4]);
            let (e, v) = (minus(b, a), minus(p, a));
            e.0 * v.1 - e.1 * v.0 > 0.0
        })
    }
}
