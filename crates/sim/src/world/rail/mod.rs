//! The trains on the railway across the map (ADR 0118). They keep to a timetable, so where each is
//! follows from the clock alone and nothing of them is saved. Where a road crosses the track there
//! are barriers, which hold whoever comes along the road while a train goes by.

mod crossings;
mod passengers;
#[cfg(test)]
mod tests;

pub use crossings::LEVEL_CROSSING_STRIDE;
use crossings::{Crossing, WARNING_S};

use super::World;
use super::walking::Door;
use crate::clock::clock_at;
use crate::geometry::Point;

/// Seconds between trains, which come from either end in turn. At night every other pair is left out.
const APART_S: f32 = 300.0;
/// A new town's first people need not wait so long: until a street leads to the station, this many trains
/// run for each of those.
const AT_FIRST: i64 = 4;
const MORNING: u32 = 5;
/// Metres a second, and how fast they gain and lose it.
const SPEED: f32 = 30.0;
const PULL: f32 = 0.8;
/// How long one stands at the station, seconds.
const STANDS_S: f32 = 24.0;
/// Carriages to a train, and metres from the middle of one to the middle of the next.
const CARRIAGES: u32 = 4;
const CARRIAGE_M: f32 = 20.0;
const TRAIN_HALF: f32 = CARRIAGES as f32 * CARRIAGE_M / 2.0;
/// Each way has its own track, this far right of the middle of the line, metres.
const TRACK_M: f32 = 2.1;

/// How finely the line is searched for water, metres.
const BRIDGE_STEP: f32 = 2.0;

/// Floats per carriage in `World::write_trains`.
pub const TRAIN_STRIDE: usize = 6;

/// What the town's roads make of the railway. Worked out again whenever they change.
#[derive(Default)]
pub(super) struct Railway {
    crossings: Vec<Crossing>,
    /// Where people from the station come onto a street, and the station's own door.
    door: Option<(Door, Point)>,
    roads: Option<u32>,
    /// The last tick at which somebody stepped off a train.
    stepped_off: Option<u64>,
    /// The tick after which only the trains of the timetable stop here; None while the station waits for a
    /// new town. The one thing saved of all this.
    pub(super) thins_out: Option<u64>,
}

impl Railway {
    pub(super) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        if let Some(tick) = self.thins_out.filter(|&tick| tick > 0) {
            mix(tick);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Train {
    /// Which of all trains it is, by when it stops here.
    number: i64,
    /// Metres along the line of its middle.
    at: f32,
    /// Whether it goes the way the line runs.
    on: bool,
}

/// Metres before the station (below 0) or past it, `since` seconds after a train comes to a stand.
fn from_station(since: f32) -> f32 {
    let away = |s: f32| {
        let gaining = SPEED / PULL;
        if s < gaining {
            PULL * s * s / 2.0
        } else {
            SPEED * (s - gaining / 2.0)
        }
    };
    if since < 0.0 {
        -away(-since)
    } else {
        away((since - STANDS_S).max(0.0))
    }
}

impl World {
    fn ticks_apart(&self) -> i64 {
        self.secs_to_ticks(APART_S / AT_FIRST as f32) as i64
    }

    /// Whether train `number` runs.
    fn runs(&self, number: i64) -> bool {
        let tick = (number * self.ticks_apart()).max(0) as u64;
        if self.railway.thins_out.is_none_or(|end| tick < end) {
            return true;
        }
        let hour = clock_at(tick, self.cfg.dt).second_of_day / 3600;
        number.rem_euclid(AT_FIRST) == 0
            && (hour >= MORNING || (number / AT_FIRST).rem_euclid(4) < 2)
    }

    /// The trains on the line `ahead` seconds from now.
    fn trains(&self, ahead: f32) -> Vec<Train> {
        let Some(station) = self.land.rail.station() else {
            return Vec::new();
        };
        let length = self.land.rail.length();
        let apart = self.ticks_apart();
        let now = self.totals.tick as i64 + (ahead / self.cfg.dt).round() as i64;
        let longest = (length + 2.0 * TRAIN_HALF) / SPEED + SPEED / PULL + STANDS_S;
        let longest = (longest / self.cfg.dt) as i64;
        ((now - longest).div_euclid(apart)..=(now + longest).div_euclid(apart) + 1)
            .filter(|&number| self.runs(number))
            .filter_map(|number| {
                let gone = from_station((now - number * apart) as f32 * self.cfg.dt);
                // By turns, those of the timetable among themselves.
                let listed = number.rem_euclid(AT_FIRST) == 0;
                let turn = if listed { number / AT_FIRST } else { number };
                let on = turn.rem_euclid(2) == 0;
                let at = station.at + if on { gone } else { -gone };
                let here = at > -TRAIN_HALF && at < length + TRAIN_HALF;
                here.then_some(Train { number, at, on })
            })
            .collect()
    }

    /// Whether a train stands at the station.
    fn train_stands(&self) -> bool {
        let apart = self.ticks_apart();
        let number = (self.totals.tick as i64).div_euclid(apart);
        let since = self.totals.tick as i64 - number * apart;
        !self.land.rail.is_empty()
            && since < self.secs_to_ticks(STANDS_S) as i64
            && self.runs(number)
    }

    /// The tick at which the next train comes to a stand, later than now.
    fn next_train(&self) -> u64 {
        let apart = self.ticks_apart();
        let mut number = (self.totals.tick as i64).div_euclid(apart) + 1;
        while !self.runs(number) {
            number += 1;
        }
        (number * apart) as u64
    }

    /// Looks at the roads again if they have changed.
    pub(super) fn sync_rail(&mut self) {
        if self.railway.roads != Some(self.roads.version) {
            self.railway.roads = Some(self.roads.version);
            self.railway.crossings = self.find_crossings();
            self.railway.door = self.find_station_door();
        }
        let started = self.railway.door.is_some() || !self.first_families_drive();
        if self.railway.thins_out.is_none() && started {
            self.railway.thins_out = Some(self.thin_out_tick());
        }
    }

    /// By when every train now on its way to the station has got there, so that none vanishes. 0 without one.
    fn thin_out_tick(&self) -> u64 {
        let Some(station) = self.land.rail.station() else {
            return 0;
        };
        let far = station.at.max(self.land.rail.length() - station.at) + TRAIN_HALF;
        self.totals.tick + self.secs_to_ticks(far / SPEED + SPEED / PULL + WARNING_S)
    }

    /// `[train, carriage, x, y, heading, last]` per carriage on the line: which train it belongs to, the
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
                ]);
            }
        }
    }

    /// `[x, y, half_size, front_x, front_y, line_x, line_y, joined]` of the station: its building, which
    /// turns its front to the town, the middle of its platforms, and 1 once a street leads there.
    /// Empty without one.
    pub fn write_station(&self, out: &mut Vec<f32>) {
        out.clear();
        let rail = &self.land.rail;
        if let (Some(b), Some(s)) = (rail.building(), rail.station()) {
            let (p, _) = rail.point(s.at);
            let joined = f32::from(self.railway.door.is_some());
            out.extend([b.centre.0, b.centre.1, b.half, b.front.0, b.front.1]);
            out.extend([p.0, p.1, joined]);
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
