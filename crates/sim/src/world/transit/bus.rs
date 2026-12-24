//! Buses on the road (ADR 0069). A bus drives, queues and crosses like any car; it differs in
//! where it stops, and in going on from there.

use super::{Bus, LineId, Task};
use crate::agents::{AgentId, AgentState};
use crate::clock::clock_at;
use crate::world::World;
use crate::world::trips::RETRY_AFTER_S;

/// Seconds at a stop, and more for each person getting on or off.
const DWELL_S: f32 = 4.0;
const DOOR_S: f32 = 0.5;
/// Seconds between a line's buses setting out.
const APART_S: f32 = 3.0;
/// A bus this close to its stop is there, metres.
const THERE: f32 = 0.05;
/// Waiting people look at the time every so many ticks.
const PATIENCE_TICKS: u64 = 32;

impl World {
    /// Gives every line that runs the buses it is paid for, new ones in its widest gaps.
    pub(super) fn staff_lines(&mut self) {
        for l in 0..self.transit.lines.len() {
            let line = l as LineId;
            let have = self.transit.buses_of(line).count();
            let want = self.transit.units[l] as usize;
            let starts = self.starts(line, want.saturating_sub(have));
            for (k, v) in starts.into_iter().enumerate() {
                let wait = (k + 1) as f32 * APART_S;
                let bus = Bus {
                    agent: 0,
                    line,
                    task: Task::Depot,
                    stop: v.stop,
                    back: v.back,
                    until: self.totals.tick + (wait / self.cfg.dt).round() as u64,
                    aboard: Vec::new(),
                    called: None,
                };
                let t = &mut self.transit;
                let retired = (t.buses.iter()).position(|b| b.task == Task::Retired);
                if let Some(b) = retired {
                    t.buses[b] = Bus {
                        agent: t.buses[b].agent,
                        ..bus
                    };
                    continue;
                }
                let agent = self.agents.push(0);
                self.agents.state[agent as usize] = AgentState::Dormant;
                self.transit.mark_bus(agent);
                self.agents.kerb[agent as usize] = true;
                self.transit.buses.push(Bus { agent, ..bus });
            }
        }
    }

    /// Takes buses off the road whose line stopped running or whose way has changed; the latter
    /// start again at their next stop.
    pub(super) fn check_buses(&mut self) {
        for b in 0..self.transit.buses.len() {
            let bus = &self.transit.buses[b];
            if bus.task == Task::Retired {
                continue;
            }
            let Some(trip) = &self.transit.loops[bus.line as usize] else {
                self.retire_bus(b);
                continue;
            };
            let v = trip.find(bus.stop, bus.back);
            let next = trip.visits[v.unwrap_or(0)];
            let a = bus.agent as usize;
            let same = self.agents.path[a].last() == Some(&next.lane)
                && self.agents.walk_end[a] == next.halt;
            let ok = v.is_some() && (same || bus.task == Task::Depot);
            let bus = &mut self.transit.buses[b];
            (bus.stop, bus.back) = (next.stop, next.back);
            if !ok {
                self.take_bus_off(b);
                self.transit.buses[b].task = Task::Depot;
                self.transit.buses[b].until =
                    self.totals.tick + (APART_S / self.cfg.dt).round() as u64;
            }
        }
    }

    /// Takes bus `b` out of every traffic list.
    pub(super) fn take_bus_off(&mut self, b: usize) {
        let agent = self.transit.buses[b].agent;
        let a = agent as usize;
        if self.agents.state[a] == AgentState::Driving {
            self.traffic.remove(agent, &self.agents);
        }
        self.entering.retain(|&v| v != agent);
        self.agents.state[a] = AgentState::Dormant;
        self.agents.cleared[a] = false;
        self.agents.halt[a] = f32::INFINITY;
    }

    /// Bus `b` leaves its line for good. Anyone still aboard starts their trip again.
    fn retire_bus(&mut self, b: usize) {
        self.take_bus_off(b);
        self.transit.buses[b].task = Task::Retired;
        for c in self.transit.buses[b].aboard.clone() {
            self.retry_citizen_trip(c);
        }
    }

    /// Called instead of parking a bus whose route was lost: stuck, or a road edit. It starts
    /// again at its next stop, with the people it carries.
    pub(in crate::world) fn bus_lost(&mut self, agent: AgentId) {
        let Some(b) = self.transit.bus_of(agent) else {
            return;
        };
        let a = agent as usize;
        self.agents.state[a] = AgentState::Dormant;
        self.agents.cleared[a] = false;
        self.agents.halt[a] = f32::INFINITY;
        self.transit.buses[b].task = Task::Depot;
        self.transit.buses[b].until = self.totals.tick + self.secs_to_ticks(RETRY_AFTER_S);
    }

    /// One tick of every bus, before traffic moves: setting out, stopping and going on.
    pub(in crate::world) fn tick_transit(&mut self) {
        self.traffic.clear_halts();
        if self.transit.lines.is_empty() {
            return;
        }
        let now = self.totals.tick;
        let day = clock_at(now, self.cfg.dt).day;
        if std::mem::replace(&mut self.transit.day, day) != day {
            for b in &mut self.transit.boarded {
                *b = [0, b[0]];
            }
        }
        for b in 0..self.transit.buses.len() {
            let bus = &self.transit.buses[b];
            let (a, due) = (bus.agent as usize, bus.until <= now);
            match bus.task {
                Task::Depot if due => self.start_bus(b),
                Task::Driving if self.at_stop(a) => self.call_at_stop(b),
                Task::Stopped if due && self.keeps_distance(b) => self.board_late(b),
                Task::Stopped if due => self.go_on(b),
                _ => {}
            }
            if self.agents.state[a] == AgentState::Driving && self.on_last_lane(a) {
                self.traffic.mark_halt(self.agents.lane[a]);
            }
        }
        if now.is_multiple_of(PATIENCE_TICKS) {
            self.give_up_waiting();
        }
    }

    pub(in crate::world) fn on_last_lane(&self, a: usize) -> bool {
        self.agents.path_idx[a] as usize + 1 == self.agents.path[a].len()
    }

    fn at_stop(&self, a: usize) -> bool {
        self.agents.state[a] == AgentState::Driving
            && self.on_last_lane(a)
            && self.agents.pos[a] >= self.agents.halt[a] - THERE
    }

    /// Bus `b` comes onto the road its next stop is on.
    fn start_bus(&mut self, b: usize) {
        let bus = &self.transit.buses[b];
        let Some(trip) = &self.transit.loops[bus.line as usize] else {
            return;
        };
        let Some(v) = trip.find(bus.stop, bus.back) else {
            return;
        };
        let (next, agent) = (trip.visits[v], bus.agent);
        let a = agent as usize;
        self.agents.path[a].clear();
        self.agents.path[a].push(next.lane);
        self.agents.path_idx[a] = 0;
        self.agents.node[a] = self.roads.lane_from[next.lane as usize];
        self.agents.dest[a] = self.roads.lane_to[next.lane as usize];
        self.agents.speed[a] = 0.0;
        self.agents.walk_end[a] = next.halt;
        self.agents.halt[a] = next.halt;
        self.agents.inner[a] = self.transit.platform_of(&self.roads, next.stop).is_some();
        self.agents.state[a] = AgentState::Entering;
        self.entering.push(agent);
        self.transit.buses[b].task = Task::Driving;
        self.transit.buses[b].called = None;
    }

    /// Bus `b` stops: people get off and on.
    fn call_at_stop(&mut self, b: usize) {
        let bus = &self.transit.buses[b];
        let (line, stop, back, agent) = (bus.line, bus.stop, bus.back, bus.agent);
        let Some(v) = (self.transit.loops[line as usize].as_ref()).and_then(|t| t.find(stop, back))
        else {
            return;
        };
        self.agents.speed[agent as usize] = 0.0;
        let leaving =
            self.transit.buses_of(line).count() as u32 > self.transit.units[line as usize];
        let off = self.let_off(b, v, leaving);
        if leaving {
            self.retire_bus(b);
            return;
        }
        self.time_leg(b, v);
        let on = self.let_on(b, v);
        let dwell = self.secs_to_ticks(DWELL_S + DOOR_S * (off + on) as f32);
        let bus = &mut self.transit.buses[b];
        bus.task = Task::Stopped;
        bus.until = self.totals.tick + dwell;
    }

    /// Whoever comes while bus `b` waits at its stop gets on.
    fn board_late(&mut self, b: usize) {
        let bus = &self.transit.buses[b];
        if self.transit.waiting[bus.stop as usize].is_empty() {
            return;
        }
        let trip = self.transit.loops[bus.line as usize].as_ref();
        if let Some(v) = trip.and_then(|t| t.find(bus.stop, bus.back)) {
            self.let_on(b, v);
        }
    }

    /// Bus `b` takes whoever came meanwhile and drives on to its next stop.
    fn go_on(&mut self, b: usize) {
        let bus = &self.transit.buses[b];
        let (line, a, agent) = (bus.line as usize, bus.agent as usize, bus.agent);
        let Some(v) = (self.transit.loops[line].as_ref()).and_then(|t| t.find(bus.stop, bus.back))
        else {
            return;
        };
        self.let_on(b, v);
        let trip = self.transit.loops[line].as_ref().expect("just found");
        let next = trip.visits[(v + 1) % trip.visits.len()];
        self.agents.path[a].clone_from(&trip.legs[v]);
        self.agents.path_idx[a] = 0;
        self.agents.stuck_ticks[a] = 0;
        self.agents.walk_end[a] = next.halt;
        self.agents.halt[a] = next.halt;
        self.agents.inner[a] = self.transit.platform_of(&self.roads, next.stop).is_some();
        self.agents.dest[a] = self.roads.lane_to[next.lane as usize];
        let bus = &mut self.transit.buses[b];
        (bus.task, bus.stop, bus.back) = (Task::Driving, next.stop, next.back);
        self.traffic.wake(self.agents.track(agent));
        self.settle_entered(agent);
    }
}
