//! What the page draws and its cards say about buses (ADR 0069). Read-only.

use super::stops::{kerb_m, stop_ring};
use super::{BUS_UPKEEP, LineId, STOP_COST, Task};
use crate::agents::{AgentId, AgentState};
use crate::citizen::CitizenId;
use crate::clock::CLOCK_SECONDS_PER_SIM_SECOND;
use crate::geometry::Point;
use crate::world::World;
use crate::world::budget::Budget;

/// Floats per stop in `write_bus_stops`.
pub const BUS_STOP_STRIDE: usize = 5;
/// Metres between samples of a line's way, and how far right of the road's middle it is drawn.
const SAMPLE_M: f32 = 6.0;
const DRAW_SIDE: f32 = 1.6;
/// People at a stop stand this far from the kerb, and this far apart, metres.
const BACK_M: f32 = 0.65;
const APART_M: f32 = 0.7;
/// They queue two deep along the pavement from the sign, this many to a row; more squeeze in
/// between them.
const ROW: usize = 16;

/// Where someone is on a trip by bus. The walk from the last stop is an ordinary walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BusLeg {
    ToStop = 1,
    Waiting = 2,
    Aboard = 3,
}

/// A bus line as its card shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct LineInfo {
    pub line: LineId,
    pub budget: Budget,
    pub stops: u32,
    /// Whether buses can go round: it has two stops, and roads joining them both ways.
    pub runs: bool,
    /// Clock minutes a round trip takes, as its buses have fared lately, and between buses.
    pub round: f32,
    pub every: f32,
    pub waiting: u32,
    pub aboard: u32,
    /// Its first stop's place, which its budget is set by.
    pub at: Point,
    /// People who got on today and yesterday.
    pub today: u32,
    pub yesterday: u32,
}

/// Appends a stop's closed outline, `kerb` metres from the middle of its road.
fn push_ring(on: Point, front: Point, kerb: f32, out: &mut Vec<f32>) {
    let ring = stop_ring(on, front, kerb);
    out.extend(ring.iter().chain(&ring[..1]).flat_map(|p| [p.0, p.1]));
}

/// A stop's outline for the edit history, which does not know its road.
pub(in crate::world) fn write_stop_record(on: Point, front: Point, out: &mut Vec<f32>) {
    push_ring(on, front, 4.0, out);
}

impl World {
    /// Writes `[x, y, front_x, front_y, line]` per stop, in line then stop
    /// order, at the kerb it stands on.
    pub fn write_bus_stops(&self, out: &mut Vec<f32>) {
        let t = &self.transit;
        out.clear();
        for &s in t.lines.iter().flatten() {
            let i = s as usize;
            let (x, y) = t.kerb(&self.roads, s);
            out.extend([x, y, t.fx[i], t.fy[i], t.line_of[i] as f32]);
        }
    }

    /// Writes `[line, n, x0, y0, …]` per line that runs: the way its buses drive, round to the
    /// first stop again.
    pub fn write_bus_routes(&self, out: &mut Vec<f32>) {
        out.clear();
        for (l, trip) in self.transit.loops.iter().enumerate() {
            let Some(trip) = trip else {
                continue;
            };
            let start = out.len();
            out.extend([l as f32, 0.0]);
            for (k, leg) in trip.legs.iter().enumerate() {
                let next = trip.visits[(k + 1) % trip.visits.len()];
                for (i, &lane) in leg.iter().enumerate() {
                    let from = if i == 0 { trip.visits[k].halt } else { 0.0 };
                    let to = if i + 1 == leg.len() {
                        next.halt
                    } else {
                        self.roads.lane_len[lane as usize]
                    };
                    let steps = ((to - from) / SAMPLE_M).ceil().max(1.0) as u32;
                    for s in 0..=steps {
                        let d = from + (to - from) * s as f32 / steps as f32;
                        let (x, y) = self.roads.lane_point(lane, d, DRAW_SIDE);
                        out.extend([x, y]);
                    }
                }
            }
            out[start + 1] = ((out.len() - start - 2) / 2) as f32;
        }
    }

    /// Writes `[ok, affordable]`, then, if a stop of `line` asked for at the point has a place,
    /// `[x, y]` per point of its closed outline.
    pub fn write_stop_preview(&self, line: LineId, x: f32, y: f32, out: &mut Vec<f32>) {
        out.clear();
        let spot = self.stop_spot(line, x, y);
        let open = self.era >= crate::Era::Town;
        self.push_placement(spot.is_some() && open, STOP_COST, out);
        if let Some(f) = spot {
            push_ring(f.on, f.front, kerb_m(&self.roads, Some(f.road)), out);
        }
    }

    /// The line number a new bus line gets: one given up, or the next unused.
    pub fn free_line(&self) -> LineId {
        let lines = &self.transit.lines;
        (lines.iter().position(Vec::is_empty)).unwrap_or(lines.len()) as LineId
    }

    /// The line of the bus stop at the point.
    pub fn line_at(&self, x: f32, y: f32) -> Option<LineId> {
        self.stop_at(x, y).map(|s| self.transit.line_of(s))
    }

    /// Line `line`, unless it has no stops.
    pub fn line_info(&self, line: LineId) -> Option<LineInfo> {
        let t = &self.transit;
        let l = line as usize;
        let stops = t.lines.get(l).filter(|s| !s.is_empty())?;
        let units = t.units[l];
        let trip = t.loops.get(l).and_then(Option::as_ref);
        let minutes = |s: f32| s * CLOCK_SECONDS_PER_SIM_SECOND as f32 / 60.0;
        let round = minutes(t.round_s(line));
        let upkeep = if stops.len() > 1 { BUS_UPKEEP } else { 0 };
        Some(LineInfo {
            line,
            budget: Budget {
                units,
                upkeep: i64::from(units) * upkeep,
                unit_upkeep: BUS_UPKEEP,
                jobs: 0,
            },
            stops: stops.len() as u32,
            runs: trip.is_some(),
            at: t.kerb(&self.roads, stops[0]),
            round,
            every: round / units as f32,
            waiting: stops
                .iter()
                .map(|&s| t.waiting[s as usize].len())
                .sum::<usize>() as u32,
            aboard: t
                .buses_of(line)
                .map(|b| t.buses[b].aboard.len())
                .sum::<usize>() as u32,
            today: t.boarded[l][0],
            yesterday: t.boarded[l][1],
        })
    }

    /// How far citizen `c` has come on a trip by bus, and its line; `None` for any other trip.
    pub fn bus_trip(&self, c: CitizenId) -> Option<(BusLeg, LineId)> {
        let ride = self.transit.ride(c)?;
        let agent = self.citizens.agent[c as usize]?;
        let leg = match self.agents.state[agent as usize] {
            AgentState::AtStop => BusLeg::Waiting,
            AgentState::Riding => BusLeg::Aboard,
            _ => BusLeg::ToStop,
        };
        Some((leg, ride.line))
    }

    /// The line and load of the bus in agent slot `agent`.
    pub fn bus_info(&self, agent: AgentId) -> Option<(LineId, u32)> {
        let bus = &self.transit.buses[self.transit.bus_of(agent)?];
        (bus.task != Task::Retired).then_some((bus.line, bus.aboard.len() as u32))
    }

    pub(in crate::world) fn write_stop_bulldoze(&self, x: f32, y: f32, out: &mut Vec<f32>) -> bool {
        let Some(s) = self.stop_at(x, y) else {
            return false;
        };
        let (t, i) = (&self.transit, s as usize);
        let road = t.at[i].map(|(road, _)| road);
        push_ring(
            t.point(s),
            (t.fx[i], t.fy[i]),
            kerb_m(&self.roads, road),
            out,
        );
        true
    }

    /// `[x, y, heading]` of someone waiting at a stop: in a row along the kerb, facing the road.
    pub(in crate::world) fn waiting_pose(&self, c: CitizenId) -> [f32; 3] {
        let t = &self.transit;
        let Some(ride) = t.ride(c) else {
            return [0.0; 3];
        };
        let s = ride.from as usize;
        let queue = &t.waiting[s];
        let k = queue.iter().position(|&w| w == c).unwrap_or(0);
        let (along, lap) = (k / 2 % ROW, k / 2 / ROW % 2);
        let back = BACK_M + (k % 2) as f32 * APART_M;
        let u = 2.6 - (along as f32 + lap as f32 / 2.0) * APART_M;
        let (fx, fy) = (t.fx[s], t.fy[s]);
        let (x, y) = t.kerb(&self.roads, ride.from);
        [x - fy * u - fx * back, y + fx * u - fy * back, fy.atan2(fx)]
    }
}
