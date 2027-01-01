//! People on bikes (ADR 0070): who rides, how far, and how fast. A rider is a walker who goes
//! faster and keeps to the edge of the asphalt: outside the car queues, over any road.

use super::World;
use super::walking::Door;
use crate::building::BuildingId;
use crate::check::{Check, ensure};
use crate::citizen::{Activity, CitizenId, Traits};
use crate::road::{LaneId, RoadClass};

/// Someone with a car rides this many times as far where the car would take longer.
const SOONER: f32 = 2.0;
/// A bike goes this many times its rider's walking speed: 4 to 5.3 m/s.
const PEDAL: f32 = 3.3;
/// How fast people who came by train walk, m/s.
const STRANGER: f32 = 1.4;
/// Each metre climbed takes as long as this many more on the level, on a bike and on foot.
const BIKE_CLIMB_M: f32 = 16.0;
const WALK_CLIMB_M: f32 = 6.0;

fn climb_m(bike: bool) -> f32 {
    if bike { BIKE_CLIMB_M } else { WALK_CLIMB_M }
}

/// Among people on foot, this share of that.
const AMONG_WALKERS: f32 = 0.4;
/// Felt metres per metre in a straight line to somewhere over ordinary streets.
const ORDINARY: f32 = 2.5;

impl World {
    /// The longest ride citizen `c` takes, in felt metres; 0 for people who do not ride.
    pub(super) fn ride_limit(&self, c: CitizenId) -> f32 {
        #[cfg(test)]
        if self.bikeless {
            return 0.0;
        }
        let i = c as usize;
        if self.citizens.child[i] {
            return 0.0;
        }
        Traits::of(self.cfg.seed, c).ride_limit(self.citizens.owns_car[i])
    }

    /// Whether `c`, without a car at hand, would ride from `a` to `b`, judged without looking
    /// for a way. Away from home that takes having come by bike.
    pub(super) fn rideable(&self, c: CitizenId, a: BuildingId, b: BuildingId) -> bool {
        (a == self.home_building(c) || self.citizens.bike_out[c as usize])
            && (self.front_distance(a, b) + self.uphill_m(a, b, true)) * ORDINARY
                <= self.ride_limit(c)
    }

    /// Whether `c`, leaving home for `to`, takes the bike: it is too far to walk, and the way
    /// there does not feel too long.
    pub(super) fn choose_bike(&mut self, c: CitizenId, to: BuildingId) {
        let i = c as usize;
        let from = self.citizens.location[i];
        self.citizens.bike_out[i] = false;
        if self.citizens.activity[i] != Activity::SchoolRun
            && !self.walkable(from, to, self.citizens.walk_limit[i])
            && self.feels_within(from, to, self.ride_limit(c))
        {
            self.citizens.bike_out[i] = true;
            self.citizens.car_out[i] = false;
        }
    }

    /// Whether `c`, who could drive to `to` but would be there sooner by bike, rides.
    pub(super) fn rides_instead(&mut self, c: CitizenId, to: BuildingId) -> bool {
        let from = self.citizens.location[c as usize];
        self.feels_within(from, to, self.ride_limit(c) * SOONER)
    }

    /// Whether some ride between two buildings feels no longer than `limit` metres.
    fn feels_within(&mut self, from: BuildingId, to: BuildingId, limit: f32) -> bool {
        // Even bike lanes all the way feel no shorter than they are.
        if limit <= 0.0 || limit < self.front_distance(from, to) {
            return false;
        }
        let (Some(a), Some(b)) = (self.door(from), self.door(to)) else {
            return false;
        };
        // The search runs between corners; a way may turn back along either door's road.
        let reach = limit + self.felt_to_node(a) + self.felt_to_node(b);
        let mut path = Vec::new();
        (self.find_way(a, b, Some(reach), &mut path))
            .is_some_and(|(start, end)| self.felt_length(&path, start, end) <= limit)
    }

    /// How long the stretch between a door and its corner feels, metres. On a bend the corner
    /// nearest as the crow flies can be the farther one along the road.
    pub(super) fn felt_to_node(&self, (node, road, at): Door) -> f32 {
        let lane = road as usize * 2;
        let metres = if self.roads.lane_from[lane] == node {
            at
        } else {
            self.roads.lane_len[lane] - at
        };
        metres * self.roads.felt(lane as LaneId)
    }

    /// How long a way feels from `start` on its first lane to `end` on its last, metres.
    pub(super) fn felt_length(&self, path: &[LaneId], start: f32, end: f32) -> f32 {
        let felt = |lane: LaneId| self.roads.felt(lane);
        let len = |lane: LaneId| self.roads.lane_len[lane as usize];
        let (first, last) = (path[0], path[path.len() - 1]);
        let whole: f32 = path.iter().map(|&l| len(l) * felt(l)).sum();
        whole - start * felt(first) - (len(last) - end) * felt(last)
    }

    /// Someone with neither car nor bus rides somewhere too far to walk, however it feels.
    pub(super) fn ride_anyway(&mut self, c: CitizenId, to: BuildingId) {
        let i = c as usize;
        if !self.citizens.car_out[i]
            && self.transit.ride(c).is_none()
            && self.ride_limit(c) > 0.0
            && !self.walkable(self.citizens.location[i], to, self.citizens.walk_limit[i])
        {
            self.citizens.bike_out[i] = true;
        }
    }

    /// How fast `c` goes on foot or by bike on an ordinary street, m/s.
    pub(super) fn own_pace(&self, c: CitizenId, bike: bool) -> f32 {
        self.citizens.walk_speed[c as usize] * if bike { PEDAL } else { 1.0 }
    }

    /// How fast `c`, not in a car, goes along `lane`, m/s.
    pub(super) fn own_speed(&self, c: CitizenId, lane: LaneId) -> f32 {
        let i = c as usize;
        let bike = self.citizens.bike_out[i];
        let walk = self.citizens.walk_speed[i] / (1.0 + climb_m(bike) * self.roads.grade(lane));
        if !self.citizens.bike_out[i] {
            walk
        } else if self.roads.lane_class(lane) == RoadClass::Pedestrian {
            walk * PEDAL * AMONG_WALKERS
        } else {
            walk * PEDAL
        }
    }

    /// `own_speed` of a citizen, or of somebody who came by train.
    pub(super) fn speed_on_foot(&self, c: Option<CitizenId>, lane: LaneId) -> f32 {
        c.map_or_else(
            || STRANGER / (1.0 + climb_m(false) * self.roads.grade(lane)),
            |c| self.own_speed(c, lane),
        )
    }

    /// Metres on the level that take as long as the climb from the door of `from` to that of `to`.
    pub(super) fn uphill_m(&self, from: BuildingId, to: BuildingId, bike: bool) -> f32 {
        if !self.land.has_hills() {
            return 0.0;
        }
        let height = |b| self.land.height(self.building_front(b));
        climb_m(bike) * (height(to) - height(from)).max(0.0)
    }

    /// Who is out by bike, for a save.
    pub(super) fn out_by_bike(&self) -> Vec<CitizenId> {
        let out = self.citizens.bike_out.iter().enumerate();
        out.filter(|(_, b)| **b)
            .map(|(i, _)| i as CitizenId)
            .collect()
    }

    /// Puts back what `out_by_bike` listed.
    pub(super) fn restore_bikes(&mut self, riders: &[CitizenId]) -> Check {
        self.citizens.bike_out = vec![false; self.citizens.active.len()];
        for &c in riders {
            let i = c as usize;
            let free = self.citizens.car_out.get(i) == Some(&false)
                && self.citizens.child.get(i) == Some(&false)
                && i < self.citizens.bike_out.len()
                && self.transit.ride(c).is_none();
            ensure(free, "citizens on bikes")?;
            self.citizens.bike_out[c as usize] = true;
        }
        Ok(())
    }
}
