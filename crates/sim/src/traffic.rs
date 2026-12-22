//! Lane-queue traffic.
//!
//! Each lane keeps its vehicles ordered front to back, and a vehicle only looks at the one
//! directly ahead. A tick is O(vehicles) with no spatial queries or collision checks, and jams
//! still emerge because a full lane refuses new entries.
//!
//! A `LaneId` is one direction of a road. On a main road that direction has two queues side by
//! side, its tracks (ADR 0064); a car keeps its track until the junction ahead.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

use crate::agents::{AgentId, AgentState, Agents};
use crate::road::{LaneId, RoadNetwork};

/// Front-to-front distance between queued cars, metres. Car length plus a safety gap.
pub const SPACING: f32 = 7.0;
/// Acceleration, m/s². Braking is instant, which the queue model tolerates fine.
pub const ACCEL: f32 = 3.0;
/// A car asks the junction ahead for permission this long before reaching its stop line,
/// seconds, so it can keep its speed through when the way is clear.
pub const LOOKAHEAD_S: f32 = 1.5;

/// One queue of cars: a lane's outer track beside the kerb, or the inner one beside the centre
/// line that only main roads have. Ordered by lane, then outer first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Track {
    pub lane: LaneId,
    pub inner: bool,
}

impl Track {
    pub fn outer(lane: LaneId) -> Self {
        Self { lane, inner: false }
    }

    pub fn inner(lane: LaneId) -> Self {
        Self { lane, inner: true }
    }

    /// The tracks of `lane`, outer first.
    pub fn of(net: &RoadNetwork, lane: LaneId) -> impl Iterator<Item = Self> + use<> {
        let inner = net.has_inner(lane).then_some(Self::inner(lane));
        std::iter::once(Self::outer(lane)).chain(inner)
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Traffic {
    /// Per lane, the cars on its outer track, front vehicle first.
    pub queues: Vec<VecDeque<AgentId>>,
    /// Per lane, the cars on its inner track; empty off main roads. Saved after the world, with
    /// the other track state (`persist::tracks`).
    #[serde(skip)]
    pub inner: Vec<VecDeque<AgentId>>,
    /// Scratch reused between ticks.
    #[serde(skip)]
    exits: Vec<Track>,
}

impl Traffic {
    pub fn ensure_lanes(&mut self, lane_count: usize) {
        if self.queues.len() < lane_count {
            self.queues.resize_with(lane_count, VecDeque::new);
        }
        self.inner.resize_with(self.queues.len(), VecDeque::new);
    }

    pub fn queue(&self, track: Track) -> &VecDeque<AgentId> {
        let side = if track.inner {
            &self.inner
        } else {
            &self.queues
        };
        &side[track.lane as usize]
    }

    pub fn queue_mut(&mut self, track: Track) -> &mut VecDeque<AgentId> {
        let side = if track.inner {
            &mut self.inner
        } else {
            &mut self.queues
        };
        &mut side[track.lane as usize]
    }

    /// Every car on `lane`, the outer track's first; none for a lane without queues yet.
    pub fn cars(&self, lane: LaneId) -> impl Iterator<Item = AgentId> + '_ {
        [&self.queues, &self.inner]
            .into_iter()
            .filter_map(move |side| side.get(lane as usize))
            .flatten()
            .copied()
    }

    /// Takes driving `agent` off its lane, wherever it is in the queue.
    pub fn remove(&mut self, agent: AgentId, agents: &Agents) {
        self.queue_mut(agents.track(agent)).retain(|&b| b != agent);
    }

    /// Moves cars off inner tracks that a class change took away (ADR 0048): the two queues
    /// become one, cars already cleared to cross first, then by position. Cars that overlap
    /// wait until there is space.
    pub fn merge_lost_tracks(&mut self, net: &RoadNetwork, agents: &mut Agents) {
        for (lane, inner) in self.inner.iter_mut().enumerate() {
            if inner.is_empty() || net.has_inner(lane as LaneId) {
                continue;
            }
            let outer = &mut self.queues[lane];
            for agent in inner.drain(..) {
                agents.inner[agent as usize] = false;
                outer.push_back(agent);
            }
            outer.make_contiguous().sort_by(|&a, &b| {
                let (a, b) = (a as usize, b as usize);
                (agents.cleared[b].cmp(&agents.cleared[a]))
                    .then(agents.pos[b].total_cmp(&agents.pos[a]))
            });
        }
    }

    /// True if a vehicle can enter at the start of `track` without overlapping the last one.
    pub fn has_room(&self, track: Track, agents: &Agents) -> bool {
        match self.queue(track).back() {
            None => true,
            Some(&last) => agents.pos[last as usize] >= SPACING,
        }
    }

    /// Puts `agent` at the start of `track`, keeping its current speed.
    pub fn enter(&mut self, track: Track, agent: AgentId, agents: &mut Agents) {
        let a = agent as usize;
        agents.state[a] = AgentState::Driving;
        agents.lane[a] = track.lane;
        agents.inner[a] = track.inner;
        agents.pos[a] = 0.0;
        agents.stuck_ticks[a] = 0;
        agents.cleared[a] = false;
        self.queue_mut(track).push_back(agent);
    }

    /// Index in `track`'s queue of the first vehicle not yet cleared through the junction ahead.
    /// Cleared vehicles are always a prefix of the queue: only this one may ask, and a cleared
    /// vehicle stays cleared until it leaves the lane.
    pub fn first_waiting(&self, track: Track, agents: &Agents) -> Option<usize> {
        self.queue(track)
            .iter()
            .position(|&b| !agents.cleared[b as usize])
    }

    /// The vehicle `first_waiting` points at.
    pub fn waiting(&self, track: Track, agents: &Agents) -> Option<AgentId> {
        self.first_waiting(track, agents)
            .map(|k| self.queue(track)[k])
    }

    /// True if `agent`, not cleared, is close enough to `lane`'s stop line to ask the junction:
    /// `LOOKAHEAD_S` ahead at its current speed, so it can keep that speed through.
    pub fn wants_to_ask(
        net: &RoadNetwork,
        agents: &Agents,
        stop: &[f32],
        lane: LaneId,
        agent: AgentId,
    ) -> bool {
        let (a, l) = (agent as usize, lane as usize);
        let ask_from = if stop[l] < net.lane_len[l] {
            stop[l] - (agents.speed[a] * LOOKAHEAD_S).max(0.5)
        } else {
            stop[l]
        };
        agents.pos[a] >= ask_from
    }

    /// Moves every vehicle forward and returns tracks where the front vehicle reached the end, or
    /// the first vehicle not yet cleared is about to reach the `stop` line. The caller decides
    /// what happens next (cross, next lane, arrival, or waiting).
    pub fn advance(
        &mut self,
        net: &RoadNetwork,
        agents: &mut Agents,
        stop: &[f32],
        dt: f32,
    ) -> Vec<Track> {
        let mut exits = std::mem::take(&mut self.exits);
        exits.clear();
        for lane in 0..self.queues.len() {
            let outer = Track::outer(lane as LaneId);
            if advance_queue(&self.queues[lane], lane, net, agents, stop, dt) {
                exits.push(outer);
            }
            if advance_queue(&self.inner[lane], lane, net, agents, stop, dt) {
                exits.push(Track {
                    inner: true,
                    ..outer
                });
            }
        }
        exits
    }

    /// Hands the buffer from `advance` back so its allocation is reused next tick.
    pub fn recycle_exits(&mut self, exits: Vec<Track>) {
        self.exits = exits;
    }
}

impl Traffic {
    /// Internal consistency of loaded lane queues (ADR 0033).
    pub(crate) fn check(&self, lanes: usize, agents: usize) -> crate::check::Check {
        crate::check::ensure(
            self.queues.len() <= lanes && self.inner.len() == self.queues.len(),
            "lane queues",
        )?;
        let queued = self.queues.iter().chain(&self.inner).flatten();
        crate::check::below(queued, agents, "queued agents")
    }
}

/// Moves the cars of one queue on `lane` one tick, front first. True if its front car reached
/// the lane's end or its first car not yet cleared should ask to cross.
#[inline]
fn advance_queue(
    queue: &VecDeque<AgentId>,
    lane: usize,
    net: &RoadNetwork,
    agents: &mut Agents,
    stop: &[f32],
    dt: f32,
) -> bool {
    let Some(&front) = queue.front() else {
        return false;
    };
    let (len, limit) = (net.lane_len[lane], net.lane_speed[lane]);
    let mut max_pos = len;
    let mut asker = None;
    for &agent in queue {
        let a = agent as usize;
        if !agents.cleared[a] {
            // Nobody creeps past the stop line without being cleared.
            max_pos = max_pos.min(stop[lane]);
            asker.get_or_insert(agent);
        }
        let old = agents.pos[a];
        let wanted = (agents.speed[a] + ACCEL * dt).min(limit);
        let new = (old + wanted * dt).min(max_pos).max(old);
        agents.pos[a] = new;
        agents.speed[a] = (new - old) / dt;
        max_pos = new - SPACING;
    }
    agents.pos[front as usize] >= len
        || asker.is_some_and(|b| Traffic::wants_to_ask(net, agents, stop, lane as LaneId, b))
}
