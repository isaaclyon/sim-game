//! Which track of a main road a car takes, and where tracks meet the junction (ADR 0064, 0089).

use super::{ANGLE_PER_M, INNER_ANGLE, Junctions, LANE_ANGLE, OUTER_ANGLE, Turn, wrap};
use crate::agents::{AgentId, Agents};
use crate::road::{LaneId, RoadNetwork};
use crate::traffic::{Track, Traffic};

/// A car held this long takes another track if the one it wants is full, seconds.
pub const TRACK_PATIENCE_S: f32 = 10.0;
/// A car going straight on keeps its track unless another has this many fewer cars: changing
/// crosses the path of the car beside it.
const WORTH_CHANGING: usize = 3;

impl Junctions {
    /// Works out how far apart each lane's tracks meet the junction. Call after a load.
    pub(crate) fn measure_tracks(&mut self, net: &RoadNetwork) {
        let shift = |l: LaneId, index: u8| {
            if net.is_design(l) {
                let side = net.side(l);
                ANGLE_PER_M * (side.track_m(0) - side.track_m(index))
            } else if net.lane_class(l).is_one_way() {
                2.0 * LANE_ANGLE
            } else {
                OUTER_ANGLE - INNER_ANGLE
            }
        };
        self.track_shift = (0..net.lane_count() as LaneId)
            .map(|l| std::array::from_fn(|k| shift(l, k as u8 + 1)))
            .collect();
    }

    /// Where a movement from `track` starts on the junction circle.
    pub(super) fn chord_start(&self, track: Track) -> f32 {
        let kerb = self.chord_in[track.lane as usize];
        match track.index {
            0 => kerb,
            index => wrap(kerb - self.track_shift[track.lane as usize][index as usize - 1]),
        }
    }

    /// Where a movement into `track` ends on the junction circle.
    pub(super) fn chord_end(&self, track: Track) -> f32 {
        let kerb = self.chord_out[track.lane as usize];
        match track.index {
            0 => kerb,
            index => wrap(kerb + self.track_shift[track.lane as usize][index as usize - 1]),
        }
    }

    /// The track of `lane` that `agent` wants, given where it goes after it: the innermost
    /// to turn left, the kerb's to turn right, and to go straight on or stop the emptiest, with a bias for
    /// the `current` track of a car already on a main road. `kerb` is for buses and fire trucks
    /// (`Track::open_to`).
    pub(crate) fn wanted_track(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        lane: LaneId,
        after: Option<LaneId>,
        current: Option<u8>,
        kerb: bool,
    ) -> Track {
        let mut open = Track::open_to(net, lane, kerb);
        let first = open.next().unwrap_or(Track::kerb(lane));
        if open.len() == 0 {
            return first;
        }
        match after.map(|next| self.turn(lane, next)) {
            Some(Turn::Left) => open.next_back().unwrap_or(first),
            Some(Turn::Right) => first,
            // A trip can end from any track.
            Some(Turn::Straight) | None => {
                let cars = |t: Track| traffic.queue(t).len();
                let emptier = |best, t| if cars(t) < cars(best) { t } else { best };
                let emptiest = open.fold(first, emptier);
                let own = current.map(|index| Track::within(net, lane, index));
                own.filter(|&t| cars(emptiest) + WORTH_CHANGING > cars(t))
                    .unwrap_or(emptiest)
            }
        }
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
        let [next, after] = agents.next_lanes(agent);
        let next = next?;
        let kerb = agents.kerb[a];
        let mut open = Track::open_to(net, next, kerb);
        if open.len() == 1 {
            return open.next();
        }
        // A bus stops at the kerb (ADR 0069).
        if after.is_none() && agents.halt[a].is_finite() {
            return Some(Track::kerb(next));
        }
        let current = (net.tracks(agents.lane[a]) > 1).then_some(agents.on_track[a]);
        let want = self.wanted_track(net, traffic, next, after, current, kerb);
        let clear = |t: &Track| self.exit_clear(net, traffic, agents, *t);
        if f32::from(agents.stuck_ticks[a]) * dt < TRACK_PATIENCE_S || clear(&want) {
            return Some(want);
        }
        let other = Track::open_to(net, next, kerb).find(|t| *t != want && clear(t));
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

    /// Reservations that leave or enter track 1, `(node, index, [from, to])`, for a save.
    pub(crate) fn inner_crossings(&self) -> Vec<(u32, u32, [bool; 2])> {
        let mut out = Vec::new();
        for (n, crossings) in self.crossings.iter().enumerate() {
            for (k, c) in crossings.iter().enumerate() {
                if c.tracks != [0; 2] {
                    out.push((n as u32, k as u32, c.tracks.map(|t| t > 0)));
                }
            }
        }
        out
    }

    /// Puts back what `inner_crossings` listed; false if it names a reservation there is not.
    pub(crate) fn restore_crossings(&mut self, saved: &[(u32, u32, [bool; 2])]) -> bool {
        saved.iter().all(|&(n, k, inner)| {
            let c = (self.crossings.get_mut(n as usize)).and_then(|c| c.get_mut(k as usize));
            c.map(|c| c.tracks = inner.map(u8::from)).is_some()
        })
    }
}
