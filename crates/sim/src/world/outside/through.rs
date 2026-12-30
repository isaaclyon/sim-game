//! The cars that only pass through (ADR 0104), from one end of the road from outside to the other.

use super::{Errand, NEAR_M};
use crate::agents::{AgentId, AgentState};
use crate::clock::clock_at;
use crate::geometry::dist;
use crate::road::{LaneId, NodeId, RoadClass};
use crate::world::World;

/// Seconds between cars passing through, by the hours of the day in fours from midnight.
const THROUGH_S: [f32; 6] = [70.0, 14.0, 12.0, 14.0, 12.0, 30.0];

impl World {
    /// The lanes along the road from outside from one of its nodes to another.
    pub(super) fn along_outside_road(&self, from: NodeId, to: NodeId) -> Option<Vec<LaneId>> {
        let mut way: Vec<LaneId> = Vec::new();
        let mut at = from;
        while at != to {
            let next = (self.roads.out_lanes(at).iter().copied()).find(|&l| {
                self.roads.lane_class(l) == RoadClass::Outside
                    && way.last().is_none_or(|&last| last ^ 1 != l)
            })?;
            way.push(next);
            at = self.roads.lane_to[next as usize];
        }
        (!way.is_empty()).then_some(way)
    }

    /// The last junction or bend of the road from outside on the way from its end `gate` that is still
    /// `NEAR_M` from `to`.
    pub(super) fn on_the_way(&self, gate: NodeId, to: NodeId) -> NodeId {
        let far = |n: NodeId| {
            let at = |n: usize| (self.roads.node_x[n], self.roads.node_y[n]);
            dist(at(n as usize), at(to as usize)) >= NEAR_M
        };
        let (mut at, mut came) = (gate, None);
        loop {
            let on = (self.roads.out_lanes(at).iter().copied())
                .find(|&l| self.roads.lane_class(l) == RoadClass::Outside && Some(l ^ 1) != came);
            // It never comes near: all the way from its end, then.
            let Some(on) = on else { return gate };
            let next = self.roads.lane_to[on as usize];
            if !far(next) {
                return at;
            }
            (at, came) = (next, Some(on));
        }
    }

    /// Now and then a car passes through, more by day than at night. Never on a road that ends in
    /// town: whoever comes in there has come to stay.
    pub(in crate::world) fn tick_through_traffic(&mut self) {
        if self.outside.gates.len() < 2 || self.totals.tick < self.outside.next_through {
            return;
        }
        let hour = clock_at(self.totals.tick, self.cfg.dt).second_of_day / 3600;
        let apart = THROUGH_S[hour as usize / 4];
        let share = self.outside.below(1000) as f32 / 1000.0;
        self.outside.next_through =
            self.totals.tick + self.secs_to_ticks(apart * (0.4 + 1.2 * share));
        let k = self.outside.below(2) as usize;
        let (Some(from), Some(to)) = (self.gate(k), self.gate(1 - k)) else {
            return;
        };
        let Some(way) = self.along_outside_road(from, to) else {
            return;
        };
        let agent = self.send_car(Errand::PassingThrough, from, to);
        self.path_queue.pop_back();
        self.pass(agent, way, to);
    }

    /// Puts a car on a way that is known, so that it never goes through town.
    pub(super) fn pass(&mut self, agent: AgentId, way: Vec<LaneId>, to: NodeId) {
        let a = agent as usize;
        self.agents.node[a] = self.roads.lane_from[way[0] as usize];
        self.agents.dest[a] = to;
        self.agents.path[a] = way;
        self.agents.path_idx[a] = 0;
        self.agents.speed[a] = 0.0;
        self.agents.stuck_ticks[a] = 0;
        self.set_door(agent, f32::INFINITY);
        self.agents.state[a] = AgentState::Entering;
        self.entering.push(agent);
    }
}

/// A way the other way round.
pub(super) fn back_along(way: Vec<LaneId>) -> Vec<LaneId> {
    way.into_iter().rev().map(|l| l ^ 1).collect()
}
