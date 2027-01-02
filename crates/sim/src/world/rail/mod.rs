//! The trains on the railway across the map (ADR 0118) and the town's service on it (ADR 0120). They keep
//! to a timetable (`timetable.rs`), so nothing of them is saved. Where a road crosses the track there
//! are barriers, which hold whoever comes along the road while a train goes by.

mod crossings;
mod passengers;
mod placing;
mod ride;
mod stations;
#[cfg(test)]
mod tests;
mod timetable;

use crossings::Crossing;
pub use crossings::LEVEL_CROSSING_STRIDE;
pub(super) use ride::Halt;
pub use stations::{RAIL_STATION_COST, RAIL_STATION_STRIDE, RailStationInfo};
pub(super) use stations::{STATION_UPKEEP, Service};
use timetable::{TRAIN_HALF, Train};

use super::World;
use super::walking::Door;
use crate::geometry::Point;

/// Carriages to a train, and metres from the middle of one to the middle of the next.
const CARRIAGES: u32 = 4;
const CARRIAGE_M: f32 = 20.0;
/// Each way has its own track, this far right of the middle of the line, metres.
const TRACK_M: f32 = 2.1;

/// How finely the line is searched for water, metres.
const BRIDGE_STEP: f32 = 2.0;

/// Floats per carriage in `World::write_trains`.
pub const TRAIN_STRIDE: usize = 7;

/// What the town's roads make of the railway, worked out again whenever they change, and the town's
/// own part of it.
#[derive(Default)]
pub(super) struct Railway {
    crossings: Vec<Crossing>,
    /// Per station, in the order of `every_station`: where people from it come onto a street, and its
    /// own door.
    doors: Vec<Option<(Door, Point)>>,
    roads: Option<u32>,
    /// The last tick at which somebody stepped off a train.
    stepped_off: Option<u64>,
    /// The tick after which only the trains of the timetable stop here; None while the station waits for a
    /// new town. Saved.
    pub(super) thins_out: Option<u64>,
    /// Saved too.
    pub(super) service: Service,
}

impl Railway {
    pub(super) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        if let Some(tick) = self.thins_out.filter(|&tick| tick > 0) {
            mix(tick);
        }
        self.service.hash_into(mix);
    }
}

impl World {
    /// Looks at the roads again if they have changed.
    pub(super) fn sync_rail(&mut self) {
        if self.railway.roads != Some(self.roads.version) {
            self.look_at_rail();
        }
        // With no highway every family comes by train, so the first ones do not wait for the timetable's.
        let reached = self.has_outside_road() && self.railway.doors.iter().any(Option::is_some);
        let started = reached || !self.first_families_travel();
        if self.railway.thins_out.is_none() && started {
            // Those under way still come.
            self.railway.thins_out = Some(self.totals.tick);
        }
    }

    fn look_at_rail(&mut self) {
        self.railway.roads = Some(self.roads.version);
        self.railway.crossings = self.find_crossings();
        self.railway.doors = self.find_station_doors();
    }

    /// `[train, carriage, x, y, heading, last, town]` per carriage on the line: which train it belongs to, the
    /// same one from frame to frame, which one it is from the front, and 1 for the last.
    pub fn write_trains(&self, out: &mut Vec<f32>) {
        out.clear();
        let length = self.land.rail.length();
        for train in self.trains(0.0) {
            let way = if train.on { 1.0 } else { -1.0 };
            for k in 0..CARRIAGES {
                let from_middle = TRAIN_HALF - CARRIAGE_M * (k as f32 + 0.5);
                let at = train.at + way * from_middle;
                if !(0.0..=length).contains(&at) {
                    continue;
                }
                let (p, u) = self.land.rail.point(at);
                let u = (u.0 * way, u.1 * way);
                out.extend([
                    // Small enough for a float to tell each from its neighbours for good.
                    train.number.rem_euclid(1 << 20) as f32,
                    k as f32,
                    p.0 + u.1 * TRACK_M,
                    p.1 - u.0 * TRACK_M,
                    u.1.atan2(u.0),
                    f32::from(k + 1 == CARRIAGES),
                    f32::from(Self::place(train.number) != 0),
                ]);
            }
        }
    }

    /// `[x, y]` per point of the line, from end to end, both past the map; empty without one.
    pub fn write_rail_line(&self, out: &mut Vec<f32>) {
        self.land.rail.write_line(out);
    }

    /// `[ax, ay, bx, by]` per bridge of the line, bank to bank. One that bends is several that meet.
    pub fn write_rail_bridges(&self, out: &mut Vec<f32>) {
        out.clear();
        let rail = &self.land.rail;
        let length = rail.length();
        let wet = |at: f32| at < length && self.land.wet_anywhere(rail.point(at).0, 4.0);
        let mut at = 0.0;
        while at < length {
            if !wet(at) {
                at += BRIDGE_STEP;
                continue;
            }
            let (from, (a, u)) = (at, rail.point(at));
            while wet(at) {
                at += BRIDGE_STEP;
                let (p, _) = rail.point(at);
                let aside = (p.0 - a.0) * u.1 - (p.1 - a.1) * u.0;
                if aside.abs() > 0.4 && at - from > 20.0 {
                    break;
                }
            }
            let (b, _) = rail.point(at.min(length));
            out.extend([a.0, a.1, b.0, b.1]);
        }
    }
}
