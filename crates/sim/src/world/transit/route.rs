//! The way buses drive: the quickest route between stops that turns round only where there is no
//! other way on, and the round trip of a whole line.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::{StopId, Transit};
use crate::frontage::frontage;
use crate::geometry::Point;
use crate::road::{LaneId, RoadNetwork};

/// Buses stay this far short of the stop line at either end of a road, metres. Roads with no more
/// than a bit between the two have no room for a stop.
const END_CLEAR: f32 = 0.2;
/// A bus averages this share of the speed limit between stops, and spends this long at each
/// junction and stop, seconds. Only for timetables.
const PACE: f32 = 0.6;
/// The same in a lane of its own (ADR 0077).
const BUS_LANE_PACE: f32 = 0.8;
const JUNCTION_S: f32 = 2.0;
pub(super) const STOP_S: f32 = 7.0;

/// A stop's road passes within this far of it, metres.
pub(super) const ON_ROAD: f32 = 3.0;

/// A stop with where it is on its road, and whether on the way back.
type Call = (PointOnRoad, bool);
/// A stop, its road and the distance along it, and the only lane buses can call from if it stands
/// on a platform inside the road (ADR 0094).
type PointOnRoad = (StopId, (u32, f32), Option<LaneId>);

/// One call at a stop on a line's round trip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::world) struct Visit {
    pub(super) stop: StopId,
    pub(super) back: bool,
    pub(super) lane: LaneId,
    /// Where on the lane the bus stands, metres from its start.
    pub(super) halt: f32,
    /// Seconds after leaving the first stop.
    pub(super) at: f32,
}

/// A line's round trip: out along its stops in order and back.
#[derive(Clone, Debug, Default)]
pub(in crate::world) struct Loop {
    pub(super) visits: Vec<Visit>,
    /// Per visit: the lanes from its own to the next visit's, both included.
    pub(super) legs: Vec<Vec<LaneId>>,
    /// Seconds for the whole round.
    pub(super) seconds: f32,
}

impl Loop {
    /// The visit to `stop` on the way out or `back`, or on whichever way it is called at.
    pub(super) fn find(&self, stop: StopId, back: bool) -> Option<usize> {
        let at = |v: &Visit| v.stop == stop;
        (self.visits.iter().position(|v| at(v) && v.back == back))
            .or_else(|| self.visits.iter().position(at))
    }

    /// Whether a bus leaving on visit `v` calls at `to` before it is back at the same stop.
    pub(super) fn heads_for(&self, v: usize, to: StopId) -> bool {
        self.ahead(v, to).is_some()
    }

    /// How many calls after visit `v` the bus is at `to`, unless it is back at `v`'s stop first.
    pub(super) fn ahead(&self, v: usize, to: StopId) -> Option<usize> {
        let n = self.visits.len();
        (1..n)
            .map(|k| (k, self.visits[(v + k) % n].stop))
            .take_while(|&(_, s)| s != self.visits[v].stop)
            .find(|&(_, s)| s == to)
            .map(|(k, _)| k)
    }

    /// The call nearest to `at` seconds round the loop, either way.
    pub(super) fn nearest(&self, at: f32) -> Visit {
        let off = |v: &Visit| {
            let d = (v.at - at).rem_euclid(self.seconds);
            d.min(self.seconds - d)
        };
        *(self.visits.iter())
            .min_by(|a, b| off(a).total_cmp(&off(b)))
            .expect("a loop has calls")
    }

    /// Seconds by the timetable until a bus `pos` metres along the first of the lanes `path`
    /// calls on visit `v`, where they end; never more than the leg there takes.
    pub(super) fn left(&self, net: &RoadNetwork, v: usize, path: &[LaneId], pos: f32) -> f32 {
        let before = self.visits[(v + self.visits.len() - 1) % self.visits.len()].at;
        let leg = (self.visits[v].at - before).rem_euclid(self.seconds) - STOP_S;
        let pace = |l| pace(net, l);
        let mut left = 0.0;
        for (i, &l) in path.iter().enumerate() {
            left += if i + 1 == path.len() {
                self.visits[v].halt / pace(l)
            } else {
                seconds(net, l)
            };
        }
        (left - path.first().map_or(0.0, |&l| pos / pace(l))).clamp(0.0, leg.max(0.0))
    }

    /// The calls at which someone going from stop `from` to stop `to` gets on and off.
    pub(super) fn between(&self, from: StopId, to: StopId) -> Option<(usize, usize)> {
        let n = self.visits.len();
        (0..n)
            .filter(|&v| self.visits[v].stop == from)
            .find_map(|v| Some((v, (v + self.ahead(v, to)?) % n)))
    }
}

/// Where a bus can go from the end of `lane`: on, or back where it came from if that is all.
fn onward(net: &RoadNetwork, lane: LaneId) -> impl Iterator<Item = LaneId> + '_ {
    let out = net.out_lanes(net.lane_to[lane as usize]);
    let ways = move |turn: bool| {
        (out.iter().copied()).filter(move |&l| net.drives(l) && (l == lane ^ 1) == turn)
    };
    let stuck = ways(false).next().is_none();
    ways(false).chain(ways(true).filter(move |_| stuck))
}

/// How fast a bus gets along `lane`, m/s.
fn pace(net: &RoadNetwork, lane: LaneId) -> f32 {
    let share = if net.keeps_kerb(lane) {
        BUS_LANE_PACE
    } else {
        PACE
    };
    net.lane_speed[lane as usize] * share
}

fn seconds(net: &RoadNetwork, lane: LaneId) -> f32 {
    net.lane_len[lane as usize] / pace(net, lane) + JUNCTION_S
}

/// The quickest way from the end of `from` onto one of the lanes `to`, starting with `from`.
fn route(net: &RoadNetwork, from: LaneId, to: &[LaneId]) -> Option<(Vec<LaneId>, f32)> {
    const NONE: LaneId = LaneId::MAX;
    let mut best = vec![f32::INFINITY; net.lane_count()];
    let mut prev = vec![NONE; net.lane_count()];
    let mut heap = BinaryHeap::new();
    let mut reach = |lane: LaneId, d: f32, by: LaneId, heap: &mut BinaryHeap<_>| {
        if d < best[lane as usize] {
            best[lane as usize] = d;
            prev[lane as usize] = by;
            // Non-negative floats order like their bits.
            heap.push(Reverse((d.to_bits(), lane)));
        }
    };
    for l in onward(net, from) {
        reach(l, seconds(net, l), NONE, &mut heap);
    }
    let mut done = vec![false; net.lane_count()];
    while let Some(Reverse((bits, lane))) = heap.pop() {
        if std::mem::replace(&mut done[lane as usize], true) {
            continue;
        }
        let d = f32::from_bits(bits);
        if to.contains(&lane) {
            let mut path = vec![lane];
            let mut l = prev[lane as usize];
            while l != NONE {
                path.push(l);
                l = prev[l as usize];
            }
            path.push(from);
            path.reverse();
            return Some((path, d));
        }
        for l in onward(net, lane) {
            reach(l, d + seconds(net, l), lane, &mut heap);
        }
    }
    None
}

fn serves(berth: Option<LaneId>, lane: LaneId) -> bool {
    berth.is_none_or(|only| only == lane)
}

/// Where the stop at road offset `offset` is along `lane`.
fn halt(net: &RoadNetwork, lane: LaneId, offset: f32) -> f32 {
    if lane.is_multiple_of(2) {
        offset
    } else {
        net.lane_len[lane as usize] - offset
    }
}

/// The road beside point `p` and how far along it, if a bus can stop there.
pub(super) fn stand(
    net: &RoadNetwork,
    p: Point,
    reach: f32,
) -> Option<(crate::frontage::Frontage, f32)> {
    let f = frontage(net, p, reach)?;
    let lane = f.road * 2;
    let len = net.lane_len[lane as usize];
    let clear = |lane| {
        // A turn lane on the right lies between the kerb and the lane buses stop in.
        let taken = if net.bays(lane)[1].is_some() {
            net.end_room(lane)
        } else {
            net.junction_room(lane)
        };
        taken + END_CLEAR
    };
    let (start, end) = (clear(lane + 1), clear(lane));
    if len < start + end + 1.0 || !(net.drives(lane) || net.drives(lane + 1)) {
        return None;
    }
    let offset = net.road_offset(f.road, f.on);
    Some((f, offset.clamp(start, len - end)))
}

/// The place `offset` metres along `road`'s first lane, and the way a stop there faces: across
/// the road, from the side that `front` faces from.
pub(super) fn place(net: &RoadNetwork, road: u32, offset: f32, front: Point) -> (Point, Point) {
    let (sin, cos) = net.lane_heading(road * 2, offset).sin_cos();
    let side = if front.1 * cos - front.0 * sin < 0.0 {
        -1.0
    } else {
        1.0
    };
    let on = net.lane_point(road * 2, offset, 0.0);
    (on, (-sin * side, cos * side))
}

/// The round trip over `stops`, each with its road and the distance along it. `None` for fewer
/// than two, or if buses cannot get round.
pub(super) fn round_trip(net: &RoadNetwork, stops: &[PointOnRoad], direct: bool) -> Option<Loop> {
    if stops.len() < 2 {
        return None;
    }
    if direct {
        return guided_round(net, stops);
    }
    let out = stops.iter().map(|&s| (s, false));
    let back = stops[1..stops.len() - 1].iter().rev().map(|&s| (s, true));
    let calls: Vec<_> = out.chain(back).collect();
    let (_, (road, _), berth) = calls[0].0;
    // Which side it starts on decides the rest: take the shorter round.
    [road * 2, road * 2 + 1]
        .into_iter()
        .filter(|&l| net.drives(l) && serves(berth, l))
        .filter_map(|first| round_from(net, &calls, first))
        .min_by(|a, b| a.seconds.total_cmp(&b.seconds))
}

fn round_from(net: &RoadNetwork, calls: &[Call], first: LaneId) -> Option<Loop> {
    let mut trip = Loop::default();
    let mut lane = first;
    for (k, &((stop, (_, offset), berth), back)) in calls.iter().enumerate() {
        let here = halt(net, lane, offset);
        trip.visits.push(Visit {
            stop,
            back,
            lane,
            halt: here,
            at: trip.seconds,
        });
        let (_, (road, next), onto) = calls[(k + 1) % calls.len()].0;
        let sides = match onto {
            Some(lane) => [lane; 2],
            None => [road * 2, road * 2 + 1],
        };
        let last = k + 1 == calls.len();
        let to: &[LaneId] = if last { &[first] } else { &sides };
        let (path, time) = leg(net, lane, here, to, next, berth.is_some() == onto.is_some())?;
        trip.seconds += time;
        lane = path[path.len() - 1];
        trip.legs.push(path);
    }
    Some(trip)
}

/// Lane sequence and elapsed seconds, including dwell, from `here` to the next point.
/// As in 0069, a stop-only line takes the first legal side. A guided loop asks about
/// each direction separately so it can choose based on the cost of the whole round. It can only go
/// straight `along` the lane from one kerb stop to the next, or from platform to platform.
fn leg(
    net: &RoadNetwork,
    lane: LaneId,
    here: f32,
    to: &[LaneId],
    next: f32,
    along: bool,
) -> Option<(Vec<LaneId>, f32)> {
    let ahead = halt(net, lane, next) - here;
    let speed = |l| pace(net, l);
    if along && to.contains(&lane) && ahead > 1.0 {
        return Some((vec![lane], ahead / speed(lane) + STOP_S));
    }
    let (path, time) = route(net, lane, to)?;
    let end = path[path.len() - 1];
    let len = |l: LaneId| net.lane_len[l as usize];
    let elapsed = time + (len(lane) - here) / speed(lane)
        - (len(end) - halt(net, end, next)) / speed(end)
        + STOP_S;
    Some((path, elapsed))
}

/// Per leg, the four possible direction pairs. A via's dwell is constant across
/// choices and removed after routing, when joining the legs either side of it.
type Choices = [[Option<(Vec<LaneId>, f32)>; 2]; 2];

fn guided_round(net: &RoadNetwork, points: &[PointOnRoad]) -> Option<Loop> {
    // Both starting directions use the same searches. Never search a forbidden lane.
    let mut legs: Vec<Choices> = Vec::with_capacity(points.len());
    for (k, &(_, (road, offset), berth)) in points.iter().enumerate() {
        let (_, (next, d), onto) = points[(k + 1) % points.len()];
        legs.push(std::array::from_fn(|from| {
            std::array::from_fn(|to| {
                let lane = 2 * road + from as u32;
                let dest = 2 * next + to as u32;
                let served = serves(berth, lane) && serves(onto, dest);
                if !served || !net.drives(lane) || !net.drives(dest) {
                    return None;
                }
                let along = berth.is_some() == onto.is_some();
                leg(net, lane, halt(net, lane, offset), &[dest], d, along)
            })
        }));
    }
    // For a fixed starting direction, only arrival direction affects what can come
    // next. Keep the cheaper prefix per direction; ties favour the lower lane ID.
    let best = |first: usize| {
        let mut costs = [f32::INFINITY; 2];
        costs[first] = 0.;
        let mut parents = Vec::with_capacity(legs.len());
        for choices in &legs {
            let mut previous = [0; 2];
            let mut next = [f32::INFINITY; 2];
            for (from, row) in choices.iter().enumerate() {
                for (to, edge) in row.iter().enumerate() {
                    let Some((_, elapsed)) = edge else {
                        continue;
                    };
                    let cost = costs[from] + elapsed;
                    if cost < next[to] {
                        next[to] = cost;
                        previous[to] = from;
                    }
                }
            }
            parents.push(previous);
            costs = next;
        }
        (costs[first], first, parents)
    };
    let (seconds, mut to, parents) = [best(0), best(1)]
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    if !seconds.is_finite() {
        return None;
    }
    let mut chosen = Vec::with_capacity(legs.len());
    for (choices, previous) in legs.iter_mut().zip(parents).rev() {
        let from = previous[to];
        chosen.push(choices[from][to].take()?);
        to = from;
    }
    let mut trip = Loop::default();
    for (&(stop, (_, offset), _), (path, elapsed)) in points.iter().zip(chosen.into_iter().rev()) {
        let lane = path[0];
        trip.visits.push(Visit {
            stop,
            back: false,
            lane,
            halt: halt(net, lane, offset),
            at: trip.seconds,
        });
        trip.legs.push(path);
        trip.seconds += elapsed;
    }
    Some(trip)
}

impl Transit {
    /// Works out where stops meet the roads, and every line's round trip.
    pub(super) fn derive(&mut self, net: &RoadNetwork) {
        // An edit can change both the visits and their order within the same tick.
        self.live.clear();
        self.at = (0..self.active.len())
            .map(|s| {
                if !self.active[s] {
                    return None;
                }
                if self.via[s] {
                    return super::via_at(net, self.point(s as u32));
                }
                let at = stand(net, (self.x[s], self.y[s]), ON_ROAD)?;
                Some((at.0.road, at.1))
            })
            .collect();
        self.loops = (self.lines.iter())
            .map(|line| self.service(net, line))
            .collect();
    }

    /// The stops of `line` that buses can stop at, with their places.
    pub(super) fn standing(&self, net: &RoadNetwork, line: &[StopId]) -> Vec<PointOnRoad> {
        (line.iter())
            .filter_map(|&s| Some((s, self.at[s as usize]?, self.platform_of(net, s))))
            .collect()
    }
}
