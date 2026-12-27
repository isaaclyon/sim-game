//! Snapshots and stats for parking garages, curb strips and off-street lots (ADR 0097).
use serde::{Deserialize, Serialize};

use crate::road::RoadId;
use crate::world::World;

/// `[kind, x, y, half, front_x, front_y, stalls, used]` per active public lot or garage.
pub const GARAGE_STRIDE: usize = 8;
/// `[ax, ay, bx, by, road, side, offset_m, stalls, used, pressure]` per active road side with
/// curb parking or cruising pressure.
pub const CURB_STRIDE: usize = 10;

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

    /// Writes `[ax, ay, bx, by, road, side, offset_m, stalls, used, pressure]` per rendered
    /// segment of each road side that has curb parking or cruising pressure.
    pub fn write_curb_parking_snapshot(&self, out: &mut Vec<f32>) {
        out.clear();
        for r in 0..self.roads.road_count() {
            let road = r as RoadId;
            if !self.roads.is_road_active(road) {
                continue;
            }
            let stalls = self.parking.curb_stalls.get(r).copied().unwrap_or([0, 0]);
            let used = self.parking.curb_used.get(r).copied().unwrap_or([0, 0]);
            let pressure = self.parking.curb_cruise.get(r).copied().unwrap_or(0.0);
            let class = self.roads.road_class(road);
            let (a, b) = self.roads.road_ends(road);
            let ax = self.roads.node_x[a as usize];
            let ay = self.roads.node_y[a as usize];
            let bx = self.roads.node_x[b as usize];
            let by = self.roads.node_y[b as usize];
            for side in 0..2 {
                if stalls[side] == 0 && pressure < 0.05 {
                    continue;
                }
                let offset = class.side(side == 1).parking_m().unwrap_or(3.1);
                let (sa, sb) = if side == 0 {
                    ((ax, ay), (bx, by))
                } else {
                    ((bx, by), (ax, ay))
                };
                out.extend_from_slice(&[
                    sa.0,
                    sa.1,
                    sb.0,
                    sb.1,
                    road as f32,
                    side as f32,
                    offset,
                    f32::from(stalls[side]),
                    f32::from(used[side]),
                    pressure,
                ]);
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
