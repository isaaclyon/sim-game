//! Rounds the corners of the road from outside: straights joined by curves, and every bridge on a
//! straight (ADR 0074).

use super::dist;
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
