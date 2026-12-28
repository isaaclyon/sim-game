//! Stops on platforms beside bus lanes inside the road (ADR 0094). Buses call at one only from the
//! lane beside it, and people reach it over a crossing.

use super::route;
use super::{StopId, Transit};
use crate::citizen::CitizenId;
use crate::frontage::Frontage;
use crate::geometry::{Point, dist};
use crate::road::{LaneId, RoadId, RoadNetwork};
use crate::world::World;

/// A stop on a platform has a crossing within this far along its road, metres.
const CROSSING_REACH: f32 = 100.0;
/// People who find room to wait on each metre of a platform's width.
const PER_METRE: f32 = 32.0;

/// What stands at a point on a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Berth {
    Kerb,
    Platform,
    Via,
}

/// Where a new stop would stand.
#[derive(Clone, Copy, Debug)]
pub(super) struct Spot {
    pub road: RoadId,
    /// How far along the road's lane `2k`.
    pub offset: f32,
    pub on: Point,
    /// The unit direction from its side to the road.
    pub front: Point,
    pub berth: Berth,
}

/// The lane of `road` whose right side a stop facing `front` stands on.
fn lane_beside(net: &RoadNetwork, (road, offset): (RoadId, f32), front: Point) -> LaneId {
    let (sin, cos) = net.lane_heading(road * 2, offset).sin_cos();
    road * 2 + u32::from(front.1 * cos - front.0 * sin < 0.0)
}

impl Spot {
    /// For a click at `p`: on the platform there if that is nearer than the kerb.
    pub fn new(net: &RoadNetwork, p: Point, f: Frontage, offset: f32) -> Self {
        let (on, front) = route::place(net, f.road, offset, f.front);
        let side = net.side(lane_beside(net, (f.road, offset), front));
        let half = net.road_class(f.road).half_m();
        let near = |[_, outer]: [f32; 2]| dist(p, f.on) < (outer + half) / 2.0;
        Self {
            road: f.road,
            offset,
            on,
            front,
            berth: match side.platform().is_some_and(near) {
                true => Berth::Platform,
                false => Berth::Kerb,
            },
        }
    }

    /// The only lane buses can call from.
    pub fn lane(&self, net: &RoadNetwork) -> Option<LaneId> {
        (self.berth == Berth::Platform)
            .then(|| lane_beside(net, (self.road, self.offset), self.front))
    }

    /// From the road's middle to the edge it stands at.
    pub fn edge_m(&self, net: &RoadNetwork) -> f32 {
        edge_m(net, self.road, self.lane(net))
    }
}

/// From the middle of `road` to the kerb, or to the edge of `lane`'s platform.
fn edge_m(net: &RoadNetwork, road: RoadId, lane: Option<LaneId>) -> f32 {
    match lane.and_then(|l| net.side(l).platform()) {
        Some([inner, _]) => inner,
        None => net.road_class(road).half_m(),
    }
}

impl Transit {
    /// Lanes with stops beside the kerb, once per stop. A via takes no space. A platform
    /// can become a kerb stop when an edit removes its island.
    pub(in crate::world) fn kerb_stops<'a>(
        &'a self,
        net: &'a RoadNetwork,
    ) -> impl Iterator<Item = (LaneId, f32)> + 'a {
        self.at.iter().enumerate().filter_map(move |(i, &at)| {
            let at = at?;
            if !self.active[i] || self.via[i] || self.platform_of(net, i as StopId).is_some() {
                return None;
            }
            Some((lane_beside(net, at, (self.fx[i], self.fy[i])), at.1))
        })
    }

    /// The lane whose platform stop `s` stands on, if its road has one there.
    pub(super) fn platform_of(&self, net: &RoadNetwork, s: StopId) -> Option<LaneId> {
        let i = s as usize;
        if !self.inner[i] {
            return None;
        }
        let lane = lane_beside(net, self.at[i]?, (self.fx[i], self.fy[i]));
        net.has_inner_buses(lane).then_some(lane)
    }

    /// From the middle of its road to where stop `s` stands.
    pub(super) fn edge_of(&self, net: &RoadNetwork, s: StopId) -> f32 {
        match self.at.get(s as usize).copied().flatten() {
            Some((road, _)) => edge_m(net, road, self.platform_of(net, s)),
            None => super::stops::KERB,
        }
    }

    /// The lane beside the platform of stop `s` and how far right of the road's middle people
    /// stand on it.
    pub(in crate::world) fn island(&self, net: &RoadNetwork, s: StopId) -> Option<(LaneId, f32)> {
        let lane = self.platform_of(net, s)?;
        let [inner, outer] = net.side(lane).platform()?;
        Some((lane, (inner + outer) / 2.0))
    }

    /// How many more people fit on the platform of stop `s`; None at the kerb.
    pub(in crate::world) fn room_left(&self, net: &RoadNetwork, s: StopId) -> Option<usize> {
        let lane = self.platform_of(net, s)?;
        let [inner, outer] = net.side(lane).platform()?;
        let room = ((outer - inner) * PER_METRE).ceil() as usize;
        Some(room.saturating_sub(self.waiting[s as usize].len()))
    }

    /// `c`, on foot, waits for room at their stop from `now` on, if they did not before.
    pub(in crate::world) fn starts_waiting(&mut self, c: CitizenId, now: u64) {
        if let Some(Some(ride)) = self.rides.get_mut(c as usize) {
            ride.since = ride.since.min(now);
        }
    }
}

impl World {
    /// The nearest place to cross `road` from `offset` metres along it, a junction or a crosswalk,
    /// if people can reach a platform there from it.
    fn crossing_near(&self, road: RoadId, offset: f32) -> Option<f32> {
        let lane = road * 2;
        let len = self.roads.lane_len[lane as usize];
        let ends = [(lane + 1, 0.0), (lane, len)].map(|(l, end)| {
            let meet = self.roads.out_lanes(self.roads.lane_to[l as usize]).len();
            let mouth = self.roads.mouth(l);
            (meet > 2).then_some(if end > 0.0 { len - mouth } else { mouth })
        });
        (ends.into_iter().flatten())
            .chain(self.crosswalks.on(road))
            .filter(|at| (at - offset).abs() <= CROSSING_REACH)
            .min_by(|a, b| (a - offset).abs().total_cmp(&(b - offset).abs()))
    }

    /// The way on foot from the kerb to a platform; empty at the kerb, and where none is near.
    pub(super) fn walk_to(&self, spot: &Spot) -> Vec<Point> {
        let net = &self.roads;
        let Some(lane) = spot.lane(net) else {
            return Vec::new();
        };
        let (Some(at), Some([inner, outer])) = (
            self.crossing_near(spot.road, spot.offset),
            net.side(lane).platform(),
        ) else {
            return Vec::new();
        };
        let [at, stop] = [at, spot.offset].map(|m| self.along(lane, m));
        let middle = (inner + outer) / 2.0;
        let steps = ((at - stop).abs() / 4.0).ceil().max(1.0) as u32;
        let along = (0..=steps).map(|k| at + (stop - at) * k as f32 / steps as f32);
        std::iter::once(net.lane_point(lane, at, net.road_class(spot.road).half_m() + 1.0))
            .chain(along.map(|m| net.lane_point(lane, m, middle)))
            .collect()
    }
}
