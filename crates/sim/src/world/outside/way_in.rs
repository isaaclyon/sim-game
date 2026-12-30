//! Which homes can be reached from the road from outside (ADR 0104), and where a car stops for them.

use std::collections::BTreeSet;

use super::World;
use crate::building::BuildingId;
use crate::geometry::Point;
use crate::road::NodeId;

/// People drive as near as this to a home cars cannot reach and walk the rest, metres.
const ON_FOOT_M: f32 = 400.0;

impl World {
    /// Where a car from outside can stop for building `b`: at its own street, or as near as cars
    /// get to one that is only for walking. None if it cannot get there and back out.
    pub(super) fn way_in_from_outside(&mut self, b: BuildingId) -> Option<NodeId> {
        self.refresh_resident_connectivity();
        self.stop_for(self.gate(0)?, b)
    }

    /// As `way_in_from_outside`, with the connections as they were last worked out.
    pub(super) fn stop_for(&self, gate: NodeId, b: BuildingId) -> Option<NodeId> {
        let node = self.building_node(b)?;
        if self.linked(gate, node) {
            return Some(node);
        }
        let on_foot = &self.residents.walk_component;
        if on_foot.get(node as usize) != on_foot.get(gate as usize) {
            return None;
        }
        let n = node as usize;
        self.nearest_linked(gate, (self.roads.node_x[n], self.roads.node_y[n]))
    }

    /// Whether cars can drive from the gate to `node` and back.
    fn linked(&self, gate: NodeId, node: NodeId) -> bool {
        let component = &self.residents.component;
        let there = component.get(node as usize);
        there.is_some() && there == component.get(gate as usize)
    }

    pub(super) fn nearest_linked(&self, gate: NodeId, from: Point) -> Option<NodeId> {
        let at = |n: NodeId| {
            let n = n as usize;
            (self.roads.node_x[n], self.roads.node_y[n])
        };
        (0..self.roads.node_count() as NodeId)
            .filter(|&n| self.linked(gate, n))
            .map(|n| (crate::geometry::dist(from, at(n)), n))
            .filter(|&(far, _)| far <= ON_FOOT_M)
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|(_, n)| n)
    }

    /// The buildings with homes that stay empty because nobody can drive there from outside.
    pub(in crate::world) fn homes_without_way_in(&self) -> BTreeSet<BuildingId> {
        let Some(gate) = self.gate(0) else {
            return BTreeSet::new();
        };
        let waiting: BTreeSet<BuildingId> = (self.residents.vacant.iter())
            .map(|&h| self.homes.building[h as usize])
            .collect();
        (waiting.into_iter())
            .filter(|&b| self.building_fills_vacancies(b) && self.stop_for(gate, b).is_none())
            .collect()
    }
}
