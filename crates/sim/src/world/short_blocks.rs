//! Roads too short for the junctions at their ends (ADR 0091). A road wider than a main road needs
//! more room where it meets others, so an edit that would leave too little between two junctions is
//! refused, and its preview shows where. Cities without such a road never ask.

use std::borrow::Cow;

use super::World;
use super::sites::Sites;
use crate::geometry::Point;
use crate::road::{LaneId, RoadClass, RoadId, RoadNetwork};
use crate::snap::{self, Plan};

/// The ground of the roads in `net` that an edit of `old` left too short. One that was already, and
/// is as long and as wide as it was, with junctions no larger, does not stop an edit elsewhere.
pub(super) fn after(old: &RoadNetwork, net: &mut RoadNetwork) -> Vec<Vec<Point>> {
    (short_after(old, net).into_iter())
        .map(|r| outline(net, r))
        .collect()
}

/// Those roads.
pub(super) fn short_after(old: &RoadNetwork, net: &mut RoadNetwork) -> Vec<RoadId> {
    net.rebuild_adjacency();
    let same = |r: RoadId| {
        let l = 2 * r as usize;
        old.is_road_active(r)
            && old.lane_len[l] == net.lane_len[l]
            && old.road_class(r) == net.road_class(r)
            && old.is_cramped(r)
            && [l, l + 1]
                .map(|l| l as LaneId)
                .into_iter()
                .all(|l| net.junction_room(l) <= old.junction_room(l))
    };
    net.active_roads()
        .filter(|&r| net.is_cramped(r) && !same(r))
        .collect()
}

/// Whether an edit with roads of `class` that gives others the classes in `reclass` could leave a
/// road too short.
pub(super) fn could(net: &RoadNetwork, class: RoadClass, reclass: &[(RoadId, RoadClass)]) -> bool {
    net.has_wide() || class.is_broad() || reclass.iter().any(|&(_, to)| to.is_broad())
}

/// `net` with `plan` built as `class`.
pub(super) fn built(net: &RoadNetwork, plan: &Plan, class: RoadClass) -> RoadNetwork {
    let mut built = net.clone();
    snap::apply(&mut built, plan, class, |_, _| {});
    for &(road, to) in &plan.reclass {
        built.set_class(road, to);
    }
    built.rebuild_adjacency();
    built
}

/// `after` for a plan not built yet.
pub(super) fn of_plan(net: &RoadNetwork, plan: &Plan, class: RoadClass) -> Vec<Vec<Point>> {
    if !could(net, class, &plan.reclass) {
        return Vec::new();
    }
    let mut built = built(net, plan, class);
    let mut old = Cow::Borrowed(net);
    if net.adjacency_stale() {
        old.to_mut().rebuild_adjacency();
    }
    after(&old, &mut built)
}

fn outline(net: &RoadNetwork, road: RoadId) -> Vec<Point> {
    let (lane, half) = (2 * road, net.road_class(road).kerb());
    let ends: Vec<f32> = std::iter::once(0.0)
        .chain(net.shape(road).segments().map(|(_, _, to, _)| to))
        .collect();
    let edge = |side: f32| move |&s: &f32| net.lane_point(lane, s, side);
    (ends.iter().map(edge(half)))
        .chain(ends.iter().rev().map(edge(-half)))
        .collect()
}

impl World {
    /// What keeps `plan` built as `class` off the map: placed pieces, or blocks too short.
    pub(super) fn in_the_way(&self, plan: &Plan, class: RoadClass) -> Sites {
        self.pieces_under(plan, class)
            .or_short(|| of_plan(&self.roads, plan, class))
    }
}
