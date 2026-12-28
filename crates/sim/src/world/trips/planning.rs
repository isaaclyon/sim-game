//! Resolve queued journeys from current roads, including hand-offs between walking and driving.

use super::{RETRY_AFTER_S, World};
use crate::agents::{AgentId, AgentState};
use crate::citizen::{CitizenId, traits};
use crate::path::queue_delay;
use crate::world::doors::SideDoor;

/// Start and end doors are absent when routing from/to a junction. A driver who has
/// already collected the car neither chooses a mode again nor walks to it a second time.
#[derive(Default)]
struct Drive {
    doors: [Option<SideDoor>; 2],
    collected: bool,
}

impl World {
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

    pub(in crate::world) fn plan_paths(&mut self) {
        for _ in 0..self.cfg.path_budget {
            let Some(agent) = self.path_queue.pop_front() else {
                break;
            };
            match self.agents.citizen[agent as usize] {
                None => self.plan_drive(agent, Drive::default()),
                Some(c) => {
                    // A road edit during pickup can make the rest of a break walkable.
                    let collected = self.parking.finish_pickup(c);
                    if self.takes_car(c) {
                        self.plan_citizen_drive(agent, c, collected);
                    } else {
                        self.set_out_on_foot(agent, c);
                    }
                }
            }
        }
    }

    fn plan_citizen_drive(&mut self, agent: AgentId, c: CitizenId, collected: bool) {
        // The path budget may defer a request across edits. Resolve current access,
        // rather than routing from stale junctions retained in the vehicle slot.
        let i = c as usize;
        let origin = self.citizens.location[i];
        let dest = self.citizens.destination[i];
        let from = if collected {
            self.parked_node(c)
        } else {
            self.building_node(origin)
        };
        let to = dest.and_then(|b| self.building_node(b));
        let (Some(from), Some(to)) = (from, to) else {
            self.retry_citizen_trip(c);
            return;
        };
        let doors =
            [(!collected).then_some(origin), dest].map(|b| b.and_then(|b| self.side_door(b)));
        if from == to && doors == [None; 2] {
            self.citizen_arrived(c);
            return;
        }
        self.agents.node[agent as usize] = from;
        self.agents.dest[agent as usize] = to;
        self.plan_drive(agent, Drive { doors, collected });
    }

    fn plan_drive(&mut self, agent: AgentId, Drive { doors, collected }: Drive) {
        let a = agent as usize;
        let mut path = std::mem::take(&mut self.agents.path[a]);
        let (from, to) = (self.agents.node[a], self.agents.dest[a]);
        // A citizen's route taste follows their identity; non-citizen vehicles use their slot.
        let driver = traits::driver_seed(self.cfg.seed, self.agents.citizen[a], agent);
        let halt = self.find_drive(driver, (from, to), doors, &mut path);
        let found = halt.is_some();
        if !found
            && from == to
            && let Some(c) = self.agents.citizen[a]
        {
            // Next door at the same junction, with no way round from this side of the road.
            self.agents.path_idx[a] = 0;
            self.agents.path[a] = path;
            self.citizen_arrived(c);
            return;
        }
        // How long the drive takes is known now: they may go another way after all.
        let route = found.then_some(&path[..]);
        let start =
            (doors[0].filter(|&(lane, _)| path.first() == Some(&lane))).map_or(0.0, |d| d.1);
        let ends = (start, halt.unwrap_or(f32::INFINITY));
        if !collected
            && let Some(c) = self.agents.citizen[a]
            && self.leaves_car(c, route, ends)
        {
            self.agents.path[a] = path;
            self.set_out_on_foot(agent, c);
            return;
        }
        self.agents.path[a] = path;
        if found {
            if let Some(c) = self.agents.citizen[a] {
                if !collected && self.maybe_walk_to_car(agent, c) {
                    return;
                }
                self.unpark_car(c);
            }
            self.totals.paths_found += 1;
            if let Some(&last) = self.agents.path[a].last() {
                self.agents.dest[a] = self.roads.lane_to[last as usize];
            }
            self.set_door(agent, ends.1);
            self.agents.path_idx[a] = 0;
            self.agents.speed[a] = 0.0;
            self.agents.state[a] = AgentState::Entering;
            self.entering.push(agent);
        } else {
            self.totals.paths_failed += 1;
            // The search emptied the route; progress through the old one no longer applies.
            self.agents.path_idx[a] = 0;
            // A street turned one-way behind them: they leave the car and walk next time.
            if let Some(c) = self.agents.citizen[a] {
                // The route out may have disappeared during pickup. Retry from the
                // building rather than walking back to the same stranded car forever.
                if collected {
                    self.unpark_car(c);
                }
                if self.only_on_foot(from, to) {
                    self.citizens.car_out[c as usize] = false;
                }
            }
            self.park(agent, RETRY_AFTER_S);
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
}
