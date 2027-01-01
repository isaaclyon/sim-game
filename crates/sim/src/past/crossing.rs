//! Where carts crossed the river (ADR 0111): a narrow place near the first street and away from the
//! road from outside, which has a bridge of its own.

use super::{dist, minus, near_line};
use crate::block::Rect;
use crate::geometry::Point;
use crate::land::Land;

/// No wider than this, metres, no farther from the first street, and this far from the road from
/// outside and the map's edge.
const WIDEST: f32 = 260.0;
const FAR: f32 = 5000.0;
const OFF_ROAD: f32 = 260.0;
const INSIDE: f32 = 250.0;
/// How far it goes on over dry ground at either end, metres.
const LANDING: f32 = 20.0;
/// A metre farther off is worth this much of a metre of width.
const WALK: f32 = 0.05;
const STEEPEST: f32 = 0.12;

/// Its two ends, the one on the first street's side first if it has one.
pub(super) fn find(
    land: &Land,
    [x0, y0, x1, y1]: Rect,
    road: &[Point],
    street: [Point; 2],
) -> Option<[Point; 2]> {
    let mut best: Option<(f32, [Point; 2])> = None;
    for ring in land.shores() {
        let n = ring.len();
        for i in (0..n).step_by(3) {
            let p = ring[i];
            let inside = (p.0 - x0).min(x1 - p.0).min(p.1 - y0).min(y1 - p.1);
            let far = dist(p, street[1]);
            if inside < INSIDE || far > FAR || near_line(road, p, OFF_ROAD) {
                continue;
            }
            let along = minus(ring[(i + 4) % n], ring[(i + n - 4 % n) % n]);
            let length = dist((0.0, 0.0), along);
            if length < 1.0 {
                continue;
            }
            // The river is on the left of its edge.
            let out = (-along.1 / length, along.0 / length);
            let at = |m: f32| (p.0 + out.0 * m, p.1 + out.1 * m);
            let good = |m: f32| !land.needs_bridge(at(m)) && land.slope(at(m)) < STEEPEST;
            let back = [-10.0, -30.0, -60.0, -120.0];
            if !back.iter().all(|&m| good(m)) || land.sea_within(p, 60.0) {
                continue;
            }
            let wide = (3..)
                .map(|k| k as f32 * 4.0)
                .take_while(|&m| m <= WIDEST)
                .find(|&m| !land.needs_bridge(at(m)));
            let Some(wide) = wide else { continue };
            if ![6.0, 30.0, 60.0, 120.0, 200.0]
                .iter()
                .all(|m| good(wide + m))
                || land.sea_within(at(wide), 60.0)
            {
                continue;
            }
            let score = wide + far * WALK;
            if best.is_none_or(|(least, _)| score < least) {
                best = Some((score, [at(-LANDING), at(wide + LANDING)]));
            }
        }
    }
    best.map(|(_, [a, b])| {
        // The far bank is the one a walk from the street to would have to get wet for.
        if land.bridges(street[1], a).len() > land.bridges(street[1], b).len() {
            [b, a]
        } else {
            [a, b]
        }
    })
}
