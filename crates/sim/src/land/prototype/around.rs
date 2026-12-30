//! The water past the map: every river and coast that leaves it runs on, read off the map's own
//! heights at its edge, so the two always meet.

use super::super::{BED, EDGE, FALL};
use super::frame::{Frame, noise};
use crate::geometry::{Point, lerp, project};
use crate::rng::mix;

/// Distances from water are kept up to this far, metres.
pub(super) const FAR: f32 = 200.0;
/// Length of one piece of a river or shore, metres.
const PIECE: f32 = 64.0;
/// How far inside the map the way it leaves is read, in points of its grid.
const INSIDE: usize = 12;

struct Path {
    line: Vec<Point>,
    half: f32,
}

pub(super) struct Around {
    map: Frame,
    /// Metres from the water's edge at each of the map's points, negative in it.
    inside: Vec<f32>,
    rivers: Vec<Path>,
    /// Rings of sea past the map.
    seas: Vec<Vec<Point>>,
    shores: Vec<Path>,
}

impl Around {
    /// `heights` are the map's in centimetres, `world` how far anything is asked about.
    pub fn new(map: Frame, heights: &[i16], world: Frame, seed: u64) -> Self {
        let inside = (heights.iter())
            .map(|&h| f32::from(h - EDGE).min(f32::from(-EDGE)) / FALL)
            .collect();
        let mut out = Self {
            map,
            inside,
            rivers: Vec::new(),
            seas: Vec::new(),
            shores: Vec::new(),
        };
        let (c, r) = (map.cols, map.rows);
        // Anticlockwise, y up, and which way is out.
        let rim: Vec<(usize, Point)> = (0..c - 1)
            .map(|i| (i, (0.0, -1.0)))
            .chain((0..r - 1).map(|j| (j * c + c - 1, (1.0, 0.0))))
            .chain((1..c).rev().map(|i| ((r - 1) * c + i, (0.0, 1.0))))
            .chain((1..r).rev().map(|j| (j * c, (-1.0, 0.0))))
            .collect();
        let n = rim.len();
        let wet = |k: usize| heights[rim[k % n].0] < EDGE;
        let Some(dry) = (0..n).find(|&k| !wet(k)) else {
            return out;
        };
        let mut k = dry;
        while k < dry + n {
            if !wet(k) {
                k += 1;
                continue;
            }
            let from = k;
            while wet(k) {
                k += 1;
            }
            let to = k - 1;
            let seed = mix(seed, from as u64);
            let sea = (from..=to).any(|k| heights[rim[k % n].0] < BED);
            if sea {
                let ends = [from, to].map(|k| rim[k % n]);
                // Both shores leave by one side: a peninsula, which widens into its mainland.
                let neck = ends[0].1 == ends[1].1 && to - from > 2 * c;
                let flare = if neck { 1.1 } else { 0.0 };
                let [a, b] = [0, 1].map(|e| {
                    let along = if e == 0 { flare } else { -flare };
                    out.leave(heights, ends[e], along, world, mix(seed, e as u64))
                });
                let mut ring: Vec<Point> = a.iter().rev().copied().collect();
                ring.extend((from + 1..to).map(|k| map.at(rim[k % n].0)));
                ring.extend(&b);
                ring.extend(corners(world, b[b.len() - 1], a[a.len() - 1]));
                out.seas.push(ring);
                out.shores
                    .extend([a, b].map(|line| Path { line, half: 0.0 }));
            } else {
                let half = (to - from + 1) as f32 * map.cell / 2.0;
                let line = out.leave(heights, rim[(from + to) / 2 % n], 0.0, world, seed);
                out.rivers.push(Path { line, half });
            }
        }
        out
    }

    /// A line that leaves the map at grid point `at` and wanders outwards until it is off `world`.
    /// `aside` turns it anticlockwise along the map's edge.
    fn leave(
        &self,
        heights: &[i16],
        (at, way): (usize, Point),
        aside: f32,
        world: Frame,
        seed: u64,
    ) -> Vec<Point> {
        let start = self.map.at(at);
        let along = (-way.1, way.0);
        // The water's nearest edge, or middle, a little further in.
        let c = self.map.cols as i64;
        let inward = -(way.0 as i64 + way.1 as i64 * c) * INSIDE as i64;
        let side = along.0 as i64 + along.1 as i64 * c;
        let wet = |s: i64| {
            let k = at as i64 + inward + s * side;
            heights.get(k as usize).is_some_and(|&h| h < EDGE)
        };
        let mut lean = 0.0;
        if let Some(s) = (0..40i64).flat_map(|s| [s, -s]).find(|&s| wet(s)) {
            let (mut lo, mut hi) = (s, s);
            while wet(lo - 1) && s - lo < 40 {
                lo -= 1;
            }
            while wet(hi + 1) && hi - s < 40 {
                hi += 1;
            }
            // A side longer than a river is wide is the sea: its shore is the near end.
            let there = if hi - lo < 40 {
                (lo + hi) as f32 / 2.0
            } else if s - lo < hi - s {
                lo as f32
            } else {
                hi as f32
            };
            lean = (-there / INSIDE as f32).clamp(-1.2, 1.2);
        }
        let mut line = vec![start];
        let mut p = start;
        for k in 0..4000 {
            let gone = k as f32 * PIECE;
            let free = gone / (gone + 900.0);
            let bend = noise(seed, (gone, 0.0), 2300.0) + 0.45 * noise(seed, (gone, 9000.0), 800.0);
            let turn = lean * (1.0 - free) + free * (aside + 3.2 * (bend - 0.72));
            let long = (1.0 + turn * turn).sqrt();
            p = (
                p.0 + PIECE * (way.0 + along.0 * turn) / long,
                p.1 + PIECE * (way.1 + along.1 * turn) / long,
            );
            line.push(p);
            if !world.holds(p) {
                break;
            }
        }
        line
    }

    /// Metres from the water's edge at every point of `f`, negative in it, at most `FAR`. On a
    /// grid coarser than the map's a point stands for all the map within half a cell.
    pub fn dry(&self, f: &Frame) -> Vec<f32> {
        let mut out = vec![FAR; f.len()];
        for path in self.rivers.iter().chain(&self.shores) {
            near(f, path, &mut out);
        }
        for ring in &self.seas {
            fill(f, ring, |k| out[k] = -out[k].abs());
        }
        let reach = (f.cell / self.map.cell / 2.0) as i64;
        for (k, out) in out.iter_mut().enumerate() {
            let p = f.at(k);
            if !self.map.holds(p) {
                continue;
            }
            let at = self.map.nearest(p);
            let (i, j) = ((at % self.map.cols) as i64, (at / self.map.cols) as i64);
            let mut least = f32::MAX;
            for nj in (j - reach).max(0)..=(j + reach).min(self.map.rows as i64 - 1) {
                for ni in (i - reach).max(0)..=(i + reach).min(self.map.cols as i64 - 1) {
                    least = least.min(self.inside[nj as usize * self.map.cols + ni as usize]);
                }
            }
            // The map's own distances stop where its banks are level with the plain.
            *out = if least >= f32::from(-EDGE) / FALL {
                FAR
            } else {
                least
            };
        }
        out
    }
}

/// The corners of `f` passed going clockwise from about `a` to about `b`, which are on its edge.
fn corners(f: Frame, a: Point, b: Point) -> Vec<Point> {
    let (m, far) = (f.middle(), f.far());
    let (hx, hy) = (far.0 - m.0, far.1 - m.1);
    // Anticlockwise from the lower left corner, one a side.
    let round = |p: Point| {
        let (x, y) = ((p.0 - m.0) / hx, (p.1 - m.1) / hy);
        if y.abs() >= x.abs() {
            if y < 0.0 {
                (x + 1.0) / 2.0
            } else {
                2.0 + (1.0 - x) / 2.0
            }
        } else if x > 0.0 {
            1.0 + (y + 1.0) / 2.0
        } else {
            3.0 + (1.0 - y) / 2.0
        }
    };
    let (from, mut to) = (round(a), round(b));
    if to > from {
        to -= 4.0;
    }
    let at = |k: i32| match k.rem_euclid(4) {
        0 => (f.x0, f.y0),
        1 => (far.0, f.y0),
        2 => far,
        _ => (f.x0, far.1),
    };
    let out: Vec<Point> = (-4..=4)
        .rev()
        .filter(|&k| (k as f32) < from && (k as f32) > to)
        .map(at)
        .collect();
    // A little outside, so that the edge itself is sea.
    out.into_iter().map(|p| lerp(m, p, 1.01)).collect()
}

fn near(f: &Frame, path: &Path, out: &mut [f32]) {
    let reach = path.half + FAR;
    for w in path.line.windows(2) {
        let cells = |a: f32, b: f32, origin: f32, n: usize| {
            let first = ((a.min(b) - reach - origin) / f.cell).ceil().max(0.0) as usize;
            let end = ((a.max(b) + reach - origin) / f.cell).floor().max(-1.0) + 1.0;
            first..(end as usize).min(n)
        };
        for j in cells(w[0].1, w[1].1, f.y0, f.rows) {
            for i in cells(w[0].0, w[1].0, f.x0, f.cols) {
                let k = j * f.cols + i;
                let p = f.at(k);
                let q = lerp(w[0], w[1], project(w[0], w[1], p));
                out[k] = out[k].min(crate::geometry::dist(p, q) - path.half);
            }
        }
    }
}

/// Calls `on` for every point of `f` inside `ring`.
fn fill(f: &Frame, ring: &[Point], mut on: impl FnMut(usize)) {
    for j in 0..f.rows {
        let y = f.y0 + j as f32 * f.cell;
        let mut cuts: Vec<f32> = (0..ring.len())
            .map(|k| (ring[k], ring[(k + 1) % ring.len()]))
            .filter(|(a, b)| (a.1 > y) != (b.1 > y))
            .map(|(a, b)| a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1))
            .collect();
        cuts.sort_by(f32::total_cmp);
        for pair in cuts.chunks_exact(2) {
            let first = ((pair[0] - f.x0) / f.cell).ceil().max(0.0) as usize;
            let end = ((pair[1] - f.x0) / f.cell).floor().max(-1.0) + 1.0;
            (first..(end as usize).min(f.cols)).for_each(|i| on(j * f.cols + i));
        }
    }
}
