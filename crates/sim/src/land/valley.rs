//! A river among hills (ADR 0105): it goes round them, through the lowest ground there will be, and
//! swings from side to side where that is broad. Only adds, multiplies, divides and takes square
//! roots, so every machine makes the same one.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::canvas::{Canvas, Pull, dist};
use super::kind::TRIES;
use super::terrain::{hills, ranges};
use super::{check, river};
use crate::block::Rect;
use crate::geometry::Point;
use crate::rng::{Rng, mix};

/// Side of the squares it looks for its way over, metres.
const CELL: f32 = 100.0;
/// It passes the middle of the map this far off, on a straight reach this far each way, metres.
const AWAY: (f32, f32) = (300.0, 350.0);
const REACH: f32 = 420.0;
/// It keeps this far from the middle otherwise, or pays for it.
const TOWN: f32 = 900.0;
/// How dear the highest ground is, beside level ground at 1.
const HIGH: f32 = 26.0;
/// It leaves the map this far from its corners, and as far along from the middle, metres.
const CORNER: f32 = 900.0;
/// Half its width, and how much that varies, metres.
const HALF: (f32, f32) = (50.0, 7.0);
/// Metres between its bends, and how far they swing where the valley is broad.
const BENDS: f32 = 430.0;
const SWING: f32 = 150.0;

/// Heights in centimetres of the river and the level land round it.
pub(super) fn heights(seed: u64, bounds: Rect, cols: u32, rows: u32) -> Vec<i16> {
    let mut rng = Rng::new(mix(seed, 0x7661_6c6c_6579));
    if let Some(way) = way(hills(seed), bounds, &mut rng) {
        for k in 0..TRIES {
            let loose = 1.0 - k as f32 / (TRIES - 1) as f32;
            let mut canvas = Canvas::new(bounds, cols, rows, 0);
            canvas.river(&bent(hills(seed), &way, bounds, loose, &mut rng));
            let out = canvas.heights();
            if check::playable(&out, cols, rows, 2).is_ok() {
                return out;
            }
        }
    }
    // Only a map much smaller than the game's has no such way.
    river::heights(seed, bounds, cols, rows, &river::PLAIN)
}

/// The way through the hills, from one edge of the map to another, in metres from its middle.
fn way(hills: u64, bounds: Rect, rng: &mut Rng) -> Option<Vec<Point>> {
    let middle = ((bounds[0] + bounds[2]) / 2.0, (bounds[1] + bounds[3]) / 2.0);
    let half = ((bounds[2] - bounds[0]) / 2.0, (bounds[3] - bounds[1]) / 2.0);
    let grid = Grid::new(hills, middle, half)?;
    let away = rng.range(AWAY.0, AWAY.1);
    let mut best: Option<(f32, Vec<Point>)> = None;
    for k in 0..4 {
        // Along x or y, on one side of the middle or the other.
        let side = if k & 1 == 1 { away } else { -away };
        let turn = |p: Point| if k & 2 == 2 { (p.1, p.0) } else { p };
        let taste = rng.range(0.9, 1.1);
        let mut ends = [-1.0, 1.0].map(|on| {
            let from = turn((on * REACH, side));
            grid.out(from, |p| on * turn(p).0)
        });
        let [Some((a, first)), Some((b, last))] = &mut ends else {
            continue;
        };
        let cost = (*a + *b) * taste;
        if best.as_ref().is_none_or(|(least, _)| cost < *least) {
            first.reverse();
            first.push(turn((0.0, side)));
            first.append(last);
            best = Some((cost, std::mem::take(first)));
        }
    }
    best.map(|(_, way)| way)
}

struct Grid {
    half: Point,
    /// Points each way from the middle.
    reach: (i32, i32),
    cost: Vec<f32>,
}

impl Grid {
    fn new(hills: u64, middle: Point, half: Point) -> Option<Self> {
        let reach = ((half.0 / CELL) as i32, (half.1 / CELL) as i32);
        if (half.0).min(half.1) < REACH + 2.0 * CORNER {
            return None;
        }
        let mut out = Self {
            half,
            reach,
            cost: Vec::new(),
        };
        out.cost = (0..(2 * reach.0 + 1) * (2 * reach.1 + 1))
            .map(|k| {
                let p = out.at(k as usize);
                let high = ((ranges(hills, (middle.0 + p.0, middle.1 + p.1)) - 0.25) / 0.5)
                    .clamp(0.0, 1.0);
                let town = (1.0 - dist(p, (0.0, 0.0)) / TOWN).max(0.0);
                1.0 + HIGH * high * high + 40.0 * town
            })
            .collect();
        Some(out)
    }

    fn at(&self, k: usize) -> Point {
        let wide = 2 * self.reach.0 + 1;
        let (i, j) = (
            k as i32 % wide - self.reach.0,
            k as i32 / wide - self.reach.1,
        );
        (i as f32 * CELL, j as f32 * CELL)
    }

    /// The cheapest way from `from` off the map, past everything with `along` less than at `from`,
    /// and its cost.
    fn out(&self, from: Point, along: impl Fn(Point) -> f32) -> Option<(f32, Vec<Point>)> {
        let wide = 2 * self.reach.0 + 1;
        let start = ((from.1 / CELL).round() as i32 + self.reach.1) * wide
            + (from.0 / CELL).round() as i32
            + self.reach.0;
        let mut least = vec![f32::INFINITY; self.cost.len()];
        let mut back = vec![usize::MAX; self.cost.len()];
        let mut open = BinaryHeap::new();
        least[start as usize] = 0.0;
        open.push(Reverse((0u32, start as usize)));
        while let Some(Reverse((so_far, k))) = open.pop() {
            // In sixteenths of a metre, which sort like whole numbers.
            if so_far as f32 > least[k] * 16.0 + 1.0 {
                continue;
            }
            let p = self.at(k);
            let (x, y) = (self.half.0 - p.0.abs(), self.half.1 - p.1.abs());
            if x.min(y) < CELL {
                if x.max(y) < CORNER || along(p) < CORNER + REACH {
                    continue;
                }
                let mut way = vec![p];
                let mut at = k;
                while back[at] != usize::MAX {
                    at = back[at];
                    way.push(self.at(at));
                }
                way.reverse();
                // Straight off the map from there.
                let off = |by: f32| {
                    if x < y {
                        (p.0 + by * p.0.signum(), p.1)
                    } else {
                        (p.0, p.1 + by * p.1.signum())
                    }
                };
                way.extend([off(500.0), off(1000.0), off(1500.0)]);
                return Some((least[k], way));
            }
            for (di, dj) in [
                (1, 0),
                (-1, 0),
                (0, 1),
                (0, -1),
                (1, 1),
                (-1, -1),
                (1, -1),
                (-1, 1),
                (2, 1),
                (-2, -1),
                (2, -1),
                (-2, 1),
                (1, 2),
                (-1, -2),
                (-1, 2),
                (1, -2),
            ] {
                let (i, j) = (k as i32 % wide + di, k as i32 / wide + dj);
                if i < 0 || j < 0 || i >= wide || j > 2 * self.reach.1 {
                    continue;
                }
                let n = (j * wide + i) as usize;
                let q = self.at(n);
                if along(q) < REACH - CELL {
                    continue;
                }
                let to = least[k] + dist(p, q) * (self.cost[k] + self.cost[n]) / 2.0;
                if to < least[n] {
                    least[n] = to;
                    back[n] = k;
                    open.push(Reverse(((to * 16.0) as u32, n)));
                }
            }
        }
        None
    }
}

/// The course along `way`: every so often pulled to one side and then the other, the more so the
/// lower the ground there is.
fn bent(hills: u64, way: &[Point], bounds: Rect, loose: f32, rng: &mut Rng) -> Vec<Pull> {
    let middle = ((bounds[0] + bounds[2]) / 2.0, (bounds[1] + bounds[3]) / 2.0);
    // Points evenly along it, each between those round it, so that no corner of the grid is left.
    let mut points = vec![way[0]];
    let mut left = BENDS;
    for w in way.windows(2) {
        let long = dist(w[0], w[1]);
        let mut at = 0.0;
        while long - at >= left {
            at += left;
            left = BENDS;
            points.push(crate::geometry::lerp(w[0], w[1], at / long));
        }
        left -= long - at;
    }
    points.push(way[way.len() - 1]);
    let n = points.len();
    let mut side = if rng.below(2) == 1 { 1.0 } else { -1.0 };
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        let half = HALF.0 + HALF.1 * rng.range(-1.0, 1.0);
        let swing = rng.range(0.35, 1.0) * loose;
        // Now and then two bends run into one.
        if rng.below(5) > 0 {
            side = -side;
        }
        if k == 0 || k + 1 == n {
            out.push((points[k], half));
            continue;
        }
        let (a, p, b) = (points[k - 1], points[k], points[k + 1]);
        let even = ((a.0 + 2.0 * p.0 + b.0) / 4.0, (a.1 + 2.0 * p.1 + b.1) / 4.0);
        let long = dist(a, b).max(1.0);
        let across = ((a.1 - b.1) / long, (b.0 - a.0) / long);
        let low = 1.0 - ranges(hills, (middle.0 + even.0, middle.1 + even.1));
        // Past the town and off the map it runs straight.
        let edge = (middle.0 - bounds[0] - even.0.abs()).min(middle.1 - bounds[1] - even.1.abs());
        let free =
            river::ease(dist(even, (0.0, 0.0)), 500.0, 1100.0) * river::ease(edge, 150.0, 900.0);
        let by = side * swing * free * SWING * (2.0 * low).min(1.4);
        out.push(((even.0 + across.0 * by, even.1 + across.1 * by), half));
    }
    out
}
