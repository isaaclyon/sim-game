//! People and cars giving way to each other (ADR 0026): a car does not drive over a road that
//! someone is crossing, and nobody steps out in front of one that is on its way.
//!
//! An arm is named by the lane that leaves the junction along it.

use std::f32::consts::PI;

use super::reserve::under_way;
use super::{Control, Junctions, Turn, Verdict, reverse, ticks, wrap};
use crate::agents::Agents;
use crate::road::{LaneId, NodeId, RoadNetwork};
use crate::traffic::{Track, Traffic};

/// Without a light, nobody steps off if a car will be there within this, seconds.
const STEP_OFF_S: f32 = 5.0;
/// Without a light, someone on foot who has waited this long steps off as soon as the road is
/// clear, and cars that can still stop do, seconds.
const WALK_PATIENCE_S: f32 = 12.0;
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
}

/// Which roads someone crosses: all of them, or for a left turn those before or after the corner.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Leg {
    pub from: LaneId,
    pub to: LaneId,
    pub second: bool,
}

impl Junctions {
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

    /// Whether `leg` goes across any road at all.
    pub fn crosses(&self, net: &RoadNetwork, leg: Leg) -> bool {
        self.arms(net, leg).next().is_some()
    }

    /// Forgets who is in the way of cars, before walkers move.
    pub fn clear_arms(&mut self) {
        for lane in self.walked.drain(..) {
            self.on_foot[lane as usize] = false;
        }
        self.on_foot.resize(self.stop.len(), false);
    }

    /// Someone is on `leg`, or next to go: cars stay off the roads it crosses.
    pub fn take_arms(&mut self, net: &RoadNetwork, leg: Leg) {
        let from = self.walked.len();
        let mut walked = std::mem::take(&mut self.walked);
        walked.extend(self.arms(net, leg));
        for &lane in &walked[from..] {
            self.on_foot[lane as usize] = true;
        }
        self.walked = walked;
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
        for arm in self.arms(net, leg) {
            let over = |from: LaneId, to: LaneId| to == arm || from == reverse(arm);
            if self.car_first(net, traffic, agents, node, over, waited, dt) {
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
    fn car_first(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        node: NodeId,
        over: impl Fn(LaneId, LaneId) -> bool,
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
            let Some(next) = agents.next_lanes(b)[0] else {
                return false;
            };
            let (b, speed) = (b as usize, agents.speed[b as usize]);
            let left = self.stop[lane] - agents.pos[b];
            over(track.lane, next)
                && if light {
                    left < AT_LINE
                } else if speed > ROLLING {
                    !insists && left / speed < STEP_OFF_S
                } else {
                    agents.stuck_ticks[b] > waited
                }
        })
    }

    /// What a car going `from` → `to` does about people crossing in its way, if there are any.
    pub(super) fn yield_to_walkers(
        &self,
        net: &RoadNetwork,
        from: LaneId,
        to: LaneId,
    ) -> Option<Verdict> {
        let on = |arm: LaneId| self.on_foot.get(arm as usize) == Some(&true);
        if !on(reverse(from)) && !on(to) {
            return None;
        }
        let node = net.lane_to[from as usize] as usize;
        // At a light they are soon gone, and turning left has a light of its own to wait for.
        let light = self.control[node] == Control::Signal && self.turn(from, to) != Turn::Left;
        Some(if light { Verdict::Red } else { Verdict::Wait })
    }
}
