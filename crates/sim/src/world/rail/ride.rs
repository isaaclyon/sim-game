//! Residents on the train (ADR 0120): choosing it, walking to the station, waiting, riding, and walking
//! on from where they get off. They know the timetable, so they reckon with the train they will catch.

use serde::{Deserialize, Serialize};

use super::World;
use super::timetable::Journey;
use crate::agents::AgentState;
use crate::building::BuildingId;
use crate::check::{Check, ensure};
use crate::citizen::CitizenId;
use crate::geometry::dist;
use crate::world::transit::Ride;

/// A walk takes this much longer than the straight line.
const DETOUR: f32 = 1.35;
/// Nobody waits longer than this, seconds.
const WAIT_S: f32 = 700.0;
/// People one train holds.
const SEATS: usize = 240;

/// A citizen's trip by train, from choosing it until they get off.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::world) struct TrainRide {
    pub(super) from: u32,
    pub(super) to: u32,
    /// The tick they reached the station; `u64::MAX` before that.
    since: u64,
    /// The train they are on.
    train: Option<i64>,
}

impl TrainRide {
    pub(in crate::world) fn waits_at(self) -> usize {
        self.from as usize
    }
}

/// What somebody can catch.
#[derive(Clone, Copy, Debug)]
pub(in crate::world) enum Catch {
    Bus(Ride),
    Train(TrainRide),
}

/// A place where a ride ends and a walk begins, or the other way round.
#[derive(Clone, Copy, Debug)]
pub(in crate::world) enum Halt {
    Stop(crate::world::transit::StopId),
    /// By its number.
    Station(usize),
}

impl World {
    /// The quickest ride there is, by bus or train, and how long it all takes, seconds.
    pub(in crate::world) fn best_catch(
        &mut self,
        c: CitizenId,
        to: BuildingId,
    ) -> Option<(f32, Catch)> {
        let bus = self.best_ride(c, to).map(|(s, r)| (s, Catch::Bus(r)));
        let train = self.best_train(c, to).map(|(s, r)| (s, Catch::Train(r)));
        match (bus, train) {
            (Some(b), Some(t)) => Some(if t.0 < b.0 { t } else { b }),
            (bus, train) => bus.or(train),
        }
    }

    /// Citizen `c` sets out for it.
    pub(in crate::world) fn set_out_to(&mut self, c: CitizenId, catch: Catch) {
        match catch {
            Catch::Bus(ride) => self.take_bus(c, ride),
            Catch::Train(ride) => {
                self.railway.service.rides.insert(c, ride);
            }
        }
    }

    /// How far it is from building `b` to the door of `station`, metres.
    fn walk_to_station(&self, b: BuildingId, station: usize) -> f32 {
        let door = self.station_door(station).expect("a street leads there").1;
        dist(door, self.building_front(b)) * DETOUR
    }

    /// Whether residents can take the train at all: it must go from one street to another.
    pub(in crate::world) fn trains_link(&self) -> bool {
        self.railway.doors.iter().flatten().nth(1).is_some()
    }

    /// Where someone at `b` gets on a train, for `train_serves`.
    pub(in crate::world) fn station_by(&self, b: BuildingId) -> Option<usize> {
        if !self.trains_link() {
            return None;
        }
        self.station_of(b)
    }

    /// Whether a train from station `from` takes people near `b`.
    pub(in crate::world) fn train_serves(&self, from: Option<usize>, b: BuildingId) -> bool {
        from.is_some_and(|from| self.station_of(b).is_some_and(|s| s != from))
    }

    fn best_train(&mut self, c: CitizenId, to: BuildingId) -> Option<(f32, TrainRide)> {
        let i = c as usize;
        if !self.trains_link() || self.citizens.child[i] {
            return None;
        }
        self.refresh_resident_connectivity();
        let from = self.citizens.location[i];
        let (a, b) = (self.station_of(from)?, self.station_of(to)?);
        let only_way = self.no_road_between(from, to);
        if a == b || self.shuns_rides(c) && !only_way {
            return None;
        }
        let (walk, on) = (self.walk_to_station(from, a), self.walk_to_station(to, b));
        let speed = self.citizens.walk_speed[i];
        let walk = walk / speed;
        let now = self.totals.tick as i64;
        let (leaves, arrives) = self.next_link(a, b, now + self.secs_to_ticks(walk) as i64)?;
        let seconds = |t: i64| (t - now) as f32 * self.cfg.dt;
        if seconds(leaves) - walk > WAIT_S && !only_way {
            return None;
        }
        let ride = TrainRide {
            from: a as u32,
            to: b as u32,
            since: u64::MAX,
            train: None,
        };
        Some((seconds(arrives) + on / speed, ride))
    }

    /// Whether nobody gets from one building to the other on their own.
    pub(in crate::world) fn no_road_between(&mut self, a: BuildingId, b: BuildingId) -> bool {
        self.refresh_resident_connectivity();
        let (Some(a), Some(b)) = (self.building_node(a), self.building_node(b)) else {
            return false;
        };
        let on_foot = &self.residents.walk_component;
        on_foot[a as usize] != on_foot[b as usize]
    }

    /// Whether `c` is on a trip by train, before they get off.
    pub(in crate::world) fn by_train(&self, c: CitizenId) -> Option<TrainRide> {
        self.railway.service.rides.get(&c).copied()
    }

    /// How far `c` has come on a trip by train; None for any other.
    pub fn train_trip(&self, c: CitizenId) -> Option<crate::world::BusLeg> {
        use crate::world::BusLeg;
        let ride = self.by_train(c)?;
        Some(match (ride.train, ride.since) {
            (Some(_), _) => BusLeg::Aboard,
            (None, u64::MAX) => BusLeg::ToStop,
            _ => BusLeg::Waiting,
        })
    }

    /// Where `c` walks to first, if they are to catch something.
    pub(in crate::world) fn first_halt(&self, c: CitizenId) -> Option<Halt> {
        let bus = self.transit.ride(c).map(|r| Halt::Stop(r.boards_at()));
        bus.or_else(|| Some(Halt::Station(self.by_train(c)?.from as usize)))
    }

    /// Citizen `c` finished walking. True if that was to a station: they wait there now.
    pub(in crate::world) fn reached_station(&mut self, c: CitizenId) -> bool {
        let now = self.totals.tick;
        let Some(ride) = self.railway.service.rides.get_mut(&c) else {
            return false;
        };
        ride.since = now;
        let a = self.citizens.agent[c as usize].expect("a walker has a slot") as usize;
        self.agents.state[a] = AgentState::AtStop;
        self.agents.speed[a] = 0.0;
        true
    }

    /// Who waits at `station`, in the order of their IDs.
    pub(super) fn waiting_at(&self, station: usize) -> impl Iterator<Item = CitizenId> + '_ {
        (self.railway.service.rides.iter())
            .filter(move |(_, r)| {
                r.from as usize == station && r.train.is_none() && r.since != u64::MAX
            })
            .map(|(&c, _)| c)
    }

    /// People get on and off the trains that stand at a station.
    pub(in crate::world) fn tick_rail_rides(&mut self) {
        let day = self.rail_day();
        let s = &mut self.railway.service;
        if s.day != day {
            s.boarded.iter_mut().for_each(|b| *b = [0, b[0]]);
            s.day = day;
        }
        if s.rides.is_empty() {
            return;
        }
        let now = self.totals.tick as i64;
        let trains: Vec<Journey> = self.under_way(0).collect();
        for j in &trains {
            let calling = (j.calls.iter()).find(|c| {
                (0..self.secs_to_ticks(super::timetable::STANDS_S) as i64)
                    .contains(&(now - self.arrival(j, c)))
            });
            if let Some(call) = calling {
                self.call(j, call.station);
            }
        }
        // A train that left the map with somebody on it, and those a station forgot.
        let limit = self.secs_to_ticks(WAIT_S * 2.0);
        let lost: Vec<(CitizenId, bool)> = (self.railway.service.rides.iter())
            .filter_map(|(&c, r)| match r.train {
                Some(n) => (!trains.iter().any(|j| j.number == n)).then_some((c, false)),
                None => (r.since.saturating_add(limit) < now as u64).then_some((c, true)),
            })
            .collect();
        for (c, fed_up) in lost {
            if fed_up {
                self.shun_rides(c);
            }
            self.retry_citizen_trip(c);
        }
    }

    fn call(&mut self, j: &Journey, station: usize) {
        let rides = &self.railway.service.rides;
        let aboard = rides.iter().filter(|(_, r)| r.train == Some(j.number));
        let off: Vec<CitizenId> = (aboard.clone())
            .filter(|(_, r)| {
                // Those whose own station has gone get off at the next.
                r.to as usize == station
                    || r.from as usize != station && !j.links(station, r.to as usize)
            })
            .map(|(&c, _)| c)
            .collect();
        let room = SEATS.saturating_sub(aboard.count() - off.len());
        let on: Vec<CitizenId> = (self.waiting_at(station))
            .filter(|c| j.links(station, rides[c].to as usize))
            .take(room)
            .collect();
        for c in off {
            self.walk_from_station(c, station);
        }
        if on.is_empty() {
            return;
        }
        self.collect_fares(on.len());
        let boarded = &mut self.railway.service.boarded;
        if boarded.len() <= station {
            boarded.resize(station + 1, [0; 2]);
        }
        boarded[station][0] += on.len() as u32;
        for c in on {
            let a = self.citizens.agent[c as usize].expect("a rider has a slot");
            self.agents.state[a as usize] = AgentState::Riding;
            let ride = self.railway.service.rides.get_mut(&c);
            ride.expect("they wait").train = Some(j.number);
        }
    }

    /// `c` gets off at `station` and walks the rest. Time on the way there counts half toward their
    /// commute, as by bus.
    fn walk_from_station(&mut self, c: CitizenId, station: usize) {
        let i = c as usize;
        let since = self.by_train(c).map_or(u64::MAX, |r| r.since);
        self.leave_transit(c);
        if self.citizens.trip_start[i] != u64::MAX {
            self.citizens.trip_start[i] += self.totals.tick.saturating_sub(since) / 2;
        }
        let agent = self.citizens.agent[i].expect("a rider has a slot");
        if self.plan_walk(agent, c, Some(Halt::Station(station))) {
            self.walking.push(agent);
        } else {
            self.shun_rides(c);
            self.retry_citizen_trip(c);
        }
    }

    /// Forgets `c`'s trip by train.
    pub(in crate::world) fn leave_train(&mut self, c: CitizenId) {
        if self.railway.service.rides.remove(&c).is_some() {
            self.note_quicker(c, None);
        }
    }

    /// `station` is gone: those bound for it or for a train there choose again. Those on a train get off
    /// where it stops next.
    pub(super) fn let_go_of_station(&mut self, station: usize) {
        let bound: Vec<CitizenId> = (self.railway.service.rides.iter())
            .filter(|(_, r)| {
                r.train.is_none() && (r.from as usize == station || r.to as usize == station)
            })
            .map(|(&c, _)| c)
            .collect();
        for c in bound {
            let agent = self.citizens.agent[c as usize];
            match agent.map(|a| self.agents.state[a as usize]) {
                Some(AgentState::Walking | AgentState::AtStop) => {
                    self.walking.retain(|&w| Some(w) != agent);
                    self.retry_citizen_trip(c);
                }
                _ => self.leave_train(c),
            }
        }
    }

    /// `[x, y, heading]` of someone waiting on the platform by the station's building, in rows.
    pub(in crate::world) fn platform_pose(&self, c: CitizenId, station: usize) -> [f32; 3] {
        const ROW: usize = 24;
        let Some(b) = self.station_ground(station) else {
            return [0.0; 3];
        };
        let k = self.waiting_at(station).position(|w| w == c).unwrap_or(0);
        let along = (k % ROW) as f32 * 1.5 - ROW as f32 * 0.75 + (k / ROW % 2) as f32 * 0.7;
        // In front of the building, on the side of the track.
        let back = b.half + 2.0 + (k / ROW % 3) as f32 * 0.8;
        let (fx, fy) = b.front;
        [
            b.centre.0 - fx * back - fy * along,
            b.centre.1 - fy * back + fx * along,
            (-fy).atan2(-fx),
        ]
    }

    pub(super) fn check_rides(&self) -> Check {
        let most = self.every_station().count();
        let c = &self.citizens;
        ensure(
            (self.railway.service.rides.iter()).all(|(&who, r)| {
                let Some(state) =
                    (c.agent.get(who as usize)).map(|a| a.map(|a| self.agents.state[a as usize]))
                else {
                    return false;
                };
                let place = match (r.train, r.since) {
                    (Some(_), _) => state == Some(AgentState::Riding),
                    (None, u64::MAX) => {
                        !matches!(state, Some(AgentState::Riding | AgentState::AtStop))
                    }
                    _ => state == Some(AgentState::AtStop),
                };
                place
                    && (r.from as usize) < most
                    && (r.to as usize) < most
                    && r.from != r.to
                    && self.transit.ride(who).is_none()
            }),
            "people on trains",
        )
    }

    /// How many people wait for a train or are on one, for `Transit::check`.
    pub(in crate::world) fn rail_riders(&self) -> usize {
        let rides = self.railway.service.rides.values();
        rides.filter(|r| r.since != u64::MAX).count()
    }
}
