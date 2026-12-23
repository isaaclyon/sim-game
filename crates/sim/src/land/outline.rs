//! Tracing the river's edge (ADR 0074): where the ground crosses `EDGE`, triangle by triangle.

use std::collections::BTreeMap;

use super::{EDGE, Land};
use crate::geometry::{Point, lerp};

/// A grid point, one step past the map's edge included; those are dry and stand on the edge, so
/// every outline closes along it.
type Corner = (i32, i32);
/// The side of a triangle the outline crosses, its lower corner first.
type Side = (Corner, Corner);

/// Closed outlines of all ground below `EDGE`, that ground on the left, in a fixed order.
pub(super) fn trace(land: &Land) -> Vec<Vec<Point>> {
    let (cols, rows) = (land.cols as i32, land.rows as i32);
    let depth = |(i, j): Corner| {
        if (0..cols).contains(&i) && (0..rows).contains(&j) {
            land.heights[(j * cols + i) as usize] - EDGE
        } else {
            i16::MAX
        }
    };
    let side = |a: Corner, b: Corner| if a < b { (a, b) } else { (b, a) };
    let mut next: BTreeMap<Side, Side> = BTreeMap::new();
    for j in -1..rows {
        for i in -1..cols {
            let (a, b, c, d) = ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1));
            let wet = [a, b, c, d].map(|p| depth(p) < 0);
            if wet == [false; 4] || wet == [true; 4] {
                continue;
            }
            for t in [[a, b, c], [a, c, d]] {
                let wet = t.map(|p| depth(p) < 0);
                // The corner on its own side of the outline, if the triangle is crossed.
                let Some(k) =
                    (0..3).find(|&k| wet[k] != wet[(k + 1) % 3] && wet[k] != wet[(k + 2) % 3])
                else {
                    continue;
                };
                let (out, back) = (side(t[k], t[(k + 1) % 3]), side(t[k], t[(k + 2) % 3]));
                if wet[k] {
                    next.insert(out, back);
                } else {
                    next.insert(back, out);
                }
            }
        }
    }
    let on_map = |(i, j): Corner| land.at(i.clamp(0, cols - 1), j.clamp(0, rows - 1));
    let point = |(a, b): Side| {
        let (h, k) = (f32::from(depth(a)), f32::from(depth(b)));
        // A corner past the edge stands on the one inside it.
        if on_map(a) == on_map(b) {
            on_map(a)
        } else {
            lerp(on_map(a), on_map(b), h / (h - k))
        }
    };
    let mut rings = Vec::new();
    while let Some((&start, _)) = next.first_key_value() {
        let mut ring: Vec<Point> = Vec::new();
        let mut at = start;
        while let Some(to) = next.remove(&at) {
            let p = point(at);
            if ring.last() != Some(&p) {
                ring.push(p);
            }
            at = to;
        }
        if ring.len() > 1 && ring.first() == ring.last() {
            ring.pop();
        }
        if ring.len() > 2 {
            rings.push(ring);
        }
    }
    rings
}
