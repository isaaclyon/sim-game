//! Who comes and goes by the road from outside (ADR 0104). Everyone who moves in drives in on it,
//! those who leave drive out, and some only pass through. A family on its way in is a car and a
//! home kept for it; they become residents at the door, so a drive that fails loses nobody.
//! Without such a road, as in most tests, people appear in their homes.

mod commuters;
mod edits;
mod facts;
mod freight;
#[cfg(test)]
mod tests;
mod through;
mod way_in;
mod ways_in;
mod young;

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::World;
pub(super) use commuters::COMMUTER_TAX;
use commuters::Commuters;
pub use commuters::SeatId;
pub use facts::OutsiderInfo;
use freight::Freight;
pub use freight::{Goods, HaulId, Leg, Partner, Trade};
use way_in::first_street;

use crate::agents::{AgentId, AgentState};
use crate::building::BuildingId;
use crate::citizen::HomeId;
use crate::geometry::Point;
use crate::land::Land;
use crate::outside::{OutsideRoad, lay, lay_track};
use crate::past::Past;
use crate::rail::Rail;
use crate::rng::Rng;
use crate::road::{NodeId, RoadClass};

/// Families on their way in at once: this many, and one more for so many residents. That is how a
/// new town's streets are spared and a large one still fills.
const COMING: usize = 24;
const RESIDENTS_PER_COMING: u32 = 20;
/// Seconds between two families setting out by the same end of the road.
const APART_S: f32 = 1.5;
/// A home no car can reach asks again after this long, and one whose family turned back.
const ASK_AGAIN_S: f32 = 5.0;
const TURNED_BACK_S: f32 = 30.0;
/// A young town's homes wait for a car that is near already, but for those past this many.
const WAITING: usize = 6;
/// And they wait this long for one, seconds. Then families set out from the edge of the map too, until
/// every home has one coming: some are too far off for any passing car, or on no car's way.
const PATIENCE_S: f32 = 45.0;
/// Cars on their way out at once; the rest of a mass departure is not shown.
const LEAVING: usize = 60;
/// A car whose way is lost starts again from the next junction this many times.
const TRIES: u8 = 3;

/// What a car on the road from outside is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Errand {
    /// Off the road; the slot waits for the next one.
    None,
    /// Bringing a family to this home.
    MovingIn(HomeId),
    /// Taking people who left town away, or a family that found its home gone.
    MovingOut,
    /// On the way from one end of the road to the other.
    PassingThrough,
    /// Come by a road that ends in town to look round, and back out from its end.
    Looking,
    /// Driving in to a job in town, and home from it (ADR 0106).
    ToWork(SeatId),
    FromWork(SeatId),
    /// Carrying goods.
    Truck(HaulId),
}

/// How somebody from outside goes about. Saved as the yes or no to `Truck` that it was at first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum By {
    Car,
    /// Whatever became of its load.
    Truck,
    /// From the station (ADR 0115).
    Foot,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Car {
    agent: AgentId,
    errand: Errand,
    lost: u8,
    by: By,
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Outside {
    /// Where the road ends past the map; empty for a town without one.
    gates: Vec<Point>,
    /// What the page draws of it beyond each.
    tails: Vec<Vec<Point>>,
    /// In the order of their agents.
    cars: Vec<Car>,
    rng: Option<Rng>,
    /// When the next family may set out, and the next car pass through.
    next_in: u64,
    next_through: u64,
    /// The homes families are on their way to; from `cars`.
    #[serde(skip)]
    expected: BTreeSet<HomeId>,
    /// Where they stood before the command being carried out.
    #[serde(skip)]
    stood: Vec<edits::Stood>,
    /// When homes stop waiting for a passing car; None once every home has a family coming.
    patience: Option<u64>,
    commuters: Commuters,
    freight: Freight,
}

impl Outside {
    fn find(&self, agent: AgentId) -> Option<usize> {
        self.cars.binary_search_by_key(&agent, |c| c.agent).ok()
    }

    pub fn has(&self, agent: AgentId) -> bool {
        self.find(agent).is_some()
    }

    pub fn passes_through(&self, agent: AgentId) -> bool {
        (self.find(agent)).is_some_and(|c| {
            matches!(
                self.cars[c].errand,
                Errand::PassingThrough | Errand::Looking
            )
        })
    }

    /// How many homes a family is on its way to, and whether this is one.
    pub fn expected(&self) -> usize {
        self.expected.len()
    }

    pub fn expects(&self, home: HomeId) -> bool {
        self.expected.contains(&home)
    }

    fn bound_for(errand: Errand) -> Option<HomeId> {
        match errand {
            Errand::MovingIn(home) => Some(home),
            _ => None,
        }
    }

    /// Works out what a save leaves out.
    pub fn restore(&mut self) {
        self.expected = (self.cars.iter())
            .filter_map(|c| Self::bound_for(c.errand))
            .collect();
        self.commuters.restore();
        self.freight.restore();
    }

    fn set(&mut self, car: usize, errand: Errand) {
        if let Some(home) = Self::bound_for(self.cars[car].errand) {
            self.expected.remove(&home);
        }
        self.expected.extend(Self::bound_for(errand));
        self.cars[car].errand = errand;
        self.cars[car].lost = 0;
    }

    /// How `agent`, one of these, goes about from here on.
    pub fn goes_by(&mut self, agent: AgentId, by: By) {
        if let Some(car) = self.find(agent) {
            self.cars[car].by = by;
        }
    }

    pub fn on_foot(&self, agent: AgentId) -> bool {
        self.find(agent)
            .is_some_and(|c| self.cars[c].by == By::Foot)
    }

    fn count(&self, errand: Errand) -> usize {
        self.cars.iter().filter(|c| c.errand == errand).count()
    }

    fn below(&mut self, n: u32) -> u32 {
        self.rng.as_mut().map_or(0, |r| r.below(n))
    }

    pub fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        if self.gates.is_empty() {
            return;
        }
        mix(self.next_in);
        mix(self.next_through);
        mix(self.rng.as_ref().map_or(0, Rng::state));
        for car in &self.cars {
            mix(u64::from(car.agent));
            mix(match car.errand {
                Errand::None => 0,
                Errand::MovingOut => 1,
                Errand::PassingThrough => 2,
                Errand::Looking => 3,
                Errand::MovingIn(home) => 4 + u64::from(home),
                Errand::ToWork(seat) => 1 << 32 | u64::from(seat),
                Errand::FromWork(seat) => 2 << 32 | u64::from(seat),
                Errand::Truck(haul) => 3 << 32 | u64::from(haul),
            });
            mix(u64::from(car.lost) << 2 | car.by as u64);
        }
        self.commuters.hash_into(mix);
        self.freight.hash_into(mix);
    }
}

/// The farms and lanes of this land, and its railway.
fn what_was_here(land: &Land, bounds: [f32; 4], seed: u64, road: &OutsideRoad) -> (Past, Rail) {
    let Some(street) = first_street(land, bounds, road.legs.iter().copied()) else {
        return Default::default();
    };
    let line = road.line();
    (
        Past::lay(land, bounds, seed, &line, street),
        lay_track(land, bounds, seed, (&road.legs, &line), street),
    )
}

impl World {
    /// Lays the road from outside a new town starts with, over its land. Homes then fill only
    /// once a road joins them to it.
    pub fn with_outside_road(mut self) -> Self {
        let Some(road) = lay(&self.land, self.bounds(), self.cfg.seed) else {
            return self;
        };
        let mut last = self.roads.add_node(road.legs[0].a.0, road.legs[0].a.1);
        for leg in &road.legs {
            let next = self.roads.add_node(leg.b.0, leg.b.1);
            (self.roads).add_shape(last, next, leg.control, RoadClass::Outside);
            last = next;
        }
        (self.land.past, self.land.rail) =
            what_was_here(&self.land, self.bounds(), self.cfg.seed, &road);
        self.outside = Outside {
            gates: road.gates,
            tails: road.tails,
            rng: Some(Rng::new(self.cfg.seed ^ 0x6f75_7473)),
            ..Outside::default()
        };
        self.sync_roads();
        self.ensure_power();
        self.ensure_water();
        self.sync_roadside();
        self.sync_rail();
        self.refresh_upkeep();
        self.fill_outside_road();
        self
    }

    /// What a town of `seed` on `land` would start with, before there is one: `[x, y]` along the road from
    /// outside, the land's past (ADR 0113) and its railway (ADR 0115).
    pub fn start_on(land: &Land, bounds: [f32; 4], seed: u64) -> (Vec<f32>, Past, Rail) {
        let Some(road) = lay(land, bounds, seed) else {
            return Default::default();
        };
        let (past, rail) = what_was_here(land, bounds, seed, &road);
        let line = road.line().into_iter().flat_map(|p| [p.0, p.1]).collect();
        (line, past, rail)
    }

    pub fn has_outside_road(&self) -> bool {
        !self.outside.gates.is_empty()
    }

    /// How many ends of the road from outside lie past the map.
    pub fn outside_gates(&self) -> usize {
        self.outside.gates.len()
    }

    /// `[n, x0, y0, …]` per end of the road from outside: what is seen of it past where cars come
    /// and go, outwards. Empty for a town without one.
    pub fn write_outside_tails(&self, out: &mut Vec<f32>) {
        out.clear();
        for tail in &self.outside.tails {
            out.push(tail.len() as f32);
            out.extend(tail.iter().flat_map(|p| [p.0, p.1]));
        }
    }

    fn gate(&self, k: usize) -> Option<NodeId> {
        let (x, y) = *self.outside.gates.get(k)?;
        self.roads.nearest_node(x, y, 1.0)
    }

    /// Sends a family in for a vacant home. None if the town has no road for it to come by, so
    /// that they simply appear; else the seconds after which to ask again, 0 once they are coming.
    pub(super) fn send_for_household(&mut self, home: HomeId) -> Option<f32> {
        if !self.has_outside_road() {
            return None;
        }
        if let Some(again) = self.send_by_train(home) {
            return Some(again);
        }
        let Some(to) = self.way_in_from_outside(self.homes.building[home as usize]) else {
            return Some(ASK_AGAIN_S);
        };
        let most = COMING + (self.residents.population / RESIDENTS_PER_COMING) as usize;
        if self.totals.tick < self.outside.next_in || self.outside.expected() >= most {
            return Some(APART_S);
        }
        let gates = self.outside.gates.len() as u32;
        let from = self.outside.below(gates);
        let from = self.gate(from as usize)?;
        let next = self.totals.tick + self.secs_to_ticks(APART_S / gates as f32);
        if self.way_in_is_full() {
            self.outside.next_in = next;
            return Some(APART_S);
        }
        if self.is_young() {
            if self.turn_in(home, to) {
                self.outside.next_in = next;
                self.wait_afresh();
                return Some(0.0);
            }
            let until = self.totals.tick + self.secs_to_ticks(PATIENCE_S);
            let until = *self.outside.patience.get_or_insert(until);
            if self.totals.tick < until && self.homes_nobody_comes_to() <= WAITING {
                return Some(APART_S);
            }
        }
        self.outside.next_in = next;
        self.send_car(Errand::MovingIn(home), from, to);
        self.wait_afresh();
        Some(0.0)
    }

    /// Once somebody is on the way to every home, the next ones wait for a passing car again.
    fn wait_afresh(&mut self) {
        if self.homes_nobody_comes_to() == 0 {
            self.outside.patience = None;
        }
    }

    /// People who left building `b` for good drive out of town, if there is a way out.
    pub(super) fn drive_away(&mut self, b: BuildingId) {
        if !self.has_outside_road() || self.outside.count(Errand::MovingOut) >= LEAVING {
            return;
        }
        self.refresh_resident_connectivity();
        let Some(gate) = self.gate(0) else { return };
        // Their home may have been pulled down already.
        let from = if self.buildings.active[b as usize] {
            self.stop_for(gate, b)
        } else {
            self.nearest_linked(gate, self.building_centre(b))
        };
        let Some(from) = from else { return };
        let gate = self.outside.below(self.outside.gates.len() as u32);
        if let Some(to) = self.gate(gate as usize) {
            self.send_car(Errand::MovingOut, from, to);
        }
    }

    /// Sends a car for `errand` from one junction to another.
    fn send_car(&mut self, errand: Errand, from: NodeId, to: NodeId) {
        let agent = self.car_for(errand, from);
        self.set_off(agent, to);
    }

    /// A car for `errand` at `from`, in the first free slot.
    pub(in crate::world) fn car_for(&mut self, errand: Errand, from: NodeId) -> AgentId {
        let free = (self.outside.cars.iter()).position(|c| c.errand == Errand::None);
        let car = free.unwrap_or_else(|| {
            let agent = self.agents.push(from);
            self.outside.cars.push(Car {
                agent,
                errand: Errand::None,
                lost: 0,
                by: By::Car,
            });
            self.outside.cars.len() - 1
        });
        self.outside.set(car, errand);
        self.outside.cars[car].by = By::Car;
        let agent = self.outside.cars[car].agent;
        self.agents.node[agent as usize] = from;
        agent
    }

    /// Asks for a way from where the car is to `to`.
    fn set_off(&mut self, agent: AgentId, to: NodeId) {
        let a = agent as usize;
        self.agents.dest[a] = to;
        self.agents.stuck_ticks[a] = 0;
        self.agents.state[a] = AgentState::AwaitingPath;
        self.path_queue.push_back(agent);
    }

    /// Takes a car that is in no queue any more off the road.
    fn stow(&mut self, car: usize) {
        self.outside.set(car, Errand::None);
        let a = self.outside.cars[car].agent as usize;
        self.agents.state[a] = AgentState::Dormant;
        self.agents.cleared[a] = false;
        self.agents.path[a].clear();
        self.agents.path_idx[a] = 0;
    }

    /// The same for somebody who never got under way.
    pub(super) fn outside_stow(&mut self, agent: AgentId) {
        if let Some(car) = self.outside.find(agent) {
            self.stow(car);
        }
    }

    /// Called when one of these cars reaches the end of its route.
    pub(super) fn outsider_arrived(&mut self, agent: AgentId) {
        let Some(car) = self.outside.find(agent) else {
            return;
        };
        let home = match self.outside.cars[car].errand {
            Errand::MovingIn(home) => home,
            Errand::ToWork(seat) => return self.commuter_at_work(car, seat),
            Errand::Truck(haul) => return self.truck_there(car, haul),
            errand => {
                self.stow(car);
                return self.errand_over(errand);
            }
        };
        let (h, b) = (home as usize, self.homes.building[home as usize]);
        if self.homes.household[h].is_none() && self.building_fills_vacancies(b) {
            self.stow(car);
            self.settle_household(home);
            return;
        }
        // It burnt down, lost its power or is being pulled down: they go back the way they came.
        if self.buildings.active[b as usize] && self.homes.household[h].is_none() {
            self.ask_again(home);
        }
        if self.outside.cars[car].by == By::Foot {
            return self.stow(car);
        }
        self.outside.set(car, Errand::MovingOut);
        match self.gate(0) {
            Some(gate) => self.set_off(agent, gate),
            None => self.stow(car),
        }
    }

    /// Empty homes without a family on its way. One on its way to a home that is closing counts for none.
    pub(in crate::world) fn homes_nobody_comes_to(&self) -> usize {
        let vacant = &self.residents.vacant;
        let coming = self.outside.expected.iter().filter(|h| vacant.contains(h));
        vacant.len() - coming.count()
    }

    fn ask_again(&mut self, home: HomeId) {
        let at = self.totals.tick + self.secs_to_ticks(TURNED_BACK_S);
        (self.residents.arrivals).push(std::cmp::Reverse((at, home)));
    }

    /// Called instead of parking one of these cars whose way was lost: a road edit, a jam or no
    /// way at all. It starts again from the junction ahead; in the end it is gone, and a home kept
    /// for a family asks for another.
    pub(super) fn outsider_lost(&mut self, agent: AgentId) {
        let Some(car) = self.outside.find(agent) else {
            return;
        };
        self.outside.cars[car].lost += 1;
        let c = self.outside.cars[car];
        if c.lost <= TRIES && c.by != By::Foot {
            if !matches!(c.errand, Errand::PassingThrough | Errand::Looking) {
                self.set_off(agent, self.agents.dest[agent as usize]);
                return;
            }
            let (node, gate) = (
                self.agents.node[agent as usize],
                self.agents.dest[agent as usize],
            );
            if let Some(way) = self.along_outside_road(node, gate) {
                self.pass(agent, way, gate);
                return;
            }
        }
        self.stow(car);
        self.errand_over(c.errand);
    }

    /// A car is off the road, or on it with something else to do: whoever waits for it hears.
    fn errand_over(&mut self, errand: Errand) {
        match errand {
            Errand::MovingIn(home) => self.ask_again(home),
            Errand::ToWork(seat) => self.commuter_missed(seat),
            Errand::FromWork(seat) => self.commuter_home(seat),
            Errand::Truck(haul) => self.haul_lost(haul),
            _ => {}
        }
    }
}
