//! The cars that only pass through (ADR 0104), from one end of the road from outside to the other.

use super::{By, Errand};
use crate::agents::{AgentId, AgentState};
use crate::clock::clock_at;
use crate::road::{LaneId, NodeId, RoadClass};
use crate::world::World;

/// Seconds between cars passing through, by the hours of the day in fours from midnight.
const THROUGH_S: [f32; 6] = [70.0, 14.0, 12.0, 14.0, 12.0, 30.0];

/// While the town is young the road is busier by this much, and one that ends in town has somebody
/// come to look about this often: its first families are among them.
const YOUNG: f32 = 0.6;
const LOOKING_S: f32 = 20.0;

impl World {
    /// The lanes along the road from outside from `at` to where it ends, not back along `came`.
    /// `check_outside` makes sure that it is one line; the limit keeps any other from holding up the game.
    pub(super) fn onward(&self, mut at: NodeId, came: Option<LaneId>) -> Vec<LaneId> {
        let (mut way, mut came) = (Vec::new(), came);
        while way.len() < self.roads.lane_count()
            && let Some(next) = (self.roads.out_lanes(at).iter().copied())
                .find(|&l| self.roads.lane_class(l) == RoadClass::Outside && Some(l ^ 1) != came)
        {
            way.push(next);
            (at, came) = (self.roads.lane_to[next as usize], Some(next));
        }
        way
    }

    /// The lanes along the road from outside from one of its nodes to another.
    pub(super) fn along_outside_road(&self, from: NodeId, to: NodeId) -> Option<Vec<LaneId>> {
        (self.roads.out_lanes(from).iter())
            .filter(|&&l| self.roads.lane_class(l) == RoadClass::Outside)
            .find_map(|&first| {
                let mut way = vec![first];
                way.extend(self.onward(self.roads.lane_to[first as usize], Some(first)));
                let there = |&l: &LaneId| self.roads.lane_to[l as usize] == to;
                way.truncate(way.iter().position(there)? + 1);
                Some(way)
            })
    }

    /// Whether the road from outside is one line from its first gate, to its second if it has one.
    pub(super) fn outside_road_is_a_line(&self) -> bool {
        let arms = |n: NodeId| {
            let on = |&&l: &&LaneId| self.roads.lane_class(l) == RoadClass::Outside;
            self.roads.out_lanes(n).iter().filter(on).count()
        };
        let roads = (self.roads.active_roads())
            .filter(|&r| self.roads.road_class(r) == RoadClass::Outside)
            .count();
        if !self.has_outside_road() {
            return roads == 0;
        }
        let Some(gate) = self.gate(0).filter(|&g| arms(g) == 1) else {
            return false;
        };
        let way = self.onward(gate, None);
        let end = way.last().map(|&l| self.roads.lane_to[l as usize]);
        way.len() == roads
            && way
                .iter()
                .all(|&l| arms(self.roads.lane_to[l as usize]) <= 2)
            && end.is_some_and(|end| arms(end) == 1)
            && (self.outside.gates.len() == 1 || end == self.gate(1))
    }

    /// Now and then a car passes through, more by day than at night. Where the road ends in town
    /// there is no through: while the town is young, people come to look and turn round.
    pub(in crate::world) fn tick_through_traffic(&mut self) {
        if !self.has_outside_road() || self.totals.tick < self.outside.next_through {
            return;
        }
        let hour = clock_at(self.totals.tick, self.cfg.dt).second_of_day / 3600;
        let young = self.is_young();
        let apart = match self.outside.gates.len() {
            1 if !young => return,
            1 => LOOKING_S,
            _ if young => THROUGH_S[hour as usize / 4] * YOUNG,
            _ => THROUGH_S[hour as usize / 4],
        };
        let share = self.outside.below(1000) as f32 / 1000.0;
        self.outside.next_through =
            self.totals.tick + self.secs_to_ticks(apart * (0.4 + 1.2 * share));
        let k = self.outside.below(self.outside.gates.len() as u32) as usize;
        let Some((errand, way)) = self.way_from_gate(k) else {
            return;
        };
        let to = self.roads.lane_to[way[way.len() - 1] as usize];
        let agent = self.car_for(errand, self.roads.lane_from[way[0] as usize]);
        let truck = self.a_truck_passes();
        let car = self.outside.find(agent).expect("just made");
        if truck {
            self.outside.cars[car].by = By::Truck;
        }
        self.pass(agent, way, to);
    }

    /// Where those who only pass by go from gate `k`: out by the other, or to where the road ends and
    /// round and back.
    pub(super) fn way_from_gate(&self, k: usize) -> Option<(Errand, Vec<LaneId>)> {
        let from = self.gate(k)?;
        if self.outside.gates.len() == 2 {
            let way = self.along_outside_road(from, self.gate(1 - k)?)?;
            return Some((Errand::PassingThrough, way));
        }
        let mut way = self.onward(from, None);
        way.extend(back_along(&way));
        (!way.is_empty()).then_some((Errand::Looking, way))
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
pub(super) fn back_along(way: &[LaneId]) -> Vec<LaneId> {
    way.iter().rev().map(|l| l ^ 1).collect()
}
