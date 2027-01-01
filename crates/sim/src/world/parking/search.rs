//! Parking spot search, park-and-walk legs, visible cruising and mode-choice costs (ADR 0097).
use std::collections::{BTreeMap, VecDeque};

use super::ParkingSpot;
use crate::agents::{AgentId, AgentState};
use crate::building::BuildingId;
use crate::citizen::{Activity, CAR_OWNERSHIP_PERCENT, CitizenId, Education, Traits, traits};
use crate::clock::{CLOCK_SECONDS_PER_SIM_SECOND, clock_at};
use crate::geometry::Point;
use crate::road::{LaneId, NodeId};
use crate::world::World;
use crate::world::walking::Door;

/// Maximum road legs a car visibly cruises before taking overflow parking.
const MAX_CRUISE_LEGS: u8 = 3;
/// Gumbel utility temperature (seconds) for soft parking-spot choice.
const PARK_NOISE_S: f32 = 6.0;
/// Maximum nodes explored during a nearby parking search.
const MAX_SEARCH_NODES: usize = 48;
/// Car ownership chance (%) in car-lite neighbourhoods with scarce home parking + transit/shops.
const CAR_LITE_OWNERSHIP_PERCENT: u32 = 35;

/// Someone looking for somewhere to park.
pub(super) struct Parker {
    pub traits: Traits,
    pub walk_speed: f32,
    pub schooling: Education,
}

/// Deterministic walking-distance tolerance from a parking spot to a destination (100–350 m).
pub(super) fn walk_tolerance(seed: u64, c: CitizenId) -> f32 {
    Traits::of(seed, c).parking_walk_m()
}

/// Stable option ID for a parking spot, used to key deterministic choice noise.
fn spot_key(spot: ParkingSpot) -> u64 {
    match spot {
        ParkingSpot::Building(b) => (1 << 40) | u64::from(b),
        ParkingSpot::Road(r, side) => (2 << 40) | (u64::from(r) << 1) | u64::from(side),
        ParkingSpot::Garage(g) => (3 << 40) | u64::from(g),
    }
}

impl World {
    pub(in crate::world) fn park_car(&mut self, c: CitizenId, spot: ParkingSpot) {
        self.parking.occupy(c as usize, spot);
        self.take_parking_fee(spot);
    }

    pub(super) fn take_parking_fee(&mut self, spot: ParkingSpot) {
        let fee = match spot {
            ParkingSpot::Building(_) => 0,
            ParkingSpot::Road(_, _) => i64::from(self.parking.policy.curb_fee),
            ParkingSpot::Garage(_) => i64::from(self.parking.policy.garage_fee),
        };
        if fee > 0 {
            let cents = fee * 100;
            self.parking.fee_window_cents += cents;
            self.credit_cents(cents);
        }
    }

    /// Parks a newly arrived (or moved-in) car owner at their home building's off-street stall,
    /// or on the curb / nearby garage if home off-street parking is full (no fee charged on move-in).
    pub(in crate::world) fn park_at_home(&mut self, c: CitizenId, home: BuildingId) {
        if !self.citizens.owns_car[c as usize] {
            return;
        }
        let Some(node) = self.building_node(home) else {
            return;
        };
        let max_walk = walk_tolerance(self.cfg.seed, c);
        if let Some(spot) = self.find_parking_spot(c, home, node, max_walk) {
            self.parking.occupy(c as usize, spot);
        }
    }

    pub(in crate::world) fn unpark_car(&mut self, c: CitizenId) {
        self.parking.vacate(c as usize);
    }

    pub(in crate::world) fn clear_citizen_parking(&mut self, c: CitizenId) {
        self.unpark_car(c);
        self.parking.cancel_journey(c);
        if let Some(struggled) = self.parking.struggled.get_mut(c as usize) {
            *struggled = false;
        }
    }

    /// Door point for a `ParkingSpot` (for park-and-walk legs).
    pub(super) fn spot_door(&self, spot: ParkingSpot) -> Option<Door> {
        match spot {
            ParkingSpot::Building(b) => self.door(b),
            ParkingSpot::Garage(g) => self.parking.garage_doors.get(g as usize).copied().flatten(),
            ParkingSpot::Road(r, _) => {
                if !self.roads.is_road_active(r) {
                    return None;
                }
                let lane = r as usize * 2;
                let mid = self.roads.lane_len[lane] * 0.5;
                Some(self.road_door(r, mid))
            }
        }
    }

    /// Finds the best available parking spot for citizen `c` arriving near `at_node` bound for
    /// `dest`, searching within `max_walk` metres of `dest`.
    fn find_parking_spot(
        &mut self,
        c: CitizenId,
        dest: BuildingId,
        at_node: NodeId,
        max_walk: f32,
    ) -> Option<ParkingSpot> {
        let who = Parker {
            traits: Traits::of(self.cfg.seed, c),
            walk_speed: self.citizens.walk_speed[c as usize].max(1.0),
            schooling: self.citizens.education[c as usize],
        };
        self.spot_for(&who, dest, at_node, max_walk)
    }

    /// The same for anybody with a car.
    pub(super) fn spot_for(
        &mut self,
        who: &Parker,
        dest: BuildingId,
        at_node: NodeId,
        max_walk: f32,
    ) -> Option<ParkingSpot> {
        let b = dest as usize;
        // 1. Destination building's own off-street stalls (free, zero walk).
        if b < self.parking.building_stalls.len()
            && self.parking.building_used[b] < self.parking.building_stalls[b]
        {
            return Some(ParkingSpot::Building(dest));
        }

        self.refresh_resident_connectivity();
        let districts = &self.residents.component;
        let dest_pt = self.building_front(dest);
        let Parker {
            traits, walk_speed, ..
        } = *who;
        let fee_per_dollar = traits.dollar_s(who.schooling);
        let curb_fee_s = f32::from(self.parking.policy.curb_fee) * fee_per_dollar;
        let garage_fee_s = f32::from(self.parking.policy.garage_fee) * fee_per_dollar;
        let day = u64::from(clock_at(self.totals.tick, self.cfg.dt).day);

        let mut best: Option<(f32, ParkingSpot)> = None;
        let mut consider = |spot: ParkingSpot, pt: Point, fee_s: f32| {
            let d = (pt.0 - dest_pt.0).hypot(pt.1 - dest_pt.1);
            if d > max_walk {
                return;
            }
            // A footpath or a short distance across the river isn't a return trip by car.
            let Some((node, _, _)) = self.spot_door(spot) else {
                return;
            };
            if districts[node as usize] != districts[at_node as usize] {
                return;
            }
            let noise = PARK_NOISE_S * traits.gumbel(traits::PARK_CHOICE_SALT, spot_key(spot), day);
            let score = d * 1.25 / walk_speed + fee_s - noise;
            if best.is_none_or(|(b_score, _)| score < b_score) {
                best = Some((score, spot));
            }
        };

        // 2. Check destination's own road curbs first.
        if let Some((road, _)) = self.building_access(dest) {
            let r = road as usize;
            if r < self.parking.curb_stalls.len() {
                for side in 0..2u8 {
                    let s = usize::from(side);
                    if self.parking.curb_used[r][s] < self.parking.curb_stalls[r][s] {
                        consider(ParkingSpot::Road(road, side), dest_pt, curb_fee_s);
                    }
                }
            }
        }

        // 3. Check nearby public garages within straight-line walk reach.
        for g in self.parking.active_garages() {
            if self.parking.garage_used[g] < self.parking.garage_kind[g].stalls() {
                let pt = self.parking.garage_centre[g];
                consider(ParkingSpot::Garage(g as u32), pt, garage_fee_s);
            }
        }

        // 4. Small deterministic BFS along nearby roads for on-street curb parking.
        let mut seen: BTreeMap<NodeId, f32> = BTreeMap::new();
        let mut queue: VecDeque<(NodeId, f32)> = VecDeque::new();
        seen.insert(at_node, 0.0);
        queue.push_back((at_node, 0.0));
        let mut expanded = 0;
        while let Some((node, dist)) = queue.pop_front() {
            if expanded >= MAX_SEARCH_NODES {
                break;
            }
            expanded += 1;
            for &lane in self.roads.out_lanes(node) {
                let road = lane / 2;
                let r = road as usize;
                let len = self.roads.lane_len[lane as usize];
                if r < self.parking.curb_stalls.len() {
                    let mid = self.roads.lane_point(road * 2, len * 0.5, 0.0);
                    for side in 0..2u8 {
                        let s = usize::from(side);
                        if self.parking.curb_used[r][s] < self.parking.curb_stalls[r][s] {
                            consider(ParkingSpot::Road(road, side), mid, curb_fee_s);
                        }
                    }
                }
                let next_dist = dist + len;
                if next_dist <= max_walk * 1.4 {
                    let to = self.roads.lane_to[lane as usize];
                    if seen.get(&to).is_none_or(|&prev| next_dist < prev) {
                        seen.insert(to, next_dist);
                        queue.push_back((to, next_dist));
                    }
                }
            }
        }

        best.map(|(_, spot)| spot)
    }

    /// Picks a nearby drivable outgoing lane from `node` to visibly cruise for parking.
    fn pick_cruise_lane(
        &mut self,
        c: CitizenId,
        node: NodeId,
        last_lane: LaneId,
    ) -> Option<LaneId> {
        self.refresh_resident_connectivity();
        let districts = &self.residents.component;
        let net = &self.roads;
        let back = last_lane ^ 1;
        let candidates = net.out_lanes(node).iter().copied().filter(|&l| {
            l != back
                && net.drives(l)
                && districts[net.lane_to[l as usize] as usize] == districts[node as usize]
        });
        // Count and pick in the same lane order, without allocating two lists at every corner.
        let parking = |&lane: &LaneId| self.parking.curb_stalls[(lane / 2) as usize] != [0; 2];
        let prefer = candidates.clone().any(|l| parking(&l));
        let mut pool = candidates.filter(|l| !prefer || parking(l));
        let count = pool.clone().count();
        if count == 0 {
            return (net.drives(back) && net.lane_from[back as usize] == node).then_some(back);
        }
        let draw = traits::moment_draw(self.cfg.seed, c, traits::CRUISE_SALT, self.totals.tick);
        pool.nth(draw as usize % count)
    }

    /// Called when a citizen's car finishes its route in `finish_trip`.
    /// Returns `true` if the agent is now cruising or walking from a parked car (do not call
    /// `citizen_arrived` yet).
    pub(in crate::world) fn park_or_cruise(&mut self, agent: AgentId, c: CitizenId) -> bool {
        let i = c as usize;
        if !self.citizens.car_out[i] || self.citizens.activity[i] == Activity::SchoolRun {
            return false;
        }
        let Some(dest) = self.citizens.destination[i] else {
            return false;
        };
        // Side lanes already stop and park right at the door (ADR 0093).
        if self.side_door(dest).is_some() {
            return false;
        }
        self.parking.ensure_citizen(i + 1);
        let a = agent as usize;
        let at_node = self.agents.node[a];
        let cruise_n = self.parking.cruising[i];
        let base_tol = walk_tolerance(self.cfg.seed, c);
        let tol = if cruise_n > 0 {
            base_tol * 1.5
        } else {
            base_tol
        };

        if let Some(spot) = self.find_parking_spot(c, dest, at_node, tol) {
            self.parking.cruising[i] = 0;
            self.parking.struggled[i] = cruise_n > 0;
            self.park_car(c, spot);
            if spot == ParkingSpot::Building(dest) {
                return false;
            }
            // Park-and-walk final leg from spot to dest.
            if let (Some(from), Some(to)) = (self.spot_door(spot), self.door(dest))
                && self.launch_parking_walk(agent, c, from, to)
            {
                self.parking.walk_from_car[i] = true;
                return true;
            }
            return false;
        }

        // No stall found: record cruising pressure on this road.
        self.parking.activity_changed();
        let last_lane = self.agents.lane[a];
        let r = (last_lane / 2) as usize;
        if r < self.parking.curb_cruise.len() {
            self.parking.curb_cruise[r] = (self.parking.curb_cruise[r] + 0.35).min(4.0);
        }

        if cruise_n < MAX_CRUISE_LEGS
            && let Some(next_lane) = self.pick_cruise_lane(c, at_node, last_lane)
        {
            self.parking.cruising[i] = cruise_n + 1;
            self.agents.path[a].clear();
            self.agents.path[a].push(next_lane);
            self.agents.path_idx[a] = 0;
            self.agents.dest[a] = self.roads.lane_to[next_lane as usize];
            self.agents.state[a] = AgentState::Entering;
            self.agents.cleared[a] = false;
            self.agents.stuck_ticks[a] = 0;
            self.entering.push(agent);
            return true;
        }

        // Gave up after cruising: overflow so nobody is permanently stranded.
        self.parking.cruising[i] = 0;
        self.parking.struggled[i] = true;
        false
    }

    /// If the car is parked elsewhere, walk to it before driving.
    pub(in crate::world) fn maybe_walk_to_car(&mut self, agent: AgentId, c: CitizenId) -> bool {
        let i = c as usize;
        let loc = self.citizens.location[i];
        if let Some(&Some(spot)) = self.parking.parked_at.get(i)
            && spot != ParkingSpot::Building(loc)
            && let (Some(from), Some(to)) = (self.door(loc), self.spot_door(spot))
            // An edit can cut off an occupied stall without removing its street.
            && !self.only_on_foot(from.0, to.0)
            && self.launch_parking_walk(agent, c, from, to)
        {
            self.parking.walk_to_car[i] = true;
            return true;
        }
        false
    }

    pub(in crate::world) fn parked_node(&self, c: CitizenId) -> Option<NodeId> {
        self.spot_door(self.parking.parked_at[c as usize]?)
            .map(|d| d.0)
    }

    /// Wait for a route from the car before releasing its stall. Even if an edit took the
    /// stall away, this walk isn't a completed trip: the path queue will retry it.
    pub(in crate::world) fn reached_parked_car(&mut self, agent: AgentId, c: CitizenId) -> bool {
        let i = c as usize;
        if self.parking.walk_to_car.get(i) == Some(&true) {
            self.agents.state[agent as usize] = AgentState::AwaitingPath;
            self.path_queue.push_back(agent);
            return true;
        }
        if let Some(walk) = self.parking.walk_from_car.get_mut(i) {
            *walk = false;
        }
        false
    }

    /// Launches a short foot leg between two doors for park-and-walk.
    fn launch_parking_walk(&mut self, agent: AgentId, c: CitizenId, from: Door, to: Door) -> bool {
        if self
            .start_walk_leg(agent, Some(c), from, to, None)
            .is_none()
        {
            return false;
        }
        self.settle_turn(agent);
        self.walking.push(agent);
        true
    }

    /// Expected extra door-to-door seconds for parking at `to` (walk + cruising + fee), used by
    /// `world/modes.rs` (ADR 0072, 0097).
    pub(in crate::world) fn expected_parking_s(&self, c: CitizenId, to: BuildingId) -> f32 {
        let b = to as usize;
        if b < self.parking.building_stalls.len()
            && self.parking.building_used[b] < self.parking.building_stalls[b]
        {
            return 0.0;
        }
        let traits = Traits::of(self.cfg.seed, c);
        let fee_per_dollar = traits.dollar_s(self.citizens.education[c as usize]);
        let curb_fee_s = f32::from(self.parking.policy.curb_fee) * fee_per_dollar;
        let garage_fee_s = f32::from(self.parking.policy.garage_fee) * fee_per_dollar;
        if let Some((road, _)) = self.building_access(to) {
            let r = road as usize;
            if r < self.parking.curb_stalls.len() {
                let free_curb = self.parking.curb_used[r][0] < self.parking.curb_stalls[r][0]
                    || self.parking.curb_used[r][1] < self.parking.curb_stalls[r][1];
                if free_curb {
                    return 20.0 + curb_fee_s;
                }
                let cruise = self.parking.curb_cruise.get(r).copied().unwrap_or(0.0);
                let walk_s = traits.parking_walk_m() * 0.6 / 1.4;
                return walk_s + cruise * 45.0 + curb_fee_s.min(garage_fee_s);
            }
        }
        90.0 + curb_fee_s.min(garage_fee_s)
    }

    /// Car ownership percentage (35..=85) for a new adult moving into home `b` (ADR 0097).
    pub(in crate::world) fn home_car_chance(&self, b: BuildingId) -> u32 {
        let i = b as usize;
        let has_off = self.parking.building_stalls.get(i).copied().unwrap_or(0) > 0;
        if has_off {
            return CAR_OWNERSHIP_PERCENT;
        }
        let has_curb = self.building_access(b).is_some_and(|(road, _)| {
            let r = road as usize;
            r < self.parking.curb_stalls.len()
                && (self.parking.curb_used[r][0] < self.parking.curb_stalls[r][0]
                    || self.parking.curb_used[r][1] < self.parking.curb_stalls[r][1])
        });
        if has_curb {
            return CAR_OWNERSHIP_PERCENT;
        }
        // Scarce home parking: if a bus stop is within 400 m, residents are far more likely to go car-lite.
        let pt = self.building_front(b);
        let near_bus = self.transit.has_stop_near(pt, 400.0);
        if near_bus {
            CAR_LITE_OWNERSHIP_PERCENT
        } else {
            65
        }
    }

    /// Periodic parking maintenance: decay cruising pressure and roll hourly fee revenue.
    pub(in crate::world) fn tick_parking(&mut self) {
        if self.totals.tick.is_multiple_of(60) {
            let mut changed = false;
            for p in &mut self.parking.curb_cruise {
                if *p == 0.0 {
                    continue;
                }
                changed = true;
                *p *= 0.92;
                if *p < 0.01 {
                    *p = 0.0;
                }
            }
            if changed {
                self.parking.activity_changed();
            }
        }
        let ticks_per_hour =
            (3600.0 / CLOCK_SECONDS_PER_SIM_SECOND as f64 / f64::from(self.cfg.dt)).round() as u64;
        if ticks_per_hour > 0
            && self.totals.tick > 0
            && self.totals.tick.is_multiple_of(ticks_per_hour)
        {
            let income = (self.parking.fee_cents_hour + self.parking.fee_window_cents) / 2;
            if income != self.parking.fee_cents_hour {
                self.parking.fee_cents_hour = income;
                self.parking.activity_changed();
            }
            self.parking.fee_window_cents = 0;
        }
    }
}
