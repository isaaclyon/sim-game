//! Crossing an arm of a junction one stage at a time (ADR 0094). Each stage runs from kerb or
//! island to the next, over some of the arm's tracks, and has a light of its own.

use super::reserve::under_way;
use super::yielding::StepOff;
use super::{Control, Junctions, reverse};
use crate::agents::{AgentId, Agents};
use crate::road::{LaneId, RoadNetwork};
use crate::traffic::{Track, Traffic};

/// Some tracks of an arm: those of the lane that leaves the junction along it, one bit each, and
/// those of the lane that arrives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub arm: LaneId,
    pub out: u8,
    pub into: u8,
}

impl Reach {
    fn covers(&self, track: Track) -> bool {
        let bit = 1 << track.index;
        track.lane == self.arm && self.out & bit != 0
            || track.lane == reverse(self.arm) && self.into & bit != 0
    }
}

impl Junctions {
    /// Someone is on `reach`, or next to go: cars stay off it.
    pub fn take_reach(&mut self, reach: Reach) {
        let ends = [(reach.arm, reach.out), (reverse(reach.arm), reach.into)];
        for (end, (lane, tracks)) in ends.into_iter().enumerate() {
            self.on_foot[lane as usize][end] |= tracks;
            self.walked.push(lane);
        }
    }

    /// The signal group that has to be over before anyone crosses `arm`, where there are lights.
    fn held_by(&self, net: &RoadNetwork, arm: LaneId) -> Option<u8> {
        let node = net.lane_from[arm as usize] as usize;
        (self.control[node] == Control::Signal).then(|| self.group[reverse(arm) as usize])
    }

    /// Whether the light lets people start over `reach`.
    fn may_step(&self, net: &RoadNetwork, reach: Reach) -> bool {
        let Some(own) = self.held_by(net, reach.arm) else {
            return true;
        };
        let n = net.lane_from[reach.arm as usize] as usize;
        // Cars turning on a green of their own go out along the arm, but none come in.
        self.phase[n] != own && !self.closing[n] && (reach.out == 0 || !self.protected[n])
    }

    /// Whether someone who has `waited` at the edge of `reach` may start over it now, as
    /// `step_off` for a whole road. Calls for a green if they need one.
    #[allow(clippy::too_many_arguments)] // As `step_off`.
    pub fn step_over(
        &mut self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        reach: Reach,
        waited: u16,
        tick: u64,
        dt: f32,
    ) -> StepOff {
        let node = net.lane_from[reach.arm as usize];
        let call = |own: u8| (own + 1) % self.groups[node as usize];
        let call = self.held_by(net, reach.arm).map(call);
        if !self.may_step(net, reach) {
            self.call_walk(node, call);
            return StepOff::Red;
        }
        let over = |from: Track, b: AgentId| {
            reach.covers(from)
                || (self.next_track(net, traffic, agents, b, dt)).is_some_and(|to| reach.covers(to))
        };
        let answer = if self.car_first(net, traffic, agents, node, over, waited, dt) {
            StepOff::Wait
        } else {
            let taken = self.crossings[node as usize].iter().any(|c| {
                let [from, to] = c.ends();
                (reach.covers(from) || reach.covers(to))
                    && (c.until > tick || under_way(net, traffic, agents, [from, to]))
            });
            if taken { StepOff::Next } else { StepOff::Go }
        };
        if answer != StepOff::Go {
            // Missing this green, they call for the next.
            self.call_walk(node, call);
        }
        answer
    }
}
