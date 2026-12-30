//! Finding the way of the road from outside over the land: the cheapest one on a coarse grid, where
//! slopes, shores, water and the first streets' ground cost extra.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use super::{PAST, dist, past};
use crate::block::Rect;
use crate::geometry::{Point, lerp};
use crate::land::Land;
use crate::rng::mix;

const CELL: f32 = 64.0;
/// Water is crossed in one straight line of at most this many moves.
const LONGEST_BRIDGE: i32 = 14;
/// What a metre over water costs, and any bridge at all, in metres of level road.
const OVER_WATER: f32 = 20.0;
const BRIDGE: f32 = 1500.0;
/// The same past the map, where no bridge is drawn: only where there is no other way.
const WADING: f32 = 400.0;
/// Within these distances of water the road keeps off, metres, and what a metre
/// costs there, in metres of level road.
const SHORE: [(f32, f32); 2] = [(80.0, 4.0), (220.0, 2.0)];
/// A cliff is all but out of the question.
const CLIFF: f32 = 60.0;
/// Past the map the road costs more, so that it does not run along the outside of the edge.
const OUTSIDE: f32 = 1.5;
/// The road keeps this far from the middle of the map, the best ground to start on, metres.
const MIDDLE: f32 = 450.0;
/// Where a road that comes in ends, metres from the middle.
const END: (f32, f32) = (300.0, 400.0);
/// How far from the middle one that crosses the map passes, metres.
const PASS: (f32, f32) = (550.0, 1100.0);
/// A crossing that costs more than this per metre is not worth it over coming in and ending.
const DEAR: f32 = 5.0;

/// The ways a road leaves a grid point: sixteen, a quarter at a time.
const MOVES: [(i32, i32); 16] = [
    (1, 0),
    (2, 1),
    (1, 1),
    (1, 2),
    (0, 1),
    (-1, 2),
    (-1, 1),
    (-2, 1),
    (-1, 0),
    (-2, -1),
    (-1, -1),
    (-1, -2),
    (0, -1),
    (1, -2),
    (1, -1),
    (2, -1),
];

/// What the road passes over, looked up once.
pub(super) struct Ground<'a> {
    land: &'a Land,
    bounds: Rect,
    seed: u64,
    middle: Point,
    /// How much of the distances above fits on this map.
    scale: f32,
    x0: f32,
    y0: f32,
    cols: i32,
    rows: i32,
    wet: Vec<bool>,
    /// What a level metre costs here for the water nearby.
    shore: Vec<f32>,
}

/// The way from outside to the end, or to outside again, and whether it is the latter.
pub(super) fn find(land: &Land, bounds: Rect, seed: u64) -> Option<(Vec<Point>, bool)> {
    let seed = mix(seed, 0x6f75_7473_6964_6572);
    let ground = Ground::new(land, bounds, seed)?;
    let crossing = mix(seed, 1).is_multiple_of(2);
    if crossing && let Some(way) = ground.crossing() {
        return Some((ground.simple(&way), true));
    }
    let way = ground.connector()?;
    Some((ground.simple(&way), false))
}

/// `0..1` from a seed.
fn share(seed: u64, n: u64) -> f32 {
    (mix(seed, n) >> 48) as f32 / 65536.0
}

impl<'a> Ground<'a> {
    fn new(land: &'a Land, bounds: Rect, seed: u64) -> Option<Self> {
        let size = (bounds[2] - bounds[0]).min(bounds[3] - bounds[1]);
        if size < 10.0 * CELL {
            return None;
        }
        let count = |a: f32, b: f32| ((b - a + 2.0 * PAST) / CELL).ceil() as i32 + 1;
        let mut g = Self {
            land,
            bounds,
            seed,
            middle: ((bounds[0] + bounds[2]) / 2.0, (bounds[1] + bounds[3]) / 2.0),
            scale: (size / 3000.0).min(1.0),
            x0: bounds[0] - PAST,
            y0: bounds[1] - PAST,
            cols: count(bounds[0], bounds[2]),
            rows: count(bounds[1], bounds[3]),
            wet: Vec::new(),
            shore: Vec::new(),
        };
        let all = 0..(g.cols * g.rows) as usize;
        // Past the map a point stands for the ground up to the next one.
        g.wet = (all.clone())
            .map(|k| {
                let p = g.at(k);
                g.land.wet_anywhere(p, 0.8 * CELL)
            })
            .collect();
        g.shore = all
            .map(|k| {
                let (x, y) = g.at(k);
                let near = SHORE.iter().find(|(far, _)| {
                    g.wet[k]
                        || MOVES.iter().step_by(2).any(|m| {
                            let far = far / ((m.0 * m.0 + m.1 * m.1) as f32).sqrt();
                            g.wet_at((x + m.0 as f32 * far, y + m.1 as f32 * far))
                        })
                });
                near.map_or(1.0, |&(_, dearer)| dearer)
            })
            .collect();
        Some(g)
    }

    /// Whether a point is in water; past the map, whether the grid point nearest to it is near any.
    fn wet_at(&self, p: Point) -> bool {
        if !self.off(p) {
            return self.land.needs_bridge(p);
        }
        let near = |v: f32, v0: f32, n: i32| (((v - v0) / CELL + 0.5) as i32).clamp(0, n - 1);
        let (i, j) = (near(p.0, self.x0, self.cols), near(p.1, self.y0, self.rows));
        self.wet[(j * self.cols + i) as usize]
    }

    fn at(&self, k: usize) -> Point {
        let k = k as i32;
        (
            self.x0 + (k % self.cols) as f32 * CELL,
            self.y0 + (k / self.cols) as f32 * CELL,
        )
    }

    fn off(&self, p: Point) -> bool {
        past(self.bounds, p) > 0.0
    }

    fn rim(&self, k: usize) -> bool {
        let (i, j) = (k as i32 % self.cols, k as i32 / self.cols);
        i == 0 || j == 0 || i == self.cols - 1 || j == self.rows - 1
    }

    /// Whether nothing but dry ground lies between a point and the middle: a first street can go there.
    fn open_to_middle(&self, p: Point) -> bool {
        (0..=24).all(|k| {
            let q = lerp(p, self.middle, k as f32 / 24.0);
            !self.land.needs_bridge(q) && !self.land.on_cliff(q)
        })
    }

    /// Ground costs a little more here and less there, so that the road bends on a plain.
    fn whim(&self, (x, y): Point) -> f32 {
        const WIDE: f32 = 700.0;
        let (u, v) = (x / WIDE + 64.0, y / WIDE + 64.0);
        let (i, j) = (u.floor(), v.floor());
        let ease = |t: f32| t * t * (3.0 - 2.0 * t);
        let (s, t) = (ease(u - i), ease(v - j));
        let n = |a: f32, b: f32| share(self.seed, 1000 + (a + i) as u64 * 4096 + (b + j) as u64);
        let low = n(0.0, 0.0) + (n(1.0, 0.0) - n(0.0, 0.0)) * s;
        let high = n(0.0, 1.0) + (n(1.0, 1.0) - n(0.0, 1.0)) * s;
        1.0 + 0.8 * (low + (high - low) * t)
    }

    /// What a straight road from `a` to `b` costs, in metres of level road.
    fn cost(&self, a: Point, b: Point) -> f32 {
        let length = dist(a, b);
        let steps = (length / 24.0).ceil().max(1.0);
        let step = length / steps;
        let mut before = self.land.height_anywhere(a);
        let (mut total, mut bridged) = (0.0, false);
        for k in 0..steps as u32 {
            let mid = lerp(a, b, (k as f32 + 0.5) / steps);
            let end = lerp(a, b, (k as f32 + 1.0) / steps);
            let height = self.land.height_anywhere(end);
            let grade = (height - before).abs() / step;
            before = height;
            if self.wet_at(mid) {
                bridged = true;
                total += step * if self.off(mid) { WADING } else { OVER_WATER };
                continue;
            }
            let mut rate = 1.0 + 25.0 * grade + 500.0 * grade * grade;
            if self.land.on_cliff(mid) {
                rate += CLIFF;
            }
            if self.off(mid) {
                rate *= OUTSIDE;
            }
            let (from_middle, keep) = (dist(mid, self.middle), MIDDLE * self.scale);
            if from_middle < keep {
                rate *= 1.0 + 8.0 * (1.0 - from_middle / keep);
            }
            total += step * rate;
        }
        total * self.whim(lerp(a, b, 0.5)) + if bridged { BRIDGE } else { 0.0 }
    }

    /// The cheapest way from any of `from` to every grid point. `avoid` costs far more.
    fn spread(&self, from: &[usize], avoid: &[bool]) -> (Vec<f32>, Vec<usize>) {
        let n = self.wet.len();
        let (mut cost, mut via) = (vec![f32::INFINITY; n], vec![usize::MAX; n]);
        let mut open = BinaryHeap::new();
        for &k in from {
            cost[k] = 0.0;
            open.push(Open(0.0, k));
        }
        while let Some(Open(so_far, k)) = open.pop() {
            if so_far > cost[k] {
                continue;
            }
            let (i, j) = (k as i32 % self.cols, k as i32 / self.cols);
            for (di, dj) in MOVES {
                // On over any water to the first dry point.
                let landing = (1..=LONGEST_BRIDGE).find_map(|n| {
                    let (i, j) = (i + n * di, j + n * dj);
                    if i < 0 || j < 0 || i >= self.cols || j >= self.rows {
                        return Some(None);
                    }
                    let k = (j * self.cols + i) as usize;
                    (!self.wet[k]).then_some(Some(k))
                });
                let Some(Some(next)) = landing else { continue };
                let (a, b) = (self.at(k), self.at(next));
                let mut step = self.cost(a, b) + (self.shore[next] - 1.0) * dist(a, b);
                if avoid.get(next) == Some(&true) {
                    step *= 20.0;
                }
                let total = so_far + step;
                if total < cost[next] {
                    cost[next] = total;
                    via[next] = k;
                    open.push(Open(total, next));
                }
            }
        }
        (cost, via)
    }

    /// A way that comes in and ends near the middle.
    fn connector(&self) -> Option<Vec<Point>> {
        let ends: Vec<usize> = (0..self.wet.len())
            .filter(|&k| {
                let p = self.at(k);
                let d = dist(p, self.middle) / self.scale;
                !self.wet[k] && (END.0..END.1).contains(&d) && self.open_to_middle(p)
            })
            .collect();
        let (cost, via) = self.spread(&ends, &[]);
        let far = |k: usize| {
            let (x, y) = self.at(k);
            let [x0, y0, x1, y1] = self.bounds;
            // From another side on each map, unless that is much harder.
            let side = [x < x0, x > x1, y < y0, y > y1].iter().position(|&s| s);
            cost[k] * (1.0 + share(self.seed, 10 + side.unwrap_or(4) as u64))
        };
        let gate = self.cheapest(far)?;
        Some(self.trace(&via, gate))
    }

    /// The point on the rim that `cost` likes best.
    fn cheapest(&self, cost: impl Fn(usize) -> f32) -> Option<usize> {
        (0..self.wet.len())
            .filter(|&k| self.rim(k) && !self.wet[k])
            .map(|k| (cost(k), k))
            .filter(|(c, _)| c.is_finite())
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|(_, k)| k)
    }

    /// From `k` back to where the search started.
    fn trace(&self, via: &[usize], mut k: usize) -> Vec<Point> {
        let mut way = vec![self.at(k)];
        while via[k] != usize::MAX {
            k = via[k];
            way.push(self.at(k));
        }
        way
    }

    /// A way across the map that passes the middle on one side.
    fn crossing(&self) -> Option<Vec<Point>> {
        let first = mix(self.seed, 2) as usize % MOVES.len();
        (0..6).find_map(|n| {
            let (i, j) = MOVES[(first + 5 * n) % MOVES.len()];
            let long = ((i * i + j * j) as f32).sqrt();
            let u = (i as f32 / long, j as f32 / long);
            let far = PASS.0 + (PASS.1 - PASS.0) * share(self.seed, 20 + n as u64);
            let far = far * self.scale;
            let near = |v: f32, v0: f32| ((v - v0) / CELL).round() as i32;
            let (i, j) = (
                near(self.middle.0 + u.0 * far, self.x0),
                near(self.middle.1 + u.1 * far, self.y0),
            );
            let start = (j * self.cols + i) as usize;
            if self.shore[start] > 1.0 || !self.open_to_middle(self.at(start)) {
                return None;
            }
            self.across(start, u)
        })
    }

    /// The way across near `start`, which lies from the middle in direction `u`: its ends are the
    /// best to either side of there, and it comes near the middle where that is cheapest.
    fn across(&self, start: usize, u: Point) -> Option<Vec<Point>> {
        let p = self.at(start);
        let (cost, _) = self.spread(&[start], &[]);
        let gate = |sense: f32| {
            let along = (-u.1 * sense, u.0 * sense);
            self.cheapest(|k| {
                let q = self.at(k);
                let d = dist(p, q);
                let ahead = ((q.0 - p.0) * along.0 + (q.1 - p.1) * along.1) / d;
                if ahead < 0.6 || cost[k] > DEAR * d {
                    f32::INFINITY
                } else {
                    cost[k] * (2.0 - ahead)
                }
            })
        };
        let gates = [gate(1.0)?, gate(-1.0)?];
        let costs = gates.map(|g| self.spread(&[g], &[]).0);
        let (_, near) = (0..self.wet.len())
            .filter(|&k| {
                let q = self.at(k);
                let v = (q.0 - self.middle.0, q.1 - self.middle.1);
                let d = dist(q, self.middle);
                (PASS.0..PASS.1).contains(&(d / self.scale))
                    && v.0 * u.0 + v.1 * u.1 > 0.6 * d
                    && self.shore[k] <= 1.0
                    && self.open_to_middle(q)
            })
            .map(|k| (costs[0][k] + costs[1][k], k))
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))?;
        let (_, via) = self.spread(&[near], &[]);
        let one = self.trace(&via, gates[0]);
        // The other way out keeps clear of the first.
        let p = self.at(near);
        let avoid: Vec<bool> = (0..self.wet.len())
            .map(|k| {
                let q = self.at(k);
                dist(p, q) > 4.0 * CELL && one.iter().any(|&o| dist(o, q) < 4.0 * CELL)
            })
            .collect();
        let (cost, via) = self.spread(&[near], &avoid);
        if !cost[gates[1]].is_finite() {
            return None;
        }
        let mut other = self.trace(&via, gates[1]);
        other.reverse();
        Some(one.into_iter().chain(other.into_iter().skip(1)).collect())
    }

    /// The same way with fewer corners: straight on wherever that costs about the same.
    fn simple(&self, way: &[Point]) -> Vec<Point> {
        const LONGEST: f32 = 900.0;
        let mut out = vec![way[0]];
        let mut from = 0;
        while from + 1 < way.len() {
            let mut best = from + 1;
            let mut paid = 0.0;
            for to in from + 1..way.len() {
                paid += self.cost(way[to - 1], way[to]);
                if dist(way[from], way[to]) > LONGEST {
                    break;
                }
                if self.cost(way[from], way[to]) <= 1.08 * paid + 5.0 {
                    best = to;
                }
            }
            out.push(way[best]);
            from = best;
        }
        out
    }
}

struct Open(f32, usize);

impl PartialEq for Open {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Open {}
impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Open {
    /// The cheapest first out of a heap; ties by place.
    fn cmp(&self, other: &Self) -> Ordering {
        other.0.total_cmp(&self.0).then(other.1.cmp(&self.1))
    }
}
