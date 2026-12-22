//! Keeping a line's buses spread over its round (ADR 0069). A bus that has caught up with the one
//! ahead waits a little at its stops. Worked out from where the buses are, so nothing is saved.

use super::route::{STOP_S, Visit};
use super::{BUS_SEATS, LineId, Task, Transit};
use crate::agents::AgentState;
use crate::world::World;

/// The longest a bus waits at one stop for the one ahead to get away, seconds: this empty, half of
/// it full, and never more than the second while it holds a car up.
const HOLD_S: f32 = 20.0;
const HOLD_IN_WAY_S: f32 = 10.0;
/// Closer than this share of an even gap is too close. Below one, so that buses which are near
/// enough to even do not slow the whole line down.
const TOO_CLOSE: f32 = 0.9;
/// A car this close behind a bus, front to front, is held up by it, metres.
const IN_WAY_M: f32 = 15.0;
/// How much of what earlier legs took counts on at each call.
const TIMED_KEEP: f32 = 0.95;

impl World {
    /// How far round its line bus `b` is, in seconds by the timetable since the first stop.
    pub(super) fn way_round(&self, b: usize) -> Option<f32> {
        let bus = &self.transit.buses[b];
        let trip = self.transit.loops[bus.line as usize].as_ref()?;
        let v = trip.find(bus.stop, bus.back)?;
        let at = trip.visits[v].at;
        let a = bus.agent as usize;
        let left = match (bus.task, self.agents.state[a]) {
            (Task::Stopped, _) => {
                let dwell = bus.until.saturating_sub(self.totals.tick) as f32 * self.cfg.dt;
                dwell.min(STOP_S) - STOP_S
            }
            (Task::Driving, AgentState::Driving) => {
                let from = self.agents.path_idx[a] as usize;
                trip.left(
                    &self.roads,
                    v,
                    &self.agents.path[a][from..],
                    self.agents.pos[a],
                )
            }
            _ => trip.left(&self.roads, v, &[trip.visits[v].lane], 0.0),
        };
        Some((at - left).rem_euclid(trip.seconds))
    }

    /// Seconds by the timetable from bus `b` to the next of its line ahead, and from the next
    /// one behind to it. `None` if it is alone.
    pub(super) fn bus_gaps(&self, b: usize) -> Option<(f32, f32)> {
        let line = self.transit.buses[b].line;
        let round = self.transit.loops[line as usize].as_ref()?.seconds;
        let here = self.way_round(b)?;
        let (mut ahead, mut behind, mut alone) = (round, round, true);
        for o in self.transit.buses_of(line).filter(|&o| o != b) {
            let mut gap = (self.way_round(o)? - here).rem_euclid(round);
            // Two at one place: the lower number goes first.
            if gap == 0.0 && o > b {
                gap = round;
            }
            ahead = ahead.min(gap);
            behind = behind.min(round - gap);
            alone = false;
        }
        (!alone).then_some((ahead, behind))
    }

    /// Whether bus `b`, ready to leave its stop, waits for the one ahead to get further away.
    pub(super) fn keeps_distance(&self, b: usize) -> bool {
        let bus = &self.transit.buses[b];
        let held = self.totals.tick.saturating_sub(bus.until) as f32 * self.cfg.dt;
        let load = bus.aboard.len() as f32 / BUS_SEATS as f32;
        let mut most = HOLD_S * (1.0 - load.min(1.0) / 2.0);
        if self.cars_wait_behind(b) {
            most = most.min(HOLD_IN_WAY_S);
        }
        if held >= most {
            return false;
        }
        let Some(trip) = &self.transit.loops[bus.line as usize] else {
            return false;
        };
        let even = trip.seconds / self.transit.buses_of(bus.line).count() as f32;
        self.bus_gaps(b)
            .is_some_and(|(ahead, behind)| ahead < (even * TOO_CLOSE).min(behind))
    }

    /// Whether bus `b` holds up a car close behind it, or shuts them out of its road by standing
    /// near the start. Other buses do not count.
    fn cars_wait_behind(&self, b: usize) -> bool {
        let agent = self.transit.buses[b].agent;
        let mut nose = self.agents.pos[agent as usize];
        if nose < IN_WAY_M {
            return true;
        }
        let queue = self.traffic.queue(self.agents.track(agent));
        for &c in queue.iter().skip_while(|&&c| c != agent).skip(1) {
            let c = c as usize;
            if nose - self.agents.pos[c] > IN_WAY_M {
                return false;
            }
            if !self.transit.is_bus(c as u32) {
                return true;
            }
            nose = self.agents.pos[c];
        }
        false
    }

    /// Where `extra` more buses of `line` start: spread over the widest gaps between those it has.
    pub(super) fn starts(&self, line: LineId, extra: usize) -> Vec<Visit> {
        let Some(trip) = &self.transit.loops[line as usize] else {
            return Vec::new();
        };
        let mut at: Vec<f32> = (self.transit.buses_of(line))
            .filter_map(|b| self.way_round(b))
            .collect();
        at.sort_by(f32::total_cmp);
        let mut starts = Vec::new();
        if at.is_empty() && extra > 0 {
            at.push(0.0);
            starts.push(trip.visits[0]);
        }
        // Per bus: the gap up to the next, and how many go into it.
        let mut gaps: Vec<(f32, usize)> = (0..at.len())
            .map(|k| {
                let next = at.get(k + 1).copied().unwrap_or(at[0] + trip.seconds);
                (next - at[k], 0)
            })
            .collect();
        for _ in starts.len()..extra {
            let wide = |&(gap, n): &(f32, usize)| gap / (n + 1) as f32;
            let widest = gaps
                .iter_mut()
                .rev()
                .max_by(|a, b| wide(a).total_cmp(&wide(b)));
            widest.expect("a bus runs").1 += 1;
        }
        for (from, (gap, n)) in at.into_iter().zip(gaps) {
            starts.extend((1..=n).map(|k| trip.nearest(from + gap * k as f32 / (n + 1) as f32)));
        }
        starts
    }

    /// Bus `b` is at its stop, visit `v`: how long it took since its last call goes toward how
    /// long the line's card says a round takes.
    pub(super) fn time_leg(&mut self, b: usize, v: usize) {
        let now = self.totals.tick;
        let bus = &mut self.transit.buses[b];
        let (line, last) = (bus.line as usize, bus.called.replace(now));
        let (Some(trip), Some(last)) = (&self.transit.loops[line], last) else {
            return;
        };
        let before = trip.visits[(v + trip.visits.len() - 1) % trip.visits.len()].at;
        let planned = (trip.visits[v].at - before).rem_euclid(trip.seconds);
        let took = (now - last) as f32 * self.cfg.dt;
        let timed = &mut self.transit.timed;
        if timed.len() <= line {
            timed.resize(line + 1, [0.0; 2]);
        }
        for (sum, leg) in timed[line].iter_mut().zip([took, planned]) {
            *sum = *sum * TIMED_KEEP + leg;
        }
    }
}

impl Transit {
    /// Seconds a round of `line` takes: by the timetable, corrected by how its buses have fared
    /// against it lately. For its card only, as a loaded city has yet to time them.
    pub(super) fn round_s(&self, line: LineId) -> f32 {
        let l = line as usize;
        let table = (self.loops.get(l).and_then(Option::as_ref)).map_or(0.0, |t| t.seconds);
        match self.timed.get(l) {
            Some(&[took, planned]) if planned > 0.0 => table * took / planned,
            _ => table,
        }
    }
}
