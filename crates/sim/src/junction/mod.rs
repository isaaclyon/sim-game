//! Intersection rules (ADR 0009).
//!
//! A node where 3+ roads meet is a junction. A car stops at a stop line short
//! of the node (`RoadNetwork::mouth`) and asks the junction whether it may cross. Once cleared it drives through,
//! holding a time-limited reservation on its movement (in-lane → out-lane). Two movements
//! conflict when they share an exit or their paths cross. Paths are chords across a circle
//! around the node, so "do they cross" is an endpoint-interleaving test with no geometry.
//!
//! Junction ids are node ids, so they inherit the node's append-only id.

use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

use crate::agents::{AgentId, Agents};
use crate::road::{LaneId, MAX_TRACKS, NodeId, RoadNetwork};
use crate::traffic::Track;

mod curve;
mod emergency;
mod groups;
mod movement;
mod pull_out;
mod reserve;
mod signal;
mod stages;
#[cfg(test)]
mod tests;
mod track;
mod walk;
mod yielding;

pub use curve::{Along, Curve, Way};
pub use stages::Reach;
pub use track::TRACK_PATIENCE_S;
pub use yielding::{Leg, StepOff};

/// Angular offset of a lane's end from its road's centreline on the junction circle, radians.
/// Right-hand traffic: arriving lanes sit counter-clockwise of the road, leaving lanes clockwise.
const LANE_ANGLE: f32 = 0.2;
/// The same for a main road's outer and inner tracks (ADR 0064). Only their order around the
/// circle matters.
const OUTER_ANGLE: f32 = 0.25;
const INNER_ANGLE: f32 = 0.1;
/// The same per metre a lane of the player's own design lies from the middle (ADR 0084).
const ANGLE_PER_M: f32 = 0.055;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum Control {
    None,
    Priority,
    Signal,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Turn {
    Straight,
    Right,
    /// Left turns and U-turns: both cross oncoming traffic.
    Left,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Light {
    Uncontrolled,
    Red,
    Green,
    Protected,
}

/// What a car at a stop line should do this tick.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Go,
    /// Blocked by traffic. Counts toward the stuck limit.
    Wait,
    /// Stopped at a red light. Not gridlock, so it doesn't count as stuck.
    Red,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Crossing {
    from: LaneId,
    to: LaneId,
    until: u64,
    /// Which tracks of `from` and `to` (ADR 0064), saved after the world (`persist::tracks`).
    #[serde(skip)]
    tracks: [u8; 2],
}

impl Crossing {
    fn new(from: Track, to: Track, until: u64) -> Self {
        Self {
            from: from.lane,
            to: to.lane,
            until,
            tracks: [from.index, to.index],
        }
    }

    fn ends(&self) -> [Track; 2] {
        let [from, to] = self.tracks;
        [Track::new(self.from, from), Track::new(self.to, to)]
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Junctions {
    seen_version: Option<u32>,
    control: Vec<Control>,
    // Per lane.
    heading: Vec<f32>,
    departure: Vec<f32>,
    /// Angle around the node at which the lane arrives, pointing back along its road.
    arrive: Vec<f32>,
    /// Where movement chords on the lane's kerb track start (as an in-lane) and end (as an
    /// out-lane) on the junction circle; see `chord_start` and `chord_end`.
    chord_in: Vec<f32>,
    chord_out: Vec<f32>,
    /// How far round the circle those of its tracks from 1 inward are, where it arrives and where
    /// it leaves. Derived, not saved.
    #[serde(skip)]
    track_shift: Vec<[[f32; MAX_TRACKS - 1]; 2]>,
    /// Where a front car that isn't cleared must stop: the lane end, or the stop line if the
    /// lane ends at a junction.
    pub stop: Vec<f32>,
    /// Signal group of the lane at the node it arrives at.
    group: Vec<u8>,
    // Per node.
    groups: Vec<u8>,
    phase: Vec<u8>,
    protected: Vec<bool>,
    elapsed: Vec<u32>,
    crossings: Vec<Vec<Crossing>>,
    /// Signal groups that walkers are waiting to cross with, one bit per group (ADR 0026).
    walk_call: Vec<u32>,
    /// Whether someone on foot or on a bike is out on the crossing. The light does not
    /// change under them. Worked out every tick before signals, not saved.
    #[serde(skip)]
    walkers_on: Vec<bool>,
    /// Whether the green is only waiting for them to clear, so nobody else may start. Worked
    /// out every tick before walkers move, not saved.
    #[serde(skip)]
    closing: Vec<bool>,
    /// Per lane, the tracks that someone is crossing where it starts and where it ends, one bit
    /// each, and which lanes those are. Worked out as walkers move, before cars ask to cross,
    /// not saved.
    #[serde(skip)]
    on_foot: Vec<[u8; 2]>,
    #[serde(skip)]
    walked: Vec<LaneId>,
    /// The ways of riders from or onto a bike lane inside the road, by junction (`Leg::path`).
    /// Worked out with `walked`, not saved.
    #[serde(skip)]
    ridden: Vec<(NodeId, [f32; 2])>,
    /// Whether any road has a bus lane inside it. Derived, not saved.
    #[serde(skip)]
    any_over: bool,
    /// Signalised nodes in id order.
    signals: Vec<NodeId>,
}

/// Road `k` owns lanes `2k` and `2k + 1`, so a lane's reverse is its id with the low bit flipped.
fn reverse(lane: LaneId) -> LaneId {
    lane ^ 1
}

/// Angle wrapped to `[0, TAU)`. Inputs here are sums and differences of a few angles, so two
/// branches replace a much slower `rem_euclid` in the hot yield checks.
fn wrap(a: f32) -> f32 {
    debug_assert!((-TAU..2.0 * TAU).contains(&a), "{a}");
    let a = if a < 0.0 { a + TAU } else { a };
    if a >= TAU { a - TAU } else { a }
}

fn ticks(secs: f32, dt: f32) -> u32 {
    (secs / dt).round().max(1.0) as u32
}

impl Junctions {
    /// Whether roads changed since the last `sync`.
    pub(crate) fn is_stale(&self, net: &RoadNetwork) -> bool {
        self.seen_version != Some(net.version)
    }

    /// Recomputes control, stop lines and signal groups if roads changed. Signal timing is kept
    /// for nodes whose signal layout didn't change; reservations are always kept.
    /// True if there was anything to do.
    pub fn sync(&mut self, net: &RoadNetwork) -> bool {
        if !self.is_stale(net) {
            return false;
        }
        self.seen_version = Some(net.version);
        let (nodes, lanes) = (net.node_count(), net.lane_count());

        self.heading = (0..lanes as LaneId)
            .map(|l| net.lane_heading(l, net.lane_len[l as usize]))
            .collect();
        self.departure = (0..lanes as LaneId)
            .map(|l| net.lane_heading(l, 0.0))
            .collect();
        self.arrive = self.heading.iter().map(|&h| wrap(h + PI)).collect();
        let side = |l: usize, node: NodeId, mouth: f32| {
            if net.is_wide_node(node) {
                net.side(l as LaneId).track_m(0).atan2(mouth)
            } else if net.is_design(l as LaneId) {
                ANGLE_PER_M * net.side(l as LaneId).track_m(0)
            } else if net.lane_class(l as LaneId).is_main() {
                OUTER_ANGLE
            } else {
                LANE_ANGLE
            }
        };
        self.chord_in = (self.arrive.iter().enumerate())
            .map(|(l, &a)| wrap(a + side(l, net.lane_to[l], net.mouth(l as LaneId))))
            .collect();
        self.chord_out = self
            .departure
            .iter()
            .enumerate()
            .map(|(l, &h)| wrap(h - side(l, net.lane_from[l], net.mouth_before(l as LaneId))))
            .collect();
        self.measure_tracks(net);
        let old_control = std::mem::take(&mut self.control);
        let old_groups = std::mem::take(&mut self.groups);
        self.control = (0..nodes as NodeId)
            .map(|n| {
                let out = net.out_lanes(n);
                let avenue = out.iter().any(|&l| net.lane_class(l).is_main());
                match out.len() {
                    // Where cars and riders change places, as at a junction, one waits.
                    0..=2 if self.bikes_cross(net, n) => Control::Priority,
                    0..=2 => Control::None,
                    3 => Control::Priority,
                    _ if avenue => Control::Signal,
                    _ => Control::Priority,
                }
            })
            .collect();
        self.measure_stops(net);

        self.group = vec![0; lanes];
        self.groups = vec![0; nodes];
        self.signals.clear();
        for n in 0..nodes {
            if self.control[n] != Control::Signal {
                continue;
            }
            self.signals.push(n as NodeId);
            let mut arriving: Vec<LaneId> = net
                .out_lanes(n as NodeId)
                .iter()
                .map(|&l| reverse(l))
                .collect();
            arriving.sort_by(|&a, &b| {
                self.arrive_angle(a)
                    .total_cmp(&self.arrive_angle(b))
                    .then(a.cmp(&b))
            });
            // Four approaches pair up with their opposites; anything bigger gets a phase each.
            let pairs = arriving.len() == 4;
            for (rank, &lane) in arriving.iter().enumerate() {
                self.group[lane as usize] = if pairs { rank % 2 } else { rank } as u8;
            }
            self.groups[n] = if pairs { 2 } else { arriving.len() as u8 };
        }

        self.phase.resize(nodes, 0);
        self.protected.resize(nodes, false);
        self.elapsed.resize(nodes, 0);
        self.crossings.resize_with(nodes, Vec::new);
        self.walk_call.resize(nodes, 0);
        self.walkers_on.resize(nodes, false);
        self.closing.resize(nodes, false);
        for n in 0..nodes {
            let kept = old_control.get(n) == Some(&Control::Signal)
                && self.control[n] == Control::Signal
                && old_groups.get(n) == Some(&self.groups[n]);
            if !kept {
                self.phase[n] = 0;
                self.protected[n] = false;
                self.elapsed[n] = 0;
                self.walk_call[n] = 0;
            }
        }
        true
    }

    /// Works out where cars stop, from who controls each lane's end. Also after a load: older
    /// cities had cars stop over the crossing.
    pub(crate) fn measure_stops(&mut self, net: &RoadNetwork) {
        self.stop = (0..net.lane_count())
            .map(|l| {
                let (len, lane) = (net.lane_len[l], l as LaneId);
                match self.control.get(net.lane_to[l] as usize) {
                    None | Some(Control::None) => len,
                    _ => len - net.mouth(lane) - net.setback(lane),
                }
            })
            .collect();
    }

    /// Where on `lane` a car starts its trip.
    pub fn start_of(&self, net: &RoadNetwork, lane: LaneId) -> f32 {
        net.mouth_before(lane) + net.setback(reverse(lane))
    }

    /// Where someone on foot or on a bike waits on `lane`: past the cars, at the crossing.
    pub fn kerb(&self, net: &RoadNetwork, lane: LaneId) -> f32 {
        let len = net.lane_len[lane as usize];
        match self.control[net.lane_to[lane as usize] as usize] {
            Control::None => len,
            _ => len - net.mouth(lane),
        }
    }

    /// Where on `lane` the way round its end begins.
    pub(crate) fn bend_from(&self, net: &RoadNetwork, lane: LaneId) -> f32 {
        net.lane_len[lane as usize] - net.mouth(lane)
    }

    /// Who goes first at `node`.
    pub fn control_at(&self, node: NodeId) -> Control {
        self.control[node as usize]
    }

    /// Keep reservations at the old far end attached to the same geometry. A car may have
    /// left the edited road already while its crossing reservation still protects it.
    pub(crate) fn remap_split(&mut self, road: crate::road::RoadId, rest: crate::road::RoadId) {
        for crossings in &mut self.crossings {
            for c in crossings {
                if c.from == 2 * road {
                    c.from = 2 * rest;
                }
                if c.to == 2 * road + 1 {
                    c.to = 2 * rest + 1;
                }
            }
        }
    }

    /// Keep reservations on a road joined into another (ADR 0040) attached to the lanes that
    /// now run where its lanes did.
    pub(crate) fn remap_lanes(&mut self, map: &[(LaneId, LaneId)]) {
        let to = |l: LaneId| map.iter().find(|m| m.0 == l).map_or(l, |m| m.1);
        for crossings in &mut self.crossings {
            for c in crossings {
                c.from = to(c.from);
                c.to = to(c.to);
            }
        }
    }

    /// Angle around the node at which `lane` arrives (pointing back along its road).
    fn arrive_angle(&self, lane: LaneId) -> f32 {
        self.arrive[lane as usize]
    }
}

/// The lane `agent` takes after its current one, if any.
pub fn next_lane(agents: &Agents, agent: AgentId) -> Option<LaneId> {
    agents.next_lanes(agent)[0]
}

impl Junctions {
    /// Internal consistency of loaded junctions (ADR 0033). Arrays sized at the last `sync`
    /// may trail the network until the next one, unless that sync saw the current version.
    pub(crate) fn check(&self, net: &RoadNetwork) -> crate::check::Check {
        use crate::check::{below, ensure, lens};
        let lanes = self.stop.len();
        let per_lane = [
            self.heading.len(),
            self.departure.len(),
            self.arrive.len(),
            self.chord_in.len(),
            self.chord_out.len(),
            self.group.len(),
        ];
        lens(&per_lane, lanes, "junction lanes")?;
        let nodes = self.control.len();
        let per_node = [
            self.groups.len(),
            self.phase.len(),
            self.protected.len(),
            self.elapsed.len(),
            self.crossings.len(),
            self.walk_call.len(),
        ];
        lens(&per_node, nodes, "junction nodes")?;
        let current = self.seen_version == Some(net.version);
        let fits = |have: usize, total: usize| have == total || (!current && have <= total);
        ensure(fits(lanes, net.lane_count()), "junction lane count")?;
        ensure(fits(nodes, net.node_count()), "junction node count")?;
        below(&self.signals, nodes, "signal nodes")?;
        ensure(
            self.signals.iter().all(|&n| {
                let n = n as usize;
                self.control[n] == Control::Signal && self.phase[n] < self.groups[n]
            }),
            "signal phases",
        )?;
        let crossing_lanes = self
            .crossings
            .iter()
            .flatten()
            .flat_map(|c| [&c.from, &c.to]);
        below(crossing_lanes, net.lane_count(), "crossing lanes")
    }
}
