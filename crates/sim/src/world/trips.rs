//! Agent trips: spawning, parking, routing, lane entry, junction exits and detours.

use std::cmp::Reverse;

use super::World;
use crate::agents::{AgentId, AgentState};
use crate::citizen::CitizenId;
use crate::junction::{TRACK_PATIENCE_S, Verdict};
use crate::path::{Blocked, queue_delay};
use crate::road::{LaneId, RoadId};
use crate::traffic::{SPACING, Track, Traffic};

/// A car held this long by a full exit looks for another way, then retries this often, seconds.
const DETOUR_AFTER_S: f32 = 10.0;
const DETOUR_EVERY_S: f32 = 5.0;
/// A detour search gives up after expanding this many nodes.
const DETOUR_MAX_NODES: u32 = 256;
/// Wait before retrying after a failed path or a stuck despawn, seconds.
pub(super) const RETRY_AFTER_S: f32 = 10.0;
/// Separates the route-taste hash from other hashes of the world seed.
const ROUTE_TASTE_SALT: u64 = 0x726f_7574;

impl World {
    pub(super) fn spawn_agents(&mut self, count: u32) -> bool {
        self.sync_roads();
        let starts: Vec<_> = (0..self.roads.node_count() as u32)
            .filter(|&n| !self.roads.out_lanes(n).is_empty())
            .collect();
        if starts.len() < 2 {
            return false;
        }
        for _ in 0..count {
            let node = starts[self.rng.below(starts.len() as u32) as usize];
            let agent = self.agents.push(node);
            // Stagger first departures so traffic ramps up instead of arriving in one wave.
            let delay = self.rng.range(0.0, self.cfg.dwell_max_s);
            self.park(agent, delay);
        }
        true
    }

    /// Removes cars and walkers whose remaining route uses a lane of `roads`, just split or
    /// deleted. They wait and start a new trip, like a stuck despawn. Junction reservations
    /// are left to expire; both splits and tombstones keep the headings those reservations use.
    pub(super) fn remove_cars_using(&mut self, roads: &[RoadId]) {
        if roads.is_empty() {
            return;
        }
        let uses = |lanes: &[LaneId]| lanes.iter().any(|l| roads.contains(&(l / 2)));
        for agent in 0..self.agents.len() as AgentId {
            let a = agent as usize;
            let state = self.agents.state[a];
            // Only cars with a current route; a parked car's old route is stale.
            if !matches!(
                state,
                AgentState::Driving | AgentState::Entering | AgentState::Walking
            ) || !uses(&self.agents.path[a][self.agents.path_idx[a] as usize..])
            {
                continue;
            }
            if state == AgentState::Driving {
                self.traffic.remove(agent, &self.agents);
                self.agents.node[a] = self.roads.lane_to[self.agents.lane[a] as usize];
                self.agents.cleared[a] = false;
            }
            if state != AgentState::Walking {
                self.totals.despawned_by_edit += 1;
            }
            self.park(agent, RETRY_AFTER_S);
        }
        let state = &self.agents.state;
        self.entering
            .retain(|&agent| state[agent as usize] == AgentState::Entering);
        self.walking
            .retain(|&agent| state[agent as usize] == AgentState::Walking);
    }

    pub(super) fn secs_to_ticks(&self, secs: f32) -> u64 {
        (secs / self.cfg.dt).round().max(1.0) as u64
    }

    pub(super) fn park(&mut self, agent: AgentId, secs: f32) {
        if self.fire.is_truck(agent) {
            self.truck_lost(agent);
            return;
        }
        if self.transit.is_bus(agent) {
            self.bus_lost(agent);
            return;
        }
        if let Some(c) = self.agents.citizen[agent as usize] {
            self.retry_citizen_trip(c);
            return;
        }
        self.agents.state[agent as usize] = AgentState::Parked;
        let wake_at = self.totals.tick + self.secs_to_ticks(secs);
        self.wake.push(Reverse((wake_at, agent)));
    }

    pub(super) fn wake_parked(&mut self) {
        let nodes = self.roads.node_count() as u32;
        while let Some(&Reverse((at, agent))) = self.wake.peek() {
            if at > self.totals.tick {
                break;
            }
            self.wake.pop();
            let a = agent as usize;
            let mut dest = self.rng.below(nodes);
            if dest == self.agents.node[a] {
                dest = (dest + 1) % nodes;
            }
            self.agents.dest[a] = dest;
            self.agents.state[a] = AgentState::AwaitingPath;
            self.path_queue.push_back(agent);
        }
    }

    /// Works out what the cars on each lane cost whoever joins it (ADR 0071), for `plan_paths`
    /// and detours. The search shares it between a main road's tracks. Reads the cars in memory
    /// order: at LA size, going lane by lane costs several times as much.
    pub(in crate::world) fn measure_queues(&mut self) {
        self.lane_delay.clear();
        self.lane_delay.resize(self.roads.lane_count(), 0.0);
        let agents = &self.agents;
        for ((state, &lane), &speed) in agents.state.iter().zip(&agents.lane).zip(&agents.speed) {
            if *state == AgentState::Driving {
                self.lane_delay[lane as usize] += queue_delay(speed);
            }
        }
        // Buses in their own lane are in nobody's way.
        for (a, _) in agents.kerb.iter().enumerate().filter(|&(_, &k)| k) {
            let lane = agents.lane[a];
            if agents.state[a] == AgentState::Driving
                && agents.on_track[a] == 0
                && self.roads.keeps_kerb(lane)
            {
                self.lane_delay[lane as usize] -= queue_delay(agents.speed[a]);
            }
        }
    }

    pub(super) fn plan_paths(&mut self) {
        for _ in 0..self.cfg.path_budget {
            let Some(agent) = self.path_queue.pop_front() else {
                break;
            };
            let a = agent as usize;
            // The path budget may defer a request across road edits. Resolve current access,
            // rather than routing from stale junctions retained in the vehicle slot.
            if let Some(c) = self.agents.citizen[a] {
                let i = c as usize;
                if !self.takes_car(c) {
                    self.set_out_on_foot(agent, c);
                    continue;
                }
                let from = self.building_node(self.citizens.location[i]);
                let to = self.citizens.destination[i].and_then(|b| self.building_node(b));
                let (Some(from), Some(to)) = (from, to) else {
                    self.retry_citizen_trip(c);
                    continue;
                };
                if from == to {
                    self.totals.trips_completed += 1;
                    self.citizen_arrived(c);
                    continue;
                }
                self.agents.node[a] = from;
                self.agents.dest[a] = to;
            }
            let mut path = std::mem::take(&mut self.agents.path[a]);
            let (from, to) = (self.agents.node[a], self.agents.dest[a]);
            // A vehicle slot belongs to one driver for life (ADR 0021), so its taste is stable.
            let driver = crate::rng::mix(self.cfg.seed ^ ROUTE_TASTE_SALT, u64::from(agent));
            let found = self.pathfinder.find(
                &self.roads,
                &self.lane_delay,
                Some(driver),
                from,
                to,
                &mut path,
            ) && !path.is_empty();
            self.totals.path_nodes_expanded += u64::from(self.pathfinder.last_expanded);
            // How long the drive takes is known now: they may go another way after all.
            let route = found.then_some(&path[..]);
            let leaves = (self.agents.citizen[a]).filter(|&c| self.leaves_car(c, route));
            if let Some(c) = leaves {
                self.set_out_on_foot(agent, c);
                continue;
            }
            self.agents.path[a] = path;
            if found {
                self.totals.paths_found += 1;
                self.agents.path_idx[a] = 0;
                self.agents.speed[a] = 0.0;
                self.agents.state[a] = AgentState::Entering;
                self.entering.push(agent);
            } else {
                self.totals.paths_failed += 1;
                // The search emptied the route; progress through the old one no longer applies.
                self.agents.path_idx[a] = 0;
                // A street turned one-way behind them: they leave the car and walk next time.
                if let Some(c) = self.agents.citizen[a]
                    && self.only_on_foot(from, to)
                {
                    self.citizens.car_out[c as usize] = false;
                }
                self.park(agent, RETRY_AFTER_S);
            }
        }
    }

    /// Sends `c`, in slot `agent`, on their way on foot or by bike, perhaps to a stop.
    fn set_out_on_foot(&mut self, agent: AgentId, c: CitizenId) {
        if self.plan_walk(agent, c, None) {
            self.totals.paths_found += 1;
            self.walking.push(agent);
        } else {
            self.totals.paths_failed += 1;
            self.shun_buses(c);
            self.retry_citizen_trip(c);
        }
    }

    pub(super) fn enter_lanes(&mut self) {
        let mut entering = std::mem::take(&mut self.entering);
        entering.retain(|&agent| {
            let path = &self.agents.path[agent as usize];
            let after = path.get(1).copied();
            let want = if after.is_none() && self.agents.halt[agent as usize].is_finite() {
                Track::kerb(path[0]) // A bus, starting before its stop (ADR 0069).
            } else {
                self.junctions.wanted_track(
                    &self.roads,
                    &self.traffic,
                    path[0],
                    after,
                    None,
                    self.agents.kerb[agent as usize],
                )
            };
            // One that needs a track waits for it: a left-turner in the wrong one blocks both.
            // Pulling out takes as much room as driving on needs, or whoever is on the road
            // behind a full queue never gets in.
            let clear = self.junctions.clear_of(&self.roads, want.lane);
            let open = self.traffic.has_room(want, clear, &self.agents);
            if open {
                // Past the people crossing there if it fits, not out of nowhere among them.
                let last = self.traffic.queue(want).back();
                let room = last.map_or(f32::INFINITY, |&b| self.agents.pos[b as usize] - SPACING);
                let entry = self.junctions.start_of(&self.roads, want.lane).min(room);
                self.traffic.enter(want, entry, agent, &mut self.agents);
                self.settle_entered(agent);
            }
            !open
        });
        self.entering = entering;
    }

    pub(super) fn resolve_exits(&mut self, exits: &[Track]) {
        let stuck_limit = self
            .secs_to_ticks(self.cfg.stuck_limit_s)
            .min(u16::MAX as u64) as u16;
        let detour_after = self.secs_to_ticks(DETOUR_AFTER_S) as u16;
        let detour_every = self.secs_to_ticks(DETOUR_EVERY_S).max(1) as u16;
        for &track in exits {
            let lane = track.lane;
            let l = lane as usize;
            let len = self.roads.lane_len[l];
            // The front car reached the lane end: it moves on, arrives, or waits for room.
            let front = self.traffic.queue(track)[0];
            let f = front as usize;
            let way = self.agents.way[f];
            let end = way.end.min(len);
            let going = self.agents.cleared[f] || way.open;
            if self.agents.pos[f] >= end || (going && self.agents.speed[f] == 0.0) {
                if self.agents.next_lanes(front)[0].is_none() {
                    self.arrive(lane, front);
                } else {
                    let past = self.agents.pos[f] - end;
                    let next = self.way_in(front, way.entry).filter(|_| past >= 0.0);
                    if let Some(next) = next {
                        let mut pos = way.entry + past;
                        if let Some(&last) = self.traffic.queue(next).back() {
                            pos = pos.min(self.agents.pos[last as usize] - SPACING);
                        }
                        self.traffic.queue_mut(track).pop_front();
                        self.agents.path_idx[f] += 1;
                        self.agents.came_track[f] = track.index;
                        self.traffic.enter(next, pos, front, &mut self.agents);
                        self.settle_entered(front);
                    } else {
                        if past >= 0.0 {
                            self.agents.pos[f] = end;
                            self.agents.speed[f] = 0.0;
                        }
                        if !self.queue_ahead_moves(front) {
                            self.held.push((front, lane, true));
                        }
                    }
                }
            }

            // The first car not yet cleared may be approaching the stop line, even while cars
            // ahead of it are still crossing, so a moving queue keeps moving.
            let Some(k) = self.traffic.first_waiting(track, &self.agents) else {
                continue;
            };
            let agent = self.traffic.queue(track)[k];
            let a = agent as usize;
            if self.agents.pos[a] >= len
                || self.traffic.at_crosswalk(agent)
                || !Traffic::wants_to_ask(
                    &self.roads,
                    &self.agents,
                    &self.junctions.stop,
                    lane,
                    agent,
                )
            {
                continue; // Handled above, or not there yet.
            }
            let at_line = self.agents.pos[a] >= self.junctions.stop[l];
            let next = self.junctions.next_track(
                &self.roads,
                &self.traffic,
                &self.agents,
                agent,
                self.cfg.dt,
            );
            let Some(next) = next else {
                if self.roads.is_joint(self.roads.lane_to[l]) {
                    // Nothing to wait for: it ends its trip where the bend begins.
                    self.agents.cleared[a] = true;
                    self.settle_turn(agent);
                } else if at_line && k == 0 {
                    self.arrive(lane, agent);
                }
                continue;
            };
            // Fire trucks ignore lights and right of way (ADR 0053).
            let ask = if self.fire.is_truck(agent) {
                crate::junction::Junctions::emergency
            } else {
                crate::junction::Junctions::request
            };
            let verdict = ask(
                &mut self.junctions,
                &self.roads,
                &self.traffic,
                &self.agents,
                agent,
                track,
                next,
                self.totals.tick,
                self.cfg.dt,
            );
            match verdict {
                Verdict::Go => {
                    self.agents.cleared[a] = true;
                    // Its wait is over; only being held on the junction counts from here.
                    self.agents.stuck_ticks[a] = 0;
                    self.agents.next_track[a] = next.index;
                    self.settle_turn(agent);
                }
                Verdict::Wait if at_line => self.held.push((agent, lane, false)),
                Verdict::Wait | Verdict::Red => {}
            }
        }

        // Wait times only grow once every car has decided, so cars compare them as they were
        // at the start of the tick, whatever order their lanes are visited in. Otherwise two
        // cars that each think the other waited longer can wait for each other forever.
        let held = std::mem::take(&mut self.held);
        for &(agent, lane, at_end) in &held {
            let a = agent as usize;
            let next = self.agents.next_lanes(agent)[0].expect("held on its way somewhere");
            self.agents.stuck_ticks[a] += 1;
            let waited = self.agents.stuck_ticks[a];
            if !at_end
                && waited >= detour_after
                && (waited - detour_after).is_multiple_of(detour_every)
                && !self.junctions.lane_clear(
                    &self.roads,
                    &self.traffic,
                    &self.agents,
                    next,
                    self.agents.kerb[a],
                )
            {
                self.try_detour(agent, lane, next);
            }
            if waited >= stuck_limit {
                self.traffic.remove(agent, &self.agents);
                self.agents.node[a] = self.roads.lane_to[lane as usize];
                self.agents.cleared[a] = false;
                self.totals.despawned_stuck += 1;
                self.park(agent, RETRY_AFTER_S);
            }
        }
        self.held = held;
        self.held.clear();
    }

    /// Whether `agent` waits at an open join for a queue that is moving: a slow queue is not a
    /// jam, so its wait does not count toward `stuck_limit_s`.
    fn queue_ahead_moves(&self, agent: AgentId) -> bool {
        let a = agent as usize;
        !self.agents.cleared[a]
            && (self.agents.next_lanes(agent)[0].into_iter())
                .flat_map(|next| Track::open_to(&self.roads, next, self.agents.kerb[a]))
                .any(|t| {
                    let last = self.traffic.queue(t).back();
                    last.is_some_and(|&b| self.agents.speed[b as usize] > 0.0)
                })
    }

    /// The track of its next lane that `agent`, at the end of its lane, can enter now at
    /// `entry`, if any: the one it was cleared into or steers for. Where two roads simply meet
    /// it gives up on a full one and takes another after `TRACK_PATIENCE_S`.
    fn way_in(&mut self, agent: AgentId, entry: f32) -> Option<Track> {
        let a = agent as usize;
        let lane = self.agents.next_lanes(agent)[0]?;
        // The road may have lost that track since.
        let next = Track::within(&self.roads, lane, self.agents.next_track[a]);
        if self.traffic.has_room(next, entry, &self.agents) {
            return Some(next);
        }
        let waited = f32::from(self.agents.stuck_ticks[a]) * self.cfg.dt;
        if !self.agents.cleared[a] && waited >= TRACK_PATIENCE_S {
            let other = Track::open_to(&self.roads, lane, self.agents.kerb[a])
                .find(|&t| t != next && self.traffic.has_room(t, entry, &self.agents));
            if let Some(other) = other {
                self.agents.next_track[a] = other.index;
                self.settle_turn(agent);
            }
        }
        None
    }

    /// Ends the trip of `agent`, the front car on its track of `lane`.
    fn arrive(&mut self, lane: LaneId, agent: AgentId) {
        let a = agent as usize;
        let track = self.agents.track(agent);
        debug_assert_eq!(track.lane, lane);
        debug_assert_eq!(self.traffic.queue(track).front(), Some(&agent));
        self.traffic.queue_mut(track).pop_front();
        self.agents.node[a] = self.agents.dest[a];
        if self.fire.is_truck(agent) {
            self.truck_arrived(agent);
            return;
        }
        self.totals.trips_completed += 1;
        if let Some(c) = self.agents.citizen[a] {
            self.citizen_arrived(c);
            return;
        }
        let dwell = self.rng.range(self.cfg.dwell_min_s, self.cfg.dwell_max_s);
        self.park(agent, dwell);
    }

    /// Reroutes a car at `lane`'s stop line around its blocked `next` lane, keeping its place in
    /// the queue. Rings of full lanes need every car to want the lane ahead; one turning off
    /// breaks the ring. The search is local (around the block, back onto the old route), so it
    /// costs a few dozen nodes instead of a city-wide search. Keeps the old route if nothing
    /// nearby works. A bus comes back to the lane its stop is on, always the last of its route.
    pub(super) fn try_detour(&mut self, agent: AgentId, lane: LaneId, next: LaneId) {
        let a = agent as usize;
        let idx = self.agents.path_idx[a] as usize;
        let route = &self.agents.path[a][idx + 1..];
        let prefix = self.transit.detour_prefix(agent, route);
        debug_assert_eq!(route.first(), Some(&next));
        debug_assert_eq!(
            self.roads.lane_to[lane as usize],
            self.roads.lane_from[next as usize]
        );
        let (roads, traffic, agents, junctions) =
            (&self.roads, &self.traffic, &self.agents, &self.junctions);
        let Some(j) = self.pathfinder.rejoin(
            roads,
            &self.lane_delay,
            &Blocked {
                came: lane,
                route: prefix,
                waited: f32::from(self.agents.stuck_ticks[a]) * self.cfg.dt,
            },
            |first| junctions.lane_clear(roads, traffic, agents, first, agents.kerb[a]),
            DETOUR_MAX_NODES,
            &mut self.detour,
        ) else {
            return;
        };
        self.detour.extend_from_slice(&route[j + 1..]);
        let path = &mut self.agents.path[a];
        path.truncate(idx + 1);
        path.extend_from_slice(&self.detour);
        self.agents.look_ahead(agent);
        self.totals.detours += 1;
    }
}
