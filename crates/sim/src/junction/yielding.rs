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
/// A car standing there this long goes before people who have just come, seconds.
const CAR_PATIENCE_S: f32 = 6.0;
/// Someone on foot who has waited this long steps off as soon as the road is clear, and cars
/// that can still stop do, seconds.
const WALK_PATIENCE_S: f32 = 12.0;
/// Slower than this, m/s, a car is stopping anyway.
const ROLLING: f32 = 1.0;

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

    /// Someone is on `leg`, or will not wait any longer: cars stay off the roads it crosses.
    pub fn take_arms(&mut self, net: &RoadNetwork, leg: Leg) {
        let from = self.walked.len();
        let mut walked = std::mem::take(&mut self.walked);
        walked.extend(self.arms(net, leg));
        for &lane in &walked[from..] {
            self.on_foot[lane as usize] = true;
        }
        self.walked = walked;
    }

    /// Whether someone has waited so long for cars that the next ones let them cross.
    pub fn insists(waited: u16, dt: f32) -> bool {
        u32::from(waited) >= ticks(WALK_PATIENCE_S, dt)
    }

    /// Whether cars leave the roads of `leg` free for someone who has `waited` for them.
    #[allow(clippy::too_many_arguments)] // Read-only context, then who asks.
    pub fn may_step_off(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        leg: Leg,
        waited: u16,
        tick: u64,
        dt: f32,
    ) -> bool {
        let node = net.lane_to[leg.from as usize];
        self.arms(net, leg).all(|arm| {
            let over = |from: LaneId, to: LaneId| to == arm || from == reverse(arm);
            let taken = self.crossings[node as usize].iter().any(|c| {
                over(c.from, c.to) && (c.until > tick || under_way(net, traffic, agents, c.ends()))
            });
            !taken
                && (self.control[node as usize] == Control::Signal
                    || Self::insists(waited, dt)
                    || !self.car_first(net, traffic, agents, node, over, dt))
        })
    }

    /// Whether a car going `over` a crossing without a light is about to, or has waited to.
    fn car_first(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        node: NodeId,
        over: impl Fn(LaneId, LaneId) -> bool,
        dt: f32,
    ) -> bool {
        let arriving = net.out_lanes(node).iter().map(|&out| reverse(out));
        arriving.flat_map(|l| Track::of(net, l)).any(|track| {
            let Some(b) = traffic.waiting(track, agents) else {
                return false;
            };
            let Some(next) = agents.next_lanes(b)[0] else {
                return false;
            };
            let (b, speed) = (b as usize, agents.speed[b as usize]);
            let left = self.stop[track.lane as usize] - agents.pos[b];
            over(track.lane, next)
                && if speed > ROLLING {
                    left / speed < STEP_OFF_S
                } else {
                    u32::from(agents.stuck_ticks[b]) >= ticks(CAR_PATIENCE_S, dt)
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
