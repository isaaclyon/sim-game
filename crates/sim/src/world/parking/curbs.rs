//! Kerb parking depends on the finished street, including stops and crossings (ADR 0097).
use std::collections::BTreeMap;

use crate::road::{LaneId, RoadNetwork};
use crate::world::World;

/// Start and length of each break in the row of cars, in the lane's direction.
pub(super) type Gaps = BTreeMap<LaneId, Vec<(f32, f32)>>;

pub(super) const STALL_M: f32 = 6.0;
const CROSSING_M: f32 = 8.0;
const STOP_M: f32 = 14.0;
/// Keep the noses of parked cars clear of people crossing at junctions.
const CLEAR_JUNCTION_M: f32 = 2.0;

/// First stall centre and number of whole stalls in each uninterrupted stretch.
/// Capacity and car drawing must round down separately on either side of a gap.
pub(super) fn stretches<'a>(
    roads: &RoadNetwork,
    gaps: &'a Gaps,
    lane: LaneId,
) -> impl Iterator<Item = (f32, usize)> + 'a {
    let clear = |mouth: f32| mouth.max(STALL_M) + CLEAR_JUNCTION_M;
    let mut from = clear(roads.mouth_before(lane));
    let end = roads.lane_len[lane as usize] - clear(roads.mouth(lane));
    gaps.get(&lane)
        .into_iter()
        .flatten()
        .copied()
        .chain(std::iter::once((end, 0.0)))
        .map(move |(start, length)| {
            let room = start.min(end) - from;
            let n = (room / STALL_M) as usize;
            let spare = room - n as f32 * STALL_M;
            let first = from + spare * 0.5 + STALL_M * 0.5;
            from = from.max(start + length);
            (first, n)
        })
}

impl World {
    pub(in crate::world) fn sync_parking_curbs(&mut self) {
        let key = (
            self.roads.version,
            self.transit.version,
            self.crosswalks.version,
        );
        if self.parking.curb_key == Some(key) {
            return;
        }
        if self.parking.curb_key.map(|k| k.0) != Some(self.roads.version) {
            self.refit_garages();
        }
        self.parking.curb_key = Some(key);

        // Visit each crossing and stop once, not once per road. Most lanes lose no space.
        let mut gaps = Gaps::new();
        let mut leave = |lane, at, length: f32| {
            let start = self.along(lane, at) - 0.5 * length;
            gaps.entry(lane).or_default().push((start, length));
        };
        for (road, at) in self.crosswalks.positions() {
            for lane in [road * 2, road * 2 + 1] {
                leave(lane, at, CROSSING_M);
            }
        }
        for (road, at, length) in self.level_crossings() {
            for lane in [road * 2, road * 2 + 1] {
                leave(lane, at, length);
            }
        }
        for (lane, at) in self.transit.kerb_stops(&self.roads) {
            leave(lane, at, STOP_M);
        }
        for row in gaps.values_mut() {
            row.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        }

        let roads = &self.roads;
        let n = roads.road_slots();
        let parking = &mut self.parking;
        parking.curb_stalls.resize(n, [0; 2]);
        parking.curb_stalls.fill([0; 2]);
        parking.curb_used.resize(n, [0; 2]);
        parking.curb_cruise.resize(n, 0.0);
        for road in roads.active_roads() {
            for side in 0..2 {
                let lane = road * 2 + side;
                if roads.side(lane).parking {
                    let count: usize = stretches(roads, &gaps, lane).map(|(_, n)| n).sum();
                    parking.curb_stalls[road as usize][side as usize] =
                        count.min(usize::from(u16::MAX)) as u16;
                }
            }
        }
        parking.gaps = gaps;
        parking.version = parking.version.wrapping_add(1);
        self.rebuild_parking_counts();
    }
}
