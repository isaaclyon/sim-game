//! Parking capacity derivation: on-street curbs, off-street building stalls and lot aprons (ADR 0097).
use super::{ParkingPolicy, ParkingSpot};
use crate::building::BuildingId;
use crate::world::World;
use crate::zone::Zone;

/// Surface area reserved per required surface stall on a private lot, square metres.
const SURFACE_STALL_M2: f32 = 22.0;
/// Usable floor area consumed by one structured/podium/tuck-under stall, square metres.
const STRUCTURED_STALL_M2: f32 = 18.0;

/// How many square metres of surface parking a lot should reserve for `zone` under `policy`
/// (ADR 0097). Used by `building/footprint.rs` to shrink the building footprint and carve out
/// a driveway or surface lot. Dense/structured zones (`Townhouse`, `ResidentialHigh`, `Mixed`,
/// `Office`) instead pay for parking out of usable floor area via `structured_parking_factor`.
pub fn apron_area(zone: Zone, policy: ParkingPolicy, lot_area: f32) -> f32 {
    // Single-family homes pay lot space for every required off-street stall; commercial and
    // industrial lots fit a modest baseline in existing yards and shrink above it (ADR 0097).
    let (req_per_10, baseline) = match zone {
        Zone::ResidentialLow => (policy.res, 0),
        Zone::CommercialLow | Zone::CommercialHigh => (policy.com, 5),
        Zone::IndustrialLow | Zone::IndustrialHigh => (policy.ind, 4),
        Zone::Townhouse
        | Zone::ResidentialHigh
        | Zone::Mixed
        | Zone::Office
        | Zone::None
        | Zone::PrimarySchool
        | Zone::HighSchool
        | Zone::PublicSpace => return 0.0,
    };
    let excess = req_per_10.saturating_sub(baseline);
    if excess == 0 {
        return 0.0;
    }
    let expected_units = match zone {
        Zone::ResidentialLow => 1.0,
        Zone::CommercialLow => (lot_area / 75.0).clamp(2.0, 6.0),
        Zone::CommercialHigh => (lot_area / 45.0).clamp(4.0, 24.0),
        Zone::IndustrialLow => (lot_area / 90.0).clamp(2.0, 10.0),
        Zone::IndustrialHigh => (lot_area / 60.0).clamp(4.0, 20.0),
        _ => 0.0,
    };
    let surface_stalls = expected_units * f32::from(excess) / 10.0;
    let wanted = surface_stalls * SURFACE_STALL_M2;
    wanted.min(lot_area * 0.55)
}

/// Share of usable floor area left for people/jobs after structured or tuck-under parking is
/// carved out of dense residential, townhouse and office buildings (ADR 0097).
pub fn structured_parking_factor(zone: Zone, policy: ParkingPolicy) -> f32 {
    let (req_per_10, unit_m2) = match zone {
        Zone::ResidentialHigh | Zone::Mixed => (policy.res, 80.0),
        // Townhouses have no off-street parking by default (relying on curbs/garages/transit);
        // mandating > 1.0/home forces tuck-under garages that eat living space.
        Zone::Townhouse => (policy.res.saturating_sub(10), 120.0),
        Zone::Office => (policy.off.saturating_sub(4), 30.0),
        _ => return 1.0,
    };
    if req_per_10 == 0 {
        return 1.0;
    }
    let parking_m2 = STRUCTURED_STALL_M2 * f32::from(req_per_10) / 10.0;
    unit_m2 / (unit_m2 + parking_m2)
}

/// Share of ground-floor retail space left in flats-over-shops (`Zone::Mixed`) after required
/// commercial parking is carved out (ADR 0097).
pub fn structured_shop_factor(policy: ParkingPolicy) -> f32 {
    if policy.com == 0 {
        return 1.0;
    }
    let parking_m2 = STRUCTURED_STALL_M2 * f32::from(policy.com) / 10.0;
    40.0 / (40.0 + parking_m2)
}

/// Off-street stalls a newly built building receives from its zone, units/jobs, `policy` and
/// available spare lot area (square metres outside the building footprint). Surface-parked
/// zones cannot claim more stalls than fit on their spare lot area; narrow townhouses only
/// build off-street stalls when residential minimums exceed 1.0/home.
pub fn building_stalls_for(
    zone: Zone,
    units: u32,
    policy: ParkingPolicy,
    spare_lot_m2: Option<f32>,
) -> u16 {
    let req_per_10 = match zone {
        Zone::ResidentialLow | Zone::ResidentialHigh => policy.res,
        Zone::Townhouse => policy.res.saturating_sub(10),
        Zone::CommercialLow | Zone::CommercialHigh | Zone::Mixed => policy.com,
        Zone::Office => policy.off,
        Zone::IndustrialLow | Zone::IndustrialHigh => policy.ind,
        Zone::PrimarySchool => 8,
        Zone::HighSchool => 14,
        Zone::PublicSpace | Zone::None => return 0,
    };
    if req_per_10 == 0 {
        return 0;
    }
    let raw = (u64::from(units) * u64::from(req_per_10) + 5) / 10;
    let surface_zone = matches!(
        zone,
        Zone::ResidentialLow
            | Zone::CommercialLow
            | Zone::CommercialHigh
            | Zone::IndustrialLow
            | Zone::IndustrialHigh
    );
    let capped = if surface_zone && let Some(spare) = spare_lot_m2 {
        let fit = (spare.max(0.0) / SURFACE_STALL_M2).floor() as u64;
        raw.min(fit)
    } else {
        raw
    };
    capped.min(u64::from(u16::MAX)) as u16
}

impl super::Parking {
    fn occupied_mut(&mut self, spot: ParkingSpot) -> Option<&mut u16> {
        match spot {
            ParkingSpot::Building(b) => self.building_used.get_mut(b as usize),
            ParkingSpot::Road(r, side) => self
                .curb_used
                .get_mut(r as usize)?
                .get_mut(usize::from(side)),
            ParkingSpot::Garage(g) => self.garage_used.get_mut(g as usize),
        }
    }

    fn count_car(&mut self, spot: ParkingSpot) {
        if let Some(used) = self.occupied_mut(spot) {
            *used = used.saturating_add(1);
        }
    }

    pub(super) fn occupy(&mut self, c: usize, spot: ParkingSpot) {
        self.ensure_citizen(c + 1);
        self.vacate(c);
        self.parked_at[c] = Some(spot);
        self.count_car(spot);
        self.activity_changed();
    }

    pub(super) fn vacate(&mut self, c: usize) {
        if let Some(spot) = self.parked_at.get_mut(c).and_then(Option::take) {
            if let Some(used) = self.occupied_mut(spot) {
                *used = used.saturating_sub(1);
            }
            self.activity_changed();
        }
    }
}

impl World {
    /// Rebuilds all derived occupancy counters from `parked_at` and evicts any car whose building,
    /// road curb or garage is no longer active or no longer has parking.
    pub(in crate::world) fn rebuild_parking_counts(&mut self) {
        self.parking
            .building_used
            .resize(self.buildings.active.len(), 0);
        self.parking.building_used.fill(0);
        self.parking.curb_used.fill([0; 2]);
        self.parking
            .garage_used
            .resize(self.parking.garage_active.len(), 0);
        self.parking.garage_used.fill(0);

        for c in 0..self.parking.parked_at.len() {
            if self.citizens.active.get(c) != Some(&true) {
                self.parking.parked_at[c] = None;
                self.parking.cruising[c] = 0;
                self.parking.walk_to_car[c] = false;
                self.parking.walk_from_car[c] = false;
                continue;
            }
            let Some(spot) = self.parking.parked_at[c] else {
                continue;
            };
            let valid = match spot {
                ParkingSpot::Building(b) => {
                    let i = b as usize;
                    self.buildings.active.get(i) == Some(&true)
                        && i < self.parking.building_stalls.len()
                        && self.parking.building_used[i] < self.parking.building_stalls[i]
                }
                ParkingSpot::Road(r, side) => {
                    let i = r as usize;
                    let s = usize::from(side);
                    s < 2
                        && self.roads.is_road_active(r)
                        && i < self.parking.curb_stalls.len()
                        && self.parking.curb_used[i][s] < self.parking.curb_stalls[i][s]
                }
                ParkingSpot::Garage(g) => {
                    let i = g as usize;
                    self.parking.garage_active.get(i) == Some(&true)
                        && self.parking.garage_used[i] < self.parking.garage_kind[i].stalls()
                }
            };
            if valid {
                self.parking.count_car(spot);
            } else {
                // Keep any walk to the missing car a pickup. It will retry, not arrive.
                self.parking.parked_at[c] = None;
            }
        }
    }

    /// Removes every car parked at `spot` (used when a building or garage is demolished).
    pub(in crate::world) fn evict_spot(&mut self, spot: ParkingSpot) {
        let Some(used) = self.parking.occupied_mut(spot) else {
            return;
        };
        if std::mem::take(used) == 0 {
            return;
        }
        for parked in &mut self.parking.parked_at {
            if *parked == Some(spot) {
                *parked = None;
            }
        }
        self.parking.activity_changed();
    }

    /// Assigns off-street stalls to newly registered building `b` from the current policy and
    /// its spare lot area (surface-parked zones cannot exceed what fits on their lot).
    pub(in crate::world) fn assign_building_stalls(
        &mut self,
        b: BuildingId,
        units: u32,
        spare_lot_m2: Option<f32>,
    ) {
        self.parking.ensure_buildings(b as usize + 1);
        let zone = self.buildings.zone[b as usize];
        self.parking.building_stalls[b as usize] =
            building_stalls_for(zone, units, self.parking.policy, spare_lot_m2);
    }

    /// Populates default off-street stalls when loading a pre-v32 save.
    pub(in crate::world) fn populate_legacy_stalls(&mut self) {
        self.parking.ensure_buildings(self.buildings.active.len());
        let policy = self.parking.policy;
        for b in 0..self.buildings.active.len() {
            if !self.buildings.active[b] {
                continue;
            }
            let zone = self.buildings.zone[b];
            let units = self
                .residents
                .jobs
                .get(b)
                .copied()
                .filter(|&j| j > 0)
                .unwrap_or_else(|| {
                    self.homes
                        .building
                        .iter()
                        .filter(|&&hb| hb == b as u32)
                        .count()
                        .max(1) as u32
                });
            let lot = self.buildings.lot[b];
            let spare =
                (lot != crate::building::NO_LOT && self.lots.active[lot as usize]).then(|| {
                    let lot_a = crate::poly::area(&crate::poly::ring(
                        self.lots.outline(lot).iter().copied(),
                    ))
                    .abs();
                    let fp_a = crate::poly::area(&crate::poly::ring(
                        self.buildings.footprint(b as u32).iter().copied(),
                    ))
                    .abs();
                    (lot_a - fp_a).max(0.0)
                });
            self.parking.building_stalls[b] = building_stalls_for(zone, units, policy, spare);
        }
    }
}
