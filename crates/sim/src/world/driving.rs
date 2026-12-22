//! How agents get from lane to lane (ADR 0065): settling each one's turn, and where that puts
//! it on screen.

use super::World;
use crate::agents::{AgentId, AgentState};
use crate::junction::{Along, Control, Curve, Turn, Way};
use crate::road::LaneId;
use crate::traffic::Track;

impl World {
    /// Whether nothing controls the end of `lane`: at most two roads meet there.
    fn open_end(&self, lane: u32) -> bool {
        self.junctions.control_at(self.roads.lane_to[lane as usize]) == Control::None
    }

    /// Works out how `agent` leaves the lane it is on: at once where two roads simply meet,
    /// or once it is cleared at a junction. Call after either changes, or it changes lane.
    pub(super) fn settle_turn(&mut self, agent: AgentId) {
        let a = agent as usize;
        let lane = self.agents.lane[a];
        self.agents.way[a] = Way::default();
        self.agents.look_ahead(agent);
        let Some(&next) = self.agents.path[a].get(self.agents.path_idx[a] as usize + 1) else {
            return;
        };
        let open = self.open_end(lane);
        let (from, to) = if self.agents.state[a] == AgentState::Walking {
            (self.beside(agent, lane), self.beside(agent, next))
        } else {
            if !open && !self.agents.cleared[a] {
                return;
            }
            // The road may have lost its inner track since it was chosen.
            self.agents.next_inner[a] &= self.roads.has_inner(next);
            let to = Track {
                lane: next,
                inner: self.agents.next_inner[a],
            };
            (
                Along::driving(&self.roads, self.agents.track(agent)),
                Along::driving(&self.roads, to),
            )
        };
        let mut way = match Curve::between(&self.roads, from, to) {
            Some(curve) => curve.way(open),
            None => Way {
                from: self.roads.lane_len[lane as usize],
                open,
                ..Way::default()
            },
        };
        if self.agents.state[a] == AgentState::Driving {
            let stop = self.junctions.stop[next as usize];
            way.speed = way
                .speed
                .min(self.roads.entry_speed(next, stop - way.entry));
        }
        self.agents.way[a] = way;
    }

    /// Settles the turn of a car that has just driven onto a lane. Where two roads simply meet
    /// it also picks its next track now, so it can steer for it.
    pub(super) fn settle_entered(&mut self, agent: AgentId) {
        let a = agent as usize;
        self.agents.next_inner[a] = false;
        self.agents.look_ahead(agent);
        if self.open_end(self.agents.lane[a]) {
            let next = self.junctions.next_track(
                &self.roads,
                &self.traffic,
                &self.agents,
                agent,
                self.cfg.dt,
            );
            self.agents.next_inner[a] = next.is_some_and(|t| t.inner);
        }
        self.settle_turn(agent);
    }

    /// Settles every turn again, after a load or a change to the roads.
    pub(super) fn settle_turns(&mut self) {
        for agent in 0..self.agents.len() as AgentId {
            if matches!(
                self.agents.state[agent as usize],
                AgentState::Driving | AgentState::Walking
            ) {
                self.settle_turn(agent);
            }
        }
    }

    /// Guesses which track each car left its last lane from, after a load: only drawing asks, and
    /// only for its first few metres, so it is not saved. Left turns leave from the inner one.
    pub(super) fn guess_came_inner(&mut self) {
        for a in 0..self.agents.len() {
            let (path, idx) = (&self.agents.path[a], self.agents.path_idx[a] as usize);
            if self.agents.state[a] == AgentState::Driving && (1..path.len()).contains(&idx) {
                self.agents.came_inner[a] = match self.junctions.turn(path[idx - 1], path[idx]) {
                    Turn::Left => true,
                    Turn::Right => false,
                    Turn::Straight => self.agents.inner[a],
                };
            }
        }
    }

    /// Where on `lane` someone on foot or on a bike goes.
    fn beside(&self, agent: AgentId, lane: LaneId) -> Along {
        let rides =
            self.agents.citizen[agent as usize].is_some_and(|c| self.citizens.bike_out[c as usize]);
        if rides {
            Along::riding(&self.roads, lane)
        } else {
            Along::walking(&self.roads, lane, agent)
        }
    }

    /// `[x, y, heading]` of an agent driving or walking.
    pub(super) fn pose(&self, agent: AgentId) -> [f32; 3] {
        let a = agent as usize;
        let agents = &self.agents;
        let (lane, pos) = (agents.lane[a], agents.pos[a]);
        let idx = agents.path_idx[a] as usize;
        let walking = agents.state[a] == AgentState::Walking;
        let along = |lane, inner| {
            if walking {
                self.beside(agent, lane)
            } else {
                Along::driving(&self.roads, Track { lane, inner })
            }
        };
        let here = along(lane, agents.inner[a]);
        let turn = &agents.way[a];
        if pos > turn.from {
            let next = along(agents.path[a][idx + 1], agents.next_inner[a]);
            let curve = Curve::between(&self.roads, here, next);
            if let Some(pose) = curve.and_then(|c| c.pose(pos, false)) {
                return pose;
            }
        } else if idx > 0 && pos < crate::junction::JUNCTION_RADIUS {
            let last = agents.path[a][idx - 1];
            // An edit may have taken the road it came from.
            let l = last as usize;
            if self.roads.is_road_active(last / 2)
                && self.roads.lane_to[l] == self.roads.lane_from[lane as usize]
            {
                let inner = agents.came_inner[a] && self.roads.has_inner(last);
                let curve = Curve::between(&self.roads, along(last, inner), here);
                if let Some(pose) = curve.and_then(|c| c.pose(pos, true)) {
                    return pose;
                }
            }
        }
        let (x, y) = self.roads.lane_point(lane, pos, here.side);
        [x, y, self.roads.lane_heading(lane, pos)]
    }
}
