//! Organic road shapes: parallel offsets of existing roads, cul-de-sacs and crescents.
//! Pure geometry on `RoadNetwork`; planned and built through the ordinary road/curve pipeline.

use crate::geometry::{Point, Shape, dist};
use crate::road::RoadNetwork;
use crate::snap::{self, Join, MIN_ROAD_LEN};

/// Radius of a cul-de-sac's turning circle, metres.
pub const CULDESAC_RADIUS: f32 = 22.0;
/// Shortest cul-de-sac from start to loop tip, metres (stem >= 16 m + loop depth).
const MIN_CULDESAC: f32 = 2.25 * CULDESAC_RADIUS + 16.0;
/// Shortest crescent depth from base to apex, metres.
const MIN_CRESCENT: f32 = 24.0;

/// Offsets the active road nearest `cursor` by `offset` metres on the cursor's side.
/// Works for both straight and curved roads; returns None if no road is in reach or the
/// offset curve would collapse.
pub fn parallel_shape(net: &RoadNetwork, cursor: Point, offset: f32) -> Option<Shape> {
    if !cursor.0.is_finite() || !cursor.1.is_finite() || !offset.is_finite() || offset < 12.0 {
        return None;
    }
    let reach = (offset + 48.0).max(96.0);
    let mut best: Option<(Shape, f32, Point, Point)> = None;
    for road in net.active_roads() {
        let shape = net.shape(road);
        let t = shape.nearest(cursor);
        let on = shape.point(t);
        let d = dist(on, cursor);
        if d <= reach && best.is_none_or(|b| d < b.1) {
            best = Some((shape, d, on, shape.tangent(t)));
        }
    }
    let (shape, _, on, tan) = best?;
    let n = left_normal(tan)?;
    let side = if dot((cursor.0 - on.0, cursor.1 - on.1), n) >= 0.0 {
        1.0
    } else {
        -1.0
    };
    let d = offset * side;
    let moved = match shape.control {
        None => {
            let n0 = left_normal(shape.tangent(0.0))?;
            Shape {
                a: add(shape.a, scale(n0, d)),
                control: None,
                b: add(shape.b, scale(n0, d)),
            }
        }
        Some(c) => {
            let n0 = left_normal(shape.tangent(0.0))?;
            let n1 = left_normal(shape.tangent(1.0))?;
            let a = add(shape.a, scale(n0, d));
            let b = add(shape.b, scale(n1, d));
            let bis = unit((n0.0 + n1.0, n0.1 + n1.1)).unwrap_or(n0);
            let cos_half = dot(n0, bis).max(0.5);
            let control = add(c, scale(bis, d / cos_half));
            Shape {
                a,
                control: Some(control),
                b,
            }
        }
    };
    let len = moved.lengths().last().copied().unwrap_or(0.0);
    (moved.valid() && len >= MIN_ROAD_LEN).then_some(moved)
}

/// A cul-de-sac from `a` to the far tip `b`: a straight stem plus a smooth three-arc turning
/// circle, all represented as `Shape` with control points so they chain into one undo step.
pub fn culdesac_shapes(a: Point, b: Point) -> Vec<Shape> {
    let len = dist(a, b);
    if !len.is_finite() || len < MIN_CULDESAC {
        return Vec::new();
    }
    let Some(dir) = unit((b.0 - a.0, b.1 - a.1)) else {
        return Vec::new();
    };
    let left = (-dir.1, dir.0);
    let r = CULDESAC_RADIUS;
    let sqrt3 = 3.0_f32.sqrt();
    // Circle centre `o` placed so the top arc's midpoint lands on `b`.
    let o = add(b, scale(dir, -1.25 * r));
    let neck = add(o, scale(dir, -r));
    let p1 = add(add(o, scale(dir, 0.5 * r)), scale(left, 0.5 * sqrt3 * r));
    let p2 = add(add(o, scale(dir, 0.5 * r)), scale(left, -0.5 * sqrt3 * r));
    let mid = ((a.0 + neck.0) * 0.5, (a.1 + neck.1) * 0.5);
    let c1 = add(neck, scale(left, sqrt3 * r));
    let c2 = add(o, scale(dir, 2.0 * r));
    let c3 = add(neck, scale(left, -sqrt3 * r));
    vec![
        Shape {
            a,
            control: Some(mid),
            b: neck,
        },
        Shape {
            a: neck,
            control: Some(c1),
            b: p1,
        },
        Shape {
            a: p1,
            control: Some(c2),
            b: p2,
        },
        Shape {
            a: p2,
            control: Some(c3),
            b: neck,
        },
    ]
}

/// A symmetrical crescent branching off a base at `a` and arching out to apex `b`.
/// When `a` sits on an existing road, the crescent's base aligns with that road; otherwise it
/// sits perpendicular to `a -> b`.
pub fn crescent_shapes(net: &RoadNetwork, a: Point, b: Point) -> Vec<Shape> {
    let depth = dist(a, b);
    if !depth.is_finite() || depth < MIN_CRESCENT {
        return Vec::new();
    }
    let Some(raw_n) = unit((b.0 - a.0, b.1 - a.1)) else {
        return Vec::new();
    };
    let base_tan = road_tangent_at(net, a).filter(|&t| dot(t, raw_n).abs() < 0.85);
    let (u, n) = match base_tan {
        Some(t) => {
            let perp = (-t.1, t.0);
            let n = if dot(perp, raw_n) >= 0.0 {
                perp
            } else {
                (-perp.0, -perp.1)
            };
            (t, n)
        }
        None => ((raw_n.1, -raw_n.0), raw_n),
    };
    let d = dot((b.0 - a.0, b.1 - a.1), n).clamp(MIN_CRESCENT, 160.0);
    let span = (d * 0.9).clamp(32.0, 120.0);
    let p0 = add(a, scale(u, -span));
    let p1 = add(a, scale(u, span));
    let apex = add(a, scale(n, d));
    vec![
        Shape {
            a: p0,
            control: Some(add(p0, scale(n, d))),
            b: apex,
        },
        Shape {
            a: apex,
            control: Some(add(p1, scale(n, d))),
            b: p1,
        },
    ]
}

fn road_tangent_at(net: &RoadNetwork, at: Point) -> Option<Point> {
    match snap::snap_end(net, at.0, at.1).join {
        Join::Split(road) => {
            let shape = net.shape(road);
            unit(shape.tangent(shape.nearest(at)))
        }
        Join::Node(n) => net.active_roads().find_map(|road| {
            let (a, b) = net.road_ends(road);
            let shape = net.shape(road);
            if a == n {
                unit(shape.tangent(0.0))
            } else if b == n {
                unit(shape.tangent(1.0))
            } else {
                None
            }
        }),
        Join::New => None,
    }
}

fn left_normal(v: Point) -> Option<Point> {
    let t = unit(v)?;
    Some((-t.1, t.0))
}

fn unit(v: Point) -> Option<Point> {
    let l = v.0.hypot(v.1);
    (l.is_finite() && l > 1e-6).then_some((v.0 / l, v.1 / l))
}

fn dot(a: Point, b: Point) -> f32 {
    a.0 * b.0 + a.1 * b.1
}

fn add(a: Point, b: Point) -> Point {
    (a.0 + b.0, a.1 + b.1)
}

fn scale(a: Point, k: f32) -> Point {
    (a.0 * k, a.1 * k)
}
