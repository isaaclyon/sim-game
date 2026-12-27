//! Movement rules: turns, conflicts, right of way, and whether a car may cross (ADR 0009).

use std::f32::consts::{FRAC_PI_4, PI};

use super::{Control, Junctions, Light, Turn, Verdict, next_lane, reverse, ticks, wrap};
use crate::agents::{AgentId, Agents};
use crate::road::{LaneId, NodeId, RoadNetwork};
use crate::traffic::{SPACING, Track, Traffic};

/// Gap a yielding car needs before a priority car arrives, seconds. It shrinks from the max to
/// the min over `PATIENCE_S` of waiting, so side roads can't starve.
const MAX_GAP_S: f32 = 4.0;
const MIN_GAP_S: f32 = 1.0;
const PATIENCE_S: f32 = 20.0;
/// How long a car on a smaller road waits before traffic on a bigger one stops to let it in,
/// seconds. Longer than `PATIENCE_S`, or a busy main road keeps stopping for its side streets;
/// well under `Config::stuck_limit_s`, or they never empty.
const SIDE_PATIENCE_S: f32 = 40.0;
/// An exit lane whose last car moves at least this fast, m/s, is flowing.
const MOVING: f32 = 3.0;

impl Turn {
    /// From a road arriving with one heading to one leaving with another, radians.
    pub(crate) fn between(arriving: f32, leaving: f32) -> Self {
        let t = wrap(leaving - arriving + PI) - PI;
        if t.abs() < FRAC_PI_4 {
            Self::Straight
        } else if t < 0.0 && t > -5.0 * PI / 6.0 {
            Self::Right
        } else {
            Self::Left
        }
    }
}

impl Junctions {
    pub fn turn(&self, from: LaneId, to: LaneId) -> Turn {
        Turn::between(self.heading[from as usize], self.departure[to as usize])
    }

    /// True if movements `a1 → b1` and `a2 → b2` through the same node can collide.
    pub(super) fn conflicts(&self, a1: Track, b1: Track, a2: Track, b2: Track) -> bool {
        if a1 == a2 {
            return false; // Same track: the queue keeps them in order.
        }
        if b1 == b2 {
            return true; // Merging into the same exit.
        }
        let p1 = self.chord_start(a1);
        let q1 = self.chord_end(b1);
        let p2 = self.chord_start(a2);
        let q2 = self.chord_end(b2);
        // Two chords cross iff exactly one end of the second lies on the arc p1 → q1.
        let arc = wrap(q1 - p1);
        let inside = |x: f32| {
            let d = wrap(x - p1);
            d > 0.0 && d < arc
        };
        inside(p2) != inside(q2)
    }

    pub(super) fn light(&self, node: NodeId, lane: LaneId, turn: Turn) -> Light {
        let n = node as usize;
        if self.control[n] != Control::Signal {
            return Light::Uncontrolled;
        }
        if self.group[lane as usize] != self.phase[n] {
            Light::Red
        } else if !self.protected[n] {
            Light::Green
        } else if turn == Turn::Straight {
            Light::Red
        } else {
            Light::Protected
        }
    }

    /// True if a car going `a → a_next` must give way to one going `b → b_next`.
    pub(super) fn must_yield(
        &self,
        net: &RoadNetwork,
        node: NodeId,
        (a, a_turn, a_light): (LaneId, Turn, Light),
        (b, b_next): (LaneId, LaneId),
    ) -> bool {
        let b_turn = self.turn(b, b_next);
        let rel = wrap(self.arrive_angle(b) - self.arrive_angle(a));
        let opposite = (rel - PI).abs() < PI / 6.0;
        let left_across = opposite && a_turn == Turn::Left && b_turn != Turn::Left;
        match self.control[node as usize] {
            Control::None => false,
            Control::Priority => {
                let (sa, sb) = (net.lane_class(a).speed(), net.lane_class(b).speed());
                if sa != sb {
                    return sb > sa; // The bigger road has right of way.
                }
                // Counter-clockwise from your own road is your right (y up, right-hand traffic).
                let from_right = rel > 0.0 && rel < 5.0 * PI / 6.0;
                from_right || left_across
            }
            Control::Signal => match self.light(node, b, b_turn) {
                Light::Red => false,
                _ => a_light == Light::Red || (a_light == Light::Green && left_across),
            },
        }
    }

    /// Decides whether the front car on `from`, waiting at its stop line, may cross to `to`.
    /// On `Go` the crossing is reserved and the caller marks the car cleared.
    #[allow(clippy::too_many_arguments)]
    pub fn request(
        &mut self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        agent: AgentId,
        from: Track,
        to: Track,
        tick: u64,
        dt: f32,
    ) -> Verdict {
        let (lane, next) = (from.lane, to.lane);
        let node = net.lane_to[lane as usize];
        let n = node as usize;
        if net.is_joint(node) {
            // Cars and riders change places here. Cars mind each other no more than at any other
            // joint, which keeps them moving: only those that cross the bike lane wait, for riders.
            if (self.yield_to_walkers(net, from, to))
                .or_else(|| self.yield_to_riders(net, from, to))
                .is_some()
            {
                return Verdict::Wait;
            }
            self.drop_expired(net, traffic, agents, node, tick);
            self.reserve(net, agents, agent, from, to, tick, dt);
            return Verdict::Go;
        }
        // Don't block the box: the exit must have room for the whole car past the junction, on
        // top of cars ahead in this lane already cleared into it.
        let ahead = cleared_ahead(traffic, agents, agent, from, to);
        if !self.exit_clear_for(net, traffic, agents, to, ahead) {
            return Verdict::Wait;
        }
        let turn = self.turn(lane, next);
        let light = self.light(node, lane, turn);
        // Right on red is for the kerb side only.
        if light == Light::Red && (turn != Turn::Right || !net.is_kerbside(lane, from.index)) {
            return Verdict::Red;
        }
        if light == Light::Green && self.turns_over(net, from, next, agents.kerb[agent as usize]) {
            return Verdict::Red;
        }

        if let Some(verdict) = self
            .yield_to_walkers(net, from, to)
            .or_else(|| self.yield_to_riders(net, from, to))
        {
            return verdict;
        }

        self.drop_expired(net, traffic, agents, node, tick);
        if self.crossings[n].iter().any(|c| {
            let [a, b] = c.ends();
            self.conflicts(from, to, a, b)
        }) {
            return Verdict::Wait;
        }

        let a = agent as usize;
        let waited = agents.stuck_ticks[a];
        let patience = (waited as f32 * dt / PATIENCE_S).min(1.0);
        let gap = MAX_GAP_S - (MAX_GAP_S - MIN_GAP_S) * patience;
        let patience_ticks = ticks(PATIENCE_S, dt);
        let side_patience_ticks = ticks(SIDE_PATIENCE_S, dt);
        let others = net.out_lanes(node).iter().map(|&out| reverse(out));
        for beside in others.flat_map(|l| Track::of(net, l)) {
            if beside == from {
                continue;
            }
            let other = beside.lane;
            // Facing a red, it neither has right of way nor starves.
            if self.control[n] == Control::Signal && self.group[other as usize] != self.phase[n] {
                continue;
            }
            // Cleared cars already hold a reservation, checked above.
            let Some(b) = traffic.waiting(beside, agents) else {
                continue;
            };
            let bi = b as usize;
            let dist = self.stop[other as usize] - agents.pos[bi];
            let at_line = dist <= 1e-3;
            // Too far off to matter, whatever it wants; checked first because it is cheap.
            if !at_line && dist / agents.speed[bi].max(0.5) >= gap {
                continue;
            }
            let Some(b_to) = self.next_track(net, traffic, agents, b, dt) else {
                continue; // It ends its trip here.
            };
            if !self.conflicts(from, to, beside, b_to) {
                continue;
            }
            let b_next = b_to.lane;
            let b_waited = agents.stuck_ticks[bi];
            // A car that has waited past its patience at the line gets the right of way over
            // anyone who has waited less (lights still apply). Otherwise a steady stream on a
            // priority movement keeps the junction reserved and the waiting car never gets in.
            let from_smaller = self.control[n] == Control::Priority
                && net.lane_class(other).speed() < net.lane_class(lane).speed();
            let enough = if from_smaller {
                side_patience_ticks
            } else {
                patience_ticks
            };
            let starving = at_line
                && b_waited as u32 >= enough
                && b_waited > waited
                && self.light(node, other, self.turn(other, b_next)) != Light::Red;
            // Side by side on one approach, the car that keeps its track goes first.
            // Into the one lane beside a bus lane they take turns, and where a design has fewer
            // lanes than the road before it, or the other way round (ADR 0084).
            let zips = net.keeps_kerb(next) || net.is_design(next) || net.is_design(lane);
            let yields = if other == lane && to == b_to && zips {
                b_waited > waited
            } else if other == lane {
                from.index != to.index && beside.index == b_to.index
            } else {
                self.must_yield(net, node, (lane, turn, light), (other, b_next))
            };
            if !starving && !yields {
                continue;
            }
            if at_line {
                // Both waiting at the line. A car that can't leave anyway doesn't hold anyone up,
                // and the longest waiter breaks yield-to-the-right cycles.
                if !self.exit_clear(net, traffic, agents, b_to) {
                    continue;
                }
                if b_waited > waited || (b_waited == waited && beside < from) {
                    return Verdict::Wait;
                }
            } else {
                return Verdict::Wait;
            }
        }

        self.reserve(net, agents, agent, from, to, tick, dt);
        Verdict::Go
    }

    /// True if `track` will have room for a car to clear the junction it starts at: either the
    /// last car is already far enough along, or it's moving and the track isn't nearly full.
    pub fn exit_clear(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        track: Track,
    ) -> bool {
        self.exit_clear_for(net, traffic, agents, track, 0)
    }

    /// `exit_clear`, with room also kept for `ahead` cars already cleared into `track` but not on
    /// it yet.
    pub(super) fn exit_clear_for(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        track: Track,
        ahead: usize,
    ) -> bool {
        let queue = traffic.queue(track);
        let len = net.lane_len[track.lane as usize];
        let need = (1 + ahead) as f32 * SPACING + net.mouth_before(track.lane);
        let Some(&last) = queue.back() else {
            return ahead == 0 || len >= need;
        };
        let last = last as usize;
        if agents.pos[last] >= need {
            return true;
        }
        if agents.speed[last] < MOVING {
            return false;
        }
        // A queue behind a wide junction starts farther back, and one for a turn lane where that
        // begins: cars already past it take no room here.
        let bay = net.bay_beside(track);
        let (end, cars) = if bay.is_finite() {
            let before = |&&b: &&AgentId| agents.pos[b as usize] < bay;
            (bay, queue.iter().rev().take_while(before).count())
        } else {
            (len - net.wider_room(track.lane), queue.len())
        };
        end - (cars + ahead) as f32 * SPACING >= need + SPACING
    }
}

/// Cars ahead of `agent` on `from` already cleared into `to`.
pub(super) fn cleared_ahead(
    traffic: &Traffic,
    agents: &Agents,
    agent: AgentId,
    from: Track,
    to: Track,
) -> usize {
    traffic
        .queue(from)
        .iter()
        .take_while(|&&b| b != agent)
        .filter(|&&b| {
            next_lane(agents, b) == Some(to.lane) && agents.next_track[b as usize] == to.index
        })
        .count()
}
