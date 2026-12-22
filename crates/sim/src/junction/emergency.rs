//! Emergency vehicles at junctions (ADR 0053): a fire truck ignores signals and right of way,
//! but still waits for room on its exit lane, so it queues behind cars like anyone else.

use super::movement::cleared_ahead;
use super::{Junctions, Verdict};
use crate::agents::{AgentId, Agents};
use crate::road::RoadNetwork;
use crate::traffic::{Track, Traffic};

impl Junctions {
    /// Clears `agent` from `from` into `to` whatever the light and whoever has priority,
    /// if `to` has room, and holds the movement so crossing cars yield to it.
    #[allow(clippy::too_many_arguments)] // The same inputs as `request`.
    pub fn emergency(
        &mut self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        agent: AgentId,
        from: Track,
        to: Track,
        tick: u64,
        dt: f32,
    ) -> Verdict {
        let ahead = cleared_ahead(traffic, agents, agent, from, to);
        if !self.exit_clear_for(net, traffic, agents, to, ahead) {
            return Verdict::Wait;
        }
        let node = net.lane_to[from.lane as usize];
        self.drop_expired(net, traffic, agents, node, tick);
        self.reserve(net, agents, agent, from, to, tick, dt);
        Verdict::Go
    }
}
