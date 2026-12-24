//! Cars that stop at the door (ADR 0093). On a side lane, a kerb group with one lane for cars
//! (`RoadNetwork::has_side_lane`), a car bound for a building there stops outside it, holds up only those
//! behind it, and leaves the road. One that sets off from there joins the lane at its door. On any other road
//! trips run from junction to junction.

use super::World;
use crate::agents::{AgentId, AgentState};
use crate::building::BuildingId;
use crate::junction::Junctions;
use crate::path::Start;
use crate::road::{LaneId, NodeId};
use crate::traffic::{SPACING, Track};

/// Seconds a car stands outside before it is parked.
const DROP_S: f32 = 3.0;
/// A car this close to its door is there, metres.
const THERE: f32 = 0.05;
/// A door is at least this far from where the junctions at both ends of its road begin, metres.
const CLEAR: f32 = 2.0;
/// A car this near a crosswalk would stand on it, metres.
const ON_CROSSWALK: f32 = 6.0;
/// Kept waiting this long by a queue past their door, a driver is let in, seconds.
const LET_IN_S: f32 = 8.0;
/// Held this long by a side lane that is full, a driver parks at the junction, seconds.
const GIVE_UP_S: f32 = 20.0;

/// A door on a side lane: the lane, and how far along it.
pub(super) type SideDoor = (LaneId, f32);

impl World {
    /// Where cars stop for building `b`, if a side lane runs past it.
    pub(super) fn side_door(&self, b: BuildingId) -> Option<SideDoor> {
        let (road, front) = self.building_access(b)?;
        if ![2 * road, 2 * road + 1]
            .map(|l| self.roads.has_side_lane(l))
            .contains(&true)
        {
            return None;
        }
        let (_, at) = self.frontage(b)?;
        let on = self.roads.lane_point(2 * road, at, 0.0);
        let heading = self.roads.lane_heading(2 * road, at);
        // Cars keep right, so the road's first lane runs past the buildings on its right.
        let right = (front.0 - on.0) * heading.sin() - (front.1 - on.1) * heading.cos();
        let lane = if right > 0.0 { 2 * road } else { 2 * road + 1 };
        if !self.roads.has_side_lane(lane) {
            return None;
        }
        let len = self.roads.lane_len[lane as usize];
        let first = self.roads.mouth_before(lane) + CLEAR + 2.0 * SPACING;
        let last = len - self.roads.junction_room(lane) - CLEAR;
        if first > last {
            return None;
        }
        let mut at = self.along(lane, at);
        if let Some(cross) = (self.crosswalks.on(road))
            .map(|cross| self.along(lane, cross))
            .find(|cross| (cross - at).abs() < ON_CROSSWALK)
        {
            at = cross - ON_CROSSWALK;
        }
        Some((lane, at.clamp(first, last)))
    }

    /// Finds the way of `agent`, who starts at `from` and is bound for `to`, into `path`: from door to door where
    /// side lanes run past them, and otherwise from junction to junction. The way it had is lost if there is
    /// none. Returns where on its last lane the car stops, infinite for its end.
    pub(super) fn find_drive(
        &mut self,
        driver: u64,
        (from, to): (NodeId, NodeId),
        [out, into]: [Option<SideDoor>; 2],
        path: &mut Vec<LaneId>,
    ) -> Option<f32> {
        if out.is_some()
            && let Some(halt) = self.find_side_way(driver, (from, to), [out, into], path)
        {
            return Some(halt);
        }
        if into.is_some()
            && let Some(halt) = self.find_side_way(driver, (from, to), [None, into], path)
        {
            return Some(halt);
        }
        let start = Start::at(from);
        self.find_leg(driver, &start, to, None, path);
        (!path.is_empty()).then_some(f32::INFINITY)
    }

    fn find_leg(
        &mut self,
        driver: u64,
        start: &Start,
        to: NodeId,
        last: Option<LaneId>,
        path: &mut Vec<LaneId>,
    ) -> bool {
        let (roads, delay) = (&self.roads, &self.lane_delay);
        let found = (self.pathfinder).find_from(roads, delay, Some(driver), start, to, last, path);
        self.totals.path_nodes_expanded += u64::from(self.pathfinder.last_expanded);
        found
    }

    fn find_side_way(
        &mut self,
        driver: u64,
        (from, to): (NodeId, NodeId),
        [out, into]: [Option<SideDoor>; 2],
        path: &mut Vec<LaneId>,
    ) -> Option<f32> {
        path.clear();
        if let (Some((lane, start)), Some((other, end))) = (out, into)
            && lane == other
            && start + SPACING < end
        {
            path.push(lane);
            return Some(end);
        }
        let net = &self.roads;
        let to = into.map_or(to, |(lane, _)| net.lane_from[lane as usize]);
        let last = into.map(|(lane, _)| lane);
        let mut start = Start::at(from);
        let mut first = Vec::new();
        if let Some((door, _)) = out {
            first.push(door);
            let mut lane = door;
            // Round a bend it is still in the side lane.
            while net.lane_to[lane as usize] != to
                && let Some(next) = Junctions::round_bend(net, lane)
                && !first.contains(&next)
            {
                first.push(next);
                lane = next;
            }
            start.node = net.lane_to[lane as usize];
            start.came = lane;
            // Nobody turns left out of a side lane, or round, over the lanes beside it. Where only one
            // other road meets this one, all its lanes go on into that.
            let exits = net.out_lanes(start.node);
            let closed = |&next: &LaneId| match exits.len() {
                2 => next == lane ^ 1,
                _ => !(self.junctions).may_turn(net, Track::kerb(lane), next, false),
            };
            start.closed = exits.iter().copied().filter(closed).collect();
        }
        if start.node == to {
            // Straight from one road onto the next.
            if last.is_some_and(|lane| start.closed.contains(&lane)) {
                return None;
            }
        } else if !self.find_leg(driver, &start, to, last, path) {
            return None;
        }
        path.splice(0..0, first);
        path.extend(last);
        (!path.is_empty()).then_some(into.map_or(f32::INFINITY, |(_, at)| at))
    }

    /// Notes where driver `agent` stops on the last lane of its new route. Where that has a side lane, a save
    /// carries it in `walk_end`, 0 for nowhere.
    pub(super) fn set_door(&mut self, agent: AgentId, halt: f32) {
        let a = agent as usize;
        self.agents.halt[a] = halt;
        if self.agents.state[a] != AgentState::Driving && self.own_door(agent).is_some() {
            self.agents.stuck_ticks[a] = 0;
        }
        let last = self.agents.path[a].last();
        if last.is_some_and(|&lane| self.roads.has_side_lane(lane)) {
            self.agents.walk_end[a] = if halt.is_finite() { halt } else { 0.0 };
        }
    }

    /// Works out `Agents::halt` again for everyone in a car, after a load or a change to the roads: a road
    /// that lost its side lanes has no doors to stop at.
    pub(super) fn find_doors(&mut self) {
        self.dropping.clear();
        for agent in 0..self.agents.len() as AgentId {
            let a = agent as usize;
            let state = self.agents.state[a];
            let drives = matches!(state, AgentState::Entering | AgentState::Driving);
            if !drives || self.agents.kerb[a] || self.agents.citizen[a].is_none() {
                continue;
            }
            let at = self.agents.walk_end[a];
            let stops = (self.agents.path[a].last()).is_some_and(|&lane| {
                at > 0.0 && self.roads.has_side_lane(lane) && self.is_door_of(agent, (lane, at))
            });
            self.agents.halt[a] = if stops { at } else { f32::INFINITY };
            self.watch_for_door(agent);
        }
    }

    /// Whether `door` is where `agent` is bound for. Before its road had side lanes, `walk_end` was left over
    /// from an earlier walk.
    fn is_door_of(&self, agent: AgentId, (lane, at): SideDoor) -> bool {
        let c = self.agents.citizen[agent as usize];
        let to = c.and_then(|c| self.citizens.destination[c as usize]);
        to.is_none_or(|b| {
            let near = |(l, m): SideDoor| l == lane && (m - at).abs() <= 2.0 * ON_CROSSWALK;
            self.side_door(b).is_some_and(near)
        })
    }

    /// Notes a car that drives onto the lane its door is on. One that a change of route brought there past
    /// a divider drives on to the junction.
    pub(super) fn watch_for_door(&mut self, agent: AgentId) {
        let a = agent as usize;
        if self.agents.halt[a].is_finite()
            && !self.agents.kerb[a]
            && self.agents.state[a] == AgentState::Driving
            && self.on_last_lane(a)
        {
            if self.agents.on_track[a] == 0 {
                self.dropping.insert(agent);
            } else {
                self.set_door(agent, f32::INFINITY);
            }
        }
    }

    /// One tick of every car on the lane its door is on, before traffic moves.
    pub(super) fn tick_doors(&mut self) {
        if self.dropping.is_empty() {
            return;
        }
        let long = self.secs_to_ticks(DROP_S) as u16;
        let mut dropping = std::mem::take(&mut self.dropping);
        dropping.retain(|&agent| {
            let a = agent as usize;
            let there = self.agents.state[a] == AgentState::Driving
                && self.agents.halt[a].is_finite()
                && self.on_last_lane(a);
            if !there {
                return false;
            }
            if self.agents.pos[a] >= self.agents.halt[a] - THERE {
                self.agents.speed[a] = 0.0;
                self.agents.stuck_ticks[a] += 1;
                if self.agents.stuck_ticks[a] >= long {
                    self.leave_road(agent);
                    return false;
                }
            }
            self.traffic.mark_halt(self.agents.lane[a]);
            true
        });
        self.dropping = dropping;
    }

    /// Ends the trip of a car that stands anywhere in its queue.
    fn leave_road(&mut self, agent: AgentId) {
        self.traffic.remove(agent, &self.agents);
        self.agents.cleared[agent as usize] = false;
        self.finish_trip(agent);
    }

    /// Whether `agent`, `waited` ticks at a junction, gave up on the full side lane its door is on and parked
    /// where it is, as on roads without one.
    pub(super) fn gives_up_door(&mut self, agent: AgentId, waited: u16) -> bool {
        let a = agent as usize;
        let last = self.agents.halt[a].is_finite() && self.agents.next_lanes(agent)[1].is_none();
        if !last
            || self.agents.kerb[a]
            || u64::from(waited) < self.secs_to_ticks(GIVE_UP_S)
            || (self.junctions).way_clear(&self.roads, &self.traffic, &self.agents, agent)
        {
            return false;
        }
        self.leave_road(agent);
        true
    }

    /// Puts `agent` on the side lane at its door, `at` metres along it, once there is a gap.
    pub(super) fn join_at_door(&mut self, agent: AgentId, at: f32) -> bool {
        let a = agent as usize;
        let track = Track::kerb(self.agents.path[a][0]);
        let crossings: Vec<f32> = (self.crosswalks.on(track.lane / 2))
            .map(|cross| self.along(track.lane, cross))
            .collect();
        let clear = |pos: f32| crossings.iter().all(|c| (c - pos).abs() >= ON_CROSSWALK);
        if self.traffic.join(track, at, agent, &mut self.agents, clear) {
            self.settle_entered(agent);
            return true;
        }
        self.agents.stuck_ticks[a] = self.agents.stuck_ticks[a].saturating_add(1);
        if u64::from(self.agents.stuck_ticks[a]) >= self.secs_to_ticks(LET_IN_S) {
            self.traffic.hold_behind(track, at, &self.agents);
        }
        false
    }

    /// Where `agent`, about to join the first lane of its route, has its door on it.
    pub(super) fn own_door(&self, agent: AgentId) -> Option<f32> {
        let a = agent as usize;
        let first = self.agents.path[a][0];
        if !self.roads.has_side_lane(first) || self.agents.kerb[a] {
            return None;
        }
        let home = self.citizens.location[self.agents.citizen[a]? as usize];
        let (lane, at) = self.side_door(home)?;
        (lane == first).then_some(at)
    }
}
