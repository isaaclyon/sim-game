//! Buses (ADR 0069): lines of roadside stops, buses that drive them in traffic, and the people
//! who ride.
//!
//! Stops, each line's order, buses, riders and queues at stops are stored, saved and hashed.
//! Where a stop meets the road and the way buses drive between stops are derived from roads and
//! stops, and worked out again whenever either changes.

mod bus;
mod fare;
mod live;
mod platforms;
mod ride;
mod route;
mod spacing;
mod stops;
#[cfg(test)]
mod tests;
mod via;
mod view;

use serde::{Deserialize, Serialize};

use crate::agents::{AgentId, AgentState, Agents};
use crate::check::{Check, below, ensure, finite, lens};
use crate::citizen::CitizenId;
use crate::road::RoadId;

pub use fare::Fare;
pub(in crate::world) use platforms::Berth;
pub(in crate::world) use via::via_at;
pub use view::{BUS_STOP_STRIDE, BusLeg, LineInfo};
pub(in crate::world) use view::{write_stop_record, write_via};

pub type StopId = u32;
pub type LineId = u32;

/// What a stop costs to build, dollars.
pub const STOP_COST: i64 = 500;
/// What a bus and its driver cost to keep per clock hour, dollars.
pub const BUS_UPKEEP: i64 = 90;
/// Buses a new line has; its budget changes them (ADR 0056).
pub const START_BUSES: u32 = 2;
/// People one bus holds.
pub const BUS_SEATS: usize = 40;

/// What a bus is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub(super) enum Task {
    /// Off the road until `Bus::until`, then it starts at its next stop.
    Depot,
    /// On its way to its next stop.
    Driving,
    /// At a stop until `Bus::until`.
    Stopped,
    /// Given up; its agent slot stays dormant until the line gets another bus.
    Retired,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Bus {
    pub(super) agent: AgentId,
    pub(super) line: LineId,
    pub(super) task: Task,
    /// The stop it is at or drives to, and whether on the way back along the line.
    pub(super) stop: StopId,
    pub(super) back: bool,
    pub(super) until: u64,
    pub(super) aboard: Vec<CitizenId>,
    /// The tick it last called at a stop, since it came onto the road. For `Transit::timed`.
    #[serde(skip)]
    called: Option<u64>,
}

/// A citizen's trip by bus, from choosing it until they get off.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::world) struct Ride {
    pub(super) line: LineId,
    pub(super) from: StopId,
    pub(super) to: StopId,
    /// The tick they reached the stop; `u64::MAX` before that.
    pub(super) since: u64,
}

/// Lines, stops, buses and riders. IDs are indices and append-only; a line without stops is
/// free to be used again.
#[derive(Default, Serialize, Deserialize)]
pub struct Transit {
    /// Per line: its stops in order, its buses' budget, and people who got on, today and the
    /// day before.
    pub(super) lines: Vec<Vec<StopId>>,
    pub(super) units: Vec<u32>,
    boarded: Vec<[u32; 2]>,
    day: u32,
    /// Per stop: the point on the road it was set beside, the unit direction from its side to
    /// the road, and its line.
    x: Vec<f32>,
    y: Vec<f32>,
    fx: Vec<f32>,
    fy: Vec<f32>,
    line_of: Vec<LineId>,
    pub(super) active: Vec<bool>,
    /// Pass-through points share stop IDs, never queues or calls. Saved after the world.
    #[serde(skip)]
    pub(super) via: Vec<bool>,
    /// Whether each stop was set on a platform inside its road (ADR 0094). Saved after the world.
    #[serde(skip)]
    pub(super) inner: Vec<bool>,
    /// Per line: a one-direction loop even without vias. Saved after the via flags.
    #[serde(skip)]
    pub(super) looping: Vec<bool>,
    /// What a ride costs. Saved after the world.
    #[serde(skip)]
    pub(in crate::world) fare: Fare,
    /// Whom the fare kept off the bus on their trip, for their cards only.
    #[serde(skip)]
    priced_out: std::collections::BTreeSet<CitizenId>,
    /// People waiting at each stop, first come first.
    waiting: Vec<Vec<CitizenId>>,
    buses: Vec<Bus>,
    /// Per citizen, as far as anyone has ridden: their ride, and the tick until which they
    /// stay off buses after one let them down.
    rides: Vec<Option<Ride>>,
    shun: Vec<u64>,
    /// Bumped when lines, stops or budgets change.
    #[serde(skip)]
    pub version: u32,
    /// Roads and transit versions the derived fields below were worked out for.
    #[serde(skip)]
    key: Option<(u32, u32)>,
    /// Per stop: its road and distance along that road's lane `2k`, if buses can stop there.
    #[serde(skip)]
    at: Vec<Option<(RoadId, f32)>>,
    /// Per line: the round trip, if it has two stops that buses can go between.
    #[serde(skip)]
    pub(super) loops: Vec<Option<route::Loop>>,
    /// Per stop: people who chose a bus from it and are not aboard yet.
    #[serde(skip)]
    headed: Vec<u32>,
    /// Per line: seconds its buses' latest legs took and should have taken by the timetable,
    /// older ones counting less. Only its card reads this.
    #[serde(skip)]
    timed: Vec<[f32; 2]>,
    /// Per line: its round as it is driven now, for people choosing how to go.
    #[serde(skip)]
    live: Vec<live::Live>,
    /// Per agent: whether it is a bus.
    #[serde(skip)]
    is_bus: Vec<bool>,
}

impl Transit {
    pub fn is_bus(&self, a: AgentId) -> bool {
        self.is_bus.get(a as usize) == Some(&true)
    }

    fn mark_bus(&mut self, a: AgentId) {
        let i = a as usize;
        if self.is_bus.len() <= i {
            self.is_bus.resize(i + 1, false);
        }
        self.is_bus[i] = true;
    }

    fn bus_of(&self, a: AgentId) -> Option<usize> {
        if !self.is_bus(a) {
            return None;
        }
        self.buses.iter().position(|b| b.agent == a)
    }

    /// Buses line `l` has, on the road or about to be.
    fn buses_of(&self, l: LineId) -> impl Iterator<Item = usize> + '_ {
        (0..self.buses.len())
            .filter(move |&b| self.buses[b].line == l && self.buses[b].task != Task::Retired)
    }

    pub(super) fn ride(&self, c: CitizenId) -> Option<Ride> {
        self.rides.get(c as usize).copied().flatten()
    }

    pub(super) fn line_of(&self, s: StopId) -> LineId {
        self.line_of[s as usize]
    }

    /// Stop `s`, at `index` of `line`, for the edit history (ADR 0051).
    pub(super) fn record(&self, line: LineId, index: u32, s: StopId) -> super::Record {
        if self.via[s as usize] {
            return super::Record::Via {
                line,
                index,
                on: self.point(s),
            };
        }
        let on = self.point(s);
        let front = (self.fx[s as usize], self.fy[s as usize]);
        if self.inner[s as usize] {
            return super::Record::Platform {
                line,
                index,
                on,
                front,
                looping: self.looping[line as usize],
            };
        }
        if self.looping[line as usize] {
            super::Record::LoopStop {
                line,
                index,
                on,
                front,
            }
        } else {
            super::Record::Stop {
                line,
                index,
                on,
                front,
            }
        }
    }

    fn count_headed(&mut self) {
        self.headed = vec![0; self.active.len()];
        for (c, ride) in self.rides.iter().enumerate() {
            let c = c as CitizenId;
            if let Some(r) = ride.filter(|_| !self.buses.iter().any(|b| b.aboard.contains(&c))) {
                self.headed[r.from as usize] += 1;
            }
        }
    }

    pub(super) fn point(&self, s: StopId) -> crate::geometry::Point {
        (self.x[s as usize], self.y[s as usize])
    }

    pub(super) fn bump(&mut self) {
        self.version = self.version.wrapping_add(1);
    }

    /// Mixes nothing for a city with free buses that never had a line, so it hashes as before buses.
    pub(super) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        if self.fare != Fare::Free {
            mix(u64::MAX - 3 - self.fare as u64);
        }
        if self.lines.is_empty() {
            return;
        }
        let pair = |a: f32, b: f32| u64::from(a.to_bits()) << 32 | u64::from(b.to_bits());
        for (l, stops) in self.lines.iter().enumerate() {
            if self.looping[l] {
                mix(u64::MAX - 1);
            }
            mix(u64::from(self.units[l]) << 32 | stops.len() as u64);
            stops.iter().for_each(|&s| mix(u64::from(s)));
            mix(u64::from(self.boarded[l][0]) << 32 | u64::from(self.boarded[l][1]));
        }
        mix(u64::from(self.day));
        for s in 0..self.active.len() {
            mix(u64::from(self.active[s]) << 32 | u64::from(self.line_of[s]));
            if self.via[s] {
                mix(u64::MAX);
            }
            if self.inner[s] {
                mix(u64::MAX - 2);
            }
            mix(pair(self.x[s], self.y[s]));
            mix(pair(self.fx[s], self.fy[s]));
            mix(self.waiting[s].len() as u64);
            self.waiting[s].iter().for_each(|&c| mix(u64::from(c)));
        }
        for b in &self.buses {
            mix(u64::from(b.agent) << 32 | u64::from(b.line));
            mix((b.task as u64) << 33 | u64::from(b.back) << 32 | u64::from(b.stop));
            mix(b.until);
            mix(b.aboard.len() as u64);
            b.aboard.iter().for_each(|&c| mix(u64::from(c)));
        }
        for (c, ride) in self.rides.iter().enumerate() {
            if let Some(r) = ride {
                mix((c as u64) << 32 | u64::from(r.line));
                mix(u64::from(r.from) << 32 | u64::from(r.to));
                mix(r.since);
            }
            if self.shun[c] > 0 {
                mix(self.shun[c]);
            }
        }
    }

    /// Internal consistency of loaded lines, stops, buses and riders (ADR 0033).
    pub(super) fn check(&self, agents: &Agents, citizens: usize) -> Check {
        let (lines, stops) = (self.lines.len(), self.active.len());
        lens(
            &[self.units.len(), self.boarded.len(), self.looping.len()],
            lines,
            "line fields",
        )?;
        let fields = [
            self.x.len(),
            self.y.len(),
            self.fx.len(),
            self.fy.len(),
            self.line_of.len(),
            self.waiting.len(),
            self.via.len(),
            self.inner.len(),
        ];
        lens(&fields, stops, "stop fields")?;
        let places = self.x.iter().chain(&self.y).chain(&self.fx).chain(&self.fy);
        finite(places, "stop positions")?;
        below(&self.line_of, lines, "stop lines")?;
        below(self.lines.iter().flatten(), stops, "line stops")?;
        let mut listed = vec![false; stops];
        for (l, line) in self.lines.iter().enumerate() {
            ensure(
                line.is_empty() || self.stations(line).next().is_some(),
                "line needs a stop",
            )?;
            for &s in line {
                let i = s as usize;
                let twice = std::mem::replace(&mut listed[i], true);
                ensure(!twice && self.line_of[i] == l as u32, "stops on their line")?;
            }
        }
        ensure(listed == self.active, "standing stops on lines")?;
        ensure(
            (self.units.iter())
                .all(|n| (super::budget::MIN_UNITS..=super::budget::MAX_UNITS).contains(n)),
            "bus budgets in range",
        )?;
        ensure(self.rides.len() == self.shun.len(), "rider fields")?;
        ensure(self.rides.len() <= citizens, "riders")?;
        for r in self.rides.iter().flatten() {
            below([&r.line], lines, "ride lines")?;
            below([&r.from, &r.to], stops, "ride stops")?;
            ensure(
                !self.via[r.from as usize] && !self.via[r.to as usize],
                "ride at a via",
            )?;
        }
        for b in &self.buses {
            below([&b.agent], agents.len(), "bus agents")?;
            below([&b.line], lines, "bus lines")?;
            below([&b.stop], stops, "bus stops")?;
            ensure(!self.via[b.stop as usize], "bus at a via")?;
            let state = agents.state[b.agent as usize];
            ensure(
                match b.task {
                    Task::Driving => {
                        matches!(state, AgentState::Driving | AgentState::Entering)
                    }
                    Task::Stopped => state == AgentState::Driving,
                    Task::Depot | Task::Retired => state == AgentState::Dormant,
                } && agents.citizen[b.agent as usize].is_none(),
                "buses on the road",
            )?;
        }
        // Everyone at a stop or on a bus is there once, and nobody is without being listed.
        let mut seen = vec![false; citizens];
        ensure(
            self.waiting
                .iter()
                .zip(&self.via)
                .all(|(q, &v)| !v || q.is_empty()),
            "waiting at a via",
        )?;
        let queues = (self.waiting.iter()).map(|q| (q, AgentState::AtStop));
        let loads = (self.buses.iter()).map(|b| (&b.aboard, AgentState::Riding));
        for (list, state) in queues.chain(loads) {
            below(list, citizens, "passengers")?;
            for &c in list {
                let i = c as usize;
                ensure(
                    self.ride(c).is_some() && !std::mem::replace(&mut seen[i], true),
                    "passengers with a ride",
                )?;
                let slot = agents.citizen.iter().position(|&o| o == Some(c));
                ensure(
                    slot.is_some_and(|a| agents.state[a] == state),
                    "passengers' places",
                )?;
            }
        }
        let away = (agents.state.iter())
            .filter(|s| matches!(s, AgentState::AtStop | AgentState::Riding))
            .count();
        ensure(
            away == seen.iter().filter(|&&s| s).count(),
            "people at stops and on buses",
        )
    }

    /// Where along `lane`'s road the bus stops on its side are (ADR 0097).
    pub(in crate::world) fn stops_beside<'a>(
        &'a self,
        net: &'a crate::road::RoadNetwork,
        lane: crate::road::LaneId,
    ) -> impl Iterator<Item = f32> + 'a {
        (0..self.active.len()).filter_map(move |i| {
            let at = self.at.get(i).copied()??;
            let front = (self.fx[i], self.fy[i]);
            let here = self.active[i] && !self.via[i] && at.0 == lane / 2;
            (here && platforms::lane_beside(net, at, front) == lane).then_some(at.1)
        })
    }

    /// Whether any active bus stop is within `radius` metres of `pt` (ADR 0097).
    pub(in crate::world) fn has_stop_near(&self, pt: crate::geometry::Point, radius: f32) -> bool {
        let r2 = radius * radius;
        (0..self.active.len()).any(|i| {
            self.active[i]
                && !self.via[i]
                && (self.x[i] - pt.0).powi(2) + (self.y[i] - pt.1).powi(2) <= r2
        })
    }
}
