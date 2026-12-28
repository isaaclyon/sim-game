//! Snapshots and stats for parking garages, curb strips and off-street lots (ADR 0097).
use serde::{Deserialize, Serialize};

use crate::road::{LaneId, RoadId};
use crate::world::World;

/// `[kind, x, y, half, front_x, front_y, stalls, used]` per active public lot or garage.
pub const GARAGE_STRIDE: usize = 8;
/// `[ax, ay, bx, by, road, side, stalls, used, pressure]` per straight piece of the kerb of each
/// road side with parking or cruising pressure.
pub const CURB_STRIDE: usize = 9;
/// `[x, y, heading, seed]` per car parked at a kerb.
pub const CURB_CAR_STRIDE: usize = 4;
/// Longest straight piece drawn of a curved kerb, metres.
const PIECE: f32 = 6.0;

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

    /// Writes `[kind, x, y, half, front_x, front_y, stalls, used]` per active public lot/garage.
    pub fn write_garage_snapshot(&self, out: &mut Vec<f32>) {
        out.clear();
        for g in self.parking.active_garages() {
            let kind = self.parking.garage_kind[g];
            let (x, y) = self.parking.garage_centre[g];
            let (fx, fy) = self.parking.garage_front[g];
            let used = self.parking.garage_used.get(g).copied().unwrap_or(0);
            out.extend_from_slice(&[
                kind as u8 as f32,
                x,
                y,
                kind.half(),
                fx,
                fy,
                f32::from(kind.stalls()),
                f32::from(used),
            ]);
        }
    }

    /// Writes the kerbs with parking or cruising pressure (`CURB_STRIDE`), at the parking strip and
    /// between the junctions.
    pub fn write_curb_parking_snapshot(&self, out: &mut Vec<f32>) {
        out.clear();
        for road in self.roads.active_roads() {
            let r = road as usize;
            let pressure = self.parking.curb_cruise.get(r).copied().unwrap_or(0.0);
            for side in 0..2 {
                let (stalls, used) = self.curb_use(road, side);
                if stalls == 0 && pressure < 0.05 {
                    continue;
                }
                let lane = road * 2 + side as LaneId;
                let offset = self.roads.side(lane).parking_m().unwrap_or(3.1);
                let from = self.roads.mouth_before(lane);
                let length = self.roads.lane_len[lane as usize] - self.roads.mouth(lane) - from;
                if length < 1.0 {
                    continue;
                }
                let curved = self.roads.shape(road).control.is_some();
                let pieces = if curved { (length / PIECE).ceil() } else { 1.0 };
                let at = |k: f32| (self.roads).lane_point(lane, from + length * k / pieces, offset);
                for k in 0..pieces as usize {
                    let (a, b) = (at(k as f32), at(k as f32 + 1.0));
                    out.extend([a.0, a.1, b.0, b.1, road as f32, side as f32]);
                    out.extend([f32::from(stalls), f32::from(used), pressure]);
                }
            }
        }
    }

    /// Stalls and parked cars at one side's kerb.
    fn curb_use(&self, road: RoadId, side: usize) -> (u16, u16) {
        let of = |all: &[[u16; 2]]| all.get(road as usize).map_or(0, |s| s[side]);
        let stalls = of(&self.parking.curb_stalls);
        (stalls, of(&self.parking.curb_used).min(stalls))
    }

    /// Writes the cars parked at kerbs (`CURB_CAR_STRIDE`). The sim counts them per side; which
    /// stalls are taken is only for show, in an order that leaves the others standing when one goes.
    pub fn write_curb_cars(&self, out: &mut Vec<f32>) {
        out.clear();
        for road in self.roads.active_roads() {
            for side in 0..2 {
                let (_, used) = self.curb_use(road, side);
                if used == 0 {
                    continue;
                }
                let lane = road * 2 + side as LaneId;
                let at = self.roads.side(lane);
                // Beside a one-way street everyone faces the way it goes.
                let against =
                    at.tracks().is_empty() && !self.roads.side(lane ^ 1).tracks().is_empty();
                let mut spots: Vec<(u32, f32)> = (self.curb_spots(lane).into_iter().enumerate())
                    .map(|(k, d)| (stall_seed(lane, k as u32), d))
                    .collect();
                spots.sort_by_key(|&(seed, _)| seed);
                for &(seed, d) in spots.iter().take(usize::from(used)) {
                    let p = self
                        .roads
                        .lane_point(lane, d, at.parking_m().unwrap_or(3.1));
                    let heading = self.roads.lane_heading(lane, d);
                    let turn = if against { std::f32::consts::PI } else { 0.0 };
                    out.extend([p.0, p.1, heading + turn, (seed >> 12) as f32]);
                }
            }
        }
    }

    /// Writes `[stalls, used, zone, bx, by, fx, fy, bw, n, x0, y0, ...]` per active building with
    /// off-street stalls, where `(bx, by)` is the building's front-edge midpoint, `(fx, fy)` is
    /// its outward unit front direction, `bw` is its front-edge width, and `(x0, y0, ...)` is its
    /// lot outline (or building footprint if no lot).
    pub fn write_lot_parking_snapshot(&self, out: &mut Vec<f32>) {
        out.clear();
        for b in self.buildings.active_buildings() {
            let i = b as usize;
            let stalls = self.parking.building_stalls.get(i).copied().unwrap_or(0);
            if stalls == 0 {
                continue;
            }
            let used = self.parking.building_used.get(i).copied().unwrap_or(0);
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
            let want = if lot != crate::building::NO_LOT && self.lots.active[lot as usize] {
                (
                    self.lots.facing_x[lot as usize],
                    self.lots.facing_y[lot as usize],
                )
            } else {
                (0.0, 1.0)
            };
            let mut best = (-2.0f32, fp[0].0, fp[0].1, want.0, want.1, 6.0f32);
            for k in 0..fp.len() {
                let (x0, y0) = fp[k];
                let (x1, y1) = fp[(k + 1) % fp.len()];
                let len = (x1 - x0).hypot(y1 - y0);
                if len < 1.0 {
                    continue;
                }
                // Outward normal of CCW ring edge (x0,y0)->(x1,y1).
                let nx = (y1 - y0) / len;
                let ny = -(x1 - x0) / len;
                let dot = nx * want.0 + ny * want.1;
                if dot > best.0 {
                    best = (dot, (x0 + x1) * 0.5, (y0 + y1) * 0.5, nx, ny, len);
                }
            }
            out.extend_from_slice(&[
                f32::from(stalls),
                f32::from(used),
                self.buildings.zone[i] as u8 as f32,
                best.1,
                best.2,
                best.3,
                best.4,
                best.5,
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
