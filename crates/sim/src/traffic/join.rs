//! Joining a lane partway along, from a door beside it (ADR 0093).

use super::{SPACING, Track, Traffic, braking};
use crate::agents::{AgentId, Agents};

impl Traffic {
    /// Puts `agent` on `track`, standing `at` metres along it or up to two car lengths before that, behind whoever
    /// is there. False if that place is not `clear`, or someone behind would have to brake hard for it.
    pub fn join(
        &mut self,
        track: Track,
        at: f32,
        agent: AgentId,
        agents: &mut Agents,
        clear: impl Fn(f32) -> bool,
    ) -> bool {
        let queue = self.queue(track);
        let ahead = queue.partition_point(|&b| agents.pos[b as usize] > at - SPACING);
        let pos = match ahead {
            0 => at,
            k => at.min(agents.pos[queue[k - 1] as usize] - SPACING),
        };
        let hinders = |&b: &AgentId| {
            let (b, speed) = (b as usize, agents.speed[b as usize]);
            // One cleared to cross may not have anyone uncleared ahead of it.
            agents.cleared[b] || agents.pos[b] + SPACING + braking(speed) + speed > pos
        };
        if pos < at && !clear(pos) || queue.get(ahead).is_some_and(hinders) {
            return false;
        }
        agents.put_on(track, pos, agent);
        agents.speed[agent as usize] = 0.0;
        self.queue_mut(track).insert(ahead, agent);
        true
    }

    /// Has the first driver who can still stop two car lengths before `at` do so this tick, to let someone in.
    pub fn hold_behind(&mut self, track: Track, at: f32, agents: &Agents) {
        let line = at - 2.0 * SPACING;
        let can = |&&b: &&AgentId| {
            let (b, speed) = (b as usize, agents.speed[b as usize]);
            !agents.cleared[b] && agents.pos[b] + braking(speed) <= line
        };
        if let Some(&b) = self.queue(track).iter().find(can) {
            self.stop_at(track, b, line);
        }
    }
}
