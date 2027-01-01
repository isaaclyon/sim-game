//! Snapshots and stats for parking garages, curb strips and off-street lots (ADR 0097).
use serde::{Deserialize, Serialize};

use crate::road::LaneId;
use crate::world::World;

/// `[kind, x, y, half, front_x, front_y, stalls, id]` per active lot or garage.
pub const GARAGE_STRIDE: usize = 8;
/// `[ax, ay, bx, by, lane, stalls]` per straight piece of kerb, in the lane's direction.
pub const CURB_STRIDE: usize = 6;
/// Longest chord of a curved kerb in the Parking view, metres.
const PIECE: f32 = 6.0;
/// `[x, y, heading, paint_seed]` per car visible along a kerb.
pub const CURB_CAR_STRIDE: usize = 4;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParkingStats {
    pub curb_stalls: u32,
    pub curb_used: u32,
    pub off_street_stalls: u32,
    pub off_street_used: u32,
    pub garage_stalls: u32,
    pub garage_used: u32,
    pub cruising: u32,
    /// Dollars per clock hour from curb and garage fees.
    pub fee_income: i32,
}

/// Metres between a standing truck's middle and the nearest parked car's.
const TRUCK_ROOM: f32 = 6.6;

impl World {
    /// Summary parking statistics for the HUD and Parking panel.
    pub fn parking_stats(&self) -> ParkingStats {
        let mut curb_stalls = 0u32;
        let mut curb_used = 0u32;
        for (s, u) in self.parking.curb_stalls.iter().zip(&self.parking.curb_used) {
            curb_stalls += u32::from(s[0]) + u32::from(s[1]);
            curb_used += u32::from(u[0]) + u32::from(u[1]);
        }
        let mut off_street_stalls = 0u32;
        let mut off_street_used = 0u32;
        for (b, &on) in self.buildings.active.iter().enumerate() {
            if !on {
                continue;
            }
            off_street_stalls +=
                u32::from(self.parking.building_stalls.get(b).copied().unwrap_or(0));
            off_street_used += u32::from(self.parking.building_used.get(b).copied().unwrap_or(0));
        }
        let mut garage_stalls = 0u32;
        let mut garage_used = 0u32;
        for g in self.parking.active_garages() {
            garage_stalls += u32::from(self.parking.garage_kind[g].stalls());
            garage_used += u32::from(self.parking.garage_used.get(g).copied().unwrap_or(0));
        }
        let cruising = self.parking.cruising.iter().filter(|&&c| c > 0).count() as u32;
        ParkingStats {
            curb_stalls,
            curb_used,
            off_street_stalls,
            off_street_used,
            garage_stalls,
            garage_used,
            cruising,
            fee_income: (self.parking.fee_cents_hour / 100) as i32,
        }
    }

    /// Static public sites. Occupancy follows separately, indexed by garage ID.
    pub fn write_garage_snapshot(&self, out: &mut Vec<f32>) {
        out.clear();
        for g in self.parking.active_garages() {
            let kind = self.parking.garage_kind[g];
            let (x, y) = self.parking.garage_centre[g];
            let (fx, fy) = self.parking.garage_front[g];
            out.extend_from_slice(&[
                kind as u8 as f32,
                x,
                y,
                kind.half(),
                fx,
                fy,
                f32::from(kind.stalls()),
                g as f32,
            ]);
        }
    }

    /// Layout stays put as occupancy and pressure change. Keep the pieces of roads without
    /// parking too: they can show pressure when drivers cruise there looking for stalls.
    pub fn write_curb_parking_snapshot(&self, out: &mut Vec<f32>) {
        out.clear();
        let net = &self.roads;
        out.reserve(net.road_count() * 2 * CURB_STRIDE);
        for road in net.active_roads() {
            let curved = net.shape(road).control.is_some();
            for (side, stalls) in self.parking.curb_stalls[road as usize]
                .into_iter()
                .enumerate()
            {
                let lane = road * 2 + side as LaneId;
                let offset = net.side(lane).parking_m().unwrap_or(3.1);
                let from = net.mouth_before(lane);
                let length = net.lane_len[lane as usize] - net.mouth(lane) - from;
                if length < 1.0 {
                    continue;
                }
                let pieces = if curved {
                    (length / PIECE).ceil() as usize
                } else {
                    1
                };
                let mut a = net.lane_point(lane, from, offset);
                for k in 1..=pieces {
                    let at = from + length * k as f32 / pieces as f32;
                    let b = net.lane_point(lane, at, offset);
                    out.extend([a.0, a.1, b.0, b.1, lane as f32, f32::from(stalls)]);
                    a = b;
                }
            }
        }
    }

    /// Fill real stalls in a stable order, so a departing car never moves its neighbours.
    /// Reuse one scratch list for all occupied kerbs, not one allocation per lane.
    pub fn write_curb_cars(&self, out: &mut Vec<f32>) {
        use super::curbs::{STALL_M, stretches};
        out.clear();
        let net = &self.roads;
        // A truck stands in the way of cars that would be drawn there.
        let trucks = self.standing_trucks();
        let mut spots = Vec::new();
        for (i, &used) in self.parking.curb_used.as_flattened().iter().enumerate() {
            if used == 0 {
                continue;
            }
            let lane = i as LaneId;
            let side = net.side(lane);
            let Some(offset) = side.parking_m() else {
                continue;
            };
            let against = side.tracks().is_empty() && !net.side(lane ^ 1).tracks().is_empty();
            let turn = if against { std::f32::consts::PI } else { 0.0 };
            spots.clear();
            for (first, count) in stretches(net, &self.parking.gaps, lane) {
                for k in 0..count {
                    let seed = stall_seed(lane, spots.len() as u32);
                    spots.push((seed, first + k as f32 * STALL_M));
                }
            }
            spots.sort_unstable_by_key(|&(seed, _)| seed);
            for &(seed, at) in spots.iter().take(usize::from(used)) {
                let (x, y) = net.lane_point(lane, at, offset);
                if (trucks.iter()).any(|t| (t[0] - x).hypot(t[1] - y) < TRUCK_ROOM) {
                    continue;
                }
                out.extend([x, y, net.lane_heading(lane, at) + turn, (seed >> 12) as f32]);
            }
        }
    }

    /// Writes `[stalls, id, zone, bx, by, fx, fy, bw, n, x0, y0, ...]` per active building with
    /// off-street stalls, where `(bx, by)` is the building's front-edge midpoint, `(fx, fy)` is
    /// its outward unit front direction, `bw` is its front-edge width, and `(x0, y0, ...)` is its
    /// lot outline (or building footprint if no lot).
    pub fn write_lot_parking_snapshot(&self, out: &mut Vec<f32>) {
        out.clear();
        for b in self.buildings.active_buildings() {
            let i = b as usize;
            let stalls = self.parking.building_stalls.get(i).copied().unwrap_or(0);
            if stalls == 0 || self.under_construction(b) {
                continue;
            }
            let lot = self.buildings.lot[i];
            let fp = self.buildings.footprint(b);
            let ring = if lot != crate::building::NO_LOT && self.lots.active[lot as usize] {
                self.lots.outline(lot)
            } else {
                fp
            };
            if ring.len() < 3 || fp.len() < 3 {
                continue;
            }
            let k = self.buildings.front(b, &self.lots);
            let (x0, y0) = fp[k];
            let (x1, y1) = fp[(k + 1) % fp.len()];
            let len = (x1 - x0).hypot(y1 - y0);
            if len <= 0.0 {
                continue;
            }
            out.extend_from_slice(&[
                f32::from(stalls),
                b as f32,
                self.buildings.zone[i] as u8 as f32,
                (x0 + x1) * 0.5,
                (y0 + y1) * 0.5,
                (y1 - y0) / len,
                (x0 - x1) / len,
                len,
                ring.len() as f32,
            ]);
            for &(x, y) in ring {
                out.push(x);
                out.push(y);
            }
        }
    }
}

/// A stall's place in the order they fill, and the look of the car there.
fn stall_seed(lane: LaneId, stall: u32) -> u32 {
    let mut n = (lane.wrapping_mul(0x9e37_79b9) ^ stall).wrapping_mul(0x85eb_ca6b);
    n ^= n >> 13;
    n = n.wrapping_mul(0xc2b2_ae35);
    n ^ (n >> 16)
}
