//! Who comes and goes by the road from outside (ADR 0104). Everyone who moves in drives in on it,
//! those who leave drive out, and some only pass through. A family on its way in is a car and a
//! home kept for it; they become residents at the door, so a drive that fails loses nobody.
//! Without such a road, as in most tests, people appear in their homes.

mod through;

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::World;
use super::inspect::{Place, TripProgress};
use crate::agents::{AgentId, AgentState};
use crate::building::BuildingId;
use crate::check::{Check, below, ensure, finite};
use crate::citizen::HomeId;
use crate::geometry::Point;
use crate::outside::lay;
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
/// The first residents, who set out from this near by: the edge of the map is minutes away, long for a
/// player who waits for anybody at all.
const FIRST: u32 = 150;
const NEAR_M: f32 = 1200.0;
/// People drive as near as this to a home cars cannot reach and walk the rest, metres.
const ON_FOOT_M: f32 = 400.0;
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
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Car {
    agent: AgentId,
    errand: Errand,
    lost: u8,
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
}

/// What a car says about itself.
pub struct OutsiderInfo {
    pub errand: Errand,
    pub home: Option<Place>,
    pub trip: Option<TripProgress>,
}

impl Outside {
    fn find(&self, agent: AgentId) -> Option<usize> {
        self.cars.binary_search_by_key(&agent, |c| c.agent).ok()
    }

    pub fn has(&self, agent: AgentId) -> bool {
        self.find(agent).is_some()
    }

    pub fn passes_through(&self, agent: AgentId) -> bool {
        (self.find(agent)).is_some_and(|c| self.cars[c].errand == Errand::PassingThrough)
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
    }

    fn set(&mut self, car: usize, errand: Errand) {
        if let Some(home) = Self::bound_for(self.cars[car].errand) {
            self.expected.remove(&home);
        }
        self.expected.extend(Self::bound_for(errand));
        self.cars[car].errand = errand;
        self.cars[car].lost = 0;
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
                Errand::MovingIn(home) => 3 + u64::from(home),
            });
            mix(u64::from(car.lost));
        }
    }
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
        self.refresh_upkeep();
        self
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

    /// A first street to suggest: `[ax, ay, bx, by]` from the road from outside towards the middle
    /// of the map. Empty without one.
    pub fn write_first_street(&self, out: &mut Vec<f32>) {
        /// How long the street is, metres.
        const LENGTH: f32 = 160.0;
        out.clear();
        let [x0, y0, x1, y1] = self.bounds();
        let middle = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let near = (self.roads.active_roads())
            .filter(|&r| self.roads.road_class(r) == RoadClass::Outside)
            .map(|r| self.roads.shape(r))
            .map(|s| s.point(s.nearest(middle)))
            .map(|p| (crate::geometry::dist(p, middle), p))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((far, a)) = near.filter(|(far, _)| *far > 1.0) {
            let b = crate::geometry::lerp(a, middle, (LENGTH / far).min(1.0));
            out.extend([a.0, a.1, b.0, b.1]);
        }
    }

    fn gate(&self, k: usize) -> Option<NodeId> {
        let (x, y) = *self.outside.gates.get(k)?;
        self.roads.nearest_node(x, y, 1.0)
    }

    /// Where a car from outside can stop for building `b`: at its own street, or as near as cars
    /// get to one that is only for walking. None if it cannot get there and back out.
    pub(super) fn way_in_from_outside(&mut self, b: BuildingId) -> Option<NodeId> {
        self.refresh_resident_connectivity();
        self.stop_for(self.gate(0)?, b)
    }

    /// As `way_in_from_outside`, with the connections as they were last worked out.
    fn stop_for(&self, gate: NodeId, b: BuildingId) -> Option<NodeId> {
        let node = self.building_node(b)?;
        if self.linked(gate, node) {
            return Some(node);
        }
        let on_foot = &self.residents.walk_component;
        if on_foot.get(node as usize) != on_foot.get(gate as usize) {
            return None;
        }
        let n = node as usize;
        self.nearest_linked(gate, (self.roads.node_x[n], self.roads.node_y[n]))
    }

    /// Whether cars can drive from the gate to `node` and back.
    fn linked(&self, gate: NodeId, node: NodeId) -> bool {
        let component = &self.residents.component;
        let there = component.get(node as usize);
        there.is_some() && there == component.get(gate as usize)
    }

    fn nearest_linked(&self, gate: NodeId, from: Point) -> Option<NodeId> {
        let at = |n: NodeId| {
            let n = n as usize;
            (self.roads.node_x[n], self.roads.node_y[n])
        };
        (0..self.roads.node_count() as NodeId)
            .filter(|&n| self.linked(gate, n))
            .map(|n| (crate::geometry::dist(from, at(n)), n))
            .filter(|&(far, _)| far <= ON_FOOT_M)
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|(_, n)| n)
    }

    /// The buildings with homes that stay empty because nobody can drive there from outside.
    pub(super) fn homes_without_way_in(&self) -> BTreeSet<BuildingId> {
        let Some(gate) = self.gate(0) else {
            return BTreeSet::new();
        };
        let waiting: BTreeSet<BuildingId> = (self.residents.vacant.iter())
            .map(|&h| self.homes.building[h as usize])
            .collect();
        (waiting.into_iter())
            .filter(|&b| self.building_fills_vacancies(b) && self.stop_for(gate, b).is_none())
            .collect()
    }

    /// Sends a family in for a vacant home. None if the town has no road for it to come by, so
    /// that they simply appear; else the seconds after which to ask again, 0 once they are coming.
    pub(super) fn send_for_household(&mut self, home: HomeId) -> Option<f32> {
        if !self.has_outside_road() {
            return None;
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
        let mut from = self.gate(from as usize)?;
        if self.residents.population < FIRST {
            from = self.on_the_way(from, to);
        }
        self.outside.next_in = self.totals.tick + self.secs_to_ticks(APART_S / gates as f32);
        self.send_car(Errand::MovingIn(home), from, to);
        Some(0.0)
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

    /// A car for `errand` at `from`, in the first free slot.
    fn send_car(&mut self, errand: Errand, from: NodeId, to: NodeId) -> AgentId {
        let free = (self.outside.cars.iter()).position(|c| c.errand == Errand::None);
        let car = free.unwrap_or_else(|| {
            let agent = self.agents.push(from);
            self.outside.cars.push(Car {
                agent,
                errand: Errand::None,
                lost: 0,
            });
            self.outside.cars.len() - 1
        });
        self.outside.set(car, errand);
        let agent = self.outside.cars[car].agent;
        self.agents.node[agent as usize] = from;
        self.set_off(agent, to);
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
    }

    /// Called when one of these cars reaches the end of its route.
    pub(super) fn outsider_arrived(&mut self, agent: AgentId) {
        let Some(car) = self.outside.find(agent) else {
            return;
        };
        let Errand::MovingIn(home) = self.outside.cars[car].errand else {
            self.stow(car);
            return;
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
        self.outside.set(car, Errand::MovingOut);
        match self.gate(0) {
            Some(gate) => self.set_off(agent, gate),
            None => self.stow(car),
        }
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
        if c.lost <= TRIES {
            if c.errand != Errand::PassingThrough {
                self.set_off(agent, self.agents.dest[agent as usize]);
                return;
            }
            let (node, gate) = (
                self.agents.node[agent as usize],
                self.agents.dest[agent as usize],
            );
            if let Some(way) = self.along_outside_road(gate, node) {
                self.pass(agent, through::back_along(way), gate);
                return;
            }
        }
        self.stow(car);
        if let Errand::MovingIn(home) = c.errand {
            self.ask_again(home);
        }
    }

    /// What a car of the road from outside is doing; None for any other.
    pub fn outsider_info(&self, agent: AgentId) -> Option<OutsiderInfo> {
        let car = self.outside.cars[self.outside.find(agent)?];
        if car.errand == Errand::None {
            return None;
        }
        let home = Outside::bound_for(car.errand)
            .map(|h| self.homes.building[h as usize])
            .filter(|&b| self.buildings.active[b as usize])
            .map(|b| Place {
                building: b,
                zone: self.buildings.zone[b as usize],
            });
        Some(OutsiderInfo {
            errand: car.errand,
            home,
            trip: self.route_progress(agent),
        })
    }

    pub(super) fn check_outside(&self) -> Check {
        let o = &self.outside;
        finite(
            o.gates
                .iter()
                .chain(o.tails.iter().flatten())
                .flat_map(|p| [&p.0, &p.1]),
            "outside road",
        )?;
        ensure(
            o.gates.len() <= 2 && o.gates.len() == o.tails.len(),
            "gates",
        )?;
        ensure(o.rng.is_some() || o.gates.is_empty(), "outside road's dice")?;
        ensure(
            o.cars.is_sorted_by(|a, b| a.agent < b.agent),
            "outside cars",
        )?;
        below(
            o.cars.iter().map(|c| &c.agent),
            self.agents.len(),
            "outside cars",
        )?;
        let homes: Vec<HomeId> = (o.cars.iter())
            .filter_map(|c| Outside::bound_for(c.errand))
            .collect();
        below(&homes, self.homes.building.len(), "homes kept")?;
        let once: BTreeSet<_> = homes.iter().collect();
        ensure(once.len() == homes.len(), "homes kept twice")?;
        ensure(
            o.cars.iter().all(|c| {
                let a = c.agent as usize;
                self.agents.citizen[a].is_none()
                    && (c.errand == Errand::None) == (self.agents.state[a] == AgentState::Dormant)
            }),
            "outside errands",
        )
    }
}
