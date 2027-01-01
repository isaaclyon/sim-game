//! What a car of the road from outside says about itself, and what a save of them must hold.

use std::collections::BTreeSet;

use super::{By, Errand, Leg, Outside, World};
use crate::agents::{AgentId, AgentState};
use crate::check::{Check, below, ensure, finite};
use crate::citizen::HomeId;
use crate::world::inspect::{Place, TripProgress};

/// What a car says about itself.
pub struct OutsiderInfo {
    pub errand: Errand,
    /// The home a family is bound for, or the workplace of someone who works in town.
    pub home: Option<Place>,
    /// What a truck is doing, the maker its load is from and the shop it is for; None is out of town.
    pub truck: bool,
    /// They came by train.
    pub on_foot: bool,
    pub load: Option<(Leg, Option<Place>, Option<Place>)>,
    pub trip: Option<TripProgress>,
}

impl World {
    /// What a car of the road from outside is doing; None for any other.
    pub fn outsider_info(&self, agent: AgentId) -> Option<OutsiderInfo> {
        let car = self.outside.cars[self.outside.find(agent)?];
        if car.errand == Errand::None {
            return None;
        }
        let home = match car.errand {
            Errand::MovingIn(home) => Some(self.homes.building[home as usize]),
            Errand::ToWork(seat) | Errand::FromWork(seat) => Some(self.outside.commuters.job(seat)),
            _ => None,
        };
        let place = |b: u32| Place {
            building: b,
            zone: self.buildings.zone[b as usize],
        };
        let load = match car.errand {
            Errand::Truck(id) => self.outside.freight.load(id),
            _ => None,
        };
        let home = home
            .filter(|&b| self.buildings.active[b as usize])
            .map(place);
        Some(OutsiderInfo {
            errand: car.errand,
            home,
            truck: car.by == By::Truck,
            on_foot: car.by == By::Foot,
            load: load.map(|(leg, from, to)| (leg, from.map(place), to.map(place))),
            trip: self.route_progress(agent),
        })
    }

    pub(in crate::world) fn check_outside(&self) -> Check {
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
        ensure(self.outside_road_is_a_line(), "outside road's course")?;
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
                    && (c.errand == Errand::None || o.freight.stands(c.errand))
                        == (self.agents.state[a] == AgentState::Dormant)
            }),
            "outside errands",
        )?;
        self.check_commuters()?;
        self.check_freight()
    }
}
