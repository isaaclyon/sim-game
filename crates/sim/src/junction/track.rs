//! Which track of a main road a car takes, and where tracks meet the junction (ADR 0064).

use super::{ANGLE_PER_M, INNER_ANGLE, Junctions, LANE_ANGLE, OUTER_ANGLE, Turn, wrap};
use crate::agents::{AgentId, Agents};
use crate::road::{LaneId, RoadNetwork};
use crate::traffic::{Track, Traffic};

/// A car held this long takes the other track if the one it wants is full, seconds.
pub const TRACK_PATIENCE_S: f32 = 10.0;
/// A car going straight on keeps its track unless the other has this many fewer cars: changing
/// crosses the path of the car beside it.
const WORTH_CHANGING: usize = 3;

impl Junctions {
    /// Works out how far apart each lane's tracks meet the junction. Call after a load.
    pub(crate) fn measure_tracks(&mut self, net: &RoadNetwork) {
        self.inner_shift = (0..net.lane_count() as LaneId)
            .map(|l| {
                if let Some((d, back)) = net.lane_design(l) {
                    ANGLE_PER_M * (d.track_m(back, false) - d.track_m(back, true))
                } else if net.lane_class(l).is_one_way() {
                    2.0 * LANE_ANGLE
                } else {
                    OUTER_ANGLE - INNER_ANGLE
                }
            })
            .collect();
    }

    /// Where a movement from `track` starts on the junction circle.
    pub(super) fn chord_start(&self, track: Track) -> f32 {
        let outer = self.chord_in[track.lane as usize];
        if track.inner {
            wrap(outer - self.inner_shift[track.lane as usize])
        } else {
            outer
        }
    }

    /// Where a movement into `track` ends on the junction circle.
    pub(super) fn chord_end(&self, track: Track) -> f32 {
        let outer = self.chord_out[track.lane as usize];
        if track.inner {
            wrap(outer + self.inner_shift[track.lane as usize])
        } else {
            outer
        }
    }

    /// The track of `lane` that `agent` wants, given where it goes after it: inner to turn
    /// left, outer to turn right, and to go straight on or stop the emptier one, with a bias for
    /// the `current` track of a car already on a main road. `kerb` is for buses and fire trucks
    /// (`Track::open_to`).
    pub(crate) fn wanted_track(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        lane: LaneId,
        after: Option<LaneId>,
        current: Option<bool>,
        kerb: bool,
    ) -> Track {
        let mut open = Track::open_to(net, lane, kerb);
        if let (Some(only), None) = (open.next(), open.next()) {
            return only;
        }
        let inner = match after.map(|next| self.turn(lane, next)) {
            Some(Turn::Left) => true,
            Some(Turn::Right) => false,
            // A trip can end from either track.
            Some(Turn::Straight) | None => {
                let cars = |inner| traffic.queue(Track { lane, inner }).len();
                match current {
                    Some(own) => own ^ (cars(!own) + WORTH_CHANGING <= cars(own)),
                    None => cars(true) < cars(false),
                }
            }
        };
        Track { lane, inner }
    }

    /// The track of its next lane that driving `agent` would cross into now, if it has a next
    /// lane: the one it wants, or the other once it has waited `TRACK_PATIENCE_S` for a full one.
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
        if let (Some(only), None) = (open.next(), open.next()) {
            return Some(only);
        }
        // A bus stops at the kerb (ADR 0069).
        if after.is_none() && agents.halt[a].is_finite() {
            return Some(Track::outer(next));
        }
        let current = net.has_inner(agents.lane[a]).then_some(agents.inner[a]);
        let want = self.wanted_track(net, traffic, next, after, current, kerb);
        let other = Track {
            inner: !want.inner,
            ..want
        };
        let give_up = f32::from(agents.stuck_ticks[a]) * dt >= TRACK_PATIENCE_S
            && !self.exit_clear(net, traffic, agents, want)
            && self.exit_clear(net, traffic, agents, other);
        Some(if give_up { other } else { want })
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

    /// Reservations on an inner track, `(node, index, [from, to])`, for a save.
    pub(crate) fn inner_crossings(&self) -> Vec<(u32, u32, [bool; 2])> {
        let mut out = Vec::new();
        for (n, crossings) in self.crossings.iter().enumerate() {
            for (k, c) in crossings.iter().enumerate() {
                if c.inner != [false; 2] {
                    out.push((n as u32, k as u32, c.inner));
                }
            }
        }
        out
    }

    /// Puts back what `inner_crossings` listed; false if it names a reservation there is not.
    pub(crate) fn restore_crossings(&mut self, saved: &[(u32, u32, [bool; 2])]) -> bool {
        saved.iter().all(|&(n, k, inner)| {
            let c = (self.crossings.get_mut(n as usize)).and_then(|c| c.get_mut(k as usize));
            c.map(|c| c.inner = inner).is_some()
        })
    }
}
