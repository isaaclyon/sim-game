//! Kerb parking depends on the finished street, including stops and crossings (ADR 0097).
use std::collections::BTreeMap;

use crate::road::LaneId;
use crate::world::World;

const STALL_M: f32 = 6.0;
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
        self.parking.curb_key = Some(key);

        // Visit each crossing and stop once, not once per road. Most lanes lose no space.
        let mut clear = BTreeMap::<LaneId, f32>::new();
        for (road, _) in self.crosswalks.positions() {
            for lane in [road * 2, road * 2 + 1] {
                *clear.entry(lane).or_default() += CROSSING_M;
            }
        }
        for (lane, _) in self.transit.kerb_stops(&self.roads) {
            *clear.entry(lane).or_default() += STOP_M;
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
                    let usable = length - clear.get(&lane).copied().unwrap_or_default();
                    parking.curb_stalls[road as usize][side as usize] =
                        (usable.max(0.0) / STALL_M).floor() as u16;
                }
            }
        }
        parking.version = parking.version.wrapping_add(1);
        self.rebuild_parking_counts();
    }
}
