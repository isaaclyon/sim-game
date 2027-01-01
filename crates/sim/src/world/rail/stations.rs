//! Stations the town adds to the state's line, and the trains it pays for there (ADR 0120).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::World;
use super::ride::TrainRide;
use super::timetable::{BRAKES_M, MOST_TRAINS, TRAIN_HALF};
use crate::Era;
use crate::check::{Check, ensure, finite};
use crate::citizen::CitizenId;
use crate::clock::{CLOCK_SECONDS_PER_SIM_SECOND, clock_at};
use crate::geometry::{Point, dist};
use crate::power::Footprint;
use crate::rail::{HALF, PLATFORM, PLATFORM_WIDE, Station};

/// What a station costs to build, and to keep per clock hour, dollars.
pub const RAIL_STATION_COST: i64 = 12_000;
pub(in crate::world) const STATION_UPKEEP: i64 = 80;
/// What the town pays per clock hour for one train of its own each way, the state's fee included.
const TRAIN_UPKEEP: i64 = 250;
/// Stations along the line are at least this far apart, metres.
pub(super) const APART_M: f32 = 1000.0;
/// From its ends, so that a train has room to brake.
pub(super) const FROM_END_M: f32 = BRAKES_M + TRAIN_HALF + 20.0;
/// The cursor picks the line from this near, metres.
pub(super) const SNAP_M: f32 = 60.0;
/// Most stations a town adds, those it removed included.
pub(super) const MOST: usize = 64;

/// Floats per station in `World::write_stations`.
pub const RAIL_STATION_STRIDE: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct TownStation {
    pub at: f32,
    pub left: bool,
    /// The ticks between which trains that come to it stop there.
    pub(super) opened: u64,
    pub(super) closed: Option<u64>,
}

impl TownStation {
    fn place(self) -> Station {
        Station {
            at: self.at,
            left: self.left,
        }
    }
}

/// The town's part of the railway, saved with it. Stations count from 1: 0 is the state's, which is
/// saved with the line.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(in crate::world) struct Service {
    pub(super) towns: Vec<TownStation>,
    /// How many trains of its own the town runs each way, from which tick on.
    trains: Vec<(u64, u32)>,
    pub(super) rides: BTreeMap<CitizenId, TrainRide>,
    /// Per station: people who got on, today and the day before.
    pub(super) boarded: Vec<[u32; 2]>,
    pub(super) day: u32,
}

impl Service {
    pub(super) fn trains_at(&self, tick: u64) -> u32 {
        let since = self.trains.iter().rev().find(|t| t.0 <= tick);
        since.map_or(0, |t| t.1)
    }

    pub(super) fn units(&self) -> u32 {
        self.trains.last().map_or(0, |t| t.1)
    }

    /// Whether a train that has to decide at `tick` stops at `station`.
    pub(super) fn stands(&self, station: usize, tick: u64) -> bool {
        station == 0 || {
            let s = self.towns[station - 1];
            s.opened <= tick && s.closed.is_none_or(|end| tick < end)
        }
    }

    /// The town's stations that stand.
    pub(super) fn open(&self) -> impl Iterator<Item = (usize, TownStation)> + '_ {
        (self.towns.iter().enumerate())
            .filter(|(_, s)| s.closed.is_none())
            .map(|(i, &s)| (i + 1, s))
    }

    pub(super) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        if !self.towns.is_empty() || !self.trains.is_empty() || !self.rides.is_empty() {
            for b in postcard::to_allocvec(self).expect("plain data") {
                mix(u64::from(b));
            }
        }
    }
}

/// What the card of a station shows.
#[derive(Clone, Debug, PartialEq)]
pub struct RailStationInfo {
    /// The state's, here before the town.
    pub state: bool,
    pub joined: bool,
    /// Trains of the town's own each way for each of the state's, and the most there can be.
    pub trains: u32,
    pub most: u32,
    /// Dollars per clock hour: for this station, and for each of those trains.
    pub upkeep: i64,
    pub train_upkeep: i64,
    /// Clock minutes until the next train.
    pub next: u32,
    pub waiting: u32,
    /// Who got on here, today and the day before.
    pub today: u32,
    pub yesterday: u32,
    pub ground: Vec<Point>,
}

impl World {
    /// Every station there ever was on the line and how far along it is.
    pub(super) fn every_station(&self) -> impl Iterator<Item = (usize, f32)> + '_ {
        let towns = self.railway.service.towns.iter().map(|s| s.at);
        (self.land.rail.station().map(|s| s.at).into_iter())
            .chain(towns)
            .enumerate()
    }

    /// Changes whenever a station comes or goes.
    pub fn rail_version(&self) -> u32 {
        let towns = &self.railway.service.towns;
        (towns.len() + towns.iter().filter(|s| s.closed.is_some()).count()) as u32
    }

    fn standing_station(&self, station: usize) -> Option<Station> {
        match station.checked_sub(1) {
            None => self.land.rail.station(),
            Some(i) => {
                let s = self.railway.service.towns.get(i)?;
                s.closed.is_none().then(|| s.place())
            }
        }
    }

    pub(super) fn station_ground(&self, station: usize) -> Option<Footprint> {
        let s = self.standing_station(station)?;
        Some(self.land.rail.building_of(s))
    }

    /// The town's stations, for `World::sites`.
    pub(in crate::world) fn town_stations(&self) -> impl Iterator<Item = Footprint> + '_ {
        (self.railway.service.open()).map(|(_, s)| self.land.rail.building_of(s.place()))
    }

    /// Tells the land where the town's stations stand, after any change to them.
    pub(in crate::world) fn place_stations(&mut self) {
        let towns = self.railway.service.open().map(|(_, s)| s.place());
        let towns = towns.collect();
        self.land.rail.set_town(towns);
        self.railway.roads = None;
    }

    /// The station whose building or platforms hold the point.
    fn rail_station_at(&self, p: Point) -> Option<usize> {
        let near = self.land.rail.nearest(p);
        (0..=self.railway.service.towns.len()).find(|&s| {
            let Some(place) = self.standing_station(s) else {
                return false;
            };
            self.land.rail.building_of(place).contains(p, 0.0)
                || near.is_some_and(|n| {
                    (n.at - place.at).abs() < PLATFORM && n.away < HALF + PLATFORM_WIDE
                })
        })
    }

    pub(in crate::world) fn remove_rail_station(&mut self, station: usize) {
        self.railway.service.towns[station - 1].closed = Some(self.totals.tick);
        self.place_stations();
        self.let_go_of_station(station);
        self.refresh_upkeep();
    }

    /// The standing station of the town's at `at`.
    pub(in crate::world) fn rail_station_like(&self, at: Point) -> Option<usize> {
        (self.railway.service.open())
            .find(|(_, s)| dist(self.land.rail.building_of(s.place()).centre, at) < 0.1)
            .map(|(i, _)| i)
    }

    /// Which of the town's stations stand, one flag each, and the building of one, for the history.
    pub(in crate::world) fn rail_stations_active(&self) -> Vec<bool> {
        let towns = &self.railway.service.towns;
        towns.iter().map(|s| s.closed.is_none()).collect()
    }

    pub(in crate::world) fn rail_station_was(&self, i: usize) -> Footprint {
        let s = self.railway.service.towns[i].place();
        self.land.rail.building_of(s)
    }

    fn town_station_at(&self, x: f32, y: f32) -> Option<usize> {
        self.rail_station_at((x, y)).filter(|&s| s > 0)
    }

    pub(in crate::world) fn bulldoze_rail_station(&mut self, x: f32, y: f32) -> bool {
        let Some(s) = self.town_station_at(x, y) else {
            return false;
        };
        self.remove_rail_station(s);
        true
    }

    pub(in crate::world) fn write_rail_station_bulldoze(
        &self,
        x: f32,
        y: f32,
        out: &mut Vec<f32>,
    ) -> bool {
        let Some(s) = self.town_station_at(x, y) else {
            return false;
        };
        outline(self.station_ground(s).expect("it stands"), out);
        true
    }

    /// How many trains of its own the town runs; None if no station is at the point.
    pub(in crate::world) fn set_trains(&mut self, x: f32, y: f32, units: u32) -> Option<bool> {
        self.rail_station_at((x, y))?;
        let s = &self.railway.service;
        if units > MOST_TRAINS || units == s.units() || self.era < Era::Town {
            return Some(false);
        }
        let now = self.totals.tick;
        // What ran long ago matters to no train any more.
        let old = now.saturating_sub(self.days_to_ticks(1.0));
        let trains = &mut self.railway.service.trains;
        trains.retain(|t| t.0 != now);
        let keep = trains.iter().rposition(|t| t.0 <= old).unwrap_or(0);
        trains.drain(..keep);
        trains.push((now, units));
        self.refresh_upkeep();
        Some(true)
    }

    pub(in crate::world) fn rail_upkeep(&self) -> i64 {
        let s = &self.railway.service;
        s.open().count() as i64 * STATION_UPKEEP + i64::from(s.units()) * TRAIN_UPKEEP
    }

    /// The station at the point as its card shows it.
    pub fn rail_station_info(&self, x: f32, y: f32) -> Option<RailStationInfo> {
        let s = self.rail_station_at((x, y))?;
        let service = &self.railway.service;
        let ticks = self.next_train(s).saturating_sub(self.totals.tick);
        let seconds = ticks as f32 * self.cfg.dt * CLOCK_SECONDS_PER_SIM_SECOND as f32;
        let [today, yesterday] = service.boarded.get(s).copied().unwrap_or_default();
        Some(RailStationInfo {
            state: s == 0,
            joined: self.railway.doors.get(s).is_some_and(Option::is_some),
            trains: service.units(),
            most: MOST_TRAINS,
            upkeep: if s == 0 { 0 } else { STATION_UPKEEP },
            train_upkeep: TRAIN_UPKEEP,
            next: (seconds / 60.0).ceil() as u32,
            waiting: self.waiting_at(s).count() as u32,
            today,
            yesterday,
            ground: self.station_ground(s).expect("it stands").ring().to_vec(),
        })
    }

    /// `[x, y, half_size, front_x, front_y, line_x, line_y, joined, town]` per station: its building,
    /// which turns its front to the town, the middle of its platforms, 1 once a street leads there,
    /// and 1 if the town built it.
    pub fn write_stations(&self, out: &mut Vec<f32>) {
        out.clear();
        for s in 0..=self.railway.service.towns.len() {
            let Some(place) = self.standing_station(s) else {
                continue;
            };
            let b = self.land.rail.building_of(place);
            let (p, _) = self.land.rail.point(place.at);
            let joined = self.railway.doors.get(s).is_some_and(Option::is_some);
            out.extend([b.centre.0, b.centre.1, b.half, b.front.0, b.front.1]);
            out.extend([p.0, p.1, f32::from(joined), f32::from(s > 0)]);
        }
    }

    pub(in crate::world) fn check_service(&self) -> Check {
        let s = &self.railway.service;
        let length = self.land.rail.length();
        let now = self.totals.tick;
        finite(s.towns.iter().map(|t| &t.at), "railway stations")?;
        ensure(
            s.towns.len() <= MOST
                && (s.towns.iter()).all(|t| {
                    (PLATFORM..length - PLATFORM).contains(&t.at)
                        && t.opened <= now
                        && t.closed.is_none_or(|c| (t.opened..=now).contains(&c))
                }),
            "railway stations",
        )?;
        ensure(
            s.trains.iter().all(|t| t.0 <= now && t.1 <= MOST_TRAINS)
                && s.trains.windows(2).all(|w| w[0].0 < w[1].0),
            "trains of the town",
        )?;
        ensure(s.boarded.len() <= MOST + 1, "railway passengers")?;
        self.check_rides()
    }

    /// What trains take in fares per clock hour, as `line_fares` does.
    pub(in crate::world) fn rail_fares(&self) -> i64 {
        let boarded = &self.railway.service.boarded;
        let [today, before] = [0, 1].map(|d| boarded.iter().map(|b| i64::from(b[d])).sum::<i64>());
        let riders = if before > 0 { before } else { today };
        (riders * self.fare().dollars() + 12) / 24
    }

    pub(super) fn rail_day(&self) -> u32 {
        clock_at(self.totals.tick, self.cfg.dt).day
    }
}

fn outline(at: Footprint, out: &mut Vec<f32>) {
    let ring = at.ring();
    for p in ring.iter().chain(ring.first()) {
        out.extend([p.0, p.1]);
    }
}
