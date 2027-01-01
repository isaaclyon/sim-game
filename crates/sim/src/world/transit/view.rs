//! What the page draws and its cards say about buses (ADR 0069). Read-only.

use super::platforms::Berth;
use super::stops::stop_ring;
use super::{BUS_UPKEEP, Fare, LineId, STOP_COST, Task};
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
    /// Calls in one direction only, including a legacy line guided by vias.
    pub looping: bool,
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
    /// What a ride costs on every line, and what this one takes per clock hour.
    pub fare: Fare,
    pub fares: i64,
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
        for &s in t.lines.iter().flatten().filter(|&&s| !t.via[s as usize]) {
            let i = s as usize;
            let (x, y) = t.kerb(&self.roads, s);
            out.extend([x, y, t.fx[i], t.fy[i], t.line_of[i] as f32]);
        }
    }

    /// Writes `[line, n, x0, y0, …]` per round trip back to the first stop, including
    /// one-stop drafts with pass-through points.
    pub fn write_bus_routes(&self, out: &mut Vec<f32>) {
        out.clear();
        for (l, trip) in self.transit.loops.iter().enumerate() {
            // Show the route so far even before the second stop begins service.
            let t = &self.transit;
            let draft = if trip.is_none() && t.lines[l].len() > 1 {
                t.plan(&self.roads, &t.lines[l], None)
            } else {
                None
            };
            let Some(trip) = trip.as_ref().or(draft.as_ref()) else {
                continue;
            };
            let start = out.len();
            out.extend([l as f32, 0.0]);
            self.write_trip(trip, out);
            out[start + 1] = ((out.len() - start - 2) / 2) as f32;
        }
    }

    /// Append samples of the whole trip. For a draft, report float counts up to the new
    /// leg and up to its end, so the page can distinguish the return journey.
    fn write_trip(&self, trip: &super::route::Loop, out: &mut Vec<f32>) -> (usize, usize) {
        let start = out.len();
        let mut before = 0;
        let mut end = 0;
        for (k, leg) in trip.legs.iter().enumerate() {
            let next = trip.visits[(k + 1) % trip.visits.len()];
            let leg_start = out.len();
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
            if next.stop == u32::MAX {
                before = leg_start - start;
                end = out.len() - start;
            }
        }
        (before, end)
    }

    /// `[line,x,y]` per pass-through point, on the road centreline.
    pub fn write_bus_vias(&self, out: &mut Vec<f32>) {
        out.clear();
        let t = &self.transit;
        for &s in t.lines.iter().flatten().filter(|&&s| t.via[s as usize]) {
            let (x, y) = t.point(s);
            out.extend([t.line_of(s) as f32, x, y]);
        }
    }

    pub fn first_stop_at(&self, line: LineId, x: f32, y: f32) -> bool {
        let t = &self.transit;
        self.stop_at(x, y).is_some_and(|s| {
            t.lines
                .get(line as usize)
                .and_then(|l| t.stations(l).next())
                == Some(s)
        })
    }

    /// `[ok, affordable, why not, outline floats, start and end floats of new leg, floats of the
    /// walk]`, closed outline, the draft round trip, then the walk from the kerb to a platform. All
    /// are sampled `[x,y]`. Why not: 1 no bus route there and back, 2 no crossing near a platform.
    pub fn write_stop_preview(&self, line: LineId, x: f32, y: f32, via: bool, out: &mut Vec<f32>) {
        out.clear();
        out.resize(7, 0.);
        let mut walk = Vec::new();
        let on = if via {
            (self.via_spot(line, x, y))
                .inspect(|&p| write_via(p, out))
                .map(|p| (p, None, true))
        } else {
            self.stop_spot(line, x, y).map(|f| {
                push_ring(f.on, f.front, f.edge_m(&self.roads), out);
                walk = self.walk_to(&f);
                let near = f.berth != Berth::Platform || !walk.is_empty();
                (f.on, f.lane(&self.roads), near)
            })
        };
        let crossed = on.is_none_or(|(.., near)| near);
        let plan = on.and_then(|(p, lane, _)| self.extension(line, p, lane, via));
        let unreachable = on.is_some()
            && plan.is_none()
            && self
                .transit
                .lines
                .get(line as usize)
                .is_some_and(|l| !l.is_empty());
        let affordable = via || self.can_afford(STOP_COST);
        out[0] = u8::from(
            on.is_some() && crossed && !unreachable && affordable && self.era >= crate::Era::Town,
        ) as f32;
        out[1] = u8::from(affordable) as f32;
        out[2] = if crossed {
            f32::from(u8::from(unreachable))
        } else {
            2.0
        };
        out[3] = (out.len() - 7) as f32;
        if let Some(trip) = plan {
            let (before, end) = self.write_trip(&trip, out);
            out[4] = before as f32;
            out[5] = end as f32;
        }
        out[6] = 2.0 * walk.len() as f32;
        out.extend(walk.iter().flat_map(|&(x, y)| [x, y]));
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
        let stops: Vec<_> = t.stations(t.lines.get(l)?).collect();
        if stops.is_empty() {
            return None;
        }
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
            looping: t.is_loop(line),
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
            fare: t.fare,
            fares: self.line_fares(line),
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
        let Some(s) = self.point_at(x, y) else {
            return false;
        };
        let (t, i) = (&self.transit, s as usize);
        if t.via[i] {
            write_via(t.point(s), out);
            return true;
        }
        push_ring(
            t.point(s),
            (t.fx[i], t.fy[i]),
            t.edge_of(&self.roads, s),
            out,
        );
        true
    }

    /// `[x, y, heading]` of someone waiting at a stop: in a row along the kerb, facing the road.
    pub(in crate::world) fn waiting_pose(&self, c: CitizenId) -> [f32; 3] {
        let t = &self.transit;
        let Some(ride) = t.ride(c) else {
            return (self.by_train(c)).map_or([0.0; 3], |r| self.platform_pose(c, r.waits_at()));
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

pub(in crate::world) fn write_via((x, y): Point, out: &mut Vec<f32>) {
    out.extend([x - 3., y, x, y - 3., x + 3., y, x, y + 3., x - 3., y]);
}
