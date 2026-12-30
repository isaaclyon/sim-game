//! Where the shore of each kind of coast runs (ADR 0101), as `courses`, with the sea below.
//! Only adds, multiplies, divides and takes square roots, so every machine draws the same.

use super::canvas::Pull;
use super::courses::{Dice, OUT, Plan, left, turned, up};
use crate::geometry::Point;
use crate::rng::Rng;

/// The corners of the land behind a coast that crosses the map from left to right.
const INLAND: [Point; 2] = [(OUT, OUT), (-OUT, OUT)];

/// Smooth bell in `[0, 1]`, 1 at `at == centre` and 0 past `width` away.
pub(super) fn bump(at: f32, centre: f32, width: f32) -> f32 {
    let d = ((at - centre) / width).abs();
    if d >= 1.0 {
        return 0.0;
    }
    let s = 1.0 - d * d;
    s * s
}

/// A random cape or cove along a shoreline.
struct Feature {
    centre: f32,
    width: f32,
    depth: f32,
}

fn features(
    dice: &mut Dice,
    count: usize,
    span: (f32, f32),
    width: (f32, f32),
    depth: f32,
) -> Vec<Feature> {
    (0..count)
        .map(|_| Feature {
            centre: dice.rng.range(span.0, span.1),
            width: dice.rng.range(width.0, width.1),
            depth: dice.near(0.0, depth),
        })
        .collect()
}

fn offset_from(at: f32, list: &[Feature]) -> f32 {
    list.iter()
        .map(|f| f.depth * bump(at, f.centre, f.width))
        .sum()
}

/// A shore through `points`, each up to `by` metres off, and straight on past the map.
fn shore(dice: &mut Dice, by: f32, points: &[Point]) -> Vec<Pull> {
    let mut out = dice.course(0.0, by, points);
    let (first, last) = (out[0].0, out[out.len() - 1].0);
    out.insert(0, ((-OUT, first.1), 0.0));
    out.push(((OUT, last.1), 0.0));
    out
}

/// Where a polyline of `Pull`s has its `y` at a given `x` (interpolating the first crossing).
fn y_at(coast: &[Pull], x: f32) -> f32 {
    for w in coast.windows(2) {
        let (a, b) = (w[0].0, w[1].0);
        if (a.0 <= x && x <= b.0) || (b.0 <= x && x <= a.0) {
            let dx = b.0 - a.0;
            let t = if dx.abs() > 1e-3 { (x - a.0) / dx } else { 0.5 };
            return a.1 + (b.1 - a.1) * t;
        }
    }
    -700.0
}

/// Where a monotone-in-`y` side of a coast has its `x` at a given `y`.
fn x_at(side: &[Pull], y: f32) -> f32 {
    for w in side.windows(2) {
        let (a, b) = (w[0].0, w[1].0);
        if (a.1 <= y && y <= b.1) || (b.1 <= y && y <= a.1) {
            let dy = b.1 - a.1;
            let t = if dy.abs() > 1e-3 { (y - a.1) / dy } else { 0.5 };
            return a.0 + (b.0 - a.0) * t;
        }
    }
    side[side.len() / 2].0.0
}

/// An organic 3-point island around `(cx, cy)`, aligned along `(dx, dy)` with curvature `arc`.
pub(super) fn islet(
    dice: &mut Dice,
    cx: f32,
    cy: f32,
    dir: Point,
    len: f32,
    mid: f32,
) -> Vec<Pull> {
    let end_a = dice.near(mid * 0.62, mid * 0.16).max(46.0);
    let end_b = dice.near(mid * 0.62, mid * 0.16).max(46.0);
    let arc = dice.near(0.0, 42.0);
    let perp = (-dir.1, dir.0);
    vec![
        (
            (
                cx - dir.0 * len + perp.0 * arc,
                cy - dir.1 * len + perp.1 * arc,
            ),
            end_a,
        ),
        ((cx - perp.0 * arc * 0.4, cy - perp.1 * arc * 0.4), mid),
        (
            (
                cx + dir.0 * len + perp.0 * arc,
                cy + dir.1 * len + perp.1 * arc,
            ),
            end_b,
        ),
    ]
}

/// One long shore with sweeping curves, capes and coves, below the middle.
pub(super) fn open(rng: &mut Rng, loose: f32) -> Plan {
    let mut dice = Dice { rng, loose };
    let base = dice.near(-700.0, 170.0);
    let tilt = dice.near(0.0, 0.22);
    let bow = dice.near(0.0, 520.0);
    let wave = dice.near(0.0, 380.0);
    let capes = features(&mut dice, 4, (-3600.0, 3600.0), (650.0, 1500.0), 560.0);
    let n = 11i32;
    let points: Vec<Point> = (-n..=n)
        .map(|k| {
            let x = 390.0 * k as f32;
            let u = x / 4000.0;
            let sweep = base + tilt * x + bow * u * u + wave * u * (1.0 - u * u) * 2.5;
            let local = if x.abs() < 600.0 { 70.0 } else { 155.0 };
            let mut y = sweep + offset_from(x, &capes) + dice.near(0.0, local);
            // Keep the starting site dry and the sea within reach of the middle.
            if x.abs() < 650.0 {
                y = y.min(-430.0);
            }
            if x.abs() < 420.0 {
                y = y.max(-960.0);
            }
            (x, y.clamp(-2750.0, 2000.0))
        })
        .collect();
    Plan {
        sea: Some((shore(&mut dice, 55.0, &points), INLAND.to_vec())),
        pieces: 1,
        ..Plan::default()
    }
}

/// Key dimensions of a generated bay so a river and island fit its actual shore.
struct BayShape {
    cx: f32,
    left_w: f32,
    right_w: f32,
    coast: Vec<Pull>,
}

/// A bay below the middle, between two asymmetric headlands.
fn round_bay(dice: &mut Dice) -> BayShape {
    let cx = dice.near(0.0, 240.0);
    let apex_y = dice.near(-600.0, 145.0);
    let bay_scale = dice.near(1.0, 0.16);
    let left_w = dice.near(1250.0, 230.0) * bay_scale;
    let right_w = dice.near(1250.0, 230.0) * bay_scale;
    let head_base = dice.near(-1750.0, 340.0);
    let flank_base = dice.near(-1200.0, 400.0);
    let tilt = dice.near(0.0, 0.15);
    let side = |dice: &mut Dice, dir: f32, w: f32| -> Vec<Point> {
        let head_w = dice.near(600.0, 190.0);
        let head_y =
            (head_base + tilt * dir * 1700.0 + dice.near(0.0, 320.0)).clamp(-2600.0, -1150.0);
        let skew = dice.near(0.0, 160.0);
        let outer_y =
            (flank_base + tilt * dir * 2600.0 + dice.near(0.0, 340.0)).clamp(-2500.0, 300.0);
        let edge_y =
            (outer_y + tilt * dir * 1100.0 + dice.near(-80.0, 380.0)).clamp(-2700.0, 950.0);
        let outer_mid_y = (outer_y + edge_y) * 0.5 + dice.near(0.0, 320.0);
        let shoulder_y = apex_y - dice.near(440.0, 140.0);
        let inner_y = apex_y - dice.near(85.0, 50.0);
        let x = |d: f32| cx + dir * d;
        let head_a = (w + head_w * 0.45 + skew * 0.4).min(2450.0);
        let head_b = (head_a + head_w * 0.65).min(2900.0);
        let outer_d = (head_b + head_w * 0.55).min(3250.0);
        vec![
            (x(w * 0.5), inner_y.min(-430.0)),
            (x(w), shoulder_y.min(-460.0)),
            (x(head_a), head_y + dice.near(0.0, 100.0)),
            (x(head_b), head_y + dice.near(0.0, 100.0)),
            (x(outer_d), outer_y),
            (dir * 3650.0, outer_mid_y.clamp(-2600.0, 800.0)),
            (dir * 4300.0, edge_y),
        ]
    };
    let mut left_pts = side(dice, -1.0, left_w);
    left_pts.reverse();
    let right_pts = side(dice, 1.0, right_w);
    let mut points = left_pts;
    points.push((cx, apex_y));
    points.extend(right_pts);
    // Keep the starting site dry even after jitter.
    let mut coast = shore(dice, 75.0, &points);
    for (p, _) in &mut coast {
        if p.0.abs() < 460.0 && p.1 > -420.0 {
            p.1 = -420.0;
        }
    }
    BayShape {
        cx,
        left_w,
        right_w,
        coast,
    }
}

/// A bay with an island, and a river that reaches it beside the town.
pub(super) fn bay(rng: &mut Rng, loose: f32) -> Plan {
    let mut dice = Dice { rng, loose };
    let shape = round_bay(&mut dice);
    let half = dice.near(46.0, 8.0);
    let mouth_x = (shape.cx + shape.right_w * dice.near(0.58, 0.14)).max(540.0);
    let mouth_y = y_at(&shape.coast, mouth_x);
    let sea_x = mouth_x + dice.near(40.0, 80.0);
    let mid_x = (mouth_x + dice.near(-60.0, 140.0)).max(520.0);
    let mut river = dice.course(
        half,
        55.0,
        &[
            (sea_x, mouth_y - 520.0),
            (mouth_x, mouth_y + 40.0),
            (mid_x, (mouth_y + 580.0).max(-120.0)),
        ],
    );
    let top = river[river.len() - 1].0;
    let aim = dice.near(1150.0, 850.0).clamp(450.0, 2900.0);
    river.extend(turned(
        dice.leave(half, (top.1 + 520.0).max(450.0), top.0, aim),
        up,
    ));

    // Place the island offshore on the other side of the bay, within bridge reach of its shore.
    let ix = (shape.cx - shape.left_w * dice.near(0.28, 0.2)).min(mouth_x - 380.0);
    let shore_y = y_at(&shape.coast, ix);
    let mid_r = dice.near(102.0, 18.0);
    let channel = dice.near(142.0, 16.0);
    let iy = shore_y - channel - mid_r;
    let tilt = dice.near(0.0, 0.28);
    let norm = (1.0 + tilt * tilt).sqrt();
    let dir = (1.0 / norm, tilt / norm);
    let len = dice.near(170.0, 42.0).min(shape.left_w * 0.19);
    let mut island = islet(&mut dice, ix, iy, dir, len, mid_r);

    let mut coast = shape.coast;
    if dice.rng.below(2) == 1 {
        coast = turned(coast, left);
        coast.reverse();
        river = turned(river, left);
        island = turned(island, left);
    }
    Plan {
        sea: Some((coast, INLAND.to_vec())),
        rivers: vec![river],
        islands: vec![island],
        pieces: 3,
    }
}

/// The bay alone, for hills to stand behind.
pub(super) fn cove(rng: &mut Rng, loose: f32) -> Plan {
    let mut dice = Dice { rng, loose };
    let mut coast = round_bay(&mut dice).coast;
    if dice.rng.below(2) == 1 {
        coast = turned(coast, left);
        coast.reverse();
    }
    Plan {
        sea: Some((coast, INLAND.to_vec())),
        pieces: 1,
        ..Plan::default()
    }
}

/// Land that runs out into the sea from above, the middle near its end, and an island beside it.
pub(super) fn peninsula(rng: &mut Rng, loose: f32) -> Plan {
    let mut dice = Dice { rng, loose };
    let tip_y = dice.near(-960.0, 200.0);
    let tip_x = dice.near(0.0, 320.0);
    let lean_top = dice.near(0.0, 680.0);
    let bend_mid = dice.near(0.0, 360.0);
    let base_w = dice.near(1480.0, 320.0);
    let neck_w = dice.near(1020.0, 220.0);
    let neck_y = dice.near(2150.0, 520.0);
    let body_w = dice.near(980.0, 140.0);
    let left_scale = dice.near(1.0, 0.14);
    let right_scale = dice.near(1.0, 0.14);
    let left_capes = features(&mut dice, 3, (-400.0, 3600.0), (500.0, 1100.0), 260.0);
    let right_capes = features(&mut dice, 3, (-400.0, 3600.0), (500.0, 1100.0), 260.0);

    let spine = |y: f32| -> f32 {
        if y >= 0.0 {
            let t = (y / 4300.0).clamp(0.0, 1.0);
            lean_top * t * t + bend_mid * t * (1.0 - t) * 4.0
        } else {
            let t = (y / tip_y).clamp(0.0, 1.0);
            tip_x * t * t
        }
    };
    let half_width = |y: f32| -> f32 {
        if y >= neck_y {
            let t = ((y - neck_y) / (4300.0 - neck_y)).clamp(0.0, 1.0);
            neck_w + (base_w - neck_w) * t
        } else if y >= 0.0 {
            let t = (y / neck_y).clamp(0.0, 1.0);
            body_w + (neck_w - body_w) * t
        } else {
            let t = (y / tip_y).clamp(0.0, 1.0);
            body_w * (1.0 - 0.55 * t * t)
        }
    };

    let ys = [
        4300.0,
        3600.0,
        2900.0,
        2200.0,
        1550.0,
        950.0,
        400.0,
        -120.0,
        tip_y * 0.72,
    ];
    let make_side = |dice: &mut Dice, dir: f32, scale: f32, capes: &[Feature]| -> Vec<Pull> {
        let mut pts: Vec<Point> = ys
            .iter()
            .map(|&y| {
                let mut w = half_width(y) * scale + offset_from(y, capes);
                w = w.clamp(420.0, 2100.0);
                // Keep the starting site dry and the sea within reach of the middle.
                let mut x = spine(y) + dir * w;
                if y.abs() < 450.0 {
                    if dir > 0.0 {
                        x = x.clamp(440.0, 1020.0);
                    } else {
                        x = x.clamp(-1020.0, -440.0);
                    }
                }
                (x.clamp(-3100.0, 3100.0), y)
            })
            .collect();
        pts.insert(0, (pts[0].0, OUT));
        let mut course = dice.course(0.0, 75.0, &pts);
        course[0].0 = (course[1].0.0, OUT);
        // Re-enforce starting site clearance after jitter.
        for (p, _) in &mut course {
            if p.1.abs() < 400.0 {
                if dir > 0.0 {
                    p.0 = p.0.clamp(430.0, 1040.0);
                } else {
                    p.0 = p.0.clamp(-1040.0, -430.0);
                }
            }
        }
        course
    };

    let left_side = make_side(&mut dice, -1.0, left_scale, &left_capes);
    let right_side = make_side(&mut dice, 1.0, right_scale, &right_capes);

    let tip_blunt = dice.near(240.0, 110.0);
    let tip_pts = [
        (tip_x - tip_blunt, tip_y + dice.near(45.0, 45.0)),
        (tip_x, tip_y),
        (tip_x + tip_blunt, tip_y + dice.near(45.0, 45.0)),
    ];
    let tip = dice.course(0.0, 55.0, &tip_pts);

    // Place the island offshore along one flank, within bridge reach of its actual shore.
    let on_left = dice.rng.below(2) == 1;
    let flank = if on_left { &left_side } else { &right_side };
    let sign = if on_left { -1.0 } else { 1.0 };
    let iy = dice.near(560.0, 620.0);
    let shore_x = x_at(flank, iy);
    let mid_r = dice.near(102.0, 20.0);
    let channel = dice.near(138.0, 20.0);
    let ix = shore_x + sign * (channel + mid_r);
    let tilt = dice.near(0.0, 0.35);
    let norm = (1.0 + tilt * tilt).sqrt();
    let dir = (tilt / norm, 1.0 / norm);
    let len = dice.near(185.0, 48.0);
    let island = islet(&mut dice, ix, iy, dir, len, mid_r);

    let mut coast = left_side;
    coast.extend(tip);
    coast.extend(right_side.into_iter().rev());
    Plan {
        sea: Some((coast, Vec::new())),
        islands: vec![island],
        pieces: 2,
        ..Plan::default()
    }
}
