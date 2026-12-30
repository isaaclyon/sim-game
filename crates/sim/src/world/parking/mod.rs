//! Parking supply, requirements, park-and-walk and visible cruising (ADR 0097).
mod curbs;
mod garages;
mod outsiders;
mod search;
mod snapshot;
mod supply;

use serde::{Deserialize, Serialize};

use crate::building::BuildingId;
use crate::check::{Check, ensure, lens};
use crate::citizen::CitizenId;
use crate::geometry::Point;
use crate::power::Footprint;
use crate::road::RoadId;

pub use snapshot::{CURB_CAR_STRIDE, CURB_STRIDE, GARAGE_STRIDE, ParkingStats};
pub use supply::{apron_area, structured_parking_factor, structured_shop_factor};

/// Maximum stalls per 10 homes or 10 jobs in `ParkingPolicy` (2.0 per home/job).
pub const MAX_REQUIREMENT: u8 = 20;
/// Maximum parking fee in whole dollars per park.
pub const MAX_FEE: u8 = 20;

/// City-wide parking requirements (stalls per 10 homes or jobs) and public parking fees (ADR 0097).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParkingPolicy {
    /// Required stalls per 10 homes (0..=20). Default 10 (1.0 per home).
    pub res: u8,
    /// Required stalls per 10 commercial jobs (0..=20). Default 5 (0.5 per job).
    pub com: u8,
    /// Required stalls per 10 office jobs (0..=20). Default 4 (0.4 per job).
    pub off: u8,
    /// Required stalls per 10 industrial jobs (0..=20). Default 4 (0.4 per job).
    pub ind: u8,
    /// Fee in dollars per park at on-street curbs (0..=20).
    pub curb_fee: u8,
    /// Fee in dollars per park at public lots and garages (0..=20).
    pub garage_fee: u8,
}

impl Default for ParkingPolicy {
    fn default() -> Self {
        Self {
            res: 10,
            com: 5,
            off: 4,
            ind: 4,
            curb_fee: 0,
            garage_fee: 0,
        }
    }
}

impl ParkingPolicy {
    pub fn clamped(self) -> Self {
        Self {
            res: self.res.min(MAX_REQUIREMENT),
            com: self.com.min(MAX_REQUIREMENT),
            off: self.off.min(MAX_REQUIREMENT),
            ind: self.ind.min(MAX_REQUIREMENT),
            curb_fee: self.curb_fee.min(MAX_FEE),
            garage_fee: self.garage_fee.min(MAX_FEE),
        }
    }

    pub fn hash_into(self, mix: &mut impl FnMut(u64)) {
        mix(u64::from(self.res));
        mix(u64::from(self.com));
        mix(u64::from(self.off));
        mix(u64::from(self.ind));
        mix(u64::from(self.curb_fee));
        mix(u64::from(self.garage_fee));
    }
}

/// Kinds of placeable public parking (ADR 0097).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum GarageKind {
    /// Ground-level surface parking lot; available from the village era.
    SurfaceLot = 0,
    /// Multi-storey parking garage; unlocks in the town era.
    Garage = 1,
}

impl GarageKind {
    pub const ALL: [Self; 2] = [Self::SurfaceLot, Self::Garage];

    pub fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.get(v as usize).copied()
    }

    pub fn half(self) -> f32 {
        match self {
            Self::SurfaceLot => 14.0,
            Self::Garage => 16.0,
        }
    }

    /// Build cost and hourly upkeep, whole dollars.
    pub fn price(self) -> (i64, i64) {
        match self {
            Self::SurfaceLot => (800, 10),
            Self::Garage => (6_000, 90),
        }
    }

    pub fn stalls(self) -> u16 {
        match self {
            Self::SurfaceLot => 36,
            Self::Garage => 180,
        }
    }

    pub fn town_only(self) -> bool {
        matches!(self, Self::Garage)
    }
}

/// Where a citizen's car is currently parked (ADR 0097).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParkingSpot {
    Building(BuildingId),
    /// Road ID and side (`0` = lane `2r`, `1` = lane `2r + 1`).
    Road(RoadId, u8),
    Garage(u32),
}

impl ParkingSpot {
    fn hash_into(self, mix: &mut impl FnMut(u64)) {
        match self {
            Self::Building(b) => {
                mix(1);
                mix(u64::from(b));
            }
            Self::Road(r, side) => {
                mix(2);
                mix(u64::from(r));
                mix(u64::from(side));
            }
            Self::Garage(g) => {
                mix(3);
                mix(u64::from(g));
            }
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Parking {
    pub policy: ParkingPolicy,
    /// Placed public lots and garages, append-only IDs.
    pub garage_active: Vec<bool>,
    pub garage_kind: Vec<GarageKind>,
    pub(super) garage_centre: Vec<Point>,
    pub(super) garage_front: Vec<Point>,
    /// Off-street stalls owned by each building (kept for the building's life).
    pub building_stalls: Vec<u16>,
    /// Where each citizen's car is currently parked, parallel to `Citizens::active`.
    pub parked_at: Vec<Option<ParkingSpot>>,
    /// The same for people from outside who work in town, by their seat (ADR 0106).
    pub(super) outsiders: Vec<Option<ParkingSpot>>,
    /// Remaining cruise legs for each citizen (0 = not cruising).
    pub cruising: Vec<u8>,
    /// Walking to `parked_at`, until the path queue takes the hand-off to driving.
    pub walk_to_car: Vec<bool>,
    /// True while walking from `parked_at` to `destination` after parking.
    pub walk_from_car: Vec<bool>,
    /// True if the citizen recently struggled to find parking (for happiness/complaints).
    pub struggled: Vec<bool>,
    /// Recent parking fee revenue in cents, smoothed per clock hour.
    pub fee_cents_hour: i64,
    /// Fee cents collected in the current clock-hour window.
    pub(super) fee_window_cents: i64,
    /// Smoothed cruising pressure per road (0.0 = none); saved for deterministic mode choice.
    pub curb_cruise: Vec<f32>,
    /// Derived occupancy & supply caches (rebuilt on load and edits).
    #[serde(skip)]
    pub building_used: Vec<u16>,
    #[serde(skip)]
    pub curb_stalls: Vec<[u16; 2]>,
    /// Road, stop and crossing revisions the kerb capacities were computed from.
    #[serde(skip)]
    curb_key: Option<(u32, u32, u32)>,
    #[serde(skip)]
    pub curb_used: Vec<[u16; 2]>,
    /// Only lanes with stops or crossings need breaks in the row of parked cars.
    #[serde(skip)]
    gaps: curbs::Gaps,
    #[serde(skip)]
    pub garage_used: Vec<u16>,
    /// The road each garage opens onto. Refit after road edits, never per arriving driver.
    #[serde(skip)]
    garage_doors: Vec<Option<super::walking::Door>>,
    /// Public sites and kerb layout. Buildings and lots have their own revisions.
    #[serde(skip)]
    pub version: u32,
    /// Occupancy, cruising and fees can change without any layout change.
    #[serde(skip)]
    pub activity_version: u32,
}

impl Parking {
    pub(super) fn activity_changed(&mut self) {
        self.activity_version = self.activity_version.wrapping_add(1);
    }

    pub(super) fn cancel_journey(&mut self, c: CitizenId) {
        let i = c as usize;
        if i < self.cruising.len() {
            if self.cruising[i] != 0 {
                self.cruising[i] = 0;
                self.activity_changed();
            }
            self.walk_to_car[i] = false;
            self.walk_from_car[i] = false;
        }
    }

    pub fn active_garages(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.garage_active.len()).filter(|&i| self.garage_active[i])
    }

    pub fn garage_footprint(&self, i: usize) -> Footprint {
        Footprint {
            centre: self.garage_centre[i],
            front: self.garage_front[i],
            half: self.garage_kind[i].half(),
        }
    }

    pub fn garage_at(&self, x: f32, y: f32) -> Option<usize> {
        self.active_garages()
            .find(|&i| self.garage_footprint(i).contains((x, y), 0.0))
    }

    pub fn upkeep(&self) -> i64 {
        self.active_garages()
            .map(|i| self.garage_kind[i].price().1)
            .sum()
    }

    pub(crate) fn ensure_citizen(&mut self, len: usize) {
        if self.parked_at.len() < len {
            self.parked_at.resize(len, None);
            self.cruising.resize(len, 0);
            self.walk_to_car.resize(len, false);
            self.walk_from_car.resize(len, false);
            self.struggled.resize(len, false);
        }
    }

    /// A driver who just walked to the car starts there, not at their last building.
    pub(super) fn finish_pickup(&mut self, c: CitizenId) -> bool {
        self.walk_to_car
            .get_mut(c as usize)
            .is_some_and(std::mem::take)
    }

    pub(crate) fn ensure_buildings(&mut self, len: usize) {
        if self.building_stalls.len() < len {
            self.building_stalls.resize(len, 0);
        }
        if self.building_used.len() < len {
            self.building_used.resize(len, 0);
        }
    }

    pub(crate) fn validate(&self, buildings: usize, citizens: usize) -> Check {
        lens(
            &[
                self.garage_kind.len(),
                self.garage_centre.len(),
                self.garage_front.len(),
            ],
            self.garage_active.len(),
            "garage fields",
        )?;
        lens(
            &[
                self.cruising.len(),
                self.walk_to_car.len(),
                self.walk_from_car.len(),
                self.struggled.len(),
            ],
            self.parked_at.len(),
            "citizen parking fields",
        )?;
        ensure(
            self.building_stalls.len() <= buildings,
            "building stalls length",
        )?;
        ensure(self.parked_at.len() <= citizens, "citizen parking length")?;
        ensure(
            self.garage_centre
                .iter()
                .all(|&(x, y)| x.is_finite() && y.is_finite())
                && self
                    .garage_front
                    .iter()
                    .all(|&(x, y)| (x.hypot(y) - 1.0).abs() < 0.001),
            "garage site",
        )
    }

    pub(crate) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        if self.policy != ParkingPolicy::default() {
            self.policy.hash_into(mix);
        }
        for i in 0..self.garage_active.len() {
            mix(self.garage_active[i] as u64);
            mix(self.garage_kind[i] as u64);
            for (x, y) in [self.garage_centre[i], self.garage_front[i]] {
                mix(x.to_bits() as u64);
                mix(y.to_bits() as u64);
            }
        }
        for (c, spot) in self.parked_at.iter().enumerate() {
            let Some(spot) = spot else { continue };
            mix(c as u64);
            spot.hash_into(mix);
        }
        for (seat, spot) in self.outsiders.iter().enumerate() {
            let Some(spot) = spot else { continue };
            mix(seat as u64 ^ 0x1_0000_0000);
            spot.hash_into(mix);
        }
        for (c, &n) in self.cruising.iter().enumerate() {
            if n > 0 {
                mix(c as u64);
                mix(u64::from(n));
            }
        }
        for (c, &w) in self.walk_to_car.iter().enumerate() {
            if w {
                mix(c as u64 ^ 0x1000);
            }
        }
        for (c, &w) in self.walk_from_car.iter().enumerate() {
            if w {
                mix(c as u64 ^ 0x2000);
            }
        }
        for (c, &s) in self.struggled.iter().enumerate() {
            if s {
                mix(c as u64 ^ 0x4000);
            }
        }
        for (r, &p) in self.curb_cruise.iter().enumerate() {
            if p > 0.0 {
                mix(r as u64 ^ 0x8000);
                mix(u64::from(p.to_bits()));
            }
        }
        if self.fee_cents_hour != 0 {
            mix(self.fee_cents_hour as u64);
        }
    }

    pub fn citizen_struggled(&self, c: CitizenId) -> bool {
        self.struggled.get(c as usize).copied().unwrap_or(false)
    }
}

impl crate::world::World {
    pub(in crate::world) fn set_parking_policy(&mut self, policy: ParkingPolicy) -> bool {
        let next = policy.clamped();
        if self.parking.policy == next {
            return false;
        }
        self.parking.policy = next;
        self.parking.version = self.parking.version.wrapping_add(1);
        true
    }
}
