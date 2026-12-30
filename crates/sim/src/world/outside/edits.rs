//! Edits to the roads under cars on the road from outside (ADR 0104). Every street built onto it splits
//! it, and cars in open country may not vanish for that, so they stay where they are.

use super::{Errand, World};
use crate::agents::{AgentId, AgentState};
use crate::geometry::{Point, dist};
use crate::road::{LaneId, RoadClass};
use crate::traffic::{SPACING, Track};

/// Where a car was before an edit, which way it faced and on which track.
#[derive(Clone, Copy)]
pub(super) struct Stood {
    agent: AgentId,
    at: Point,
    ahead: Point,
    track: u8,
    /// Its road changed: it is off the road until the edit is done.
    lifted: bool,
}

/// A car this near to where it was is still on the road it was on, metres.
const SAME: f32 = 8.0;

impl World {
    /// Notes where the cars on the road from outside are, before a command.
    pub(in crate::world) fn note_outsiders(&mut self) {
        let mut stood = std::mem::take(&mut self.outside.stood);
        stood.clear();
        for c in &self.outside.cars {
            let a = c.agent as usize;
            let (lane, pos) = (self.agents.lane[a], self.agents.pos[a]);
            if self.agents.state[a] != AgentState::Driving
                || self.roads.lane_class(lane) != RoadClass::Outside
            {
                continue;
            }
            let point = |d: f32| self.roads.lane_point(lane, d, 0.0);
            let (p, q) = (point(pos - 1.0), point(pos + 1.0));
            stood.push(Stood {
                agent: c.agent,
                at: point(pos),
                ahead: (q.0 - p.0, q.1 - p.1),
                track: self.agents.on_track[a],
                lifted: false,
            });
        }
        self.outside.stood = stood;
    }

    /// Takes a car whose way an edit changed off its lane until `put_back_outsiders`. False for one
    /// that was not on the road from outside.
    pub(in crate::world) fn lift_outsider(&mut self, agent: AgentId) -> bool {
        let stood = &mut self.outside.stood;
        let Some(k) = stood.iter().position(|s| s.agent == agent && !s.lifted) else {
            return false;
        };
        stood[k].lifted = true;
        let a = agent as usize;
        self.traffic.remove(agent, &self.agents);
        self.agents.state[a] = AgentState::AwaitingPath;
        self.agents.cleared[a] = false;
        self.agents.path[a].clear();
        self.agents.path_idx[a] = 0;
        true
    }

    /// Puts them back where they were, once the roads are done.
    pub(in crate::world) fn put_back_outsiders(&mut self) {
        let mut stood = std::mem::take(&mut self.outside.stood);
        stood.retain(|s| s.lifted);
        if !stood.is_empty() {
            self.refresh_resident_connectivity();
            self.measure_queues();
        }
        for s in stood.drain(..) {
            let Some(car) = self.outside.find(s.agent) else {
                continue;
            };
            if self.outside.cars[car].errand == Errand::None {
                continue;
            }
            let onto = self.lane_under(&s);
            if !onto.is_some_and(|(lane, pos)| self.put_back(car, lane, pos, s.track)) {
                self.outsider_lost(s.agent);
            }
        }
        self.outside.stood = stood;
    }

    /// The lane of the road from outside that a car stood on, and how far along.
    fn lane_under(&self, s: &Stood) -> Option<(LaneId, f32)> {
        let mut best = (SAME, None);
        for road in self.roads.active_roads() {
            if self.roads.road_class(road) != RoadClass::Outside {
                continue;
            }
            let lane = 2 * road;
            let pos = self.roads.road_offset(road, s.at);
            let far = dist(self.roads.lane_point(lane, pos, 0.0), s.at);
            if far < best.0 {
                let (p, q) = (
                    self.roads.lane_point(lane, pos - 1.0, 0.0),
                    self.roads.lane_point(lane, pos + 1.0, 0.0),
                );
                let same = (q.0 - p.0) * s.ahead.0 + (q.1 - p.1) * s.ahead.1 > 0.0;
                let len = self.roads.lane_len[lane as usize];
                best = (
                    far,
                    Some(if same {
                        (lane, pos)
                    } else {
                        (lane + 1, len - pos)
                    }),
                );
            }
        }
        best.1
    }

    fn put_back(&mut self, car: usize, lane: LaneId, pos: f32, track: u8) -> bool {
        let agent = self.outside.cars[car].agent;
        let a = agent as usize;
        let track = Track::within(&self.roads, lane, track);
        // Behind the car in front, if that had to give way.
        let queue = self.traffic.queue(track);
        let k = queue.partition_point(|&b| {
            self.agents.cleared[b as usize] || self.agents.pos[b as usize] >= pos
        });
        let pos = match k.checked_sub(1).map(|f| queue[f]) {
            Some(front) => pos.min(self.agents.pos[front as usize] - SPACING),
            None => pos,
        };
        if pos < 0.0 {
            return false;
        }
        let from = self.roads.lane_to[lane as usize];
        let mut route = Vec::new();
        let there = match self.outside.cars[car].errand {
            Errand::MovingIn(home) => self.way_in_from_outside(self.homes.building[home as usize]),
            Errand::MovingOut => Some(self.agents.dest[a]),
            _ => None,
        };
        let known = there.is_some_and(|to| {
            (from == to
                || (self.pathfinder).find(
                    &self.roads,
                    &self.lane_delay,
                    None,
                    from,
                    to,
                    &mut route,
                ))
                && route.first() != Some(&(lane ^ 1))
        });
        if !known {
            // They drive on, past a town they cannot get into.
            route = self.onward(lane);
        }
        let mut path = vec![lane];
        path.append(&mut route);
        let to = self.roads.lane_to[path[path.len() - 1] as usize];
        if !known {
            let out = (0..self.outside.gates.len()).any(|g| self.gate(g) == Some(to));
            let errand = match self.outside.gates.len() {
                2 => Errand::PassingThrough,
                _ if out => Errand::MovingOut,
                _ => Errand::Looking,
            };
            if let Errand::MovingIn(home) = self.outside.cars[car].errand {
                self.ask_again(home);
            }
            self.outside.set(car, errand);
        }
        self.agents.path[a] = path;
        self.agents.path_idx[a] = 0;
        self.agents.dest[a] = to;
        self.set_door(agent, f32::INFINITY);
        self.agents.put_on(track, pos, agent);
        self.traffic.queue_mut(track).insert(k, agent);
        self.settle_entered(agent);
        true
    }

    /// The rest of the road from outside after `lane`.
    fn onward(&self, lane: LaneId) -> Vec<LaneId> {
        let mut way = vec![lane];
        while let Some(&last) = way.last()
            && let Some(next) = (self
                .roads
                .out_lanes(self.roads.lane_to[last as usize])
                .iter())
            .copied()
            .find(|&l| self.roads.lane_class(l) == RoadClass::Outside && l != last ^ 1)
        {
            way.push(next);
        }
        way.remove(0);
        way
    }
}
