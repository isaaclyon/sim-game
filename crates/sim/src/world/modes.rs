//! Which way people go (ADR 0072): on foot, by bike, by bus or in their car, whichever gets them
//! from door to door soonest as things stand.

use super::World;
use crate::agents::Agents;
use crate::building::BuildingId;
use crate::citizen::{Activity, CitizenId, Traits};
use crate::clock::CLOCK_SECONDS_PER_SIM_SECOND;
use crate::road::{LaneId, RoadNetwork};
use crate::traffic::Traffic;
use crate::zone::Zone;

/// Streets are this much longer than a straight line.
pub(super) const DETOUR: f32 = 1.25;
/// A lane counts as having this much of a car at the speed limit besides its own, so that one car
/// at a red light does not close it.
const FREE_CAR: f32 = 0.5;
/// Cars that pass before each one waiting beside a full road gets in, itself included.
const TURNS: f32 = 2.0;
/// A choice that saves less than this gives no reason, seconds: one minute on the clock.
const NOTED_S: f32 = 60.0 / CLOCK_SECONDS_PER_SIM_SECOND as f32;
/// Whoever drives to work reckons with the worst rush this far ahead, six hours of the clock. A
/// rule to keep some cars at home, and no forecast: the drive takes far less (ADR 0081).
const WORKDAY_S: f32 = 6.0 * 3600.0 / CLOCK_SECONDS_PER_SIM_SECOND as f32;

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
        self.note_quicker(c, None);
        self.note_priced_out(c, false);
        if at_home {
            // A school run is always by car: the children could not walk it.
            // Nor does anyone drive to a public space, but for a beach (ADR 0101).
            let by_car = self.buildings.zone[to as usize] != Zone::PublicSpace
                || self.park_kind(to) == Some(super::ParkKind::Beach);
            self.citizens.car_out[i] = self.citizens.owns_car[i]
                && by_car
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
        let fare = self.fare_feels_s(c);
        let bus = self.best_catch(c, to);
        if let Some((time, ride)) = bus
            && (time + fare < own || stranded)
        {
            self.citizens.bike_out[i] = false;
            self.set_out_to(c, ride);
            let than = if biking { Way::Bike } else { Way::Walk };
            self.note_quicker(c, Some((than, own - time)));
            return false;
        }
        self.note_priced_out(c, bus.is_some_and(|(time, _)| time < own));
        if at_home && !stranded {
            self.ride_anyway(c, to);
        }
        stranded
    }

    /// Whether `c`, about to drive from home along `route`, goes another way after all: by a bus
    /// that is quicker or nearly so, or on foot or by bike if even that is quicker. `None` is no
    /// route.
    pub(super) fn leaves_car(
        &mut self,
        c: CitizenId,
        route: Option<&[LaneId]>,
        ends: (f32, f32),
    ) -> bool {
        let i = c as usize;
        let Some(to) = self.citizens.destination[i] else {
            return false;
        };
        if self.citizens.location[i] != self.home_building(c)
            || self.citizens.activity[i] == Activity::SchoolRun
        {
            return false;
        }
        // A car taken to work has to come home as well, when others do: whoever leaves at a quiet
        // hour reckons with the worst of the rush all the same.
        let ahead = if self.citizens.activity[i] == Activity::Work {
            WORKDAY_S
        } else {
            0.0
        };
        #[cfg(test)]
        let ahead = if self.unwary { 0.0 } else { ahead };
        let traits = Traits::of(self.cfg.seed, c);
        let drive = route.map_or(f32::INFINITY, |r| {
            self.car_s_weighted(r, ends, ahead, traits.traffic_aversion())
                + self.expected_parking_s(c, to)
        });
        let bikes = self.on_own_s(c, to, true) < drive && self.rides_instead(c, to);
        let own = self.on_own_s(c, to, bikes);
        let taste = traits.bus_taste_s(drive);
        let fare = self.fare_feels_s(c);
        let bus = self.best_catch(c, to);
        let suits = |time: f32| time <= drive + taste && time < own;
        self.note_priced_out(c, bus.is_some_and(|(t, _)| suits(t) && !suits(t + fare)));
        let time = match bus {
            Some((time, ride)) if suits(time + fare) => {
                self.set_out_to(c, ride);
                time
            }
            _ if route.is_some() && own < drive => {
                self.citizens.bike_out[i] = bikes;
                own
            }
            _ => return false,
        };
        self.citizens.car_out[i] = false;
        self.note_quicker(c, route.map(|_| (Way::Car, drive - time)));
        true
    }

    /// Notes which way `c`'s choice should be quicker than, and by how many seconds.
    pub(super) fn note_quicker(&mut self, c: CitizenId, than: Option<(Way, f32)>) {
        let i = c as usize;
        let than = than.filter(|t| t.1 >= NOTED_S).map(|t| t.0);
        if self.quicker.len() <= i {
            if than.is_none() {
                return;
            }
            self.quicker.resize(i + 1, None);
        }
        self.quicker[i] = than;
    }

    /// Which way `c` reckoned to be quicker than on the trip under way; `None` once off the bus.
    pub(super) fn quicker_than(&self, c: CitizenId) -> Option<Way> {
        self.quicker.get(c as usize).copied().flatten()
    }

    /// Seconds from `c`'s door to that of `to` on foot, or by bike.
    pub(super) fn on_own_s(&mut self, c: CitizenId, to: BuildingId, bike: bool) -> f32 {
        let from = self.citizens.location[c as usize];
        if self.trains_link() && self.no_road_between(from, to) {
            return f32::INFINITY;
        }
        if !bike {
            return self.walk_s(c, from, to);
        }
        let metres = self.front_distance(from, to) * DETOUR;
        let climb = self.uphill_m(from, to, true);
        (metres + climb) / self.own_pace(c, true) + metres * self.held_up_s()
    }

    /// Seconds to drive `route`, from `start` metres along its first lane to `end` on its last, once out of the cars waiting to join it: in the traffic there is,
    /// or in the worst rush of the next `ahead` seconds if that is worse.
    #[cfg(test)]
    pub(super) fn car_s(&mut self, route: &[LaneId], ends: (f32, f32), ahead: f32) -> f32 {
        self.car_s_weighted(route, ends, ahead, 1.0)
    }

    /// As `car_s`, scaling the congestion excess above free-flow time by `traffic_aversion`.
    fn car_s_weighted(
        &mut self,
        route: &[LaneId],
        (start, end): (f32, f32),
        ahead: f32,
        traffic_aversion: f32,
    ) -> f32 {
        let (Some(&first), Some(&last)) = (route.first(), route.last()) else {
            return 0.0;
        };
        let rush = self.rush_within(ahead);
        let crawl = |lane| crawl(&self.roads, &self.traffic, &self.agents, lane, false);
        let (len, speed) = (&self.roads.lane_len, &self.roads.lane_speed);
        let waiting = (self.entering.iter())
            .filter(|&&a| self.agents.path[a as usize].first() == Some(&first))
            .count();
        let l = first as usize;
        let each = len[l] / speed[l] * crawl(first)
            / (self.traffic.sharing(&self.roads, first, false).count() + 1) as f32;
        let end = len[last as usize].min(end);
        let now = (self.pathfinder).drive_s(&self.roads, crawl, route, start, end);
        let clear = (self.pathfinder).drive_s(&self.roads, |_| 1.0, route, start, end);
        let raw = waiting as f32 * TURNS * each + now.max(clear * rush);
        clear + (raw - clear).max(0.0) * traffic_aversion
    }
}

/// How many times longer than on an empty road cars, or buses if `kerb`, take along `lane` as
/// they move now. As many
/// leave it as drive past any point of it, so on average each needs its length over the mean
/// speed of all, standing ones included.
pub(super) fn crawl(
    roads: &RoadNetwork,
    traffic: &Traffic,
    agents: &Agents,
    lane: LaneId,
    kerb: bool,
) -> f32 {
    let limit = roads.lane_speed[lane as usize];
    let (mut cars, mut pace) = (FREE_CAR, FREE_CAR);
    for a in traffic.sharing(roads, lane, kerb) {
        cars += 1.0;
        pace += (agents.speed[a as usize] / limit).min(1.0);
    }
    cars / pace
}
