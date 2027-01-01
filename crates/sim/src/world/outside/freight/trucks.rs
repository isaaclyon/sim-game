//! Trucks (ADR 0106). They drive like any other car of the road from outside, only slower, and stand outside
//! the building while they load or unload.

use serde::{Deserialize, Serialize};

use super::super::{By, Errand, World};
use super::{APART_S, Partner};
use crate::agents::{AgentId, AgentState};
use crate::building::BuildingId;
use crate::road::{LaneId, NodeId, RoadClass};
use crate::traffic::ACCEL;

pub type HaulId = u32;

/// Seconds a truck stands to load or unload.
const STAND_S: f32 = 40.0;
/// Its speed, as a share of what cars drive.
const PACE: f32 = 0.8;
/// One in so many of those that only pass by is a truck.
const PASSING: u64 = 5;
/// How far right of the road's middle a truck stands without parking there: half on the pavement.
const ON_KERB_M: f32 = 0.9;

/// Cars are drawn passing a standing truck with their middles this far apart, metres, or as near to that
/// as the oncoming ones allow, all along it and easing over this much before and after.
const ROOM_BESIDE_M: f32 = 2.3;
const MOST_OVER_M: f32 = 1.2;
const ROOM_ALONG_M: f32 = 6.5;
const EASE_M: f32 = 10.0;

/// Where a truck stands: metres along a lane, and right of the road's middle.
#[derive(Clone, Copy, Debug)]
pub(in crate::world) struct Standing {
    lane: LaneId,
    at: f32,
    side: f32,
}

/// How far a truck has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Leg {
    /// To fetch a load at the maker's.
    Fetching,
    /// Loading there until this tick.
    Loading(u64),
    /// On its way to a shop.
    Bringing,
    /// Unloading there until this tick.
    Unloading(u64),
    /// Out of town, or back to the maker's.
    Leaving,
}

/// One load: from a maker in town or from outside, to a shop in town or out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::world::outside) struct Haul {
    pub from: Option<BuildingId>,
    pub to: Option<BuildingId>,
    pub leg: Leg,
    agent: AgentId,
    /// How far sending it moved on when its maker has the next load, ticks; taken back if it is lost.
    taken: u64,
}

impl Haul {
    /// The buildings no other truck should be sent to meanwhile.
    pub fn books(&self) -> impl Iterator<Item = BuildingId> + use<> {
        let from = (self.from).filter(|_| matches!(self.leg, Leg::Fetching | Leg::Loading(_)));
        let to = self.to.filter(|_| self.leg != Leg::Leaving);
        from.into_iter().chain(to)
    }

    pub fn drives(&self) -> bool {
        !matches!(self.leg, Leg::Loading(_) | Leg::Unloading(_))
    }

    /// The building it stands at or drives to; None on its way out.
    fn place(&self) -> Option<BuildingId> {
        match self.leg {
            Leg::Fetching | Leg::Loading(_) => self.from,
            Leg::Bringing | Leg::Unloading(_) => self.to,
            Leg::Leaving => self.from.filter(|_| self.to.is_some()),
        }
    }

    pub fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        mix(1 + u64::from(self.agent));
        mix(self.from.map_or(0, |b| 1 + u64::from(b)));
        mix(self.to.map_or(0, |b| 1 + u64::from(b)));
        let (leg, at) = match self.leg {
            Leg::Fetching => (0, 0),
            Leg::Loading(at) => (1, at),
            Leg::Bringing => (2, 0),
            Leg::Unloading(at) => (3, at),
            Leg::Leaving => (4, 0),
        };
        mix(self.taken);
        mix(leg << 56 | at);
    }

    pub fn agent(&self) -> AgentId {
        self.agent
    }
}

impl World {
    /// Whether `agent` is a truck, on any errand.
    pub fn is_goods_truck(&self, agent: AgentId) -> bool {
        self.agents.citizen[agent as usize].is_none()
            && (self.outside.find(agent)).is_some_and(|c| self.outside.cars[c].by == By::Truck)
    }

    /// Whether the next to pass by is a truck.
    pub(in crate::world::outside) fn a_truck_passes(&self) -> bool {
        crate::rng::mix(self.cfg.seed, self.totals.tick).is_multiple_of(PASSING)
    }

    fn haul_of(&self, id: HaulId) -> Haul {
        self.outside.freight.hauls[id as usize].expect("a truck has a load to carry")
    }

    fn set_leg(&mut self, id: HaulId, leg: Leg) {
        let mut haul = self.haul_of(id);
        for b in haul.books() {
            self.outside.freight.booked[b as usize] = false;
        }
        haul.leg = leg;
        for b in haul.books() {
            self.outside.freight.booked[b as usize] = true;
        }
        self.outside.freight.hauls[id as usize] = Some(haul);
    }

    /// Where the truck of `id` stops next, if there is a way from its road there.
    pub(in crate::world::outside) fn haul_stop(&self, id: HaulId) -> Option<NodeId> {
        let haul = self.haul_of(id);
        match haul.place() {
            Some(b) => self.haul_stops(b, haul.from.filter(|_| haul.to.is_some()).unwrap_or(b)),
            None => self.gate(0),
        }
    }

    /// Where a truck stops for building `b`, on the roads joined to the one from outside, or on those that
    /// join it to the building `other` its load is from: a town cut off still supplies itself.
    fn haul_stops(&self, b: BuildingId, other: BuildingId) -> Option<NodeId> {
        if let Some(stop) = self.gate(0).and_then(|gate| self.stop_for(gate, b)) {
            return Some(stop);
        }
        let (node, there) = (self.building_node(b)?, self.building_node(other)?);
        (b != other && self.linked(node, there)).then_some(node)
    }

    /// Where a truck of maker `from` starts, and stops for shop `to`.
    pub(super) fn haul_in_town(
        &self,
        from: BuildingId,
        to: BuildingId,
    ) -> Option<(NodeId, NodeId)> {
        let (at, stop) = (self.haul_stops(from, to)?, self.haul_stops(to, from)?);
        // Next door, on the same junction, there is nothing to drive: they trade with others.
        (at != stop && self.linked(at, stop)).then_some((at, stop))
    }

    /// Sends a truck for a load: from maker `from`, or from outside, to shop `to`, or out.
    pub(super) fn haul(&mut self, from: Option<BuildingId>, to: Option<BuildingId>) {
        self.refresh_resident_connectivity();
        let gates = self.outside.gates.len() as u64;
        let id = self.outside.freight.hauls.iter().position(Option::is_none);
        let id = id.unwrap_or(self.outside.freight.hauls.len());
        let pick = crate::rng::mix(self.cfg.seed ^ self.totals.tick, id as u64) % gates;
        let (Some(home), Some(gate)) = (self.gate(0), self.gate(pick as usize)) else {
            return;
        };
        // A maker's own truck is loaded in its yard; all others come from outside.
        let (at, stop, leg) = match (from, to) {
            (Some(maker), Some(shop)) => {
                let way = self.haul_in_town(maker, shop);
                (way.map(|w| w.0), way.map(|w| w.1), Leg::Bringing)
            }
            (None, Some(shop)) => (Some(gate), self.stop_for(home, shop), Leg::Bringing),
            (Some(maker), None) => (Some(gate), self.stop_for(home, maker), Leg::Fetching),
            (None, None) => return,
        };
        let (Some(at), Some(stop)) = (at, stop) else {
            return;
        };
        let f = &mut self.outside.freight;
        if id == f.hauls.len() {
            f.hauls.push(None);
        }
        f.next = self.totals.tick + (APART_S / self.cfg.dt).round() as u64;
        let id = id as HaulId;
        let agent = self.car_for(Errand::Truck(id), at);
        let car = self.outside.find(agent).expect("just made");
        self.outside.cars[car].by = By::Truck;
        self.outside.freight.hauls[id as usize] = Some(Haul {
            from,
            to,
            leg,
            agent,
            taken: 0,
        });
        self.set_leg(id, leg);
        if let (Some(maker), Some(_)) = (from, to) {
            let m = maker as usize;
            let was = self.outside.freight.due[m];
            self.traded(maker, Partner::Town);
            let f = &mut self.outside.freight;
            let sent = f.hauls[id as usize].as_mut().expect("just sent");
            sent.taken = f.due[m] - was;
        }
        self.set_off(agent, stop);
    }

    /// The truck of `id` is where it stops for its next building, or out of town.
    pub(in crate::world::outside) fn truck_there(&mut self, car: usize, id: HaulId) {
        let haul = self.haul_of(id);
        let Some(b) = haul.place().filter(|_| haul.leg != Leg::Leaving) else {
            self.outside.freight.hauls[id as usize] = None;
            self.stow(car);
            return;
        };
        if !self.buildings.active[b as usize] {
            return self.truck_leaves(id);
        }
        let until = self.totals.tick + self.secs_to_ticks(STAND_S);
        let leg = match haul.leg {
            Leg::Fetching => Leg::Loading(until),
            _ => Leg::Unloading(until),
        };
        self.set_leg(id, leg);
        let a = haul.agent as usize;
        self.agents.node[a] = self.agents.dest[a];
        self.agents.state[a] = AgentState::Dormant;
        self.agents.cleared[a] = false;
        self.agents.path[a].clear();
        self.agents.path_idx[a] = 0;
        self.parking.activity_changed();
    }

    /// Its way was lost for good: whoever waits for the load asks another, and a maker has it back.
    pub(in crate::world::outside) fn haul_lost(&mut self, id: HaulId) {
        let haul = self.haul_of(id);
        self.set_leg(id, Leg::Leaving);
        self.outside.freight.hauls[id as usize] = None;
        let f = &mut self.outside.freight;
        if let Some(b) = haul.place().filter(|_| haul.leg != Leg::Leaving) {
            let failed = &mut f.failed[b as usize];
            *failed = failed.wrapping_add(1);
        }
        if let (Leg::Bringing, Some(maker)) = (haul.leg, haul.from) {
            let due = &mut f.due[maker as usize];
            *due = due.saturating_sub(haul.taken).max(1);
        }
    }

    pub(super) fn tick_trucks(&mut self) {
        for id in 0..self.outside.freight.hauls.len() as HaulId {
            let Some(haul) = self.outside.freight.hauls[id as usize] else {
                continue;
            };
            let (until, b) = match haul.leg {
                Leg::Loading(until) => (until, haul.from),
                Leg::Unloading(until) => (until, haul.to),
                _ => continue,
            };
            let b = b.expect("it stands somewhere");
            if self.totals.tick < until && self.buildings.active[b as usize] {
                continue;
            }
            if self.buildings.active[b as usize] {
                let partner = match (haul.from, haul.to) {
                    (Some(_), Some(_)) => Partner::Town,
                    _ => Partner::Outside,
                };
                self.traded(b, partner);
            }
            self.parking.activity_changed();
            self.refresh_resident_connectivity();
            self.truck_leaves(id);
        }
    }

    fn truck_leaves(&mut self, id: HaulId) {
        self.set_leg(id, Leg::Leaving);
        let agent = self.haul_of(id).agent;
        let car = self.outside.find(agent).expect("it is on this errand");
        let at = self.agents.node[agent as usize];
        match self.haul_stop(id) {
            Some(stop) if stop != at => self.set_off(agent, stop),
            // It is there already, or nothing leads there.
            _ => {
                self.outside.freight.hauls[id as usize] = None;
                self.stow(car);
            }
        }
    }

    /// Trucks are slower than cars, which queue behind them. Before traffic moves.
    pub(in crate::world) fn slow_trucks(&mut self) {
        let step = ACCEL * self.cfg.dt;
        for car in self.outside.cars.iter().filter(|c| c.by == By::Truck) {
            let a = car.agent as usize;
            if self.agents.state[a] == AgentState::Driving {
                let most = PACE * self.roads.lane_speed[self.agents.lane[a] as usize] - step;
                self.agents.speed[a] = self.agents.speed[a].min(most);
            }
        }
    }

    /// `[x, y, heading]` of a truck that stands outside a building.
    pub(in crate::world) fn standing_truck(&self, agent: AgentId) -> Option<[f32; 3]> {
        let car = self.outside.cars[self.outside.find(agent)?];
        let Errand::Truck(id) = car.errand else {
            return None;
        };
        let haul = self.haul_of(id);
        (!haul.drives()).then_some(())?;
        Some(self.truck_pose(self.truck_place(haul.place()?)?))
    }

    /// Where trucks stand for building `b`: along the kerb outside it. None on a street without cars.
    fn truck_place(&self, b: BuildingId) -> Option<Standing> {
        let (road, at) = self.frontage(b)?;
        if self.roads.road_class(road) == RoadClass::Pedestrian {
            return None;
        }
        let centre = self.building_centre(b);
        let on = self.roads.lane_point(2 * road, at, 0.0);
        let heading = self.roads.lane_heading(2 * road, at);
        let right = (centre.0 - on.0) * heading.sin() - (centre.1 - on.1) * heading.cos();
        let lane = 2 * road + u32::from(right <= 0.0);
        let half = self.roads.road_class(road).half_m();
        Some(Standing {
            lane,
            at: self.along(lane, at),
            side: (self.roads.side(lane).parking_m()).unwrap_or(half + ON_KERB_M),
        })
    }

    fn truck_pose(&self, s: Standing) -> [f32; 3] {
        let (x, y) = self.roads.lane_point(s.lane, s.at, s.side);
        [x, y, self.roads.lane_heading(s.lane, s.at)]
    }

    fn all_standing(&self) -> impl Iterator<Item = Standing> {
        (self.outside.freight.hauls.iter().flatten())
            .filter(|h| !h.drives())
            .filter_map(|h| self.truck_place(h.place()?))
    }

    /// Where trucks stand now, so that no parked car is drawn there.
    pub(in crate::world) fn standing_trucks(&self) -> Vec<[f32; 3]> {
        self.all_standing().map(|s| self.truck_pose(s)).collect()
    }

    /// The same for `pose_round`, in the order of their lanes.
    pub(in crate::world) fn trucks_in_the_way(&self) -> Vec<Standing> {
        let mut all: Vec<_> = self.all_standing().collect();
        all.sort_by_key(|s| s.lane);
        all
    }

    /// Where to draw an agent: a car passes the standing `trucks` with room between them.
    pub(in crate::world) fn pose_round(&self, trucks: &[Standing], agent: AgentId) -> [f32; 3] {
        let [x, y, heading] = self.pose(agent);
        if trucks.is_empty() || self.agents.state[agent as usize] != AgentState::Driving {
            return [x, y, heading];
        }
        let over = self.steer_round(trucks, agent);
        [x - heading.sin() * over, y + heading.cos() * over, heading]
    }

    /// How far to the left of its track a car is drawn, so as not to touch a truck standing there.
    /// Display only.
    fn steer_round(&self, trucks: &[Standing], agent: AgentId) -> f32 {
        let (a, first) = (agent as usize, |lane| {
            trucks.partition_point(|s| s.lane < lane)
        });
        let lane = self.agents.lane[a];
        let mut over = 0.0;
        for s in &trucks[first(lane)..first(lane + 1)] {
            let track = self.roads.side(lane).track_m(self.agents.on_track[a]);
            let far = (self.agents.pos[a] - s.at).abs() - ROOM_ALONG_M;
            let near = (1.0 - far / EASE_M).clamp(0.0, 1.0);
            let near = near * near * (3.0 - 2.0 * near);
            over = f32::max(
                over,
                near * (track + ROOM_BESIDE_M - s.side).clamp(0.0, MOST_OVER_M),
            );
        }
        over
    }
}
