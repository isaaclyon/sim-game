//! Parking capacity derivation: on-street curbs, off-street building stalls and lot aprons (ADR 0097).
use super::{ParkingPolicy, ParkingSpot};
use crate::building::BuildingId;
use crate::road::{LaneId, RoadId};
use crate::world::{Command, World};
use crate::zone::Zone;

/// Length of one parallel on-street parking stall, metres.
pub(super) const CURB_STALL_M: f32 = 6.0;
/// Kerb kept clear each way of a crosswalk's middle and of a bus stop on that side, metres.
const CLEAR_CROSSING_M: f32 = 4.0;
const CLEAR_STOP_M: f32 = 7.0;
/// Kerb kept clear before where people cross at a junction, metres.
const CLEAR_JUNCTION_M: f32 = 2.0;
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

/// Whether `cmd` can add or remove a crosswalk or bus stop, which keep the kerb clear.
pub(in crate::world) fn moves_kerbs(cmd: &Command) -> bool {
    matches!(
        cmd,
        Command::PlaceCrosswalk { .. }
            | Command::PlaceStop { .. }
            | Command::StartLoop { .. }
            | Command::DeleteRoad { .. }
            | Command::Undo
            | Command::Redo
    )
}

impl World {
    /// How far along `lane` the middle of each stall at its kerb is, metres: none near junctions,
    /// crosswalks or the lane's bus stops.
    pub(super) fn curb_spots(&self, lane: LaneId) -> Vec<f32> {
        let net = &self.roads;
        let mut spots = Vec::new();
        if !net.is_road_active(lane / 2) || !net.side(lane).parking {
            return spots;
        }
        let len = net.lane_len[lane as usize];
        let clear = |mouth: f32| mouth.max(6.0) + CLEAR_JUNCTION_M;
        let along = |at: f32| if lane.is_multiple_of(2) { at } else { len - at };
        let mut gaps: Vec<(f32, f32)> = (self.crosswalks.on(lane / 2))
            .map(|at| (along(at), CLEAR_CROSSING_M))
            .chain((self.transit.stops_beside(net, lane)).map(|at| (along(at), CLEAR_STOP_M)))
            .collect();
        gaps.push((len, clear(net.mouth(lane))));
        gaps.sort_by(|a, b| (a.0 - a.1).total_cmp(&(b.0 - b.1)));
        let mut from = clear(net.mouth_before(lane));
        for (at, reach) in gaps {
            let room = at - reach - from;
            let n = (room / CURB_STALL_M).max(0.0) as usize;
            let spare = room - n as f32 * CURB_STALL_M;
            spots.extend((0..n).map(|k| from + spare / 2.0 + (k as f32 + 0.5) * CURB_STALL_M));
            from = from.max(at + reach);
        }
        spots
    }

    /// Recomputes every road's on-street curb parking capacity from road strips, junction mouths,
    /// crosswalks and bus stops, and reconciles parked cars whose spot disappeared.
    pub(in crate::world) fn sync_parking_curbs(&mut self) {
        let road_count = self.roads.road_count();
        self.parking.curb_stalls.resize(road_count, [0, 0]);
        self.parking.curb_used.resize(road_count, [0, 0]);
        self.parking.curb_cruise.resize(road_count, 0.0);

        for r in 0..road_count {
            let road = r as RoadId;
            if !self.roads.is_road_active(road) {
                self.parking.curb_stalls[r] = [0, 0];
                continue;
            }
            for side in 0..2 {
                let stalls = self.curb_spots(road * 2 + side as u32).len();
                self.parking.curb_stalls[r][side] = stalls.min(usize::from(u16::MAX)) as u16;
            }
        }
        self.rebuild_parking_counts();
    }

    /// Rebuilds all derived occupancy counters from `parked_at` and evicts any car whose building,
    /// road curb or garage is no longer active or no longer has parking.
    pub(in crate::world) fn rebuild_parking_counts(&mut self) {
        self.parking
            .building_used
            .resize(self.buildings.active.len(), 0);
        self.parking.building_used.fill(0);
        for u in &mut self.parking.curb_used {
            *u = [0, 0];
        }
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
                    let s = usize::from(side & 1);
                    self.roads.is_road_active(r)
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
                self.inc_spot(spot);
            } else {
                self.parking.parked_at[c] = None;
                self.parking.walk_to_car[c] = false;
            }
        }
    }

    pub(super) fn inc_spot(&mut self, spot: ParkingSpot) {
        match spot {
            ParkingSpot::Building(b) => {
                let i = b as usize;
                if i < self.parking.building_used.len() {
                    self.parking.building_used[i] = self.parking.building_used[i].saturating_add(1);
                }
            }
            ParkingSpot::Road(r, side) => {
                let i = r as usize;
                let s = usize::from(side & 1);
                if i < self.parking.curb_used.len() {
                    self.parking.curb_used[i][s] = self.parking.curb_used[i][s].saturating_add(1);
                }
            }
            ParkingSpot::Garage(g) => {
                let i = g as usize;
                if i < self.parking.garage_used.len() {
                    self.parking.garage_used[i] = self.parking.garage_used[i].saturating_add(1);
                }
            }
        }
    }

    pub(super) fn dec_spot(&mut self, spot: ParkingSpot) {
        match spot {
            ParkingSpot::Building(b) => {
                let i = b as usize;
                if i < self.parking.building_used.len() {
                    self.parking.building_used[i] = self.parking.building_used[i].saturating_sub(1);
                }
            }
            ParkingSpot::Road(r, side) => {
                let i = r as usize;
                let s = usize::from(side & 1);
                if i < self.parking.curb_used.len() {
                    self.parking.curb_used[i][s] = self.parking.curb_used[i][s].saturating_sub(1);
                }
            }
            ParkingSpot::Garage(g) => {
                let i = g as usize;
                if i < self.parking.garage_used.len() {
                    self.parking.garage_used[i] = self.parking.garage_used[i].saturating_sub(1);
                }
            }
        }
    }

    /// Removes every car parked at `spot` (used when a building or garage is demolished).
    pub(in crate::world) fn evict_spot(&mut self, spot: ParkingSpot) {
        for c in 0..self.parking.parked_at.len() {
            if self.parking.parked_at[c] == Some(spot) {
                self.parking.parked_at[c] = None;
                self.parking.walk_to_car[c] = false;
                self.dec_spot(spot);
            }
        }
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
