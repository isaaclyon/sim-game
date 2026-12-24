//! Where turn lanes begin (ADR 0095). A design says which ways a median gives one to; whether a
//! lane has it depends on the junction it ends at and on the length of the block. Derived with the
//! adjacency, never saved.

use super::{LaneId, RoadId, RoadNetwork};
use crate::junction::Turn;
use crate::traffic::{SPACING, Track};

/// The longest and the shortest turn lane, metres back from the stop line.
const LONGEST: f32 = 40.0;
const SHORTEST: f32 = 15.0;
/// From where a turn lane begins to where it has its full width, metres. Nobody waits here.
pub const BAY_TAPER: f32 = 8.0;

impl RoadNetwork {
    /// How far along `lane` its turn lanes begin; infinity without any.
    pub fn bay_from(&self, lane: LaneId) -> f32 {
        self.bay_from[lane as usize]
    }

    /// Where a turn lane begins that cars go into from `track`; infinity if none does.
    pub(crate) fn bay_beside(&self, track: Track) -> f32 {
        if self.bay_lanes.is_empty() || !self.has_bay(track.lane) {
            return f32::INFINITY;
        }
        let [left, right] = self.bays(track.lane);
        let inner = left.is_some() && track.index + 1 == self.tracks(track.lane);
        let kerb = right.is_some() && track.index == 0;
        if inner || kerb {
            self.bay_from(track.lane)
        } else {
            f32::INFINITY
        }
    }

    /// The lanes with a turn lane at their end.
    pub(crate) fn bay_lanes(&self) -> &[LaneId] {
        &self.bay_lanes
    }

    /// How many cars fit in each turn lane of `lane`.
    pub(crate) fn bay_room(&self, lane: LaneId) -> usize {
        let stop = self.stop_line(lane);
        let room = stop - self.bay_from(lane) - BAY_TAPER;
        1 + (room.max(0.0) / SPACING) as usize
    }

    /// Where cars wait at the junction `lane` ends at.
    fn stop_line(&self, lane: LaneId) -> f32 {
        self.lane_len[lane as usize] - self.mouth(lane) - self.setback(lane)
    }

    /// How far from the end of `lane` its turn lanes reach, or its junction without any.
    pub(crate) fn end_room(&self, lane: LaneId) -> f32 {
        let junction = self.junction_room(lane);
        if self.has_bay(lane) {
            junction.max(self.lane_len[lane as usize] - self.bay_from(lane))
        } else {
            junction
        }
    }

    /// Works out every lane's turn lanes, from the adjacency and the mouths.
    pub(super) fn measure_bays(&mut self) {
        self.bay_from.clear();
        self.bay_from.resize(self.lane_count(), f32::INFINITY);
        self.bay_lanes.clear();
        for lane in 0..self.lane_count() as LaneId {
            let hands = self.bays_wanted(lane);
            let mut from = f32::INFINITY;
            if hands != [false; 2] {
                let stop = self.stop_line(lane);
                let usable = stop - (self.mouth_before(lane) + self.setback(lane ^ 1));
                // The other way's lies in the same median, at the other end.
                let length = if hands[0] && self.bays_wanted(lane ^ 1)[0] {
                    usable / 2.0
                } else {
                    usable - SPACING
                };
                if length >= SHORTEST {
                    from = stop - length.min(LONGEST);
                }
            }
            let fits = from.is_finite();
            self.set_bays(lane, hands.map(|hand| hand && fits));
            self.bay_from[lane as usize] = from;
            if fits {
                self.bay_lanes.push(lane);
            }
        }
    }

    /// Whether a road has a turn lane in its design, so that a new junction could make one.
    pub(crate) fn wants_bays(&self) -> bool {
        let design = |r: &RoadId| self.is_design(2 * r);
        let bays = |lane: LaneId| self.side(lane).bays() != [None; 2];
        (self.active_roads().filter(design)).any(|r| bays(2 * r) || bays(2 * r + 1))
    }

    /// Whether the design of `lane` gives it a turn lane on the left and on the right, and a road
    /// goes off that way.
    fn bays_wanted(&self, lane: LaneId) -> [bool; 2] {
        if !self.is_design(lane) || !self.is_road_active(lane / 2) {
            return [false; 2];
        }
        let bays = self.side(lane).bays();
        let out = self.out_lanes(self.lane_to[lane as usize]);
        if bays == [None; 2] || out.len() < 3 {
            return [false; 2];
        }
        let arriving = self.lane_heading(lane, self.lane_len[lane as usize]);
        let leads = |hand: Turn| {
            out.iter().any(|&l| {
                l != lane ^ 1
                    && self.drives(l)
                    && Turn::between(arriving, self.lane_heading(l, 0.0)) == hand
            })
        };
        [
            bays[0].is_some() && leads(Turn::Left),
            bays[1].is_some() && leads(Turn::Right),
        ]
    }
}
