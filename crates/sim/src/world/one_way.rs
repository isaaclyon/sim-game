//! One-way and pedestrian streets (ADR 0066, 0068): what they do to cars already on their way, and the buildings
//! they leave without a way in or out by car.

use std::collections::BTreeSet;

use super::trips::RETRY_AFTER_S;
use super::{World, short_blocks};
use crate::agents::{AgentId, AgentState};
use crate::building::BuildingId;
use crate::geometry::Shape;
use crate::road::{RoadClass, RoadNetwork};

impl World {
    /// Standing buildings whose way out by car starts at a node that is `cut` off.
    pub(super) fn cut_off_buildings<'a>(
        &'a self,
        cut: &'a [bool],
    ) -> impl Iterator<Item = BuildingId> + 'a {
        let any = cut.contains(&true);
        self.buildings
            .active_buildings()
            .filter(move |_| any)
            .filter(|&b| self.building_node(b).is_some_and(|n| cut[n as usize]))
    }

    /// Takes cars off lanes that just closed to them, and sends the ones that meant to use such
    /// a lane another way. One without another way waits and tries again.
    pub(super) fn leave_closed_lanes(&mut self) {
        if !self.roads.has_closed_lanes() {
            return;
        }
        // Not saved, so an edit just after loading would find none.
        self.measure_queues();
        let mut route = Vec::new();
        for agent in 0..self.agents.len() as AgentId {
            let a = agent as usize;
            let driving = self.agents.state[a] == AgentState::Driving;
            if !driving && self.agents.state[a] != AgentState::Entering {
                continue;
            }
            let idx = self.agents.path_idx[a] as usize;
            let path = &self.agents.path[a];
            if path[idx..].iter().all(|&l| self.roads.drives(l)) {
                continue;
            }
            // Lanes it is committed to: the one it is on, and the next if cleared onto it.
            let keep = match (driving, self.agents.cleared[a]) {
                (false, _) => idx,
                (true, false) => idx + 1,
                (true, true) => (idx + 2).min(path.len()),
            };
            let from = match keep.checked_sub(1) {
                Some(last) if keep > idx => self.roads.lane_to[path[last] as usize],
                _ => self.agents.node[a],
            };
            let open = path[idx..keep].iter().all(|&l| self.roads.drives(l));
            let to = self.agents.dest[a];
            let turns_back = |route: &[u32]| {
                let last = path[..keep].last().filter(|_| keep > idx);
                route.first().is_some_and(|&l| last == Some(&(l ^ 1)))
            };
            if open
                && (from == to
                    || self.pathfinder.find(
                        &self.roads,
                        &self.lane_delay,
                        None,
                        from,
                        to,
                        &mut route,
                    ))
                && !turns_back(&route)
                && (driving || !route.is_empty())
            {
                if from == to {
                    route.clear();
                }
                let path = &mut self.agents.path[a];
                path.truncate(keep);
                path.append(&mut route);
                self.agents.look_ahead(agent);
                continue;
            }
            if self.lift_outsider(agent) {
                continue;
            }
            if driving {
                self.traffic.remove(agent, &self.agents);
                self.agents.node[a] = self.roads.lane_to[self.agents.lane[a] as usize];
                self.agents.cleared[a] = false;
            }
            self.totals.despawned_by_edit += 1;
            self.park(agent, RETRY_AFTER_S);
        }
        let state = &self.agents.state;
        self.entering
            .retain(|&agent| state[agent as usize] == AgentState::Entering);
    }

    /// Writes the buildings the drafted road (raw points, as `write_road_draft`) would newly
    /// cut off from the rest of the town by car: how many, then `[n, x0, y0, …]` per road they
    /// stand on. Only for classes that close lanes; empty when it would cut off nobody.
    pub fn write_draft_cut_off(&self, raw: &[f32], class: RoadClass, out: &mut Vec<f32>) {
        out.clear();
        let (a, b, control) = match self.draft(raw).points[..] {
            [a, b] => (a, b, None),
            [a, c, b] => (a, b, Some(c)),
            _ => return,
        };
        if class.closes_lanes()
            && self.allows_road(class)
            && let Ok(plan) = self.plan_road(Shape { a, b, control }, class)
        {
            self.write_cut_off(short_blocks::built(&self.roads, &plan, class), out);
        }
    }

    /// The same for a click at `(x, y)` that changes a road to `class`.
    pub fn write_class_cut_off(&self, x: f32, y: f32, class: RoadClass, out: &mut Vec<f32>) {
        out.clear();
        if class.closes_lanes()
            && let Some(plan) = self.class_plan(x, y, class)
        {
            self.write_cut_off(short_blocks::built(&self.roads, &plan, class), out);
        }
    }

    /// The same for the roads as they would be.
    pub(super) fn write_cut_off(&self, mut net: RoadNetwork, out: &mut Vec<f32>) {
        net.rebuild_adjacency();
        // Splitting roads keeps their ends, so today's nodes still say where buildings are.
        let (before, mut cut) = (self.roads.cut_off(), net.cut_off());
        for (now, was) in cut.iter_mut().zip(before) {
            *now &= !was;
        }
        let mut roads = BTreeSet::new();
        let mut count = 0;
        for b in self.cut_off_buildings(&cut) {
            count += 1;
            roads.extend(self.building_access(b).map(|(road, _)| road));
        }
        if count == 0 {
            return;
        }
        out.push(count as f32);
        for road in roads {
            let at = out.len();
            out.push(0.0);
            self.write_centreline(road, out);
            out[at] = ((out.len() - at - 1) / 2) as f32;
        }
    }
}
