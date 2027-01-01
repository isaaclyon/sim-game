//! Who comes by train (ADR 0115). Homes and workplaces near the station get their newcomers and their
//! commuters from it, on foot. Each is an errand like those of the cars from outside
//! (`world/outside/`), so a walk that fails loses nobody.

use super::World;
use crate::building::BuildingId;
use crate::citizen::HomeId;
use crate::frontage::frontage;
use crate::geometry::{Point, dist};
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
    pub(super) fn find_station_door(&self) -> Option<(Door, Point)> {
        let b = self.land.rail.building()?;
        let door = (
            b.centre.0 + b.front.0 * b.half,
            b.centre.1 + b.front.1 * b.half,
        );
        let f = frontage(&self.roads, door, TO_STREET)?;
        let at = self.roads.road_offset(f.road, f.on);
        Some((self.road_door(f.road, at), door))
    }

    /// Metres from `p` to the door of the station, once a street leads there.
    pub(in crate::world) fn to_station(&self, p: Point) -> Option<f32> {
        self.railway.door.map(|(_, door)| dist(door, p))
    }

    /// Whether people walk between the station and building `b`, with the connections as they were
    /// last worked out.
    pub(in crate::world) fn near_station(&self, b: BuildingId) -> bool {
        let Some(((node, ..), _)) = self.railway.door else {
            return false;
        };
        let on_foot = &self.residents.walk_component;
        self.to_station(self.building_front(b))
            .is_some_and(|m| m <= WALK_M)
            && self.building_node(b).is_some_and(|n| {
                let there = on_foot.get(n as usize);
                there.is_some() && there == on_foot.get(node as usize)
            })
    }

    /// Whether somebody can step off a train at this moment.
    fn can_step_off(&self) -> bool {
        let pause = self.secs_to_ticks(STEP_OFF_S);
        self.train_stands()
            && self.totals.tick.is_multiple_of(pause)
            && self.railway.stepped_off != Some(self.totals.tick)
    }

    /// When to try again to step off.
    fn next_chance(&self) -> u64 {
        if !self.train_stands() {
            return self.next_train();
        }
        let pause = self.secs_to_ticks(STEP_OFF_S);
        (self.totals.tick / pause + 1) * pause
    }

    /// As `send_for_household`, for a home near the station. None if its people come by car.
    pub(in crate::world) fn send_by_train(&mut self, home: HomeId) -> Option<f32> {
        let b = self.homes.building[home as usize];
        self.refresh_resident_connectivity();
        if !self.near_station(b) {
            return None;
        }
        if self.can_step_off() && self.step_off(Errand::MovingIn(home), b) {
            return Some(0.0);
        }
        let soon = self.totals.tick + u64::from(self.secs_to_ticks(WORTH_WAITING_S));
        if !self.train_stands()
            && self.next_train() > soon
            && self.way_in_from_outside(b).is_some()
        {
            return None;
        }
        Some(ASK_AGAIN_S)
    }

    /// Has the holder of `seat` come by train. `Ok` once they are on their way, else when to try again.
    pub(in crate::world) fn commute_by_train(
        &mut self,
        seat: SeatId,
        job: BuildingId,
    ) -> Result<(), u64> {
        if self.can_step_off() && self.step_off(Errand::ToWork(seat), job) {
            return Ok(());
        }
        Err(self.next_chance())
    }

    fn step_off(&mut self, errand: Errand, b: BuildingId) -> bool {
        let (Some((from, p)), Some(to)) = (self.railway.door, self.door(b)) else {
            return false;
        };
        let off = self.send_walker(errand, (from, p), (to, self.building_centre(b)));
        if off {
            self.railway.stepped_off = Some(self.totals.tick);
        }
        off
    }

    /// Has the holder of `seat` walk back to the station.
    pub(in crate::world) fn walk_to_train(&mut self, seat: SeatId, job: BuildingId) -> bool {
        let (Some((to, p)), Some(from)) = (self.railway.door, self.door(job)) else {
            return false;
        };
        self.near_station(job)
            && self.send_walker(
                Errand::FromWork(seat),
                (from, self.building_centre(job)),
                (to, p),
            )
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
