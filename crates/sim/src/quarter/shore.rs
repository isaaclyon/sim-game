//! Where a quarter lies on a river or the sea.

use super::ring::{Loop, left, off};
use crate::geometry::{Point, dist};
use crate::land::Land;

/// Water this near the outline is its shore, metres.
const NEAR: f32 = 70.0;

/// Eight lines to look, without trigonometry.
const WAYS: [Point; 8] = [
    (1.0, 0.0),
    (0.924, 0.383),
    (0.707, 0.707),
    (0.383, 0.924),
    (0.0, 1.0),
    (-0.383, 0.924),
    (-0.707, 0.707),
    (-0.924, 0.383),
];

/// Whether water is within `reach` metres of `p`.
pub(super) fn wet(land: &Land, p: Point, reach: f32) -> bool {
    let steps = (reach / 12.0).ceil().max(1.0) as i32;
    !land.is_flat()
        && WAYS.iter().any(|&d| {
            (-steps..=steps).any(|k| land.in_river(off(p, d, reach * k as f32 / steps as f32)))
        })
}

/// The point of `outline` on dry ground by the water that is nearest the middle of all of those.
pub(super) fn middle(land: &Land, outline: &[Point]) -> Option<Point> {
    if land.is_flat() {
        return None;
    }
    let edge = Loop::new(outline);
    // The outline may reach far into the water: walk in from it to the shore.
    let mut shore = Vec::new();
    for i in (0..edge.pts.len()).step_by(3) {
        let (p, inward) = (edge.pts[i], left(edge.dir(i)));
        if land.in_river(p) {
            let landed = (1..80)
                .map(|k| off(p, inward, 8.0 * k as f32))
                .find(|&q| !land.in_river(q));
            shore.extend(landed.filter(|&q| crate::poly::contains(outline, q)));
        } else if wet(land, p, NEAR) {
            shore.push(p);
        }
    }
    let n = shore.len() as f32;
    let sum = (shore.iter()).fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
    let mean = (sum.0 / n, sum.1 / n);
    (shore.into_iter()).min_by(|&a, &b| dist(a, mean).total_cmp(&dist(b, mean)))
}
