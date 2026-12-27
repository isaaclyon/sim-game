//! People and cars giving way to each other (ADR 0026): a car does not drive over a road that
//! someone is crossing, and nobody steps out in front of one that is on its way.
//!
//! An arm is named by the lane that leaves the junction along it.

use std::f32::consts::PI;

use super::reserve::under_way;
use super::{ANGLE_PER_M, Control, Junctions, Turn, Verdict, reverse, ticks, wrap};
use crate::agents::{AgentId, Agents};
use crate::road::{LaneId, NodeId, RoadNetwork, Side};
use crate::traffic::{Track, Traffic};

/// Without a light, nobody steps off if a car will be there within this, seconds.
const STEP_OFF_S: f32 = 5.0;
/// Without a light, someone on foot who has waited this long steps off as soon as the road is
/// clear, and cars that can still stop do, seconds.
const WALK_PATIENCE_S: f32 = 12.0;
/// Without a light, every car held this long that has somewhere to go crosses before more people
/// start, seconds. One car between two crowds left the last of several waiting over a minute.
const CAR_PATIENCE_S: f32 = 20.0;
/// With a light, people have this first part of their green to start, seconds. After that a car
/// waiting to turn over the crossing goes first, or a crowd would use up the whole green.
const WALK_S: f32 = 8.0;
/// Slower than this, m/s, a car is stopping anyway.
const ROLLING: f32 = 1.0;
/// A car this close to its stop line stands at it, metres.
const AT_LINE: f32 = 1.0;

/// What someone about to cross should do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StepOff {
    Go,
    /// A car goes first.
    Wait,
    /// It is their turn, once a car already on its way is past. No other may start.
    Next,
    /// The light is against them.
    Red,
}

/// Which roads someone crosses: all of them, or for a left turn those before or after the corner.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Leg {
    pub from: LaneId,
    pub to: LaneId,
    pub second: bool,
    /// Where the way over starts and ends on the junction circle, for a rider whose bike lane
    /// has tracks outside it on either road. Others stay outside the cars beside them, and the
    /// arms say all.
    pub path: Option<[f32; 2]>,
}

impl Junctions {
    /// Whether some car's way through the joint `node` crosses that of riders on a bike lane
    /// inside the road: the lane lies elsewhere on the next road, or cars may change track over it.
    pub(super) fn bikes_cross(&self, net: &RoadNetwork, node: NodeId) -> bool {
        let out = net.out_lanes(node);
        // Only a dead end is for turning round.
        let ways = || {
            let onto = move |from| out.iter().map(move |&to| (from, to));
            (out.iter().flat_map(move |&l| onto(reverse(l))))
                .filter(move |&(from, to)| out.len() == 1 || to != reverse(from))
        };
        let mut paths = ways().filter_map(|(from, to)| self.ride(net, from, to, false).path);
        paths.any(|path| {
            ways().any(|(from, to)| {
                Track::of(net, from).any(|a| Track::of(net, to).any(|b| self.cuts(net, path, a, b)))
            })
        })
    }

    /// The way a rider goes on this part of a turn, if a bike lane inside the road is on it.
    pub fn ride(&self, net: &RoadNetwork, from: LaneId, to: LaneId, second: bool) -> Leg {
        let (a, b) = (net.side(from), net.side(to));
        let path = (a.bike_inside || b.bike_inside).then(|| {
            // From where cars on the kerb track start and end, so that riders keep their place
            // among the tracks on every class, however far round the circle it puts those.
            let beyond = |side: &Side| ANGLE_PER_M * (side.rider_m() - side.track_m(0));
            let start = wrap(self.chord_in[from as usize] + beyond(a));
            let end = wrap(self.chord_out[to as usize] - beyond(b));
            let left = to != reverse(from)
                && !net.is_joint(net.lane_to[from as usize])
                && self.turn(from, to) == Turn::Left;
            // Left turns go by the corner across the road, between the two kerbs.
            let corner = wrap(start + wrap(end - start) / 2.0);
            match (left, second) {
                (false, false) => Some([start, end]),
                (false, true) => None, // Over it already.
                (true, false) => Some([start, corner]),
                (true, true) => Some([corner, end]),
            }
        });
        Leg {
            from,
            to,
            second,
            path: path.flatten(),
        }
    }

    /// Whether a car from `from` to `to` drives over a rider's way through the junction.
    fn cuts(&self, net: &RoadNetwork, [start, end]: [f32; 2], from: Track, to: Track) -> bool {
        let mut out = self.chord_end(to);
        if to.lane == reverse(from.lane) {
            // Turning round, it swings out over the whole of the road.
            out -= ANGLE_PER_M * net.side(to.lane).corner_m();
        }
        let arc = wrap(end - start);
        let inside = |x: f32| wrap(x - start) < arc;
        inside(self.chord_start(from)) != inside(out)
    }

    /// The arms of the junction that `leg` goes across.
    fn arms<'a>(&'a self, net: &'a RoadNetwork, leg: Leg) -> impl Iterator<Item = LaneId> + 'a {
        let node = net.lane_to[leg.from as usize];
        let back = reverse(leg.from);
        let angle = move |out: LaneId| {
            wrap(wrap(self.departure[out as usize]) - self.arrive[leg.from as usize])
        };
        let left = self.turn(leg.from, leg.to) == Turn::Left;
        let end = angle(leg.to);
        let any = self.control[node as usize] != Control::None;
        (net.out_lanes(node).iter().copied()).filter(move |&out| {
            if leg.to == back {
                return any && out == back;
            }
            let at = angle(out);
            // On the sidewalk to the right, they come past the arms counter-clockwise.
            any && out != back
                && at < end
                && (if left {
                    (at > 0.75 * PI) == leg.second
                } else {
                    !leg.second
                })
        })
    }

    /// Whether cars may drive across `leg`.
    #[cfg(test)]
    pub fn crosses(&self, net: &RoadNetwork, leg: Leg) -> bool {
        leg.path.is_some() || self.arms(net, leg).next().is_some()
    }

    /// Forgets who is in the way of cars, before walkers move.
    pub fn clear_arms(&mut self) {
        for lane in self.walked.drain(..) {
            self.on_foot[lane as usize] = [0; 2];
        }
        self.ridden.clear();
        self.on_foot.resize(self.stop.len(), [0; 2]);
    }

    /// Someone is on `leg`, or next to go: cars stay off the roads it crosses.
    pub fn take_arms(&mut self, net: &RoadNetwork, leg: Leg) {
        let from = self.walked.len();
        let mut walked = std::mem::take(&mut self.walked);
        walked.extend(self.arms(net, leg));
        let to = walked.len();
        for k in from..to {
            let (out, into) = (walked[k], reverse(walked[k]));
            self.on_foot[out as usize][0] = u8::MAX;
            self.on_foot[into as usize][1] = u8::MAX;
            walked.push(into);
        }
        self.walked = walked;
        if let Some(path) = leg.path {
            self.ridden.push((net.lane_to[leg.from as usize], path));
        }
    }

    /// Whether someone who has `waited` at the kerb may start on `leg` now. Without a light
    /// whoever has waited longest goes first, on foot or in a car, so neither starves.
    #[allow(clippy::too_many_arguments)] // Read-only context, then who asks.
    pub fn step_off(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        leg: Leg,
        waited: u16,
        tick: u64,
        dt: f32,
    ) -> StepOff {
        let node = net.lane_to[leg.from as usize];
        let mut answer = StepOff::Go;
        if let Some(path) = leg.path
            && self.control[node as usize] != Control::None
        {
            let over = |from: Track, b: AgentId| {
                let to = self.next_track(net, traffic, agents, b, dt);
                to.is_some_and(|to| self.cuts(net, path, from, to))
            };
            if self.car_first(net, traffic, agents, node, over, waited, dt) {
                return StepOff::Wait;
            }
            let taken = self.crossings[node as usize].iter().any(|c| {
                let [from, to] = c.ends();
                self.cuts(net, path, from, to)
                    && (c.until > tick || under_way(net, traffic, agents, [from, to]))
            });
            if taken {
                answer = StepOff::Next;
            }
        }
        for arm in self.arms(net, leg) {
            let over = |from: LaneId, to: LaneId| to == arm || from == reverse(arm);
            let car_over = |from: Track, b: AgentId| {
                agents.next_lanes(b)[0].is_some_and(|to| over(from.lane, to))
            };
            if self.car_first(net, traffic, agents, node, car_over, waited, dt) {
                return StepOff::Wait;
            }
            let taken = self.crossings[node as usize].iter().any(|c| {
                over(c.from, c.to) && (c.until > tick || under_way(net, traffic, agents, c.ends()))
            });
            if taken {
                answer = StepOff::Next;
            }
        }
        answer
    }

    /// Whether a car going `over` a crossing has its turn before someone who has `waited`.
    #[allow(clippy::too_many_arguments)] // As `step_off`.
    pub(super) fn car_first(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        node: NodeId,
        over: impl Fn(Track, AgentId) -> bool,
        waited: u16,
        dt: f32,
    ) -> bool {
        let n = node as usize;
        let light = self.control[n] == Control::Signal;
        if light && self.elapsed[n] < ticks(WALK_S, dt) {
            return false;
        }
        let insists = u32::from(waited) >= ticks(WALK_PATIENCE_S, dt);
        let arriving = net.out_lanes(node).iter().map(|&out| reverse(out));
        arriving.flat_map(|l| Track::of(net, l)).any(|track| {
            let lane = track.lane as usize;
            if light && self.group[lane] != self.phase[n] {
                return false; // It has a green of its own to come.
            }
            let Some(b) = traffic.waiting(track, agents) else {
                return false;
            };
            let id = b;
            let (b, speed) = (b as usize, agents.speed[b as usize]);
            let left = self.stop[lane] - agents.pos[b];
            over(track, id)
                && if light {
                    left < AT_LINE
                } else if speed > ROLLING {
                    !insists && left / speed < STEP_OFF_S
                } else {
                    let held = agents.stuck_ticks[b];
                    held > waited
                        || u32::from(held) >= ticks(CAR_PATIENCE_S, dt)
                            && (self.next_track(net, traffic, agents, id, dt))
                                .is_some_and(|to| self.exit_clear(net, traffic, agents, to))
                }
        })
    }

    /// The same about riders on a bike lane inside the road, whose way crosses the car's.
    pub(super) fn yield_to_riders(
        &self,
        net: &RoadNetwork,
        from: Track,
        to: Track,
    ) -> Option<Verdict> {
        let node = net.lane_to[from.lane as usize];
        let crossed =
            (self.ridden.iter()).any(|&(n, path)| n == node && self.cuts(net, path, from, to));
        crossed.then(|| self.give_way(node, from.lane, to.lane))
    }

    /// What a car going `from` → `to` does about people crossing in its way, if there are any.
    pub(super) fn yield_to_walkers(
        &self,
        net: &RoadNetwork,
        from: Track,
        to: Track,
    ) -> Option<Verdict> {
        let on = |track: Track, end: usize| {
            let feet = self.on_foot.get(track.lane as usize);
            feet.is_some_and(|f| f[end] & 1 << track.index != 0)
        };
        if !on(from, 1) && !on(to, 0) {
            return None;
        }
        let node = net.lane_to[from.lane as usize];
        Some(self.give_way(node, from.lane, to.lane))
    }

    /// At a light they are soon gone, and turning left has a light of its own to wait for.
    fn give_way(&self, node: NodeId, from: LaneId, to: LaneId) -> Verdict {
        let light =
            self.control[node as usize] == Control::Signal && self.turn(from, to) != Turn::Left;
        if light { Verdict::Red } else { Verdict::Wait }
    }
}
