//! The way over a junction on foot (ADR 0094): round its corners and over its arms, to whichever
//! sidewalk or island comes next, by the side that crosses least.

use super::Spot;
use crate::agents::AgentId;
use crate::geometry::{Point, dist};
use crate::junction::{Along, Reach};
use crate::road::{LaneId, NodeId, Stage};
use crate::world::World;

/// What a stage of a crossing is worth in metres walked, for the wait before it.
const WAIT_M: f32 = 12.0;
/// Corners lie at most this far beyond the mouth of a road.
const PAST_M: f32 = 9.0;
/// Two roads closer than this to a straight line have no corner between them (sine of the angle).
const OPEN: f32 = 0.2;

/// What someone walks over, from one kerb or island to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Over {
    /// Tracks of an arm of a junction.
    Arm(Reach),
    /// Stage `k` of a crosswalk between junctions, from the left of lane `2k`.
    Site(usize),
}

/// A way over a road or a junction: a line to walk, and where on it the stages lie.
#[derive(Debug, Default)]
pub(super) struct Crossing {
    /// Each with how far along it is, metres.
    pub line: Vec<(Point, f32)>,
    pub stages: Vec<(f32, f32, Over)>,
}

impl Crossing {
    fn push(&mut self, p: Point) {
        let far = self.line.last().map_or(0.0, |&(q, d)| d + dist(p, q));
        self.line.push((p, far));
    }

    pub fn len(&self) -> f32 {
        self.line.last().map_or(0.0, |l| l.1)
    }

    /// The stage at the far end; there must be one.
    pub fn last_stage(&self) -> Over {
        self.stages[self.stages.len() - 1].2
    }

    /// The stage someone `over` metres along is on.
    pub fn on(&self, over: f32) -> Option<Over> {
        let on = |&&(from, to, _): &&(f32, f32, Over)| over > from && over < to;
        self.stages.iter().find(on).map(|s| s.2)
    }

    /// `[x, y, heading]` that far along.
    pub fn pose(&self, over: f32) -> [f32; 3] {
        let k = (self.line.partition_point(|l| l.1 < over)).clamp(1, self.line.len() - 1);
        let ((a, from), (b, to)) = (self.line[k - 1], self.line[k]);
        let t = ((over - from) / (to - from).max(1e-3)).clamp(0.0, 1.0);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        [a.0 + dx * t, a.1 + dy * t, dy.atan2(dx)]
    }

    /// Straight over a road or part of it: its stages between two places, both in metres right of
    /// a lane, `over` telling what each is.
    pub fn straight(
        &mut self,
        stages: &[Stage],
        a: (Point, f32),
        b: (Point, f32),
        over: impl Fn(usize) -> Over,
    ) {
        self.push(a.0);
        let begin = self.len();
        self.push(b.0);
        let (lo, hi) = (a.1.min(b.1), a.1.max(b.1));
        let per = (self.len() - begin) / (hi - lo).max(1e-3);
        let far = |x: f32| begin + (x - a.1).abs() * per;
        let first = self.stages.len();
        for (k, s) in stages.iter().enumerate() {
            let (from, to) = (s.lo.max(lo), s.hi.min(hi));
            if to - from > 0.1 && s.tracks != [0; 2] {
                let ends = [far(from), far(to)];
                self.stages
                    .push((ends[0].min(ends[1]), ends[0].max(ends[1]), over(k)));
            }
        }
        self.stages[first..].sort_by(|a, b| a.0.total_cmp(&b.0));
    }
}

/// A road at a junction, as people walking round it meet it.
struct Arm {
    /// The lane that leaves the junction along it.
    out: LaneId,
    /// How far its sidewalks are from its middle: on the right as it leaves, and on the left.
    walks: [f32; 2],
    /// How far from the junction people cross it, at those two sidewalks.
    at: [f32; 2],
}

/// Part of a way round a junction: over arm `k` from one place to another, metres left of its
/// middle as it leaves.
type Part = (usize, f32, f32);

/// A junction for someone on foot.
pub(super) struct Round {
    node: NodeId,
    arms: Vec<Arm>,
}

impl World {
    pub(super) fn round(&self, node: NodeId, who: AgentId) -> Round {
        let net = &self.roads;
        let heading = |l: LaneId| net.lane_heading(l, 0.0).rem_euclid(std::f32::consts::TAU);
        let mut out = net.out_lanes(node).to_vec();
        out.sort_by(|&a, &b| heading(a).total_cmp(&heading(b)).then(a.cmp(&b)));
        let walk = |l: LaneId| Along::walking(net, l, who).side;
        let n = out.len();
        // The corner after each arm, by how far along that arm and the next it lies.
        let corners: Vec<Option<[f32; 2]>> = (0..n)
            .map(|k| {
                let (a, b) = (out[k], out[(k + 1) % n]);
                let (sin, cos) = (heading(b) - heading(a)).sin_cos();
                let (left, right) = (walk(a ^ 1), walk(b));
                (n > 2 && sin > OPEN)
                    .then(|| [(right + left * cos) / sin, (left + right * cos) / sin])
            })
            .collect();
        let arms = (0..n).map(|k| {
            let l = out[k];
            let (before, after) = (corners[(k + n - 1) % n], corners[k]);
            let most = net.mouth_before(l) + PAST_M;
            let [right, left] = [before.map(|c| c[1]), after.map(|c| c[0])];
            let usual = net.mouth_before(l) * 0.7;
            Arm {
                out: l,
                walks: [walk(l), walk(l ^ 1)],
                at: [right.or(left), left.or(right)].map(|d| d.unwrap_or(usual).clamp(0.5, most)),
            }
        });
        Round {
            node,
            arms: arms.collect(),
        }
    }
}

impl Round {
    fn arm(&self, out: LaneId) -> Option<usize> {
        self.arms.iter().position(|a| a.out == out)
    }

    /// Where `spot` is, metres left of the middle of arm `k`; `leaving` along it or coming.
    fn across(&self, k: usize, spot: Spot, leaving: bool) -> f32 {
        let [right, left] = self.arms[k].walks;
        match (spot, leaving) {
            (Spot::Right, true) | (Spot::Left, false) => -right,
            (Spot::Left, true) | (Spot::Right, false) => left,
            (Spot::Island(m), true) => -m,
            (Spot::Island(m), false) => m,
        }
    }

    /// The parts of arms to walk over from one place to another, counter-clockwise or not, and
    /// the arms whose corners are passed.
    fn parts(&self, a: (usize, f32), b: (usize, f32), ccw: bool) -> Vec<Part> {
        let n = self.arms.len();
        let (mut k, mut y) = a;
        let mut out = Vec::new();
        for _ in 0..=n {
            if k == b.0
                && (if ccw {
                    b.1 >= y - 0.01
                } else {
                    b.1 <= y + 0.01
                })
            {
                out.push((k, y, b.1));
                return out;
            }
            let [right, left] = self.arms[k].walks;
            out.push((k, y, if ccw { left } else { -right }));
            k = if ccw { (k + 1) % n } else { (k + n - 1) % n };
            let [right, left] = self.arms[k].walks;
            y = if ccw { -right } else { left };
        }
        out
    }

    fn point(&self, w: &World, k: usize, y: f32) -> Point {
        let arm = &self.arms[k];
        let [right, left] = arm.walks;
        let t = ((y + right) / (right + left).max(1e-3)).clamp(0.0, 1.0);
        let d = arm.at[0] + (arm.at[1] - arm.at[0]) * t;
        w.roads.lane_point(arm.out, d, -y)
    }

    /// The easiest way from `a`, a spot on the lane that arrives, to `b` on the lane that leaves,
    /// and what it is worth in metres; None if walls leave none.
    fn best(&self, w: &World, a: (LaneId, Spot), b: (LaneId, Spot)) -> Option<(Vec<Part>, f32)> {
        let (from, to) = (self.arm(a.0 ^ 1)?, self.arm(b.0)?);
        let start = (from, self.across(from, a.1, false));
        let end = (to, self.across(to, b.1, true));
        let meets = self.arms.len() > 2;
        let cost = |parts: &Vec<Part>| {
            let over = parts.iter().filter(|(_, y, z)| (y - z).abs() > 0.1);
            over.map(|&(k, y, z)| {
                let lane = self.arms[k].out;
                if !meets && w.is_walled(lane) {
                    return f32::INFINITY; // Nobody stops for them there.
                }
                let stages = w.stages_at_start(lane);
                let on = |s: &&Stage| s.lo.max(-y.max(z)) < s.hi.min(-y.min(z)) - 0.1;
                (y - z).abs() + WAIT_M * stages.iter().filter(on).count() as f32
            })
            .sum::<f32>()
        };
        [true, false]
            .map(|ccw| self.parts(start, end, ccw))
            .into_iter()
            .map(|parts| {
                let cost = cost(&parts);
                (parts, cost)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, cost)| cost.is_finite())
    }

    pub fn cost(&self, w: &World, a: (LaneId, Spot), b: (LaneId, Spot)) -> f32 {
        self.best(w, a, b).map_or(f32::INFINITY, |(_, cost)| cost)
    }

    /// The way itself, from `pos` on the first lane to past the junction on the second. Straight
    /// there if walls or an edit left no other.
    pub fn crossing(
        &self,
        w: &World,
        a: (LaneId, Spot),
        pos: f32,
        b: (LaneId, Spot),
        who: AgentId,
    ) -> Crossing {
        let mut c = Crossing::default();
        let net = &w.roads;
        c.push(net.lane_point(a.0, pos, a.1.right_of(net, a.0, who)));
        let parts = self.best(w, a, b).map_or(Vec::new(), |(parts, _)| parts);
        let corners = net.out_lanes(self.node).len() > 2;
        for (k, y, z) in parts {
            if (y - z).abs() <= 0.1 {
                if corners {
                    c.push(self.point(w, k, y));
                }
                continue;
            }
            let arm = self.arms[k].out;
            let stages = w.stages_at_start(arm);
            let ends = [y, z].map(|y| (self.point(w, k, y), -y));
            c.straight(&stages, ends[0], ends[1], |i| {
                Over::Arm(Reach {
                    arm,
                    out: stages[i].tracks[0],
                    into: stages[i].tracks[1],
                })
            });
        }
        let clear = w.junctions.clear_of(net, b.0);
        c.push(net.lane_point(b.0, clear, b.1.right_of(net, b.0, who)));
        c
    }
}
