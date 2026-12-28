//! Kerb parking depends on the finished street, including stops and crossings (ADR 0097).
use std::collections::BTreeMap;

use crate::road::LaneId;
use crate::world::World;

/// Start and length of each break in the row of cars, in the lane's direction.
pub(super) type Gaps = BTreeMap<LaneId, Vec<(f32, f32)>>;

pub(super) const STALL_M: f32 = 6.0;
const CROSSING_M: f32 = 8.0;
const STOP_M: f32 = 14.0;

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
            let lane = road * 2;
            let length = roads.lane_len[lane as usize]
                - roads.mouth_before(lane).max(STALL_M)
                - roads.mouth(lane).max(STALL_M);
            for side in 0..2 {
                let lane = lane + side;
                if roads.side(lane).parking {
                    let clear: f32 = gaps.get(&lane).into_iter().flatten().map(|gap| gap.1).sum();
                    let usable = length - clear;
                    parking.curb_stalls[road as usize][side as usize] =
                        (usable.max(0.0) / STALL_M).floor() as u16;
                }
            }
        }
        parking.gaps = gaps;
        parking.version = parking.version.wrapping_add(1);
        self.rebuild_parking_counts();
    }
}
