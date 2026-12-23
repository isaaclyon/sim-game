//! Which blocks a road edit left as they were. Their lots are not cut again (ADR 0090).

use super::{Blocks, Rect, intersects, west_first};
use crate::geometry::Point;
use crate::road::RoadId;

impl Blocks {
    /// Marks the blocks touching `near` that have the same streets around and inside them as in
    /// `before`, the network an edit started from.
    pub(crate) fn settle(&mut self, before: &Blocks, near: Rect) {
        self.settled = (0..self.len())
            .map(|i| {
                intersects(self.rect[i], near)
                    && (0..before.len())
                        .filter(|&j| before.rect[j] == self.rect[i])
                        .any(|j| self.streets(i) == before.streets(j))
            })
            .collect();
    }

    pub(crate) fn unsettle(&mut self) {
        self.settled.clear();
    }

    pub(crate) fn is_settled(&self, i: usize) -> bool {
        self.settled.get(i).is_some_and(|&s| s)
    }

    /// Block `i`'s outline from its western corner, the roads along it (dead ends that
    /// join it included) and the roads inside that join none of them.
    /// A road's shape never changes, so its number stands for it.
    fn streets(&self, i: usize) -> (Vec<Point>, Vec<RoadId>, Vec<RoadId>) {
        let mut ring = self.outline(i).to_vec();
        let first =
            (1..ring.len()).fold(0, |a, b| if west_first(ring[b], ring[a]) { b } else { a });
        ring.rotate_left(first);
        let lanes = self.lane_start[i] as usize..self.lane_start[i + 1] as usize;
        let mut around: Vec<RoadId> = self.lanes[lanes].iter().map(|l| l / 2).collect();
        around.sort_unstable();
        let mut inside = self.roads_near(self.rect[i]);
        inside.retain(|r| {
            around.binary_search(r).is_err()
                && self.road_points(*r).iter().all(|&p| self.contains(i, p))
        });
        inside.sort_unstable();
        (ring, around, inside)
    }
}
