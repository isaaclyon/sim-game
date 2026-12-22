//! Reservations: which movements through a node are taken (ADR 0004, 0065).

use super::{Along, Crossing, Curve, Junctions, next_lane, radius, ticks};
use crate::agents::{AgentId, Agents};
use crate::road::{NodeId, RoadNetwork};
use crate::traffic::{ACCEL, BRAKE, Track, Traffic};

/// Extra time a crossing is reserved for, seconds.
const CROSSING_MARGIN_S: f32 = 0.5;

/// Whether a car is on its way from one track to another through a node: cleared but still on
/// the first, or onto the second and not yet past the junction.
pub(super) fn under_way(
    net: &RoadNetwork,
    traffic: &Traffic,
    agents: &Agents,
    [from, to]: [Track; 2],
) -> bool {
    let clear = radius(net.lane_len[to.lane as usize]);
    let leaving = traffic
        .queue(from)
        .iter()
        .take_while(|&&b| agents.cleared[b as usize])
        .any(|&b| {
            agents.next_inner[b as usize] == to.inner && next_lane(agents, b) == Some(to.lane)
        });
    leaving
        || traffic
            .queue(to)
            .iter()
            .rev()
            .map(|&b| b as usize)
            .take_while(|&b| agents.pos[b] < clear)
            .any(|b| {
                let came = (agents.path_idx[b] as usize).checked_sub(1);
                came.and_then(|k| agents.path[b].get(k)) == Some(&from.lane)
            })
}

impl Junctions {
    /// Forgets the reservations at `node` that ran out, except where a car is still on its way:
    /// it may have been held up by the one ahead.
    pub(super) fn drop_expired(
        &mut self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        node: NodeId,
        tick: u64,
    ) {
        self.crossings[node as usize]
            .retain(|c| c.until > tick || under_way(net, traffic, agents, c.ends()));
    }

    /// Reserves the way `from` → `to` for `agent`, for as long as it should take to get to the
    /// line and through. Cars making the same movement share one reservation.
    #[allow(clippy::too_many_arguments)] // As `request`.
    pub(super) fn reserve(
        &mut self,
        net: &RoadNetwork,
        agents: &Agents,
        agent: AgentId,
        from: Track,
        to: Track,
        tick: u64,
        dt: f32,
    ) {
        let (a, lane) = (agent as usize, from.lane as usize);
        let node = net.lane_to[lane] as usize;
        let line = (self.stop[lane] - agents.pos[a]).max(0.0);
        let after = radius(net.lane_len[to.lane as usize]);
        let limit = net.lane_speed[lane];
        let (d, bend) =
            match Curve::between(net, Along::driving(net, from), Along::driving(net, to)) {
                Some(curve) => {
                    let way = curve.way(false);
                    (way.from - self.stop[lane] + curve.length(), way.speed)
                }
                None => (net.lane_len[lane] - self.stop[lane] + after, f32::INFINITY),
            };
        let room = self.stop[to.lane as usize] - after;
        let bend = bend.min(limit).min(net.entry_speed(to.lane, room));
        let v = agents.speed[a];
        // To the line, braking late for the speed of the turn or gathering speed up to it...
        let (reach, to_line) = if v > bend {
            let braking = (v * v - bend * bend) / (2.0 * BRAKE);
            (bend, (line - braking).max(0.0) / v + (v - bend) / BRAKE)
        } else {
            let reach = (v * v + 2.0 * ACCEL * line).sqrt().min(bend);
            let gaining = (reach * reach - v * v) / (2.0 * ACCEL);
            (
                reach,
                (reach - v) / ACCEL + (line - gaining).max(0.0) / bend,
            )
        };
        // ...then round it, no faster than it allows.
        let gaining = ((bend * bend - reach * reach) / (2.0 * ACCEL)).min(d);
        let left = (reach * reach + 2.0 * ACCEL * gaining).sqrt();
        let round = (left - reach) / ACCEL + (d - gaining) / bend;
        let until = tick + u64::from(ticks(to_line + round + CROSSING_MARGIN_S, dt));
        let held = &mut self.crossings[node];
        match held.iter_mut().find(|c| c.ends() == [from, to]) {
            Some(c) => c.until = c.until.max(until),
            None => held.push(Crossing::new(from, to, until)),
        }
    }

    /// Whether the movement `from` → `to` is reserved.
    #[cfg(test)]
    pub(crate) fn holds(&self, from: Track, to: Track, net: &RoadNetwork) -> bool {
        let node = net.lane_to[from.lane as usize] as usize;
        self.crossings[node].iter().any(|c| c.ends() == [from, to])
    }
}
