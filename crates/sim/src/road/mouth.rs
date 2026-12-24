//! How far from a node each road's crossing and stop line lie (ADR 0091). Roads no wider than a
//! main road keep one distance for all; where a wider one joins, each arm clears the roads that
//! cross it. Derived with the adjacency, never saved.

use super::{LaneId, NodeId, RoadId, RoadNetwork};
use std::f32::consts::{PI, TAU};

/// Distance from the node to where people cross a road no wider than a main road, metres.
/// Smaller on short roads, as every arm's is.
pub const JUNCTION_RADIUS: f32 = 8.0;
/// How much farther back the middle of a waiting car stops, so its nose is clear of the people
/// crossing in front of it, metres. Shorter on roads too short for the full radius.
pub const SETBACK: f32 = 3.8;
/// The share of a short road that each of its junctions may take.
const SHARE: f32 = 0.3;
/// The most room an arm takes: roads at sharper angles overlap beyond it, metres.
const FARTHEST: f32 = 60.0;
/// Road left between two stop lines, metres: a car with its gap.
const BETWEEN: f32 = 7.0;

/// How far along a road reaching `own` metres to each side it is clear of one reaching `other`
/// that leaves the node `angle` radians away.
fn clear(own: f32, other: f32, angle: f32) -> f32 {
    let (sin, cos) = angle.sin_cos();
    let edges = (other + own * cos) / sin.max(1e-3);
    if cos > 0.0 {
        edges
    } else {
        // Behind the node it reaches no farther than its own square end.
        edges.min(other * sin)
    }
}

impl RoadNetwork {
    /// How far before its end people cross `lane`, metres.
    pub fn mouth(&self, lane: LaneId) -> f32 {
        self.mouth[lane as usize]
    }

    /// The same for the junction it starts at.
    pub fn mouth_before(&self, lane: LaneId) -> f32 {
        self.mouth[lane as usize ^ 1]
    }

    /// How much farther back than `mouth` cars stop.
    pub fn setback(&self, lane: LaneId) -> f32 {
        SETBACK * self.mouth[lane as usize] / self.mouth_wanted[lane as usize]
    }

    /// From the end of `lane` to where a waiting car stands, if the road is long enough.
    pub fn junction_room(&self, lane: LaneId) -> f32 {
        self.mouth_wanted[lane as usize] + SETBACK
    }

    /// How much more room the junction at the end of `lane` takes than one without a wide road.
    pub(crate) fn wider_room(&self, lane: LaneId) -> f32 {
        (self.mouth[lane as usize] - JUNCTION_RADIUS).max(0.0)
    }

    /// The nearest place to `at` metres along `road` that no junction with a wider road takes:
    /// someone who came out of a door there would already be on the crossing.
    pub(crate) fn off_wide_junctions(&self, road: RoadId, at: f32) -> f32 {
        let l = 2 * road as usize;
        let taken = |lane: usize| match self.mouth[lane] {
            m if m > JUNCTION_RADIUS => m,
            _ => 0.0,
        };
        at.max(taken(l + 1)).min(self.lane_len[l] - taken(l))
    }

    /// Whether a road wider than a main road meets others at `node`.
    pub fn is_wide_node(&self, node: NodeId) -> bool {
        self.has_wide && self.out_lanes(node).iter().any(|&l| self.is_broad(l / 2))
    }

    pub(crate) fn has_wide(&self) -> bool {
        self.has_wide
    }

    fn is_broad(&self, road: RoadId) -> bool {
        self.class[road as usize].is_broad()
    }

    /// `measure_mouths` after a load. A save made between an edit and the next tick, or a file someone
    /// altered, may come without an adjacency to go by.
    pub(crate) fn measure_mouths_loaded(&mut self) {
        if self.adjacency_dirty {
            self.rebuild_adjacency();
        } else {
            self.measure_mouths();
        }
    }

    /// Works out `mouth` for every lane, from the adjacency.
    pub(super) fn measure_mouths(&mut self) {
        let wide = self.active_roads().any(|r| self.is_broad(r));
        self.has_wide = wide;
        let mut wanted = vec![JUNCTION_RADIUS; self.lane_count()];
        if self.has_wide {
            for node in 0..self.node_count() as NodeId {
                self.want_at(node, &mut wanted);
            }
        }
        self.mouth = (0..self.lane_count())
            .map(|l| {
                let (len, here, there) = (self.lane_len[l], wanted[l], wanted[l ^ 1]);
                if here.max(there) <= JUNCTION_RADIUS {
                    return JUNCTION_RADIUS.min(len * SHARE);
                }
                // Only a road drawn before a rule against it, or left by an edit, is too short.
                if here + there + 2.0 * SETBACK <= len {
                    here
                } else {
                    here.min(2.0 * SHARE * len * here / (here + there))
                }
            })
            .collect();
        self.mouth_wanted = wanted;
        self.measure_bays();
    }

    fn want_at(&self, node: NodeId, wanted: &mut [f32]) {
        let out = self.out_lanes(node);
        if out.len() < 2 || !out.iter().any(|&l| self.is_broad(l / 2)) {
            return;
        }
        let kerb = |l: LaneId| self.class[l as usize / 2].kerb();
        for &a in out {
            let need = |&b: &LaneId| {
                let turn = self.lane_heading(b, 0.0) - self.lane_heading(a, 0.0);
                let angle = ((turn + PI).rem_euclid(TAU) - PI).abs();
                clear(kerb(a), kerb(b), angle)
            };
            let most = (out.iter().filter(|&&b| b != a).map(need)).fold(JUNCTION_RADIUS, f32::max);
            let curved = |l: LaneId| self.control[l as usize / 2].is_some();
            let bends = |&&b: &&LaneId| b != a && (curved(a) || curved(b));
            let most = (out.iter().filter(bends)).fold(most, |m, &b| self.clear_along(a, b, m));
            wanted[a as usize ^ 1] = most.min(FARTHEST);
        }
    }

    /// From `from` metres out along `a`, where it is clear of `b`: two roads that leave the same node
    /// and at least one of which bends may run side by side for a while.
    fn clear_along(&self, a: LaneId, b: LaneId, from: f32) -> f32 {
        let [own, other] = [a, b].map(|l| self.class[l as usize / 2].kerb());
        let len = self.lane_len[b as usize];
        let over = |s: f32| {
            [own, -own].iter().any(|&side| {
                let p = self.lane_point(a, s, side);
                let at = self.road_offset(b / 2, p);
                let at = if b.is_multiple_of(2) { at } else { len - at };
                // Behind the node the square end of `b` is what counts, as for straight roads.
                let on = self.lane_point(b, at, 0.0);
                at > 0.1 && at < len - 0.1 && (p.0 - on.0).hypot(p.1 - on.1) < other - 0.05
            })
        };
        let end = self.lane_len[a as usize].min(FARTHEST);
        let mut s = from;
        while s < end && over(s) {
            s += 1.0;
        }
        s
    }

    /// Whether `road` is too short for the junctions at its ends, or meets another at too sharp an
    /// angle, where a road wider than a main road asks for more than the usual room.
    pub(crate) fn is_cramped(&self, road: RoadId) -> bool {
        let l = 2 * road as usize;
        let ends = [self.mouth_wanted[l], self.mouth_wanted[l + 1]];
        let most = ends[0].max(ends[1]);
        most > JUNCTION_RADIUS
            && (most >= FARTHEST || ends[0] + ends[1] + 2.0 * SETBACK + BETWEEN > self.lane_len[l])
    }

    #[cfg(test)]
    pub(crate) fn forget_adjacency(&mut self) {
        (self.out_start, self.out_lanes) = Default::default();
        self.adjacency_dirty = true;
    }

    pub(crate) fn adjacency_stale(&self) -> bool {
        self.adjacency_dirty
    }
}
