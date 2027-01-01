//! Citizens on foot (ADR 0026) or on a bike (ADR 0070): walk routes between building fronts, and walkers stepping
//! along sidewalks each tick. Walkers stay out of lane queues, and take turns with
//! cars where they cross a road (`junction/yielding.rs`).

use super::World;
use super::rail::Halt;
use super::transit::StopId;
use crate::agents::{AgentId, AgentState};
use crate::building::BuildingId;
use crate::citizen::CitizenId;
use crate::geometry::Point;
use crate::junction::{Leg, StepOff, Turn};
use crate::road::{LaneId, NodeId, RoadClass, RoadId};

/// How much farther people walk to or from a pedestrian street (ADR 0068).
pub(super) const STROLL: f32 = 1.5;
/// Between bikes waiting at a red light, metres.
const BIKE_GAP: f32 = 1.9;

/// Where a trip on foot or by bike meets the road: the nearer end of a road, the road, and the
/// distance along the road's lane `2k`.
pub(super) type Door = (NodeId, RoadId, f32);

impl World {
    /// Whether someone who walks up to `limit` metres would walk between two buildings: half as
    /// far again if either stands on a pedestrian street (ADR 0068).
    pub(super) fn walkable(&self, a: BuildingId, b: BuildingId, limit: f32) -> bool {
        let far = self.front_distance(a, b);
        far <= limit || far <= limit * STROLL && (self.on_foot_street(a) || self.on_foot_street(b))
    }

    /// Whether `b` stands on a pedestrian street.
    fn on_foot_street(&self, b: BuildingId) -> bool {
        self.building_access(b)
            .is_some_and(|(road, _)| self.roads.road_class(road) == RoadClass::Pedestrian)
    }

    /// Straight-line distance between two buildings' front points, metres.
    pub(super) fn front_distance(&self, a: BuildingId, b: BuildingId) -> f32 {
        let (pa, pb) = (self.building_front(a), self.building_front(b));
        (pa.0 - pb.0).hypot(pa.1 - pb.1)
    }

    /// How far citizen `c` may walk for a job (`job`) or their next stop, or `None` if they
    /// can drive there. Jobs are judged from home; other stops from where `c` is now, where a
    /// car is only at hand if it came along (ADR 0026).
    pub(super) fn walk_reach(&self, c: CitizenId, job: bool) -> Option<f32> {
        let i = c as usize;
        let drives = if job || self.citizens.location[i] == self.home_building(c) {
            self.citizens.owns_car[i]
        } else {
            self.citizens.car_out[i]
        };
        (!drives).then_some(self.citizens.walk_limit[i])
    }

    /// The road building `b` fronts and its front point's distance along that road's lane
    /// `2k`, or `None` without access.
    pub(super) fn frontage(&self, b: BuildingId) -> Option<(RoadId, f32)> {
        if self.buildings.active.get(b as usize) != Some(&true) {
            return None;
        }
        let (road, front) = self.building_access(b)?;
        let at = self.roads.road_offset(road, front);
        Some((road, self.roads.off_wide_junctions(road, at)))
    }

    /// Where a walk to or from building `b` meets the road: the nearer end of its road, the
    /// road, and the distance along the road's lane `2k`.
    pub(super) fn door(&self, b: BuildingId) -> Option<Door> {
        let (road, at) = self.frontage(b)?;
        Some((self.building_node(b)?, road, at))
    }

    /// `door` for a bus stop.
    fn stop_door(&self, s: StopId) -> Option<Door> {
        let (road, at) = self.stop_frontage(s)?;
        Some(self.road_door(road, at))
    }

    fn halt_door(&self, halt: Halt) -> Option<Door> {
        match halt {
            Halt::Stop(s) => self.stop_door(s),
            Halt::Station(s) => self.station_door(s).map(|(door, _)| door),
        }
    }

    /// Where someone stands at `halt`, or else by building `b`, and the bus stop it is if any.
    fn halts_at(&self, b: BuildingId, halt: Option<Halt>) -> (Point, Option<StopId>) {
        match halt {
            Some(Halt::Stop(s)) => (self.stands_at(b, Some(s)), Some(s)),
            Some(Halt::Station(s)) => {
                let door = self.station_door(s).expect("the walk starts or ends there");
                (door.1, None)
            }
            None => (self.stands_at(b, None), None),
        }
    }

    /// A stop or parked car meets the walking network at the nearer end of its road.
    pub(super) fn road_door(&self, road: RoadId, at: f32) -> Door {
        let (a, b) = self.roads.road_ends(road);
        let nearer = if at * 2.0 <= self.roads.lane_len[road as usize * 2] {
            a
        } else {
            b
        };
        (nearer, road, at)
    }

    /// Distance along `lane` of the point `offset` metres along its road's lane `2k`.
    pub(super) fn along(&self, lane: LaneId, offset: f32) -> f32 {
        if lane.is_multiple_of(2) {
            offset
        } else {
            self.roads.lane_len[lane as usize] - offset
        }
    }

    /// Puts citizen `c`'s slot `agent` on foot from their location's front point, or the bus
    /// stop or station they got off at, to their destination's front point, or where they catch
    /// their bus or train (ADR 0069, 0120), over the shortest
    /// walk, or the calmest ride if they came by bike. False if either end lacks access or no
    /// route links them.
    pub(super) fn plan_walk(&mut self, agent: AgentId, c: CitizenId, off_at: Option<Halt>) -> bool {
        let i = c as usize;
        let (origin, Some(dest)) = (self.citizens.location[i], self.citizens.destination[i]) else {
            return false;
        };
        let from = match off_at {
            Some(halt) => self.halt_door(halt),
            None => self.door(origin),
        };
        let catch = self.first_halt(c);
        let to = match catch {
            Some(halt) => self.halt_door(halt),
            None => self.door(dest),
        };
        let (Some(from), Some(to)) = (from, to) else {
            return false;
        };
        let a = agent as usize;
        let ride = self.citizens.bike_out[i].then_some(f32::INFINITY);
        let Some(was) = self.start_walk_leg(agent, Some(c), from, to, ride) else {
            return false;
        };
        if ride.is_none() {
            let ((start, off), (end, board)) =
                (self.halts_at(origin, off_at), self.halts_at(dest, catch));
            let reached = self.plan_sides(agent, start, end, off, board);
            if !reached {
                self.agents.state[a] = was;
                return false;
            }
        } else {
            self.bike_entry(agent);
            // From a door past the stop line they too wait their turn to cross the cars' way.
            let lane = self.agents.lane[a];
            if let Some(&to) = self.agents.path[a].get(1)
                && self.leg(agent, lane, to, false).path.is_some()
            {
                let line = self.junctions.kerb(&self.roads, lane);
                self.agents.pos[a] = self.agents.pos[a].min(line);
            }
        }
        self.settle_turn(agent);
        true
    }

    /// Starts a leg between two doors, whether they're buildings, stops or parking.
    /// Those who came by train are no citizens (ADR 0118).
    /// Return the previous state in case the sidewalk planner can't finish the route.
    pub(super) fn start_walk_leg(
        &mut self,
        agent: AgentId,
        c: Option<CitizenId>,
        from: Door,
        to: Door,
        ride: Option<f32>,
    ) -> Option<AgentState> {
        let a = agent as usize;
        let mut path = std::mem::take(&mut self.agents.path[a]);
        let ends = self.find_way(from, to, ride, &mut path);
        self.agents.path[a] = path;
        let (start, end) = ends?;
        let lane = self.agents.path[a][0];
        let speed = self.speed_on_foot(c, lane);
        let agents = &mut self.agents;
        agents.lane[a] = lane;
        agents.path_idx[a] = 0;
        agents.pos[a] = start;
        agents.walk_end[a] = end;
        agents.speed[a] = speed;
        agents.node[a] = from.0;
        agents.dest[a] = to.0;
        agents.stuck_ticks[a] = 0;
        agents.cleared[a] = false;
        Some(std::mem::replace(&mut agents.state[a], AgentState::Walking))
    }

    /// Writes the lanes from one door to another into `path`: the shortest walk, or with
    /// `ride` the calmest ride, looking no farther than that many felt metres. Answers where on
    /// the first lane it starts and on the last it ends, or `None` without a way.
    /// On failure, keep the driving route that a walk to a parked car would replace.
    pub(super) fn find_way(
        &mut self,
        (from, from_road, from_at): Door,
        (to, to_road, to_at): Door,
        ride: Option<f32>,
        path: &mut Vec<LaneId>,
    ) -> Option<(f32, f32)> {
        if from_road == to_road {
            path.clear();
            let lane = from_road * 2 + u32::from(to_at < from_at);
            path.push(lane);
            return Some((self.along(lane, from_at), self.along(lane, to_at)));
        }
        let mut route = std::mem::take(&mut self.detour);
        let net = &self.roads;
        let found = match ride {
            Some(limit) => (self.pathfinder).find_ride(net, from, to, limit, &mut route),
            None => self.pathfinder.find_walk(net, from, to, &mut route),
        };
        self.totals.path_nodes_expanded += u64::from(self.pathfinder.last_expanded);
        if !found {
            self.detour = route;
            return None;
        }
        // Walk to the origin road's end at `from`, unless the route turns straight back
        // along the origin road; then start on that lane. Likewise at the far end.
        let mut first = route.len().min(1);
        let lane = if first == 1 && route[0] / 2 == from_road {
            route[0]
        } else {
            first = 0;
            from_road * 2 + u32::from(self.roads.lane_to[from_road as usize * 2] != from)
        };
        path.clear();
        path.push(lane);
        let start = self.along(lane, from_at);
        let mut last = route.len();
        let lane = if last > first && route[last - 1] / 2 == to_road {
            last -= 1;
            route[last]
        } else {
            to_road * 2 + u32::from(self.roads.lane_from[to_road as usize * 2] != to)
        };
        path.extend_from_slice(&route[first..last]);
        path.push(lane);
        self.detour = route;
        Some((start, self.along(lane, to_at)))
    }

    /// Moves every walker one tick along its sidewalks and ends finished walks.
    pub(super) fn advance_walkers(&mut self) {
        self.junctions.clear_arms();
        for k in 0..self.walking.len() {
            let agent = self.walking[k];
            if !self.step_walker(agent) {
                if !self.strolls.contains_key(&agent) {
                    self.take_crossing(agent);
                }
            } else {
                self.forget_walk(agent);
                let Some(c) = self.agents.citizen[agent as usize] else {
                    self.outsider_arrived(agent);
                    continue;
                };
                if self.reached_stop(c)
                    || self.reached_station(c)
                    || self.reached_parked_car(agent, c)
                {
                    continue;
                }
                self.totals.walks_completed += u64::from(!self.citizens.bike_out[c as usize]);
                self.citizen_arrived(c);
            }
        }
        let state = &self.agents.state;
        self.walking
            .retain(|&agent| state[agent as usize] == AgentState::Walking);
    }

    /// The crossing `agent` is out on, or on the corner half way of.
    fn crossing_of(&self, agent: AgentId) -> Option<Leg> {
        let a = agent as usize;
        let (lane, pos) = (self.agents.lane[a], self.agents.pos[a]);
        let idx = self.agents.path_idx[a] as usize;
        let path = &self.agents.path[a];
        if let Some(&to) = path.get(idx + 1)
            && pos > self.junctions.kerb(&self.roads, lane)
        {
            let end = self.agents.way[a].end;
            let second = pos >= end.min(self.roads.lane_len[lane as usize]);
            return Some(self.leg(agent, lane, to, second));
        }
        let last = *path.get(idx.checked_sub(1)?)?;
        // An edit may have taken the road it came from.
        (pos < self.junctions.clear_of(&self.roads, lane)
            && self.roads.is_road_active(last / 2)
            && self.roads.lane_to[last as usize] == self.roads.lane_from[lane as usize])
            .then(|| {
                let joint = self.roads.is_joint(self.roads.lane_from[lane as usize]);
                let left = self.junctions.turn(last, lane) == Turn::Left;
                let second = left && last ^ 1 != lane && !joint;
                self.leg(agent, last, lane, second)
            })
    }

    /// The part of a crossing `agent` is on or about to start.
    fn leg(&self, agent: AgentId, from: LaneId, to: LaneId, second: bool) -> Leg {
        let rides =
            self.agents.citizen[agent as usize].is_some_and(|c| self.citizens.bike_out[c as usize]);
        if rides {
            return self.junctions.ride(&self.roads, from, to, second);
        }
        Leg {
            from,
            to,
            second,
            path: None,
        }
    }

    /// Keeps cars off the road `agent` is crossing.
    fn take_crossing(&mut self, agent: AgentId) {
        if self.agents.speed[agent as usize] > 0.0
            && let Some(leg) = self.crossing_of(agent)
        {
            self.junctions.take_arms(&self.roads, leg);
        }
    }

    /// Whether `agent` is out on a road, not at a corner.
    #[cfg(test)]
    pub(super) fn on_the_road(&self, agent: AgentId) -> bool {
        if self.strolls.contains_key(&agent) {
            return self.strolls_on_road(agent);
        }
        self.crossing_of(agent)
            .is_some_and(|leg| self.junctions.crosses(&self.roads, leg))
    }

    /// Tells the junction if `agent` is out on one of its crossings.
    fn mark_crossing(&mut self, agent: AgentId) {
        let Some(leg) = self.crossing_of(agent) else {
            return;
        };
        let a = agent as usize;
        let corner = leg.second && leg.from == self.agents.lane[a];
        let lights = self.junctions.crossings(&self.roads, leg.from, leg.to);
        if !corner && lights.first.is_some() {
            self.junctions
                .walker_on(self.roads.lane_to[leg.from as usize]);
        }
    }

    /// Works out who is on the crossings, before the lights decide. From where people are now,
    /// so a loaded city and one just edited agree.
    pub(super) fn mark_crossings(&mut self) {
        self.junctions.clear_walkers();
        for k in 0..self.walking.len() {
            if !self.strolls.contains_key(&self.walking[k]) {
                self.mark_crossing(self.walking[k]);
            }
        }
        self.mark_strolls();
    }

    /// One tick of walking; true when `agent` reaches the end of its walk. A walker reaching
    /// a red signal waits at the stop line and calls for a green.
    fn step_walker(&mut self, agent: AgentId) -> bool {
        let a = agent as usize;
        let c = self.agents.citizen[a];
        let rides = c.is_some_and(|c| self.citizens.bike_out[c as usize]);
        // Riders draw up behind each other at a red light.
        let back = if rides {
            (agent % 6) as f32 * BIKE_GAP
        } else {
            0.0
        };
        let speed = self.speed_on_foot(c, self.agents.lane[a]) * self.crowd_pace(agent);
        if self.held_by_train(agent, speed * self.cfg.dt) {
            self.agents.speed[a] = 0.0;
            return false;
        }
        if self.strolls.contains_key(&agent) {
            return self.step_stroll(agent, speed);
        }
        if self.midblock(agent, speed, rides) {
            return false;
        }
        let mut before = self.agents.pos[a];
        let mut pos = before + speed * self.cfg.dt;
        let mut moving = true;
        loop {
            let lane = self.agents.lane[a];
            let next = self.agents.path_idx[a] as usize + 1;
            if next == self.agents.path[a].len() {
                if pos >= self.agents.walk_end[a] {
                    return true;
                }
                break;
            }
            let line = self.junctions.kerb(&self.roads, lane);
            // Not back on the crossing they came over, which would hold its light.
            let clear = self.junctions.clear_of(&self.roads, lane);
            let mut stop = (line - back).max(clear).min(line);
            if before > stop {
                stop = line; // Past their place in the queue already.
            }
            let node = self.roads.lane_to[lane as usize];
            let onto = self.agents.path[a][next];
            let way = self.agents.way[a];
            let end = way.end.min(self.roads.lane_len[lane as usize]);
            if pos > stop
                && before <= line
                && self.any_walled()
                && !rides
                && self.starts_stroll(agent)
            {
                self.agents.pos[a] = line;
                return false;
            }
            if pos > stop {
                let lights = self.junctions.crossings(&self.roads, lane, onto);
                // At the kerb, then on the corner half way round a left turn.
                let places = [(stop, lights.first, false), (end, lights.second, true)];
                let mut held = None;
                for (at, group, second) in places {
                    if before > at || pos < at {
                        continue;
                    }
                    if !self.junctions.walk_allowed(node, group) {
                        self.junctions.call_walk(node, group);
                        self.agents.stuck_ticks[a] = 0;
                        held = Some(at);
                        break;
                    }
                    let leg = self.leg(agent, lane, onto, second);
                    let waited = self.agents.stuck_ticks[a];
                    let answer = self.junctions.step_off(
                        &self.roads,
                        &self.traffic,
                        &self.agents,
                        leg,
                        waited,
                        self.totals.tick,
                        self.cfg.dt,
                    );
                    if answer == StepOff::Go {
                        self.agents.stuck_ticks[a] = 0;
                        continue;
                    }
                    if answer == StepOff::Next {
                        self.junctions.take_arms(&self.roads, leg);
                    }
                    // Missing this green, they call for the next.
                    self.junctions.call_walk(node, group);
                    self.agents.stuck_ticks[a] = waited.saturating_add(1);
                    held = Some(at);
                    break;
                }
                if let Some(at) = held {
                    pos = at;
                    moving = false;
                    break;
                }
            }
            if pos < end {
                break;
            }
            pos += way.entry - end;
            before = way.entry;
            self.agents.path_idx[a] = next as u32;
            self.agents.lane[a] = self.agents.path[a][next];
            self.note_passing(agent, false);
            self.settle_turn(agent);
        }
        self.agents.pos[a] = pos;
        self.agents.speed[a] = if moving { speed } else { 0.0 };
        false
    }
}
