//! What a car does when the lane ahead stays full: go round it, or take it on the other side of a
//! divider (ADR 0092) and go round from there.

use super::World;
use super::trips::DETOUR_MAX_NODES;
use crate::agents::AgentId;
use crate::path::Blocked;
use crate::road::LaneId;
use crate::traffic::Track;

impl World {
    /// Reroutes a car at `lane`'s stop line around its blocked `next` lane, keeping its place in
    /// the queue. Rings of full lanes need every car to want the lane ahead; one turning off
    /// breaks the ring. The search is local (around the block, back onto the old route), so it
    /// costs a few dozen nodes instead of a city-wide search. Keeps the old route if nothing
    /// nearby works. A bus comes back to the lane its stop is on, always the last of its route, and
    /// so does a car to the lane its door is on.
    pub(super) fn try_detour(&mut self, agent: AgentId, lane: LaneId, next: LaneId) -> bool {
        let a = agent as usize;
        let idx = self.agents.path_idx[a] as usize;
        let route = &self.agents.path[a][idx + 1..];
        let prefix = (self.transit).detour_prefix(agent, self.agents.halt[a].is_finite(), route);
        debug_assert_eq!(route.first(), Some(&next));
        debug_assert_eq!(
            self.roads.lane_to[lane as usize],
            self.roads.lane_from[next as usize]
        );
        let (roads, traffic, agents, junctions) =
            (&self.roads, &self.traffic, &self.agents, &self.junctions);
        let Some(j) = self.pathfinder.rejoin(
            roads,
            &self.lane_delay,
            &Blocked {
                came: lane,
                route: prefix,
                waited: f32::from(self.agents.stuck_ticks[a]) * self.cfg.dt,
            },
            |first| {
                let kerb = agents.kerb[a];
                junctions.may_turn(roads, agents.track(agent), first, kerb)
                    && junctions.lane_clear(roads, traffic, agents, first, kerb)
            },
            DETOUR_MAX_NODES,
            &mut self.detour,
        ) else {
            return false;
        };
        self.take_detour(agent, idx + 1, j + 1);
        true
    }

    /// Reroutes a car whose group is full on the parted lane `next`, but not the other: it takes
    /// that one, leaves the road by a turn allowed there, and goes round to its old route.
    /// Not for buses and fire trucks, whose lanes differ.
    pub(super) fn try_other_group(&mut self, agent: AgentId, next: LaneId) -> bool {
        let a = agent as usize;
        let idx = self.agents.path_idx[a] as usize;
        let (roads, junctions) = (&self.roads, &self.junctions);
        let route = &self.agents.path[a][idx + 2..];
        if !roads.is_sorted(next) || self.agents.kerb[a] || route.is_empty() {
            return false;
        }
        let Some(aim) = junctions.aim_of(roads, &self.agents, agent) else {
            return false;
        };
        let blocked = Blocked {
            came: next,
            route: (self.transit).detour_prefix(agent, self.agents.halt[a].is_finite(), route),
            waited: f32::from(self.agents.stuck_ticks[a]) * self.cfg.dt,
        };
        let mut others = Track::open_to(roads, next, false)
            .filter(|t| !aim.open.contains(&t.index))
            .filter(|&t| junctions.exit_clear(roads, &self.traffic, &self.agents, t));
        let (pathfinder, detour) = (&mut self.pathfinder, &mut self.detour);
        let Some(j) = others.find_map(|other| {
            pathfinder.rejoin(
                roads,
                &self.lane_delay,
                &blocked,
                |first| first != next ^ 1 && junctions.may_turn(roads, other, first, false),
                DETOUR_MAX_NODES,
                detour,
            )
        }) else {
            return false;
        };
        self.take_detour(agent, idx + 2, j + 1);
        true
    }

    /// Replace just the blocked stretch. A trip round the block should neither copy the
    /// rest of a cross-town route into scratch nor double its allocation for two more lanes.
    fn take_detour(&mut self, agent: AgentId, start: usize, skipped: usize) {
        let path = &mut self.agents.path[agent as usize];
        path.reserve_exact(self.detour.len().saturating_sub(skipped));
        path.splice(start..start + skipped, self.detour.iter().copied());
        self.agents.look_ahead(agent);
        self.totals.detours += 1;
    }
}
