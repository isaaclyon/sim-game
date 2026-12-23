//! Vehicle agents, stored struct-of-arrays and indexed by `AgentId`.
//!
//! Synthetic agents cycle between random trips and parking. Citizens lazily reserve a stable
//! travel slot, dormant between trips and never reassigned to another citizen (ADR 0021). The
//! slot carries the citizen's car or the citizen on foot (ADR 0026).
//! Population comes from the separate resident table, not these allocated slots.

use crate::road::{LaneId, NodeId};
use crate::traffic::Track;
use serde::{Deserialize, Serialize};

pub type AgentId = u32;

/// Stands for no lane in `Agents::ahead`.
const NO_LANE: LaneId = LaneId::MAX;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum AgentState {
    /// Sitting at `node` until its wake-up tick. Costs nothing per tick.
    Parked,
    /// Reserved citizen vehicle slot, not currently travelling; no random wake timer.
    Dormant,
    /// Has a destination and is waiting for the pathfinding budget.
    AwaitingPath,
    /// Has a path and is waiting for room on its first lane.
    Entering,
    /// On `lane`, `pos` metres from its start.
    Driving,
    /// On foot along the sidewalk of `lane`, `pos` metres from its start; outside lane queues.
    Walking,
    /// Waiting at a bus stop (ADR 0069).
    AtStop,
    /// On a bus.
    Riding,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Agents {
    pub state: Vec<AgentState>,
    pub citizen: Vec<Option<crate::citizen::CitizenId>>,
    /// Where the agent is parked, or where its current trip started.
    pub node: Vec<NodeId>,
    pub dest: Vec<NodeId>,
    pub lane: Vec<LaneId>,
    pub pos: Vec<f32>,
    pub speed: Vec<f32>,
    /// Lanes for the current trip. Each agent keeps its Vec so capacity is reused across trips.
    pub path: Vec<Vec<LaneId>>,
    pub path_idx: Vec<u32>,
    /// Driving agents only: the next two lanes of `path`, `NO_LANE` past its end. Every car at the
    /// head of a queue is asked for them every tick, and `path` is a trip to main memory each.
    /// Derived: `look_ahead` keeps it.
    #[serde(skip)]
    ahead: Vec<[LaneId; 2]>,
    /// Consecutive ticks spent blocked at the end of a lane or a stop line.
    pub stuck_ticks: Vec<u16>,
    /// Allowed through the junction at the end of the current lane.
    pub cleared: Vec<bool>,
    /// Driving on its lane's inner track (ADR 0064). Rebuilt from the queues on load.
    #[serde(skip)]
    pub inner: Vec<bool>,
    /// Going onto the next lane's inner track: cleared to at a junction, whose reservation
    /// holds it, or meaning to where two roads simply meet. Saved
    /// after the world (`persist::tracks`).
    #[serde(skip)]
    pub next_inner: Vec<bool>,
    /// How the agent gets onto its next lane (ADR 0065). Derived: `World::settle_turns`.
    #[serde(skip)]
    pub way: Vec<crate::junction::Way>,
    /// The track it left its last lane from was an inner one. Only for drawing, so not saved.
    #[serde(skip)]
    pub came_inner: Vec<bool>,
    /// Walkers and buses only: where on the last lane of `path` the trip ends, metres.
    pub walk_end: Vec<f32>,
    /// Where on its last lane a car stands still instead of driving on: `walk_end` for a bus on
    /// the road (ADR 0069), infinite for everyone else. Derived: `World::ensure_transit`.
    #[serde(skip)]
    pub halt: Vec<f32>,
    /// A bus or fire truck: it drives in bus lanes, and cars do not (ADR 0077). Derived.
    #[serde(skip)]
    pub kerb: Vec<bool>,
}

impl Agents {
    pub fn len(&self) -> usize {
        self.state.len()
    }

    pub fn is_empty(&self) -> bool {
        self.state.is_empty()
    }

    /// The track driving `agent` is on.
    pub fn track(&self, agent: AgentId) -> Track {
        Track {
            lane: self.lane[agent as usize],
            inner: self.inner[agent as usize],
        }
    }

    /// Notes the lanes after the current one again, once `path` or `path_idx` has changed.
    pub(crate) fn look_ahead(&mut self, agent: AgentId) {
        self.ahead[agent as usize] = self.route_ahead(agent);
    }

    /// `look_ahead` for everyone, after a load.
    pub(crate) fn look_ahead_all(&mut self) {
        self.ahead = vec![[NO_LANE; 2]; self.len()];
        (0..self.len() as AgentId).for_each(|a| self.look_ahead(a));
    }

    fn route_ahead(&self, agent: AgentId) -> [LaneId; 2] {
        let a = agent as usize;
        let at = self.path_idx[a] as usize;
        [1, 2].map(|k| self.path[a].get(at + k).copied().unwrap_or(NO_LANE))
    }

    /// The lanes driving `agent` takes after its current one, and after that.
    pub fn next_lanes(&self, agent: AgentId) -> [Option<LaneId>; 2] {
        let ahead = self.ahead[agent as usize];
        debug_assert_eq!(
            ahead,
            self.route_ahead(agent),
            "stale lanes ahead of {agent}"
        );
        ahead.map(|l| (l != NO_LANE).then_some(l))
    }

    pub fn push(&mut self, node: NodeId) -> AgentId {
        self.state.push(AgentState::Parked);
        self.citizen.push(None);
        self.node.push(node);
        self.dest.push(node);
        self.lane.push(0);
        self.pos.push(0.0);
        self.speed.push(0.0);
        self.path.push(Vec::new());
        self.path_idx.push(0);
        self.ahead.push([NO_LANE; 2]);
        self.stuck_ticks.push(0);
        self.cleared.push(false);
        self.inner.push(false);
        self.next_inner.push(false);
        self.way.push(Default::default());
        self.came_inner.push(false);
        self.walk_end.push(0.0);
        self.halt.push(f32::INFINITY);
        self.kerb.push(false);
        (self.state.len() - 1) as AgentId
    }
}
