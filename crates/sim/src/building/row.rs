//! Townhouses (ADR 0076): narrow houses that touch both sides of their lot, so neighbours share
//! walls and a row follows its street round a bend.

use std::collections::BTreeSet;

use super::footprint::largest;
use crate::block::{ROW_DEPTH, ROW_SETBACK};
use crate::frontage::{kerb, street_band};
use crate::lot::{LotId, Lots};
use crate::poly::{self, Ring};
use crate::rng::Rng;
use crate::road::{RoadId, RoadNetwork};

/// The front door is up a stoop, so the lowest floor stands this high, metres.
const RAISED: f32 = 1.1;
/// Floor to floor, metres.
const FLOOR: f32 = 3.2;
/// Metres of road whose houses mostly share a height.
const RUN: f32 = 48.0;
/// A house keeps this far from the sidewalk of a street beside it: a little extra.
const SIDE_GAP: f32 = 0.6;

/// Metres a house may reach past its stretch of road, so neighbours' walls meet at the lot line.
const SLACK: f32 = 0.25;
/// Ground too shallow for this much house behind its front line stays empty, metres.
const MIN_MEAN_DEPTH: f32 = 5.0;

/// Floors above the raised basement of a townhouse `height` metres tall.
pub(crate) fn townhouse_floors(height: f32) -> u32 {
    ((height - RAISED) / FLOOR).floor().max(1.0) as u32
}

/// Three or four floors, the same for most of a stretch of road, with the roof line stepping a
/// little from house to house.
pub(super) fn height(
    lots: &Lots,
    lot: LotId,
    roads: &RoadNetwork,
    seed: u64,
    rng: &mut Rng,
) -> f32 {
    let l = lot as usize;
    let road = lots.road[l];
    let along = roads.road_offset(road, (lots.front_x[l], lots.front_y[l]));
    let run = (along / RUN) as u64;
    let shared = Rng::new(seed ^ (u64::from(road) << 32) ^ run).below(2);
    let own = rng.below(5);
    let step = rng.below(3);
    let tall = if own == 0 { 1 - shared } else { shared };
    RAISED + 0.1 + FLOOR * (3 + tall) as f32 + 0.3 * step as f32
}

/// The house on `land`: from the front line back, wall to wall. The front line joins the points
/// where the lot's sides cross it, so neighbours' walls meet even on a curve.
pub(super) fn house(
    land: Ring,
    lots: &Lots,
    lot: LotId,
    roads: &RoadNetwork,
    nearby: &BTreeSet<RoadId>,
    rng: &mut Rng,
) -> Option<Ring> {
    const FAR: f32 = 300.0;
    let l = lot as usize;
    let (road, half) = (lots.road[l], lots.frontage[l] / 2.0);
    let setback = ROW_SETBACK + roads.road_class(road).wider_m();
    let along = roads.road_offset(road, (lots.front_x[l], lots.front_y[l]));
    let on = |side: f32, s: f32| roads.lane_point(road * 2, s, side);
    let (right, left) = (on(setback, along), on(-setback, along));
    let toward = (right.0 - left.0) * lots.facing_x[l] + (right.1 - left.1) * lots.facing_y[l];
    let side = if toward > 0.0 { -setback } else { setback };
    let (a, b) = (on(side, along - half), on(side, along + half));
    let len = (b.0 - a.0).hypot(b.1 - a.1).max(1e-3);
    let e = ((b.0 - a.0) / len, (b.1 - a.1) / len);
    // Left of the way from a to b is away from a road on its right.
    let back = if side < 0.0 { (-e.1, e.0) } else { (e.1, -e.0) };
    // A few houses are a little shallower, so the backs are not one wall.
    let depth = ROW_DEPTH - 0.6 * rng.below(2) as f32;
    let point = |x: f32, y: f32| (a.0 + e.0 * x + back.0 * y, a.1 + e.1 * x + back.1 * y);
    let mut band = poly::ring([
        point(-FAR, 0.0),
        point(FAR, 0.0),
        point(FAR, depth),
        point(-FAR, depth),
    ]);
    if poly::area(&band) < 0.0 {
        band.reverse();
    }
    // Shallow or slanting ground past the last house of a row is yard: end it square to the road.
    let across = |s: f32| {
        const REACH: f32 = 2.0;
        let (p, q) = (
            roads.lane_point(road * 2, s - REACH, 0.0),
            roads.lane_point(road * 2, s + REACH, 0.0),
        );
        let len = (q.0 - p.0).hypot(q.1 - p.1).max(1e-3);
        let n = (-(q.1 - p.1) / len, (q.0 - p.0) / len);
        let m = roads.lane_point(road * 2, s, 0.0);
        let sign = if n.0 * back.0 + n.1 * back.1 < 0.0 {
            -1.0
        } else {
            1.0
        };
        move |d: f32| (m.0 + sign * n.0 * d, m.1 + sign * n.1 * d)
    };
    let (start, end) = (across(along - half - SLACK), across(along + half + SLACK));
    let far = setback + ROW_DEPTH + 3.0;
    let (c, d) = (end(far), start(far));
    let mut stretch = poly::ring([start(0.0), end(0.0), c, d]);
    // Sides that cross behind the house, inside a tight bend, already meet at the lot's own.
    let ordered = (c.0 - d.0) * e.0 + (c.1 - d.1) * e.1 > 0.0;
    if poly::area(&stretch) < 0.0 {
        stretch.reverse();
    }
    let beside: Vec<Ring> = (nearby.iter().filter(|&&r| r != road))
        .flat_map(|&r| {
            let width = kerb(roads.road_class(r)) + SIDE_GAP;
            let segments = roads.shape(r).segments();
            segments.map(move |(_, a, _, b)| street_band(a, b, width))
        })
        .collect();
    let deep: Vec<Ring> = poly::intersect(&[land], &[band])
        .into_iter()
        .flatten()
        .collect();
    let deep: Vec<Ring> = if ordered {
        poly::intersect(&deep, &[stretch])
            .into_iter()
            .flatten()
            .collect()
    } else {
        deep
    };
    let ring = largest(poly::subtract(&deep, &beside))?;
    (poly::area(&ring).abs() >= MIN_MEAN_DEPTH * len).then_some(ring)
}
