//! The path a car or walker follows from one lane to the next (ADR 0065): a curve from the
//! stop line's distance before the node to the same distance past it, tangent to both lanes.
//!
//! Lane positions are measured along centrelines, which meet at the node, but a right turn cuts
//! the corner and is far shorter than the way through the node. So an agent leaves its lane
//! where half the curve is done (`Way::end`) and starts the next one just as far along the
//! rest (`Way::entry`): a metre driven is a metre moved on screen.

use std::f32::consts::{PI, TAU};

use super::radius;
use crate::road::{LaneId, RoadClass, RoadNetwork};
use crate::traffic::Track;

/// Distance from a road's centreline to the middle of each lane, metres.
const LANE_OFFSET: f32 = 2.0;
/// The same for a main road's outer and inner tracks (ADR 0064).
const OUTER_OFFSET: f32 = 4.5;
const INNER_OFFSET: f32 = 1.5;
/// Beside bike lanes the lanes for cars are narrower (ADR 0070).
const NARROW_OFFSET: f32 = 1.4;
/// Bikes keep this far right of the centreline, inside the kerb.
const BIKE_OFFSET: f32 = 3.45;
const MAIN_BIKE_OFFSET: f32 = 5.5;
/// Walkers keep this far right of the centreline, just off the asphalt; wider on main roads.
const SIDEWALK_OFFSET: f32 = 5.0;
const MAIN_SIDEWALK_OFFSET: f32 = 7.0;
/// How hard drivers take a corner, m/s² sideways.
const CORNERING: f32 = 4.0;
/// Nobody crawls round a corner slower than this, m/s.
const SLOWEST_TURN: f32 = 2.5;
/// The tightest a car turns, metres.
const TIGHTEST: f32 = 3.0;
/// Handle length that makes a curve back to where it started about as long as its arc.
const SWING: f32 = 0.67;
/// Turns sharper than this, radians, are hairpins.
const HAIRPIN: f32 = 1.8;
/// Left turns between these, radians, take someone on foot across two roads, one at a time.
const CORNER_FROM: f32 = 0.6;
const CORNER_TO: f32 = 2.7;
/// The corner between is at least this far from the first one, metres...
const CORNER_LEAST: f32 = 1.0;
/// ...and at most this far past the node, metres.
const CORNER_PAST: f32 = 9.0;
/// Headings and offsets closer than this, radians and metres, count as going straight on.
const STRAIGHT: f32 = 0.02;
const LEVEL: f32 = 0.1;
/// Straight pieces a curve is measured with.
const PIECES: usize = 8;

type Point = (f32, f32);

/// A lane and how far right of its road's centreline the agent keeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Along {
    pub lane: LaneId,
    pub side: f32,
    /// The tightest it can turn, metres; walkers turn on the spot.
    radius: f32,
}

impl Along {
    pub fn driving(net: &RoadNetwork, track: Track) -> Self {
        let own = net.lane_design(track.lane);
        let side = match (net.has_inner(track.lane), track.inner) {
            (inner, wants) if let Some((d, back)) = own => d.track_m(back, inner && wants),
            (false, _) if net.lane_class(track.lane) == RoadClass::BikeLanes => NARROW_OFFSET,
            (false, _) => LANE_OFFSET,
            // Both lanes of a one-way street go its way, one each side of its centreline.
            (true, false) if net.lane_class(track.lane).is_one_way() => LANE_OFFSET,
            (true, true) if net.lane_class(track.lane).is_one_way() => -LANE_OFFSET,
            (true, false) => OUTER_OFFSET,
            (true, true) => INNER_OFFSET,
        };
        Self {
            lane: track.lane,
            side,
            radius: TIGHTEST,
        }
    }

    /// On a bike (ADR 0070).
    pub fn riding(net: &RoadNetwork, lane: LaneId) -> Self {
        let side = match net.lane_class(lane) {
            RoadClass::Main | RoadClass::BusLanes => MAIN_BIKE_OFFSET,
            RoadClass::Pedestrian => 1.0,
            RoadClass::Custom(d) => d.rider_m(!lane.is_multiple_of(2)),
            _ => BIKE_OFFSET,
        };
        Self {
            lane,
            side,
            radius: 0.0,
        }
    }

    /// `who` is any number that stays with the walker: on a pedestrian street it spreads them
    /// over their half (ADR 0068).
    pub fn walking(net: &RoadNetwork, lane: LaneId, who: u32) -> Self {
        let side = match net.lane_class(lane) {
            RoadClass::Main | RoadClass::BusLanes => MAIN_SIDEWALK_OFFSET,
            RoadClass::Pedestrian => 1.4 + (who % 7) as f32 * 0.6,
            RoadClass::Custom(d) => d.walker_m(),
            _ => SIDEWALK_OFFSET,
        };
        Self {
            lane,
            side,
            radius: 0.0,
        }
    }
}

/// How an agent gets from its lane onto the next, worked out when that is settled. The default
/// is not going anywhere yet: the lane simply ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    /// Where on the lane the curve starts, metres.
    pub from: f32,
    /// Where the agent leaves the lane; the lane's end if that is nearer.
    pub end: f32,
    /// Where it starts on the next lane.
    pub entry: f32,
    /// The fastest it takes the curve, m/s.
    pub speed: f32,
    /// Nothing controls the way on: two roads simply meet there.
    pub open: bool,
}

impl Default for Way {
    fn default() -> Self {
        Self {
            from: f32::INFINITY,
            end: f32::INFINITY,
            entry: 0.0,
            speed: f32::INFINITY,
            open: false,
        }
    }
}

/// The curve itself: a cubic Bézier.
#[derive(Clone, Copy, Debug)]
pub struct Curve {
    points: [Point; 4],
    /// Lengths of the parts before and after the node along the centrelines.
    before: f32,
    after: f32,
    lane_len: f32,
    /// Someone on foot or on a bike turning left goes by way of this corner, crossing one road
    /// and then the other.
    corner: Option<Point>,
    /// How far the heading turns, radians, -π to π, left positive.
    angle: f32,
}

impl Curve {
    /// The curve from `a` onto `b`, which starts where `a` ends; `None` for one road simply
    /// carrying straight on.
    pub fn between(net: &RoadNetwork, a: Along, b: Along) -> Option<Self> {
        let lane_len = net.lane_len[a.lane as usize];
        let (h0, h1) = (
            net.lane_heading(a.lane, lane_len),
            net.lane_heading(b.lane, 0.0),
        );
        if (h1 - h0).abs() < STRAIGHT && (a.side - b.side).abs() < LEVEL {
            return None;
        }
        let (before, after) = (radius(lane_len), radius(net.lane_len[b.lane as usize]));
        let from = lane_len - before;
        let p0 = net.lane_point(a.lane, from, a.side);
        let p3 = net.lane_point(b.lane, after, b.side);
        let (h0, h1) = (
            net.lane_heading(a.lane, from),
            net.lane_heading(b.lane, after),
        );
        let angle = (h1 - h0 + PI).rem_euclid(TAU) - PI;
        let corner = (a.radius == 0.0 && (CORNER_FROM..CORNER_TO).contains(&angle)).then(|| {
            let across = (p3.0 - p0.0) * h1.sin() - (p3.1 - p0.1) * h1.cos();
            // Off the first kerb, where they wait for the other light, and not off down the
            // road where the two meet at a sharp angle.
            let d = (across / angle.sin()).clamp(CORNER_LEAST, before + CORNER_PAST);
            (p0.0 + h0.cos() * d, p0.1 + h0.sin() * d)
        });
        // The handles that make a cubic closest to a circular arc.
        let reach = (p3.0 - p0.0).hypot(p3.1 - p0.1) / (3.0 * (angle / 4.0).cos().powi(2));
        // Round a hairpin the two lanes all but touch: a car swings out into the junction.
        let reach = if angle.abs() > HAIRPIN {
            reach.max(a.radius * angle.abs() * SWING)
        } else {
            reach
        };
        Some(Self {
            points: [
                p0,
                (p0.0 + h0.cos() * reach, p0.1 + h0.sin() * reach),
                (p3.0 - h1.cos() * reach, p3.1 - h1.sin() * reach),
                p3,
            ],
            before,
            after,
            lane_len,
            corner,
            angle,
        })
    }

    fn point(&self, t: f32) -> Point {
        let u = 1.0 - t;
        let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        let sum = |axis: fn(&Point) -> f32| -> f32 {
            self.points.iter().zip(w).map(|(p, w)| axis(p) * w).sum()
        };
        (sum(|p| p.0), sum(|p| p.1))
    }

    fn heading(&self, t: f32) -> f32 {
        let u = 1.0 - t;
        let [a, b, c, d] = self.points;
        let axis = |a: f32, b: f32, c: f32, d: f32| {
            u * u * (b - a) + 2.0 * u * t * (c - b) + t * t * (d - c)
        };
        axis(a.1, b.1, c.1, d.1).atan2(axis(a.0, b.0, c.0, d.0))
    }

    /// Distance along the curve at each piece's end.
    fn measure(&self) -> [f32; PIECES + 1] {
        let mut out = [0.0; PIECES + 1];
        let mut last = self.points[0];
        for k in 1..=PIECES {
            let p = self.point(k as f32 / PIECES as f32);
            out[k] = out[k - 1] + (p.0 - last.0).hypot(p.1 - last.1);
            last = p;
        }
        out
    }

    pub fn length(&self) -> f32 {
        let [first, second] = self.halves();
        first + second
    }

    /// Lengths of the parts driven or walked on each lane.
    fn halves(&self) -> [f32; 2] {
        let apart = |a: Point, b: Point| (a.0 - b.0).hypot(a.1 - b.1);
        match self.corner {
            Some(c) => [apart(self.points[0], c), apart(c, self.points[3])],
            None => [self.measure()[PIECES] / 2.0; 2],
        }
    }

    /// What the curve means for driving it.
    pub fn way(&self, open: bool) -> Way {
        let [first, second] = self.halves();
        let length = first + second;
        let bend = (CORNERING * length / self.angle.abs().max(1e-3)).sqrt();
        Way {
            from: self.lane_len - self.before,
            end: self.lane_len - (self.before - first).max(0.0),
            entry: (self.after - second).max(0.0),
            speed: bend.max(SLOWEST_TURN),
            open,
        }
    }

    /// Where an agent is `[x, y, heading]` that is `pos` along the lane it is leaving, or, if
    /// `arrived`, along the one it has turned onto; `None` if it is not on the curve.
    pub fn pose(&self, pos: f32, arrived: bool) -> Option<[f32; 3]> {
        let from = self.lane_len - self.before;
        if if arrived {
            pos >= self.after
        } else {
            pos <= from
        } {
            return None;
        }
        if let Some(corner) = self.corner {
            let [first, second] = self.halves();
            let (a, b, share) = if arrived {
                let entry = (self.after - second).max(0.0);
                let share = (pos - entry) / (self.after - entry).max(1e-3);
                (corner, self.points[3], share)
            } else {
                let share = (pos - from) / first.min(self.before).max(1e-3);
                (self.points[0], corner, share)
            };
            let share = share.clamp(0.0, 1.0);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            return Some([a.0 + dx * share, a.1 + dy * share, dy.atan2(dx)]);
        }
        let table = self.measure();
        let half = table[PIECES] / 2.0;
        // Each half is driven metre for metre, unless the curve is longer than the way through
        // the node; then it is spread evenly.
        let done = if arrived {
            let entry = (self.after - half).max(0.0);
            half + ((pos - entry) / (self.after - entry).max(1e-3)).clamp(0.0, 1.0) * half
        } else {
            let there = half.min(self.before).max(1e-3);
            ((pos - from) / there).clamp(0.0, 1.0) * half
        };
        let k = table.partition_point(|&d| d < done).clamp(1, PIECES);
        let part = (done - table[k - 1]) / (table[k] - table[k - 1]).max(1e-6);
        let t = (k as f32 - 1.0 + part) / PIECES as f32;
        let (x, y) = self.point(t);
        // Round a hairpin the lanes overlap and the curve has a cusp; the car comes round evenly.
        let heading = if self.angle.abs() > HAIRPIN {
            let ([a, b, ..], share) = (self.points, done / (2.0 * half).max(1e-3));
            (b.1 - a.1).atan2(b.0 - a.0) + self.angle * share
        } else {
            self.heading(t)
        };
        Some([x, y, heading])
    }
}
