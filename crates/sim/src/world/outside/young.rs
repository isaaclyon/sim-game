//! The first families of a new town (ADR 0104). The edge of the map is minutes away, long for a player
//! who waits for anybody at all, and nobody may appear on the open road. So the road has cars on
//! it from the start, and one on its way past becomes the first family for a home.

use super::{Errand, World};
use crate::agents::{AgentId, AgentState};
use crate::citizen::HomeId;
use crate::geometry::dist;
use crate::road::{LaneId, NodeId};
use crate::traffic::Track;

/// A town is young until it has this many residents.
const YOUNG: u32 = 150;
/// Metres between the cars on each side of the road as a town starts.
const APART: (f32, f32) = (130.0, 420.0);
/// A car changes its mind no nearer than this to where its new way begins, and only for a home no
/// farther off by road, metres.
const NOTICE: f32 = 140.0;
const REACH: f32 = 3500.0;
/// So many cars are asked for one home.
const ASKED: usize = 8;

impl World {
    pub(in crate::world) fn is_young(&self) -> bool {
        self.residents.population < YOUNG
    }

    /// Whether everybody comes by the road from outside, to a town still waiting for its first.
    pub(in crate::world) fn first_families_drive(&self) -> bool {
        self.has_outside_road() && self.is_young()
    }

    /// Puts cars along the road before anybody has seen it.
    pub(super) fn fill_outside_road(&mut self) {
        for k in 0..self.outside.gates.len() {
            let Some((errand, way)) = self.way_from_gate(k) else {
                continue;
            };
            self.fill_way(errand, &way);
        }
    }

    fn fill_way(&mut self, errand: Errand, way: &[LaneId]) {
        let to = self.roads.lane_to[way[way.len() - 1] as usize];
        let len = |w: &World, l: LaneId| w.roads.lane_len[l as usize];
        let whole: f32 = way.iter().map(|&l| len(self, l)).sum();
        // The cars in front first, as they queue; `left` is how far a car still has to go.
        let mut left = 0.0;
        loop {
            left += APART.0 + (APART.1 - APART.0) * self.outside.below(1000) as f32 / 1000.0;
            if left >= whole {
                return;
            }
            let (mut idx, mut pos) = (0, whole - left);
            while idx + 1 < way.len() && pos >= len(self, way[idx]) {
                pos -= len(self, way[idx]);
                idx += 1;
            }
            let lane = way[idx];
            // Clear of bends, where a car may be on its way onto the next piece.
            if pos < 12.0 || pos > len(self, lane) - 40.0 {
                continue;
            }
            let agent = self.car_for(errand, self.roads.lane_from[lane as usize]);
            let a = agent as usize;
            self.agents.dest[a] = to;
            self.agents.path[a] = way.to_vec();
            self.agents.path_idx[a] = idx as u32;
            self.agents.speed[a] = 0.9 * self.roads.lane_speed[lane as usize];
            self.set_door(agent, f32::INFINITY);
            let track = Track::new(lane, self.outside.below(2) as u8);
            self.traffic.enter(track, pos, agent, &mut self.agents);
            self.settle_entered(agent);
        }
    }

    /// Has a car that comes by anyway bring a family to `home`, which it can stop for at `to`.
    pub(super) fn turn_in(&mut self, home: HomeId, to: NodeId) -> bool {
        let at = |n: NodeId| (self.roads.node_x[n as usize], self.roads.node_y[n as usize]);
        let mut near: Vec<(f32, usize)> = (self.outside.cars.iter().enumerate())
            .filter(|(_, c)| {
                matches!(c.errand, Errand::PassingThrough | Errand::Looking)
                    && self.agents.state[c.agent as usize] == AgentState::Driving
            })
            .map(|(k, c)| {
                let ahead = self.roads.lane_to[self.agents.lane[c.agent as usize] as usize];
                (dist(at(ahead), at(to)), k)
            })
            .filter(|(far, _)| *far < REACH)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        near.truncate(ASKED);
        self.measure_queues();
        for (_, car) in near {
            if self.redirect(self.outside.cars[car].agent, to, REACH) {
                self.outside.set(car, Errand::MovingIn(home));
                return true;
            }
        }
        false
    }

    /// Gives a car that is driving a new way to `to`, from the end of the lane it is on. False, and
    /// nothing changed, if it is too near there to change, would have to turn round or `most` metres are not enough.
    pub(super) fn redirect(&mut self, agent: AgentId, to: NodeId, most: f32) -> bool {
        let a = agent as usize;
        let (lane, idx) = (self.agents.lane[a], self.agents.path_idx[a] as usize);
        let left = self.roads.lane_len[lane as usize] - self.agents.pos[a];
        if self.agents.cleared[a] || left < NOTICE {
            return false;
        }
        let from = self.roads.lane_to[lane as usize];
        let mut route = Vec::new();
        if from != to
            && !(self.pathfinder).find(&self.roads, &self.lane_delay, None, from, to, &mut route)
        {
            return false;
        }
        let far: f32 = route.iter().map(|&l| self.roads.lane_len[l as usize]).sum();
        if route.first() == Some(&(lane ^ 1)) || far > most {
            return false;
        }
        if self.agents.path[a][idx + 1..] == route[..] {
            return true;
        }
        self.agents.path[a].truncate(idx + 1);
        self.agents.path[a].append(&mut route);
        self.agents.dest[a] = to;
        self.settle_entered(agent);
        true
    }
}
