//! Trucks (ADR 0106). They drive like any other car of the road from outside, only slower, and stand outside
//! the building while they load or unload.

use serde::{Deserialize, Serialize};

use super::super::{Errand, World};
use super::{APART_S, Partner};
use crate::agents::{AgentId, AgentState};
use crate::building::BuildingId;
use crate::road::{NodeId, RoadClass, RoadId};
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
            && (self.outside.find(agent)).is_some_and(|c| self.outside.cars[c].truck)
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
        self.linked(at, stop).then_some((at, stop))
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
        self.outside.cars[car].truck = true;
        self.outside.freight.hauls[id as usize] = Some(Haul {
            from,
            to,
            leg,
            agent,
        });
        self.set_leg(id, leg);
        if let (Some(maker), Some(_)) = (from, to) {
            self.traded(maker, Partner::Town);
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

    /// Its way was lost for good: whoever waits for the load asks again, and a maker has it back.
    pub(in crate::world::outside) fn haul_lost(&mut self, id: HaulId) {
        let haul = self.haul_of(id);
        self.set_leg(id, Leg::Leaving);
        self.outside.freight.hauls[id as usize] = None;
        if let (Leg::Bringing, Some(maker)) = (haul.leg, haul.from) {
            let ticks = self.load_ticks(maker);
            let due = &mut self.outside.freight.due[maker as usize];
            *due = due.saturating_sub(ticks).max(1);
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
        for car in self.outside.cars.iter().filter(|c| c.truck) {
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
        self.truck_place(haul.place()?)
    }

    /// Where trucks stand for building `b`: along the kerb outside it. None on a street without cars.
    fn truck_place(&self, b: BuildingId) -> Option<[f32; 3]> {
        let (road, at) = self.frontage(b)?;
        if self.roads.road_class(road) == RoadClass::Pedestrian {
            return None;
        }
        let centre = self.building_centre(b);
        let on = self.roads.lane_point(2 * road, at, 0.0);
        let heading = self.roads.lane_heading(2 * road, at);
        let right = (centre.0 - on.0) * heading.sin() - (centre.1 - on.1) * heading.cos();
        let lane = 2 * road + u32::from(right <= 0.0);
        let at = self.along(lane, at);
        let off = (self.roads.side(lane).parking_m()).unwrap_or(self.half_road(road) + ON_KERB_M);
        let (x, y) = self.roads.lane_point(lane, at, off);
        Some([x, y, self.roads.lane_heading(lane, at)])
    }

    fn half_road(&self, road: RoadId) -> f32 {
        self.roads.road_class(road).half_m()
    }

    /// Where trucks stand now, so that no parked car is drawn there.
    pub(in crate::world) fn standing_trucks(&self) -> Vec<[f32; 3]> {
        (self.outside.freight.hauls.iter().flatten())
            .filter(|h| !h.drives())
            .filter_map(|h| self.truck_place(h.place()?))
            .collect()
    }
}
