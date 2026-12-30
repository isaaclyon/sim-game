//! A closed line of points, counter-clockwise, and what the planner asks of one.

use crate::geometry::{Point, dist, lerp, project};
use crate::poly;

pub(super) fn sub(a: Point, b: Point) -> Point {
    (a.0 - b.0, a.1 - b.1)
}
/// `p` moved `t` along `d`.
pub(super) fn off(p: Point, d: Point, t: f32) -> Point {
    (p.0 + d.0 * t, p.1 + d.1 * t)
}
pub(super) fn dot(a: Point, b: Point) -> f32 {
    a.0 * b.0 + a.1 * b.1
}
pub(super) fn cross(a: Point, b: Point) -> f32 {
    a.0 * b.1 - a.1 * b.0
}
pub(super) fn left(d: Point) -> Point {
    (-d.1, d.0)
}
pub(super) fn unit(p: Point) -> Point {
    let len = p.0.hypot(p.1).max(1e-6);
    (p.0 / len, p.1 / len)
}
/// The unit direction from `a` to `b`.
pub(super) fn towards(a: Point, b: Point) -> Point {
    unit(sub(b, a))
}

/// The distance from `p` to the line of points `line`, and the point of it nearest.
pub(super) fn nearest(line: &[Point], p: Point) -> (f32, Point) {
    let mut best = (f32::MAX, p);
    for w in line.windows(2) {
        let at = lerp(w[0], w[1], project(w[0], w[1], p));
        let d = dist(at, p);
        if d < best.0 {
            best = (d, at);
        }
    }
    best
}

/// Where the ray from `p` along unit `d` first meets the segment `a`–`b`, in metres past `min`.
pub(super) fn hit(p: Point, d: Point, a: Point, b: Point, min: f32) -> Option<f32> {
    let e = sub(b, a);
    let denom = cross(d, e);
    if denom.abs() < 1e-6 {
        return None;
    }
    let g = sub(a, p);
    let (t, s) = (cross(g, e) / denom, cross(g, d) / denom);
    (t > min && (0.0..=1.0).contains(&s)).then_some(t)
}

/// The smallest rectangle round some points, turned as they lie.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub centre: Point,
    /// Unit direction of its long side.
    pub along: Point,
    pub long: f32,
    pub short: f32,
}

/// A ring's points at most `STEP` apart.
pub(super) struct Loop {
    pub pts: Vec<Point>,
    /// Twice the area swept from the first point to each.
    sweep: Vec<f64>,
}

const STEP: f32 = 7.0;

impl Loop {
    pub fn new(ring: &[Point]) -> Self {
        let mut pts = Vec::new();
        for (i, &a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            let n = (dist(a, b) / STEP).ceil().max(1.0) as u32;
            pts.extend((0..n).map(|k| lerp(a, b, k as f32 / n as f32)));
        }
        let mut sum = 0.0;
        let mut sweep = vec![0.0];
        for w in pts.windows(2) {
            sum += Self::swept(pts[0], w[0], w[1]);
            sweep.push(sum);
        }
        Self { pts, sweep }
    }

    fn swept(o: Point, a: Point, b: Point) -> f64 {
        f64::from(cross(sub(a, o), sub(b, o)))
    }

    pub fn area(&self) -> f32 {
        self.sweep.last().map_or(0.0, |&s| s as f32 / 2.0)
    }

    /// The share of the area right of the straight line from point `i` to `q` on the edge after `j`,
    /// going round from `i` to `j`.
    pub fn share(&self, i: usize, j: usize, q: Point) -> f32 {
        let o = self.pts[0];
        let turn = |i: usize, j: usize| self.sweep[j] - self.sweep[i];
        let part = if i <= j {
            turn(i, j)
        } else {
            turn(i, self.pts.len() - 1) + turn(0, j)
        };
        let part = part + Self::swept(o, self.pts[j], q) + Self::swept(o, q, self.pts[i]);
        (part as f32 / 2.0) / self.area().max(1.0)
    }

    /// Whether a street lies inside: its ends are on the edge or in it.
    pub fn holds(&self, line: &[Point]) -> bool {
        let edge: Vec<Point> = self.pts.iter().chain(&self.pts[..1]).copied().collect();
        line.windows(2).all(|w| {
            [0.0, 0.5, 1.0].iter().all(|&t| {
                let p = lerp(w[0], w[1], t);
                poly::contains(&self.pts, p) || nearest(&edge, p).0 < 1.5
            })
        })
    }

    /// Whether the edge turns within three points of point `i`.
    pub fn bends(&self, i: usize) -> bool {
        let n = self.pts.len();
        dot(self.dir((i + n - 3) % n), self.dir((i + 2) % n)) < 0.93
    }

    /// Unit direction of the edge after point `i`.
    pub fn dir(&self, i: usize) -> Point {
        towards(self.pts[i], self.pts[(i + 1) % self.pts.len()])
    }

    /// The first edge a ray from `p` meets, by its first point, and where.
    pub fn ray(&self, p: Point, d: Point) -> Option<(usize, Point)> {
        let n = self.pts.len();
        let mut best: Option<(f32, usize)> = None;
        for j in 0..n {
            if let Some(t) = hit(p, d, self.pts[j], self.pts[(j + 1) % n], 4.0)
                && best.is_none_or(|b| t < b.0)
            {
                best = Some((t, j));
            }
        }
        best.map(|(t, j)| (j, off(p, d, t)))
    }

    pub fn frame(&self) -> Frame {
        frame(&self.pts)
    }
}

/// The rectangle round some points with a side along unit `u`.
pub(super) fn frame_along(pts: &[Point], u: Point) -> Frame {
    let v = left(u);
    let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for &p in pts {
        let (x, y) = (dot(p, u), dot(p, v));
        r = [r[0].min(x), r[1].min(y), r[2].max(x), r[3].max(y)];
    }
    let (w, h) = (r[2] - r[0], r[3] - r[1]);
    let (x, y) = ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
    let centre = (u.0 * x + v.0 * y, u.1 * x + v.1 * y);
    let (along, long, short) = if w >= h { (u, w, h) } else { (v, h, w) };
    Frame {
        centre,
        along,
        long,
        short,
    }
}

pub(super) fn frame(pts: &[Point]) -> Frame {
    let mut best: Option<(f32, Frame)> = None;
    // Every 6 degrees or so is as close as a street needs; turns by a fixed step without
    // trigonometry, the same on every machine.
    let (c, s) = (0.994_522, 0.104_528);
    let mut u: Point = (1.0, 0.0);
    for _ in 0..15 {
        let f = frame_along(pts, u);
        if best.as_ref().is_none_or(|b| f.long * f.short < b.0) {
            best = Some((f.long * f.short, f));
        }
        u = unit((u.0 * c - u.1 * s, u.1 * c + u.0 * s));
    }
    best.expect("fifteen tries").1
}

pub(super) fn area(ring: &[Point]) -> f32 {
    poly::area(&poly::ring(ring.iter().copied()))
}

/// `line` without points nearer than `tolerance` to the line through the points kept.
pub(super) fn simplified(line: &[Point], tolerance: f32) -> Vec<Point> {
    if line.len() < 3 {
        return line.to_vec();
    }
    let ends = [line[0], line[line.len() - 1]];
    let (mut far, mut at) = (0.0, 0);
    for (i, &p) in line.iter().enumerate() {
        let d = nearest(&ends, p).0;
        if d > far {
            (far, at) = (d, i);
        }
    }
    if far <= tolerance {
        return ends.to_vec();
    }
    let mut out = simplified(&line[..=at], tolerance);
    out.pop();
    out.extend(simplified(&line[at..], tolerance));
    out
}

/// The same for a ring.
pub(super) fn simplified_ring(ring: &[Point], tolerance: f32) -> Vec<Point> {
    let far = (0..ring.len())
        .max_by(|&i, &j| dist(ring[0], ring[i]).total_cmp(&dist(ring[0], ring[j])))
        .unwrap_or(0);
    let mut out = simplified(&ring[..=far], tolerance);
    out.pop();
    let back: Vec<Point> = ring[far..].iter().chain(&ring[..1]).copied().collect();
    out.extend(simplified(&back, tolerance));
    out.pop();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const L: [Point; 6] = [
        (0.0, 0.0),
        (200.0, 0.0),
        (200.0, 100.0),
        (100.0, 100.0),
        (100.0, 200.0),
        (0.0, 200.0),
    ];

    #[test]
    fn a_line_across_a_loop_shares_out_its_area() {
        let square = Loop::new(&[(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)]);
        assert!((square.area() - 10_000.0).abs() < 1.0);
        let i = (0..square.pts.len())
            .min_by(|&a, &b| {
                let d = |k: usize| dist(square.pts[k], (30.0, 0.0));
                d(a).total_cmp(&d(b))
            })
            .unwrap();
        let (j, q) = square.ray(square.pts[i], (0.0, 1.0)).unwrap();
        // Going round from the south side to the north side is everything east of the line.
        let east = 1.0 - square.pts[i].0 / 100.0;
        assert!((square.share(i, j, q) - east).abs() < 1e-3);
        assert!((square.share(j, i, square.pts[i]) - (1.0 - east)).abs() < 0.1);
    }

    #[test]
    fn a_frame_lies_along_the_long_side() {
        let f = frame(&[(0.0, 0.0), (300.0, 0.0), (300.0, 80.0), (0.0, 80.0)]);
        assert_eq!((f.long, f.short), (300.0, 80.0));
        assert!(f.along.1.abs() < 1e-3);
    }

    #[test]
    fn simplifying_keeps_the_corners() {
        let dense = Loop::new(&L).pts;
        assert_eq!(simplified_ring(&dense, 2.0).len(), 6);
    }
}
