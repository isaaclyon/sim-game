//! How agents get from lane to lane (ADR 0065): settling each one's turn. `pose.rs` says where
//! that puts it on screen.

use super::World;
use crate::agents::{AgentId, AgentState};
use crate::junction::{Along, Control, Curve, Turn, Way};
use crate::road::{LaneId, MAX_TRACKS};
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
        let open = self.open_end(lane);
        let Some(&next) = self.agents.path[a].get(self.agents.path_idx[a] as usize + 1) else {
            // Cars that stop here do so before the bend, not straight on over the riders' lane.
            if self.agents.cleared[a] || open && self.roads.side(lane).bike_inside {
                self.agents.way[a].end = self.junctions.bend_from(&self.roads, lane);
            }
            return;
        };
        let (from, to) = if self.agents.state[a] == AgentState::Walking {
            (self.beside(agent, lane), self.beside(agent, next))
        } else {
            if !open && !self.agents.cleared[a] {
                return;
            }
            // The road may have lost the track since it was chosen.
            let to = Track::within(&self.roads, next, self.agents.next_track[a]);
            self.agents.next_track[a] = to.index;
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
        self.agents.next_track[a] = 0;
        self.agents.look_ahead(agent);
        if self.open_end(self.agents.lane[a]) {
            let next = self.junctions.next_track(
                &self.roads,
                &self.traffic,
                &self.agents,
                agent,
                self.cfg.dt,
            );
            self.agents.next_track[a] = next.map_or(0, |t| t.index);
        }
        self.watch_for_door(agent);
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
    /// only for its first few metres, so it is not saved. Left turns leave from the innermost,
    /// which drawing works out, as the road may yet be given more tracks.
    pub(super) fn guess_came_track(&mut self) {
        for a in 0..self.agents.len() {
            let (path, idx) = (&self.agents.path[a], self.agents.path_idx[a] as usize);
            if self.agents.state[a] == AgentState::Driving && (1..path.len()).contains(&idx) {
                self.agents.came_track[a] = match self.junctions.turn(path[idx - 1], path[idx]) {
                    Turn::Left => MAX_TRACKS as u8 - 1,
                    Turn::Right => 0,
                    Turn::Straight => self.agents.on_track[a],
                };
            }
        }
    }

    /// Where on `lane` someone on foot or on a bike goes.
    pub(super) fn beside(&self, agent: AgentId, lane: LaneId) -> Along {
        let rides =
            self.agents.citizen[agent as usize].is_some_and(|c| self.citizens.bike_out[c as usize]);
        if rides {
            Along::riding(&self.roads, lane)
        } else {
            Along::walking(&self.roads, lane, agent)
        }
    }
}
