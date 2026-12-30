//! Rounds the corners of the road from outside: straights joined by curves, and every bridge on a
//! straight (ADR 0074).

use super::dist;
use super::route::EASY;
use crate::geometry::{Point, Shape, lerp};
use crate::land::Land;

/// A curve starts at most this far before its corner, metres.
const SWEEP: f32 = 320.0;
/// And ends this far from water at least.
const BANK: f32 = 16.0;
/// A straight shorter than this between two curves is left out: they meet.
const LEAST: f32 = 40.0;

pub(super) fn legs(land: &Land, way: &[Point]) -> Vec<Shape> {
    let n = way.len();
    // Per corner, how far before and after it its curve reaches.
    let mut reach = vec![[0.0f32; 2]; n];
    for k in 1..n {
        let (a, b) = (way[k - 1], way[k]);
        let length = dist(a, b);
        let (first, last) = (k == 1, k == n - 1);
        let (from, to) = (dry_from(land, a, b), dry_from(land, b, a));
        let most = if first || last { 0.8 } else { 0.5 } * length;
        let (mut from, mut to) = (from.min(most).min(SWEEP), to.min(most).min(SWEEP));
        if first {
            from = 0.0;
        }
        if last {
            to = 0.0;
        }
        // Two curves with hardly anything between them meet instead.
        let dry = length - from - to < LEAST && !first && !last;
        if dry {
            (from, to) = (length / 2.0, length / 2.0);
        }
        reach[k - 1][1] = from;
        reach[k][0] = to;
    }
    for k in 1..n - 1 {
        let [before, after] = reach[k];
        if before > 1.0 && after > 1.0 {
            let from = toward(way[k], way[k - 1], before);
            let to = toward(way[k], way[k + 1], after);
            let share = best_share(land, from, way[k], to);
            reach[k] = [before * share, after * share];
        }
    }
    let mut out = Vec::new();
    let mut at = way[0];
    for k in 1..n {
        let corner = way[k];
        if k == n - 1 {
            push(&mut out, at, corner, None);
            break;
        }
        let [before, after] = reach[k];
        let start = toward(corner, way[k - 1], before);
        let end = toward(corner, way[k + 1], after);
        push(&mut out, at, start, None);
        push(&mut out, start, end, Some(corner));
        at = end;
    }
    out
}

fn push(out: &mut Vec<Shape>, a: Point, b: Point, control: Option<Point>) {
    if dist(a, b) > 1.0 {
        out.push(Shape { a, control, b });
    }
}

/// How much too steep a leg is: metres of it times how far it is past an easy slope, in hundredths.
pub(super) fn steep(land: &Land, leg: Shape) -> f32 {
    let steps = (dist(leg.a, leg.b) / 12.0).ceil().max(1.0);
    let mut last = leg.a;
    let mut total = 0.0;
    for k in 1..=steps as u32 {
        let p = leg.point(k as f32 / steps);
        if !land.wet_anywhere(p, 0.0) && !land.wet_anywhere(last, 0.0) {
            let rise = (land.height_anywhere(p) - land.height_anywhere(last)).abs();
            total += (rise - EASY * dist(last, p)).max(0.0) * 100.0;
        }
        last = p;
    }
    total
}

/// How much of the room at a corner its curve takes to climb least, preferring a wide one.
fn best_share(land: &Land, a: Point, corner: Point, b: Point) -> f32 {
    let on = |share: f32| {
        let (start, end) = (lerp(corner, a, share), lerp(corner, b, share));
        let curve = Shape {
            a: start,
            control: Some(corner),
            b: end,
        };
        let line = |a, b| Shape {
            a,
            control: None,
            b,
        };
        steep(land, curve) + steep(land, line(a, start)) + steep(land, line(end, b))
    };
    [1.0, 0.75, 0.5, 0.33]
        .into_iter()
        .map(|share| (on(share) + 40.0 * (1.0 - share), share))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(1.0, |(_, share)| share)
}

/// The point `far` metres from `a` towards `b`.
fn toward(a: Point, b: Point, far: f32) -> Point {
    lerp(a, b, (far / dist(a, b)).min(1.0))
}

/// Metres of the line from `a` towards `b` before it comes to water.
fn dry_from(land: &Land, a: Point, b: Point) -> f32 {
    let length = dist(a, b);
    let mut far = 0.0;
    while far < length {
        if land.wet_anywhere(toward(a, b, far), 0.0) {
            return (far - BANK).max(8.0);
        }
        far += 8.0;
    }
    length
}
