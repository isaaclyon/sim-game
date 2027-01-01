//! The coarse routing grid over the land for the road from outside (ADR 0104): what each step
//! costs for slope, water, shore and distance from the map's edge, and shortest-path search over it.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

use super::{PAST, dist, past};
use crate::block::Rect;
use crate::geometry::{Point, lerp};
use crate::land::Land;
use crate::rng::mix;

/// Water is crossed in one straight line of at most this many metres along each axis.
const LONGEST_BRIDGE: f32 = 900.0;
/// What a metre over water costs, and any bridge at all, in metres of level road.
const OVER_WATER: f32 = 20.0;
const BRIDGE: f32 = 1500.0;
/// The same past the map, where no bridge is drawn: only where there is no other way.
const WADING: f32 = 400.0;
/// Within these distances of water the road keeps off, metres, and what a metre
/// costs there, in metres of level road.
const SHORE: [(f32, f32); 2] = [(80.0, 4.0), (220.0, 2.0)];
/// Up to this slope a road only costs more to climb; past it, it goes a long way round.
pub(super) const EASY: f32 = 0.06;
const STEEP: f32 = 600.0;
/// A cliff is all but out of the question.
const CLIFF: f32 = 60.0;
/// Past the map the road costs more, so that it does not run along the outside of the edge.
const OUTSIDE: f32 = 2.0;
/// Within this distance of the map's edge the road runs freely; deeper in, it costs more, metres.
const EDGE_KEEP: f32 = 1100.0;

/// The ways a road leaves a grid point: sixteen, a quarter at a time.
pub(super) const MOVES: [(i32, i32); 16] = [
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

/// `0..1` from a seed.
pub(super) fn share(seed: u64, n: u64) -> f32 {
    (mix(seed, n) >> 48) as f32 / 65536.0
}

/// What the road passes over, looked up once.
pub(super) struct Ground<'a> {
    pub(super) land: &'a Land,
    pub(super) cell: f32,
    pub(super) bounds: Rect,
    pub(super) seed: u64,
    pub(super) middle: Point,
    /// Half the map's shorter side, metres.
    pub(super) half: f32,
    /// How much of the distances above fits on this map.
    pub(super) scale: f32,
    pub(super) x0: f32,
    pub(super) y0: f32,
    pub(super) cols: i32,
    pub(super) rows: i32,
    pub(super) wet: Vec<bool>,
    /// What a level metre costs here for the water nearby.
    pub(super) shore: Vec<f32>,
    /// How much dearer the road gets towards the middle of the map. The railway does not mind.
    pub(super) deeper: f32,
    /// What each move from each point to its neighbour costs, once asked; NaN before.
    moves: RefCell<Vec<f32>>,
}

impl<'a> Ground<'a> {
    pub(super) fn new(
        land: &'a Land,
        bounds: Rect,
        seed: u64,
        cell: f32,
        min_size: f32,
    ) -> Option<Self> {
        let size = (bounds[2] - bounds[0]).min(bounds[3] - bounds[1]);
        if size < min_size {
            return None;
        }
        let count = |a: f32, b: f32| ((b - a + 2.0 * PAST) / cell).ceil() as i32 + 1;
        let mut g = Self {
            cell,
            land,
            bounds,
            seed,
            middle: ((bounds[0] + bounds[2]) / 2.0, (bounds[1] + bounds[3]) / 2.0),
            half: size / 2.0,
            scale: (size / 7200.0).min(1.0),
            x0: bounds[0] - PAST,
            y0: bounds[1] - PAST,
            cols: count(bounds[0], bounds[2]),
            rows: count(bounds[1], bounds[3]),
            wet: Vec::new(),
            shore: Vec::new(),
            deeper: 4.5,
            moves: RefCell::default(),
        };
        let all = 0..(g.cols * g.rows) as usize;
        // Past the map a point stands for the ground up to the next one.
        g.wet = (all.clone())
            .map(|k| {
                let p = g.at(k);
                g.land.wet_anywhere(p, 0.8 * cell)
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
        g.moves = RefCell::new(vec![f32::NAN; g.wet.len() * MOVES.len()]);
        Some(g)
    }

    /// Whether a point is in water; past the map, whether the grid point nearest to it is near any.
    fn wet_at(&self, p: Point) -> bool {
        if !self.off(p) {
            return self.land.needs_bridge(p);
        }
        let near = |v: f32, v0: f32, n: i32| (((v - v0) / self.cell + 0.5) as i32).clamp(0, n - 1);
        let (i, j) = (near(p.0, self.x0, self.cols), near(p.1, self.y0, self.rows));
        self.wet[(j * self.cols + i) as usize]
    }

    pub(super) fn at(&self, k: usize) -> Point {
        let k = k as i32;
        (
            self.x0 + (k % self.cols) as f32 * self.cell,
            self.y0 + (k / self.cols) as f32 * self.cell,
        )
    }

    fn off(&self, p: Point) -> bool {
        past(self.bounds, p) > 0.0
    }

    /// Metres inside the nearest vertical and horizontal edges of the map; negative past them.
    pub(super) fn margins(&self, (x, y): Point) -> (f32, f32) {
        let [x0, y0, x1, y1] = self.bounds;
        ((x - x0).min(x1 - x), (y - y0).min(y1 - y))
    }

    fn inward(&self, p: Point) -> f32 {
        let (dx, dy) = self.margins(p);
        dx.min(dy)
    }

    fn rim(&self, k: usize) -> bool {
        let (i, j) = (k as i32 % self.cols, k as i32 / self.cols);
        i == 0 || j == 0 || i == self.cols - 1 || j == self.rows - 1
    }

    /// Whether dry, non-cliff ground lies ahead of `p` towards the middle for a first town.
    pub(super) fn open_inward(&self, p: Point) -> bool {
        let d = dist(p, self.middle);
        if d <= 1.0 {
            return false;
        }
        let reach = (420.0 * self.scale).min(d);
        let to = lerp(p, self.middle, reach / d);
        let clear = |q| !self.land.needs_bridge(q) && !self.land.on_cliff(q);
        if !(0..=12).all(|k| clear(lerp(p, to, k as f32 / 12.0))) {
            return false;
        }
        let spot = lerp(p, self.middle, (160.0 * self.scale).min(d) / d);
        let r = 150.0 * self.scale;
        [(r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)]
            .into_iter()
            .all(|(dx, dy)| clear((spot.0 + dx, spot.1 + dy)))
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
        let steps = (length / 16.0).ceil().max(1.0);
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
            let steep = (grade - EASY).max(0.0);
            let mut rate =
                1.0 + 25.0 * grade + 500.0 * grade * grade + STEEP * (1.0 + 16.0 * steep) * steep;
            if self.land.on_cliff(mid) {
                rate += CLIFF;
            }
            let inward = self.inward(mid);
            if inward < 0.0 {
                rate *= OUTSIDE;
            } else {
                let keep = EDGE_KEEP * self.scale;
                if inward > keep {
                    let deep = ((inward - keep) / (self.half - keep).max(1.0)).min(1.0);
                    rate *= 1.0 + self.deeper * deep;
                }
            }
            total += step * rate;
        }
        total * self.whim(lerp(a, b, 0.5)) + if bridged { BRIDGE } else { 0.0 }
    }

    /// The cheapest way from any of `from` to every grid point. `avoid` costs far more.
    pub(super) fn spread(&self, from: &[usize], avoid: &[bool]) -> (Vec<f32>, Vec<usize>) {
        let n = self.wet.len();
        let (mut cost, mut via) = (vec![f32::INFINITY; n], vec![usize::MAX; n]);
        let mut open = BinaryHeap::new();
        let mut moves = self.moves.borrow_mut();
        for &k in from {
            cost[k] = 0.0;
            open.push(Open(0.0, k));
        }
        while let Some(Open(so_far, k)) = open.pop() {
            if so_far > cost[k] {
                continue;
            }
            let (i, j) = (k as i32 % self.cols, k as i32 / self.cols);
            let longest = (LONGEST_BRIDGE / self.cell) as i32;
            for (m, (di, dj)) in MOVES.into_iter().enumerate() {
                // On over any water to the first dry point.
                let landing = (1..=longest).find_map(|n| {
                    let (i, j) = (i + n * di, j + n * dj);
                    if i < 0 || j < 0 || i >= self.cols || j >= self.rows {
                        return Some(None);
                    }
                    let k = (j * self.cols + i) as usize;
                    (!self.wet[k]).then_some(Some(k))
                });
                let Some(Some(next)) = landing else { continue };
                let (a, b) = (self.at(k), self.at(next));
                let known = &mut moves[k * MOVES.len() + m];
                if known.is_nan() {
                    *known = self.cost(a, b);
                }
                let mut step = *known + (self.shore[next] - 1.0) * dist(a, b);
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

    /// The point on the rim that `cost` likes best.
    pub(super) fn cheapest(&self, cost: impl Fn(usize) -> f32) -> Option<usize> {
        (0..self.wet.len())
            .filter(|&k| self.rim(k) && !self.wet[k])
            .map(|k| (cost(k), k))
            .filter(|(c, _)| c.is_finite())
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|(_, k)| k)
    }

    /// From `k` back to where the search started.
    pub(super) fn trace(&self, via: &[usize], mut k: usize) -> Vec<Point> {
        let mut way = vec![self.at(k)];
        while via[k] != usize::MAX {
            k = via[k];
            way.push(self.at(k));
        }
        way
    }

    /// The same way with fewer corners: straight on wherever that costs about the same.
    pub(super) fn simple(&self, way: &[Point]) -> Vec<Point> {
        self.straightened(way, 900.0, 1.08)
    }

    /// The same for trains, which would rather climb a little than turn.
    pub(super) fn straighter(&self, way: &[Point]) -> Vec<Point> {
        self.straightened(way, 2400.0, 1.3)
    }

    fn straightened(&self, way: &[Point], longest: f32, dearer: f32) -> Vec<Point> {
        let mut out = vec![way[0]];
        let mut from = 0;
        while from + 1 < way.len() {
            let mut best = from + 1;
            let mut paid = 0.0;
            for to in from + 1..way.len() {
                paid += self.cost(way[to - 1], way[to]);
                if dist(way[from], way[to]) > longest {
                    break;
                }
                if self.cost(way[from], way[to]) <= dearer * paid + 5.0 {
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
