//! Emergency vehicles at junctions (ADR 0053): a fire truck ignores signals and right of way,
//! but still waits for room on its exit lane, so it queues behind cars like anyone else.

use super::movement::cleared_ahead;
use super::{Crossing, Junctions, Verdict, radius, ticks};
use crate::agents::{AgentId, Agents};
use crate::road::RoadNetwork;
use crate::traffic::{SPACING, Track, Traffic};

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
        let (lane, next) = (from.lane, to.lane);
        let ahead = cleared_ahead(traffic, agents, agent, from, to);
        if !self.exit_clear_for(net, traffic, agents, to, ahead) {
            return Verdict::Wait;
        }
        let n = net.lane_to[lane as usize] as usize;
        // Long enough to cross at a crawl: the stop line to past the exit's stop line.
        let d = net.lane_len[lane as usize] - self.stop[lane as usize]
            + radius(net.lane_len[next as usize])
            + SPACING;
        let t = d / net.lane_speed[lane as usize].min(5.0) + 1.0;
        self.crossings[n].retain(|c| c.until > tick);
        let until = tick + u64::from(ticks(t, dt));
        self.crossings[n].push(Crossing::new(from, to, until));
        Verdict::Go
    }
}
