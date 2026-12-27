//! Which track of a main road a car takes, and where tracks meet the junction (ADR 0064, 0089).

use super::groups::Aim;
use super::{ANGLE_PER_M, INNER_ANGLE, Junctions, LANE_ANGLE, OUTER_ANGLE, Turn, next_lane, wrap};
use crate::agents::{AgentId, Agents};
use crate::road::{LaneId, MAX_TRACKS, NodeId, RoadNetwork};
use crate::traffic::{Track, Traffic};

/// A car held this long takes another track if the one it wants is full, seconds.
pub const TRACK_PATIENCE_S: f32 = 10.0;
/// A car going straight on keeps its track unless another has this many fewer cars: changing
/// crosses the path of the car beside it.
const WORTH_CHANGING: usize = 3;
/// To a car going straight on, each one waiting to turn left ahead of it counts as this many more.
/// With 2 in 8 turning left, two wide roads clear the same cars in 322 s instead of 377.
/// At 4 a whole city makes 1% fewer trips: too many cars avoid the lane.
const LEFT_COSTS: usize = 2;

impl Junctions {
    /// Works out how far apart each lane's tracks meet the junction. Call after a load.
    pub(crate) fn measure_tracks(&mut self, net: &RoadNetwork) {
        let shift = |l: LaneId, index: u8, node: NodeId, mouth: f32| {
            if net.is_wide_node(node) {
                // Where the tracks really are: each arm of a wide junction clears the others.
                let angle = |k| net.side(l).track_m(k).atan2(mouth);
                angle(0) - angle(index)
            } else if net.is_design(l) {
                let side = net.side(l);
                ANGLE_PER_M * (side.track_m(0) - side.track_m(index))
            } else if net.lane_class(l).is_one_way() {
                2.0 * LANE_ANGLE
            } else {
                OUTER_ANGLE - INNER_ANGLE
            }
        };
        self.any_over = (0..net.lane_count() as LaneId).any(|l| net.has_inner_buses(l));
        self.track_shift = (0..net.lane_count() as LaneId)
            .map(|l| {
                let (from, to) = (net.lane_from[l as usize], net.lane_to[l as usize]);
                [(to, net.mouth(l)), (from, net.mouth_before(l))]
                    .map(|(n, mouth)| std::array::from_fn(|k| shift(l, k as u8 + 1, n, mouth)))
            })
            .collect();
    }

    /// Where a movement from `track` starts on the junction circle.
    pub(super) fn chord_start(&self, track: Track) -> f32 {
        let kerb = self.chord_in[track.lane as usize];
        match track.index {
            0 => kerb,
            index => wrap(kerb - self.track_shift[track.lane as usize][0][index as usize - 1]),
        }
    }

    /// Where a movement into `track` ends on the junction circle.
    pub(super) fn chord_end(&self, track: Track) -> f32 {
        let kerb = self.chord_out[track.lane as usize];
        match track.index {
            0 => kerb,
            index => wrap(kerb + self.track_shift[track.lane as usize][1][index as usize - 1]),
        }
    }

    /// The track of `lane` that a car wants which `aim`s for something: the innermost
    /// to turn left, the kerb's to turn right, and to go straight on or stop the emptiest, with a bias for
    /// the `current` track of a car already on a main road. One that picks a
    /// track anyway keeps clear of cars that wait to turn left, unless they have a turn lane.
    #[inline]
    pub(crate) fn wanted_track(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        lane: LaneId,
        aim: &Aim,
        current: Option<u8>,
    ) -> Track {
        let mut open = aim.tracks(lane);
        let first = open.next().unwrap_or(Track::kerb(lane));
        if aim.open.len() < 2 {
            return first;
        }
        match aim.turn {
            Some(Turn::Left) => open.next_back().unwrap_or(first),
            Some(Turn::Right) => first,
            // A trip can end from any track.
            Some(Turn::Straight) | None => {
                let cars = |t: Track| traffic.queue(t).len();
                let own = current.map(|index| Track::within(net, lane, index));
                // Its own may be the bus lane there, or past a divider.
                if let Some(own) = own.filter(|t| aim.open.contains(&t.index)) {
                    let fewest = open.map(cars).fold(cars(first), usize::min);
                    if fewest + WORTH_CHANGING > cars(own) {
                        return own;
                    }
                }
                let sorted = aim.turn.is_none() || net.bays(lane)[0].is_some();
                let cost = |t: Track| match sorted {
                    true => cars(t),
                    false => cars(t) + LEFT_COSTS * self.waiting_left(traffic, agents, t),
                };
                let cheaper = |best: (usize, Track), t| {
                    let cost = cost(t);
                    if cost < best.0 { (cost, t) } else { best }
                };
                let rest = aim.tracks(lane).skip(1);
                rest.fold((cost(first), first), cheaper).1
            }
        }
    }

    /// How many cars on `track` turn left at its end and are not on their way yet.
    fn waiting_left(&self, traffic: &Traffic, agents: &Agents, track: Track) -> usize {
        let left = |&&b: &&AgentId| {
            !agents.cleared[b as usize]
                && next_lane(agents, b).is_some_and(|to| self.turn(track.lane, to) == Turn::Left)
        };
        traffic.queue(track).iter().filter(left).count()
    }

    /// The track of its next lane that driving `agent` would cross into now, if it has a next
    /// lane: the one it wants, or another once it has waited `TRACK_PATIENCE_S` for a full one.
    pub(crate) fn next_track(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        agent: AgentId,
        dt: f32,
    ) -> Option<Track> {
        let a = agent as usize;
        let next = agents.next_lanes(agent)[0]?;
        if net.tracks(next) == 1 {
            return Some(Track::kerb(next));
        }
        let aim = self.aim_of(net, agents, agent)?;
        let current = (net.tracks(agents.lane[a]) > 1).then_some(agents.on_track[a]);
        let want = self.wanted_track(net, traffic, agents, next, &aim, current);
        let clear = |t: &Track| self.exit_clear(net, traffic, agents, *t);
        if f32::from(agents.stuck_ticks[a]) * dt < TRACK_PATIENCE_S || clear(&want) {
            return Some(want);
        }
        let other = (aim.all_tracks(next))
            .filter(|t| *t != want && clear(t))
            .min_by_key(|t| t.index.abs_diff(want.index));
        Some(other.unwrap_or(want))
    }

    /// Whether any track of `lane` that cars, or buses and fire trucks if `kerb`, may use is
    /// `exit_clear`.
    pub fn lane_clear(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        lane: LaneId,
        kerb: bool,
    ) -> bool {
        Track::open_to(net, lane, kerb).any(|t| self.exit_clear(net, traffic, agents, t))
    }

    /// Reservations that leave or enter a track past the kerb's, `(node, index, [from, to])`,
    /// for a save.
    pub(crate) fn inner_crossings(&self) -> Vec<(u32, u32, [u8; 2])> {
        let mut out = Vec::new();
        for (n, crossings) in self.crossings.iter().enumerate() {
            for (k, c) in crossings.iter().enumerate() {
                if c.tracks != [0; 2] {
                    out.push((n as u32, k as u32, c.tracks));
                }
            }
        }
        out
    }

    /// Puts back what `inner_crossings` listed; false if it names a reservation there is not.
    pub(crate) fn restore_crossings(&mut self, saved: &[(u32, u32, [u8; 2])]) -> bool {
        saved.iter().all(|&(n, k, tracks)| {
            let c = (self.crossings.get_mut(n as usize)).and_then(|c| c.get_mut(k as usize));
            tracks.iter().all(|&t| (t as usize) < MAX_TRACKS)
                && c.map(|c| c.tracks = tracks).is_some()
        })
    }
}
