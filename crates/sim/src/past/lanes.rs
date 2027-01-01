//! Farm lanes (ADR 0113): the easy way from each farm to the nearest lane or road, over a coarse grid.
//! They go round water, steep ground and other people's fields, and wander a little on a plain.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::farms::Farm;
use super::{dist, off};
use crate::block::Rect;
use crate::geometry::{Point, Shape, lerp};
use crate::land::Land;
use crate::rng::mix;

const CELL: f32 = 40.0;
/// How far a lane strays from the way found for the sake of fewer bends, metres.
const LOOSE: f32 = 15.0;
/// What a metre through a field costs, in metres of open ground.
const TRESPASS: f32 = 6.0;
/// What a metre beside a stream costs, so that lanes cross streams and never run along in them.
const WADING: f32 = 5.0;
/// Going out to the road from outside costs this many metres, so that farms share lanes.
const TO_ROAD: u32 = 500;
/// A lane much longer than this is no lane, metres of level ground.
const LONGEST: u32 = 14_000;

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

pub(super) struct Lanes<'a> {
    land: &'a Land,
    x0: f32,
    y0: f32,
    cols: i32,
    rows: i32,
    /// What a metre costs at each grid point.
    rate: Vec<f32>,
    /// Where a lane may end: the place itself and what ending there costs.
    ends: Vec<Option<(Point, u32)>>,
}

impl<'a> Lanes<'a> {
    pub(super) fn new(land: &'a Land, [x0, y0, x1, y1]: Rect, seed: u64, farms: &[Farm]) -> Self {
        let count = |a: f32, b: f32| ((b - a) / CELL) as i32 + 1;
        let (cols, rows) = (count(x0, x1), count(y0, y1));
        let mut lanes = Self {
            land,
            x0,
            y0,
            cols,
            rows,
            rate: Vec::new(),
            ends: vec![None; (cols * rows) as usize],
        };
        lanes.rate = (0..cols * rows)
            .map(|k| {
                let p = lanes.at(k);
                let fields = if farms.iter().any(|f| f.holds(p)) {
                    TRESPASS
                } else {
                    1.0
                };
                fields * (1.0 + 1.4 * whim(seed, p) + 25.0 * land.slope(p))
            })
            .collect();
        lanes.avoid_streams();
        lanes
    }

    fn avoid_streams(&mut self) {
        let mut wet = vec![false; self.rate.len()];
        for line in self.land.streams() {
            for w in line.windows(2) {
                let n = (dist(w[0].0, w[1].0) / 12.0).ceil().max(1.0) as u32;
                for k in 0..=n {
                    let p = lerp(w[0].0, w[1].0, k as f32 / n as f32);
                    if let Some(c) = self.cell(p) {
                        wet[c] = true;
                    }
                }
            }
        }
        for (rate, _) in self.rate.iter_mut().zip(wet).filter(|(_, wet)| *wet) {
            *rate *= WADING;
        }
    }

    fn at(&self, k: i32) -> Point {
        (
            self.x0 + (k % self.cols) as f32 * CELL,
            self.y0 + (k / self.cols) as f32 * CELL,
        )
    }

    /// The grid point nearest to `p`, if it is on the map.
    fn cell(&self, p: Point) -> Option<usize> {
        let (i, j) = (
            ((p.0 - self.x0) / CELL + 0.5).floor() as i32,
            ((p.1 - self.y0) / CELL + 0.5).floor() as i32,
        );
        ((0..self.cols).contains(&i) && (0..self.rows).contains(&j))
            .then_some((j * self.cols + i) as usize)
    }

    fn join(&mut self, line: &[Point], toll: u32) {
        for w in line.windows(2) {
            let n = (dist(w[0], w[1]) / 12.0).ceil().max(1.0) as u32;
            for k in 0..=n {
                let p = lerp(w[0], w[1], k as f32 / n as f32);
                let (x1, y1) = (
                    self.x0 + (self.cols - 1) as f32 * CELL,
                    self.y0 + (self.rows - 1) as f32 * CELL,
                );
                let on = p.0 >= self.x0 && p.0 <= x1 && p.1 >= self.y0 && p.1 <= y1;
                let Some(c) = self.cell(p).filter(|_| on && !self.land.needs_bridge(p)) else {
                    continue;
                };
                let nearer = |q: Point| dist(p, self.at(c as i32)) < dist(q, self.at(c as i32));
                if self.ends[c].is_none_or(|(q, t)| toll < t || (toll == t && nearer(q))) {
                    self.ends[c] = Some((p, toll));
                }
            }
        }
    }

    /// Lanes may end at the road from outside.
    pub(super) fn join_road(&mut self, road: &[Point]) {
        self.join(road, TO_ROAD);
    }

    /// Or at another lane.
    pub(super) fn join_lane(&mut self, lane: &[Point]) {
        self.join(lane, 0);
    }

    /// Whether a cart can go straight from `a` to `b`.
    fn firm(&self, a: Point, b: Point) -> bool {
        let line = Shape {
            a,
            b,
            control: None,
        };
        self.land.bridges(a, b).is_empty() && !self.land.crosses_cliff(line)
    }

    /// The lane from `from` to the nearest end, which others may then join. None if there is no way.
    pub(super) fn link(&mut self, from: Point) -> Option<Vec<Point>> {
        let start = self.cell(from)?;
        let n = self.rate.len();
        let (mut cost, mut via) = (vec![u32::MAX; n], vec![usize::MAX; n]);
        let mut open = BinaryHeap::from([Reverse((0u32, start, false))]);
        cost[start] = 0;
        let mut end = None;
        // Whole decimetres, so the order never hangs on the last digit of a float.
        while let Some(Reverse((so_far, k, there))) = open.pop() {
            if there {
                end = Some(k);
                break;
            }
            if so_far > cost[k] || so_far > LONGEST * 10 {
                continue;
            }
            let p = self.at(k as i32);
            if let Some((q, toll)) = self.ends[k]
                && self.firm(if k == start { from } else { p }, q)
            {
                open.push(Reverse((so_far + toll * 10, k, true)));
            }
            let (i, j) = (k as i32 % self.cols, k as i32 / self.cols);
            for (di, dj) in MOVES {
                let (i, j) = (i + di, j + dj);
                if i < 0 || j < 0 || i >= self.cols || j >= self.rows {
                    continue;
                }
                let to = (j * self.cols + i) as usize;
                let q = self.at(to as i32);
                let step = dist(p, q) * (self.rate[k] + self.rate[to]) / 2.0;
                let total = so_far + (step * 10.0) as u32;
                if total < cost[to] && self.firm(if k == start { from } else { p }, q) {
                    cost[to] = total;
                    via[to] = k;
                    open.push(Reverse((total, to, false)));
                }
            }
        }
        let end = end?;
        let mut way = vec![self.ends[end]?.0];
        let mut k = end;
        while k != start {
            way.push(self.at(k as i32));
            k = via[k];
        }
        way.push(from);
        // The grid points beside its two ends would only make it hook.
        for _ in 0..2 {
            if way.len() > 2 && dist(way[0], way[1]) < CELL && self.firm(way[0], way[2]) {
                way.remove(1);
            }
            way.reverse();
        }
        let mut lane = vec![way[0]];
        self.straighten(&way, &mut lane);
        lane.dedup_by(|a, b| dist(*a, *b) < 1.0);
        if lane.len() < 2 {
            return None;
        }
        self.join_lane(&lane);
        Some(lane)
    }

    /// Adds `way` after its first point, straight on wherever that strays little and stays dry.
    fn straighten(&self, way: &[Point], out: &mut Vec<Point>) {
        let (a, b) = (way[0], way[way.len() - 1]);
        let worst = (1..way.len() - 1)
            .map(|k| (off(a, b, way[k]), k))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        match worst {
            Some((far, k)) if far > LOOSE || !self.firm(a, b) => {
                self.straighten(&way[..=k], out);
                self.straighten(&way[k..], out);
            }
            _ => out.push(b),
        }
    }
}

/// Ground costs more here and less there, `0..1`, in patches about this wide, metres.
fn whim(seed: u64, (x, y): Point) -> f32 {
    const WIDE: f32 = 320.0;
    let (u, v) = (x / WIDE + 64.0, y / WIDE + 64.0);
    let (i, j) = (u.floor(), v.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (s, t) = (ease(u - i), ease(v - j));
    let n = |a: f32, b: f32| {
        let at = (a + i) as i64 as u64 * 4096 + (b + j) as i64 as u64;
        (mix(seed, 7000 + at) >> 48) as f32 / 65536.0
    };
    let low = n(0.0, 0.0) + (n(1.0, 0.0) - n(0.0, 0.0)) * s;
    let high = n(0.0, 1.0) + (n(1.0, 1.0) - n(0.0, 1.0)) * s;
    low + (high - low) * t
}
