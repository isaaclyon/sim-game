//! The road from outside (ADR 0104): the one road a new town starts with. It is laid over the
//! finished land from the map's seed, either across the map near an edge or in from an edge and
//! ending nearby, and runs on past the edge. Only adds, multiplies, divides and takes square roots,
//! so every machine lays the same road.

mod grid;
mod route;
mod smooth;
mod track;

use crate::block::Rect;
use crate::geometry::{Point, Shape};
use crate::land::Land;

pub(crate) use track::lay as lay_track;

/// The road goes this far past the map for cars, and from there to `PAST` only to be looked at,
/// metres. The land is drawn finely enough to lie on for a little farther than that.
const DRIVEN: f32 = 700.0;
const PAST: f32 = 1344.0;

/// The road as laid, ready for the network.
#[derive(Clone, Debug, Default)]
pub(crate) struct OutsideRoad {
    /// Pieces end to end.
    pub legs: Vec<Shape>,
    /// Its ends past the map, where cars come and go: one, or two if it crosses the map.
    pub gates: Vec<Point>,
    /// What is seen of it beyond each gate, outwards.
    pub tails: Vec<Vec<Point>>,
}

/// Metres from the map to a point past it; 0 on it.
fn past([x0, y0, x1, y1]: Rect, (x, y): Point) -> f32 {
    let (dx, dy) = ((x0 - x).max(x - x1).max(0.0), (y0 - y).max(y - y1).max(0.0));
    (dx * dx + dy * dy).sqrt()
}

/// As `geometry::dist`, but the same on every machine.
fn dist(a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    (dx * dx + dy * dy).sqrt()
}

/// The road for this land, or None on a map too small for one.
pub(crate) fn lay(land: &Land, bounds: Rect, seed: u64) -> Option<OutsideRoad> {
    let (legs, crosses) = route::find(land, bounds, seed)?;
    Some(cut(bounds, legs, crosses))
}

impl OutsideRoad {
    /// The road from end to end in short straight pieces, with what is only seen of it.
    pub fn line(&self) -> Vec<Point> {
        let mut line: Vec<Point> = self.tails[0].iter().rev().copied().collect();
        for leg in &self.legs {
            line.extend((0..=8).map(|k| leg.point(k as f32 / 8.0)));
        }
        line.extend(self.tails.get(1).into_iter().flatten());
        line
    }
}

/// Parts what cars drive on from what is only seen. The first leg starts outside, and so does the
/// last one's end if the road `crosses`.
fn cut(bounds: Rect, legs: Vec<Shape>, crosses: bool) -> OutsideRoad {
    let mut road = OutsideRoad::default();
    let (legs, tail) = cut_start(bounds, legs);
    road.tails.push(tail);
    road.gates.push(legs[0].a);
    road.legs = legs;
    if crosses {
        let (legs, tail) = cut_start(bounds, backwards(road.legs));
        road.tails.push(tail);
        road.gates.push(legs[0].a);
        road.legs = backwards(legs);
    }
    road
}

fn backwards(legs: Vec<Shape>) -> Vec<Shape> {
    let turn = |s: Shape| Shape {
        a: s.b,
        b: s.a,
        ..s
    };
    legs.into_iter().rev().map(turn).collect()
}

/// The legs from where the first come within `DRIVEN` of the map, and the line before that from
/// there outwards.
fn cut_start(bounds: Rect, mut legs: Vec<Shape>) -> (Vec<Shape>, Vec<Point>) {
    const STEPS: u32 = 64;
    /// Nothing shorter is left of a leg, metres.
    const LEAST: f32 = 40.0;
    let mut tail = Vec::new();
    while legs.len() > 1 {
        let leg = legs[0];
        let at = |k: u32| k as f32 / STEPS as f32;
        let near = (0..=STEPS).find(|&k| past(bounds, leg.point(at(k))) <= DRIVEN);
        let Some(k) = near else {
            tail.extend((0..STEPS).step_by(8).map(|k| leg.point(at(k))));
            legs.remove(0);
            continue;
        };
        let mut t = at(k);
        if k > 0 {
            let (mut far, mut close) = (at(k - 1), t);
            for _ in 0..20 {
                let mid = (far + close) / 2.0;
                if past(bounds, leg.point(mid)) <= DRIVEN {
                    close = mid;
                } else {
                    far = mid;
                }
            }
            t = close;
        }
        if dist(leg.point(t), leg.b) < LEAST {
            t = 1.0;
        }
        tail.extend((0..8).map(|k| leg.point(t * k as f32 / 8.0)));
        if t >= 1.0 {
            legs.remove(0);
        } else if t > 0.0 {
            legs[0] = leg.section(t, 1.0);
        }
        break;
    }
    tail.push(legs[0].a);
    tail.reverse();
    tail.dedup();
    (legs, tail)
}
