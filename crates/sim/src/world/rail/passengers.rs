//! Who comes by train (ADR 0118). Homes and workplaces near the station get their newcomers and their
//! commuters from it, on foot. In a town without a highway, families whose home is farther off drive there
//! from the station (ADR 0123). Each is an errand like those of the cars from outside
//! (`world/outside/`), so a walk that fails loses nobody.

use super::World;
use crate::building::BuildingId;
use crate::citizen::HomeId;
use crate::frontage::frontage;
use crate::geometry::{Point, dist};
use crate::road::NodeId;
use crate::world::outside::{By, Errand, SeatId};
use crate::world::walking::Door;

/// How far people walk from the station, as the crow flies, metres.
const WALK_M: f32 = 600.0;
/// How far its door may be from a street, metres.
const TO_STREET: f32 = 40.0;
/// Seconds between two people stepping off.
const STEP_OFF_S: f32 = 0.8;
/// Where cars from outside get to as well, a home waits for a train only if one is this near, seconds.
const WORTH_WAITING_S: f32 = 40.0;
/// Seconds after which a home asks again for a train.
const ASK_AGAIN_S: f32 = 1.0;

impl World {
    pub(super) fn find_station_doors(&self) -> Vec<Option<(Door, Point)>> {
        let stations = 0..self.every_station().count();
        stations.map(|s| self.find_station_door(s)).collect()
    }

    fn find_station_door(&self, station: usize) -> Option<(Door, Point)> {
        let b = self.station_ground(station)?;
        let door = (
            b.centre.0 + b.front.0 * b.half,
            b.centre.1 + b.front.1 * b.half,
        );
        let f = frontage(&self.roads, door, TO_STREET)?;
        let at = self.roads.road_offset(f.road, f.on);
        Some((self.road_door(f.road, at), door))
    }

    /// Where people from `station` come onto a street, and its own door.
    pub(in crate::world) fn station_door(&self, station: usize) -> Option<(Door, Point)> {
        self.railway.doors.get(station).copied().flatten()
    }

    /// Metres from `p` to the door of the nearest station a street leads to.
    pub(in crate::world) fn to_station(&self, p: Point) -> Option<f32> {
        (self.railway.doors.iter().flatten())
            .map(|&(_, door)| dist(door, p))
            .min_by(f32::total_cmp)
    }

    /// The nearest station that people walk to from building `b`, with the connections as they were
    /// last worked out.
    pub(super) fn station_of(&self, b: BuildingId) -> Option<usize> {
        let front = self.building_front(b);
        let near = (self.railway.doors.iter().enumerate())
            .filter_map(|(s, door)| door.map(|(door, p)| (s, door.0, dist(p, front))))
            .filter(|&(.., m)| m <= WALK_M);
        let mut near: Vec<_> = near.collect();
        if near.is_empty() {
            return None;
        }
        near.sort_by(|a, b| a.2.total_cmp(&b.2));
        let on_foot = &self.residents.walk_component;
        let there = on_foot.get(self.building_node(b)? as usize)?;
        (near.iter())
            .find(|(_, node, _)| on_foot.get(*node as usize) == Some(there))
            .map(|n| n.0)
    }

    pub(in crate::world) fn near_station(&self, b: BuildingId) -> bool {
        self.station_of(b).is_some()
    }

    fn train_stands(&self, station: usize) -> bool {
        self.standing(station).next().is_some()
    }

    /// Whether somebody can step off a train at `station` at this moment.
    fn can_step_off(&self, station: usize) -> bool {
        let pause = self.secs_to_ticks(STEP_OFF_S);
        self.totals.tick.is_multiple_of(pause)
            && self.railway.stepped_off != Some(self.totals.tick)
            && self.train_stands(station)
    }

    /// When to try again to step off.
    fn next_chance(&self, station: usize) -> u64 {
        if !self.train_stands(station) {
            return self.next_train(station);
        }
        let pause = self.secs_to_ticks(STEP_OFF_S);
        (self.totals.tick / pause + 1) * pause
    }

    /// As `send_for_household`, for a home near a station. None if its people come by car
    /// from outside, or cannot come.
    pub(in crate::world) fn send_by_train(&mut self, home: HomeId) -> Option<f32> {
        let b = self.homes.building[home as usize];
        self.refresh_resident_connectivity();
        let Some(station) = self.station_of(b) else {
            let (station, from, to) = self.drive_from_station(b)?;
            if !self.can_step_off(station) {
                return Some(self.ask_train_again_in(station));
            }
            self.send_car(Errand::MovingIn(home), from, to);
            self.railway.stepped_off = Some(self.totals.tick);
            return Some(0.0);
        };
        if self.can_step_off(station) && self.step_off(Errand::MovingIn(home), station, b) {
            return Some(0.0);
        }
        let soon = self.totals.tick + self.secs_to_ticks(WORTH_WAITING_S);
        if self.way_in_from_outside(b).is_some()
            && !self.train_stands(station)
            && self.next_train(station) > soon
        {
            return None;
        }
        Some(self.ask_train_again_in(station))
    }

    /// Seconds until a home asks for a train again: while one stands, until somebody can next step off, as
    /// one that asks out of step with that would never be heard.
    fn ask_train_again_in(&self, station: usize) -> f32 {
        if !self.train_stands(station) {
            return ASK_AGAIN_S;
        }
        (self.next_chance(station) - self.totals.tick) as f32 * self.cfg.dt
    }

    /// The station nearest to building `b` with a way there by car, where the car starts and where it stops.
    /// None where a highway brings those who do not walk.
    pub(in crate::world) fn drive_from_station(
        &self,
        b: BuildingId,
    ) -> Option<(usize, NodeId, NodeId)> {
        if self.has_outside_road() {
            return None;
        }
        let front = self.building_front(b);
        let mut doors: Vec<_> = (self.railway.doors.iter().enumerate())
            .filter_map(|(s, door)| door.map(|(door, p)| (dist(p, front), s, door.0)))
            .collect();
        doors.sort_by(|a, b| a.0.total_cmp(&b.0));
        (doors.into_iter()).find_map(|(_, s, from)| Some((s, from, self.stop_for(from, b)?)))
    }

    /// Has the holder of `seat` come by train. `Ok` once they are on their way, else when to try again.
    pub(in crate::world) fn commute_by_train(
        &mut self,
        seat: SeatId,
        job: BuildingId,
    ) -> Result<(), u64> {
        let station = self.station_of(job).unwrap_or(0);
        if self.can_step_off(station) && self.step_off(Errand::ToWork(seat), station, job) {
            return Ok(());
        }
        Err(self.next_chance(station))
    }

    fn step_off(&mut self, errand: Errand, station: usize, b: BuildingId) -> bool {
        let (Some((from, p)), Some(to)) = (self.station_door(station), self.door(b)) else {
            return false;
        };
        let off = self.send_walker(errand, (from, p), (to, self.building_centre(b)));
        if off {
            self.railway.stepped_off = Some(self.totals.tick);
        }
        off
    }

    /// Has the holder of `seat` walk back to a station.
    pub(in crate::world) fn walk_to_train(&mut self, seat: SeatId, job: BuildingId) -> bool {
        let station = self.station_of(job).and_then(|s| self.station_door(s));
        let (Some((to, p)), Some(from)) = (station, self.door(job)) else {
            return false;
        };
        let from = (from, self.building_centre(job));
        self.send_walker(Errand::FromWork(seat), from, (to, p))
    }

    /// Sends somebody on foot from one door to another; the points tell which side of the road each
    /// is on. False, and nobody is under way, if there is no way.
    fn send_walker(&mut self, errand: Errand, from: (Door, Point), to: (Door, Point)) -> bool {
        let agent = self.car_for(errand, from.0.0);
        self.outside.goes_by(agent, By::Foot);
        let there = self
            .start_walk_leg(agent, None, from.0, to.0, None)
            .is_some()
            && self.plan_sides(agent, from.1, to.1, None, None);
        if !there {
            self.outside_stow(agent);
            return false;
        }
        self.settle_turn(agent);
        self.walking.push(agent);
        self.note_passing(agent, false);
        true
    }
}
