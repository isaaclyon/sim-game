//! Which homes can be reached from the road from outside (ADR 0104), and where a car stops for them.

use std::collections::BTreeSet;

use super::World;
use crate::block::Rect;
use crate::building::BuildingId;
use crate::geometry::{Point, Shape, dist, lerp};
use crate::land::Land;
use crate::rail::Rail;
use crate::road::{NodeId, RoadClass};

/// People drive as near as this to a home cars cannot reach and walk the rest, metres.
pub(super) const ON_FOOT_M: f32 = 400.0;

/// `World::write_first_street` for a road from outside of these shapes.
pub(super) fn first_street(
    land: &Land,
    [x0, y0, x1, y1]: Rect,
    road: impl Iterator<Item = Shape>,
) -> Option<[Point; 2]> {
    /// How long the street is, and how far apart the places tried are, metres.
    const LENGTH: f32 = 160.0;
    const STEP: f32 = 40.0;
    /// Clear ground wanted about where it joins, metres.
    const ROUND: f32 = 24.0;
    let middle = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let mut places = Vec::new();
    for shape in road {
        let length = shape.lengths().last().copied().unwrap_or(0.0);
        let steps = (length / STEP).ceil().max(1.0);
        places.push(shape.point(shape.nearest(middle)));
        places.extend((0..=steps as u32).map(|k| shape.point(k as f32 / steps)));
    }
    places.retain(|&p| dist(p, middle) > 1.0);
    places.sort_by(|&a, &b| dist(a, middle).total_cmp(&dist(b, middle)));
    let street = |a: Point| [a, lerp(a, middle, (LENGTH / dist(a, middle)).min(1.0))];
    let wet = |p: Point| land.needs_bridge(p) || land.off_map(p);
    let dry = |&[a, b]: &[Point; 2]| {
        let corners = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)];
        !(corners
            .iter()
            .any(|c| wet((a.0 + c.0 * ROUND, a.1 + c.1 * ROUND))))
            && !(0..=20).any(|k| wet(lerp(a, b, k as f32 / 20.0)))
    };
    (places.iter().map(|&a| street(a)).find(dry)).or_else(|| places.first().map(|&a| street(a)))
}

/// The same from the door of the railway's own station, straight away from the track.
pub(super) fn street_from_station(rail: &Rail) -> Option<[Point; 2]> {
    /// Metres from the door to where it starts, and its length.
    const BEFORE: f32 = 14.0;
    const LENGTH: f32 = 160.0;
    let b = rail.buildings().next()?;
    let at = |m: f32| (b.centre.0 + b.front.0 * m, b.centre.1 + b.front.1 * m);
    Some([at(b.half + BEFORE), at(b.half + BEFORE + LENGTH)])
}

impl World {
    /// A first street to suggest: `[ax, ay, bx, by]` from the road from outside towards the middle
    /// of the map, from the nearest place where it needs no bridge. From the station if only trains lead here, and empty
    /// without either.
    pub fn write_first_street(&self, out: &mut Vec<f32>) {
        out.clear();
        let road = (self.roads.active_roads())
            .filter(|&r| self.roads.road_class(r) == RoadClass::Outside)
            .map(|r| self.roads.shape(r));
        let street = match self.has_outside_road() {
            true => first_street(&self.land, self.bounds(), road),
            false => street_from_station(&self.land.rail),
        };
        if let Some([a, b]) = street {
            out.extend([a.0, a.1, b.0, b.1]);
        }
    }

    /// Where a car from outside can stop for building `b`: at its own street, or as near as cars
    /// get to one that is only for walking. None if it cannot get there and back out.
    pub(in crate::world) fn way_in_from_outside(&mut self, b: BuildingId) -> Option<NodeId> {
        self.refresh_resident_connectivity();
        self.stop_for(self.gate(0)?, b)
    }

    /// As `way_in_from_outside`, with the connections as they were last worked out.
    pub(in crate::world) fn stop_for(&self, gate: NodeId, b: BuildingId) -> Option<NodeId> {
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
    pub(super) fn linked(&self, gate: NodeId, node: NodeId) -> bool {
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
            .map(|n| (dist(from, at(n)), n))
            .filter(|&(far, _)| far <= ON_FOOT_M)
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|(_, n)| n)
    }

    /// The buildings with homes that stay empty because nobody can get there from outside.
    pub(in crate::world) fn homes_without_way_in(&self) -> BTreeSet<BuildingId> {
        if !self.has_way_in() {
            return BTreeSet::new();
        }
        let gate = self.gate(0);
        let waiting: BTreeSet<BuildingId> = (self.residents.vacant.iter())
            .map(|&h| self.homes.building[h as usize])
            .collect();
        (waiting.into_iter())
            .filter(|&b| {
                self.building_fills_vacancies(b)
                    && gate.and_then(|gate| self.stop_for(gate, b)).is_none()
                    && !self.near_station(b)
                    && self.drive_from_station(b).is_none()
            })
            .collect()
    }
}
