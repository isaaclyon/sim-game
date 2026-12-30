//! Where people from outside who work in town leave their cars (ADR 0106). They look for a place as
//! residents do and pay the same fees.

use super::search::Parker;
use super::{Parking, ParkingSpot};
use crate::building::BuildingId;
use crate::citizen::{Education, Traits};
use crate::road::NodeId;
use crate::world::World;

const WALK_SPEED: f32 = 1.4;
/// What one of them adds to the parking pressure of a road without finding a place.
const PRESSURE: f32 = 0.35;

impl World {
    /// Parks the car of `seat` near building `b`, from junction `at`, no farther off than `far` metres
    /// or, without it, than such a person walks. False if there is no room.
    pub(in crate::world) fn park_outsider(
        &mut self,
        seat: u32,
        b: BuildingId,
        at: NodeId,
        far: Option<f32>,
    ) -> bool {
        // Numbers no resident has.
        let traits = Traits::of(self.cfg.seed, u32::MAX - seat);
        let far = far.unwrap_or(traits.parking_walk_m());
        let who = Parker {
            traits,
            walk_speed: WALK_SPEED,
            schooling: Education::Primary,
        };
        let Some(spot) = self.spot_for(&who, b, at, far) else {
            if let Some((road, _)) = self.building_access(b)
                && let Some(p) = self.parking.curb_cruise.get_mut(road as usize)
            {
                *p = (*p + PRESSURE).min(4.0);
                self.parking.activity_changed();
            }
            return false;
        };
        let s = seat as usize;
        self.parking.drop_outsider(seat);
        if self.parking.outsiders.len() <= s {
            self.parking.outsiders.resize(s + 1, None);
        }
        self.parking.outsiders[s] = Some(spot);
        self.parking.count_car(spot);
        self.parking.activity_changed();
        self.take_parking_fee(spot);
        true
    }

    /// Takes the car of `seat` out of its place. The junction it drives off from, if it had one.
    pub(in crate::world) fn unpark_outsider(&mut self, seat: u32) -> Option<NodeId> {
        let spot = self.parking.drop_outsider(seat)?;
        self.spot_door(spot).map(|door| door.0)
    }

    /// Counts their cars after residents', and drops those whose place is gone.
    pub(super) fn count_outsiders(&mut self) {
        for s in 0..self.parking.outsiders.len() {
            let Some(spot) = self.parking.outsiders[s] else {
                continue;
            };
            if self.has_stall(spot) {
                self.parking.count_car(spot);
            } else {
                self.parking.outsiders[s] = None;
            }
        }
    }
}

impl Parking {
    fn drop_outsider(&mut self, seat: u32) -> Option<ParkingSpot> {
        let spot = self.outsiders.get_mut(seat as usize)?.take()?;
        if let Some(used) = self.occupied_mut(spot) {
            *used = used.saturating_sub(1);
        }
        self.activity_changed();
        Some(spot)
    }

    /// How many seats have a place here, and whether `seat` does.
    pub(in crate::world) fn outsiders(&self) -> usize {
        self.outsiders.len()
    }

    pub(in crate::world) fn has_outsider(&self, seat: u32) -> bool {
        matches!(self.outsiders.get(seat as usize), Some(Some(_)))
    }
}
