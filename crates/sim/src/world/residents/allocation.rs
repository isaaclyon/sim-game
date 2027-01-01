use super::super::World;
use crate::building::{BuildingId, townhouse_floors};
use crate::citizen::{CitizenId, HomeId, Traits, household_size, traits};
use crate::clock::clock_at;
use crate::road::NodeId;
use crate::world::outings::{Purpose, Want};
use crate::zone::Zone;
use std::cmp::Reverse;

/// Height of the shops under flats, metres; the flats' floors are 3 m (ADR 0067).
pub(crate) const SHOP_STOREY: f32 = 4.0;
/// Ground floor per job under flats, square metres.
const MIXED_JOB_M2: f32 = 40.0;
/// Ground floor of one townhouse, and floor area per person there: stairs take part of each
/// narrow floor (ADR 0076). Square metres.
const HOUSE_FLOOR_M2: f32 = 80.0;
const TOWNHOUSE_PERSON_M2: f32 = 30.0;

/// Employment capacity, not physical attendance. Low shops staff their ground-floor trade;
/// stores and offices use all floors, while industrial height never implies extra job floors.
fn job_capacity(zone: Zone, area: f32, height: f32) -> u32 {
    match zone {
        Zone::CommercialLow => (area / 25.0).floor().max(2.0) as u32,
        Zone::CommercialHigh | Zone::Office => {
            (area * (height / 4.0).floor() / 30.0).floor().max(1.0) as u32
        }
        // Entrances, stairs and stores take part of the ground floor.
        Zone::Mixed => (area / MIXED_JOB_M2).floor().max(2.0) as u32,
        Zone::IndustrialLow => (area / 30.0).floor().max(5.0) as u32,
        Zone::IndustrialHigh => (area / 10.0).floor().max(10.0) as u32,
        _ => 0,
    }
}

/// Homes, people per home and jobs a building of this use, footprint area and height has.
pub(in crate::world) struct Capacity {
    pub homes: u32,
    pub home_size: u8,
    pub jobs: u32,
}

pub(in crate::world) fn capacity(zone: Zone, area: f32, height: f32) -> Capacity {
    capacity_with_policy(
        zone,
        area,
        height,
        crate::world::ParkingPolicy {
            res: 0,
            com: 0,
            off: 0,
            ind: 0,
            curb_fee: 0,
            garage_fee: 0,
        },
    )
}

pub(in crate::world) fn capacity_with_policy(
    zone: Zone,
    area: f32,
    height: f32,
    policy: crate::world::ParkingPolicy,
) -> Capacity {
    let keep = crate::world::parking::structured_parking_factor(zone, policy);
    let mut c = Capacity {
        homes: 0,
        home_size: 0,
        jobs: if zone == Zone::Office {
            ((job_capacity(zone, area, height) as f32) * keep)
                .floor()
                .max(1.0) as u32
        } else if zone == Zone::Mixed {
            let shop_keep = crate::world::parking::structured_shop_factor(policy);
            ((job_capacity(zone, area, height) as f32) * shop_keep)
                .floor()
                .max(1.0) as u32
        } else {
            job_capacity(zone, area, height)
        },
    };
    if zone == Zone::Townhouse {
        // Three floors are one family's house, four are two homes of two floors each. A building
        // as wide as several houses has that many side by side. Required tuck-under parking eats
        // usable living area (ADR 0097).
        let floors = townhouse_floors(height);
        let across = (area / HOUSE_FLOOR_M2).round().max(1.0);
        let raw_homes = across * (floors / 2).max(1) as f32;
        c.homes = (raw_homes * keep).floor().max(1.0) as u32;
        let each = area * floors as f32 * keep / c.homes as f32;
        c.home_size = (each / TOWNHOUSE_PERSON_M2).floor().clamp(2.0, 7.0) as u8;
    } else if zone.is_home() {
        let shop = if zone == Zone::Mixed {
            SHOP_STOREY
        } else {
            0.0
        };
        let usable = area * ((height - shop) / 3.0).floor().max(1.0) * keep;
        c.homes = match zone {
            Zone::ResidentialLow => 1,
            Zone::Plex => (usable / 85.0).round().clamp(2.0, 4.0) as u32,
            _ => (usable / 80.0).floor().max(1.0) as u32,
        };
        c.home_size = (usable / c.homes as f32 / 25.0).floor().clamp(2.0, 7.0) as u8;
    }
    c
}

/// Footprint area of a ring, square metres.
pub(in crate::world) fn ring_area(ring: &[crate::geometry::Point]) -> f32 {
    crate::poly::area(&crate::poly::ring(ring.iter().copied())).abs()
}

impl World {
    /// Original use is retained on repaint; only new assignments are blocked. The closing
    /// flag (ADR 0023) is a cheap first test; the zone and access tests remain authoritative.
    pub fn building_accepts_assignments(&self, b: BuildingId) -> bool {
        let i = b as usize;
        self.buildings.active.get(i) == Some(&true)
            && !self.building_closing(b)
            && !self.under_construction(b)
            && (self.buildings.zone[i].is_service()
                || (self.lots.zone(self.buildings.lot[i], &self.zones))
                    .keeps(self.buildings.zone[i]))
            && self.building_node(b).is_some()
    }

    pub(in crate::world) fn building_node(&self, b: BuildingId) -> Option<NodeId> {
        let i = b as usize;
        if self.buildings.active.get(i) != Some(&true) {
            return None;
        }
        let (road, front) = self.building_access(b)?;
        let lane = road as usize * 2;
        let (a, z) = (self.roads.lane_from[lane], self.roads.lane_to[lane]);
        let distance = |n: NodeId| {
            (self.roads.node_x[n as usize] - front.0).hypot(self.roads.node_y[n as usize] - front.1)
        };
        Some(if distance(a) <= distance(z) { a } else { z })
    }

    /// The active road building `b` fronts and its front point: its lot's, or for a school,
    /// which stands on no lot, its door (ADR 0055). `None` without access.
    pub(in crate::world) fn building_access(
        &self,
        b: BuildingId,
    ) -> Option<(crate::road::RoadId, crate::geometry::Point)> {
        let l = self.buildings.lot[b as usize];
        if l == crate::building::NO_LOT {
            return self.school_access(b).or_else(|| self.park_access(b));
        }
        let l = l as usize;
        let road = self.lots.road[l];
        (self.lots.active[l] && self.roads.is_road_active(road))
            .then(|| (road, (self.lots.front_x[l], self.lots.front_y[l])))
    }

    /// Building `b`'s front point whether or not its road still stands.
    pub(in crate::world) fn building_front(&self, b: BuildingId) -> crate::geometry::Point {
        let l = self.buildings.lot[b as usize];
        if l != crate::building::NO_LOT {
            return (self.lots.front_x[l as usize], self.lots.front_y[l as usize]);
        }
        let ring = self.buildings.footprint(b);
        ((ring[0].0 + ring[1].0) / 2.0, (ring[0].1 + ring[1].1) / 2.0)
    }

    pub(in crate::world) fn register_buildings(&mut self) {
        for b in self.residents.registered..self.buildings.active.len() {
            let area = ring_area(self.buildings.footprint(b as u32));
            let Capacity {
                homes,
                home_size: capacity,
                jobs,
            } = capacity_with_policy(
                self.buildings.zone[b],
                area,
                self.buildings.height[b],
                self.parking.policy,
            );
            // A school's jobs are its teachers (ADR 0055), not a matter of floor area.
            let jobs = match self.schools.of_building(b as u32) {
                Some(s) => self.schools.teachers(s),
                None => jobs,
            };
            self.residents.jobs.push(jobs);
            self.residents.workers.push(0);
            let lot = self.buildings.lot[b];
            let spare_lot = (lot != crate::building::NO_LOT && self.lots.active[lot as usize])
                .then(|| (ring_area(self.lots.outline(lot)) - area).max(0.0));
            self.assign_building_stalls(b as u32, homes.max(jobs).max(1), spare_lot);
            if self.buildings.active[b] {
                for _ in 0..homes {
                    self.homes.building.push(b as u32);
                    self.homes.capacity.push(capacity);
                    self.homes.household.push(None);
                }
                if !self.under_construction(b as u32) {
                    self.offer_homes(b as u32);
                }
            }
        }
        let first = self.residents.registered;
        self.residents.registered = self.buildings.active.len();
        for b in first..self.residents.registered {
            self.count_supply(b as BuildingId);
        }
    }

    /// Lets people move into building `b`, new and empty.
    pub(in crate::world) fn offer_homes(&mut self, b: BuildingId) {
        for h in self.homes_of(b) {
            let h = h as u32;
            if !self.building_closing(b) {
                self.residents.vacant.insert(h);
            }
            let mut delay = 5 + self.residents.rng.below(41);
            if self.first_families_drive() {
                delay /= 5; // Driving here takes long enough.
            }
            let at = self.totals.tick + self.secs_to_ticks(delay as f32);
            self.residents.arrivals.push(Reverse((at, h)));
        }
    }

    pub(in crate::world) fn admit_households(&mut self) {
        for _ in 0..32 {
            let Some(&Reverse((at, home))) = self.residents.arrivals.peek() else {
                break;
            };
            if at > self.totals.tick {
                break;
            }
            self.residents.arrivals.pop();
            let h = home as usize;
            let b = self.homes.building[h];
            // A family on its way asks again itself if it fails.
            if self.homes.household[h].is_some()
                || !self.buildings.active[b as usize]
                || self.outside.expects(home)
            {
                continue;
            }
            if !self.building_fills_vacancies(b) {
                self.residents
                    .arrivals
                    .push(Reverse((self.totals.tick + self.secs_to_ticks(30.0), home)));
                continue;
            }
            // Grown children of the town come first (ADR 0054).
            if self.move_in_grown_child(home) {
                continue;
            }
            // Everyone else comes by the road from outside, in a town that has one (ADR 0104).
            if let Some(again) = self.send_for_household(home) {
                if again > 0.0 {
                    let at = self.totals.tick + self.secs_to_ticks(again);
                    self.residents.arrivals.push(Reverse((at, home)));
                }
                continue;
            }
            self.settle_household(home);
        }
    }

    /// A household from outside the town moves into vacant `home`.
    pub(in crate::world) fn settle_household(&mut self, home: HomeId) {
        let h = home as usize;
        let household = self.found_household(home);
        let size = household_size(self.homes.capacity[h], &mut self.residents.rng);
        for k in 0..size {
            self.arrive_member(household, self.homes.building[h], k == 0);
        }
    }

    /// Works out who can get where, on foot and by car there and back. Rebuild only after
    /// topology changes, so nearby disconnected employers cannot starve reachable ones.
    pub(in crate::world) fn refresh_resident_connectivity(&mut self) {
        let nodes = self.roads.node_count();
        if self.residents.connectivity_version == Some(self.roads.version)
            && self.residents.walk_component.len() == nodes
        {
            return;
        }
        self.residents.walk_component = self.roads.walk_components();
        self.residents.component = self.roads.drive_components();
        self.residents.connectivity_version = Some(self.roads.version);
    }

    /// Whether roads join two nodes but one-way or pedestrian streets keep a car from driving there and back
    /// (ADR 0066).
    pub(in crate::world) fn only_on_foot(&mut self, from: NodeId, to: NodeId) -> bool {
        self.refresh_resident_connectivity();
        let r = &self.residents;
        let (from, to) = (from as usize, to as usize);
        r.walk_component[from] == r.walk_component[to] && r.component[from] != r.component[to]
    }

    /// Seeded distance preference among reachable options. No route searches for assignments.
    /// Without a car at hand, only options within walking reach count (ADR 0026).
    pub(in crate::world) fn choose_destination(
        &mut self,
        c: CitizenId,
        want: Want,
    ) -> Option<BuildingId> {
        let job = matches!(want, Want::Job);
        let origin = if job {
            self.home_building(c)
        } else {
            self.citizens.location[c as usize]
        };
        let from = self.building_node(origin)?;
        let reach = self.walk_reach(c, job);
        self.refresh_resident_connectivity();
        // A car owner at home still walks to what is near enough.
        let near = (reach.is_none() && origin == self.home_building(c))
            .then_some(self.citizens.walk_limit[c as usize]);
        // Without a car, a bus widens the search to wherever it goes (ADR 0069), but not for
        // someone out by bike, who rides it home.
        let biked = origin != self.home_building(c) && self.citizens.bike_out[c as usize];
        let stops = match reach {
            Some(_) if !biked => self.stops_near(origin),
            _ => Vec::new(),
        };
        let station = (!biked).then(|| self.station_by(origin)).flatten();
        let full = if job { Vec::new() } else { self.full_parks() };
        let traits = Traits::of(self.cfg.seed, c);
        let (scale, temp, salt, epoch) = match want {
            Want::Job => (
                traits.commute_scale(),
                0.35,
                traits::JOB_CHOICE_SALT,
                u64::from(clock_at(self.totals.tick, self.cfg.dt).day),
            ),
            Want::Outing { .. } => (
                traits.outing_scale(),
                0.45,
                traits::OUTING_CHOICE_SALT,
                // One per-decision epoch keeps candidate evaluation order-independent while
                // allowing repeated outings by the same citizen to vary naturally.
                self.residents.rng.next_u64(),
            ),
        };
        let mut best: Option<(f32, BuildingId)> = None;
        for b in 0..self.residents.registered {
            let appeal = match want {
                Want::Job => f32::from(
                    self.residents.workers[b] < self.residents.jobs[b]
                        && self.qualifies(c, self.buildings.zone[b])
                        && self.building_powered(b as u32)
                        && self.building_watered(b as u32),
                ),
                Want::Outing {
                    purpose,
                    at,
                    within,
                } => {
                    let b = b as u32;
                    if b == origin
                        || purpose == Purpose::Lunch && b == self.home_building(c)
                        || within.is_finite() && self.front_distance(origin, b) > within
                        || !self.near_enough(c, origin, b)
                        || full.contains(&b)
                    {
                        0.0
                    } else {
                        self.appeal(b, purpose, at)
                    }
                }
            };
            if appeal <= 0.0
                || !self.building_accepts_assignments(b as u32)
                || reach.is_some_and(|r| {
                    !self.walkable(origin, b as u32, r)
                        && !self.rideable(c, origin, b as u32)
                        && !self.bus_serves(&stops, b as u32)
                        && !self.train_serves(station, b as u32)
                })
            {
                continue;
            }
            let to = self.building_node(b as u32).unwrap();
            let r = &self.residents;
            let joined = |of: &[u32]| of[from as usize] == of[to as usize];
            let reached = match reach {
                Some(_) => joined(&r.walk_component),
                None => {
                    joined(&r.component)
                        || joined(&r.walk_component)
                            && near.is_some_and(|n| self.walkable(origin, b as u32, n))
                }
            };
            // A train also goes where no road does (ADR 0120).
            let reached = reached || self.train_serves(station, b as u32);
            if reached && job && self.farms.family_job(origin, b as u32) {
                return Some(b as u32);
            }
            if !reached {
                continue;
            }
            let distance = (self.roads.node_x[from as usize] - self.roads.node_x[to as usize])
                .hypot(self.roads.node_y[from as usize] - self.roads.node_y[to as usize]);
            let utility = appeal.ln() - (distance / scale + 120.0).ln()
                + temp * traits.gumbel(salt, b as u64, epoch);
            if best.is_none_or(|(old, _)| utility > old) {
                best = Some((utility, b as u32));
            }
        }
        best.map(|(_, b)| b)
    }
}

#[cfg(test)]
mod capacity_tests {
    use super::{Zone, job_capacity};

    #[test]
    fn low_shops_do_not_staff_every_upper_floor_as_retail() {
        // A compact 200 m² shop needs a small team, not just two employees.
        assert_eq!(job_capacity(Zone::CommercialLow, 200.0, 4.0), 8);
        assert_eq!(job_capacity(Zone::CommercialLow, 200.0, 8.0), 8);
        assert_eq!(job_capacity(Zone::CommercialLow, 130.0, 4.0), 5);
        assert_eq!(job_capacity(Zone::CommercialLow, 256.0, 4.0), 10);
        // Older, larger footprints still scale by ground floor, never upper floors.
        assert_eq!(job_capacity(Zone::CommercialLow, 810.0, 8.0), 32);
        assert_eq!(job_capacity(Zone::CommercialLow, 810.0, 4.0), 32);
        assert_eq!(job_capacity(Zone::CommercialLow, 40.0, 4.0), 2);
        // Dense commerce retains multi-floor capacity rather than becoming corner shops.
        assert_eq!(job_capacity(Zone::CommercialHigh, 810.0, 16.0), 108);
    }

    #[test]
    fn small_industry_has_a_team_and_large_halls_still_scale_by_area() {
        assert_eq!(job_capacity(Zone::IndustrialLow, 45.0, 4.0), 5);
        assert_eq!(job_capacity(Zone::IndustrialHigh, 15.0, 6.0), 10);
        assert_eq!(job_capacity(Zone::IndustrialLow, 900.0, 8.0), 30);
        assert_eq!(job_capacity(Zone::IndustrialHigh, 900.0, 12.0), 90);
        assert_eq!(job_capacity(Zone::IndustrialHigh, 900.0, 20.0), 90);
        assert_eq!(job_capacity(Zone::ResidentialLow, 100.0, 6.0), 0);
    }
}
