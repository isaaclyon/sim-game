//! Which way people go (ADR 0072): on foot, by bike, by bus or in their car, whichever gets them
//! from door to door soonest as things stand.

use super::World;
use crate::agents::Agents;
use crate::building::BuildingId;
use crate::citizen::{Activity, CitizenId};
use crate::clock::CLOCK_SECONDS_PER_SIM_SECOND;
use crate::rng::mix;
use crate::road::{LaneId, RoadNetwork};
use crate::traffic::Traffic;

/// Streets are this much longer than a straight line.
pub(super) const DETOUR: f32 = 1.25;
/// Someone leaves their car at home for a bus that takes up to this much longer, seconds, drawn
/// per person from nothing to the most.
const MOST_TASTE_S: u32 = 90;
/// A lane counts as having this much of a car at the speed limit besides its own, so that one car
/// at a red light does not close it.
const FREE_CAR: f32 = 0.5;
/// Cars that pass before each one waiting beside a full road gets in, itself included.
const TURNS: f32 = 2.0;
const TASTE_SALT: u64 = 0x6275_7365;

/// A way of getting about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Way {
    Walk = 1,
    Bike = 2,
    Car = 3,
}

impl World {
    /// Decides how `c` sets out for `to`. Whoever leaves home by car or bike keeps it until they
    /// are home again. A trip short enough for them is made on foot, and one that feels short
    /// enough by bike (ADR 0026, 0070), unless a bus is quicker. Anyone else with a car looks up
    /// the way first and decides then (`leaves_car`). True if no car gets there and nothing else
    /// serves.
    pub(super) fn choose_mode(&mut self, c: CitizenId, to: BuildingId) -> bool {
        let i = c as usize;
        let from = self.citizens.location[i];
        let at_home = from == self.home_building(c);
        let mut stranded = false;
        self.leave_transit(c);
        self.note_saving(c, None);
        if at_home {
            // A school run is always by car: the children could not walk it.
            self.citizens.car_out[i] = self.citizens.owns_car[i]
                && (self.citizens.activity[i] == Activity::SchoolRun
                    || !self.walkable(from, to, self.citizens.walk_limit[i]));
            self.choose_bike(c, to);
            if self.citizens.car_out[i]
                && let (Some(a), Some(b)) = (self.building_node(from), self.building_node(to))
                && self.only_on_foot(a, b)
            {
                self.citizens.car_out[i] = false;
                stranded = true;
            }
        }
        let biking = self.citizens.bike_out[i];
        if self.citizens.car_out[i] || biking && !at_home {
            return false;
        }
        let own = self.on_own_s(c, to, biking);
        if let Some((time, ride)) = self.best_ride(c, to)
            && (time < own || stranded)
        {
            self.citizens.bike_out[i] = false;
            self.take_bus(c, ride);
            let than = if biking { Way::Bike } else { Way::Walk };
            self.note_saving(c, Some((than, own - time)));
            return false;
        }
        if at_home && !stranded {
            self.ride_anyway(c, to);
        }
        stranded
    }

    /// Whether `c`, about to drive from home along `route`, goes another way after all: by a bus
    /// that is quicker or nearly so, or on foot or by bike if even that is quicker. `None` is no
    /// route.
    pub(super) fn leaves_car(&mut self, c: CitizenId, route: Option<&[LaneId]>) -> bool {
        let i = c as usize;
        let Some(to) = self.citizens.destination[i] else {
            return false;
        };
        if self.citizens.location[i] != self.home_building(c)
            || self.citizens.activity[i] == Activity::SchoolRun
        {
            return false;
        }
        let drive = route.map_or(f32::INFINITY, |r| self.car_s(r));
        let bikes = self.ride_limit(c) > 0.0;
        let own = self.on_own_s(c, to, bikes);
        let taste = mix(self.cfg.seed ^ TASTE_SALT, u64::from(c)) % u64::from(MOST_TASTE_S);
        let time = match self.best_ride(c, to) {
            Some((time, ride)) if time <= drive + taste as f32 && time < own => {
                self.take_bus(c, ride);
                time
            }
            _ if route.is_some() && own < drive => {
                self.citizens.bike_out[i] = bikes;
                own
            }
            _ => return false,
        };
        self.citizens.car_out[i] = false;
        self.note_saving(c, route.map(|_| (Way::Car, drive - time)));
        true
    }

    /// Notes how many seconds `c`'s choice saves them, for their card.
    fn note_saving(&mut self, c: CitizenId, saves: Option<(Way, f32)>) {
        let i = c as usize;
        if self.savings.len() <= i {
            if saves.is_none() {
                return;
            }
            self.savings.resize(i + 1, None);
        }
        self.savings[i] = saves
            .map(|(than, s)| {
                (
                    than,
                    (s * CLOCK_SECONDS_PER_SIM_SECOND as f32 / 60.0) as u32,
                )
            })
            .filter(|&(_, minutes)| minutes > 0);
    }

    /// The clock minutes `c` reckoned to save on the trip under way, and over going which way.
    pub(super) fn saving(&self, c: CitizenId) -> Option<(Way, u32)> {
        self.savings.get(c as usize).copied().flatten()
    }

    /// Seconds from `c`'s door to that of `to` on foot, or by bike.
    pub(super) fn on_own_s(&self, c: CitizenId, to: BuildingId, bike: bool) -> f32 {
        let from = self.citizens.location[c as usize];
        self.front_distance(from, to) * DETOUR / self.own_pace(c, bike)
    }

    /// Seconds to drive `route` in the traffic there is, once out of the cars waiting to join it.
    pub(super) fn car_s(&mut self, route: &[LaneId]) -> f32 {
        let (Some(&first), Some(&last)) = (route.first(), route.last()) else {
            return 0.0;
        };
        let crawl = |lane| crawl(&self.roads, &self.traffic, &self.agents, lane);
        let (len, speed) = (&self.roads.lane_len, &self.roads.lane_speed);
        let waiting = (self.entering.iter())
            .filter(|&&a| self.agents.path[a as usize].first() == Some(&first))
            .count();
        let l = first as usize;
        let each = len[l] / speed[l] * crawl(first) / (self.traffic.cars(first).count() + 1) as f32;
        let end = len[last as usize];
        waiting as f32 * TURNS * each
            + (self.pathfinder).drive_s(&self.roads, crawl, route, 0.0, end)
    }
}

/// How many times longer than on an empty road cars take along `lane` as they move now. As many
/// leave it as drive past any point of it, so on average each needs its length over the mean
/// speed of all, standing ones included.
pub(super) fn crawl(roads: &RoadNetwork, traffic: &Traffic, agents: &Agents, lane: LaneId) -> f32 {
    let limit = roads.lane_speed[lane as usize];
    let (mut cars, mut pace) = (FREE_CAR, FREE_CAR);
    for a in traffic.cars(lane) {
        cars += 1.0;
        pace += (agents.speed[a as usize] / limit).min(1.0);
    }
    cars / pace
}
