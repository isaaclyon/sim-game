//! Actuated signal timing and the signal snapshot (ADR 0009).

use super::{Junctions, Turn, next_lane, reverse, ticks};
use crate::agents::Agents;
use crate::road::{LaneId, NodeId, RoadNetwork};
use crate::traffic::{Track, Traffic};

const MIN_GREEN_S: f32 = 8.0;
const MAX_GREEN_S: f32 = 40.0;
/// Green is extended while a car will reach the stop line within this, seconds.
const GAP_OUT_S: f32 = 3.0;
/// A car this close to the stop line, seconds, calls for its phase.
const DEMAND_S: f32 = 15.0;
const PROTECTED_LEFT_S: f32 = 6.0;
/// A protected left lasts this long while more left-turners keep coming (ADR 0064).
const MAX_PROTECTED_LEFT_S: f32 = 15.0;
/// A left-turner waiting this long on green earns a protected-left phase, seconds.
const LEFT_STARVED_S: f32 = 20.0;
/// The same where left turns go before the rest: of its green, when the next one begins.
const LEFT_MISSED_S: f32 = 10.0;

/// A green is not extended past this while a left-turn lane is full, seconds.
const LEFT_FULL_S: f32 = 20.0;
/// This many cars in a left-turn lane when its green starts go first, on one of their own.
const LEFT_QUEUE: usize = 2;

impl Junctions {
    /// Advances every signal one tick: actuated green between a min and a max, empty phases
    /// skipped, and a protected left inserted when left-turners have waited too long.
    pub fn update_signals(
        &mut self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        dt: f32,
    ) {
        for i in 0..self.signals.len() {
            let node = self.signals[i];
            let n = node as usize;
            self.elapsed[n] += 1;
            self.closing[n] = false;
            let elapsed = self.elapsed[n];
            let g = self.phase[n];
            let groups = self.groups[n];
            // A bus that turns over the tracks beside it goes on a green like that too (ADR 0094).
            let over = self.any_over && self.over_waits(net, traffic, agents, node, g, dt);
            if self.protected[n] {
                let more = elapsed < ticks(MAX_PROTECTED_LEFT_S, dt)
                    && (over || self.left_coming(net, traffic, agents, node, g, dt));
                if elapsed >= ticks(PROTECTED_LEFT_S, dt) && !more {
                    if self.left_first(net, node, g) {
                        self.switch(n, g, false);
                        continue;
                    }
                    let next = (1..groups)
                        .map(|k| (g + k) % groups)
                        .find(|&h| self.demand(net, traffic, agents, node, h, DEMAND_S, dt))
                        .unwrap_or((g + 1) % groups);
                    self.start(net, traffic, agents, node, next, dt);
                }
                continue;
            }
            if elapsed < ticks(MIN_GREEN_S, dt) {
                continue;
            }
            if over && !self.walkers_on[n] {
                self.switch(n, g, true);
                continue;
            }
            let Some(next) = (1..groups)
                .map(|k| (g + k) % groups)
                .find(|&h| self.demand(net, traffic, agents, node, h, DEMAND_S, dt))
                // People who missed this green get another only after a change.
                .or((self.walk_call[n] & group_bit(g) != 0).then_some((g + 1) % groups))
            else {
                continue; // Nobody else is waiting: rest in green.
            };
            // Not walkers of this group: one kept from starting now waits for its next green.
            let extend = self.cars_coming(net, traffic, agents, node, g, GAP_OUT_S, dt);
            let extend = extend
                && !(!net.bay_lanes().is_empty()
                    && elapsed > ticks(LEFT_FULL_S, dt)
                    && self.left_full(net, traffic, agents, node, g));
            if extend && elapsed < ticks(MAX_GREEN_S, dt) {
                continue;
            }
            if self.walkers_on[n] {
                self.closing[n] = true;
                continue;
            }
            if !self.left_first(net, node, g)
                && self.left_starved(net, traffic, agents, node, g, LEFT_STARVED_S, dt)
            {
                self.switch(n, g, true);
            } else {
                self.start(net, traffic, agents, node, next, dt);
            }
        }
    }

    /// Gives `group` its green: first to cars queued in its left-turn lanes, if it has any, or
    /// held up turning left on an arm without one (ADR 0095).
    fn start(
        &mut self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        node: NodeId,
        group: u8,
        dt: f32,
    ) {
        let first = !net.bay_lanes().is_empty()
            && (self.left_queues(net, traffic, agents, node, group)
                || self.left_first(net, node, group)
                    && self.left_starved(net, traffic, agents, node, group, LEFT_MISSED_S, dt));
        self.switch(node as usize, group, first);
    }

    /// Whether a left-turn lane of `group` is full, so that the next cars for it stand in the way.
    fn left_full(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        node: NodeId,
        group: u8,
    ) -> bool {
        net.out_lanes(node).iter().map(|&l| reverse(l)).any(|l| {
            self.group[l as usize] == group
                && Self::left_lane(net, traffic, agents, l)
                    .is_some_and(|waiting| waiting >= net.bay_room(l))
        })
    }

    /// Whether `group` has a left-turn lane, so that left turns go before the rest and not after.
    fn left_first(&self, net: &RoadNetwork, node: NodeId, group: u8) -> bool {
        !net.bay_lanes().is_empty()
            && (net.out_lanes(node).iter().map(|&l| reverse(l)))
                .any(|l| self.group[l as usize] == group && net.bays(l)[0].is_some())
    }

    /// Whether a bus of `group` is about to stand at its line and `turns_over`.
    #[cold]
    fn over_waits(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        node: NodeId,
        group: u8,
        dt: f32,
    ) -> bool {
        self.group_tracks(net, node, group).any(|track| {
            traffic.waiting(track, agents).is_some_and(|b| {
                let left = self.stop[track.lane as usize] - agents.pos[b as usize];
                left / agents.speed[b as usize].max(0.5) < GAP_OUT_S
                    && self
                        .next_track(net, traffic, agents, b, dt)
                        .is_some_and(|nx| {
                            self.turns_over(net, track, nx.lane, agents.kerb[b as usize])
                                && self.exit_clear(net, traffic, agents, nx)
                        })
            })
        })
    }

    fn switch(&mut self, n: usize, phase: u8, protected: bool) {
        self.phase[n] = phase;
        self.protected[n] = protected;
        self.elapsed[n] = 0;
        if !protected {
            self.walk_call[n] &= !group_bit(phase);
        }
    }

    /// Arriving tracks of signal group `group` at `node`.
    fn group_tracks<'a>(
        &'a self,
        net: &'a RoadNetwork,
        node: NodeId,
        group: u8,
    ) -> impl Iterator<Item = Track> + 'a {
        net.out_lanes(node)
            .iter()
            .map(|&l| reverse(l))
            .filter(move |&l| self.group[l as usize] == group)
            .flat_map(|l| Track::of(net, l))
    }

    /// Whether anyone, in a car or on foot, wants `group` to go; `horizon` as `cars_coming`.
    #[allow(clippy::too_many_arguments)] // As `cars_coming`.
    fn demand(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        node: NodeId,
        group: u8,
        horizon: f32,
        dt: f32,
    ) -> bool {
        self.walk_call[node as usize] & group_bit(group) != 0
            || self.cars_coming(net, traffic, agents, node, group, horizon, dt)
    }

    /// True if a car on `group` will reach its stop line within `horizon` seconds and has
    /// somewhere to go. Green for a car whose exit is full, or a bus at its stop, would be wasted.
    #[allow(clippy::too_many_arguments)] // Read-only context, then which cars to ask about.
    pub(super) fn cars_coming(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        node: NodeId,
        group: u8,
        horizon: f32,
        dt: f32,
    ) -> bool {
        self.group_tracks(net, node, group).any(|track| {
            traffic.waiting(track, agents).is_some_and(|b| {
                (self.stop[track.lane as usize] - agents.pos[b as usize])
                    / agents.speed[b as usize].max(0.5)
                    < horizon
                    && self
                        .next_track(net, traffic, agents, b, dt)
                        .map_or(agents.halt[b as usize] == f32::INFINITY, |nx| {
                            self.exit_clear(net, traffic, agents, nx)
                        })
            })
        })
    }

    /// Whether a left-turner of `group` has given way at its line for `waited` seconds.
    #[allow(clippy::too_many_arguments)] // As `cars_coming`.
    fn left_starved(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        node: NodeId,
        group: u8,
        waited: f32,
        dt: f32,
    ) -> bool {
        let limit = ticks(waited, dt);
        self.group_tracks(net, node, group).any(|track| {
            traffic.waiting(track, agents).is_some_and(|b| {
                agents.stuck_ticks[b as usize] as u32 >= limit
                    && next_lane(agents, b)
                        .is_some_and(|nx| self.turn(track.lane, nx) == Turn::Left)
            })
        })
    }

    /// Whether cars are still queued in a left-turn lane of `group` (ADR 0095).
    fn left_queues(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        node: NodeId,
        group: u8,
    ) -> bool {
        net.out_lanes(node).iter().any(|&out| {
            let lane = reverse(out);
            self.group[lane as usize] == group
                && Self::left_lane(net, traffic, agents, lane).is_some_and(|n| n >= LEFT_QUEUE)
        })
    }

    /// How many cars wait in the left-turn lane of `lane`, but for those on their way over; None
    /// without one.
    fn left_lane(
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        lane: LaneId,
    ) -> Option<usize> {
        let track = Track::new(lane, net.bays(lane)[0]?);
        let waits = |&&b: &&u32| !agents.cleared[b as usize];
        Some(traffic.queue(track).iter().filter(waits).count())
    }

    /// Whether a left-turner of `group` is about to reach its stop line and could cross.
    fn left_coming(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        node: NodeId,
        group: u8,
        dt: f32,
    ) -> bool {
        self.group_tracks(net, node, group).any(|track| {
            traffic.waiting(track, agents).is_some_and(|b| {
                (self.stop[track.lane as usize] - agents.pos[b as usize])
                    / agents.speed[b as usize].max(0.5)
                    < GAP_OUT_S
                    && self
                        .next_track(net, traffic, agents, b, dt)
                        .is_some_and(|nx| {
                            self.turn(track.lane, nx.lane) == Turn::Left
                                && self.exit_clear(net, traffic, agents, nx)
                        })
            })
        })
    }

    /// Writes `[x, y, heading, state]` per signalised approach; state 0 = red, 1 = green,
    /// 2 = protected-left green.
    pub fn write_signal_snapshot(&self, net: &RoadNetwork, side: f32, out: &mut Vec<f32>) {
        out.clear();
        for &node in &self.signals {
            let n = node as usize;
            for &l in net.out_lanes(node) {
                let lane = reverse(l);
                if !net.drives(lane) {
                    continue; // Nobody drives up to it.
                }
                // On the pavement, however wide the road.
                let side = side.max(net.road_class(lane / 2).half_m());
                let (x, y) = net.lane_point(lane, self.kerb(net, lane), side);
                let state = match (
                    self.group[lane as usize] == self.phase[n],
                    self.protected[n],
                ) {
                    (false, _) => 0.0,
                    (true, false) => 1.0,
                    (true, true) => 2.0,
                };
                out.extend([x, y, net.lane_heading(lane, self.kerb(net, lane)), state]);
            }
        }
    }

    /// Mixes signal state into a state hash.
    pub fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        for &node in &self.signals {
            let n = node as usize;
            mix(self.phase[n] as u64 | (self.protected[n] as u64) << 8);
            mix(self.elapsed[n] as u64);
            mix(self.walk_call[n] as u64);
        }
    }
}

/// A signal group's bit in `walk_call`. Nodes with more than 32 approaches share the top bit.
pub(super) fn group_bit(group: u8) -> u32 {
    1 << group.min(31)
}
