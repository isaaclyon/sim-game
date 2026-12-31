//! The shapes some kinds are made of: a square with streets leaving its corners, a street winding
//! through the middle, crescents and cul-de-sacs.

use super::draft::{APART, Face, Rule, STREET};
use super::ring::{Frame, Loop, dot, left, off, towards, unit};
use super::split::{Cut, line_of};
use super::{Work, first};
use crate::geometry::{Point, Shape, dist, lerp};

/// Radius of a turning circle, metres.
const CIRCLE: f32 = 18.0;
/// A quarter this small, square metres, has no room for a square or a street of its own through it.
const ROOM_FOR_SQUARE: f32 = 26_000.0;
const ROOM_FOR_COLLECTOR: f32 = 30_000.0;

impl Work<'_> {
    /// The largest ground nothing stands on.
    fn largest(&self) -> Option<Face> {
        (self.draft.faces(&self.region).into_iter()).find(|f| !f.lived_in && !f.whole)
    }

    /// The point of `ground` farthest from its edge, or nearly: the middle of its widest part, drawn
    /// towards the middle of it all.
    fn middle(&self, ground: &Loop, f: &Frame) -> (Point, f32) {
        let edge = super::closed(&ground.pts);
        let side = left(f.along);
        let mut best = (f.centre, f32::MIN, 0.0);
        for i in -8..=8 {
            for j in -8..=8 {
                let p = off(
                    off(f.centre, f.along, f.long * i as f32 / 18.0),
                    side,
                    f.short * j as f32 / 18.0,
                );
                if !crate::poly::contains(&ground.pts, p) {
                    continue;
                }
                let room = super::ring::nearest(&edge, p).0;
                let score = room.min(0.32 * f.short) - 0.25 * dist(p, f.centre);
                if score > best.1 {
                    best = (p, score, room);
                }
            }
        }
        (best.0, best.2)
    }

    /// A market square, with a street leaving each corner along one of its sides.
    pub(super) fn square(&mut self, long: f32, wide: f32) {
        let Some(face) = self.largest() else {
            return;
        };
        let ground = Loop::new(&face.ring);
        let f = ground.frame();
        let (centre, room) = self.middle(&ground, &f);
        if ground.area() < ROOM_FOR_SQUARE || room < long * 0.5 + APART {
            return;
        }
        let class = first(self.kind.main, self.draft.site);
        for attempt in 0..6 {
            let loose = if self.kind.regular { 0.0 } else { 1.0 };
            let tilt = loose * self.rng.range(-0.35, 0.35);
            let side = left(f.along);
            let u = unit((f.along.0 + side.0 * tilt, f.along.1 + side.1 * tilt));
            let v = left(u);
            let shake = |w: &mut Self| loose * w.rng.range(-4.0, 4.0);
            let mut corners = Vec::new();
            for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                let (dx, dy) = (shake(self), shake(self));
                corners.push(off(off(centre, u, x * long + dx), v, y * wide + dy));
            }
            let sides: Vec<Shape> = (0..4)
                .map(|i| Shape {
                    a: corners[i],
                    b: corners[(i + 1) % 4],
                    control: None,
                })
                .collect();
            let before = self.draft.clone();
            let free = Rule {
                over: false,
                apart: 20.0,
            };
            if !self.draft.lay(&sides, class, free) {
                continue;
            }
            // Turned the other way every other time, so not all squares spin alike.
            let clockwise = self.rng.below(2) == 0;
            let mut mains = Vec::new();
            for i in 0..4 {
                let (a, b) = (corners[i], corners[(i + 1) % 4]);
                let (from, d) = if clockwise {
                    (b, towards(a, b))
                } else {
                    (a, towards(b, a))
                };
                mains.extend(self.radial(&ground, from, d));
            }
            // One way out would make it a dead end; the last tries take what they get.
            if mains.len() < if attempt < 4 { 3 } else { 2 } {
                self.draft = before;
                continue;
            }
            self.grain.get_or_insert(u);
            self.heart = Some(centre);
            self.open.push(centre);
            self.mains.extend(mains);
            self.square = Some(corners);
            return;
        }
    }

    /// A street from `from` to the edge of `ground`, about in direction `d`.
    fn radial(&mut self, ground: &Loop, from: Point, d: Point) -> Option<Vec<Point>> {
        let class = first(self.kind.main, self.draft.site);
        let gap = self.kind.gap;
        let joints = self.draft.joints(2);
        let meets = self.draft.joints(3);
        let side = left(d);
        let mut ways = Vec::new();
        for k in -7..=7 {
            let lean = k as f32 * 0.09;
            let way = unit((d.0 + side.0 * lean, d.1 + side.1 * lean));
            let Some((j, mut q)) = ground.ray(from, way) else {
                continue;
            };
            let near = (joints.iter().copied())
                .filter(|&p| dist(p, q) < gap)
                .min_by(|&a, &b| dist(a, q).total_cmp(&dist(b, q)));
            let mut cost = lean.abs() + self.rng.unit() * 0.25;
            if let Some(joint) = near {
                // A road that comes in there goes on to the square.
                if !meets.contains(&joint) || self.draft.arms(joint) > 3 {
                    continue;
                }
                q = joint;
                cost -= 0.35;
            }
            let square = super::ring::cross(towards(from, q), ground.dir(j)).abs();
            cost += 1.2 * (1.0 - square);
            ways.push((cost, q));
        }
        ways.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, q) in ways {
            let len = dist(from, q);
            let by = if self.kind.regular {
                0.0
            } else {
                len * self.rng.range(-0.09, 0.09)
            };
            let bend = off(lerp(from, q, 0.5), left(towards(from, q)), by);
            let shape = Shape {
                a: from,
                b: q,
                control: (by.abs() > 3.0).then_some(bend),
            };
            if ground.holds(&line_of(&[shape])) && self.draft.lay(&[shape], class, STREET) {
                let line = std::iter::once(from).chain(shape.segments().map(|s| s.3));
                return Some(line.collect());
            }
        }
        None
    }

    /// The street the others branch from, the long way through, and past `by` if it can.
    pub(super) fn collector(&mut self, by: Option<Point>) {
        let Some(face) = self.largest() else {
            return;
        };
        let ground = Loop::new(&face.ring);
        let f = ground.frame();
        if ground.area() < ROOM_FOR_COLLECTOR || f.short < 1.7 * self.kind.depth {
            return;
        }
        let class = first(self.kind.main, self.draft.site);
        let cut = Cut {
            along: left(f.along),
            pieces: 2,
            way: self.kind.way,
            sway: (0.30 * f.short).min(75.0),
            by,
        };
        let Some(line) = self.cut(&ground, &cut, class) else {
            return;
        };
        if self.kind.regular {
            self.grain
                .get_or_insert_with(|| towards(line[0], line[line.len() - 1]));
        }
        self.heart = Some(middle_of(&line));
        self.mains.push(line);
    }

    fn quota(&mut self, hectares: f32, used: usize) -> bool {
        let most = self.size / 10_000.0 / hectares.max(0.1);
        hectares > 0.0 && (used as f32) < most
    }

    /// A crescent off the longest side of `ground`, where it is deep enough for a block inside it
    /// and one behind.
    pub(super) fn crescent(&mut self, ground: &Loop, f: &Frame) -> bool {
        let k = self.kind;
        if !self.quota(k.crescents, self.crescents)
            || f.short < 1.95 * k.depth
            || f.long < k.length + 1.5 * k.depth
            || self.rng.unit() < 0.3
        {
            return false;
        }
        let across = left(f.along);
        let joints = self.draft.joints(2);
        let mut ways = Vec::new();
        for i in 0..ground.pts.len() {
            let inward = left(ground.dir(i));
            if dot(inward, across).abs() < 0.9 {
                continue;
            }
            let p = ground.pts[i];
            let off_middle = dot((p.0 - f.centre.0, p.1 - f.centre.1), f.along).abs() / f.long;
            let main = (self.mains.iter()).any(|m| super::ring::nearest(m, p).0 < 1.0);
            let cost = off_middle + if main { 0.0 } else { 0.5 } + self.rng.unit() * 0.3;
            ways.push((cost, i, inward));
        }
        ways.sort_by(|a, b| a.0.total_cmp(&b.0));
        let class = first(k.street, self.draft.site);
        for (_, i, inward) in ways.into_iter().step_by(3).take(8) {
            let half = self.rng.range(0.42, 0.55) * k.length;
            let deep = (f.short * 0.5).clamp(k.depth, 1.25 * k.depth);
            // Both feet stand on the street, however it bends there.
            let foot = |way: f32| {
                let base = off(ground.pts[i], ground.dir(i), way * half);
                let from = off(base, inward, 40.0);
                let (_, q) = ground.ray(from, (-inward.0, -inward.1))?;
                (dist(q, base) < 34.0).then_some(q)
            };
            let (Some(p), Some(q)) = (foot(-1.0), foot(1.0)) else {
                continue;
            };
            if joints.iter().any(|&j| dist(j, p).min(dist(j, q)) < k.gap) {
                continue;
            }
            // Deeper where the street it leaves bends away from it.
            let (c1, c2) = (off(p, inward, 1.25 * deep), off(q, inward, 1.25 * deep));
            let top = lerp(c1, c2, 0.5);
            let shapes = [
                Shape {
                    a: p,
                    control: Some(c1),
                    b: top,
                },
                Shape {
                    a: top,
                    control: Some(c2),
                    b: q,
                },
            ];
            if ground.holds(&line_of(&shapes)) && self.draft.lay(&shapes, class, STREET) {
                self.crescents += 1;
                return true;
            }
        }
        false
    }

    /// A cul-de-sac into the middle of ground too deep for one block and too short for rows.
    pub(super) fn close_in(&mut self, ground: &Loop, f: &Frame) -> bool {
        let k = self.kind;
        let around = CIRCLE + 38.0;
        if !self.quota(k.closes, self.closes)
            || f.short < 2.0 * around
            || !self.roomy(f)
            || f.short > 2.7 * k.depth
            || f.long > 3.2 * k.depth
            || self.rng.unit() < 0.25
        {
            return false;
        }
        let joints = self.draft.joints(2);
        let edge = super::closed(&ground.pts);
        let mut ways = Vec::new();
        for i in 0..ground.pts.len() {
            let p = ground.pts[i];
            if joints.iter().any(|&j| dist(j, p) < k.gap) {
                continue;
            }
            let d = left(ground.dir(i));
            let Some((_, q)) = ground.ray(p, d) else {
                continue;
            };
            // The tip stops a row of lots short of the street behind.
            let len = dist(p, q) - 38.0;
            let o = off(p, d, len - CIRCLE);
            let room = super::ring::nearest(&edge, o).0;
            if !(70.0..=170.0).contains(&len) || room < CIRCLE + 32.0 {
                continue;
            }
            let cost = dist(o, f.centre) / f.short + self.rng.unit() * 0.2;
            ways.push((cost, p, off(p, d, len), o));
        }
        ways.sort_by(|a, b| a.0.total_cmp(&b.0));
        let class = first(k.street, self.draft.site);
        for (_, p, tip, o) in ways.into_iter().step_by(2).take(8) {
            let shapes = turning_circle(p, tip);
            let rule = Rule {
                over: false,
                apart: 30.0,
            };
            if self.draft.lay_loop(&shapes, class, rule) {
                self.closes += 1;
                self.open.push(o);
                return true;
            }
        }
        false
    }
}

/// A street from `a` that ends in a circle reaching `tip`.
fn turning_circle(a: Point, tip: Point) -> Vec<Shape> {
    let d = towards(a, tip);
    let side = left(d);
    let r = CIRCLE;
    let o = off(tip, d, -r);
    let neck = off(o, d, -r);
    let ring = [neck, off(o, side, -r), tip, off(o, side, r)];
    let mut out = vec![Shape {
        a,
        b: neck,
        control: None,
    }];
    out.extend((0..4).map(|i| {
        let (p, q) = (ring[i], ring[(i + 1) % 4]);
        // A little inside the tangents' corner, which one curve a quarter would overshoot.
        let corner = (p.0 + q.0 - o.0, p.1 + q.1 - o.1);
        Shape {
            a: p,
            b: q,
            control: Some(lerp(o, corner, 0.94)),
        }
    }));
    out
}

/// The point half way along a line.
pub(super) fn middle_of(line: &[Point]) -> Point {
    let len: f32 = line.windows(2).map(|w| dist(w[0], w[1])).sum();
    let mut left = len / 2.0;
    for w in line.windows(2) {
        let step = dist(w[0], w[1]);
        if left <= step {
            return lerp(w[0], w[1], left / step.max(1e-3));
        }
        left -= step;
    }
    line[line.len() - 1]
}
